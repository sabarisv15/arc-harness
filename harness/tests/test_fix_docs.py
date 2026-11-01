"""Docs fix agent: data-in-files wording, extraction rules, bbox route, docx/xlsx structure, unsupported types, GIF.

Rules: ENG1-02-33, ENG2-03-02/09, ENG1-20-09, MA-09-15, GH2-08-07/13-19/08-19/08-24, GH1-02-46, GH2-08-04/05/08/09,
GH1-04-06, APP-06-03.

Run: python -m pytest -q tests/test_fix_docs.py
"""
from __future__ import annotations

import asyncio
import io
import re
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
import zipfile
from pathlib import Path
from types import SimpleNamespace

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

from harness import fixes, ingest as ingest_mod  # noqa: E402
from harness.config import settings  # noqa: E402
from harness.index import Index  # noqa: E402
from harness.tools import docs  # noqa: E402

SKILL = ROOT / "skills" / "pdf-tools"
W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"


def run(coro):
    return asyncio.new_event_loop().run_until_complete(coro)


def has(mod):
    import importlib.util
    return importlib.util.find_spec(mod) is not None


class Tmp(unittest.TestCase):
    def setUp(self):
        self.d = Path(tempfile.mkdtemp(prefix="fix_docs_"))
        self.addCleanup(shutil.rmtree, self.d, True)


class FakeLLM:
    def __init__(self, text="x" * 80):
        self.text, self.calls = text, 0

    async def chat(self, msgs, **kw):
        self.calls += 1
        return SimpleNamespace(content=self.text, finish_reason="stop")


class TestWording(unittest.TestCase):
    def test_draft_note_no_longer_says_no_notes_file(self):
        n = fixes.DRAFT_NOTE
        self.assertNotIn("do not need a notes file", n)
        self.assertIn("files in /work", n)
        self.assertIn("extracted rows", n)

    def test_vlm_prompt_has_extraction_rules(self):
        p = ingest_mod.VLM_PROMPT
        for needle in ("pipe table", "document order", "values", "every data point", "word for word", "No summary"):
            self.assertIn(needle, p)

    def test_view_pages_default_question_has_rules(self):
        q = docs.DEFAULT_QUESTION
        for needle in ("pipe table", "document order", "read off", "List every data point or row"):
            self.assertIn(needle, q)

    def test_skill_text(self):
        s = (SKILL / "SKILL.md").read_text(encoding="utf-8")
        s.encode("ascii")
        for needle in ("pdftotext -bbox-layout", "scripts/bbox_rows.py", "rows/page_NNN.csv", "never type extracted",
                       "wide_research", "not found in the pages read", "reported apart", "pipe table",
                       "list every data point or row first", "-layout"):
            self.assertIn(needle.lower(), s.lower(), needle)
        self.assertIn("NNN.layout.txt", s)                       # the parse-from-file route stays
        self.assertIn("Never type extracted rows", s)
        self.assertIn("opening", s)


BBOX = """<!DOCTYPE html><html xmlns="http://www.w3.org/1999/xhtml"><head><title></title></head><body><doc>
<page width="595" height="842"><flow><block xMin="40" yMin="100" xMax="500" yMax="130">
<line xMin="40" yMin="100" xMax="500" yMax="110">
<word xMin="40.0" yMin="100.0" xMax="70.0" yMax="110.0">Date</word>
<word xMin="120.0" yMin="100.2" xMax="160.0" yMax="110.2">Narration</word>
<word xMin="430.0" yMin="100.0" xMax="470.0" yMax="110.0">Balance</word></line>
<line xMin="40" yMin="120" xMax="500" yMax="130">
<word xMin="40.0" yMin="120.0" xMax="75.0" yMax="130.0">01/04</word>
<word xMin="120.0" yMin="120.0" xMax="150.0" yMax="130.0">Opening</word>
<word xMin="152.0" yMin="120.0" xMax="190.0" yMax="130.0">Balance</word>
<word xMin="440.0" yMin="120.5" xMax="480.0" yMax="130.5">1,200.00</word></line>
</block></flow></page>
<page width="595" height="842"><flow><block><line>
<word xMin="40.0" yMin="50.0" xMax="70.0" yMax="60.0">Next</word>
</line></block></flow></page></doc></body></html>"""


def load_bbox():
    import importlib.util
    spec = importlib.util.spec_from_file_location("bbox_rows", SKILL / "scripts" / "bbox_rows.py")
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


