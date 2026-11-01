"""Fix agent C-HOOKS (docs/anthropic-rules/13-index-and-gaps.md C6 subagents, C9 hooks).

  C6  a subagent's approval request also reaches the user's session (MA-16-23, MA-18-16, MA-16-02, CC2-04-55)
      wide_research and run_subagent keep partial work and report what was not covered (LOG-01-047, LOG-01-B025/B167,
      MA-09-50, MA-30-10); briefs ask for output format, tools / sources and boundaries (ENG1-07-15/31)
  C9  PreToolUse "ask" goes through the approval flow (CC2-08-580/586/589); onFailure "block" (CC2-08-127/128/129);
      Stop / SubagentStop additionalContext reaches the model (CC2-08-671/655/147/153); the Stop-block cap counts blocks
      in a row with no tool call between them (CC2-08-665, CC2-09-63); hook output over 10K chars goes to a file
      with a 2,000-character preview (LOG-01-305)
Mock model, no GPU, no shell tool. Run: python -m unittest -v tests.test_fix_c_hooks
"""
from __future__ import annotations

import asyncio
import contextlib
import json
import os
import re
import sys
import tempfile
import unittest
from pathlib import Path

from tests import test_harness as th          # sets the test environment and starts the mock server
from tests import mock_vllm
from tests.mock_vllm import SCRIPTS, _tool_call, _count_tool_msgs

from harness import subagents
from harness.approvals import ApprovalGate
from harness.config import settings
from harness.events import bus
from harness.hooks import CommandHooks, HOOK_OUTPUT_MAX, HOOK_PREVIEW, stop_block_cap
from harness.llm import ToolCall, VLLMClient
from harness.orchestrator import Orchestrator
from harness.sandbox import Sandbox
from harness.tools import ToolContext

run = th.run


@contextlib.contextmanager
def patched(obj, **kw):
    old = {k: getattr(obj, k, None) for k in kw}
    had = {k: hasattr(obj, k) for k in kw}
    for k, v in kw.items():
        setattr(obj, k, v)
    try:
        yield obj
    finally:
        for k, v in old.items():
            if had[k]:
                setattr(obj, k, v)
            else:
                delattr(obj, k)


def orch(model, **kw):
    return Orchestrator(workdir=tempfile.mkdtemp(), llm=VLLMClient(model=model), effort="light", stream_content=False, **kw)


def hook_cmd(tmp: Path, body: str) -> str:
    p = tmp / f"fch_{abs(hash(body)) % 10**8}.py"
    p.write_text("import json, sys, os\nev = json.load(sys.stdin)\n" + body, encoding="utf-8")
    return f'"{sys.executable}" "{p}"'


def requests_text(model: str) -> str:
    """Everything the model was sent on its last request (notes may sit in the history or be sent once)."""
    return json.dumps([r for r in mock_vllm.REQUESTS if r["model"] == model][-1]["body"]["messages"], ensure_ascii=False)


def _sandbox_ctx(session: str):
    wd = tempfile.mkdtemp()
    sb = Sandbox(wd, backend="unsafe")
    sb.self_test()
    return ToolContext(sb, wd, session), Path(wd)


class RecordingGate(ApprovalGate):
    """A gate that answers confirm() itself and records what it was asked."""

    def __init__(self, answer, mode="interactive"):
        super().__init__(mode=mode, timeout_s=1)
        self.answer, self.asked = answer, []

    async def confirm(self, session_id, action, details="", force=False):
        self.asked.append((session_id, action, force))
        return self.answer


