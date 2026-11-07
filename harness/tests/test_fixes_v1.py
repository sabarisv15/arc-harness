"""fixes-v1 tests (CPU, mock model): one test per fix with the flag ON and OFF, plus the pair tests of the integration design.
Run: python -m unittest -v tests.test_fixes_v1     All flags on: ARCNAVE_FIXES_ALL=1 python -m unittest tests.test_harness tests.test_fixes_v1
"""
from __future__ import annotations

import contextlib
import json
import os
import signal
import tempfile
import time
import unittest
from pathlib import Path

from tests import test_harness as th          # sets the test environment and starts the mock server
from tests import mock_vllm
from tests.mock_vllm import SCRIPTS, _tool_call, _has_note

from harness.config import settings
from harness.context import Context
from harness.fixes import BackgroundJobs, CompletionGate, EpisodeLog, NoteArbiter, STEERING_NOTE
from harness.hooks import Hooks, HookState
from harness.llm import LLMResult, ToolCall, VLLMClient
from harness.orchestrator import Orchestrator
from harness.repetition import RepetitionDetector
from harness.sandbox import Sandbox
from harness.tools import ToolContext, default_registry
from harness.tools.base import cap_output

run = th.run


@contextlib.contextmanager
def flags(**kw):
    f = settings().fixes
    old = {k: getattr(f, k) for k in kw}
    for k, v in kw.items():
        setattr(f, k, v)
    try:
        yield
    finally:
        for k, v in old.items():
            setattr(f, k, v)


@contextlib.contextmanager
def budget(**kw):
    b = settings().budget
    old = {k: getattr(b, k) for k in kw}
    for k, v in kw.items():
        setattr(b, k, v)
    try:
        yield
    finally:
        for k, v in old.items():
            setattr(b, k, v)


ALL_OFF = {k: False for k in settings().fixes.__dataclass_fields__ if isinstance(getattr(settings().fixes, k), bool)}


def off(**kw):
    """Every fixes-v1 flag OFF except the ones given (so a test is independent of ARCNAVE_FIXES_ALL)."""
    return flags(**{**ALL_OFF, **kw})


def script(name):
    def deco(fn):
        def wrapped(body):
            if _has_note(body["messages"], "write a plan"):
                return {"content": "Plan: 1) do it.", "reasoning": ""}
            return fn(body)
        SCRIPTS[name] = wrapped
        return fn
    return deco


def n_tools(body, name=None):
    return sum(1 for m in body["messages"] if m.get("role") == "tool" and m.get("tool_call_id") != "probe_0"
               and (name is None or m.get("name") == name))


def orch(model, **kw):
    return Orchestrator(workdir=tempfile.mkdtemp(), llm=VLLMClient(model=model), effort="standard", stream_content=False, **kw)


def hook_records(o):
    return [json.loads(l) for l in open(o.traj.path, encoding="utf-8") if '"kind": "hook"' in l]


def step_requests(model):
    return [r["body"] for r in mock_vllm.REQUESTS if r["model"] == model and r["tools"]]


def user_texts(body):
    return [str(m.get("content")) for m in body["messages"] if m.get("role") == "user"]


# ------------------------------------------------------------------------------------------------ L
@script("fx-l")
def _l(body):
    if n_tools(body) == 0:
        return {"tool_calls": [_tool_call("write", {"path": "/work/out.txt", "content": "x\n"})], "reasoning": ""}
    return {"content": "Done.", "reasoning": ""}


class TestL(unittest.TestCase):
    def test_path_has_sbin_only_when_on(self):
        for on in (True, False):
            with off(env_probe=on):
                sb = Sandbox(tempfile.mkdtemp(), backend="unsafe")
                sb.self_test()
                out = sb.run("echo $PATH").stdout.strip()
                self.assertEqual("/usr/sbin" in out and "/sbin" in out, on, out)

    def test_probe_is_the_first_tool_result_and_runs_once(self):
        with off(env_probe=True):
            o = orch("fx-l")
            mock_vllm.REQUESTS.clear()
            run(o.run("Write out.txt."))
            first = [r["body"] for r in mock_vllm.REQUESTS if r["model"] == "fx-l"][-1]
            # 2026-11-07 (audit F19): the probe is a harness note before the first model call, not a fabricated
            # assistant tool call (an append-only history holds only the model's own turns)
            notes = [m for m in first["messages"] if "Environment probe" in str(m.get("content", ""))]
            self.assertEqual(len(notes), 1)
            self.assertIn("python3", notes[0]["content"])
            self.assertIn("PATH=", notes[0]["content"])
            self.assertFalse(any(m.get("tool_call_id") == "probe_0" for m in first["messages"]))
            run(o.follow_up("Again."))
            probes = [m for m in o.ctx.messages if "Environment probe" in str(m.get("content", ""))]
            self.assertEqual(len(probes), 1)

    def test_off_no_probe(self):
        with off():
            o = orch("fx-l")
            run(o.run("Write out.txt."))
            self.assertFalse([m for m in o.ctx.messages if m.get("tool_call_id") == "probe_0"])


