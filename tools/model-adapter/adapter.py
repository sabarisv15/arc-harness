"""Model adapter: lets the Arcnave harness (OpenAI chat-completions client, vLLM-style
fields) talk to Gemini on Vertex AI, Claude on the Anthropic Messages API, and Sarvam AI.

  python adapter.py [port]      ->  http://127.0.0.1:<port>/v1   (default 18100)

Security & resilience:
  - Strict loopback Host header validation (DNS rebinding defense, SEC-16).
  - Optional bearer token authentication via ADAPTER_API_KEY env var (SEC-16).
  - Request body size cap (MAX_BODY_BYTES, default 20 MiB) and no shell=True (SEC-16).
  - Conversation-scoped bounded LRU caches for SIG/THINK under lock (AD-01).
  - Bounded concurrency semaphore, exponential backoff with jitter on 429/502/503/504,
    and guaranteed connection cleanup (M-11).
"""
from collections import OrderedDict
import hashlib
import hmac
import http.client
import json
import os
import random
import re
import shutil
import socket
import subprocess
import sys
import threading
import time
from itertools import chain
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HERE = os.path.dirname(os.path.abspath(__file__))
VERTEX_PROJECT = os.environ.get("VERTEX_PROJECT", "")
VERTEX_ACCOUNT = os.environ.get("VERTEX_ACCOUNT", "")
ANTHROPIC_KEY_FILE = os.environ.get("ANTHROPIC_KEY_FILE") or os.path.expanduser("~/.arcnave/anthropic_api_key")
SARVAM_KEY_FILE = os.environ.get("SARVAM_KEY_FILE") or os.path.expanduser("~/.arcnave/sarvam_api_key")
ADAPTER_API_KEY = os.environ.get("ADAPTER_API_KEY", "").strip()
MAX_BODY_BYTES = int(os.environ.get("ADAPTER_MAX_BODY_BYTES", str(20 * 1024 * 1024)))
MAX_CONCURRENT = max(1, int(os.environ.get("ADAPTER_MAX_CONCURRENT", "16")))
UPSTREAM_TIMEOUT_S = max(10, int(os.environ.get("ADAPTER_TIMEOUT_S", "900")))
MAX_RETRIES = max(1, int(os.environ.get("ADAPTER_MAX_RETRIES", "3")))
RETRY_STATUSES = frozenset({429, 502, 503, 504})

DUMMY_SIG = "skip_thought_signature_validator"
EFFORT = {"low": "low", "medium": "medium", "high": "high", "xhigh": "xhigh", "max": "max"}

_LOOPBACK_HOST_RE = re.compile(r"^(?:localhost|127\.0\.0\.1|\[::1\])(?::(\d{1,5}))?$", re.IGNORECASE)
_lock = threading.Lock()
_sem = threading.BoundedSemaphore(MAX_CONCURRENT)
_tok = {"v": None, "t": 0.0}


class BoundedLRU:
    """Thread-safe bounded OrderedDict LRU with TTL expiry (AD-01)."""

    def __init__(self, maxsize: int = 512, ttl_s: float = 7200.0):
        self.maxsize = max(1, int(maxsize))
        self.ttl_s = float(ttl_s)
        self._data: OrderedDict = OrderedDict()
        self._lock = threading.Lock()

    def _evict_expired(self, now: float) -> None:
        while self._data:
            k, (ts, _) = next(iter(self._data.items()))
            if now - ts > self.ttl_s:
                self._data.popitem(last=False)
            else:
                break

    def get(self, key, default=None):
        now = time.monotonic()
        with self._lock:
            self._evict_expired(now)
            item = self._data.get(key)
            if item is None:
                return default
            ts, val = item
            if now - ts > self.ttl_s:
                self._data.pop(key, None)
                return default
            self._data.move_to_end(key)
            return val

    def set(self, key, val) -> None:
        now = time.monotonic()
        with self._lock:
            self._evict_expired(now)
            self._data[key] = (now, val)
            self._data.move_to_end(key)
            while len(self._data) > self.maxsize:
                self._data.popitem(last=False)

    def clear(self) -> None:
        with self._lock:
            self._data.clear()

    def __len__(self) -> int:
        with self._lock:
            return len(self._data)


SIG = BoundedLRU(maxsize=512, ttl_s=7200.0)     # (conv_key, model, tool_call_id) -> extra_content
THINK = BoundedLRU(maxsize=512, ttl_s=7200.0)   # (conv_key, model, tool_use_id) -> [thinking blocks]


