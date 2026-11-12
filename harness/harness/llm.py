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
import concurrent.futures
import functools
import http.client
import json
import os
import select
import socket
import threading
import time
import unicodedata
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
# 2026-11-06, Claude Code errors / network-config pages: retries back off from 0.5 s doubling to a 32 s ceiling, a
# Retry-After header wins (capped here at 60 s), and a stream that delivers nothing for 5 minutes is aborted
RETRY_BASE_S = 0.5
RETRY_CAP_S = 32.0
RETRY_AFTER_MAX_S = 60.0
STREAM_IDLE_S = 300.0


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
        elif m.get("role") == "assistant" and m.get("reasoning_content") and not m.get("reasoning"):
            # 2026-11-06, reproduced on the VM (/tokenize + /detokenize): this vLLM build renders an assistant turn's
            # earlier thinking only from the "reasoning" field; "reasoning_content" is dropped and the model saw an
            # empty <think></think> before every tool result. Thinking must go back with the tool result (BUILD-01-14)
            # and 5.x keeps prior turns' thinking, so it is sent under both names (older servers read the other one).
            out.append({**m, "reasoning": m["reasoning_content"]})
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


LOG_ROTATE_BYTES = 200 * 1024 * 1024      # llm_requests.jsonl is rotated to .1 past this size (one older file kept)


def _log_body(body: Dict[str, Any]) -> Dict[str, Any]:
    """The request body for the log with image parts replaced by their size. 2026-11-07 (audit F02): a 100-page attached
    PDF put ~40 MB of base64 into every request, and the desktop log reached 4.39 GB. Standard practice: a rotating log
    (Python logging.handlers.RotatingFileHandler) that never stores binary payloads; the trajectory keeps the labels."""
    msgs = body.get("messages")
    if not isinstance(msgs, list):
        return body
    out = []
    for m in msgs:
        c = m.get("content") if isinstance(m, dict) else None
        if isinstance(c, list):
            parts = []
            for p in c:
                if isinstance(p, dict) and p.get("type") in ("image_url", "image", "input_image"):
                    url = str((p.get("image_url") or {}).get("url") or "") if isinstance(p.get("image_url"), dict) else ""
                    parts.append({"type": p.get("type"), "omitted_bytes": len(url)})
                else:
                    parts.append(p)
            m = {**m, "content": parts}
        out.append(m)
    return {**body, "messages": out}


def _log_request(path: str, body: Dict[str, Any]) -> None:
    """fixes.full_trace: append one request body (images as their size) to <data_dir>/llm_requests.jsonl, rotated at
    LOG_ROTATE_BYTES; a logging failure never fails a call."""
    try:
        import os
        d = settings().paths.data_dir
        os.makedirs(d, exist_ok=True)
        p = os.path.join(d, "llm_requests.jsonl")
        try:
            if os.path.getsize(p) > LOG_ROTATE_BYTES:
                os.replace(p, p + ".1")
        except OSError:
            pass
        with open(p, "a", encoding="utf-8") as f:
            f.write(json.dumps({"ts": time.time(), "path": path, "body": _log_body(body)}, ensure_ascii=False) + "\n")
    except Exception:
        pass


def _parse_url(base_url: str):
    u = urllib.parse.urlparse(base_url)
    secure = u.scheme == "https"
    host = u.hostname or "127.0.0.1"
    port = u.port or (443 if secure else 80)
    path = u.path.rstrip("/")
    return secure, host, port, path


