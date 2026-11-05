"""transcribe_pages (2026-10-30): prompt chaining for scanned multi-page tables (ENG1-01-12/13). Each page is one vision
call with only that page's image and thinking off; transcripts land in /work/rows/page_NNN.md.
No GPU and no model server: the vision call goes to a fake.
Run: python -m unittest tests.test_fix_transcribe_pages"""
from __future__ import annotations

import asyncio
import os
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
os.environ.setdefault("ARCNAVE_DATA_DIR", tempfile.mkdtemp(prefix="arcnave_tp_"))
os.environ.setdefault("ARCNAVE_RUN_QUEUE", "0")

from harness.tools import AGENT_TOOLS, default_registry, transcribe  # noqa: E402
from harness.tools.base import ToolContext  # noqa: E402


def run(coro):
    loop = asyncio.new_event_loop()
    try:
        return loop.run_until_complete(coro)
    finally:
        loop.close()


class FakeSandbox:
    def __init__(self, root: Path):
        self.workdir = str(root)

    def host_path(self, sp: str) -> Path:
        if sp.startswith("/work"):
            sp = sp[len("/work"):].lstrip("/")
        return (Path(self.workdir) / sp).resolve()


class FakeLLM:
    """One reply per page; records each call's images, thinking flag and prompt."""

    def __init__(self, bad_first=()):
        self.calls, self.bad_first, self.seen = [], set(bad_first), set()

    async def chat(self, msgs, enable_thinking=None, max_tokens=None, reasoning_effort=None, temperature=None):
        parts = msgs[0]["content"]
        text = parts[-1]["text"]
        pg = int(text.split("This is page ")[1].split(" ")[0])
        self.calls.append({"page": pg, "images": sum(1 for p in parts if p.get("type") == "image_url"),
                           "thinking": enable_thinking, "temperature": temperature, "text": text})
        if pg in self.bad_first and pg not in self.seen:
            self.seen.add(pg)
            return SimpleNamespace(content="", finish_reason="stop")
        body = (f"Statement page {pg}\n| Date | Debit | Credit | Balance |\n|---|---|---|---|\n"
                f"| 0{pg}/04 | 10.00 | | {100 - pg}.00 |\n| 1{pg}/04 | | 5.00 | {105 - pg}.00 |\n")
        return SimpleNamespace(content=body, finish_reason="stop")


def make_ctx(llm):
    root = Path(tempfile.mkdtemp(prefix="work_"))
    (root / "s.pdf").write_bytes(b"%PDF-1.4 fake")
    return ToolContext(sandbox=FakeSandbox(root), workdir=str(root), session_id="t", llm=llm), root


class TestTranscribePages(unittest.TestCase):
    def setUp(self):
        self.p = [mock.patch.object(transcribe, "render_pdf_page_long_side", return_value=b"\xff\xd8jpeg"),
                  mock.patch.object(transcribe, "pdf_page_count", return_value=4)]
        for x in self.p:
            x.start()

    def tearDown(self):
        for x in self.p:
            x.stop()

    def test_one_call_per_page_thinking_off_files_written(self):
        llm = FakeLLM()
        ctx, root = make_ctx(llm)
        out = run(transcribe.transcribe_pages(ctx, "/work/s.pdf", pages=[2, 3], focus="Date, Debit, Credit, Balance"))
        self.assertEqual(sorted(c["page"] for c in llm.calls), [2, 3])
        self.assertTrue(all(c["images"] == 1 for c in llm.calls))           # only that page's image
        self.assertTrue(all(c["thinking"] is False for c in llm.calls))
        self.assertIn("What matters on this page: Date, Debit, Credit, Balance", llm.calls[0]["text"])
        self.assertTrue((root / "rows" / "page_002.md").read_text().startswith("Statement page 2"))
        self.assertIn("/work/rows/page_003.md: 3 table lines", out)        # header + 2 rows, separator not counted
        self.assertIn("last row:  | 13/04 | | 5.00 | 102.00 |", out)
        self.assertIn("never paste rows into the script", out)

    def test_default_is_every_page(self):
        llm = FakeLLM()
        ctx, root = make_ctx(llm)
        run(transcribe.transcribe_pages(ctx, "/work/s.pdf"))
        self.assertEqual(sorted(c["page"] for c in llm.calls), [1, 2, 3, 4])
        self.assertEqual(sorted(x.name for x in (root / "rows").iterdir()),
                         ["page_001.md", "page_002.md", "page_003.md", "page_004.md"])

    def test_empty_reply_retries_warmer(self):
        llm = FakeLLM(bad_first=[1])
        ctx, _ = make_ctx(llm)
        out = run(transcribe.transcribe_pages(ctx, "/work/s.pdf", pages=[1]))
        temps = [c["temperature"] for c in llm.calls]
        self.assertEqual(len(temps), 2)
        self.assertLess(temps[0], temps[1])
        self.assertNotIn("NOT read cleanly", out)

    def test_errors(self):
        ctx, _ = make_ctx(FakeLLM())
        self.assertIn("do not exist", run(transcribe.transcribe_pages(ctx, "/work/s.pdf", pages=[5])))
        self.assertIn("not found", run(transcribe.transcribe_pages(ctx, "/work/zz_unknown_name_.pdf")))
        with mock.patch.object(transcribe, "MAX_PAGES_PER_CALL", 2):
            self.assertIn("at most 2 per call", run(transcribe.transcribe_pages(ctx, "/work/s.pdf", pages=[1, 2, 3])))
        no_llm = ToolContext(sandbox=ctx.sandbox, workdir=ctx.workdir, session_id="t", llm=None)
        self.assertIn("no vision model", run(transcribe.transcribe_pages(no_llm, "/work/s.pdf")))

    def test_registered_but_not_offered(self):
        # ARCNAVE-DESKTOP 2026-11-01: page images instead (harness/tools/__init__.py)
        self.assertNotIn("transcribe_pages", AGENT_TOOLS)
        self.assertIsNotNone(default_registry.get("transcribe_pages"))


if __name__ == "__main__":
    unittest.main()
