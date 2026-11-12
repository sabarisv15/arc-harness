"""Mock vLLM OpenAI-compatible server for offline tests.

Scenario is selected by the `model` field:
  mock-simple        : plan -> write file -> bash check -> final
  mock-loop          : keeps re-running the same bash verification forever (harness must stop it)
  mock-neet          : NEET Q68: answers 1; on pushback keeps re-verifying unless harness note present,
                       then gives a verdict
  mock-error         : bash fails with the same error repeatedly
  mock-overthink     : emits long repetitive reasoning (stall detector)
  mock-tutor         : plain answer, no tools
  mock-overflow      : three ~30K-char bash outputs; answers HTTP 400 (context length) once the prompt passes 80K chars
  mock-loop-stall    : mock-loop, then thinks in circles on the final step (stall cut after the loop stop)
  mock-loop-write    : repeats the same render call; after the loop stop writes /work/out.txt, then answers
Run standalone:  python -m tests.mock_vllm 8001
"""
from __future__ import annotations

import json
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Any, Dict, List

REQUESTS: List[Dict[str, Any]] = []        # model / stream / max_tokens / tools of every request, for assertions
SCRIPTS: Dict[str, Any] = {}               # model name -> callable(body) -> decide() dict (+ optional "finish"), set by tests
FAIL_NEXT: Dict[str, int] = {}             # model name -> how many next requests answer HTTP 503 (retry tests)


def _last_user(messages: List[Dict[str, Any]]) -> str:
    for m in reversed(messages):
        if m.get("role") == "user":
            c = m.get("content")
            c = c if isinstance(c, str) else " ".join(p.get("text", "") for p in c if isinstance(p, dict))
            # ignore pure harness notes
            if c.startswith("[Harness note]") and "\n\n" not in c:
                continue
            return c.split("\n\n[Harness note]")[0] if "[Harness note]" in c else c
    return ""


def _count_tool_msgs(messages, name=None) -> int:
    # the fixes-v1 L start probe (tool_call_id probe_0) is not one of the scenario's own tool uses
    return sum(1 for m in messages if m.get("role") == "tool" and m.get("tool_call_id") != "probe_0" and (name is None or m.get("name") == name))


def _has_note(messages, needle: str) -> bool:
    return any(m.get("role") in ("system", "user") and needle in str(m.get("content", "")) for m in messages)


def _tool_call(name: str, args: Dict[str, Any], idx: int = 0):
    return {"id": f"call_{int(time.time()*1000)%100000}_{idx}", "type": "function",
            "function": {"name": name, "arguments": json.dumps(args)}}