class TestBbox(Tmp):
    def test_rows_group_lines_and_join_close_words(self):
        rs = load_bbox().rows(BBOX)
        self.assertEqual(len(rs), 3)
        pg, n, y, cells = rs[1]
        self.assertEqual((pg, n), (1, 2))
        self.assertEqual([c[2] for c in cells], ["01/04", "Opening Balance", "1,200.00"])   # gap 2pt joins, big gap splits
        self.assertEqual(cells[1][0], 120.0)
        self.assertEqual(rs[2][0], 2)                                                         # second page

    def test_cli_csv_and_bounds(self):
        f = self.d / "p.html"
        f.write_text(BBOX, encoding="utf-8")
        script = str(SKILL / "scripts" / "bbox_rows.py")
        r = subprocess.run([sys.executable, script, str(f), "--csv"], capture_output=True, text=True, encoding="utf-8")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertTrue(r.stdout.startswith("page,line,y,x0,x1,text\n"))
        self.assertIn(",120.0,190.0,Opening Balance", r.stdout)
        out = self.d / "grid.csv"
        r = subprocess.run([sys.executable, script, str(f), "--bounds", "100,400", "-o", str(out)],
                           capture_output=True, text=True, encoding="utf-8")
        self.assertEqual(r.returncode, 0, r.stderr)
        import csv
        grid = list(csv.reader(out.open(encoding="utf-8")))
        self.assertEqual(grid[0], ["page", "line", "y", "col0", "col1", "col2"])
        self.assertEqual(grid[2][3:], ["01/04", "Opening Balance", "1,200.00"])
        self.assertEqual(grid[1][3:], ["Date", "Narration", "Balance"])

    def test_text_output(self):
        f = self.d / "p.html"
        f.write_text(BBOX, encoding="utf-8")
        r = subprocess.run([sys.executable, str(SKILL / "scripts" / "bbox_rows.py"), str(f)],
                           capture_output=True, text=True, encoding="utf-8")
        self.assertIn("[120.0-190.0] Opening Balance", r.stdout)

    @unittest.skipUnless(shutil.which("pdftotext"), "pdftotext not installed")
    def test_real_pdftotext_bbox_output(self):
        from tests.test_harness import _tiny_pdf
        pdf = self.d / "t.pdf"
        pdf.write_bytes(_tiny_pdf(["Date Narration Balance\n01/04 Opening 1200.00"]))
        out = self.d / "t.html"
        r = subprocess.run(["pdftotext", "-bbox-layout", "-f", "1", "-l", "1", str(pdf), str(out)], capture_output=True)
        if r.returncode != 0:
            self.skipTest("pdftotext has no -bbox-layout")
        rs = load_bbox().rows(out.read_text(encoding="utf-8"))
        self.assertEqual(len(rs), 2)
        self.assertEqual(rs[1][3][0][2].split()[0], "01/04")
        self.assertLess(rs[0][2], rs[1][2])                      # y grows downwards


def docx_bytes(body_xml: str, styles_xml: str = "") -> bytes:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        z.writestr("word/document.xml", f'<w:document xmlns:w="{W}"><w:body>{body_xml}</w:body></w:document>')
        if styles_xml:
            z.writestr("word/styles.xml", f'<w:styles xmlns:w="{W}">{styles_xml}</w:styles>')
    return buf.getvalue()


def par(text, style=None, num=None):
    ppr = ""
    if style or num is not None:
        ppr = "<w:pPr>" + (f'<w:pStyle w:val="{style}"/>' if style else "") + \
              (f'<w:numPr><w:ilvl w:val="{num}"/><w:numId w:val="1"/></w:numPr>' if num is not None else "") + "</w:pPr>"
    return f"<w:p>{ppr}<w:r><w:t>{text}</w:t></w:r></w:p>"


def cell(text, span=1):
    pr = f'<w:tcPr><w:gridSpan w:val="{span}"/></w:tcPr>' if span > 1 else ""
    return f"<w:tc>{pr}{par(text)}</w:tc>"