def is_loopback_host(host: str) -> bool:
    """Strict loopback Host header validator rejecting [::1]evil.com and missing Host (SEC-16)."""
    if not host or any(c.isspace() for c in host):
        return False
    m = _LOOPBACK_HOST_RE.match(host.strip())
    if not m:
        return False
    port_s = m.group(1)
    if port_s is not None:
        port = int(port_s)
        if not (1 <= port <= 65535):
            return False
    return True


def check_auth(headers, api_key: str = None) -> bool:
    """Validate optional Bearer / X-Api-Key auth using constant-time comparison (SEC-16)."""
    expected = ADAPTER_API_KEY if api_key is None else api_key
    if not expected:
        return True
    auth = (headers.get("Authorization") or "").strip()
    if auth.lower().startswith("bearer "):
        tok = auth[7:].strip()
        if tok and hmac.compare_digest(tok, expected):
            return True
    xkey = (headers.get("X-Api-Key") or "").strip()
    if xkey and hmac.compare_digest(xkey, expected):
        return True
    return False


def _flatten_text_content(content) -> str:
    if content is None:
        return ""
    if isinstance(content, str):
        return content
    if isinstance(content, list):
        parts = []
        for p in content:
            if isinstance(p, str):
                parts.append(p)
            elif isinstance(p, dict):
                if p.get("type") == "text":
                    parts.append(str(p.get("text") or ""))
                elif p.get("type") == "image_url":
                    parts.append("[image]")
        return "\n".join(parts)
    return str(content)


def conversation_key(body: dict, session_header: str = "") -> str:
    """Derive a stable per-conversation scope key so SIG/THINK never collide across chats (AD-01)."""
    if session_header and session_header.strip():
        return "hdr:" + session_header.strip()[:128]
    meta = body.get("metadata")
    if isinstance(meta, dict) and meta.get("session_id"):
        return "meta:" + str(meta["session_id"])[:128]
    if body.get("user"):
        return "usr:" + str(body["user"])[:128]
    # Fingerprint system + first user message (immutable prefix of a conversation)
    h = hashlib.sha256()
    msgs = body.get("messages") or []
    first_sys = next((_flatten_text_content(m.get("content")) for m in msgs if isinstance(m, dict) and m.get("role") == "system"), "")
    first_usr = next((_flatten_text_content(m.get("content")) for m in msgs if isinstance(m, dict) and m.get("role") == "user"), "")
    h.update(first_sys[:1024].encode("utf-8", "replace"))
    h.update(b"\x00")
    h.update(first_usr[:2048].encode("utf-8", "replace"))
    return "fp:" + h.hexdigest()[:24]


def log_usage(rec):
    try:
        with _lock, open(os.path.join(HERE, "adapter_usage.jsonl"), "a", encoding="utf-8") as f:
            f.write(json.dumps(rec) + "\n")
    except OSError:
        pass


def vertex_token():
    with _lock:
        if _tok["v"] and time.time() - _tok["t"] < 2400:
            return _tok["v"]
    gcloud = shutil.which("gcloud.cmd") if os.name == "nt" else shutil.which("gcloud")
    gcloud = gcloud or "gcloud"
    cmd = [gcloud, "auth", "print-access-token"]
    if VERTEX_ACCOUNT:
        cmd += ["--account", VERTEX_ACCOUNT]
    v = subprocess.run(cmd, capture_output=True, text=True, shell=False, timeout=60).stdout.strip()
    with _lock:
        _tok.update(v=v, t=time.time())
    return v


class FastFallbackHTTPS(http.client.HTTPSConnection):
    """RFC 8305 Happy Eyeballs v2 fallback so broken IPv6 doesn't stall connections."""

    def connect(self):
        infos = socket.getaddrinfo(self.host, self.port, type=socket.SOCK_STREAM)
        err = None
        for i, (fam, typ, proto, _, addr) in enumerate(infos):
            s = socket.socket(fam, typ, proto)
            s.settimeout(0.25 if i < len(infos) - 1 else self.timeout)
            try:
                s.connect(addr)
            except OSError as e:
                s.close()
                err = e
                continue
            s.settimeout(self.timeout)
            self.sock = self._context.wrap_socket(s, server_hostname=self.host)
            return
        raise err or OSError("no address for " + self.host)