# ------------------------------------------------------------------------------------------------ G
class TestG(unittest.TestCase):
    def _efforts(self, on):
        with off(medium_effort=on):
            mock_vllm.REQUESTS.clear()
            run(orch("mock-simple").run("Create /work/out.txt with hello arcnave and verify."))
            return [r["body"] for r in mock_vllm.REQUESTS if r["model"] == "mock-simple"]

    def test_medium_on_every_request_and_only_one_value(self):
        bodies = self._efforts(True)
        self.assertGreaterEqual(len(bodies), 4)
        for b in bodies:
            self.assertEqual(b["chat_template_kwargs"]["reasoning_effort"], "medium")
            self.assertEqual(json.dumps(b).count('"reasoning_effort"'), 1)

    def test_old_low_override_still_there_when_off(self):
        bodies = self._efforts(False)
        self.assertIn("low", {b["chat_template_kwargs"].get("reasoning_effort") for b in bodies})
        for b in bodies:
            self.assertEqual(json.dumps(b).count('"reasoning_effort"'), 1)


# ------------------------------------------------------------------------------------------------ F
@script("fx-f-once")
def _f_once(body):
    if _has_note(body["messages"], "Output token limit hit"):
        return {"content": "Resumed: writing in parts.", "reasoning": ""}
    if n_tools(body) == 0:
        return {"tool_calls": [_tool_call("write", {"path": "/work/out.txt", "content": "TRUNC"})], "content": "I will write", "reasoning": "",
                "finish": "length"}
    return {"content": "Done.", "reasoning": ""}


@script("fx-f-always")
def _f_always(body):
    return {"content": "partial text", "reasoning": "", "finish": "length"}


class FakeLLM(VLLMClient):
    """stream() replays scripted LLMResults, no HTTP: reasoning text is emitted as events before 'done'."""

    def __init__(self, results):
        super().__init__(model="fake")
        self.results = list(results)
        self.chat_calls = 0

    def context_window(self):
        return 131072

    async def stream(self, messages, should_stop=None, **kw):
        res, pieces = self.results.pop(0)
        for p in pieces:
            yield {"type": "reasoning", "text": p}
        yield {"type": "done", "result": res}

    async def chat(self, messages, **kw):
        self.chat_calls += 1
        return LLMResult(content="Direct answer.", finish_reason="stop")


class TestF(unittest.TestCase):
    def test_length_cut_runs_no_tool_and_sends_resume_text(self):
        with off(truncation_guard=True):
            o = orch("fx-f-once")
            mock_vllm.REQUESTS.clear()
            r = run(o.run("Write out.txt."))
            self.assertFalse(Path(o.workdir, "out.txt").exists())
            self.assertEqual(r.interventions.count("length_recovery"), 1)
            self.assertIn("Resumed", r.final)
            last = [r_["body"] for r_ in mock_vllm.REQUESTS if r_["model"] == "fx-f-once"][-1]
            self.assertEqual(last["messages"][-1]["role"], "user")
            self.assertIn("Output token limit hit. Resume directly", last["messages"][-1]["content"])
            self.assertIn("smaller pieces", last["messages"][-1]["content"])
            self.assertEqual([m["role"] for m in last["messages"]].count("system"), 1)       # no mid-conversation system

    def test_off_executes_the_cut_response(self):
        with off():
            o = orch("fx-f-once")
            run(o.run("Write out.txt."))
            self.assertTrue(Path(o.workdir, "out.txt").exists())

    def test_three_rounds_then_normal_flow(self):
        with off(truncation_guard=True):
            r = run(orch("fx-f-always").run("Say something."))
            self.assertEqual(r.interventions.count("length_recovery"), 3)
            self.assertEqual(r.final, "partial text")
            self.assertEqual(r.stopped_by, "final")

    def test_pair_length_cut_triggers_only_f_not_stall_or_h(self):
        loop_text = ["The sum of the column is 42 and I will check it. "] * 40       # H and the n-gram guard would both fire
        for on in (True, False):
            with off(truncation_guard=on, repetition_trigger=True):
                llm = FakeLLM([(LLMResult(content="cut", reasoning="".join(loop_text), finish_reason="length"), loop_text),
                               (LLMResult(content="Done.", finish_reason="stop"), [])])
                o = Orchestrator(workdir=tempfile.mkdtemp(), llm=llm, effort="light", stream_content=False)
                r = run(o.run("Think."))
                names = r.interventions
                if on:
                    self.assertIn("length_recovery", names)
                    self.assertNotIn("reasoning_stall", names)
                    self.assertEqual(llm.chat_calls, 0)                    # no thinking-off re-ask on a length cut
                else:
                    self.assertIn("reasoning_stall", names)


