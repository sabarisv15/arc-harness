"""Fixes of 2026-11-10, part 2: the agent loop, model I/O, config, skills and hooks.
Run: python -m unittest -v tests.test_fix_loop_io_20261110"""
import asyncio
import json
import os
import tempfile
import time
import unittest
from unittest import mock

from tests import test_harness as th          # noqa: F401  (sets the test environment)
from harness import prompts
from harness.hooks import Hooks, HookState, CommandHooks
from harness.llm import VLLMClient, LLMError, STREAM_CUT, estimate_tokens
from harness.orchestrator import Orchestrator, announces_action


def run(coro):
    return asyncio.new_event_loop().run_until_complete(coro)


# ---------------------------------------------------------------------------------------------- loop
class DisputeDetection(unittest.TestCase):
    def test_a_work_request_is_not_a_dispute(self):
        h = Hooks(HookState("standard"))
        for text in ["The output is incorrect for negative numbers, please fix the function and run the tests",
                     "Rewrite it in vanilla JavaScript and run the build",
                     "The total should be 5 rows per page, update the script",
                     "that's wrong, fix it and run the tests again"]:
            self.assertIsNone(h.on_user_message(text, True), text)
            self.assertFalse(h.s.pushback_active)

    def test_a_dispute_still_arms_the_single_check(self):
        h = Hooks(HookState("standard"))
        for text in ["are you sure?", "but the answer key says B", "thappu, answer is 3"]:
            self.assertIsNotNone(h.on_user_message(text, True), text)


class ErrorHint(unittest.TestCase):
    def test_file_content_is_not_an_error(self):
        h = Hooks(HookState("standard"))
        src = "     1| import x\n     2| # Traceback handling\n     3|     raise ValueError('x')\n"
        for i in range(3):
            self.assertIsNone(h.after_tool("read", {"path": f"a{i}.py"}, src))

    def test_a_failing_command_still_gets_the_hint(self):
        h = Hooks(HookState("standard"))
        out = "Traceback (most recent call last):\nValueError: bad\n[exit 1 in 0.1s]"
        ivs = [h.after_tool("bash", {"cmd": f"python a.py {i}"}, out) for i in range(h.b.same_error_repeats)]
        self.assertEqual(ivs[-1].name, "error_hint")


class AnnouncedAction(unittest.TestCase):
    def test_complete_short_answers_are_not_announcements(self):
        for text in ["Testing shows it works.",
                     "Photosynthesis is how plants make food.\n\nUsing light, water and CO2, they make glucose."]:
            self.assertFalse(announces_action(text), text)

    def test_open_announcements_are_caught(self):
        for text in ["Let me read the file now.", "I'll run the tests.", "Reading the file now...", "Running the tests:"]:
            self.assertTrue(announces_action(text), text)


class RewindAndReceipt(unittest.TestCase):
    def _orch(self, **kw):
        return Orchestrator(workdir=tempfile.mkdtemp(), llm=VLLMClient(model="mock-simple"), stream_content=False, **kw)

    def test_rewind_takes_the_attached_pages_with_the_message(self):
        o = self._orch()
        o.ctx.messages = [
            {"role": "user", "content": "first"},
            {"role": "assistant", "content": "answer"},
            {"role": "user", "content": [{"type": "text", "text": "[Attached pages] a.pdf"}]},
            {"role": "user", "content": "second, about a.pdf"},
            {"role": "assistant", "content": "answer 2"},
        ]
        r = o.rewind(1)
        self.assertEqual([m["content"] for m in o.ctx.messages], ["first", "answer"])
        self.assertEqual(r["message"], "second, about a.pdf")

    def test_usage_is_reported_per_message(self):
        o = self._orch()
        o._usage.update(prompt=1000, completion=100, reasoning=10, cached=900)
        o._usage0 = dict(o._usage)
        o._usage["prompt"] += 50
        o._usage["completion"] += 7
        self.assertEqual(o._run_usage(), {"prompt": 50, "completion": 7, "reasoning": 0, "cached": 0})

    def test_subagent_handles_survive_a_reload(self):
        o = self._orch()
        o.ctx.messages = [{"role": "user", "content": "hi"}]
        o.tctx.extra["subagent_handles"] = {"s-subres1": {"kind": "research", "output_file": "/work/a.md",
                                                          "effort": "standard"}}
        o.tctx.extra["subagent_n"] = 1
        o.save_state()
        o2 = Orchestrator(workdir=o.workdir, llm=VLLMClient(model="mock-simple"), session_id=o.session_id,
                          stream_content=False)
        self.assertTrue(o2.load_state())
        self.assertIn("s-subres1", o2.tctx.extra["subagent_handles"])
        self.assertEqual(o2.tctx.extra["subagent_n"], 1)