# ---------------- connection pool (2026-11-06) ----------------
# Reproduced: every request opened a new TCP connection; through the desktop IAP tunnel (gcloud start-iap-tunnel, one
# IAP WebSocket per TCP connection) that costs ~1.9 s before the server sees the request (measured: /v1/models 1.92 s
# on a new connection, 0.26 s on a kept-alive one; a 10K-token chat request 2.24 s -> 0.40 s; on the VM itself
# 0.01 s). Practice adopted, written for the stdlib client: the Anthropic Python SDK sends every request of a client
# through one httpx client that keeps its connections (closed only when the client is closed) and sets TCP keep-alive
# (platform.claude.com/docs/en/cli-sdks-libraries/sdks/python, "Long requests", "Managing HTTP resources"); httpx
# "Why use a Client?": connection pooling reuses the TCP connection instead of recreating one per request, "reduced
# latency across requests (no handshaking)". httpcore's rule: an idle pooled socket that is readable has been closed
# by the peer and is discarded before reuse. Parallel requests still get one connection each (the IAP fix of
# 2026-11-01: one stream for all requests stalled), so the pool holds several idle connections per server.
_POOL_MAX_IDLE = 20                       # = subagents_allowed: 20 model calls can run at once
_pool: Dict[tuple, List[http.client.HTTPConnection]] = {}
_pool_lock = threading.Lock()
# 2026-11-07 (audit F18): model calls get their own thread pool. asyncio's default executor has min(32, cpus + 4)
# workers (12 on an 8-core laptop), shared with every asyncio.to_thread (tool runs, pdftoppm, hooks); 20 concurrent
# subagent streams filled it and the rest queued. Python's documented pattern: loop.run_in_executor with a dedicated
# concurrent.futures.ThreadPoolExecutor. Size = the largest subagents_allowed + room for summaries and probes.
_IO_WORKERS = 32
_io_pool: Optional[concurrent.futures.ThreadPoolExecutor] = None


def _io_executor() -> concurrent.futures.ThreadPoolExecutor:
    global _io_pool
    if _io_pool is None:
        _io_pool = concurrent.futures.ThreadPoolExecutor(max_workers=_IO_WORKERS, thread_name_prefix="arcnave-llm")
    return _io_pool


def _keepalive(conn: http.client.HTTPConnection) -> None:
    """TCP keep-alive on a fresh connection (Anthropic SDK default), so an idle pooled socket is not silently dropped."""
    try:
        conn.connect()
        conn.sock.setsockopt(socket.SOL_SOCKET, socket.SO_KEEPALIVE, 1)
    except OSError:
        pass                              # request() reconnects and reports the error as usual


def _idle_dead(conn: http.client.HTTPConnection) -> bool:
    """httpcore's check: an idle keep-alive socket that is readable has data or EOF waiting = closed by the peer."""
    sock = getattr(conn, "sock", None)
    if sock is None:
        return True
    try:
        r, _, _ = select.select([sock], [], [], 0)
        return bool(r)
    except (OSError, ValueError):
        return True


def _take_conn(secure: bool, host: str, port: int, timeout: float):
    """An idle pooled connection to host:port that is still open, or a new one. Returns (conn, reused)."""
    key = (secure, host, port)
    while True:
        with _pool_lock:
            idle = _pool.get(key)
            conn = idle.pop() if idle else None
        if conn is None:
            break
        if _idle_dead(conn):
            conn.close()
            continue
        conn.timeout = timeout
        try:
            conn.sock.settimeout(timeout)
        except OSError:
            conn.close()
            continue
        return conn, True
    cls = http.client.HTTPSConnection if secure else http.client.HTTPConnection
    conn = cls(host, port, timeout=timeout)
    _keepalive(conn)
    return conn, False


def _give_conn(secure: bool, host: str, port: int, conn: http.client.HTTPConnection, resp) -> None:
    """Back to the pool only when the reply was read to its end and the server keeps the connection; else close."""
    if resp is None or not resp.isclosed() or resp.will_close or getattr(conn, "sock", None) is None:
        conn.close()
        return
    key = (secure, host, port)
    with _pool_lock:
        idle = _pool.setdefault(key, [])
        if len(idle) < _POOL_MAX_IDLE:
            idle.append(conn)
            return
    conn.close()


def _close_pool() -> None:
    with _pool_lock:
        conns = [c for v in _pool.values() for c in v]
        _pool.clear()
    for c in conns:
        c.close()