# ------------------------------------------------------------------------------------------------ H
class TestH(unittest.TestCase):
    def test_detector_fires_on_same_50_char_chunk_10_times(self):
        d = RepetitionDetector()
        s = "Let me verify the total once more before answering. " * 14        # 52-char period
        self.assertTrue(any(d.feed(s[i:i + 9]) for i in range(0, len(s), 9)))

    def test_detector_quiet_on_varied_text_and_inside_code_blocks(self):
        d = RepetitionDetector()
        words = ["alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf", "hotel"]
        text = " ".join(f"{words[i % 8]}{i}" for i in range(400))
        self.assertFalse(any(d.feed(text[i:i + 9]) for i in range(0, len(text), 9)))
        d = RepetitionDetector()
        code = "```python\n" + "x = compute_the_same_thing_again(1, 2, 3)\n" * 30
        self.assertFalse(any(d.feed(code[i:i + 9]) for i in range(0, len(code), 9)))

    def test_hooks_trigger_inside_the_existing_guard(self):
        h = Hooks(HookState("standard"))
        h.new_stream()
        s = "Let me verify the total once more before answering. " * 14
        self.assertTrue(any(h.on_reasoning_delta(s[i:i + 9]) for i in range(0, len(s), 9)))

    @unittest.skipUnless(True, "")
    def test_orchestrator_cut_uses_same_reask_and_names_trigger(self):
        short_loop = "The sum of the column is 42 and I will check it. " * 14        # ~700 chars: below the 1500-char n-gram window
        for on in (True, False):
            with off(repetition_trigger=on):
                llm = FakeLLM([(LLMResult(content="", reasoning=short_loop, finish_reason="stop", raw={"aborted": True}), [short_loop[i:i + 9] for i in range(0, len(short_loop), 9)]),
                               (LLMResult(content="ignored"), [])])
                o = Orchestrator(workdir=tempfile.mkdtemp(), llm=llm, effort="light", stream_content=False)
                r = run(o.run("Think."))
                recs = [h for h in hook_records(o) if h["name"] == "reasoning_stall"]
                self.assertEqual(bool(recs), on)
                if on:
                    self.assertEqual(recs[0]["trigger"], "repeat50x10")
                    self.assertEqual(llm.chat_calls, 1)                    # the 2d.1 re-ask, no second cutter
                    self.assertEqual(r.final, "Direct answer.")


# ------------------------------------------------------------------------------------------------ C
@script("fx-c-poll")
def _c_poll(body):
    n = n_tools(body)
    if n == 0:
        return {"tool_calls": [_tool_call("bash", {"cmd": "echo started; sleep 60", "background": True})], "reasoning": ""}
    if n <= 7:
        return {"tool_calls": [_tool_call("bash", {"poll": "job1", "wait_s": 0})], "reasoning": ""}
    return {"content": "Done.", "reasoning": ""}


