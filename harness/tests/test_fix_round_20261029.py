"""2026-10-29 round, fixes N / O / P / Q / R / S and the Qwen3.6 instruct-mode sampling (failure classification in the
arcnave repo: eval/harness_fulltest/failure_classification_20261029.md). Each fix is behind its own flag, default off."""
import unittest

from harness import prompts
from harness.config import settings
from harness.context import Context, _msg_tokens
from harness.llm import STREAM_CUT, LLMResult, ToolCall, VLLMClient
from tests.test_fix_loop import ScriptLLM, final_step, make, patched, tool_step
from tests.test_fix_c_loop import run

LONG = "r" * 6000


def ctx():
    return Context("system")


class TestKeepLoopThinking(unittest.TestCase):
    """N: BUILD-01-14 / BUILD-10-12 (thinking goes back whole inside the turn), BUILD-01-16 (dropped at the next user
    message); Qwen3.6 card: preserve_thinking, because notes and images are user turns."""

    def test_off_keeps_the_old_4000_char_cut(self):
        c = ctx()
        c.add_assistant("", None, LONG)
        self.assertEqual(len(c.messages[-1]["reasoning_content"]), 4000)

    def test_on_keeps_the_whole_thinking_and_counts_it(self):
        with patched(settings().fixes, keep_loop_thinking=True):
            c = ctx()
            c.add_user("task")
            c.add_assistant("", None, LONG)
            self.assertEqual(len(c.messages[-1]["reasoning_content"]), 6000)
            self.assertGreater(_msg_tokens(c.messages[-1]), 500)

    def test_next_user_message_drops_the_finished_turns_thinking(self):
        with patched(settings().fixes, keep_loop_thinking=True):
            c = ctx()
            c.add_user("one")
            c.add_assistant("", None, LONG)
            c.add_assistant("answer one", None, LONG)
            c.add_user("two")
            self.assertFalse(any("reasoning_content" in m for m in c.messages))

    def test_masking_keeps_every_step_of_the_current_turn(self):
        with patched(settings().fixes, keep_loop_thinking=True):
            c = ctx()
            c.add_user("one")
            c.add_assistant("", [{"id": "a", "type": "function", "function": {"name": "dump", "arguments": "{}"}}], LONG)
            c.add_tool_result("a", "dump", "x " * 400)
            c.add_note("[Harness note] budget")
            c.add_assistant("", [{"id": "b", "type": "function", "function": {"name": "dump", "arguments": "{}"}}], LONG)
            c.mask_old_observations(0)
            kept = [m for m in c.messages if m.get("role") == "assistant" and "reasoning_content" in m]
            self.assertEqual(len(kept), 2)

    def test_request_asks_the_template_to_preserve_thinking(self):
        cl = VLLMClient(model="stub")
        off = cl.build_request([{"role": "user", "content": "hi"}])
        self.assertNotIn("preserve_thinking", off["chat_template_kwargs"])
        with patched(settings().fixes, keep_loop_thinking=True):
            on = cl.build_request([{"role": "user", "content": "hi"}])
            self.assertTrue(on["chat_template_kwargs"]["preserve_thinking"])
            nothink = cl.build_request([{"role": "user", "content": "hi"}], enable_thinking=False)
            self.assertNotIn("preserve_thinking", nothink["chat_template_kwargs"])

    def test_second_step_sees_the_first_steps_whole_thinking(self):
        with patched(settings().fixes, keep_loop_thinking=True):
            first = lambda m: LLMResult(tool_calls=[ToolCall("c1", "dump", {"n": 1})], finish_reason="tool_calls",
                                        reasoning=LONG, prompt_tokens=100)
            o, llm = make([first, final_step("done")])
            r = run(o.run("task"))
            self.assertEqual(r.final, "done")
            sent = [m for m in llm.requests[1] if m.get("role") == "assistant"]
            self.assertEqual(len(sent[0].get("reasoning_content") or ""), 6000)


