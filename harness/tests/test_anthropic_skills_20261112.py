"""2026-11-12 (owner): Anthropic's skills are used word for word (anthropics/skills commit 2c5958e, Apache 2.0 per
skill LICENSE.txt). pdf, docx, pptx and xlsx replace pdf-tools, pdf-report, docx-writer, pptx-deck and xlsx-analysis
(moved to D:\\Testing arcnaves\\retired-skills-2026-11-12); six more are added. ArcNave's own skills stay: chart,
neet-solver, research, tamil-terms. Only skills with an Apache LICENSE.txt are used: doc-coauthoring has no licence
file (and the repo has no root licence), so it is not copied."""
from __future__ import annotations

import filecmp
import re
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from harness import skills as skills_mod  # noqa: E402
from harness.skills import SkillRegistry  # noqa: E402

SKILLS = ROOT / "skills"
REFERENCE = ROOT.parent / "docs" / "reference" / "anthropic-raw" / "skills-repo-2c5958e" / "skills"
ANTHROPIC = ("docx", "pdf", "pptx", "xlsx", "frontend-design", "skill-creator", "theme-factory",
             "discernment-nudge", "canvas-design", "algorithmic-art")
ARCNAVE = ("chart", "neet-solver", "research", "tamil-terms")
RETIRED = ("pdf-tools", "pdf-report", "docx-writer", "pptx-deck", "xlsx-analysis")


def _files(d: Path):
    return sorted(p.relative_to(d).as_posix() for p in d.rglob("*")
                  if p.is_file() and "__pycache__" not in p.parts and p.name != skills_mod.PATHS_FILE)


class TestVerbatim(unittest.TestCase):
    @unittest.skipUnless(REFERENCE.exists(), "reference copy of anthropics/skills missing")
    def test_every_file_is_byte_identical_to_anthropic(self):
        for name in ANTHROPIC:
            ours, theirs = SKILLS / name, REFERENCE / name
            self.assertEqual(_files(ours), _files(theirs), name)
            for rel in _files(theirs):
                self.assertTrue(filecmp.cmp(ours / rel, theirs / rel, shallow=False), f"{name}/{rel}")

    def test_each_keeps_its_licence(self):
        for name in ANTHROPIC:
            self.assertIn("Apache License", (SKILLS / name / "LICENSE.txt").read_text(encoding="utf-8"), name)
        self.assertTrue((SKILLS / "ANTHROPIC_THIRD_PARTY_NOTICES.md").exists())

    def test_catalog(self):
        names = SkillRegistry(str(SKILLS)).names()
        for n in ANTHROPIC + ARCNAVE:
            self.assertIn(n, names)
        for n in RETIRED + ("doc-coauthoring",):
            self.assertNotIn(n, names)

    def test_folded_descriptions_parse(self):
        # discernment-nudge uses `description: >`; the YAML path must read the text, not ">"
        sk = SkillRegistry(str(SKILLS)).get("discernment-nudge")
        self.assertGreater(len(sk.description), 40)
        self.assertNotEqual(sk.description.strip(), ">")


class TestArcnaveSkills(unittest.TestCase):
    PAT = re.compile(r"(?:/work/\.skills/([a-z0-9-]+)/|(?<![\w/.-]))((?:scripts|references|assets)/[A-Za-z0-9_.-]+)")

    def test_no_retired_skill_is_named(self):
        for name in ARCNAVE:
            text = (SKILLS / name / "SKILL.md").read_text(encoding="utf-8")
            for old in RETIRED:
                self.assertNotIn(old, text, name)

    def test_named_paths_exist(self):
        bad = []
        for name in ARCNAVE:
            text = (SKILLS / name / "SKILL.md").read_text(encoding="utf-8")
            for m in self.PAT.finditer(text):
                skill, rel = m.group(1) or name, m.group(2).rstrip(".")
                if "<" not in rel and not (SKILLS / skill / rel).exists():
                    bad.append(f"{name} names {skill}/{rel}")
        self.assertEqual(bad, [])