class TestC(unittest.TestCase):
    def _ctx(self):
        wd = tempfile.mkdtemp()
        sb = Sandbox(wd, backend="unsafe")
        sb.self_test()
        return ToolContext(sb, wd, "sess-c")

    def test_background_poll_kill_and_ids(self):
        with off(background_exec=True):
            ctx = self._ctx()
            out = run(default_registry.call("bash", ctx, {"cmd": "echo hello; sleep 30", "background": True}))
            self.assertIn("job1", out)
            time.sleep(1.5)
            out = run(default_registry.call("bash", ctx, {"poll": "job1", "wait_s": 3}))
            self.assertIn("hello", out)
            self.assertIn("running", out)
            self.assertIn("killed", run(default_registry.call("bash", ctx, {"kill": "job1"})))
            out = run(default_registry.call("bash", ctx, {"poll": "job1", "wait_s": 1}))
            self.assertIn("killed", out)
            self.assertEqual(ctx.extra["bg"].orphans(), 0)

    def test_schema_has_background_always(self):
        # Claude Bash: run_in_background / poll / kill are always offered (docs/18), whatever fixes.background_exec says
        for flags in ({"background_exec": True}, {}):
            with off(**flags):
                self.assertIn("run_in_background", json.dumps(default_registry.schemas(["bash"])))

    def test_off_ignores_background_args(self):
        with off():
            ctx = self._ctx()
            out = run(default_registry.call("bash", ctx, {"cmd": "echo plain", "background": True}))
            self.assertIn("plain", out)
            self.assertIn("[exit 0", out)

    def test_run_end_kills_all_jobs(self):
        @script("fx-c-end")
        def _s(body):
            if n_tools(body) == 0:
                return {"tool_calls": [_tool_call("bash", {"cmd": "sleep 60", "background": True})], "reasoning": ""}
            return {"content": "Done.", "reasoning": ""}
        with off(background_exec=True):
            o = orch("fx-c-end")
            run(o.run("Start a long job."))
            bg = o.tctx.extra["bg"]
            self.assertEqual(len(bg.jobs), 1)
            self.assertEqual(bg.orphans(), 0)

    def test_pair_polling_a_running_job_never_trips_the_stuck_detector(self):
        orig = BackgroundJobs.poll
        BackgroundJobs.poll = lambda self, jid, wait_s, hard_deadline=None: ("[job job1 running, 5s elapsed]", True)
        try:
            with off(background_exec=True):
                o = orch("fx-c-poll")
                r = run(o.run("Run the long job and wait."))
                self.assertNotIn("loop_warn", r.interventions)
                self.assertNotIn("loop_stop", r.interventions)
                self.assertGreaterEqual(r.tool_calls, 8)
        finally:
            BackgroundJobs.poll = orig

    def test_bwrap_supports_background(self):
        # background jobs run on bwrap now (same argv, isolation and rlimits as a foreground command)
        sb = Sandbox(tempfile.mkdtemp(), backend="bwrap")
        sb.ok = True
        self.assertTrue(sb.supports_background)

    def test_bwrap_clears_the_harness_environment(self):
        # the sandbox must not inherit ARCNAVE_API_TOKEN etc. from the harness process
        argv = Sandbox(tempfile.mkdtemp(), backend="bwrap")._bwrap_cmd("env", {"PATH": "/usr/bin"})
        self.assertIn("--clearenv", argv)
        self.assertLess(argv.index("--clearenv"), argv.index("--setenv"))


# ------------------------------------------------------------------------------------------------ D
class TestD(unittest.TestCase):
    def test_steering_after_cap_message(self):
        big = "\n".join(f"line {i} value {i * 7919}" for i in range(6000))
        ctx = ToolContext(None, tempfile.mkdtemp(), "sess-d")
        with off(spill_steering=True):
            out = cap_output(ctx, "bash", big)
            self.assertIn("[output capped", out)
            self.assertIn(STEERING_NOTE[:40], out)
            self.assertIn("/spill/sess-d/", out)
        with off():
            self.assertNotIn(STEERING_NOTE[:40], cap_output(ctx, "bash", big))


# ------------------------------------------------------------------------------------------------ E
class SumLLM(VLLMClient):
    def __init__(self):
        super().__init__(model="fake")
        self.calls = 0

    async def chat(self, messages, **kw):
        self.calls += 1
        return LLMResult(content="summary", finish_reason="stop")


def _ctx_with_results(n=8, size=400):
    c = Context("sys")
    c.add_user("task")
    for i in range(n):
        c.add_assistant("", [{"id": f"c{i}", "type": "function", "function": {"name": "bash", "arguments": json.dumps({"cmd": f"cmd{i}"})}}])
        c.add_tool_result(f"c{i}", "bash", f"result {i} " + "alpha beta gamma " * size)
    return c