def _request_with_retry(conn_factory, method: str, path: str, payload: bytes, headers: dict, max_retries: int = MAX_RETRIES):
    """Open an upstream HTTPS connection with exponential backoff + jitter on retryable 429/502/503/504 or transient OSError (M-11)."""
    last_err = None
    for attempt in range(max_retries):
        conn = None
        try:
            conn = conn_factory()
            conn.request(method, path, body=payload, headers=headers)
            resp = conn.getresponse()
            if resp.status in RETRY_STATUSES and attempt < max_retries - 1:
                body = resp.read()
                retry_after = resp.getheader("Retry-After")
                conn.close()
                conn = None
                delay = min(15.0, (0.5 * (2 ** attempt)) + random.uniform(0.0, 0.5))
                if retry_after:
                    try:
                        delay = min(30.0, max(0.1, float(retry_after)))
                    except ValueError:
                        pass
                time.sleep(delay)
                last_err = UpstreamError(resp.status, body)
                continue
            return conn, resp
        except (OSError, http.client.HTTPException, TimeoutError) as e:
            if conn is not None:
                try:
                    conn.close()
                except Exception:
                    pass
            last_err = e
            if attempt < max_retries - 1:
                time.sleep(min(15.0, (0.5 * (2 ** attempt)) + random.uniform(0.0, 0.5)))
                continue
            raise
    if isinstance(last_err, Exception):
        raise last_err
    raise UpstreamError(502, b'{"error":{"message":"upstream retry exhausted"}}')


def anthropic_key():
    env_k = os.environ.get("ANTHROPIC_API_KEY", "").strip()
    if env_k:
        return env_k
    with open(ANTHROPIC_KEY_FILE, encoding="utf-8") as f:
        return f.read().strip()


def sarvam_key():
    env_k = os.environ.get("SARVAM_API_KEY", "").strip()
    if env_k:
        return env_k
    with open(SARVAM_KEY_FILE, encoding="utf-8") as f:
        return f.read().strip()


def chunk(model, delta=None, finish=None, usage=None):
    d = {"id": "chatcmpl-t7", "object": "chat.completion.chunk", "model": model,
         "choices": [] if usage is not None and delta is None else [{"index": 0, "delta": delta or {}, "finish_reason": finish}]}
    if usage is not None:
        d["usage"] = usage
    return d


# ---------------------------------------------------------------- Gemini (Vertex OpenAI-compatible)
def gemini_body(body, conv_key: str = ""):
    b = dict(body)
    model_raw = str(b.get("model") or "")
    ck = conv_key or conversation_key(body)
    ctk = b.pop("chat_template_kwargs", None) or {}
    for k in ("thinking_token_budget", "vllm_xargs", "min_p", "top_k", "bad_words", "presence_penalty"):
        b.pop(k, None)
    b["reasoning_effort"] = "low" if ctk.get("enable_thinking") is False else EFFORT.get(ctk.get("reasoning_effort"), "medium")
    b["model"] = "google/" + model_raw if not model_raw.startswith("google/") else model_raw
    msgs = []
    for m in b.get("messages", []):
        if m.get("role") == "assistant" and m.get("tool_calls"):
            m = dict(m)
            tcs = []
            for i, tc in enumerate(m["tool_calls"]):
                tc = dict(tc)
                ec = SIG.get((ck, model_raw, tc.get("id")))
                if ec:
                    tc["extra_content"] = ec
                elif i == 0:
                    tc["extra_content"] = {"google": {"thought_signature": DUMMY_SIG}}
                tcs.append(tc)
            m["tool_calls"] = tcs
        msgs.append(m)
    b["messages"] = msgs
    return b


