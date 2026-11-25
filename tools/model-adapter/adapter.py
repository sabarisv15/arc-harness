"""T7 test-bench adapter (not product code): lets the Arcnave harness (OpenAI chat-completions client, vLLM-style
fields) talk to Gemini on Vertex AI and to Claude on the Anthropic Messages API.

  python adapter.py [port]      ->  http://127.0.0.1:<port>/v1   (default 18100)

Model routing by the request's "model":
  gemini-*  -> Vertex AI OpenAI-compatible endpoint (location global). Gemini 3 returns a thought_signature with each
               function call and rejects the next request without it (Google, "Thought signatures":
               ai.google.dev/gemini-api/docs/thought-signatures; OpenAI compat: extra_content.google.thought_signature).
               The harness drops unknown fields, so signatures are kept here by tool-call id and put back. A call with
               no stored signature gets Google's documented dummy value. Access token from gcloud, refreshed.
  claude-*  -> Anthropic Messages API, streamed. Prompt caching (cache_control on the system prompt and the last block,
               Anthropic prompt-caching docs); adaptive thinking + output_config.effort; thinking blocks of a tool-use
               turn are kept by tool_use id and sent back (Anthropic: "extended thinking with tool use").
  sarvam-*  -> Sarvam AI chat completions (api.sarvam.ai/v1/chat/completions, OpenAI-compatible; docs.sarvam.ai
               api-reference-docs/chat/chat-completions): passed through with vLLM fields dropped, reasoning_effort
               mapped, the harness's "reasoning" history field dropped. Key in ~/.arcnave/sarvam_api_key (2026-11-10).
vLLM-only fields (chat_template_kwargs, thinking_token_budget, vllm_xargs, min_p, top_k, bad_words) are dropped;
chat_template_kwargs.reasoning_effort / enable_thinking are mapped. Usage per call goes to adapter_usage.jsonl.
"""
import http.client, json, os, subprocess, sys, threading, time
from itertools import chain
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HERE = os.path.dirname(os.path.abspath(__file__))
# 2026-11-21 owner: "vertex la gemini neon ah connect panu app kuda" -> project/account from the environment (same
# lines as the jury server's adapter); gemini-4-neon is refused on the arcnave15 project (403 "eligible paid billing
# account"), so the desktop runs it with VERTEX_PROJECT=arcnave-model-1112 VERTEX_ACCOUNT=sabarisv06@gmail.com
VERTEX_PROJECT = os.environ.get("VERTEX_PROJECT", "project-8bcf740a-a7bd-4aea-974")
VERTEX_ACCOUNT = os.environ.get("VERTEX_ACCOUNT", "arcnave15@gmail.com")
# 2026-11-21 owner: a separate key for the desktop app (the jury server keeps the old one) -> path from the
# environment, same line as the jury server's adapter
ANTHROPIC_KEY_FILE = os.environ.get("ANTHROPIC_KEY_FILE") or os.path.expanduser("~/.arcnave/anthropic_api_key")
SARVAM_KEY_FILE = os.path.expanduser("~/.arcnave/sarvam_api_key")
DUMMY_SIG = "skip_thought_signature_validator"
EFFORT = {"low": "low", "medium": "medium", "high": "high", "xhigh": "xhigh", "max": "max"}   # 2026-11-15: 5.5 models take xhigh; 2026-11-25 the app's Max effort = "max"

SIG = {}      # gemini tool_call id -> extra_content
THINK = {}    # claude first tool_use id of a turn -> [thinking blocks]
_lock = threading.Lock()
_tok = {"v": None, "t": 0.0}


def log_usage(rec):
    with _lock, open(os.path.join(HERE, "adapter_usage.jsonl"), "a", encoding="utf-8") as f:
        f.write(json.dumps(rec) + "\n")


def vertex_token():
    with _lock:
        if _tok["v"] and time.time() - _tok["t"] < 2400:
            return _tok["v"]
    v = subprocess.run(["gcloud", "auth", "print-access-token", "--account", VERTEX_ACCOUNT], capture_output=True,
                       text=True, shell=(os.name == "nt"), timeout=60).stdout.strip()
    with _lock:
        _tok.update(v=v, t=time.time())
    return v


class FastFallbackHTTPS(http.client.HTTPSConnection):
    """2026-11-21 bug from the desktop logs: on the owner's network IPv6 is broken, Python tries the IPv6 address
    first and each new Anthropic connection waited 21 s for its timeout before IPv4 (0.08 s). Fix after RFC 8305
    "Happy Eyeballs v2" (what curl and browsers do): every address but the last gets the RFC's 250 ms Connection
    Attempt Delay, then the next one is tried; the last gets the full timeout."""

    def connect(self):
        import socket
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


def anthropic_key():
    with open(ANTHROPIC_KEY_FILE, encoding="utf-8") as f:
        return f.read().strip()