class TestE(unittest.TestCase):
    def test_clears_oldest_keeps_last_n_and_calls(self):
        with off(clear_tool_results=True, clear_at_least_tokens=3000), \
                budget(mask_observations_after_tokens=10 ** 9, summarize_after_tokens=1500):
            c = _ctx_with_results()
            info = run(c.enforce(None))
            tools = [m for m in c.messages if m["role"] == "tool"]
            self.assertTrue(all(m["content"].startswith("[tool result cleared") for m in tools[:-3]))
            self.assertTrue(all(not m["content"].startswith("[tool result cleared") for m in tools[-3:]))
            self.assertEqual(len([m for m in c.messages if m.get("tool_calls")]), 8)        # calls stay (clear_tool_inputs=false)
            self.assertGreater(info["cleared"], 0)

    def test_summarize_only_if_still_over(self):
        with off(clear_tool_results=True), budget(mask_observations_after_tokens=10 ** 9, summarize_after_tokens=1500):
            c = _ctx_with_results(size=60)               # 5 old results clear, 3 kept ones stay under the trigger
            llm = SumLLM()
            run(c.enforce(llm))
            self.assertEqual(llm.calls, 0)
            c = _ctx_with_results(size=400)
            llm = SumLLM()
            with budget(summarize_after_tokens=1000):
                run(c.enforce(llm))
            self.assertEqual(llm.calls, 1)

    def test_not_every_step_and_off_by_default(self):
        with off(clear_tool_results=True), budget(mask_observations_after_tokens=10 ** 9, summarize_after_tokens=10 ** 9):
            c = _ctx_with_results()
            info = run(c.enforce(SumLLM()))
            self.assertNotIn("cleared", info)
        with off(), budget(mask_observations_after_tokens=10 ** 9, summarize_after_tokens=1500):
            c = _ctx_with_results()
            run(c.enforce(None))
            self.assertFalse([m for m in c.messages if str(m.get("content")).startswith("[tool result cleared")])

    def test_cache_credit_of_the_unchanged_prefix_is_kept(self):
        with off(clear_tool_results=True, clear_at_least_tokens=3000), \
                budget(mask_observations_after_tokens=10 ** 9, summarize_after_tokens=1500):
            c = _ctx_with_results()
            c.set_anchor(len(c.messages), 20000)
            before = c.anchor_tokens()
            c.clear_old_tool_results()
            self.assertTrue(c.anchored())
            self.assertGreater(c.anchor_tokens(), 0)
            self.assertLess(c.anchor_tokens(), before)


# ------------------------------------------------------------------------------------------------ B
@script("fx-b")
def _b(body):
    n = n_tools(body)
    if n == 0:
        return {"tool_calls": [_tool_call("write", {"path": "/work/out.txt", "content": "draft\n"})], "reasoning": ""}
    if n == 1:
        return {"tool_calls": [_tool_call("bash", {"cmd": "cat /work/out.txt"})], "reasoning": ""}
    return {"content": "Done.", "reasoning": ""}


class TestB(unittest.TestCase):
    def test_draft_instruction_and_notes_outside_workspace(self):
        with off(progress_draft=True):
            o = orch("fx-b")
            mock_vllm.REQUESTS.clear()
            r = run(o.run("Write the deliverable."))
            self.assertEqual(sorted(p.name for p in Path(o.workdir).rglob("*") if p.is_file()), ["out.txt"])   # only the deliverable
            notes = Path(settings().paths.data_dir, "progress", f"{o.session_id}.md")
            self.assertTrue(notes.exists())
            self.assertIn("write /work/out.txt", notes.read_text(encoding="utf-8"))
            first = [b["body"] for b in mock_vllm.REQUESTS if b["model"] == "fx-b"][0]
            self.assertTrue(any("Write a first complete draft" in t for t in user_texts(first)))

    def test_off_unchanged(self):
        with off():
            o = orch("fx-b")
            mock_vllm.REQUESTS.clear()
            run(o.run("Write the deliverable."))
            self.assertFalse(Path(settings().paths.data_dir, "progress", f"{o.session_id}.md").exists())
            first = [b["body"] for b in mock_vllm.REQUESTS if b["model"] == "fx-b"][0]
            self.assertFalse(any("first complete draft" in t for t in user_texts(first)))


# ------------------------------------------------------------------------------------------------ A
class TestA(unittest.TestCase):
    def _hooks(self, soft, wall_frac=0.0, deadline=1000.0):
        st = HookState("standard", deadline_s=deadline)
        st.soft = soft
        st.t0 = time.time() - wall_frac * st.max_wall_s
        return st, Hooks(st)

    def test_time_notes_at_50_75_90_once_each(self):
        seen = []
        for frac in (0.3, 0.52, 0.52, 0.77, 0.92, 0.95):
            st, h = self._hooks(True, frac)
            h.s.time.done = set(seen_t for seen_t in {0.5, 0.75, 0.9} if seen_t in {t for t in seen})
            seen += [n.meta["frac"] for n in h.soft_notes()]
        self.assertEqual(seen, [0.5, 0.75, 0.9])
        st, h = self._hooks(True, 0.95)
        notes = h.soft_notes()
        self.assertEqual([n.name for n in notes], ["time_90"])
        self.assertIn("Finish the deliverable and verify now", notes[0].note)
        self.assertEqual(h.soft_notes(), [])

    def test_tokens_stop_in_both_modes(self):
        # audit 2026-11-07 F10: tokens were "notes only" in soft mode; now they stop in both modes (Agent SDK
        # max_budget_usd), and the one-time "reminder only" token note is gone
        for soft in (True, False):
            st, h = self._hooks(soft)
            st.tokens = 10 * settings().budget.max_total_tokens
            self.assertEqual(h.before_step().name, "budget_stop")
            self.assertEqual([n.name for n in h.soft_notes()], [])

    def test_hard_stop_stays_at_the_deadline_and_steps_cap(self):
        st, h = self._hooks(True, 1.2)
        self.assertEqual(h.before_step().name, "budget_stop")
        with budget(max_steps=2):
            st, h = self._hooks(True)
            h.before_step()
            h.before_step()
            self.assertEqual(h.before_step().name, "budget_stop")

    def test_time_notes_off_when_flag_off(self):
        with off():
            self.assertFalse(orch("mock-simple").hstate.soft)


