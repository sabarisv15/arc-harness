"""2026-10-29 prompt and skill fixes (docs/anthropic-rules/16): skill-first, scope, commit, output and table_rows.py."""
import importlib.util
import re
import subprocess
import sys
import unittest
from pathlib import Path

from harness import prompts
from harness.tools import skill as skill_tool

ROOT = Path(__file__).resolve().parents[1]
TABLE_ROWS = ROOT / "skills" / "pdf-tools" / "scripts" / "table_rows.py"


class TestSystemPrompt(unittest.TestCase):
    def test_skill_is_the_first_tool_call_for_file_tasks(self):
        # Claude.ai Opus 4.8: SKILL.md is viewed first, before the user's file and before any code
        self.assertIn("your first\n   tool call is load_skill", prompts.SYSTEM)
        self.assertIn("before you read the file or run code", prompts.SYSTEM)
        self.assertIn("as your first tool call", skill_tool._DESC)
        self.assertNotIn("deliverable", skill_tool._DESC)

    def test_scope_commit_and_effort_lines(self):
        self.assertIn("Do not narrow, widen or swap the request", prompts.SYSTEM)          # Fable 5.1 scope
        self.assertIn("Choose an approach and commit to it", prompts.SYSTEM)                # best practices
        self.assertIn("a simple question gets a direct answer", prompts.SYSTEM)            # effort to the ask

    def test_final_answer_lines(self):
        self.assertIn("Ask at most one question per reply", prompts.SYSTEM)                 # Claude.ai Opus 5.5
        self.assertIn("short preview of each tool's output", prompts.SYSTEM)               # Fable 5.1 hidden output
        self.assertIn("only where the content needs them", prompts.SYSTEM)

    def test_working_method_is_numbered_in_order(self):
        wm = prompts.SYSTEM.split("<working_method>", 1)[1].split("</working_method>", 1)[0]
        nums = [int(n) for n in re.findall(r"^(\d+)\. ", wm, re.M)]
        self.assertEqual(nums, list(range(1, len(nums) + 1)))


class TestTableRows(unittest.TestCase):
    def run_script(self, *args):
        return subprocess.run([sys.executable, str(TABLE_ROWS), *args], capture_output=True, text=True)

    def test_help(self):
        r = self.run_script("--help")
        self.assertEqual(r.returncode, 0)
        self.assertIn("pdfplumber", r.stdout)

    @unittest.skipIf(importlib.util.find_spec("pdfplumber") is not None, "pdfplumber installed")
    def test_missing_pdfplumber_points_to_the_bbox_route(self):
        r = self.run_script("/nonexistent.pdf", "1", "1")
        self.assertEqual(r.returncode, 2)
        self.assertIn("bbox route", r.stdout)

    def test_skill_names_the_script_and_the_one_page_first_step(self):
        body = (ROOT / "skills" / "pdf-tools" / "SKILL.md").read_text(encoding="utf-8")
        self.assertIn("scripts/table_rows.py", body)
        self.assertIn("One page first", body)


class TestPathScopedSkills(unittest.TestCase):
    """Claude Code `paths` skills: opening a matching file loads the skill without a load_skill call."""

    def orch(self, wd):
        import types
        from harness.orchestrator import Orchestrator
        from harness.skills import SkillRegistry
        o = Orchestrator.__new__(Orchestrator)
        o.workdir, o.skills = str(wd), SkillRegistry(str(ROOT / "skills"))
        o.tctx = types.SimpleNamespace(extra={}, skills=o.skills, sandbox=types.SimpleNamespace(workdir=str(wd)))
        o.traj = types.SimpleNamespace(record=lambda *a, **k: None)
        return o

    def call(self, name, **args):
        from harness.llm import ToolCall
        return ToolCall(id="c1", name=name, arguments=args)

    def test_attached_pdf_loads_pdf_tools_before_the_first_call(self):
        import tempfile
        wd = Path(tempfile.mkdtemp())
        (wd / "docs" / "e9" / "pages").mkdir(parents=True)
        o = self.orch(wd)
        task = ("[Attached] Document result.pdf: 400 pages. Parsed text at /work/docs/e9/pages/NNN.md (one file per page). "
                "Original file (for view_pages): /work/docs/e9/5bcf21_result.pdf view_pages shows any page.\n\nList the arrears.")
        note = o._attached_skill_note(task)
        self.assertIn("You attached /work/docs/e9/5bcf21_result.pdf", note)
        self.assertIn('<skill_content name="pdf-tools">', note)
        self.assertTrue((wd / ".skills" / "pdf-tools" / "scripts" / "table_rows.py").exists())
        self.assertIsNone(o._path_skill_note(self.call("view_pages", path="/work/docs/e9/5bcf21_result.pdf")))  # once

    def test_scanned_pdf_and_csv_attachments(self):
        import tempfile
        o = self.orch(Path(tempfile.mkdtemp()))
        scan = ("[Attached] Document scan.pdf: 3 pages, 0 chars, 0 figures. Parsed text at /work/docs/s1/pages/NNN.md. "
                "Original file (for view_pages): /work/docs/s1/ab12_scan.pdf Pages 1-3 are scans with no usable text layer.")
        self.assertIn("pdf-tools", o._attached_skill_note(scan))
        o2 = self.orch(Path(tempfile.mkdtemp()))
        csv_note = "[Attached] Document marks.csv: 1 pages. Original file (for view_pages): /work/docs/c1/9f_marks.csv"
        self.assertIn("xlsx-analysis", o2._attached_skill_note(csv_note))

    def test_typed_paths_and_page_text_do_not_load(self):
        import tempfile
        o = self.orch(Path(tempfile.mkdtemp()))
        self.assertIsNone(o._attached_skill_note("please read /work/docs/e9/5bcf21_result.pdf"))   # not an [Attached] line
        self.assertIsNone(o._path_skill_note(self.call("read", path="/work/docs/e9/pages/241.md")))  # page text: no glob

    def test_csv_upload_loads_xlsx_analysis_but_own_rows_csv_does_not(self):
        import tempfile
        wd = Path(tempfile.mkdtemp())
        (wd / "docs" / "c1").mkdir(parents=True)
        (wd / "docs" / "c1" / "marks.csv").write_text("a,b\n1,2\n")
        o = self.orch(wd)
        self.assertIsNone(o._path_skill_note(self.call("read", path="/work/rows/page_241.csv")))
        self.assertIn("xlsx-analysis", o._path_skill_note(self.call("bash", cmd="head -5 /work/docs/c1/marks.csv")))

    def test_other_tools_and_paths_do_nothing(self):
        import tempfile
        o = self.orch(Path(tempfile.mkdtemp()))
        self.assertIsNone(o._path_skill_note(self.call("grep", pattern="x", path="/work/docs/e9/a.pdf")))
        self.assertIsNone(o._path_skill_note(self.call("write", path="/work/report.md", content="x")))
        self.assertIsNone(o._path_skill_note(self.call("bash", cmd="cat /work/a.pdf | head")))


