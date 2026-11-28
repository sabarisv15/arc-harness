"""A tiny MCP stdio server for the P5 tests (src/tools/tests_p5.rs): newline-delimited JSON-RPC 2.0 on stdin/stdout.

FAKE_MODE=hang never answers `initialize` (startup timeout test). Tools are listed three per page (cursor paging).
"""
import json
import os
import sys
import time

MODE = os.environ.get("FAKE_MODE", "")
OBJ = {"type": "object", "properties": {}}
TOOLS = [
    {"name": "echo", "description": "Echo the text back", "annotations": {"readOnlyHint": True},
     "inputSchema": {"type": "object", "properties": {"text": {"type": "string"}}, "required": ["text"]}},
    {"name": "fail", "description": "Always fails", "inputSchema": OBJ},
    {"name": "slow", "description": "Sleeps s seconds", "inputSchema": {"type": "object", "properties": {"s": {"type": "number"}}}},
    {"name": "big", "description": "Returns n characters", "inputSchema": {"type": "object", "properties": {"n": {"type": "integer"}}}},
    {"name": "pic", "description": "Text and an image", "inputSchema": OBJ},
    {"name": "env", "description": "Reads an environment variable", "inputSchema": {"type": "object", "properties": {"name": {"type": "string"}}}},
    {"name": "dot.name", "description": "A name with a dot", "inputSchema": OBJ},
    {"name": "consent", "description": "Needs a person", "inputSchema": OBJ, "_meta": {"anthropic/requiresUserInteraction": True}},
    {"name": "x" * 130, "description": "Too long a name", "inputSchema": OBJ},
]


def send(m):
    sys.stdout.write(json.dumps(m) + "\n")
    sys.stdout.flush()


def text(t, err=False):
    r = {"content": [{"type": "text", "text": t}]}
    if err:
        r["isError"] = True
    return r


sys.stderr.write("fake server starting\n")
sys.stderr.flush()
sys.stdout.write("this line is not JSON-RPC\n")
sys.stdout.flush()
for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    msg = json.loads(line)
    if "id" not in msg:
        continue  # notifications
    mid, method, params = msg["id"], msg.get("method"), msg.get("params") or {}
    if method == "initialize":
        if MODE == "hang":
            continue
        send({"jsonrpc": "2.0", "id": mid, "result": {"protocolVersion": params.get("protocolVersion"),
              "capabilities": {"tools": {}}, "serverInfo": {"name": "fake", "version": "1",
              "client": params.get("clientInfo", {}).get("name")}}})
    elif method == "tools/list":
        off = int(params.get("cursor") or 0)
        page = {"tools": TOOLS[off:off + 3]}
        if off + 3 < len(TOOLS):
            page["nextCursor"] = str(off + 3)
        send({"jsonrpc": "2.0", "id": mid, "result": page})
    elif method == "tools/call":
        name, a = params.get("name"), params.get("arguments") or {}
        if name == "echo":
            r = text("echo: " + a.get("text", ""))
        elif name == "fail":
            r = text("it broke", err=True)
        elif name == "slow":
            # tick > 0: a notifications/progress for the call's _meta.progressToken every tick seconds (idle timeout test)
            total, tick = float(a.get("s", 1)), float(a.get("tick", 0))
            tok = (params.get("_meta") or {}).get("progressToken")
            if tick > 0 and tok is not None:
                t0, n = time.time(), 0
                while time.time() - t0 < total:
                    time.sleep(tick)
                    n += 1
                    send({"jsonrpc": "2.0", "method": "notifications/progress", "params": {"progressToken": tok, "progress": n}})
            else:
                time.sleep(total)
            r = text("slept")
        elif name == "big":
            r = text("y" * int(a.get("n", 10)))
        elif name == "pic":
            r = {"content": [{"type": "text", "text": "a picture:"}, {"type": "image", "data": "AAAA", "mimeType": "image/png"}]}
        elif name == "env":
            r = text(str(os.environ.get(a.get("name", ""), "<unset>")))
        else:
            send({"jsonrpc": "2.0", "id": mid, "error": {"code": -32602, "message": "unknown tool " + str(name)}})
            continue
        send({"jsonrpc": "2.0", "id": mid, "result": r})
    else:
        send({"jsonrpc": "2.0", "id": mid, "error": {"code": -32601, "message": "no such method"}})