# ------------------------------------------------------------------------------------------------ M
@script("fx-m-notools")
def _m_notools(body):
    if _has_note(body["messages"], "without running any tool"):
        if n_tools(body) == 0:
            return {"tool_calls": [_tool_call("bash", {"cmd": "echo checked"})], "reasoning": ""}
    if n_tools(body) >= 1:
        return {"content": "Done after checking.", "reasoning": ""}
    return {"content": "Done without tools.", "reasoning": ""}


@script("fx-m-write")
def _m_write(body):
    n = n_tools(body)
    if n == 0:
        return {"tool_calls": [_tool_call("write", {"path": "/work/out.txt", "content": "v1\n"})], "reasoning": ""}
    if _has_note(body["messages"], "have run no command since your last write") and n_tools(body, "bash") == 0:
        return {"tool_calls": [_tool_call("bash", {"cmd": "cat /work/out.txt"})], "reasoning": ""}
    return {"content": "Final answer.", "reasoning": ""}


@script("fx-m-impatient")
def _m_impatient(body):
    if n_tools(body) == 0:
        return {"tool_calls": [_tool_call("write", {"path": "/work/out.txt", "content": "v1\n"})], "reasoning": ""}
    return {"content": "Final answer, no more checks.", "reasoning": ""}


class TestM(unittest.TestCase):
    def test_zero_tool_calls_rejected_once(self):
        with off(completion_gate=True):
            r = run(orch("fx-m-notools").run("Do the thing."))
            self.assertEqual(r.interventions.count("completion_gate"), 2)        # (1) then (3) after the tool use
            self.assertEqual(r.final, "Done after checking.")
        with off():
            r = run(orch("fx-m-notools").run("Do the thing."))
            self.assertNotIn("completion_gate", r.interventions)
            self.assertEqual(r.final, "Done without tools.")

    def test_no_command_after_last_write_rejected_then_one_verify_pass(self):
        with off(completion_gate=True):
            o = orch("fx-m-write")
            mock_vllm.REQUESTS.clear()
            r = run(o.run("Write out.txt with v1 in it."))
            checks = [h["check"] for h in hook_records(o) if h["name"] == "completion_gate"]
            self.assertEqual(checks, [2, 3])
            self.assertEqual(r.final, "Final answer.")
            texts = " ".join(" ".join(user_texts(b["body"])) for b in mock_vllm.REQUESTS if b["model"] == "fx-m-write")
            self.assertIn("compare the deliverable against what was asked, not against your own code", texts)
            self.assertIn("Write out.txt with v1 in it.", texts)                 # the task text is in the verification request

    def test_max_two_rejections_then_the_final_goes_through(self):
        with off(completion_gate=True):
            r = run(orch("fx-m-impatient").run("Write out.txt."))
            self.assertEqual(r.interventions.count("completion_gate"), 2)
            self.assertEqual(r.final, "Final answer, no more checks.")

    def test_pair_after_the_90_percent_note_at_most_one_rejection(self):
        with off(completion_gate=True, soft_budget=True):
            o = orch("fx-m-impatient")
            o.hstate.time.late_issued = True
            r = run(o.run("Write out.txt."))
            self.assertEqual(r.interventions.count("completion_gate"), 1)

    def test_after_loop_stop_only_check_one_and_no_deadlock(self):
        with off(completion_gate=True):
            r = run(orch("mock-loop").run("Compute 6*7 and verify."))
            self.assertEqual(r.stopped_by, "loop_stop")
            self.assertNotIn("completion_gate", r.interventions)
            self.assertIn("42", r.final)

    def test_pair_hard_stops_skip_the_gate(self):
        with off(completion_gate=True):
            o = orch("fx-m-notools")
            o.hstate.t0 -= 10 * o.hstate.max_wall_s            # the deadline is already over on the first step
            r = run(o.run("Do the thing."))
            self.assertEqual(r.stopped_by, "budget_stop")
            self.assertNotIn("completion_gate", r.interventions)
        with off(completion_gate=True), budget(max_steps=1):    # steps cap: the 2nd step is over; check (2) would reject
            r = run(orch("fx-m-impatient").run("Write out.txt."))
            self.assertEqual(r.stopped_by, "budget_stop")
            self.assertNotIn("completion_gate", r.interventions)

    def test_pair_evidence_survives_context_clearing(self):
        log = EpisodeLog("sess-em")
        log.add(1, "write", {"path": "/work/a.py"}, "wrote")
        log.add(2, "bash", {"cmd": "pytest -q"}, "3 passed in 0.1s")
        log.add(3, "bash", {"cmd": "ls"}, "a.py")
        log.add(4, "edit", {"path": "/work/a.py"}, "ok")
        log.add(5, "bash", {"cmd": "python a.py"}, "42")
        c = _ctx_with_results()
        with off(clear_tool_results=True):
            c.clear_old_tool_results()                       # the model's copy of old results is gone ...
        hit = CompletionGate(log).check("Fix a.py so it prints 42.", False, False, keep=5)
        self.assertEqual(hit[0], 3)
        self.assertIn("3 passed", hit[1])                    # ... the gate's evidence is harness-side
        self.assertIn("pytest -q", hit[1])