class TestDocx(Tmp):
    def test_structure_kept(self):
        body = (par("Annual report", "Heading1") + par("First paragraph.") + par("Second paragraph.")
                + par("point a", num=0) + par("point b", num=1)
                + "<w:tbl><w:tr>" + cell("Item") + cell("Qty") + "</w:tr><w:tr>" + cell("Pen") + cell("3|4") + "</w:tr></w:tbl>"
                + par("Sub", "Heading2"))
        styles = ('<w:style w:styleId="Heading1"><w:name w:val="heading 1"/></w:style>'
                  '<w:style w:styleId="Heading2"><w:name w:val="heading 2"/></w:style>')
        p = self.d / "a.docx"
        p.write_bytes(docx_bytes(body, styles))
        (text,) = ingest_mod.extract_docx(p)
        self.assertIn("# Annual report\n\nFirst paragraph.\n\nSecond paragraph.", text)
        self.assertIn("- point a\n  - point b", text)
        self.assertIn("| Item | Qty |\n| --- | --- |\n| Pen | 3\\|4 |", text)
        self.assertIn("## Sub", text)

    def test_merged_cell_keeps_columns(self):
        body = ("<w:tbl><w:tr>" + cell("A") + cell("B") + cell("C") + "</w:tr><w:tr>" + cell("wide", 2) + cell("x") + "</w:tr></w:tbl>")
        p = self.d / "m.docx"
        p.write_bytes(docx_bytes(body))
        (text,) = ingest_mod.extract_docx(p)
        self.assertIn("| wide |  | x |", text)

    def test_empty_docx(self):
        p = self.d / "e.docx"
        p.write_bytes(docx_bytes(""))
        self.assertEqual(ingest_mod.extract_docx(p), [])

    @unittest.skipUnless(has("docx"), "python-docx not installed")
    def test_python_docx_file(self):
        import docx
        d = docx.Document()
        d.add_heading("Results", 1)
        d.add_paragraph("intro text")
        t = d.add_table(rows=2, cols=2)
        t.cell(0, 0).text, t.cell(0, 1).text, t.cell(1, 0).text, t.cell(1, 1).text = "Name", "Mark", "Asha", "91"
        d.add_paragraph("item one", style="List Bullet")
        p = self.d / "w.docx"
        d.save(p)
        (text,) = ingest_mod.extract_docx(p)
        self.assertIn("# Results", text)
        self.assertIn("| Name | Mark |\n| --- | --- |\n| Asha | 91 |", text)
        self.assertIn("- item one", text)


@unittest.skipUnless(has("openpyxl"), "openpyxl not installed")
class TestXlsx(Tmp):
    def book(self, n_rows=3):
        import openpyxl
        wb = openpyxl.Workbook()
        a = wb.active
        a.title = "Marks"
        a.append(["Name", "Maths", "Science"])
        a.append(["Asha", None, 88])               # empty middle cell
        a.append([None, None, 5])                  # only the last column filled
        b = wb.create_sheet("Totals")
        for i in range(n_rows):
            b.append([f"r{i}", i])
        p = self.d / "b.xlsx"
        wb.save(p)
        return p

    def test_sheet_headings_and_empty_cells(self):
        pages = ingest_mod.extract_xlsx(self.book())
        self.assertEqual(len(pages), 2)
        self.assertTrue(pages[0].startswith("## Sheet: Marks\n"))
        self.assertTrue(pages[1].startswith("## Sheet: Totals\n"))
        rows = pages[0].splitlines()[1:]
        self.assertEqual(rows[0], "Name | Maths | Science")
        self.assertEqual(rows[1], "Asha |  | 88")          # the empty cell is kept, 88 stays in column 3
        self.assertEqual(rows[2], " |  | 5")

    def test_row_cap_says_so(self):
        old = ingest_mod.XLSX_MAX_ROWS
        ingest_mod.XLSX_MAX_ROWS = 4
        try:
            pages = ingest_mod.extract_xlsx(self.book(n_rows=10))
        finally:
            ingest_mod.XLSX_MAX_ROWS = old
        self.assertIn("[first 4 of 10 rows shown", pages[1])
        self.assertEqual(len([l for l in pages[1].splitlines() if l.startswith("r")]), 4)
        self.assertNotIn("first", pages[0])

    def test_inline_strings_and_missing_workbook_parts(self):
        buf = io.BytesIO()
        ns = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
        with zipfile.ZipFile(buf, "w") as z:
            z.writestr("xl/worksheets/sheet1.xml",
                       f'<worksheet xmlns="{ns}"><sheetData><row r="1"><c r="B1" t="inlineStr"><is><t>hi</t></is></c>'
                       f'<c r="C1"><v>2</v></c></row></sheetData></worksheet>')
        p = self.d / "i.xlsx"
        p.write_bytes(buf.getvalue())
        (page,) = ingest_mod.extract_xlsx(p)
        self.assertEqual(page, "## Sheet: sheet1\n | hi | 2")