class TestClearWarning(unittest.TestCase):
    """O: BUILD-08-15, one warning near the clearing point, re-armed by each clear."""

    def setUp(self):
        self.trig = settings().budget.clear_tool_results_after_tokens or 100_000

    def test_off_never_warns(self):
        c, info = ctx(), {}
        with patched(settings().fixes, clear_tool_results=True, clear_warning=False):
            c._clear_warning(info, self.trig)
        self.assertNotIn("clear_warning", info)

    def test_warns_once_then_again_after_a_clear(self):
        c = ctx()
        with patched(settings().fixes, clear_tool_results=True, clear_warning=True, clear_warning_frac=0.85):
            low = {}
            c._clear_warning(low, int(0.5 * self.trig))
            self.assertNotIn("clear_warning", low)
            a, b = {}, {}
            c._clear_warning(a, int(0.9 * self.trig))
            c._clear_warning(b, int(0.95 * self.trig))
            self.assertTrue(a.get("clear_warning"))
            self.assertNotIn("clear_warning", b)                  # once
            c._clear_warning({"cleared": 20_000}, int(0.9 * self.trig))
            again = {}
            c._clear_warning(again, int(0.9 * self.trig))
            self.assertTrue(again.get("clear_warning"))             # re-armed by the clear

    def test_note_text_names_files(self):
        self.assertIn("write it to a file in /work", prompts.CLEAR_WARNING_NOTE.format(keep=3))


class CutOnceLLM(ScriptLLM):
    """The first stream breaks after some thinking (as t_444187ded1 did with IncompleteRead), later ones work."""

    def __init__(self, steps):
        super().__init__(steps)
        self.cut = True

    async def stream(self, messages, should_stop=None, **kw):
        if self.cut:
            self.cut = False
            self.requests.append(messages)
            yield {"type": "reasoning", "text": "partial thinking"}
            yield {"type": "error", "error": f"{STREAM_CUT} IncompleteRead: IncompleteRead(0 bytes read)"}
            return
        async for ev in super().stream(messages, should_stop=should_stop, **kw):
            yield ev


class TestStreamRetry(unittest.TestCase):
    """P: LOG-01-431, a stream cut mid-reply is sent again once instead of failing the turn."""

    def run_with(self, on):
        import tempfile
        from harness.orchestrator import Orchestrator
        from tests.test_fix_loop import dump_registry
        llm = CutOnceLLM([final_step("answer")])
        o = Orchestrator(workdir=tempfile.mkdtemp(), llm=llm, effort="light", stream_content=False, tools=dump_registry())
        with patched(settings().fixes, stream_retry=on):
            return run(o.run("task")), llm

    def test_on_resends_once_and_answers(self):
        r, llm = self.run_with(True)
        self.assertEqual(r.final, "answer")
        self.assertEqual(len(llm.requests), 2)

    def test_off_still_fails_the_turn(self):
        with self.assertRaises(RuntimeError):                     # as before: the error ends the run
            self.run_with(False)


class TestRoundPromptLines(unittest.TestCase):
    """Q BUILD-34-32, R BUILD-36-15, S BUILD-37-03: each line goes in once, only when its flag is on."""

    def fx(self, **kw):
        import types
        base = dict(prompt_reflect=False, prompt_output_limit=False, prompt_claim_check=False)
        base.update(kw)
        return types.SimpleNamespace(**base)

    def test_off_leaves_the_prompt_unchanged(self):
        self.assertEqual(prompts.with_round_lines(prompts.SYSTEM, self.fx(), 32768), prompts.SYSTEM)

    def test_on_adds_each_line_once_in_its_section(self):
        import re
        s = prompts.with_round_lines(prompts.SYSTEM, self.fx(prompt_reflect=True, prompt_output_limit=True,
                                                             prompt_claim_check=True), 81920)
        s2 = prompts.with_round_lines(s, self.fx(prompt_reflect=True, prompt_output_limit=True, prompt_claim_check=True),
                                      81920)
        self.assertEqual(s, s2)
        wm = s.split("<working_method>", 1)[1].split("</working_method>", 1)[0]
        nums = [int(n) for n in re.findall(r"^(\d+)\. ", wm, re.M)]
        self.assertEqual(nums, list(range(1, len(nums) + 1)))
        self.assertIn(prompts.REFLECT_RULE, wm)
        env = s.split("<environment>", 1)[1].split("</environment>", 1)[0]
        self.assertIn("about 81,920 tokens", env)
        gr = s.split("<grounding>", 1)[1].split("</grounding>", 1)[0]
        self.assertIn("find the quote or tool result that supports each claim", gr)