# ----------------------------------------------------------------------------------------------- C6 approvals
class TestSubagentApprovals(unittest.TestCase):
    def test_subagent_request_reaches_the_parent_session(self):
        gate = ApprovalGate(mode="interactive", timeout_s=5)
        gate.link("p1-subres1", "p1")

        async def go():
            t = asyncio.ensure_future(gate.confirm("p1-subres1", "destructive command: rm -rf /work/x", "{}"))
            for _ in range(50):
                await asyncio.sleep(0.02)
                reqs = [e for e in bus.history("p1") if e["type"] == "approval_request"]
                if reqs:
                    break
            self.assertTrue(reqs, "the parent session never saw the request")
            self.assertEqual(reqs[0]["subagent"], "p1-subres1")
            self.assertTrue(gate.resolve(reqs[0]["request_id"], True))    # the user answers on the parent's card
            return await t, reqs[0]["request_id"]
        ok, rid = run(go())
        self.assertTrue(ok)
        res = [e for e in bus.history("p1") if e["type"] == "approval_result" and e["request_id"] == rid]
        self.assertTrue(res and res[0]["approved"])
        # the subagent's own stream still carries the event, unchanged (no subagent field)
        own = [e for e in bus.history("p1-subres1") if e["type"] == "approval_request"]
        self.assertTrue(own and "subagent" not in own[0])

    def test_question_is_cross_posted_too(self):
        gate = ApprovalGate(mode="interactive", timeout_s=5)
        gate.link("p2-subres1", "p2")

        async def go():
            t = asyncio.ensure_future(gate.ask("p2-subres1", "Which account?", ["A", "B"]))
            for _ in range(50):
                await asyncio.sleep(0.02)
                reqs = [e for e in bus.history("p2") if e["type"] == "approval_request"]
                if reqs:
                    break
            gate.resolve(reqs[0]["request_id"], "A")
            return await t, reqs[0]
        ans, ev = run(go())
        self.assertEqual((ans, ev["kind"], ev["subagent"]), ("A", "question", "p2-subres1"))

    def test_unlinked_session_emits_once(self):
        gate = ApprovalGate(mode="interactive", timeout_s=0.2)
        run(gate.confirm("p3", "x"))
        self.assertTrue(all("subagent" not in e for e in bus.history("p3")))

    def test_run_sub_links_the_subagent_to_the_parent(self):
        ctx, _ = _sandbox_ctx("lnk")
        ctx.llm = VLLMClient(model="mock-loop")
        gate = ApprovalGate(mode="auto_allow")
        ctx.approvals = gate
        run(subagents._run_sub(ctx, "research", "Check the totals.", "/work/r.md", "light"))
        self.assertEqual(gate._parent.get("lnk-subres1"), "lnk")
        self.assertEqual(gate._root("lnk-subres1"), "lnk")


