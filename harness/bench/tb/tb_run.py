"""Runs INSIDE a Terminal-Bench task container: the Arcnave worker (phase2 bundle) on one instruction.
--deadline-s: the task's Harbor agent timeout (task.toml agent.timeout_sec), passed to the harness as its wall budget.

/work is a symlink to the task's working directory (the harness addresses its workspace as /work), the sandbox
backend is the harness's own 'unsafe' backend (bwrap cannot nest inside the task container; the container is the
isolation), vLLM is reached on the docker host gateway. Writes a result JSON (tokens, steps, wall, errors).
"""
import argparse
import asyncio
import json
import os
import socket
import struct
import sys
import time
import traceback
from pathlib import Path

ROOT = Path(__file__).resolve().parent / "harness_root"
sys.path.insert(0, str(ROOT))


def gateway_ip() -> str:
    for line in open("/proc/net/route").read().splitlines()[1:]:
        f = line.split()
        if f[1] == "00000000" and int(f[3], 16) & 2:
            return socket.inet_ntoa(struct.pack("<L", int(f[2], 16)))
    return "172.17.0.1"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--instruction-file", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--model", default="qwen3.8-27b")
    ap.add_argument("--effort", default="standard")
    ap.add_argument("--deadline-s", type=float, default=0.0)
    a = ap.parse_args()
    host = os.environ.get("ARC_VLLM_HOST") or gateway_ip()
    os.environ.setdefault("ARCNAVE_LLM_BASE_URL", f"http://{host}:8000/v1")
    instruction = Path(a.instruction_file).read_text(encoding="utf-8")
    rec = {"llm_base_url": os.environ["ARCNAVE_LLM_BASE_URL"], "workdir": os.path.realpath("/work"), "effort": a.effort,
           "deadline_s": a.deadline_s}
    t0 = time.time()
    try:
        from harness.orchestrator import Orchestrator
        from harness.llm import VLLMClient
        from harness.tools import default_registry, AGENT_TOOLS
        from harness import subagents  # noqa: F401
        # headless: nobody answers ask_user (Claude Code -p offers AskUserQuestion only with a permission host,
        # CC2-08-591); TB 2.1 configure-git-webserver asked, got "no answer" and configured an imagined server
        tools_offered = [t for t in AGENT_TOOLS if t != "ask_user"]
        o = Orchestrator(workdir="/work", effort=a.effort, llm=VLLMClient(model=a.model),
                         tools=default_registry, tool_allowlist=tools_offered,
                         session_id=f"tb-{int(t0)}", stream_content=False, deadline_s=a.deadline_s or None)
        # Web follows the container's network: the chat sets it per message (api.py), a headless run has no message
        # toggle, so web_fetch always answered "Web is off" (TB 2.1 raman-fitting) although the task has internet
        o.tctx.extra["web"] = bool(o.sandbox.network)
        r = asyncio.run(o.run(instruction))
        rec.update(steps=r.steps, tool_calls=r.tool_calls, interventions=r.interventions, prompt_tokens=r.prompt_tokens,
                   completion_tokens=r.completion_tokens, reasoning_tokens=r.reasoning_tokens, stopped_by=r.stopped_by,
                   final=(r.final or "")[-2000:], trajectory=str(o.traj.path))
        o.close()
    except Exception as e:
        rec.update(error=f"{type(e).__name__}: {e}"[:2000], traceback=traceback.format_exc()[-3000:])
    rec["wall_s"] = round(time.time() - t0, 1)
    # context-overflow detection: vLLM answers HTTP 400 when prompt + max_tokens > max_model_len
    blob = json.dumps(rec)
    tp = rec.get("trajectory")
    if tp and os.path.exists(tp):
        blob += open(tp, encoding="utf-8", errors="replace").read()
    rec["http_400"] = "HTTP 400" in blob
    rec["context_overflow"] = rec["http_400"] and any(k in blob for k in ("maximum context length", "max_model_len",
                                                                           "context length", "too long"))
    Path(a.out).write_text(json.dumps(rec, indent=1, default=str), encoding="utf-8")
    print(json.dumps({k: rec.get(k) for k in ("steps", "tool_calls", "prompt_tokens", "completion_tokens", "wall_s",
                                              "stopped_by", "error", "http_400", "context_overflow")}))


if __name__ == "__main__":
    main()