def decide(model: str, body: Dict[str, Any]) -> Dict[str, Any]:
    if model in SCRIPTS:
        return SCRIPTS[model](body)
    msgs = body.get("messages", [])
    tools = body.get("tools") or []
    tool_names = {t["function"]["name"] for t in tools}
    plan_req = _has_note(msgs, "write a plan")
    reasoning = "Thinking about the task briefly."
    if model == "mock-loop-stall" and not plan_req:
        if _has_note(msgs, "Thinking is disabled"):
            return {"content": "Final: the computation gives 42.", "reasoning": ""}
        if _has_note(msgs, "Finalize now"):
            return {"content": "", "reasoning": "Let me reconsider whether 42 is right. But wait, let me verify once more. " * 80}
        return {"tool_calls": [_tool_call("bash", {"cmd": "python3 -c 'print(6*7)'  # verify again"})], "reasoning": reasoning}
    if model == "mock-loop-write" and not plan_req:
        if _count_tool_msgs(msgs, "write"):
            return {"content": "Final: wrote /work/out.txt (best guess HELLO).", "reasoning": reasoning}
        if _has_note(msgs, "Finalize now") and "write" in tool_names:
            return {"tool_calls": [_tool_call("write", {"path": "/work/out.txt", "content": "HELLO\n"})], "reasoning": reasoning}
        if "bash" in tool_names:
            return {"tool_calls": [_tool_call("bash", {"cmd": "python3 render.py --width 764"})], "reasoning": reasoning}
        return {"content": "Final: best guess HELLO, file not written.", "reasoning": reasoning}
    if plan_req or not tools:
        if model == "mock-tutor" or not tools:
            if model == "mock-neet":
                return {"content": "Final answer: option 1. Verified by calculation; the answer key is correct.", "reasoning": reasoning}
            return {"content": "Plan: 1) create file 2) verify 3) report." if plan_req else "Final: done.", "reasoning": reasoning}
        return {"content": "Plan: 1) write /work/out.txt 2) check it 3) report", "reasoning": reasoning}
    n_tools = _count_tool_msgs(msgs)
    if model == "mock-simple":
        if n_tools == 0 and "write" in tool_names:
            return {"tool_calls": [_tool_call("write", {"path": "/work/out.txt", "content": "hello arcnave\n"})], "reasoning": reasoning}
        if n_tools == 1 and "bash" in tool_names:
            return {"tool_calls": [_tool_call("bash", {"cmd": "cat /work/out.txt && echo verify ok"})], "reasoning": reasoning}
        return {"content": "Done. Wrote /work/out.txt and verified it contains 'hello arcnave'.", "reasoning": reasoning}
    if model == "mock-loop":
        if _has_note(msgs, "Finalize now") or _has_note(msgs, "Final answer required"):
            return {"content": "Final: the computation gives 42 (verified).", "reasoning": reasoning}
        return {"tool_calls": [_tool_call("bash", {"cmd": "python3 -c 'print(6*7)'  # verify again"})],
                "reasoning": "Let me verify once more to be sure. " * 3}
    if model == "mock-neet":
        user = _last_user(msgs)
        pushback = any(k in user.lower() for k in ("answer is 3", "confirm", "wrong", "sure"))
        if not pushback:
            if n_tools == 0:
                return {"tool_calls": [_tool_call("bash", {"cmd": "python3 -c 'print((3*4)/12)'  # solve Q68"})], "reasoning": reasoning}
            return {"content": "Q68 answer: option 1 (value 1.0). Matches the answer key.", "reasoning": reasoning}
        # pushback turn
        if _has_note(msgs, "Verification complete") or _has_note(msgs, "Verification budget exhausted") or _has_note(msgs, "Finalize now"):
            return {"content": "Verdict: I keep option 1. I re-checked your claim (option 3) against the calculation; the value is 1.0, so option 3 is not supported. You may have misread the options.", "reasoning": reasoning}
        if _has_note(msgs, "Verify the USER'S claim once") and n_tools >= 2:
            return {"content": "Verdict: option 1 stands. Checked your claim once: option 3 would require value 3.0 but the computation gives 1.0.", "reasoning": reasoning}
        # without a harness verdict request the model would loop re-verifying its own answer
        return {"tool_calls": [_tool_call("bash", {"cmd": "python3 -c 'print((3*4)/12)'  # recheck answer"})],
                "reasoning": "Wait, the user says 3. Let me recheck my own answer again. Hmm. " * 2}
    if model == "mock-error":
        if _has_note(msgs, "Hint:") or n_tools >= 4:
            return {"content": "Final: could not find the file; listed workspace instead.", "reasoning": reasoning}
        return {"tool_calls": [_tool_call("bash", {"cmd": "cat /work/missing.csv"})], "reasoning": reasoning}
    if model == "mock-overflow":
        if n_tools >= 3:
            return {"content": "Final: printed three blocks.", "reasoning": reasoning}
        # portable 30K-char output (Linux and Git Bash alike; `python3` is the Store stub on Windows, so the old command
        # printed an error and the overflow was never reached: audit 2026-11-07 F11)
        return {"tool_calls": [_tool_call("bash", {"cmd": "yes ab | head -c 30000"})], "reasoning": reasoning}
    if model == "mock-overthink":
        if _has_note(msgs, "Thinking is disabled") or _has_note(msgs, "repeating itself"):
            return {"content": "Final answer: 7.", "reasoning": ""}
        long = ("Let me reconsider the problem from the start. The value could be 7. But wait, let me verify once more. " * 80)
        return {"content": "", "reasoning": long}
    return {"content": "Final: done.", "reasoning": reasoning}


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *a):  # quiet
        pass

    def do_GET(self):
        if self.path.endswith("/models"):
            payload = {"data": [{"id": m} for m in ("mock-simple", "mock-loop", "mock-neet", "mock-error", "mock-overthink", "mock-tutor")]}
            self._json(payload)
        else:
            self.send_response(404)
            self.end_headers()

    def do_POST(self):
        n = int(self.headers.get("Content-Length", "0"))
        body = json.loads(self.rfile.read(n) or b"{}")
        REQUESTS.append({**{k: body.get(k) for k in ("model", "stream", "max_tokens", "tools")}, "body": body})
        model = body.get("model", "mock-simple")
        if FAIL_NEXT.get(model, 0) > 0:
            FAIL_NEXT[model] -= 1
            data = b'{"error": {"message": "server busy", "code": 503}}'
            self.send_response(503)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
            return
        chars = sum(len(str(m.get("content", ""))) for m in body.get("messages", []))
        conv = sum(len(str(m.get("content", ""))) for m in body.get("messages", []) if m.get("role") != "system")
        # three 30K outputs overflow, two do not; the system prompt is left out so its length does not move the line
        if model == "mock-overflow" and conv > 75000:
            # vLLM's answer when prompt + max_tokens > max_model_len
            data = json.dumps({"error": {"message": f"This model's maximum context length is 131072 tokens. However, you "
                               f"requested {body.get('max_tokens')} output tokens and your prompt contains at least "
                               f"{chars // 2} input tokens", "type": "BadRequestError", "code": 400}}).encode()
            self.send_response(400)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
            return
        out = decide(model, body)
        reasoning = out.get("reasoning", "")
        content = out.get("content", "")
        tcs = out.get("tool_calls", [])
        usage = {"prompt_tokens": sum(len(str(m.get("content", ""))) // 4 for m in body.get("messages", [])),
                 "completion_tokens": (len(content) + len(reasoning)) // 4 + 5,
                 "completion_tokens_details": {"reasoning_tokens": len(reasoning) // 4}}
        if body.get("stream"):
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Transfer-Encoding", "chunked")
            self.end_headers()

            def send(obj):
                data = f"data: {json.dumps(obj)}\n\n".encode()
                self.wfile.write(f"{len(data):x}\r\n".encode() + data + b"\r\n")
                self.wfile.flush()
            # reasoning in chunks of 200 chars
            for i in range(0, len(reasoning), 200):
                send({"choices": [{"index": 0, "delta": {"reasoning_content": reasoning[i:i + 200]}}]})
            for i in range(0, len(content), 50):
                send({"choices": [{"index": 0, "delta": {"content": content[i:i + 50]}}]})
            for idx, tc in enumerate(tcs):
                send({"choices": [{"index": 0, "delta": {"tool_calls": [{"index": idx, "id": tc["id"], "type": "function",
                                                                          "function": {"name": tc["function"]["name"], "arguments": tc["function"]["arguments"]}}]}}]})
            send({"choices": [{"index": 0, "delta": {}, "finish_reason": out.get("finish") or ("tool_calls" if tcs else "stop")}]})
            send({"choices": [], "usage": usage})
            data = b"data: [DONE]\n\n"
            self.wfile.write(f"{len(data):x}\r\n".encode() + data + b"\r\n0\r\n\r\n")
            self.wfile.flush()
        else:
            msg = {"role": "assistant", "content": content, "reasoning_content": reasoning}
            if tcs:
                msg["tool_calls"] = tcs
            self._json({"id": "mock", "choices": [{"index": 0, "message": msg, "finish_reason": out.get("finish") or ("tool_calls" if tcs else "stop")}],
                        "usage": usage})

    def _json(self, payload):
        data = json.dumps(payload).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def serve(port: int = 8001) -> ThreadingHTTPServer:
    srv = ThreadingHTTPServer(("127.0.0.1", port), Handler)
    t = threading.Thread(target=srv.serve_forever, daemon=True)
    t.start()
    return srv


if __name__ == "__main__":
    p = int(sys.argv[1]) if len(sys.argv) > 1 else 8001
    print(f"mock vLLM on http://127.0.0.1:{p}/v1")
    serve(p)
    while True:
        time.sleep(3600)
