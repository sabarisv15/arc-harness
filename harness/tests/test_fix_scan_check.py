"""Z (2026-11-02, E-waste stock register, t_e7a3919e36 / t_e33a2e30f1): 15 of 38 scanned pages came back cut off and were
never looked at, and a later answer said entries were "re-verified against the page images" for pages whose image was
never attached. Sources: BUILD-36-22 (audit each claim against a tool result, say what is unverified), BUILD-25-07
(Claude's PDF support gives the model each page's image), the Claude Code Stop hook (a block keeps the agent working with
the reason) and the Harness² plugin rule (a step the model must not skip goes in the tool loop). Flag fixes.scan_check.
No GPU and no model server.
Run: python -m unittest tests.test_fix_scan_check"""
from __future__ import annotations

import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
os.environ.setdefault("ARCNAVE_DATA_DIR", tempfile.mkdtemp(prefix="arcnave_sc_"))
os.environ.setdefault("ARCNAVE_RUN_QUEUE", "0")

from harness.config import settings  # noqa: E402
from harness.fixes import SCAN_CLAIM_NOTE, scan_check, scan_record  # noqa: E402
from harness.orchestrator import Orchestrator  # noqa: E402
from harness.tools import transcribe  # noqa: E402
from harness.tools.base import Tool, ToolRegistry  # noqa: E402
from tests.test_fix_c_loop import run  # noqa: E402
from harness.llm import LLMResult  # noqa: E402
from tests.test_fix_loop import ScriptLLM, call, final_step, patched  # noqa: E402
from tests.test_fix_transcribe_pages import FakeLLM, make_ctx  # noqa: E402

PDF = "/d/E-waste/Stock register/ewaste stock.pdf"
CLAIM = "All 61 items found; the doubtful entries were re-verified against the actual register page images."


def step(name, **args):
    return lambda msgs: LLMResult(tool_calls=call(name, **args), finish_reason="tool_calls", prompt_tokens=100)


def scan(ocr=(), unclear=(), seen=()):
    return {PDF: {"ocr": set(ocr), "unclear": set(unclear), "seen": set(seen)}}


class TestScanCheck(unittest.TestCase):
    def test_cut_off_pages_not_looked_at(self):
        hit = scan_check(scan(range(1, 39), [1, 2, 3, 5], [38]), "Done.", {PDF})
        self.assertEqual(hit[0], "unclear_unseen")
        self.assertIn("ewaste stock.pdf page(s) 1-3, 5", hit[1])

    def test_cut_off_pages_of_an_earlier_message_do_not_block(self):
        self.assertIsNone(scan_check(scan(range(1, 39), [1, 2], [38]), "Hi again.", set()))

    def test_looking_at_the_cut_off_pages_clears_it(self):
        self.assertIsNone(scan_check(scan(range(1, 39), [1, 2], [1, 2, 38]), "Done.", {PDF}))

    def test_image_claim_on_ocr_only_pages(self):
        hit = scan_check(scan(range(1, 39), [], [1, 2, 10, 14, 38]), CLAIM)
        self.assertEqual(hit[0], "image_claim")
        self.assertIn("page(s) 1-2, 10, 14, 38", hit[1])                 # what was seen
        self.assertIn("3-9, 11-13, 15-37", hit[1])                         # what is OCR only

    def test_zoom_claim_counts(self):
        hit = scan_check(scan([19], [], []), "the zoomed page shows P1007")
        self.assertEqual(hit[0], "image_claim")
        self.assertIn("are none", hit[1])

    def test_no_claim_or_every_page_seen(self):
        self.assertIsNone(scan_check(scan(range(1, 5), [], []), "Item 10 is 2 Nos on page 10 (from the OCR text)."))
        self.assertIsNone(scan_check(scan(range(1, 5), [], range(1, 5)), CLAIM))
        self.assertIsNone(scan_check({}, CLAIM))


