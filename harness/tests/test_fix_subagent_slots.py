"""subagents_allowed = subagents running at the same time, no total per chat (Claude Code LOG-01-044).
2026-11-02 chat t_91967c6308: the chat-wide count (4) refused the 5th subagent and every subagent of the next message.
Run: python -m unittest -v tests.test_fix_subagent_slots"""
import asyncio
import unittest
from unittest import mock

from harness import config, subagents
from harness.tools.base import ToolContext


class TestSubagentSlots(unittest.TestCase):
    def _ctx(self, effort):
        ctx = ToolContext(sandbox=None, workdir=".", session_id="t_test")
        ctx.extra["effort_name"] = effort
        return ctx

    def test_at_most_allowed_at_once_and_none_refused(self):
        s = config.settings()
        old = s.efforts["standard"].subagents_allowed
        s.efforts["standard"].subagents_allowed = 2
        live = {"now": 0, "max": 0}

        async def fake_run(ctx, kind, task, output_file, effort, resume=""):
            live["now"] += 1
            live["max"] = max(live["max"], live["now"])
            await asyncio.sleep(0.01)
            live["now"] -= 1
            return f"[subagent {kind} finished] {task}"

        async def go():
            ctx = self._ctx("standard")
            first = await asyncio.gather(*[subagents.run_subagent(ctx, "general", f"t{i}") for i in range(5)])
            later = await asyncio.gather(*[subagents.run_subagent(ctx, "general", f"u{i}") for i in range(4)])
            return first + later

        try:
            with mock.patch.object(subagents, "_run_sub", fake_run):
                out = asyncio.run(go())
        finally:
            s.efforts["standard"].subagents_allowed = old
        self.assertEqual(len(out), 9)
        self.assertTrue(all("finished" in r for r in out), out)
        self.assertEqual(live["max"], 2)

    def test_zero_allowed_refuses(self):
        s = config.settings()
        old = s.efforts["light"].subagents_allowed
        s.efforts["light"].subagents_allowed = 0
        try:
            r = asyncio.run(subagents.run_subagent(self._ctx("light"), "general", "x"))
        finally:
            s.efforts["light"].subagents_allowed = old
        self.assertIn("not allowed", r)


if __name__ == "__main__":
    unittest.main()