# ------------------------------------------------------------------------------------------------ arbiter and counters
class TestArbiter(unittest.TestCase):
    def test_one_blocking_note_per_step_by_priority(self):
        a = NoteArbiter()
        a.offer("time_90", "t")
        a.offer("completion_gate", "m")
        a.offer("loop_warn", "s")
        got, deferred = a.take()
        self.assertEqual([o.name for o in got], ["loop_warn"])
        self.assertEqual(sorted(deferred), ["completion_gate", "time_90"])
        got, _ = a.take()
        self.assertEqual([o.name for o in got], ["completion_gate"])
        got, _ = a.take()
        self.assertEqual([o.name for o in got], ["time_90"])

    def test_length_beats_the_guard_beats_stuck(self):
        a = NoteArbiter()
        a.offer("loop_warn", "s")
        a.offer("reasoning_stall", "")
        a.offer("length_recovery", "f")
        self.assertEqual([o.name for o in a.take()[0]], ["length_recovery"])
        self.assertEqual([o.name for o in a.take()[0]], ["reasoning_stall"])
        self.assertEqual([o.name for o in a.take()[0]], ["loop_warn"])

    def test_control_notes_are_never_delayed(self):
        a = NoteArbiter()
        a.offer("length_recovery", "f")
        a.offer("loop_stop", "stop", force=True)
        self.assertEqual(sorted(o.name for o in a.take()[0]), ["length_recovery", "loop_stop"])

    def test_gate_and_recovery_turns_do_not_count_as_stalls(self):
        with off(truncation_guard=True):
            o = orch("fx-f-once")
            o.hstate.last_reasoning_windows.append({"a b c d e"})
            run(o.run("Write out.txt."))
            self.assertEqual(len(o.hstate.last_reasoning_windows), 0)