class TestTranscribeRecords(unittest.TestCase):
    def test_transcribe_records_ocr_and_unclear_pages(self):
        class CutLLM(FakeLLM):
            async def chat(self, msgs, **kw):
                r = await super().chat(msgs, **kw)
                if "This is page 2 " in msgs[0]["content"][-1]["text"]:
                    r.finish_reason = "length"
                return r
        with mock.patch.object(transcribe, "render_pdf_page_long_side", return_value=b"\xff\xd8jpeg"), \
                mock.patch.object(transcribe, "pdf_page_count", return_value=3):
            ctx, root = make_ctx(CutLLM())
            out = run(transcribe.transcribe_pages(ctx, "/work/s.pdf"))
        self.assertIn("NOT read cleanly", out)
        rec = next(iter(ctx.extra["scan_pages"].values()))
        self.assertEqual(rec["ocr"], {1, 2, 3})
        self.assertEqual(rec["unclear"], {2})
        self.assertEqual(rec["seen"], set())
        self.assertEqual(len(ctx.extra["scan_run"]), 1)


def scan_registry(seen_pages=()):
    reg = ToolRegistry()

    async def fake_transcribe(ctx):
        scan_record(ctx.extra, PDF, "ocr", range(1, 39))
        scan_record(ctx.extra, PDF, "unclear", [1, 2])
        return "[transcribe_pages] 38 page(s)"

    async def fake_view(ctx, pages=None):
        scan_record(ctx.extra, PDF, "seen", pages or [])
        return "[view_pages] attached"
    reg.register(Tool("fake_transcribe", "transcribe", {"type": "object", "properties": {}}, fake_transcribe))
    reg.register(Tool("fake_view", "view", {"type": "object", "properties": {"pages": {"type": "array"}}}, fake_view,
                      read_only=True))
    return reg


def orch(steps):
    llm = ScriptLLM(steps)
    return Orchestrator(workdir=tempfile.mkdtemp(), llm=llm, effort="light", stream_content=False,
                        tools=scan_registry()), llm


def notes(o):
    return [m["content"] for m in o.ctx.messages if m["role"] == "system" and "transcribe_pages" in str(m["content"])]


class TestLoop(unittest.TestCase):
    def test_off_answers_without_a_note(self):
        with patched(settings().fixes, scan_check=False):
            o, _ = orch([step("fake_transcribe"), final_step("done")])
            r = run(o.run("check stock"))
        self.assertEqual(r.final, "done")
        self.assertEqual(notes(o), [])

    def test_on_sends_the_agent_back_once_then_accepts(self):
        with patched(settings().fixes, scan_check=True):
            o, llm = orch([step("fake_transcribe"), final_step("first"), step("fake_view", pages=[1, 2]),
                           final_step("second")])
            r = run(o.run("check stock"))
        self.assertEqual(r.final, "second")
        self.assertEqual(len(notes(o)), 1)
        self.assertIn("1-2", notes(o)[0])

    def test_at_most_one_note_per_message(self):
        with patched(settings().fixes, scan_check=True):
            o, _ = orch([step("fake_transcribe"), final_step("first"), final_step("second")])
            r = run(o.run("check stock"))
        self.assertEqual(r.final, "second")
        self.assertEqual(len(notes(o)), 1)

    def test_claim_in_a_later_message_and_state_survives_reload(self):
        with patched(settings().fixes, scan_check=True):
            o, _ = orch([step("fake_transcribe"), step("fake_view", pages=[1, 2, 38]), final_step("found it")])
            run(o.run("check stock"))
            o.save_state()
            o2 = Orchestrator(workdir=o.workdir, llm=ScriptLLM([final_step(CLAIM), final_step("p1, p2, p38 seen; rest OCR")]),
                              effort="light", stream_content=False, tools=scan_registry(), session_id=o.session_id)
            self.assertTrue(o2.load_state())
            self.assertEqual(o2.tctx.extra["scan_pages"][PDF]["seen"], {1, 2, 38})
            r = run(o2.follow_up("check with annexure"))
        self.assertEqual(r.final, "p1, p2, p38 seen; rest OCR")
        claim = [m["content"] for m in o2.ctx.messages if m["role"] == "system"
                 and SCAN_CLAIM_NOTE.split(",")[0] in str(m["content"])]
        self.assertEqual(len(claim), 1)
        self.assertIn("3-37", claim[0])


if __name__ == "__main__":
    unittest.main()
