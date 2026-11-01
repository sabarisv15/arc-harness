"""Document-skill checks (docs/18 section 4 in the ArcNave repo): xlsx recalc report, csv2xlsx text cells,
xlsx_dump --formulas, md2docx images and a --check that fails, outline2pptx keeping every paragraph, the pptx
overflow estimate, render scripts, and exact-case paths in every SKILL.md.

Run: python -m unittest tests.test_claude_skills   (LibreOffice/poppler tests skip when the tools are missing)
"""
from __future__ import annotations

import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SKILLS = ROOT / "skills"
SOFFICE = shutil.which("soffice") or shutil.which("libreoffice")
PDFTOPPM = shutil.which("pdftoppm")


def script(skill, name):
    return str(SKILLS / skill / "scripts" / name)


def run(args, env=None, cwd=None):
    e = dict(os.environ, PYTHONIOENCODING="utf-8")
    e.update(env or {})
    return subprocess.run([sys.executable] + args, capture_output=True, text=True, encoding="utf-8",
                          env=e, cwd=cwd, timeout=300)


def has(mod):
    return importlib.util.find_spec(mod) is not None


def load(skill, name):
    spec = importlib.util.spec_from_file_location(name.replace(".py", ""), script(skill, name))
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


class Tmp(unittest.TestCase):
    def setUp(self):
        self.d = Path(tempfile.mkdtemp(prefix="claude_skills_"))

    def tearDown(self):
        shutil.rmtree(self.d, ignore_errors=True)


@unittest.skipUnless(has("openpyxl"), "openpyxl not installed")
class TestXlsx(Tmp):
    def book(self, error_literal=False):
        import openpyxl
        wb = openpyxl.Workbook(); ws = wb.active; ws.title = "Sheet"
        ws["A1"], ws["A2"], ws["A3"], ws["A4"] = 1, 0, "=A1/A2", "=SUM(A1:A2)"
        if error_literal:
            ws["B1"] = "#DIV/0!"                    # stored as an error value, as a recalculated sheet holds it
        p = self.d / "b.xlsx"; wb.save(p)
        return p

    def test_scan_json_shape(self):
        res = load("xlsx-analysis", "recalc.py").scan(str(self.book(error_literal=True)))
        self.assertEqual(set(res), {"status", "total_formulas", "total_errors", "error_summary"})
        self.assertEqual(res["status"], "errors_found")
        self.assertEqual(res["total_formulas"], 2)
        self.assertEqual(res["total_errors"], 1)
        self.assertEqual(res["error_summary"]["#DIV/0!"], {"count": 1, "locations": ["Sheet!B1"], "truncated": 0})

    def test_scan_truncates_locations_at_100(self):
        import openpyxl
        wb = openpyxl.Workbook(); ws = wb.active
        for i in range(1, 131):
            ws.cell(i, 1, "#REF!")
        p = self.d / "many.xlsx"; wb.save(p)
        e = load("xlsx-analysis", "recalc.py").scan(str(p))["error_summary"]["#REF!"]
        self.assertEqual((e["count"], len(e["locations"]), e["truncated"]), (130, 100, 30))

    def test_external_links_refused_unless_forced(self):
        p = self.book()
        with zipfile.ZipFile(p, "a") as z:
            z.writestr("xl/externalLinks/externalLink1.xml", "<externalLink/>")
        r = run([script("xlsx-analysis", "recalc.py"), str(p)])
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("external link", json.loads(r.stdout)["error"])

    def test_no_libreoffice_is_an_error_exit(self):
        empty = self.d / "nobin"; empty.mkdir()
        r = run([script("xlsx-analysis", "recalc.py"), str(self.book())], env={"PATH": str(empty)})
        self.assertEqual(r.returncode, 1)
        self.assertIn("error", json.loads(r.stdout))

    @unittest.skipUnless(SOFFICE, "LibreOffice not installed")
    def test_recalc_finds_div0(self):
        p = self.book()
        r = run([script("xlsx-analysis", "recalc.py"), str(p), "--timeout", "120"])
        if "Calc is not installed" in r.stdout:          # Writer/Impress only (the VM, 2026-10-28): clear error, exit 1
            self.assertEqual(r.returncode, 1)
            self.skipTest("libreoffice-calc not installed")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        res = json.loads(r.stdout)
        self.assertEqual(res["status"], "errors_found")
        self.assertEqual(res["total_formulas"], 2)
        self.assertEqual(res["total_errors"], 1)
        self.assertEqual(res["error_summary"]["#DIV/0!"]["locations"], ["Sheet!A3"])
        import openpyxl
        self.assertEqual(openpyxl.load_workbook(p, data_only=True)["Sheet"]["A4"].value, 1)   # SUM evaluated
        self.assertEqual(openpyxl.load_workbook(p)["Sheet"]["A4"].value, "=SUM(A1:A2)")       # formula kept

    def test_csv2xlsx_keeps_leading_zeros(self):
        src = self.d / "r.csv"
        src.write_text("id,pin,acct,amt,ratio,phone\n007,600001,123456789012345678,12,0.5,+919876543210\n",
                       encoding="utf-8")
        import openpyxl
        for env in ({}, {"ARCNAVE_STDLIB_ONLY": "1"}):
            out = self.d / f"r{len(env)}.xlsx"
            r = run([script("xlsx-analysis", "csv2xlsx.py"), str(src), str(out)], env=env)
            self.assertEqual(r.returncode, 0, r.stderr)
            row = [c.value for c in openpyxl.load_workbook(out).active[2]]
            self.assertEqual(row[0], "007", env)
            self.assertEqual(row[1], 600001, env)
            self.assertEqual(row[2], "123456789012345678", env)
            self.assertEqual(row[3], 12, env)
            self.assertEqual(row[4], 0.5, env)
            self.assertEqual(row[5], "+919876543210", env)

    def test_dump_formulas_flag(self):
        p = self.book()
        vals = run([script("xlsx-analysis", "xlsx_dump.py"), str(p)]).stdout
        forms = run([script("xlsx-analysis", "xlsx_dump.py"), str(p), "--formulas"]).stdout
        self.assertNotIn("=SUM(A1:A2)", vals)
        self.assertIn("=SUM(A1:A2)", forms)
        self.assertIn("formulas", forms.splitlines()[0])