class TestLoader(unittest.TestCase):
    def test_upload_globs_for_the_document_skills(self):
        r = SkillRegistry(str(SKILLS))
        self.assertEqual(r.for_paths(["docs/a1/x.pdf"]), ["pdf"])
        self.assertEqual(r.for_paths(["docs/a1/marks.csv"]), ["xlsx"])
        self.assertEqual(r.for_paths(["docs/a1/notes.docx"]), ["docx"])
        self.assertEqual(r.for_paths(["docs/a1/deck.pptx"]), ["pptx"])
        self.assertEqual(r.for_paths(["rows/page_001.csv"]), [])

    def test_whole_folder_is_copied_without_the_globs_file(self):
        r = SkillRegistry(str(SKILLS))
        wd = Path(tempfile.mkdtemp())
        r.materialize("canvas-design", str(wd))
        r.materialize("docx", str(wd))
        self.assertTrue((wd / ".skills" / "canvas-design" / "canvas-fonts").is_dir())
        self.assertTrue((wd / ".skills" / "docx" / "scripts" / "office" / "soffice.py").exists())
        self.assertFalse((wd / ".skills" / "docx" / skills_mod.PATHS_FILE).exists())

    def test_load_skill_names_the_folder_and_its_files(self):
        import types
        from harness.tools import skill as skill_tool
        wd = Path(tempfile.mkdtemp())
        ctx = types.SimpleNamespace(skills=SkillRegistry(str(SKILLS)), extra={},
                                    sandbox=types.SimpleNamespace(workdir=str(wd), backend="bwrap"))
        out = skill_tool.load_into(ctx, "pdf")
        self.assertIn('<skill_content name="pdf">', out)
        self.assertIn("Skill folder: /work/.skills/pdf/", out)
        self.assertIn("forms.md", out)
        self.assertIn("scripts/fill_fillable_fields.py", out)

    def test_long_resource_lists_are_grouped(self):
        res = skills_mod.resource_list(SKILLS / "canvas-design")
        self.assertTrue(any(x.startswith("canvas-fonts/ (") for x in res), res)
        self.assertLessEqual(len(res), 40)


class TestGrepLikeClaudeCode(unittest.TestCase):
    """Claude Code Grep (tools-reference "Grep tool behavior"): `type`, `multiline`, path globs with ** and braces."""

    def setUp(self):
        from harness.sandbox import Sandbox
        from harness.tools.base import ToolContext
        wd = Path(tempfile.mkdtemp())
        sb = Sandbox(str(wd), backend="unsafe")
        sb.self_test()
        self.ctx = ToolContext(sb, str(wd), "grep2")
        (wd / "src").mkdir()
        (wd / "src" / "a.py").write_text("def f():\n    return interface{}\n", encoding="utf-8")
        (wd / "n.md").write_text("alpha\nbeta gamma\n", encoding="utf-8")
        (wd / "x.json").write_text('{"alpha": 1}\n', encoding="utf-8")
        (wd / "y.csv").write_text("alpha,2\n", encoding="utf-8")

    def g(self, **kw):
        import asyncio
        from harness.tools import default_registry
        return asyncio.run(default_registry.get("grep").run(self.ctx, **kw))

    def test_type_filter(self):
        self.assertEqual(self.g(pattern="alpha", type="md").splitlines(), ["/work/n.md"])
        self.assertIn("unknown type", self.g(pattern="alpha", type="cobol"))

    def test_multiline_spans_lines_and_reports_the_start_line(self):
        self.assertIn("no matches", self.g(pattern=r"alpha\nbeta"))
        out = self.g(pattern=r"alpha.beta", multiline=True, output_mode="content")
        self.assertEqual(out.splitlines(), ["/work/n.md:1:alpha"])

    def test_path_globs_and_braces(self):
        self.assertEqual(self.g(pattern="alpha", glob="*.{json,csv}").splitlines(), ["/work/x.json", "/work/y.csv"])
        self.assertEqual(self.g(pattern=r"interface\{\}", glob="src/**/*.py").splitlines(), ["/work/src/a.py"])
        self.assertEqual(self.g(pattern=r"interface\{\}", glob="**/*.py").splitlines(), ["/work/src/a.py"])


    def test_glob_tool_braces_and_null_byte(self):
        import asyncio
        from harness.tools import default_registry
        out = asyncio.run(default_registry.get("glob").run(self.ctx, pattern="*.{json,csv}"))
        self.assertEqual(sorted(l.split()[0] for l in out.splitlines()), ["/work/x.json", "/work/y.csv"])
        out = asyncio.run(default_registry.get("glob").run(self.ctx, pattern="src/**/*.py"))
        self.assertTrue(out.startswith("/work/src/a.py"), out)
        self.assertIn("null byte", asyncio.run(default_registry.get("glob").run(self.ctx, pattern="a\x00b")))


