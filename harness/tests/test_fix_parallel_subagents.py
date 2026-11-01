"""2026-10-30 (t_1997dc474b): three run_subagent calls in one turn ran one after another, because only read-only tools
ran together. ENG1-07-01: Anthropic's lead agent runs 3-5 differently briefed subagents at the same time. Subagent calls
of one turn now run together when each writes its own output_file.
Run: python -m unittest tests.test_fix_parallel_subagents"""
from __future__ import annotations

import asyncio
import time
import unittest

from tests.test_claude_core import orch, patched, run
from tests.mock_vllm import SCRIPTS, _tool_call, _count_tool_msgs
from harness.config import settings
from harness.orchestrator import ToolCall, _subagent_out
from harness.tools.base import Tool, ToolRegistry


def sub_registry(log):
    reg = ToolRegistry()

    async def fn(ctx, kind: str = "general", task: str = "", output_file: str = "/work/subagent_result.md"):
        t0 = time.time()
        await asyncio.sleep(0.3)
        log.append((task, t0, time.time()))
        return f"subagent {task} done"
    reg.register(Tool("run_subagent", "sub", {"type": "object", "properties": {
        "kind": {"type": "string"}, "task": {"type": "string"}, "output_file": {"type": "string"}}}, fn))
    return reg


def call(task, i, out=None):
    args = {"kind": "general", "task": task}
    if out:
        args["output_file"] = out
    return _tool_call("run_subagent", args, i)


class TestParallelSubagents(unittest.TestCase):
    def _run(self, calls, parallel=True):
        log = []

        def script(body):
            if _count_tool_msgs(body["messages"]):
                return {"content": "done"}
            return {"tool_calls": calls}
        SCRIPTS["mock-subpar"] = script
        with patched(settings().budget, max_tool_calls_per_step=5, parallel_read_only=parallel):
            o = orch("mock-subpar", tools=sub_registry(log))
            r = run(o.run("solve 1 to 180"))
        return o, r, {task: (s, e) for task, s, e in log}

    def test_three_briefs_run_together_and_results_keep_order(self):
        o, r, t = self._run([call("physics", 0, "/work/p.md"), call("chemistry", 1, "/work/c.md"),
                             call("biology", 2, "/work/b.md")])
        self.assertEqual(r.tool_calls, 3)
        self.assertLess(t["chemistry"][0], t["physics"][1])           # started before physics ended
        self.assertLess(t["biology"][0], t["physics"][1])
        tools = [m["content"] for m in o.ctx.messages if m["role"] == "tool"]
        self.assertEqual(tools, ["subagent physics done", "subagent chemistry done", "subagent biology done"])

    def test_same_output_file_waits(self):
        # two calls on the default output file would overwrite each other's result: the second waits
        o, r, t = self._run([call("a", 0), call("b", 1)])
        self.assertGreaterEqual(t["b"][0], t["a"][1])

    def test_off_runs_in_order(self):
        o, r, t = self._run([call("x", 0, "/work/x.md"), call("y", 1, "/work/y.md")], parallel=False)
        self.assertGreaterEqual(t["y"][0], t["x"][1])

    def test_output_file_default(self):
        self.assertEqual(_subagent_out(ToolCall("1", "run_subagent", {"kind": "general", "task": "t"})),
                         "/work/subagent_result.md")
        self.assertEqual(_subagent_out(ToolCall("1", "run_subagent", {"output_file": "/work/a.md"})), "/work/a.md")


if __name__ == "__main__":
    unittest.main()