# served context window per (base_url, model), fetched once per process instead of once per chat: every chat makes
# a new VLLMClient, and each /v1/models call cost ~1.9 s through the tunnel at the start of every chat (trajectories:
# median 1.99 s before the first request on a chat's first message, 0.01 s on later messages)
_window_cache: Dict[tuple, int] = {}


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
        # called as on_retry(attempt, of, wait_s, reason) before each retry wait, so the user sees "Retrying in N s"
        # (Claude Code errors page, "What you see during retries"); the orchestrator sets it to a bus event
        self.on_retry = None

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
        if s.template == "dashscope":
            return self._build_dashscope(messages, tools=tools, eff=eff, mt=mt, enable_thinking=enable_thinking,
                                         temperature=temperature, stream=stream, logprobs=logprobs,
                                         top_logprobs=top_logprobs, model=model, extra=extra, tool_choice=tool_choice)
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

    # 2026-11-12 (owner: DeepSeek V4.1 Flash on Qwen Cloud / Alibaba Model Studio, OpenAI-compatible): the request as
    # Model Studio's DeepSeek page documents it. enable_thinking top-level (thinking is on by default); reasoning_effort
    # low | high | max (default high); defaults temperature 1.0 / top_p 1.0; presence_penalty and repetition_penalty
    # cannot be set; reasoning comes back in reasoning_content. No vLLM-only fields (chat_template_kwargs, top_k,
    # min_p, thinking_token_budget, vllm_xargs). Earlier thinking: DeepSeek's thinking-mode guide sends
    # reasoning_content back only inside the current turn's tool loop (after the last user message) and drops it from
    # earlier turns.
    _DS_EFFORT = {"low": "low", "medium": "high", "high": "high", "xhigh": "max", "max": "max"}
    # 2026-11-12 (owner: "qwen 4 max preview ah connect panu", Singapore Token Plan): Model Studio's qwen4-max-preview
    # page. Thinking on by default; reasoning_effort low | medium | xhigh (default xhigh), never together with
    # thinking_budget; preserve_thinking is on by default in Chat Completions, so earlier thinking goes back in each
    # assistant message's reasoning_content (all turns, not only the current tool loop); the page gives no sampling
    # values, so temperature / top_p are left to the server unless a caller sets temperature.
    _Q4_EFFORT = {"low": "low", "medium": "medium", "high": "xhigh", "xhigh": "xhigh", "max": "xhigh"}

    def _build_dashscope(self, messages, *, tools, eff, mt, enable_thinking, temperature, stream, logprobs,
                         top_logprobs, model, extra, tool_choice) -> Dict[str, Any]:
        s = settings().llm
        q4 = str(model or self.model).lower().startswith(("qwen4", "qwen-4"))
        last_user = max((i for i, m in enumerate(messages) if m.get("role") == "user"), default=-1)
        msgs = []
        for i, m in enumerate(messages):
            m = {k: v for k, v in m.items() if k in ("role", "content", "name", "tool_calls", "tool_call_id",
                                                       "reasoning_content", "reasoning")}
            r = m.pop("reasoning", None)
            if m.get("role") == "assistant" and (q4 or i > last_user) and (m.get("reasoning_content") or r):
                m["reasoning_content"] = m.get("reasoning_content") or r
            else:
                m.pop("reasoning_content", None)
            msgs.append(m)
        req: Dict[str, Any] = {
            "model": model or self.model,
            "messages": msgs,
            "max_tokens": mt,
            "temperature": temperature if temperature is not None else s.temperature,
            "top_p": s.top_p,
            "stream": stream,
            "enable_thinking": enable_thinking is not False,
        }
        if q4:
            if temperature is None:
                req.pop("temperature")
            req.pop("top_p")
        if enable_thinking is not False:
            req["reasoning_effort"] = (self._Q4_EFFORT.get(eff or "medium", "medium") if q4
                                       else self._DS_EFFORT.get(eff or "medium", "high"))
        if stream:
            req["stream_options"] = {"include_usage": True}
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
    def _wait_retry(self, attempt: int, retries: int, reason: str, retry_after: Optional[str] = None) -> None:
        """2026-11-06 (Claude Code errors page, "Automatic retries"; API errors page): exponential backoff from 0.5 s,
        ceiling 32 s, the server's Retry-After when it sends one, and a visible notice before each wait."""
        wait = min(RETRY_BASE_S * (2 ** attempt), RETRY_CAP_S)
        try:
            if retry_after:
                wait = min(max(0.0, float(retry_after)), RETRY_AFTER_MAX_S)
        except ValueError:
            pass
        if self.on_retry is not None:
            try:
                self.on_retry(attempt + 1, retries, round(wait, 1), reason)
            except Exception:
                pass
        time.sleep(wait)

    def _post_sync(self, path: str, body: Dict[str, Any], stream: bool = False):
        """POST with retries like Claude Code: connection errors, 408, 409, 429 and 5xx are retried (llm.max_retries
        times, default 10 in the desktop config; backoff 0.5 s doubling to 32 s, Retry-After honoured) before any
        response body is read, so nothing is streamed twice. Other 4xx (context overflow included) raise at once.
        A stream then reads with a body-idle limit of STREAM_IDLE_S (Claude Code's 5-minute idle watchdog)."""
        secure, host, port, base = _parse_url(self.base_url)
        data = json.dumps(body).encode("utf-8")
        if settings().fixes.full_trace:          # logging only: every request body, one JSON line per call
            _log_request(path, body)
        headers = {"Content-Type": "application/json", "Authorization": f"Bearer {self.api_key}"}
        retries = max(0, int(settings().llm.max_retries))
        attempt = 0
        while attempt <= retries:
            conn, reused = _take_conn(secure, host, port, self.timeout_s)
            conn._arc_key = (secure, host, port)
            try:
                conn.request("POST", base + path, body=data, headers=headers)
                resp = conn.getresponse()
            except (ConnectionError, http.client.HTTPException, TimeoutError, OSError) as e:
                conn.close()
                if reused and not isinstance(e, TimeoutError):
                    continue                      # a pooled connection the peer had closed: fresh one, no retry used
                if attempt < retries:
                    self._wait_retry(attempt, retries, f"{type(e).__name__}: {e}"[:120])
                    attempt += 1
                    continue
                raise LLMError(f"connection to {path} failed after {attempt + 1} tries: {type(e).__name__}: {e}") from e
            if resp.status >= 400:
                txt = resp.read().decode("utf-8", "replace")
                retry_after = resp.getheader("Retry-After")
                _give_conn(secure, host, port, conn, resp)
                if resp.status in (408, 409, 429) or resp.status >= 500:
                    if attempt < retries:
                        self._wait_retry(attempt, retries, f"HTTP {resp.status}", retry_after)
                        attempt += 1
                        continue
                raise LLMError(f"HTTP {resp.status} from {path}: {txt[:2000]}")
            if stream:
                try:                              # body-idle watchdog: a stream that stops delivering ends here
                    conn.sock.settimeout(min(float(self.timeout_s), STREAM_IDLE_S))
                except (OSError, AttributeError):
                    pass
            return conn, resp
        raise LLMError(f"no response from {path}")

    @staticmethod
    def _release(conn, resp, ok: bool) -> None:
        """Pool the connection after a reply read to its end; close it after an error or an aborted stream."""
        key = getattr(conn, "_arc_key", None)
        if ok and key:
            _give_conn(*key, conn, resp)
        else:
            conn.close()

    def chat_sync(self, messages: List[Dict[str, Any]], **kw) -> LLMResult:
        t0 = time.time()
        body = self.build_request(messages, stream=False, **kw)
        conn, resp = self._post_sync("/chat/completions", body)
        ok = False
        try:
            payload = json.loads(resp.read().decode("utf-8"))
            ok = True
        finally:
            self._release(conn, resp, ok)
        return self._result_from_payload(payload, t0)

    async def chat(self, messages: List[Dict[str, Any]], **kw) -> LLMResult:
        loop = asyncio.get_running_loop()
        return await loop.run_in_executor(_io_executor(), functools.partial(self.chat_sync, messages, **kw))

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
        ended = False                    # the server said the reply is complete ([DONE] or a finish_reason)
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
                        ended = True
                        continue
                    try:
                        ev = json.loads(data)
                    except Exception:
                        continue
                    if isinstance(ev, dict) and ev.get("error") and not ev.get("choices"):
                        # a server error sent inside the stream after the 200 (API streaming docs, "Error events"):
                        # it was skipped and the turn ended empty; now it is a cut stream like a dropped connection
                        er = ev["error"]
                        msg = er.get("message") if isinstance(er, dict) else str(er)
                        raise http.client.HTTPException(f"server error in stream: {str(msg)[:300]}")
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
                            idx = tc.get("index")
                            if idx is None:
                                # a server that sends each call whole, without "index": a new id (or a name when the
                                # current call already has one) starts the next call. Reading every delta as index 0
                                # merged two calls into one with the names and arguments run together.
                                last = max(tool_buf) if tool_buf else -1
                                cur = tool_buf.get(last)
                                fresh = cur is None or (tc.get("id") and tc["id"] != cur["id"]) or \
                                    (not tc.get("id") and (tc.get("function") or {}).get("name") and cur["name"])
                                idx = last + 1 if fresh else last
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
                            ended = True
            if not aborted and not ended:
                # the body ended with neither: a connection closed mid-reply on a non-chunked path (a proxy). It was
                # returned as a complete answer, half a sentence long.
                raise http.client.IncompleteRead(b"")
        except (http.client.HTTPException, ConnectionError, TimeoutError, OSError) as e:
            # the connection broke after the reply began (IncompleteRead, reset): marked so the loop can resend once
            conn.close()
            raise LLMError(f"{STREAM_CUT} {type(e).__name__}: {e}") from e
        finally:
            # read to the end: back to the pool; stopped early (stall detector, error): closed, never reused half-read
            self._release(conn, resp, ended and not aborted)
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

        # Set when the consumer goes away (Stop cancels the run task, or an error inside its `async for`): without
        # it the worker thread kept reading until the model finished on its own, so the server went on generating up
        # to max_tokens and an I/O thread and the GPU slot stayed busy after the user pressed Stop.
        gone = threading.Event()

        def stop() -> bool:
            return gone.is_set() or (should_stop is not None and should_stop())

        def put(ev) -> None:
            try:
                loop.call_soon_threadsafe(q.put_nowait, ev)
            except RuntimeError:                     # the loop is closed: nobody is listening
                gone.set()

        def runner():
            try:
                for ev in self.stream_sync(messages, should_stop=stop, **kw):
                    put(ev)
            except Exception as e:  # pragma: no cover
                put({"type": "error", "error": str(e)})
            finally:
                put(None)

        fut = loop.run_in_executor(_io_executor(), runner)
        try:
            while True:
                ev = await q.get()
                if ev is None:
                    break
                yield ev
            await fut
        finally:
            gone.set()

    # ---------------- helpers ----------------
    def models_sync(self) -> List[str]:
        return [m.get("id") for m in self._get_models()]

    def _get_models(self) -> List[Dict[str, Any]]:
        """GET /models on a pooled connection (see the pool notes above)."""
        secure, host, port, base = _parse_url(self.base_url)
        for _ in range(2):                         # second try only when a pooled connection had been closed
            conn, reused = _take_conn(secure, host, port, 10)
            try:
                conn.request("GET", base + "/models", headers={"Authorization": f"Bearer {self.api_key}"})
                resp = conn.getresponse()
                raw = resp.read()
            except (ConnectionError, http.client.HTTPException, OSError):
                conn.close()
                if reused:
                    continue
                raise
            # a 401 or 500 with a JSON body used to read as "healthy, no models", and the context window then fell
            # back to the config default without a word; an HTML error page raised past the handler and leaked the
            # connection
            if resp.status >= 400:
                conn.close()
                raise LLMError(f"GET /models returned HTTP {resp.status}: {raw[:200].decode('utf-8', 'replace')}")
            try:
                payload = json.loads(raw.decode("utf-8"))
            except ValueError as e:
                conn.close()
                raise LLMError(f"GET /models did not return JSON: {raw[:200].decode('utf-8', 'replace')}") from e
            _give_conn(secure, host, port, conn, resp)
            return (payload.get("data", []) or []) if isinstance(payload, dict) else []
        return []

    def context_window(self) -> int:
        """Server context length (vLLM reports max_model_len in /v1/models), cached per process and server; config
        fallback (a failed lookup is not cached, so the next chat asks again)."""
        if getattr(self, "_window", None):
            return self._window
        key = (self.base_url, self.model)
        win = _window_cache.get(key, 0)
        if not win:
            try:
                for m in self._get_models():
                    # vLLM: max_model_len; Anthropic Models API: max_input_tokens. ARCNAVE-DESKTOP 2026-11-04: a server
                    # that reports neither fell back to 131,072, so 1M-window models compacted at ~98K (T7 logs)
                    w = m.get("max_model_len") or m.get("max_input_tokens")
                    if m.get("id") == self.model and w:
                        win = int(w)
            except Exception:
                pass
            if win:
                _window_cache[key] = win
        self._window = win or settings().llm.max_model_len
        return self._window

    def healthy(self) -> bool:
        try:
            self.models_sync()
            return True
        except Exception:
            return False


