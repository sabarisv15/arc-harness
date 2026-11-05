"""vLLM (OpenAI-compatible) client using only the standard library.

Why stdlib: the harness must install on an offline school box with a
plain Python; no httpx/aiohttp dependency. Streaming SSE is parsed by hand.

Per-step controls (the anti-overthinking levers):
  - chat_template_kwargs.reasoning_effort  (low | medium | xhigh)
  - thinking_token_budget                  (vLLM >= 0.28 merged cap)
  - max_tokens                             (always >= thinking_budget + 256)
"""
from __future__ import annotations

import asyncio
import http.client
import json
import os
import time
import urllib.parse
from dataclasses import dataclass, field
from typing import Any, AsyncIterator, Dict, List, Optional

from .config import settings, EffortProfile


@dataclass
class ToolCall:
    id: str
    name: str
    arguments: Dict[str, Any]


@dataclass
class LLMResult:
    content: str = ""
    reasoning: str = ""
    tool_calls: List[ToolCall] = field(default_factory=list)
    finish_reason: str = ""
    prompt_tokens: int = 0
    completion_tokens: int = 0
    reasoning_tokens: int = 0
    latency_s: float = 0.0
    ttft_s: float = 0.0
    raw: Dict[str, Any] = field(default_factory=dict)
    logprobs: Optional[List[Dict[str, Any]]] = None
    # prompt tokens the server took from its prefix cache (usage.prompt_tokens_details.cached_tokens); None = the server
    # did not report it (vLLM without --enable-prompt-tokens-details), so callers fall back to their own estimate
    cached_tokens: Optional[int] = None


STREAM_CUT = "stream cut:"          # LLMError text of a reply whose connection broke mid-stream (fix P resends it once)


class LLMError(RuntimeError):
    pass


def normalize_messages(messages: List[Dict[str, Any]]) -> List[Dict[str, Any]]:
    """Qwen3.8's chat template accepts exactly one system message, at the start
    ("System message must be at the beginning"). Leading system messages are merged;
    later ones (harness notes, summaries, memory) are sent as user turns tagged [Harness note]."""
    i = 0
    head: List[str] = []
    while i < len(messages) and messages[i].get("role") == "system":
        head.append(str(messages[i].get("content") or ""))
        i += 1
    out: List[Dict[str, Any]] = [{"role": "system", "content": "\n\n".join(head)}] if head else []
    for m in messages[i:]:
        if m.get("role") == "system":
            c = str(m.get("content") or "")
            if not c.startswith("["):
                c = "[Harness note] " + c
            out.append({"role": "user", "content": c})
        elif isinstance(m.get("content"), list):
            # image messages (context.add_images): the harness's private part keys ("_label", "_tokens") stay local
            out.append({**m, "content": [{k: v for k, v in p.items() if not str(k).startswith("_")}
                                         if isinstance(p, dict) else p for p in m["content"]]})
        else:
            out.append(m)
    # merge consecutive user turns (template rejects user-after-user on some builds)
    merged: List[Dict[str, Any]] = []
    for m in out:
        prev = merged[-1] if merged else None
        if prev is not None and m.get("role") == "user" and prev.get("role") == "user" \
                and isinstance(m.get("content"), str) and isinstance(prev.get("content"), str):
            merged[-1] = {"role": "user", "content": prev["content"] + "\n\n" + m["content"]}
        elif prev is not None and m.get("role") == "user" and prev.get("role") == "user" \
                and (isinstance(m.get("content"), list) or isinstance(prev.get("content"), list)):
            # a note before or after an image message: one user turn with text parts around the images
            def parts(c):
                return c if isinstance(c, list) else [{"type": "text", "text": str(c or "")}]
            merged[-1] = {"role": "user", "content": parts(prev.get("content")) + parts(m.get("content"))}
        else:
            merged.append(m)
    return merged


def _has_image(messages: List[Dict[str, Any]]) -> bool:
    """True when any message carries an image part (llm.vision_temperature applies)."""
    for m in messages:
        c = m.get("content")
        if isinstance(c, list) and any(isinstance(p, dict) and p.get("type") in ("image_url", "image", "input_image")
                                       for p in c):
            return True
    return False