@unittest.skipUnless(has("docx") and has("PIL"), "python-docx or PIL not installed")
class TestDocx(Tmp):
    def png(self, name="chart.png", size=(2400, 600)):
        from PIL import Image
        Image.new("RGB", size, "red").save(self.d / name)
        return self.d / name

    def build(self, md, name="a"):
        src = self.d / f"{name}.md"; src.write_text(md, encoding="utf-8")
        out = self.d / f"{name}.docx"
        r = run([script("docx-writer", "md2docx.py"), str(src), str(out)])
        return src, out, r

    def check(self, out, src=None):
        return run([script("docx-writer", "md2docx.py"), "--check", str(out)] + ([str(src)] if src else []))

    def test_image_embedded_and_fits_page(self):
        self.png()
        src, out, r = self.build("# Report\n\nText **bold**.\n\n![chart](chart.png)\n\n| H1 | H2 |\n|---|---|\n| a | b |\n")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        c = self.check(out, src)
        self.assertEqual(c.returncode, 0, c.stdout)
        self.assertIn("1 images", c.stdout)
        import docx
        d = docx.Document(str(out)); s = d.sections[0]
        self.assertLessEqual(d.inline_shapes[0].width, s.page_width - s.left_margin - s.right_margin)
        t = d.tables[0]
        self.assertTrue(all(run_.bold for run_ in t.cell(0, 0).paragraphs[0].runs))
        self.assertIn("w:tblHeader", t.rows[0]._tr.xml)

    def test_missing_image_fails_build_and_check(self):
        src, out, r = self.build("# T\n\n![gone](missing.png)\n")
        self.assertEqual(r.returncode, 2)
        self.assertIn("image skipped", r.stdout)
        c = self.check(out, src)
        self.assertEqual(c.returncode, 1)
        self.assertIn("missing image", c.stdout)

    def test_leftover_markup_fails(self):
        self.png("y.png")
        src, out, r = self.build("# T\n\nInline ![x](y.png) here and **unclosed bold\n")
        c = self.check(out)
        self.assertEqual(c.returncode, 1)
        self.assertIn("leftover ** markup", c.stdout)
        self.assertIn("leftover ![ markup", c.stdout)

    def test_table_count_mismatch_fails(self):
        src, out, r = self.build("# T\n\n| a | b |\n| 1 | 2 |\n")
        two = self.d / "two.md"; two.write_text("| a |\n\ntext\n\n| b |\n", encoding="utf-8")
        c = self.check(out, two)
        self.assertEqual(c.returncode, 1)
        self.assertIn("1 tables but the source has 2", c.stdout)

    def test_zero_paragraphs_fails(self):
        import docx
        p = self.d / "empty.docx"; docx.Document().save(str(p))
        c = self.check(p)
        self.assertEqual(c.returncode, 1)
        self.assertIn("no paragraph with text", c.stdout)

    def test_not_a_docx_fails(self):
        p = self.d / "x.docx"; p.write_text("nope", encoding="utf-8")
        self.assertEqual(self.check(p).returncode, 1)

    @unittest.skipUnless(SOFFICE and PDFTOPPM, "LibreOffice or pdftoppm not installed")
    def test_render_pages(self):
        self.png()
        src, out, r = self.build("# Report\n\n![chart](chart.png)\n\nEnd.\n")
        res = run([script("docx-writer", "render.py"), str(out)])
        self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
        j = json.loads(res.stdout)
        self.assertGreaterEqual(j["pages"], 1)
        self.assertTrue(all(Path(p).exists() for p in j["images"]))