class TestIngestTypes(Tmp):
    def ingestor(self):
        cfg = settings().paths
        saved = cfg.uploads_dir
        cfg.uploads_dir = str(self.d / "uploads")
        self.addCleanup(setattr, cfg, "uploads_dir", saved)
        llm = FakeLLM()
        return ingest_mod.Ingestor(llm=llm, index=Index(str(self.d / "ix.sqlite"))), llm

    def go(self, path):
        ing, llm = self.ingestor()
        return run(ing.ingest(path, scope=f"s{time.time()}")), llm

    def test_binary_office_file_fails_loudly(self):
        p = self.d / "old.xls"
        p.write_bytes(b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1" + b"\x00" * 600)
        with self.assertRaises(ingest_mod.UnsupportedFormat) as cm:
            self.go(p)
        self.assertIn("unsupported file type '.xls'", str(cm.exception))
        self.assertIn(".xlsx", str(cm.exception))
        self.assertFalse((self.d / "uploads").exists() and any((self.d / "uploads").iterdir()))   # nothing cached

    def test_zip_and_random_binary_are_kept_unparsed(self):
        # ChatGPT code interpreter: every upload lands in /mnt/data; the agent opens it with its tools
        for name, data in (("a.zip", b"PK\x03\x04" + b"\x01" * 50), ("b.bin", bytes(range(128, 256)) * 4),
                           ("secrets.7z", b"7z\xbc\xaf\x27\x1c\x00\x04" + b"\x00" * 200)):
            p = self.d / name
            p.write_bytes(data)
            m, _ = self.go(p)
            self.assertTrue(m["binary"])
            self.assertEqual((m["pages"], m["chars"], m["route"]), (0, 0, []))
            self.assertEqual((Path(m["dir"]) / name).read_bytes(), data)
            ing, _ = self.ingestor()
            s = ing.manifest_summary(m)
            self.assertIn(f"/work/docs/{m['hash']}/{name}", s)
            self.assertIn("not parsed", s)
            m2, _ = self.go(p)                                   # cached: no index entry, no crash
            self.assertTrue(m2["binary"])

    def test_binary_links_into_workspace(self):
        p = self.d / "a1b2c3_secrets.7z"                       # the API's upload prefix is dropped from the kept name
        p.write_bytes(b"7z\xbc\xaf\x27\x1c" + b"\x00" * 64)
        m, _ = self.go(p)
        self.assertEqual(m["source"], "secrets.7z")
        ws = self.d / "ws"
        ing, _ = self.ingestor()
        ing.link_into_workspace(m, str(ws))
        self.assertEqual((ws / "docs" / m["hash"] / "secrets.7z").read_bytes(), p.read_bytes())

    def test_text_files_still_ingest(self):
        p = self.d / "n.csv"
        p.write_text("a,b\n1,2\n", encoding="utf-8")
        m, _ = self.go(p)
        self.assertEqual((m["pages"], m["route"]), (1, ["text"]))
        self.assertIn("1,2", (Path(m["dir"]) / "pages" / "001.md").read_text(encoding="utf-8"))

    def test_utf16_export_decodes(self):
        p = self.d / "u.txt"
        p.write_bytes("name\tmark\nAsha\t91\n".encode("utf-16"))
        m, _ = self.go(p)
        self.assertIn("Asha\t91", (Path(m["dir"]) / "pages" / "001.md").read_text(encoding="utf-8"))

    def test_utf8_bom_dropped(self):
        p = self.d / "bom.csv"
        p.write_bytes(b"\xef\xbb\xbfid,x\n1,2\n")
        self.assertEqual(ingest_mod.read_plain_text(p), "id,x\n1,2\n")

    @unittest.skipUnless(has("PIL"), "Pillow not installed")
    def test_gif_goes_to_the_image_route(self):
        from PIL import Image
        p = self.d / "pic.gif"
        Image.new("P", (40, 30), 3).save(p, "GIF")
        cfg = settings().ingest
        saved = cfg.scan_route
        self.addCleanup(setattr, cfg, "scan_route", saved)
        cfg.scan_route = "transcribe"
        m, llm = self.go(p)
        self.assertEqual(m["route"], ["vlm"])
        self.assertEqual(llm.calls, 1)
        cfg.scan_route = "image"
        m, llm = self.go(p)
        self.assertEqual((m["route"], llm.calls), (["image"], 0))
        self.assertIn(".gif", docs.IMAGE_EXTS)

    @unittest.skipUnless(has("PIL"), "Pillow not installed")
    def test_gif_to_png(self):
        from PIL import Image
        buf = io.BytesIO()
        Image.new("P", (8, 8), 1).save(buf, "GIF")
        out = docs.gif_to_png(buf.getvalue())
        self.assertEqual(docs.image_mime(out), "image/png")
        self.assertIsNone(docs.gif_to_png(b"not a gif"))


if __name__ == "__main__":
    unittest.main()