# ------------------------------------------------------------------------------------------------ parser I / J / K
class TestParserFixes(unittest.TestCase):
    def test_I_prompt_is_the_paper_text_and_default_is_unchanged(self):
        from harness import parsers
        from harness.config import IngestConfig
        c = IngestConfig()
        self.assertEqual(parsers.layout_prompt(c), parsers.QWEN_LAYOUT_PROMPT)
        c.parser_prompt_c2 = True
        p = parsers.layout_prompt(c)
        self.assertIn("Text Extraction & Formatting Rules: Picture charts as HTML tables, Formula as LaTeX, "
                      "Table as HTML, all others as Markdown.", p)
        self.assertIn("5. Final Output: Return ONLY a JSON array.", p)
        self.assertNotIn("Bbox format: [x1, y1, x2, y2] using normalized 0-1000 coordinates.\n\n", p)

    def test_K_lines_come_after_I_and_are_a_separate_flag(self):
        from harness import parsers
        from harness.config import IngestConfig
        c = IngestConfig()
        c.parser_prompt_c2 = True
        base = parsers.layout_prompt(c)
        c.parser_format_lines = True
        both = parsers.layout_prompt(c)
        self.assertTrue(both.startswith(base))
        for w in ("bold", "strikethrough", "superscript", "hyperlink"):
            self.assertIn(w, both[len(base):])
        c.parser_prompt_c2 = False
        self.assertTrue(parsers.layout_prompt(c).startswith(parsers.QWEN_LAYOUT_PROMPT))

    def test_J_runaway_page_retries_once_without_thinking(self):
        from harness import parsers
        from harness.config import IngestConfig
        loop = '{"bbox": [0, 0, 1, 1], "category": "Text", "text": "The same sentence again and again."}, ' * 12
        good = '[{"bbox": [0, 0, 1000, 1000], "category": "Text", "text": "ok"}]'
        calls = []

        class L(VLLMClient):
            async def stream(self_, messages, should_stop=None, **kw):
                calls.append(kw["enable_thinking"])
                if kw["enable_thinking"]:
                    for i in range(0, len(loop), 9):
                        yield {"type": "reasoning", "text": loop[i:i + 9]}
                        if should_stop():
                            break
                    yield {"type": "done", "result": LLMResult(finish_reason="stop", raw={"aborted": True})}
                else:
                    yield {"type": "content", "text": good}
                    yield {"type": "done", "result": LLMResult(content=good, finish_reason="stop")}

        cfg = IngestConfig()
        cfg.parser_runaway_guard, cfg.parser_thinking = True, True
        b = parsers.QwenSelfBackend(cfg, L(model="x"))
        png = b"\x89PNG\r\n\x1a\n" + b"0" * 20
        orig = parsers.QwenSelfBackend.parse
        import harness.tools.docs as docs
        saved = docs.image_content_parts
        docs.image_content_parts = lambda imgs: [{"type": "image_url", "image_url": {"url": "data:image/png;base64,AA"}}]
        try:
            pp = run(b.parse(png, 1))
        finally:
            docs.image_content_parts = saved
        self.assertEqual(calls, [True, False])
        self.assertEqual(pp.markdown, "ok")

    def test_J_second_runaway_falls_back(self):
        from harness import parsers
        from harness.config import IngestConfig

        class L(VLLMClient):
            async def stream(self_, messages, should_stop=None, **kw):
                yield {"type": "content", "text": "partial"}
                yield {"type": "done", "result": LLMResult(content="partial", finish_reason="length")}

        cfg = IngestConfig()
        cfg.parser_runaway_guard = True
        import harness.tools.docs as docs
        saved = docs.image_content_parts
        docs.image_content_parts = lambda imgs: []
        try:
            with self.assertRaises(RuntimeError):
                run(parsers.QwenSelfBackend(cfg, L(model="x")).parse(b"png", 1))
        finally:
            docs.image_content_parts = saved


# ------------------------------------------------------------------------------------------------ request body, all flags
class TestAllFlagsRequestBody(unittest.TestCase):
    def test_one_step_with_every_flag_on(self):
        every = {k: True for k in ALL_OFF}
        with flags(**every):
            o = orch("fx-b")
            mock_vllm.REQUESTS.clear()
            run(o.run("Write the deliverable."))
            bodies = [b["body"] for b in mock_vllm.REQUESTS if b["model"] == "fx-b"]
            step = [b for b in bodies if b.get("tools")][1]
            self.assertEqual([m["role"] for m in step["messages"]].count("system"), 1)
            self.assertEqual(step["messages"][0]["role"], "system")
            self.assertEqual(step["chat_template_kwargs"]["reasoning_effort"], "medium")
            self.assertEqual(json.dumps(step).count('"reasoning_effort"'), 1)
            out = Path(tempfile.gettempdir(), "fixes_v1_request_body.json")
            out.write_text(json.dumps({k: v for k, v in step.items() if k != "tools"} | {"tools": [t["function"]["name"] for t in step["tools"]]},
                                      indent=1, ensure_ascii=False), encoding="utf-8")



@unittest.skipIf(os.name == "nt", "POSIX process groups: setsid / preexec_fn")
class TestBackgroundSpawnLinux(unittest.TestCase):
    """Regression: Sandbox.start_background used start_new_session=True AND os.setsid() in preexec_fn; the second setsid
    fails with EPERM, so every background job died with "Exception occurred in preexec_fn" (found on the VM only)."""

    def test_real_background_job_starts_in_own_session_and_dies_with_group(self):
        wd = tempfile.mkdtemp()
        sb = Sandbox(wd, backend="unsafe")
        sb.self_test()
        out = Path(wd) / "bg.out"
        proc = sb.start_background("echo started; sleep 30", out)          # raised SubprocessError before the fix
        try:
            for _ in range(50):
                if out.exists() and "started" in out.read_text():
                    break
                time.sleep(0.1)
            self.assertIn("started", out.read_text())
            self.assertIsNone(proc.poll())                                  # still running
            self.assertEqual(os.getsid(proc.pid), proc.pid)                 # its own session leader (one setsid)
            self.assertNotEqual(os.getpgid(proc.pid), os.getpgid(0))
        finally:
            os.killpg(os.getpgid(proc.pid), signal.SIGKILL)
            proc.wait(timeout=5)

if __name__ == "__main__":
    unittest.main()