@unittest.skipUnless(has("pptx") and has("PIL"), "python-pptx or PIL not installed")
class TestPptx(Tmp):
    OUTLINE = ("# Water cycle\nFor Class 8\n\n## Evaporation\n- Sun heats water\n  - nested detail\n"
               "1. First numbered\nA plain **important** paragraph.\n> a note\n\n## Chart\n- one point\n"
               "![](tall.png)\n")

    def build(self, text):
        from PIL import Image
        Image.new("RGB", (800, 1200), "blue").save(self.d / "tall.png")
        src = self.d / "d.outline.md"; src.write_text(text, encoding="utf-8")
        out = self.d / "d.pptx"
        r = run([script("pptx-deck", "outline2pptx.py"), str(src), str(out)], cwd=str(self.d))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        return out, r

    def test_every_paragraph_kept(self):
        out, r = self.build(self.OUTLINE)
        self.assertIn("3 slides, 5 text paragraphs, 1 images", r.stdout)
        from pptx import Presentation
        slides = list(Presentation(str(out)).slides)
        body = [p for p in slides[1].placeholders[1].text_frame.paragraphs]
        self.assertEqual([p.text for p in body],
                         ["Sun heats water", "nested detail", "1. First numbered", "A plain important paragraph."])
        self.assertEqual(body[1].level, 1)
        self.assertTrue(any(r_.font.bold for r_ in body[3].runs))
        self.assertEqual(slides[0].placeholders[1].text_frame.text, "For Class 8")
        self.assertEqual(slides[1].notes_slide.notes_text_frame.text, "a note")

    def test_stdlib_keeps_paragraphs(self):
        src = self.d / "s.outline.md"; src.write_text(self.OUTLINE, encoding="utf-8")
        r = run([script("pptx-deck", "outline2pptx.py"), str(src), str(self.d / "s.pptx")], env={"ARCNAVE_STDLIB_ONLY": "1"})
        self.assertIn("3 slides, 5 text paragraphs", r.stdout)

    def overflow(self, path):
        r = run([script("pptx-deck", "overflow.py"), str(path)])
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        return json.loads(r.stdout)

    def test_overflow_ok_then_flagged(self):
        out, _ = self.build(self.OUTLINE)
        j = self.overflow(out)
        self.assertEqual(j["status"], "ok", j["issues"])
        self.assertEqual(j["slides"], 3)
        long = "- " + "a long bullet that wraps across the box " * 3 + "\n"
        out, _ = self.build("# D\n## Crowded\n" + long * 9)
        j = self.overflow(out)
        self.assertEqual(j["status"], "issues_found")
        self.assertEqual([(i["slide"], i["kind"]) for i in j["issues"]], [(2, "overflow")])

    def test_image_overlap_flagged(self):
        from pptx import Presentation
        from pptx.util import Inches
        prs = Presentation(); s = prs.slides.add_slide(prs.slide_layouts[6])
        tb = s.shapes.add_textbox(Inches(1), Inches(1), Inches(6), Inches(2)); tb.text_frame.text = "hello"
        from PIL import Image
        Image.new("RGB", (100, 100), "red").save(self.d / "sq.png")
        s.shapes.add_picture(str(self.d / "sq.png"), Inches(5), Inches(1.5), Inches(2))
        p = self.d / "ov.pptx"; prs.save(str(p))
        kinds = [i["kind"] for i in self.overflow(p)["issues"]]
        self.assertIn("image_overlap", kinds)

    def test_overflow_unreadable_file(self):
        p = self.d / "bad.pptx"; p.write_text("x", encoding="utf-8")
        r = run([script("pptx-deck", "overflow.py"), str(p)])
        self.assertEqual(r.returncode, 1)
        self.assertIn("error", json.loads(r.stdout))

    @unittest.skipUnless(SOFFICE and PDFTOPPM, "LibreOffice or pdftoppm not installed")
    def test_render_one_png_per_slide(self):
        out, _ = self.build(self.OUTLINE)
        res = run([script("pptx-deck", "render.py"), str(out), "--dpi", "50"])
        self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
        self.assertEqual(json.loads(res.stdout)["pages"], 3)