class TestBashViewCountsAsRead(unittest.TestCase):
    """Claude Code Edit/Write: viewing one file with cat/nl/head/tail/sed -n/grep (no pipes) counts as reading it,
    unless the command printed none of its text."""

    def setUp(self):
        from harness.sandbox import Sandbox
        from harness.tools.base import ToolContext
        self.wd = Path(tempfile.mkdtemp())
        sb = Sandbox(str(self.wd), backend="unsafe")
        sb.self_test()
        self.ctx = ToolContext(sb, str(self.wd), "bv")
        (self.wd / "a.txt").write_text("alpha\nbeta\n", encoding="utf-8")

    def call(self, name, **kw):
        import asyncio
        from harness.tools import default_registry
        return asyncio.run(default_registry.get(name).run(self.ctx, **kw))

    def test_target_parsing(self):
        from harness.tools.fs import _bash_view_target as t
        self.assertEqual(t("cat a.txt"), ("a.txt", True))
        self.assertEqual(t("cat -A a.txt"), ("a.txt", False))
        self.assertEqual(t("head -n 40 a.txt"), ("a.txt", False))
        self.assertEqual(t("sed -n '1,5p' a.txt"), ("a.txt", False))
        self.assertEqual(t("grep -n beta a.txt"), ("a.txt", False))
        for bad in ("cat a.txt | head", "cat a.txt b.txt", "grep beta", "cat a.txt > b.txt", "cat $(ls)", "rm a.txt"):
            self.assertIsNone(t(bad), bad)

    def test_cat_then_edit_and_write(self):
        self.assertIn("before editing it", self.call("edit", path="/work/a.txt", old="beta", new="gamma"))
        self.call("bash", cmd="cat a.txt")
        self.assertIn("edited", self.call("edit", path="/work/a.txt", old="beta", new="gamma"))

    def test_grep_with_no_output_does_not_count(self):
        self.call("bash", cmd="grep zzz a.txt")
        self.assertIn("before editing it", self.call("edit", path="/work/a.txt", old="beta", new="gamma"))

    def test_head_allows_edit_not_write(self):
        self.call("bash", cmd="head -n 1 a.txt")
        self.assertNotIn("edited", self.call("write", path="/work/a.txt", content="x\n"))
        self.assertIn("edited", self.call("edit", path="/work/a.txt", old="beta", new="gamma"))