def gemini(handler, body, conv_key: str = ""):
    ck = conv_key or conversation_key(body)
    model_raw = str(body.get("model") or "")
    b = gemini_body(body, ck)
    t0 = time.time()
    path = f"/v1/projects/{VERTEX_PROJECT}/locations/global/endpoints/openapi/chat/completions"
    payload = json.dumps(b).encode()
    headers = {"Authorization": "Bearer " + vertex_token(), "Content-Type": "application/json"}
    conn, resp = _request_with_retry(
        lambda: FastFallbackHTTPS("aiplatform.googleapis.com", timeout=UPSTREAM_TIMEOUT_S),
        "POST", path, payload, headers,
    )
    try:
        if resp.status >= 400:
            return handler.send_err(resp.status, resp.read())
        usage = {}
        if not b.get("stream"):
            data = json.loads(resp.read())
            for tc in ((data.get("choices") or [{}])[0].get("message") or {}).get("tool_calls") or []:
                if tc.get("extra_content") and tc.get("id"):
                    SIG.set((ck, model_raw, tc["id"]), tc["extra_content"])
            usage = data.get("usage") or {}
            handler.send_json(data)
        else:
            handler.start_sse()
            buf = b""
            while True:
                c = resp.read1(65536)
                if not c:
                    break
                buf += c
                while b"\n" in buf:
                    line, buf = buf.split(b"\n", 1)
                    s = line.strip()
                    if s.startswith(b"data:") and s[5:].strip() != b"[DONE]":
                        try:
                            ev = json.loads(s[5:])
                            for ch in ev.get("choices") or []:
                                for tc in (ch.get("delta") or {}).get("tool_calls") or []:
                                    if tc.get("extra_content") and tc.get("id"):
                                        SIG.set((ck, model_raw, tc["id"]), tc["extra_content"])
                            usage = ev.get("usage") or usage
                        except Exception:
                            pass
                    handler.wfile.write(line + b"\n")
                handler.wfile.flush()
            if buf:
                handler.wfile.write(buf)
        log_usage({"model": model_raw, "t": round(time.time() - t0, 1), "usage": usage})
    finally:
        conn.close()


# ---------------------------------------------------------------- Sarvam (OpenAI-compatible)
def sarvam_body(body):
    b = dict(body)
    ctk = b.pop("chat_template_kwargs", None) or {}
    for k in ("thinking_token_budget", "vllm_xargs", "min_p", "top_k", "bad_words", "presence_penalty",
              "repetition_penalty", "stream_options"):
        b.pop(k, None)
    b["reasoning_effort"] = "low" if ctk.get("enable_thinking") is False else EFFORT.get(ctk.get("reasoning_effort"), "medium")
    msgs = []
    for m in b.get("messages", []):
        m = {k: v for k, v in m.items() if k not in ("reasoning",)}
        # sarvam-105b takes string content only (AD-01: flatten list-typed or non-string content cleanly)
        content = m.get("content")
        if isinstance(content, list):
            out = []
            for p in content:
                if isinstance(p, str):
                    out.append(p)
                elif isinstance(p, dict):
                    if p.get("type") == "text":
                        out.append(str(p.get("text") or ""))
                    elif p.get("type") == "image_url":
                        out.append("[image omitted: this model reads text only; use the page text]")
                    elif "text" in p:
                        out.append(str(p.get("text") or ""))
            m["content"] = "\n".join(out)
        elif content is None and m.get("role") in ("user", "system", "tool"):
            m["content"] = ""
        elif content is not None and not isinstance(content, str):
            m["content"] = str(content)
        msgs.append(m)
    b["messages"] = msgs
    return b


def sarvam(handler, body):
    b = sarvam_body(body)
    key = sarvam_key()
    t0 = time.time()
    payload = json.dumps(b).encode()
    headers = {"Authorization": "Bearer " + key, "api-subscription-key": key, "Content-Type": "application/json"}
    conn, resp = _request_with_retry(
        lambda: http.client.HTTPSConnection("api.sarvam.ai", timeout=UPSTREAM_TIMEOUT_S),
        "POST", "/v1/chat/completions", payload, headers,
    )
    try:
        if resp.status >= 400:
            return handler.send_err(resp.status, resp.read())
        usage = {}
        if not b.get("stream"):
            data = json.loads(resp.read())
            usage = data.get("usage") or {}
            handler.send_json(data)
        else:
            handler.start_sse()
            buf = b""
            while True:
                c = resp.read1(65536)
                if not c:
                    break
                buf += c
                while b"\n" in buf:
                    line, buf = buf.split(b"\n", 1)
                    s = line.strip()
                    if s.startswith(b"data:") and s[5:].strip() != b"[DONE]":
                        try:
                            usage = json.loads(s[5:]).get("usage") or usage
                        except Exception:
                            pass
                    handler.wfile.write(line + b"\n")
                handler.wfile.flush()
            if buf:
                handler.wfile.write(buf)
        log_usage({"model": body.get("model"), "t": round(time.time() - t0, 1), "usage": usage})
    finally:
        conn.close()