class TestBudgetAfterStoppedRun(unittest.TestCase):
    """Bug from t_6fb82bea8f (2026-10-29): Q1 was stopped at 1340 s with no answer, so Q2 started with Q1's spent
    budget (steps 42, used 1.05) and got budget_stop before its first step."""

    def test_message_after_a_stopped_first_run_gets_its_own_budget(self):
        import tempfile
        from harness.orchestrator import Orchestrator
        from tests.test_fix_c_loop import ScriptLLM, dump_registry, final_step, run
        o = Orchestrator(workdir=tempfile.mkdtemp(), llm=ScriptLLM([final_step("answer two")]), effort="light",
                         stream_content=False, tools=dump_registry())
        o.hstate.steps, o.hstate.tokens = 42, 515_752           # spent by the stopped first run
        self.assertFalse(o.had_answer)
        r = run(o.run_session("second question"))
        self.assertEqual(r.final, "answer two")
        self.assertNotIn("budget_stop", r.interventions)


class TestAttachedPdfPages(unittest.TestCase):
    """Claude PDF support (BUILD-25-07 / -10): an attached PDF's pages, each image with its text, come before the
    question in the first request; t_6fb82bea8f spent 7 view_pages calls and 3 subagents fetching 12 scanned pages."""

    def setUp(self):
        from unittest import mock
        from harness.tools import docs
        from tests.test_claude_pages import HAVE_PIL, LONG, sideways_render
        if not HAVE_PIL:
            self.skipTest("Pillow missing")
        self.docs = docs
        self.patches = [mock.patch.object(docs, "render_pdf_page_long_side", side_effect=sideways_render),
                        mock.patch.object(docs, "pdf_page_text", side_effect=lambda pdf, pg, layout=False: "" if pg == 2 else f"text layer page {pg} " + LONG)]
        for p in self.patches:
            p.start()

    def tearDown(self):
        for p in self.patches:
            p.stop()

    def first_request(self, n_pages, **ingest):
        import tempfile
        from unittest import mock
        from harness.orchestrator import Orchestrator
        from tests.test_claude_pages import flags
        from tests.test_fix_c_loop import ScriptLLM, dump_registry, final_step, run
        wd = Path(tempfile.mkdtemp())
        (wd / "docs" / "e9").mkdir(parents=True)
        (wd / "docs" / "e9" / "ab12_kvb.pdf").write_bytes(b"%PDF-1.4 fake")
        llm = ScriptLLM([final_step("done")])
        o = Orchestrator(workdir=str(wd), llm=llm, effort="light", stream_content=False, tools=dump_registry())
        task = (f"[Attached] Document kvb.pdf: {n_pages} pages, 12 chars. Original file (for view_pages): "
                "/work/docs/e9/ab12_kvb.pdf\n\nExtract every transaction.")
        with mock.patch.object(self.docs, "pdf_page_count", return_value=n_pages), flags(**ingest):
            run(o.run(task))
        return [m for m in llm.requests[0] if m["role"] == "user"]

    def test_pages_with_their_text_come_before_the_question(self):
        users = self.first_request(3, attach_pdf_pages=20)
        parts = users[0]["content"]                                   # the request joins the turn's user messages
        self.assertIn("[Attached pages] /work/docs/e9/ab12_kvb.pdf: all 3 pages", parts[0]["text"])
        kinds = [p["type"] for p in parts[1:10]]
        self.assertEqual(kinds, ["text", "image_url", "text"] * 3)                 # label, image, that page's text
        self.assertIn("Extract every transaction", parts[10]["text"])             # the question after the pages
        self.assertEqual(parts[1]["text"], "## Page 1 of ab12_kvb.pdf")
        self.assertIn("text layer page 1", parts[3]["text"])
        self.assertIn("(no text layer: this page is a scan; read the image)", parts[6]["text"])

    def test_long_pdf_or_off_keeps_the_view_pages_route(self):
        for n, cap in ((21, 20), (3, 0)):
            users = self.first_request(n, attach_pdf_pages=cap)
            self.assertFalse(any(isinstance(m["content"], list) for m in users), (n, cap))


if __name__ == "__main__":
    unittest.main()