class TestSkillPaths(unittest.TestCase):
    """Every file a SKILL.md names exists with exact case (a REFERENCE.md vs reference.md mismatch breaks on Linux)."""
    PAT = re.compile(r"(?:/work/\.skills/([a-z0-9-]+)/|(?<![\w/.-]))((?:scripts|references|assets)/[A-Za-z0-9_.-]+)")

    @staticmethod
    def exists_exact(base: Path, rel: str) -> bool:
        cur = base
        for part in rel.split("/"):
            if not cur.is_dir() or part not in os.listdir(cur):
                return False
            cur = cur / part
        return True

    def test_named_paths_exist_with_exact_case(self):
        bad = []
        for md in sorted(SKILLS.glob("*/SKILL.md")):
            text = md.read_text(encoding="utf-8")
            for m in self.PAT.finditer(text):
                skill = m.group(1) or md.parent.name
                rel = m.group(2).rstrip(".")
                if "<" in rel:
                    continue
                if not self.exists_exact(SKILLS, skill) or not self.exists_exact(SKILLS / skill, rel):
                    bad.append(f"{md.parent.name}/SKILL.md names {skill}/{rel}")
            for m in re.finditer(r"/work/\.skills/([A-Za-z0-9_-]+)/", text):
                if not self.exists_exact(SKILLS, m.group(1)):
                    bad.append(f"{md.parent.name}/SKILL.md names missing skill folder {m.group(1)}")
        self.assertEqual(bad, [])

    def test_checker_catches_case_mismatch(self):
        self.assertTrue(self.exists_exact(SKILLS, "xlsx-analysis/scripts/recalc.py"))
        self.assertFalse(self.exists_exact(SKILLS, "xlsx-analysis/scripts/Recalc.py"))

    def test_frontmatter_layout(self):
        for md in sorted(SKILLS.glob("*/SKILL.md")):
            text = md.read_text(encoding="utf-8")
            fm = re.match(r"^---\n(.*?)\n---\n", text, re.S)
            self.assertIsNotNone(fm, md)
            self.assertIn(f"name: {md.parent.name}\n", fm.group(1) + "\n", md)
            desc = re.search(r"^description: (.*)$", fm.group(1), re.M).group(1)
            # the trigger: "Use when ..." or skill-creator's assertive "Use this skill whenever ..."
            self.assertRegex(desc, r"Use (when|this skill whenever)", md)
        for name in ("xlsx-analysis", "docx-writer", "pptx-deck", "pdf-report", "pdf-tools"):
            body = (SKILLS / name / "SKILL.md").read_text(encoding="utf-8")
            for sec in ("## Steps", "## Gotchas", "## Verify"):
                self.assertIn(sec, body, name)


if __name__ == "__main__":
    unittest.main()