# ---------------------------------------------------------------- Claude (Anthropic Messages)
def parts_to_blocks(content):
    if content is None:
        return []
    if isinstance(content, str):
        return [{"type": "text", "text": content}] if content else []
    if not isinstance(content, (list, tuple)):
        s = str(content)
        return [{"type": "text", "text": s}] if s else []
    out = []
    for p in content:
        if isinstance(p, str):
            if p:
                out.append({"type": "text", "text": p})
            continue
        if not isinstance(p, dict):
            continue
        if p.get("type") == "text" and p.get("text"):
            out.append({"type": "text", "text": p["text"]})
        elif p.get("type") == "image_url":
            url = (p.get("image_url") or {}).get("url", "")
            if url.startswith("data:") and "," in url:
                head, data = url.split(",", 1)
                out.append({"type": "image", "source": {"type": "base64", "media_type": head[5:].split(";")[0], "data": data}})
            elif url:
                out.append({"type": "image", "source": {"type": "url", "url": url}})
    return out


def claude_body(body, conv_key: str = ""):
    ctk = body.get("chat_template_kwargs") or {}
    model_raw = str(body.get("model") or "")
    ck = conv_key or conversation_key(body)
    system, msgs = [], []

    def add(role, blocks):
        blocks = list(blocks)
        if not blocks:
            return
        if msgs and msgs[-1]["role"] == role:
            msgs[-1]["content"].extend(blocks)
        else:
            msgs.append({"role": role, "content": blocks})

    for m in body.get("messages", []):
        r = m.get("role")
        if r == "system":
            system.extend(parts_to_blocks(m.get("content")))
        elif r == "user":
            add("user", parts_to_blocks(m.get("content")))
        elif r == "assistant":
            blocks = []
            tcs = m.get("tool_calls") or []
            if tcs:
                cached = THINK.get((ck, model_raw, tcs[0].get("id")), [])
                blocks.extend(list(cached))
            blocks.extend(parts_to_blocks(m.get("content")))
            for tc in tcs:
                fn = tc.get("function") or {}
                try:
                    inp = json.loads(fn.get("arguments") or "{}")
                except Exception:
                    inp = {"_raw": fn.get("arguments")}
                blocks.append({"type": "tool_use", "id": tc.get("id"), "name": fn.get("name"),
                               "input": inp if isinstance(inp, dict) else {"value": inp}})
            add("assistant", blocks or [{"type": "text", "text": "(no text)"}])
        elif r == "tool":
            c = m.get("content")
            res = parts_to_blocks(c) if isinstance(c, list) else [{"type": "text", "text": str(c or "(empty)")}]
            add("user", [{"type": "tool_result", "tool_use_id": m.get("tool_call_id"), "content": res or "(empty)"}])
    if not msgs or msgs[0]["role"] != "user":
        msgs.insert(0, {"role": "user", "content": [{"type": "text", "text": "(start)"}]})
    msgs[-1]["content"][-1]["cache_control"] = {"type": "ephemeral"}
    b = {"model": model_raw, "max_tokens": int(body.get("max_tokens") or 32000), "messages": msgs, "stream": True}
    if system:
        t0 = system[0].get("text", "")
        k = t0.rfind("<environment>")
        if system[0].get("type") == "text" and k > 1024:
            system[0:1] = [{"type": "text", "text": t0[:k].rstrip()}, {"type": "text", "text": t0[k:]}]
            system[0]["cache_control"] = {"type": "ephemeral"}
        system[-1]["cache_control"] = {"type": "ephemeral"}
        b["system"] = system
    if body.get("tools"):
        b["tools"] = [{"name": t["function"]["name"], "description": t["function"].get("description", ""),
                       "input_schema": t["function"].get("parameters") or {"type": "object", "properties": {}},
                       "eager_input_streaming": True}
                      for t in body["tools"]]
        b["tool_choice"] = {"type": "auto"}
    if ctk.get("enable_thinking") is not False:
        b["thinking"] = {"type": "adaptive", "display": "summarized",
                         "block_binding": {"prefix_mismatch_behavior": "drop_block"}}
        b["output_config"] = {"effort": EFFORT.get(ctk.get("reasoning_effort"), "medium")}
    else:
        b["output_config"] = {"effort": "low"}
    return b