class PromptMarkers(unittest.TestCase):
    def test_every_line_the_orchestrator_swaps_is_in_the_prompt(self):
        # the system prompt is specialised with str.replace: a marker that drifted from SYSTEM is a silent no-op
        for name in ("ONE_TOOL_RULE", "WEB_LINE", "WORKSPACE_LINE", "IDENTITY_LINUX", "PYTHON_LINE", "SAFETY_WORK_LINE",
                     "BRACKETS_LINE", "CHECK_LINE", "WORKING_METHOD_END"):
            self.assertIn(getattr(prompts, name), prompts.SYSTEM, name)

    def test_no_developer_notes_in_model_text(self):
        for text in (prompts.SYSTEM, prompts.VISUAL_EXPLAIN, prompts.VISUAL_EXPLAIN_JOB, prompts.STUDENT_SAFETY):
            self.assertNotRegex(text, r"owner 20\d\d|\b20\d\d-\d\d-\d\d\b")


# ---------------------------------------------------------------------------------------------- model I/O
class _Resp:
    def __init__(self, chunks):
        self.chunks = list(chunks)

    def read1(self, n):
        return self.chunks.pop(0) if self.chunks else b""


def _sse(*events, done=True):
    out = b"".join(b"data: " + json.dumps(e).encode() + b"\n\n" for e in events)
    return [out + (b"data: [DONE]\n\n" if done else b"")]


def _call(call_id, path):
    return {"choices": [{"delta": {"tool_calls": [
        {"id": call_id, "function": {"name": "read", "arguments": json.dumps({"path": path})}}]}}]}


FINISH = {"choices": [{"delta": {}, "finish_reason": "tool_calls"}]}


class StreamParsing(unittest.TestCase):
    def _run(self, chunks):
        llm = VLLMClient(model="x")
        with mock.patch.object(llm, "_post_sync", return_value=(mock.Mock(), _Resp(chunks))), \
                mock.patch.object(llm, "_release"):
            return list(llm.stream_sync([{"role": "user", "content": "hi"}]))

    def test_calls_without_index_stay_separate(self):
        evs = self._run(_sse(_call("A", "a"), _call("B", "b"), FINISH))
        calls = evs[-1]["result"].tool_calls
        self.assertEqual([(c.id, c.name, c.arguments) for c in calls],
                         [("A", "read", {"path": "a"}), ("B", "read", {"path": "b"})])

    def test_indexed_fragments_still_join(self):
        first = {"choices": [{"delta": {"tool_calls": [
            {"index": 0, "id": "A", "function": {"name": "read", "arguments": '{"pa'}}]}}]}
        second = {"choices": [{"delta": {"tool_calls": [{"index": 0, "function": {"arguments": 'th": "a"}'}}]}}]}
        evs = self._run(_sse(first, second, FINISH))
        self.assertEqual(evs[-1]["result"].tool_calls[0].arguments, {"path": "a"})

    def test_a_stream_that_just_ends_is_a_cut_stream(self):
        with self.assertRaises(LLMError) as cm:
            self._run(_sse({"choices": [{"delta": {"content": "half an ans"}}]}, done=False))
        self.assertIn(STREAM_CUT, str(cm.exception))

    def test_a_cancelled_consumer_stops_the_reader(self):
        llm = VLLMClient(model="x")
        state = {"stopped": False}

        def fake(messages, should_stop=None, **kw):
            while not should_stop():
                time.sleep(0.01)
                yield {"type": "content", "text": "x"}
            state["stopped"] = True

        async def main():
            async def consume():
                async for _ in llm.stream([{"role": "user", "content": "hi"}]):
                    pass
            with mock.patch.object(llm, "stream_sync", fake):
                t = asyncio.ensure_future(consume())
                await asyncio.sleep(0.1)
                t.cancel()
                try:
                    await t
                except asyncio.CancelledError:
                    pass
                await asyncio.sleep(0.3)
        run(main())
        self.assertTrue(state["stopped"])