class TestAttachLimits(unittest.TestCase):
    """Attach up to 600 pages (BUILD-25-01) only while they fit the window share (BUILD-25-02); never stubbed."""

    def test_attached_pages_are_not_pruned_but_viewed_images_are(self):
        c = ctx()
        pages = [{"label": f"Page {k}", "mime": "image/jpeg", "data": b"x", "tokens": 2745, "text": "t"} for k in range(50)]
        c.add_page_images("[Attached pages]", pages)
        c.add_images("view_pages", [{"label": f"v{k}", "mime": "image/png", "data": b"y", "tokens": 2745}
                                     for k in range(45)])
        c.mask_old_images(40, 30)
        att = [p for p in c.messages[0]["content"] if p.get("type") == "image_url"]
        viewed = [p for p in c.messages[1]["content"] if p.get("type") == "image_url"]
        self.assertEqual(len(att), 50)                      # all attached pages still images
        self.assertEqual(len(viewed), 30)                   # viewed images pruned down to the low mark

    def test_pdf_too_big_for_the_window_share_keeps_the_view_pages_route(self):
        import tempfile
        from pathlib import Path
        from unittest import mock
        from harness.orchestrator import Orchestrator
        from harness.tools import docs
        from tests.test_claude_pages import flags
        from tests.test_fix_loop import dump_registry
        wd = Path(tempfile.mkdtemp())
        (wd / "docs" / "e9").mkdir(parents=True)
        (wd / "docs" / "e9" / "ab12_big.pdf").write_bytes(b"%PDF-1.4 fake")
        llm = ScriptLLM([final_step("done")], window=131_072)
        o = Orchestrator(workdir=str(wd), llm=llm, effort="light", stream_content=False, tools=dump_registry())
        task = "[Attached] Document big.pdf: 400 pages. Original file (for view_pages): /work/docs/e9/ab12_big.pdf\n\nq"
        with mock.patch.object(docs, "pdf_page_count", return_value=400), \
                mock.patch.object(docs, "pdf_pages_for_message") as render, flags(attach_pdf_pages=600):
            run(o.run(task))
        render.assert_not_called()                          # skipped before rendering anything
        self.assertFalse(any(isinstance(m.get("content"), list) for m in llm.requests[0] if m["role"] == "user"))


class TestNothinkSampling(unittest.TestCase):
    """Qwen3.6 card, instruct mode 0.7 / 0.80 / presence 1.5, for non-thinking calls without their own temperature."""

    def test_default_none_keeps_the_old_values(self):
        r = VLLMClient(model="stub").build_request([{"role": "user", "content": "x"}], enable_thinking=False)
        s = settings().llm
        self.assertEqual((r["temperature"], r["top_p"]), (s.temperature, s.top_p))

    def test_card_values_apply_only_without_an_own_temperature(self):
        with patched(settings().llm, nothink_temperature=0.7, nothink_top_p=0.8, nothink_presence_penalty=1.5):
            cl = VLLMClient(model="stub")
            r = cl.build_request([{"role": "user", "content": "x"}], enable_thinking=False)
            self.assertEqual((r["temperature"], r["top_p"], r["presence_penalty"]), (0.7, 0.8, 1.5))
            ocr = cl.build_request([{"role": "user", "content": "x"}], enable_thinking=False, temperature=0.1)
            self.assertEqual(ocr["temperature"], 0.1)
            self.assertNotIn("presence_penalty", ocr)              # the transcription ladder keeps presence 0
            think = cl.build_request([{"role": "user", "content": "x"}])
            self.assertEqual(think["top_p"], settings().llm.top_p)


if __name__ == "__main__":
    unittest.main()