# ----------------------------------------------------------------------------------------------- C6 partial work
class TestSubagentPartialWork(unittest.TestCase):
    def test_wide_research_keeps_finished_items_and_lists_the_failed_one(self):
        ctx, _ = _sandbox_ctx("wide")
        real = subagents._run_sub

        async def fake(ctx_, kind, task, output_file, effort, resume=""):
            if "beta" in task:
                raise RuntimeError("503 from the model server")
            return f"[subagent research finished in 3 steps] (output file written: {output_file})\nanswer for {task[:12]}"
        subagents._run_sub = fake
        try:
            out = run(subagents.wide_research(ctx, ["alpha", "beta", "gamma"], "What is the total?"))
        finally:
            subagents._run_sub = real
        self.assertIn("answer for Item: alpha", out)
        self.assertIn("answer for Item: gamma", out)
        self.assertIn("RuntimeError", out)
        self.assertIn("NOT COVERED", out)
        self.assertIn("item_01 (beta)", out)
        self.assertNotIn("item_00 (alpha)", out.split("NOT COVERED")[1])

    def test_wide_research_lists_a_partial_item_with_its_resume_handle(self):
        ctx, _ = _sandbox_ctx("widep")

        async def fake(ctx_, kind, task, output_file, effort, resume=""):
            if "beta" in task:
                return ("[subagent research stopped by its step or time limit after 9 steps: PARTIAL result, the task is "
                        "not finished] (WARNING: output file missing)\n" + "x" * 1200 +
                        "\n[To continue it with its context, call run_subagent(kind='research', resume='widep-subres2', "
                        "task='<what is left to do>')]")
            return "[subagent research finished in 3 steps] ok"
        real, subagents._run_sub = subagents._run_sub, fake
        try:
            out = run(subagents.wide_research(ctx, ["alpha", "beta"], "q"))
        finally:
            subagents._run_sub = real
        self.assertIn("NOT COVERED", out)
        self.assertIn("resume handle widep-subres2", out)       # the 900-character preview cuts the in-text handle
        self.assertNotIn("item_00 (alpha)", out.split("NOT COVERED")[1])

    def test_wide_research_all_finished_has_no_gap_note(self):
        ctx, _ = _sandbox_ctx("wideok")

        async def fake(ctx_, kind, task, output_file, effort, resume=""):
            return "[subagent research finished in 2 steps] fine"
        real, subagents._run_sub = subagents._run_sub, fake
        try:
            out = run(subagents.wide_research(ctx, ["a", "b"], "q"))
        finally:
            subagents._run_sub = real
        self.assertNotIn("NOT COVERED", out)

    def test_a_subagent_error_returns_partial_work_and_a_resume_handle(self):
        ctx, _ = _sandbox_ctx("err")
        ctx.llm = VLLMClient(model="mock-loop")

        async def boom(self, task):
            raise ConnectionError("stream dropped")
        with patched(Orchestrator, run=boom):
            out = run(subagents._run_sub(ctx, "research", "Check the totals.", "/work/r.md", "light"))
        self.assertIn("PARTIAL result, the task is not finished", out)
        self.assertIn("ConnectionError", out)
        self.assertIn("resume='err-subres1'", out)
        self.assertIn("err-subres1", ctx.extra["subagent_handles"])

    def test_an_error_stop_is_reported_with_its_receipt(self):
        ctx, _ = _sandbox_ctx("err2")
        ctx.llm = VLLMClient(model="mock-loop")
        real = Orchestrator._loop

        async def boom(self, notes):
            raise RuntimeError("model server returned 500")
        with patched(Orchestrator, _loop=boom):
            out = run(subagents._run_sub(ctx, "research", "Check the totals.", "/work/r.md", "light"))
        self.assertIn("PARTIAL result", out)
        self.assertIn("model server returned 500", out)
        self.assertIn("resume='err2-subres1'", out)

    def test_cancellation_is_not_swallowed(self):
        ctx, _ = _sandbox_ctx("cxl")
        ctx.llm = VLLMClient(model="mock-loop")

        async def stopped(self, task):
            raise asyncio.CancelledError()
        with patched(Orchestrator, run=stopped):
            with self.assertRaises(asyncio.CancelledError):
                run(subagents._run_sub(ctx, "research", "x", "/work/r.md", "light"))


class TestSubagentBriefs(unittest.TestCase):
    def test_run_subagent_description_asks_for_a_full_brief(self):
        from harness.tools.base import default_registry
        spec = default_registry.get("run_subagent").schema()["function"]
        d = spec["description"].lower()
        for word in ("objective", "output format", "tools and sources", "boundaries"):
            self.assertIn(word, d)
        self.assertIn("boundaries", spec["parameters"]["properties"]["task"]["description"])

    def test_wide_research_brief_template_has_a_boundary_and_a_format(self):
        ctx, _ = _sandbox_ctx("tpl")
        seen = []

        async def fake(ctx_, kind, task, output_file, effort, resume=""):
            seen.append(task)
            return "[subagent research finished in 1 steps] ok"
        real, subagents._run_sub = subagents._run_sub, fake
        try:
            run(subagents.wide_research(ctx, ["a"], "q"))
        finally:
            subagents._run_sub = real
        self.assertIn("Boundaries", seen[0])
        self.assertIn("Output format", seen[0])