class ModelsEndpoint(unittest.TestCase):
    def test_an_error_status_is_not_healthy(self):
        llm = VLLMClient(model="x")
        conn = mock.Mock()
        conn.getresponse.return_value = mock.Mock(status=401, read=lambda: b'{"error": "no key"}')
        with mock.patch("harness.llm._take_conn", return_value=(conn, False)):
            self.assertFalse(llm.healthy())


class TokenEstimate(unittest.TestCase):
    def test_other_scripts_are_not_counted_as_latin_letters(self):
        latin = estimate_tokens("hello world " * 50)
        self.assertGreater(estimate_tokens("வணக்கம் உலகம் " * 43), 3 * latin)       # measured ~0.75 token / char
        self.assertGreater(estimate_tokens("नमस्ते दुनिया " * 43), 3 * latin)
        self.assertGreater(estimate_tokens("你好世界" * 150), 2 * latin)             # measured ~0.45 token / char


# ---------------------------------------------------------------------------------------------- config, skills, hooks
class ConfigLoading(unittest.TestCase):
    def _load(self, text):
        from harness.config import load_settings
        d = tempfile.mkdtemp()
        p = os.path.join(d, "c.yaml")
        with open(p, "w", encoding="utf-8") as f:
            f.write(text)
        with mock.patch.dict(os.environ, {"ARCNAVE_DATA_DIR": os.path.join(d, "data")}):
            return load_settings(p)

    def test_an_empty_section_keeps_its_defaults(self):
        s = self._load("fixes:\n  # all commented out\nbudget:\n  max_steps: '40'\n")
        self.assertTrue(hasattr(s.fixes, "full_trace"))
        self.assertEqual(s.budget.max_steps, 40)

    def test_a_value_of_the_wrong_type_names_its_key(self):
        with self.assertRaises(ValueError) as cm:
            self._load("budget:\n  max_steps: many\n")
        self.assertIn("budget.max_steps", str(cm.exception))

    def test_a_missing_config_file_is_an_error(self):
        from harness.config import load_settings
        with self.assertRaises(FileNotFoundError):
            load_settings(os.path.join(tempfile.mkdtemp(), "nope.yaml"))

    def test_on_means_on_for_every_switch(self):
        from harness.config import load_settings
        d = tempfile.mkdtemp()
        with mock.patch.dict(os.environ, {"ARCNAVE_SANDBOX_FAIL_CLOSED": "on", "ARCNAVE_DATA_DIR": d}):
            os.environ.pop("ARCNAVE_CONFIG", None)
            self.assertTrue(load_settings(None).sandbox.fail_closed)

    def test_the_shipped_configs_load_without_unknown_keys(self):
        from harness.config import load_settings
        root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
        for name in ("config.yaml", "config.desktop.yaml", "config.ui.yaml"):
            with mock.patch.dict(os.environ, {"ARCNAVE_DATA_DIR": tempfile.mkdtemp()}), \
                    self.assertNoLogs("harness.config", level="WARNING"):
                load_settings(os.path.join(root, name))


class SkillFrontmatter(unittest.TestCase):
    def test_folded_text_lists_and_a_byte_order_mark(self):
        from harness.skills import _parse_frontmatter
        fm = _parse_frontmatter('﻿---\nname: x\ndescription: >\n  Reads PDFs: tables,\n  text and more.\n'
                                'paths:\n  - "**/*.pdf"\n  - docs/*.md\nmetadata:\n  arcnave-depends: a, b\n---\nbody')
        self.assertEqual(fm["description"], "Reads PDFs: tables, text and more.")
        self.assertEqual(fm["paths"], "**/*.pdf, docs/*.md")
        self.assertEqual(fm["metadata.arcnave-depends"], "a, b")


class HookTimeout(unittest.TestCase):
    def test_a_hook_past_its_timeout_returns(self):
        t0 = time.time()
        code, _, err = CommandHooks._exec('python -c "import time; time.sleep(30)"', "{}", 1)
        self.assertEqual(code, -1)
        self.assertIn("timed out", err)
        self.assertLess(time.time() - t0, 10)


if __name__ == "__main__":
    unittest.main()