def claude_events(body, conv_key: str = ""):
    """Yields OpenAI chat-completion chunk dicts translated from the Anthropic stream."""
    ck = conv_key or conversation_key(body)
    model = str(body.get("model") or "")
    b = claude_body(body, ck)
    payload = json.dumps(b).encode()
    headers = {
        "x-api-key": anthropic_key(),
        "anthropic-version": "2023-06-01",
        "content-type": "application/json",
        "anthropic-beta": "thinking-binding-controls-2026-08-01",
    }
    conn, resp = _request_with_retry(
        lambda: FastFallbackHTTPS("api.anthropic.com", timeout=UPSTREAM_TIMEOUT_S),
        "POST", "/v1/messages", payload, headers,
    )
    try:
        if resp.status >= 400:
            raise UpstreamError(resp.status, resp.read())
        blocks, thinking, tool_ids, usage, stop = {}, [], [], {}, None
        buf = b""
        while True:
            c = resp.read1(65536)
            if not c:
                break
            buf += c
            while b"\n" in buf:
                line, buf = buf.split(b"\n", 1)
                s = line.strip()
                if not s.startswith(b"data:"):
                    continue
                ev = json.loads(s[5:])
                t = ev.get("type")
                if t == "message_start":
                    usage.update(ev["message"].get("usage") or {})
                elif t == "content_block_start":
                    cb = dict(ev["content_block"])
                    blocks[ev["index"]] = cb
                    if cb["type"] == "tool_use":
                        tool_ids.append(cb["id"])
                        yield chunk(model, {"tool_calls": [{"index": len(tool_ids) - 1, "id": cb["id"], "type": "function",
                                                            "function": {"name": cb["name"], "arguments": ""}}]})
                elif t == "content_block_delta":
                    d, cb = ev["delta"], blocks[ev["index"]]
                    if d["type"] == "text_delta":
                        yield chunk(model, {"content": d["text"]})
                    elif d["type"] == "thinking_delta":
                        cb["thinking"] = cb.get("thinking", "") + d["thinking"]
                        yield chunk(model, {"reasoning_content": d["thinking"]})
                    elif d["type"] == "signature_delta":
                        cb["signature"] = cb.get("signature", "") + d["signature"]
                    elif d["type"] == "input_json_delta":
                        yield chunk(model, {"tool_calls": [{"index": len(tool_ids) - 1,
                                                            "function": {"arguments": d["partial_json"]}}]})
                elif t == "content_block_stop":
                    cb = blocks.get(ev["index"]) or {}
                    if cb.get("type") in ("thinking", "redacted_thinking"):
                        thinking.append(cb)
                elif t == "message_delta":
                    stop = (ev.get("delta") or {}).get("stop_reason") or stop
                    usage.update(ev.get("usage") or {})
                elif t == "error":
                    raise UpstreamError(529, json.dumps(ev).encode())
    finally:
        conn.close()
    if tool_ids and thinking:
        THINK.set((ck, model, tool_ids[0]), thinking)
    fin = {"tool_use": "tool_calls", "max_tokens": "length"}.get(stop, "stop")
    yield chunk(model, {}, finish=fin)
    inp = int(usage.get("input_tokens") or 0)
    cr = int(usage.get("cache_read_input_tokens") or 0)
    cw = int(usage.get("cache_creation_input_tokens") or 0)
    out = int(usage.get("output_tokens") or 0)
    u = {"prompt_tokens": inp + cr + cw, "completion_tokens": out, "total_tokens": inp + cr + cw + out,
         "prompt_tokens_details": {"cached_tokens": cr}, "anthropic": {"input": inp, "cache_read": cr, "cache_write": cw}}
    yield chunk(model, usage=u)


class UpstreamError(Exception):
    def __init__(self, status, body):
        self.status, self.body = status, body