# ----------------------------------------------------------------------------------------------- C9 ask
class TestPreToolUseAsk(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.ask = hook_cmd(self.tmp, "print(json.dumps({'hookSpecificOutput': {'hookEventName': 'PreToolUse', "
                                      "'permissionDecision': 'ask', 'permissionDecisionReason': 'writes to the ledger'}}))\n")

    def _cfg(self, cmd=None):
        return {"PreToolUse": [{"matcher": "write", "hooks": [{"type": "command", "command": cmd or self.ask}]}]}

    @staticmethod
    def _script(body):
        if _count_tool_msgs(body["messages"]):
            return {"content": "done"}
        return {"tool_calls": [_tool_call("write", {"path": "/work/a.txt", "content": "A"})]}

    def test_ask_asks_the_user_and_runs_the_call_when_approved(self):
        SCRIPTS["mock-fc-ask-yes"] = self._script
        gate = RecordingGate(True)
        with patched(settings(), hooks=self._cfg()):
            o = orch("mock-fc-ask-yes", approvals=gate)
            run(o.run("write a.txt"))
        self.assertEqual(len(gate.asked), 1)
        sid, action, force = gate.asked[0]
        self.assertIn("writes to the ledger", action)
        self.assertTrue(force)
        self.assertTrue(Path(o.workdir, "a.txt").exists())

    def test_ask_denied_does_not_run_the_call(self):
        SCRIPTS["mock-fc-ask-no"] = self._script
        gate = RecordingGate(False)
        with patched(settings(), hooks=self._cfg()):
            o = orch("mock-fc-ask-no", approvals=gate)
            run(o.run("write a.txt"))
        self.assertFalse(Path(o.workdir, "a.txt").exists())
        tool = [m for m in o.ctx.messages if m["role"] == "tool"][0]["content"]
        self.assertIn("denied by user", tool)

    def test_ask_is_denied_headless(self):
        SCRIPTS["mock-fc-ask-dn"] = self._script
        with patched(settings(), hooks=self._cfg()):
            o = orch("mock-fc-ask-dn", approvals=ApprovalGate(mode="deny_all"))
            run(o.run("write a.txt"))
        self.assertFalse(Path(o.workdir, "a.txt").exists())

    def test_ask_prompts_even_in_auto_allow_mode(self):
        SCRIPTS["mock-fc-ask-auto"] = self._script
        gate = ApprovalGate(mode="auto_allow", timeout_s=0.3)          # nobody answers: the prompt times out = denied
        with patched(settings(), hooks=self._cfg()):
            o = orch("mock-fc-ask-auto", approvals=gate)
            run(o.run("write a.txt"))
        self.assertFalse(Path(o.workdir, "a.txt").exists())
        self.assertTrue([e for e in bus.history(o.session_id) if e["type"] == "approval_request"])

    def test_confirm_without_force_still_auto_approves(self):
        gate = ApprovalGate(mode="auto_allow", timeout_s=0.3)
        self.assertTrue(run(gate.confirm("x-auto", "destructive command: rm a")))
        self.assertFalse(run(gate.confirm("x-auto", "hook asks", force=True)))

    def test_deny_beats_ask_and_ask_beats_allow(self):
        deny = hook_cmd(self.tmp, "sys.stderr.write('no'); sys.exit(2)\n")
        allow = hook_cmd(self.tmp, "print(json.dumps({'hookSpecificOutput': {'permissionDecision': 'allow'}}))\n")
        cfg = {"PreToolUse": [{"hooks": [{"type": "command", "command": allow}, {"type": "command", "command": self.ask},
                                         {"type": "command", "command": deny}]}]}
        r = run(CommandHooks(cfg, "s", str(self.tmp)).run("PreToolUse", "write", tool_input={}))
        self.assertTrue(r.blocked)
        self.assertFalse(r.ask)
        cfg = {"PreToolUse": [{"hooks": [{"type": "command", "command": allow}, {"type": "command", "command": self.ask}]}]}
        r = run(CommandHooks(cfg, "s", str(self.tmp)).run("PreToolUse", "write", tool_input={}))
        self.assertTrue(r.ask and not r.blocked)
        self.assertEqual(r.ask_reason, "writes to the ledger")

    def test_ask_is_only_read_on_pretooluse(self):
        r = run(CommandHooks({"PostToolUse": [{"hooks": [{"type": "command", "command": self.ask}]}]}, "s", str(self.tmp))
                .run("PostToolUse", "write", tool_input={}, tool_response=""))
        self.assertFalse(r.ask)


# ----------------------------------------------------------------------------------------------- C9 onFailure
class TestOnFailure(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())

    def _run(self, body, event="PreToolUse", **hook):
        cmd = hook_cmd(self.tmp, body)
        cfg = {event: [{"hooks": [dict({"type": "command", "command": cmd}, **hook)]}]}
        tool = None if event in ("Stop", "SubagentStop") else "bash"
        return run(CommandHooks(cfg, "s", str(self.tmp)).run(event, tool))

    def test_default_is_fail_open(self):
        for body in ("sys.exit(3)\n", "print('{broken')\n"):
            r = self._run(body)
            self.assertFalse(r.blocked, body)
            self.assertTrue(r.runs[0].get("failed"), body)               # still recorded for the trajectory

    def test_block_on_other_exit_code(self):
        r = self._run("sys.stderr.write('policy file missing'); sys.exit(3)\n", onFailure="block")
        self.assertTrue(r.blocked)
        self.assertIn('failed; blocking because onFailure is "block"', r.reason)
        self.assertIn("exit code 3", r.reason)

    def test_block_on_exit_1_even_with_allow_json(self):
        r = self._run("print(json.dumps({'hookSpecificOutput': {'permissionDecision': 'allow'}})); sys.exit(1)\n", onFailure="block")
        self.assertTrue(r.blocked)

    def test_block_on_timeout(self):
        r = self._run("import time; time.sleep(5)\n", onFailure="block", timeout=1)
        self.assertTrue(r.blocked)
        self.assertIn("timed out", r.reason)
        self.assertIn('onFailure is "block"', r.reason)

    def test_block_on_unparsable_json(self):
        r = self._run("print('{not json')\n", onFailure="block")
        self.assertTrue(r.blocked)
        self.assertIn("not valid JSON", r.reason)

    def test_block_when_the_command_cannot_start(self):
        cfg = {"PreToolUse": [{"hooks": [{"type": "command", "command": "definitely-not-a-command-fc9", "onFailure": "block"}]}]}
        r = run(CommandHooks(cfg, "s", str(self.tmp)).run("PreToolUse", "bash"))
        self.assertTrue(r.blocked)

    def test_plain_text_stdout_is_not_a_failure(self):
        r = self._run("print('all fine, nothing to report')\n", onFailure="block")
        self.assertFalse(r.blocked)
        self.assertNotIn("failed", r.runs[0])

    def test_success_and_exit_2_unchanged(self):
        self.assertFalse(self._run("sys.exit(0)\n", onFailure="block").blocked)
        r = self._run("sys.stderr.write('stop'); sys.exit(2)\n", onFailure="block")
        self.assertEqual(r.reason, "stop")

    def test_no_effect_on_stop_and_subagentstop(self):
        for ev in ("Stop", "SubagentStop"):
            self.assertFalse(self._run("sys.exit(3)\n", event=ev, onFailure="block").blocked, ev)

    def test_post_tool_use_failure_blocks_like_exit_2(self):
        r = self._run("sys.exit(5)\n", event="PostToolUse", onFailure="block")
        self.assertTrue(r.blocked)

    def test_pre_tool_use_failure_stops_the_tool_in_a_run(self):
        cmd = hook_cmd(self.tmp, "sys.exit(7)\n")
        SCRIPTS["mock-fc-fail"] = lambda body: ({"content": "done"} if _count_tool_msgs(body["messages"]) else
                                                {"tool_calls": [_tool_call("write", {"path": "/work/a.txt", "content": "A"})]})
        with patched(settings(), hooks={"PreToolUse": [{"hooks": [{"type": "command", "command": cmd, "onFailure": "block"}]}]}):
            o = orch("mock-fc-fail")
            run(o.run("write"))
        self.assertFalse(Path(o.workdir, "a.txt").exists())


# ----------------------------------------------------------------------------------------------- C9 Stop context / cap
class TestStopHook(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())

    def test_stop_additional_context_alone_continues_the_run(self):
        flag = self.tmp / "seen"
        cmd = hook_cmd(self.tmp, f"if os.path.exists(r'{flag}'): sys.exit(0)\n"
                                 f"open(r'{flag}', 'w').write('1')\n"
                                 "print(json.dumps({'hookSpecificOutput': {'hookEventName': 'Stop', "
                                 "'additionalContext': 'also reconcile the bank totals'}}))\n")
        SCRIPTS["mock-fc-stopctx"] = lambda body: {"content": "final after feedback" if "also reconcile" in json.dumps(body["messages"]) else "first draft"}
        with patched(settings(), hooks={"Stop": [{"hooks": [{"type": "command", "command": cmd}]}]}):
            o = orch("mock-fc-stopctx")
            r = run(o.run("summarise"))
        self.assertEqual(r.final, "final after feedback")
        self.assertIn("Stop hook feedback: also reconcile the bank totals", requests_text("mock-fc-stopctx"))
        self.assertEqual(r.interventions.count("hook_stop"), 1)

    def test_subagent_stop_context_reaches_the_subagent(self):
        cmd = hook_cmd(self.tmp, "print(json.dumps({'additionalContext': 'list the files you changed'}))\n")
        o = orch("mock-fc-substop")
        o.tctx.extra["depth"] = 1
        with patched(settings(), hooks={"SubagentStop": [{"hooks": [{"type": "command", "command": cmd}]}]}):
            o.cmd_hooks.config = settings().hooks
            note = run(o._stop_hook("done"))
        self.assertIn("SubagentStop hook feedback: list the files you changed", note)

    def test_block_and_context_are_both_delivered(self):
        cmd = hook_cmd(self.tmp, "print(json.dumps({'decision': 'block', 'reason': 'tests missing', 'additionalContext': 'see tests/'}))\n")
        o = orch("mock-fc-both")
        o.cmd_hooks.config = {"Stop": [{"hooks": [{"type": "command", "command": cmd}]}]}
        note = run(o._stop_hook("done"))
        self.assertIn("Stop hook: tests missing", note)
        self.assertIn("Stop hook feedback: see tests/", note)

    def test_no_feedback_no_continuation(self):
        o = orch("mock-fc-none")
        o.cmd_hooks.config = {"Stop": [{"hooks": [{"type": "command", "command": hook_cmd(self.tmp, "sys.exit(0)\n")}]}]}
        self.assertIsNone(run(o._stop_hook("done")))

    def _blocking(self, model):
        o = orch(model)
        o.cmd_hooks.config = {"Stop": [{"hooks": [{"type": "command", "command": hook_cmd(self.tmp, "sys.stderr.write('not yet'); sys.exit(2)\n")}]}]}
        return o

    def test_cap_counts_blocks_in_a_row_and_a_tool_call_resets_it(self):
        o = self._blocking("mock-fc-cap")
        for i in range(8):
            self.assertTrue(run(o._stop_hook("x")), f"block {i + 1}")
        self.assertIsNone(run(o._stop_hook("x")))                                   # the 9th is overridden
        self.assertIn("hook_stop_cap", [i.name for i in o.hstate.interventions])    # with a warning
        # the model calls a tool: the count starts again
        run(o._pre_tool_hook(ToolCall("c1", "read", {"path": "/work/a.txt"}), []))
        self.assertEqual(o._stop_blocks, 0)
        self.assertTrue(run(o._stop_hook("x")))

    def test_run_survives_more_than_8_blocks_when_tools_are_called_between(self):
        # the hook blocks every Stop; the model alternates final answer / tool call, 12 times
        def script(body):
            n = sum(1 for m in body["messages"] if m["role"] == "tool")
            msgs = json.dumps(body["messages"])
            blocks = msgs.count("hold-fc9")
            if n >= 12:
                return {"content": "all done"}
            if blocks > n:                                   # a block just arrived: do some work
                return {"tool_calls": [_tool_call("glob", {"pattern": f"*{n}"})]}
            return {"content": "is this enough?"}
        SCRIPTS["mock-fc-capreset"] = script
        cmd = hook_cmd(self.tmp, "sys.stderr.write('hold-fc9'); sys.exit(2)\n")
        with patched(settings(), hooks={"Stop": [{"hooks": [{"type": "command", "command": cmd}]}]}), \
                patched(settings().budget, max_steps=80):
            o = orch("mock-fc-capreset")
            r = run(o.run("x"))
        self.assertGreater(r.interventions.count("hook_stop"), 8)

    def test_cap_is_configurable_by_env(self):
        old = os.environ.get("CLAUDE_CODE_STOP_HOOK_BLOCK_CAP")
        os.environ["CLAUDE_CODE_STOP_HOOK_BLOCK_CAP"] = "2"
        try:
            self.assertEqual(stop_block_cap(8), 2)
            o = self._blocking("mock-fc-cap2")
            self.assertTrue(run(o._stop_hook("x")))
            self.assertTrue(run(o._stop_hook("x")))
            self.assertIsNone(run(o._stop_hook("x")))
        finally:
            if old is None:
                os.environ.pop("CLAUDE_CODE_STOP_HOOK_BLOCK_CAP", None)
            else:
                os.environ["CLAUDE_CODE_STOP_HOOK_BLOCK_CAP"] = old
        self.assertEqual(stop_block_cap(8), 8)

    def test_stop_hook_active_is_sent_after_the_first_block(self):
        log = self.tmp / "active.jsonl"
        cmd = hook_cmd(self.tmp, f"open(r'{log}', 'a').write(json.dumps(ev['stop_hook_active']) + '\\n')\n"
                                 "sys.stderr.write('again'); sys.exit(2)\n")
        o = orch("mock-fc-active")
        o.cmd_hooks.config = {"Stop": [{"hooks": [{"type": "command", "command": cmd}]}]}
        run(o._stop_hook("x"))
        run(o._stop_hook("x"))
        self.assertEqual(log.read_text().split(), ["false", "true"])


# ----------------------------------------------------------------------------------------------- C9 output cap
class TestHookOutputCap(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())

    def test_long_exit2_reason_is_saved_and_previewed(self):
        cmd = hook_cmd(self.tmp, "sys.stderr.write('E' * 25000); sys.exit(2)\n")
        h = CommandHooks({"PreToolUse": [{"hooks": [{"type": "command", "command": cmd}]}]}, "capsess", str(self.tmp))
        r = run(h.run("PreToolUse", "bash", tool_input={}))
        self.assertTrue(r.blocked)
        self.assertLess(len(r.reason), HOOK_PREVIEW + 600)
        self.assertTrue(r.reason.startswith("E" * HOOK_PREVIEW))
        m = re.search(r"/spill/(capsess/hook-\d+-PreToolUse\.txt)", r.reason)
        self.assertTrue(m, r.reason)
        saved = Path(settings().paths.data_dir) / "spill" / m.group(1)
        self.assertEqual(len(saved.read_text(encoding="utf-8")), 25000)

    def test_long_additional_context_is_capped_too(self):
        cmd = hook_cmd(self.tmp, "print(json.dumps({'additionalContext': 'C' * 30000}))\n")
        h = CommandHooks({"PostToolUse": [{"hooks": [{"type": "command", "command": cmd}]}]}, "capsess2", str(self.tmp))
        r = run(h.run("PostToolUse", "bash", tool_input={}, tool_response=""))
        self.assertEqual(len(r.context), 1)
        self.assertLess(len(r.context[0]), HOOK_PREVIEW + 600)
        self.assertIn("/spill/capsess2/hook-", r.context[0])

    def test_text_at_the_limit_is_left_alone(self):
        cmd = hook_cmd(self.tmp, f"sys.stderr.write('E' * {HOOK_OUTPUT_MAX}); sys.exit(2)\n")
        h = CommandHooks({"PreToolUse": [{"hooks": [{"type": "command", "command": cmd}]}]}, "capsess3", str(self.tmp))
        r = run(h.run("PreToolUse", "bash", tool_input={}))
        self.assertEqual(r.reason, "E" * HOOK_OUTPUT_MAX)


if __name__ == "__main__":
    unittest.main()
