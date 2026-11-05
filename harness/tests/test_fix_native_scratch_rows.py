"""2026-11-01 (E-waste chat, desktop app): transcribe_pages wrote rows/page_NNN.md into the user's folder, and a later
turn reused those garbled files instead of looking at the pages. Working data goes in the chat's scratch folder, like
Claude Code's scratchpad (temporary files in a session folder, never in the project)."""
import tempfile
import unittest
from pathlib import Path

from harness.sandbox import Sandbox
from harness.tools.skill import native_paths


def native_sandbox():
    sb = Sandbox(tempfile.mkdtemp(), backend="native")
    sb.scratch = Path(tempfile.mkdtemp()) / "scratchpad"
    sb.scratch.mkdir()
    return sb


class TestNativeScratchRows(unittest.TestCase):
    def test_rows_resolve_to_the_scratch_folder(self):
        sb = native_sandbox()
        self.assertEqual(sb.host_path("/work/rows/page_001.md"), (sb.scratch / "rows" / "page_001.md").resolve())
        self.assertEqual(sb.host_path("/work/rows"), (sb.scratch / "rows").resolve())
        self.assertEqual(sb.host_path("/work/rows2.csv"), (Path(sb.workdir) / "rows2.csv").resolve())  # not rows/
        self.assertEqual(sb.host_path("/work/f.pdf"), (Path(sb.workdir) / "f.pdf").resolve())
        with self.assertRaises(PermissionError):
            sb.host_path("/work/rows/../../x")

    def test_scratchpad_resolves_to_the_scratch_folder(self):
        # 2026-11-04: /work/scratchpad/FINDINGS.md landed in <folder>/scratchpad and the next chat read it
        sb = native_sandbox()
        self.assertEqual(sb.host_path("/work/scratchpad/FINDINGS.md"), (sb.scratch / "FINDINGS.md").resolve())
        self.assertEqual(sb.host_path("/work/scratchpad"), sb.scratch.resolve())
        self.assertEqual(sb.host_path("/work/scratchpad2.md"), (Path(sb.workdir) / "scratchpad2.md").resolve())
        with self.assertRaises(PermissionError):
            sb.host_path("/work/scratchpad/../../x")

    def test_skill_text_names_the_scratch_rows(self):
        sb = native_sandbox()
        out = native_paths(sb, "written to `/work/rows/page_NNN.md`; read /work/f.pdf")
        self.assertIn(sb.bash_path(str(sb.scratch)).rstrip("/") + "/rows/page_NNN.md", out)
        self.assertIn("read f.pdf", out)

    def test_without_scratch_rows_stay_in_the_folder(self):
        sb = Sandbox(tempfile.mkdtemp(), backend="native")
        self.assertEqual(sb.host_path("/work/rows/page_001.md"), (Path(sb.workdir) / "rows" / "page_001.md").resolve())
        self.assertEqual(native_paths(sb, "/work/rows/a.md"), "rows/a.md")


class TestNativeSubagentEnvironment(unittest.TestCase):
    """2026-11-01: a research subagent had no <environment> (it took the Windows folder for a Linux /work sandbox) and
    replaced its parent's scratch folder on the shared sandbox."""

    def test_subagent_gets_the_folder_and_its_parents_scratch(self):
        from harness.llm import VLLMClient
        from harness.orchestrator import Orchestrator
        from harness.subagents import SUBAGENT_PROMPTS
        sb = native_sandbox()                                     # the parent's sandbox, scratch folder already set
        mine = sb.scratch
        sub = Orchestrator(workdir=sb.workdir, llm=VLLMClient(model="mock-tutor"), stream_content=False,
                           sandbox=sb, session_id="t_parent-subres1", system_prompt=SUBAGENT_PROMPTS["research"])
        self.assertEqual(sb.scratch, mine)                        # the parent's scratch folder is kept
        system = sub.ctx.system_messages()[0]["content"]
        self.assertIn("You are a Research subagent", system)
        self.assertIn("<environment>", system)
        self.assertIn("You work directly in the user's own folder", system)
        self.assertIn(sb.bash_path(str(mine)), system)


if __name__ == "__main__":
    unittest.main()