def claude(handler, body, conv_key: str = ""):
    t0 = time.time()
    usage = {}
    if body.get("stream"):
        gen = claude_events(body, conv_key)
        first = next(gen)                       # upstream errors raise here, before any 200 is sent
        handler.start_sse()
        for ev in chain([first], gen):
            if "usage" in ev:
                usage = ev["usage"]
            handler.wfile.write(b"data: " + json.dumps(ev).encode() + b"\n\n")
            handler.wfile.flush()
        handler.wfile.write(b"data: [DONE]\n\n")
    else:
        msg = {"role": "assistant", "content": "", "reasoning_content": ""}
        tcs, fin = {}, "stop"
        for ev in claude_events(body, conv_key):
            if "usage" in ev:
                usage = ev["usage"]
            for ch in ev.get("choices") or []:
                d = ch["delta"]
                msg["content"] += d.get("content") or ""
                msg["reasoning_content"] += d.get("reasoning_content") or ""
                for tc in d.get("tool_calls") or []:
                    slot = tcs.setdefault(tc["index"], {"id": None, "type": "function", "function": {"name": "", "arguments": ""}})
                    slot["id"] = tc.get("id") or slot["id"]
                    slot["function"]["name"] += (tc.get("function") or {}).get("name") or ""
                    slot["function"]["arguments"] += (tc.get("function") or {}).get("arguments") or ""
                fin = ch.get("finish_reason") or fin
        if tcs:
            msg["tool_calls"] = [tcs[i] for i in sorted(tcs)]
        handler.send_json({"id": "chatcmpl-t7", "object": "chat.completion", "model": body["model"],
                           "choices": [{"index": 0, "message": msg, "finish_reason": fin}], "usage": usage})
    log_usage({"model": body.get("model"), "t": round(time.time() - t0, 1), "usage": usage})


class H(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def _guard(self) -> bool:
        if not is_loopback_host(self.headers.get("Host") or ""):
            self.send_err(403, b'{"error":{"message":"forbidden host"}}')
            return False
        if not check_auth(self.headers):
            self.send_err(401, b'{"error":{"message":"unauthorized"}}')
            return False
        return True

    def send_json(self, obj, status=200):
        data = json.dumps(obj).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()
        self.wfile.write(data)

    def send_err(self, status, raw):
        if isinstance(raw, str):
            raw = raw.encode("utf-8", "replace")
        log_usage({"error": status, "body": raw[:1500].decode("utf-8", "replace")})
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()
        self.wfile.write(raw)

    def start_sse(self):
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()

    def do_GET(self):
        if not self._guard():
            return
        if self.path in ("/livez", "/health"):
            return self.send_json({"ok": True})
        self.send_json({"object": "list", "data": [
            {"id": "gemini-3.8-flash", "object": "model", "max_input_tokens": 1048576},
            {"id": "gemini-4-neon", "object": "model", "max_input_tokens": 1048576},
            {"id": "claude-haiku-5-5", "object": "model", "max_input_tokens": 1000000},
            {"id": "claude-sonnet-5-5", "object": "model", "max_input_tokens": 1000000},
            {"id": "claude-opus-5-5", "object": "model", "max_input_tokens": 1000000},
            {"id": "sarvam-105b", "object": "model", "max_input_tokens": 128000}]})

    def do_POST(self):
        if not self._guard():
            return
        try:
            clen = int(self.headers.get("Content-Length") or 0)
        except ValueError:
            return self.send_err(400, b'{"error":{"message":"invalid content-length"}}')
        if clen < 0 or clen > MAX_BODY_BYTES:
            return self.send_err(413, b'{"error":{"message":"request body too large"}}')
        raw_body = self.rfile.read(clen)
        try:
            body = json.loads(raw_body)
        except Exception:
            return self.send_err(400, b'{"error":{"message":"invalid json"}}')
        if not isinstance(body, dict):
            return self.send_err(400, b'{"error":{"message":"json object required"}}')

        acquired = _sem.acquire(timeout=30.0)
        if not acquired:
            return self.send_err(503, b'{"error":{"message":"adapter concurrency limit reached"}}')
        try:
            sess_hdr = self.headers.get("X-Session-Id") or self.headers.get("X-Conversation-Id") or ""
            ck = conversation_key(body, sess_hdr)
            model = str(body.get("model") or "")
            if model.startswith("gemini"):
                gemini(self, body, ck)
            elif model.startswith("sarvam"):
                sarvam(self, body)
            else:
                claude(self, body, ck)
        except UpstreamError as e:
            self.send_err(e.status, e.body)
        except TimeoutError as e:
            self.send_err(504, json.dumps({"error": {"message": "upstream timeout: " + str(e)}}).encode())
        except Exception as e:
            log_usage({"error": "adapter", "detail": repr(e)})
            try:
                self.send_err(502, json.dumps({"error": {"message": "adapter: " + repr(e)}}).encode())
            except Exception:
                pass
        finally:
            _sem.release()


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 18100
    ThreadingHTTPServer(("127.0.0.1", port), H).serve_forever()