def chunk(model, delta=None, finish=None, usage=None):
    d = {"id": "chatcmpl-t7", "object": "chat.completion.chunk", "model": model,
         "choices": [] if usage is not None and delta is None else [{"index": 0, "delta": delta or {}, "finish_reason": finish}]}
    if usage is not None:
        d["usage"] = usage
    return d


# ---------------------------------------------------------------- Gemini (Vertex OpenAI-compatible)
def gemini_body(body):
    b = dict(body)
    ctk = b.pop("chat_template_kwargs", None) or {}
    for k in ("thinking_token_budget", "vllm_xargs", "min_p", "top_k", "bad_words", "presence_penalty"):
        b.pop(k, None)
    b["reasoning_effort"] = "low" if ctk.get("enable_thinking") is False else EFFORT.get(ctk.get("reasoning_effort"), "medium")
    b["model"] = "google/" + b["model"]
    msgs = []
    for m in b.get("messages", []):
        if m.get("role") == "assistant" and m.get("tool_calls"):
            m = dict(m)
            tcs = []
            for i, tc in enumerate(m["tool_calls"]):
                tc = dict(tc)
                ec = SIG.get(tc.get("id"))
                if ec:
                    tc["extra_content"] = ec
                elif i == 0:
                    tc["extra_content"] = {"google": {"thought_signature": DUMMY_SIG}}
                tcs.append(tc)
            m["tool_calls"] = tcs
        msgs.append(m)
    b["messages"] = msgs
    return b


def gemini(handler, body):
    b = gemini_body(body)
    t0 = time.time()
    conn = FastFallbackHTTPS("aiplatform.googleapis.com", timeout=900)   # same 21 s IPv6 wait, measured 2026-11-21
    path = f"/v1/projects/{VERTEX_PROJECT}/locations/global/endpoints/openapi/chat/completions"
    conn.request("POST", path, body=json.dumps(b).encode(), headers={
        "Authorization": "Bearer " + vertex_token(), "Content-Type": "application/json"})
    resp = conn.getresponse()
    if resp.status >= 400:
        return handler.send_err(resp.status, resp.read())
    usage = {}
    if not b.get("stream"):
        data = json.loads(resp.read())
        for tc in ((data.get("choices") or [{}])[0].get("message") or {}).get("tool_calls") or []:
            if tc.get("extra_content") and tc.get("id"):
                SIG[tc["id"]] = tc["extra_content"]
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
                                    SIG[tc["id"]] = tc["extra_content"]
                        usage = ev.get("usage") or usage
                    except Exception:
                        pass
                handler.wfile.write(line + b"\n")
            handler.wfile.flush()
        if buf:
            handler.wfile.write(buf)
    conn.close()
    log_usage({"model": body.get("model"), "t": round(time.time() - t0, 1), "usage": usage})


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
        # sarvam-105b takes string content only (probed 2026-11-10: text-part lists and image parts -> 400 "Input
        # should be a valid string"): text parts are joined, images become a one-line note
        if isinstance(m.get("content"), list):
            out = []
            for p in m["content"]:
                if p.get("type") == "text":
                    out.append(p.get("text") or "")
                elif p.get("type") == "image_url":
                    out.append("[image omitted: this model reads text only; use the page text]")
            m["content"] = "\n".join(out)
        msgs.append(m)
    b["messages"] = msgs
    return b


def sarvam(handler, body):
    b = sarvam_body(body)
    with open(SARVAM_KEY_FILE, encoding="utf-8") as f:
        key = f.read().strip()
    t0 = time.time()
    conn = http.client.HTTPSConnection("api.sarvam.ai", timeout=900)
    conn.request("POST", "/v1/chat/completions", body=json.dumps(b).encode(), headers={
        "Authorization": "Bearer " + key, "api-subscription-key": key, "Content-Type": "application/json"})
    resp = conn.getresponse()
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
    conn.close()
    log_usage({"model": body.get("model"), "t": round(time.time() - t0, 1), "usage": usage})


# ---------------------------------------------------------------- Claude (Anthropic Messages)
def parts_to_blocks(content):
    if content is None:
        return []
    if isinstance(content, str):
        return [{"type": "text", "text": content}] if content else []
    out = []
    for p in content:
        if p.get("type") == "text" and p.get("text"):
            out.append({"type": "text", "text": p["text"]})
        elif p.get("type") == "image_url":
            url = (p.get("image_url") or {}).get("url", "")
            if url.startswith("data:"):
                head, data = url.split(",", 1)
                out.append({"type": "image", "source": {"type": "base64", "media_type": head[5:].split(";")[0], "data": data}})
            else:
                out.append({"type": "image", "source": {"type": "url", "url": url}})
    return out