def estimate_tokens(text: str) -> int:
    """Cheap token estimate for the served (Qwen) tokenizer, by character class.

    Qwen splits numbers into single digits, so digit-heavy text (CSV, logs, JSON) costs about one token per digit; a
    flat 4 chars/token under-counted such output 2-2.6x. Weights for digits, Latin letters, punctuation and spaces
    were fitted against vLLM /tokenize on 150 files. The other scripts were measured against /tokenize on 2026-11-10:
    Indic scripts (Tamil, Hindi) cost about 0.75 token per character, CJK / kana / Hangul about 0.45, Cyrillic and
    Arabic about 0.25-0.3. Before that Tamil was counted at 0.5 (1.5x too low) and every other script as a Latin
    letter at 0.16 (Hindi 4x, Chinese 3x too low), so the caps built on this estimate (tool-output cap, summariser
    chunks, compaction trigger) let through far more than they said. Each weight sits a little above the measurement:
    a low estimate overflows the window, a high one only compacts early."""
    if not text:
        return 0
    digits = letters = spaces = indic = wide = other = 0
    for ch in text:
        o = ord(ch)
        if o < 0x250:                                 # Latin (ASCII, Latin-1, Extended-A/B)
            if ch.isdigit():
                digits += 1
            elif ch.isalpha():
                letters += 1
            elif ch.isspace():
                spaces += 1
        elif ch.isspace():
            spaces += 1
        elif 0x0900 <= o <= 0x109F:                   # Devanagari ... Malayalam, Sinhala, Thai, Lao, Tibetan, Myanmar
            indic += 1
        elif 0x2E80 <= o <= 0x9FFF or 0xAC00 <= o <= 0xD7AF or 0xF900 <= o <= 0xFAFF or 0xFF00 <= o <= 0xFFEF \
                or o >= 0x20000:
            wide += 1                                 # CJK, kana, Hangul, full-width forms
        elif ch.isalpha() or ch.isdigit() or unicodedata.category(ch).startswith("M"):
            other += 1                                # Cyrillic, Greek, Arabic, Hebrew ...
    punct = len(text) - digits - letters - spaces - indic - wide - other
    return int(digits + letters * 0.16 + indic * 0.8 + wide * 0.5 + other * 0.3 + punct * 1.1 + spaces * 0.17) + 1