class TestReadNotebook(unittest.TestCase):
    """Claude Code Read: a notebook comes back as its cells with their outputs."""

    def test_cells_and_outputs(self):
        import asyncio
        import json
        from harness.sandbox import Sandbox
        from harness.tools import default_registry
        from harness.tools.base import ToolContext
        wd = Path(tempfile.mkdtemp())
        sb = Sandbox(str(wd), backend="unsafe")
        sb.self_test()
        nb = {"cells": [{"cell_type": "markdown", "source": ["# Title"]},
                        {"cell_type": "code", "source": "print(2+2)",
                         "outputs": [{"output_type": "stream", "name": "stdout", "text": ["4\n"]},
                                     {"output_type": "display_data", "data": {"image/png": "AAAA"}}]}]}
        (wd / "a.ipynb").write_text(json.dumps(nb), encoding="utf-8")
        out = asyncio.run(default_registry.get("read").run(ToolContext(sb, str(wd), "nb"), path="/work/a.ipynb"))
        self.assertIn("<cell 1 type=markdown>\n# Title", out)
        self.assertIn("print(2+2)\n[output stdout]\n4", out)
        self.assertIn("[image/png output not shown", out)


if __name__ == "__main__":
    unittest.main()


class TestPromptCoversClaudeSections(unittest.TestCase):
    """Owner 2026-11-12: Claude's published claude.ai prompt (Opus 5.5), every section, same meaning in our words."""
    SECTIONS = ("product_information", "refusal_handling", "child_safety", "legal_and_financial_advice",
                "tone_and_formatting", "lists_and_bullets", "user_wellbeing", "application_notes", "evenhandedness",
                "responding_to_mistakes_and_criticism", "knowledge_cutoff")

    def test_every_section_once_and_in_claudes_order(self):
        from harness import prompts
        pos = []
        for tag in self.SECTIONS:
            self.assertEqual(prompts.SYSTEM.count(f"<{tag}>"), 1, tag)
            self.assertEqual(prompts.SYSTEM.count(f"</{tag}>"), 1, tag)
            pos.append(prompts.SYSTEM.index(f"<{tag}>"))
        self.assertEqual(pos, sorted(pos))
        self.assertLess(prompts.SYSTEM.index("</behavior>"), prompts.SYSTEM.index("<fallback>"))

    def test_no_claude_identity_and_no_markers(self):
        from harness import prompts
        b = prompts.BEHAVIOR
        self.assertNotRegex(b, r"\bClaude (is|does|can|uses|never)\b")      # the model is Arcnave, not Claude
        self.assertNotIn("[Arcnave]", prompts.SYSTEM)
        self.assertIn('"Bad answer" button', b)                           # the app's thumbs-down (runview.js)

    def test_skill_tool_map_for_anthropic_skills(self):
        from harness.tools import skill as skill_tool
        import types
        wd = Path(tempfile.mkdtemp())
        ctx = types.SimpleNamespace(skills=SkillRegistry(str(SKILLS)), extra={},
                                    sandbox=types.SimpleNamespace(workdir=str(wd), backend="bwrap"))
        self.assertIn("the view tool or Read tool -> read", skill_tool.load_into(ctx, "pptx"))
        self.assertNotIn("Tool names in this skill are Claude's", skill_tool.load_into(ctx, "chart"))


class TestWebOnNoteNamesTheSandboxHosts(unittest.TestCase):
    """Chat t_0e8c3139f4 (2026-11-12): with Web on, the WSL sandbox reaches only sandbox.wsl_web_domains, so the note
    says so (Claude Code states the sandbox's limits to the model, CC2-15-46) instead of "the sandbox has internet"."""

    def test_wsl_note_lists_hosts_and_points_elsewhere(self):
        import types
        from harness import api
        from harness.config import settings
        sb = types.SimpleNamespace(backend="native", isolated=True, isolation="wsl")
        note = api.web_on_note(sb)
        for h in settings().sandbox.wsl_web_domains:
            self.assertIn(h, note)
        self.assertNotIn("the sandbox has internet", note)
        for word in ("web_fetch", "check_page", "do not retry"):
            self.assertIn(word, note)

    def test_other_sandboxes_keep_the_plain_note(self):
        import types
        from harness import api
        for sb in (types.SimpleNamespace(backend="native", isolated=False, isolation="wsl"),
                   types.SimpleNamespace(backend="bwrap", isolated=False, isolation="")):
            self.assertEqual(api.web_on_note(sb), api.WEB_ON_NOTE)