def claude_body(body):
    ctk = body.get("chat_template_kwargs") or {}
    system, msgs = [], []

    def add(role, blocks):
        if not blocks:
            return
        if msgs and msgs[-1]["role"] == role:
            msgs[-1]["content"].extend(blocks)
        else:
            msgs.append({"role": role, "content": list(blocks)})

    for m in body.get("messages", []):
        r = m.get("role")
        if r == "system":
            system += parts_to_blocks(m.get("content"))
        elif r == "user":
            add("user", parts_to_blocks(m.get("content")))
        elif r == "assistant":
            blocks = []
            tcs = m.get("tool_calls") or []
            if tcs:
                blocks += THINK.get(tcs[0].get("id"), [])
            blocks += parts_to_blocks(m.get("content"))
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
    b = {"model": body["model"], "max_tokens": int(body.get("max_tokens") or 32000), "messages": msgs, "stream": True}
    if system:
        # 2026-11-15 (desktop app on Haiku): a new chat's first call had 0% cached because the static rules and this
        # chat's <environment> block (moved to the end by the harness) were one block with the breakpoint after both.
        # Anthropic prompt caching: static content first, a breakpoint at the end of it. Split there and mark both.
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
                       # 2026-11-15 (desktop app on Haiku): a write tool call with a whole file came as one burst after
                       # ~70 s of nothing on screen; Anthropic fine-grained tool streaming streams the input as it is
                       # generated (the harness parses the arguments and reports bad JSON as a tool error)
                       "eager_input_streaming": True}
                      for t in body["tools"]]
        b["tool_choice"] = {"type": "auto"}
    if ctk.get("enable_thinking") is not False:   # no sampling params: the 5.5 models reject temperature
        # harness context editing (tool-result clearing, compaction) changes earlier messages; a kept thinking block
        # whose prefix changed is dropped instead of failing (the API's own error names this setting)
        b["thinking"] = {"type": "adaptive", "display": "summarized",   # 2026-11-15: default "omitted" = long blank pause
                         "block_binding": {"prefix_mismatch_behavior": "drop_block"}}
        b["output_config"] = {"effort": EFFORT.get(ctk.get("reasoning_effort"), "medium")}
    else:
        # 2026-11-25: a no-think call (chat titles). Opus 5.5 and Sonnet 5.5 refuse thinking "disabled" (400); the
        # Claude API docs give lower effort as the control, so a no-think call runs adaptive at effort low
        b["output_config"] = {"effort": "low"}
    return b


def claude_events(body):
    """Yields OpenAI chat-completion chunk dicts translated from the Anthropic stream."""
    b = claude_body(body)
    model = body["model"]
    conn = FastFallbackHTTPS("api.anthropic.com", timeout=900)
    conn.request("POST", "/v1/messages", body=json.dumps(b).encode(), headers={
        "x-api-key": anthropic_key(), "anthropic-version": "2023-06-01", "content-type": "application/json",
        "anthropic-beta": "thinking-binding-controls-2026-08-01"})
    resp = conn.getresponse()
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
    conn.close()
    if tool_ids and thinking:
        THINK[tool_ids[0]] = thinking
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


def claude(handler, body):
    t0 = time.time()
    usage = {}
    if body.get("stream"):
        gen = claude_events(body)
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
        for ev in claude_events(body):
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

    def send_json(self, obj, status=200):
        data = json.dumps(obj).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def send_err(self, status, raw):
        log_usage({"error": status, "body": raw[:1500].decode("utf-8", "replace")})
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def start_sse(self):
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()

    def do_GET(self):
        # context windows for the harness's auto-compaction: Claude from the Anthropic Models API (max_input_tokens,
        # read 2026-11-04: Haiku 5.5 = 1,000,000); Gemini: Vertex does not report it, 1,048,576 = Google's Gemini Flash limit
        self.send_json({"object": "list", "data": [
            {"id": "gemini-3.8-flash", "object": "model", "max_input_tokens": 1048576},
            # 2026-11-21: Gemini 4 Neon on Vertex; window not checked here, Gemini Flash's 1,048,576 assumed
            {"id": "gemini-4-neon", "object": "model", "max_input_tokens": 1048576},
            {"id": "claude-haiku-5-5", "object": "model", "max_input_tokens": 1000000},
            {"id": "claude-sonnet-5-5", "object": "model", "max_input_tokens": 1000000},
            # 2026-11-25 app model picker: Opus 5.5 (Claude API skill models table: 1M context)
            {"id": "claude-opus-5-5", "object": "model", "max_input_tokens": 1000000},
            # Sarvam docs (chat completions): sarvam-105b 128K context
            {"id": "sarvam-105b", "object": "model", "max_input_tokens": 128000}]})

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers.get("Content-Length") or 0)))
        try:
            if body.get("model", "").startswith("gemini"):
                gemini(self, body)
            elif body.get("model", "").startswith("sarvam"):
                sarvam(self, body)
            else:
                claude(self, body)
        except UpstreamError as e:
            self.send_err(e.status, e.body)
        except Exception as e:
            log_usage({"error": "adapter", "detail": repr(e)})
            try:
                self.send_err(502, json.dumps({"error": {"message": "adapter: " + repr(e)}}).encode())
            except Exception:
                pass


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 18100
    ThreadingHTTPServer(("127.0.0.1", port), H).serve_forever()