def _log_request(path: str, body: Dict[str, Any]) -> None:
    """fixes.full_trace: append one request body to <data_dir>/llm_requests.jsonl; a logging failure never fails a call."""
    try:
        import os
        d = settings().paths.data_dir
        os.makedirs(d, exist_ok=True)
        with open(os.path.join(d, "llm_requests.jsonl"), "a", encoding="utf-8") as f:
            f.write(json.dumps({"ts": time.time(), "path": path, "body": body}, ensure_ascii=False) + "\n")
    except Exception:
        pass


def _parse_url(base_url: str):
    u = urllib.parse.urlparse(base_url)
    secure = u.scheme == "https"
    host = u.hostname or "127.0.0.1"
    port = u.port or (443 if secure else 80)
    path = u.path.rstrip("/")
    return secure, host, port, path


# base_urls whose server has sent usage.prompt_tokens_details at least once. vLLM leaves the field out when nothing was
# cached, so once a server has shown it, an absent field means 0 cached tokens, not "not reported".
_DETAILS_SEEN: set = set()


def cached_from_usage(usage: Dict[str, Any], server: str = "") -> Optional[int]:
    """usage.prompt_tokens_details.cached_tokens (OpenAI / vLLM; Anthropic's cache_read_input_tokens), or None when the
    server does not report it."""
    det = usage.get("prompt_tokens_details")
    if isinstance(det, dict) and det.get("cached_tokens") is not None:
        _DETAILS_SEEN.add(server)
        return int(det["cached_tokens"] or 0)
    return 0 if server in _DETAILS_SEEN else None


def _parse_tool_args(raw: Any) -> Dict[str, Any]:
    """The call's arguments as a dict. Text that is not a JSON object becomes {"_raw": <text>}; ToolRegistry.call then
    does not run the tool and returns an INVALID_JSON error so the model can retry (TOOLS-12-09)."""
    if isinstance(raw, dict):
        return raw
    if not raw:
        return {}
    if not isinstance(raw, str):
        return {"_raw": json.dumps(raw, ensure_ascii=False, default=str)}
    try:
        val = json.loads(raw)
        if isinstance(val, str) and val.lstrip()[:1] == "{":      # an object encoded twice
            val = json.loads(val)
        if isinstance(val, dict):
            return val
        return {"_raw": raw}
    except Exception:
        # Qwen occasionally emits trailing junk; try to salvage the first JSON object
        try:
            start = raw.index("{")
            depth = 0
            for i, ch in enumerate(raw[start:], start):
                if ch == "{":
                    depth += 1
                elif ch == "}":
                    depth -= 1
                    if depth == 0:
                        return json.loads(raw[start:i + 1])
        except Exception:
            pass
        return {"_raw": raw}


