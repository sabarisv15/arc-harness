"""Fix Y (patch_in_place): a file `write` made in this message is changed with edit, never written whole again until a
new message. Owner 2026-10-31 (Qwen tester's rule); logs: cube.html and junction.html were rewritten whole before one
test (~270 s per rewrite)."""
from __future__ import annotations

import asyncio
import os
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
os.environ.setdefault("ARCNAVE_DATA_DIR", tempfile.mkdtemp(prefix="arcnave_pip_"))

from harness import prompts                                 # noqa: E402
from harness.config import settings                         # noqa: E402
from harness.sandbox import Sandbox                         # noqa: E402
from harness.tools import ToolContext                       # noqa: E402
from harness.tools import fs                                # noqa: E402


def run(coro):
    return asyncio.run(coro)


def _ctx() -> ToolContext:
    sb = Sandbox(tempfile.mkdtemp(prefix="work_"), backend="unsafe")
    return ToolContext(sb, sb.workdir, "sess-pip")


class TestPatchInPlace(unittest.TestCase):
    def setUp(self):
        self.f = settings().fixes
        self.old = self.f.patch_in_place

    def tearDown(self):
        self.f.patch_in_place = self.old

    def test_second_write_in_one_message_is_refused(self):
        self.f.patch_in_place = True
        ctx = _ctx()
        ctx.extra["written_this_run"] = set()
        self.assertTrue(run(fs.write(ctx, "/work/cube.html", "<p>v1</p>")).startswith("created"))
        out = run(fs.write(ctx, "/work/cube.html", "<p>v2</p>"))
        self.assertIn("[error]", out)
        self.assertIn("edit", out)
        self.assertEqual(Path(ctx.sandbox.host_path("/work/cube.html")).read_text(), "<p>v1</p>")
        self.assertTrue(run(fs.edit(ctx, "/work/cube.html", "v1", "v2")).startswith("edited"))   # patching still works

    def test_new_message_allows_one_rewrite(self):
        self.f.patch_in_place = True
        ctx = _ctx()
        ctx.extra["written_this_run"] = set()
        run(fs.write(ctx, "/work/a.html", "one"))
        ctx.extra["written_this_run"] = set()                  # what Orchestrator.run does for each message
        self.assertTrue(run(fs.write(ctx, "/work/a.html", "two")).startswith("replaced"))
        self.assertIn("[error]", run(fs.write(ctx, "/work/a.html", "three")))

    def test_other_files_and_flag_off_unchanged(self):
        self.f.patch_in_place = True
        ctx = _ctx()
        run(fs.write(ctx, "/work/a.py", "x=1"))
        self.assertTrue(run(fs.write(ctx, "/work/b.py", "y=2")).startswith("created"))
        self.f.patch_in_place = False
        self.assertTrue(run(fs.write(ctx, "/work/a.py", "x=2")).startswith("replaced"))

    def test_prompt_line_only_when_on(self):
        sys_text = prompts.SYSTEM
        self.f.patch_in_place = False
        self.assertNotIn(prompts.PATCH_RULE, prompts.with_round_lines(sys_text, self.f, 32768))
        self.f.patch_in_place = True
        out = prompts.with_round_lines(sys_text, self.f, 32768)
        self.assertEqual(out.count(prompts.PATCH_RULE), 1)
        self.assertLess(out.index(prompts.PATCH_RULE), out.index("</working_method>"))


if __name__ == "__main__":
    unittest.main()