class VLLMClient:
    def __init__(self, base_url: Optional[str] = None, model: Optional[str] = None,
                 api_key: Optional[str] = None, timeout_s: Optional[int] = None):
        s = settings().llm
        self.base_url = base_url or s.base_url
        self.model = model or s.model
        self.api_key = api_key or s.api_key
        self.timeout_s = timeout_s or s.timeout_s

    # ---------------- request building ----------------
    def build_request(self, messages: List[Dict[str, Any]], *, tools: Optional[List[Dict[str, Any]]] = None,
                      effort: Optional[EffortProfile] = None, reasoning_effort: Optional[str] = None,
                      thinking_budget: Optional[int] = None, max_tokens: Optional[int] = None,
                      enable_thinking: Optional[bool] = None, temperature: Optional[float] = None,
                      stream: bool = False, logprobs: bool = False, top_logprobs: int = 0,
                      model: Optional[str] = None, extra: Optional[Dict[str, Any]] = None,
                      tool_choice: Optional[Any] = None) -> Dict[str, Any]:
        s = settings().llm
        eff = reasoning_effort or (effort.reasoning_effort if effort else s.default_effort)
        mt = max_tokens or (effort.max_tokens if effort else 32768)
        tb = thinking_budget if thinking_budget is not None else (effort.thinking_budget if effort else 6000)
        # Invariant from vLLM issue #55382: budget must leave room for the answer.
        if tb is not None and tb > mt - 256:
            tb = max(256, mt - 256)
        ctk: Dict[str, Any] = {}
        temp, top_p, presence = s.temperature, s.top_p, s.presence_penalty
        nemotron = s.template == "nemotron"
        if enable_thinking is False:
            ctk["enable_thinking"] = False
            if temperature is None:              # instruct-mode sampling for calls without their own (config comment)
                temp = s.nothink_temperature if s.nothink_temperature is not None else temp
                top_p = s.nothink_top_p if s.nothink_top_p is not None else top_p
                presence = s.nothink_presence_penalty if s.nothink_presence_penalty is not None else presence
            else:
                presence = 0.0
        elif nemotron:
            # Nemotron card: reasoning off | on (medium) | on; "on (medium)" = {"enable_thinking": True, "medium_effort": True}.
            # low -> on (medium); medium / xhigh -> on, length held by thinking_token_budget (vLLM, tested 2026-11-02)
            ctk["enable_thinking"] = True
            if eff == "low":
                ctk["medium_effort"] = True
            if settings().fixes.keep_loop_thinking:
                ctk["truncate_history_thinking"] = False  # N: the template's own switch (default true drops old thinking)
        else:
            ctk["reasoning_effort"] = eff
            if settings().fixes.keep_loop_thinking:
                ctk["preserve_thinking"] = True  # N: the harness decides which thinking is kept (context.py)
        if temperature is None and s.vision_temperature is not None and _has_image(messages):
            temp = s.vision_temperature
        req: Dict[str, Any] = {
            "model": model or self.model,
            "messages": normalize_messages(messages),
            "max_tokens": mt,
            "temperature": temp if temperature is None else temperature,
            "top_p": top_p,
            "stream": stream,
            "chat_template_kwargs": ctk,
        }
        if s.top_k and s.top_k > 0:              # Nemotron card / Unsloth: top_k 0 = off, so it is not sent
            req["top_k"] = s.top_k
        # vLLM rejects min_p/logit_bias together with speculative decoding; only send when > 0
        if s.min_p and s.min_p > 0:
            req["min_p"] = s.min_p
        if presence:
            req["presence_penalty"] = presence
        # A/B test only (owner 2026-10-31): ARCNAVE_BAD_WORDS="Wait,Hmm,Alternatively" blocks those words (NoWait,
        # arXiv 2506.08343); vLLM's bad_words, with and without a leading space. Unset = unchanged.
        bw = [w.strip() for w in os.environ.get("ARCNAVE_BAD_WORDS", "").split(",") if w.strip()]
        if bw:
            req["bad_words"] = bw + [" " + w for w in bw]
        if enable_thinking is not False and s.use_thinking_budget and tb:
            req["thinking_token_budget"] = tb
            # some builds expect it under vllm_xargs
            req["vllm_xargs"] = {"thinking_token_budget": tb}
        if tools:
            req["tools"] = tools
            req["tool_choice"] = tool_choice or "auto"
        if logprobs:
            req["logprobs"] = True
            req["top_logprobs"] = max(1, top_logprobs)
        if extra:
            req.update(extra)
        return req

    # ---------------- transport ----------------
    def _post_sync(self, path: str, body: Dict[str, Any], stream: bool = False):
        """POST with retries like the OpenAI / Anthropic SDKs: connection errors, 408, 409, 429 and 5xx are retried
        (llm.max_retries times, waits 1 s, 2 s, 4 s ...) before any response body is read, so nothing is streamed twice.
        Other 4xx (context overflow included) raise at once."""
        secure, host, port, base = _parse_url(self.base_url)
        conn_cls = http.client.HTTPSConnection if secure else http.client.HTTPConnection
        data = json.dumps(body).encode("utf-8")
        if settings().fixes.full_trace:          # logging only: every request body, one JSON line per call
            _log_request(path, body)
        headers = {"Content-Type": "application/json", "Authorization": f"Bearer {self.api_key}"}
        retries = max(0, int(settings().llm.max_retries))
        for attempt in range(retries + 1):
            conn = conn_cls(host, port, timeout=self.timeout_s)
            try:
                conn.request("POST", base + path, body=data, headers=headers)
                resp = conn.getresponse()
            except (ConnectionError, http.client.HTTPException, TimeoutError, OSError) as e:
                conn.close()
                if attempt < retries:
                    time.sleep(2 ** attempt)
                    continue
                raise LLMError(f"connection to {path} failed after {attempt + 1} tries: {type(e).__name__}: {e}") from e
            if resp.status >= 400:
                txt = resp.read().decode("utf-8", "replace")
                conn.close()
                if resp.status in (408, 409, 429) or resp.status >= 500:
                    if attempt < retries:
                        time.sleep(2 ** attempt)
                        continue
                raise LLMError(f"HTTP {resp.status} from {path}: {txt[:2000]}")
            return conn, resp
        raise LLMError(f"no response from {path}")

    def chat_sync(self, messages: List[Dict[str, Any]], **kw) -> LLMResult:
        t0 = time.time()
        body = self.build_request(messages, stream=False, **kw)
        conn, resp = self._post_sync("/chat/completions", body)
        try:
            payload = json.loads(resp.read().decode("utf-8"))
        finally:
            conn.close()
        return self._result_from_payload(payload, t0)

    async def chat(self, messages: List[Dict[str, Any]], **kw) -> LLMResult:
        return await asyncio.to_thread(self.chat_sync, messages, **kw)

    def _result_from_payload(self, payload: Dict[str, Any], t0: float) -> LLMResult:
        ch = (payload.get("choices") or [{}])[0]
        msg = ch.get("message") or {}
        res = LLMResult(raw=payload)
        res.content = msg.get("content") or ""
        res.reasoning = msg.get("reasoning_content") or msg.get("reasoning") or ""
        for tc in msg.get("tool_calls") or []:
            fn = tc.get("function") or {}
            res.tool_calls.append(ToolCall(tc.get("id") or f"call_{len(res.tool_calls)}",
                                           fn.get("name") or "", _parse_tool_args(fn.get("arguments"))))
        res.finish_reason = ch.get("finish_reason") or ""
        usage = payload.get("usage") or {}
        res.prompt_tokens = int(usage.get("prompt_tokens") or 0)
        res.completion_tokens = int(usage.get("completion_tokens") or 0)
        det = usage.get("completion_tokens_details") or {}
        res.reasoning_tokens = int(det.get("reasoning_tokens") or 0)
        res.cached_tokens = cached_from_usage(usage, self.base_url)
        lp = ch.get("logprobs") or {}
        if lp:
            res.logprobs = lp.get("content")
        res.latency_s = time.time() - t0
        return res

    # ---------------- streaming ----------------
    def stream_sync(self, messages: List[Dict[str, Any]], should_stop=None, **kw):
        """Yields dict events: {"type": "reasoning"|"content"|"tool_call"|"done", ...}.
        `should_stop()` -> True aborts the HTTP stream early (used by the stall detector)."""
        t0 = time.time()
        aborted = False
        body = self.build_request(messages, stream=True, **kw)
        body["stream_options"] = {"include_usage": True}
        conn, resp = self._post_sync("/chat/completions", body, stream=True)
        res = LLMResult()
        tool_buf: Dict[int, Dict[str, Any]] = {}
        first = True
        buf = b""
        try:
            while True:
                if should_stop is not None and should_stop():
                    aborted = True
                    break
                chunk = resp.read1(65536) if hasattr(resp, "read1") else resp.read(65536)
                if not chunk:
                    break
                buf += chunk
                while b"\n" in buf:
                    line, buf = buf.split(b"\n", 1)
                    line = line.strip()
                    if not line.startswith(b"data:"):
                        continue
                    data = line[5:].strip()
                    if data == b"[DONE]":
                        continue
                    try:
                        ev = json.loads(data)
                    except Exception:
                        continue
                    if first:
                        res.ttft_s = time.time() - t0
                        first = False
                    usage = ev.get("usage")
                    if usage:
                        res.prompt_tokens = int(usage.get("prompt_tokens") or 0)
                        res.completion_tokens = int(usage.get("completion_tokens") or 0)
                        det = usage.get("completion_tokens_details") or {}
                        res.reasoning_tokens = int(det.get("reasoning_tokens") or 0)
                        res.cached_tokens = cached_from_usage(usage, self.base_url)
                    for ch in ev.get("choices") or []:
                        d = ch.get("delta") or {}
                        r = d.get("reasoning_content") or d.get("reasoning")
                        if r:
                            res.reasoning += r
                            yield {"type": "reasoning", "text": r}
                        c = d.get("content")
                        if c:
                            res.content += c
                            yield {"type": "content", "text": c}
                        for tc in d.get("tool_calls") or []:
                            idx = tc.get("index", 0)
                            slot = tool_buf.setdefault(idx, {"id": tc.get("id") or f"call_{idx}", "name": "", "args": ""})
                            if tc.get("id"):
                                slot["id"] = tc["id"]
                            fn = tc.get("function") or {}
                            if fn.get("name"):
                                slot["name"] += fn["name"]
                            if fn.get("arguments"):
                                slot["args"] += fn["arguments"]
                        if ch.get("finish_reason"):
                            res.finish_reason = ch["finish_reason"]
        except (http.client.HTTPException, ConnectionError, TimeoutError, OSError) as e:
            # the connection broke after the reply began (IncompleteRead, reset): marked so the loop can resend once
            raise LLMError(f"{STREAM_CUT} {type(e).__name__}: {e}") from e
        finally:
            conn.close()
        for idx in sorted(tool_buf):
            slot = tool_buf[idx]
            res.tool_calls.append(ToolCall(slot["id"], slot["name"], _parse_tool_args(slot["args"])))
            yield {"type": "tool_call", "name": slot["name"], "arguments": res.tool_calls[-1].arguments, "id": slot["id"]}
        res.latency_s = time.time() - t0
        res.raw["aborted"] = aborted
        yield {"type": "done", "result": res}

    async def stream(self, messages: List[Dict[str, Any]], should_stop=None, **kw) -> AsyncIterator[Dict[str, Any]]:
        loop = asyncio.get_running_loop()
        q: asyncio.Queue = asyncio.Queue()

        def runner():
            try:
                for ev in self.stream_sync(messages, should_stop=should_stop, **kw):
                    loop.call_soon_threadsafe(q.put_nowait, ev)
            except Exception as e:  # pragma: no cover
                loop.call_soon_threadsafe(q.put_nowait, {"type": "error", "error": str(e)})
            finally:
                loop.call_soon_threadsafe(q.put_nowait, None)

        fut = loop.run_in_executor(None, runner)
        while True:
            ev = await q.get()
            if ev is None:
                break
            yield ev
        await fut

    # ---------------- helpers ----------------
    def models_sync(self) -> List[str]:
        secure, host, port, base = _parse_url(self.base_url)
        conn_cls = http.client.HTTPSConnection if secure else http.client.HTTPConnection
        conn = conn_cls(host, port, timeout=10)
        conn.request("GET", base + "/models", headers={"Authorization": f"Bearer {self.api_key}"})
        resp = conn.getresponse()
        payload = json.loads(resp.read().decode("utf-8"))
        conn.close()
        return [m.get("id") for m in payload.get("data", [])]

    def context_window(self) -> int:
        """Server context length (vLLM reports max_model_len in /v1/models), cached; config fallback."""
        if getattr(self, "_window", None):
            return self._window
        win = 0
        try:
            secure, host, port, base = _parse_url(self.base_url)
            conn_cls = http.client.HTTPSConnection if secure else http.client.HTTPConnection
            conn = conn_cls(host, port, timeout=10)
            conn.request("GET", base + "/models", headers={"Authorization": f"Bearer {self.api_key}"})
            for m in json.loads(conn.getresponse().read().decode("utf-8")).get("data", []):
                # vLLM: max_model_len; Anthropic Models API: max_input_tokens. ARCNAVE-DESKTOP 2026-11-04: a server that
                # reports neither fell back to 131,072, so 1M-window models compacted at ~98K (T7 Gemini/Haiku logs)
                w = m.get("max_model_len") or m.get("max_input_tokens")
                if m.get("id") == self.model and w:
                    win = int(w)
            conn.close()
        except Exception:
            pass
        self._window = win or settings().llm.max_model_len
        return self._window

    def healthy(self) -> bool:
        try:
            self.models_sync()
            return True
        except Exception:
            return False


def estimate_tokens(text: str) -> int:
    """Cheap token estimate for the Qwen3.8 tokenizer.

    Qwen splits numbers into single digits, so digit-heavy text (CSV, logs, G-code, JSON) costs ~1 token per digit;
    the old flat 4 chars/token under-counted such output 2-2.6x (db01: a "8K" CSV page was 18.6K real tokens).
    Per-class weights fitted against vLLM /tokenize on 150 ARC-Bench files (real/estimate 0.79-1.26, was 0.71-2.58).
    """
    if not text:
        return 0
    digits = tamil = letters = spaces = 0
    for ch in text:
        if ch.isdigit():
            digits += 1
        elif "஀" <= ch <= "௿":
            tamil += 1
        elif ch.isalpha():
            letters += 1
        elif ch.isspace():
            spaces += 1
    punct = len(text) - digits - tamil - letters - spaces
    return int(digits + tamil / 2 + letters * 0.16 + punct * 1.1 + spaces * 0.17) + 1
