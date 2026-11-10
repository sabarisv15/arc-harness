"""Document ingest pipeline (Perplexity Projects pattern: parse once, store
text keyed by content hash, agent reads parsed text first, original only if needed).

Route per page:
  text layer present (>= min chars)  -> pdftotext (0 GPU)
  scanned / Tamil / figure-heavy     -> one page image per call -> Qwen vision
Office files: docx/pptx/xlsx via zipfile+XML (no extra deps) or python-* libs if present. docx keeps headings, lists
and tables (pipe tables); xlsx keeps empty cells, one "## Sheet: <name>" per sheet and says when it cut rows.
A file type nothing here can read raises UnsupportedFormat for an old Office format (save as the new one), and is kept
unparsed as the original file for the agent's tools otherwise (never read as garbage text).
Output: data/uploads/<hash>/manifest.json + pages/NNN.md ; index updated.
Progress is streamed on the event bus (ingest_progress).

Flags (settings.ingest, all off by default):
  scan_route "image" -> scanned pages and image uploads are NOT transcribed; pages/NNN.md keeps the text layer (if any)
                        plus a note, and the agent looks at the page image itself (Claude's PDF design, tools/docs.py)
  layout_text        -> text-layer PDF pages also get pages/NNN.layout.txt from pdftotext -layout (table columns)
  auto_rotate        -> one short vision question per scanned page ("which way is up"); the turn is stored in the
                        manifest ("rotation") and applied before transcription and before the agent sees the page
"""
from __future__ import annotations

import asyncio
import hashlib
import json
import re
import shutil
import subprocess
import time
import zipfile
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple
from xml.etree import ElementTree as ET

from .config import settings
from .events import bus
from .index import Index
from .llm import VLLMClient
from .parsers import get_backend
from .tools.docs import (render_pdf_pages, render_pdf_page_long_side, image_content_parts, pdf_page_count,
                         pdf_page_text, prepare_image, gif_to_png, IMAGE_EXTS, MAX_IMAGE_PX, SCAN_NOTE)

# Transcription rules of a document normalizer (GH2-08-07): all substantive content, no summary or commentary, tables
# as pipe tables, charts with the values read off them, definitions verbatim, document order kept; GH2-13-19: for a
# complex chart list every data point first.
# ARCNAVE-DESKTOP 2026-11-01: "leave out ruled lines that are completely empty": blank register rows looped to the
# token cap (E-waste stock register, 851 empty rows on one page); with the page upright as well: 867 tokens, clean stop.
# It is the last sentence: placed mid-prompt it did nothing (15 of 38 pages still looped, 2026-11-01).
VLM_PROMPT = ("Transcribe ALL substantive text on this page exactly, in document order, top to bottom (keep Tamil as "
              "Tamil, keep equations). No summary and no commentary. Write every table as a pipe table "
              "(| col | col |), one row per line, keeping every row with every number exactly as printed; never skip, "
              "merge or summarise rows. Keep notes that define a metric, term or abbreviation word for word. After "
              "the text, give each chart or figure as '[Figure: ...]' describing it precisely and reading off its "
              "values (axis labels, every bar, point or slice with its number); for a complex chart first list every "
              "data point you see. Leave out ruled lines that are completely empty (the blank rows of a form or "
              "register): write only rows that have something written or printed in them.")
ROTATE_PROMPT = ("Is the text on this image upright? Answer with one number only: 0 if it is upright, otherwise how "
                 "many degrees the image must be turned clockwise to make the text upright: 90, 180 or 270.")
ROTATE_LONG_SIDE = 768        # small render for the orientation question (no Tesseract OSD on the VM)
# ARCNAVE-DESKTOP 2026-11-02 (E-waste stock register): one answer is not enough. Qwen3.8 said 90 for 22 of 26 pages that
# needed 270 (it mixes up the turn direction), so the agent read them upside down and misread models and amounts.
# Tesseract OSD gave no answer on the handwritten pages ("Too few characters"). olmOCR pipeline.py does it this way: turn
# the page by the model's correction, ask again, and add each new correction to the running total until the model says
# the page is upright (cumulative_rotation; --max_page_retries 8). With it all 38 pages came out right; an upright page
# still costs one call.
ROTATE_MAX_ASKS = 4           # 0/90/180/270 needs at most 3 corrections; olmOCR allows up to 8 requests a page
ROTATE_METHOD = 2             # manifests with an older method are re-ingested once (their rotations may be wrong)


async def upright_rotation(llm: Any, img: bytes, mime: str, temperature: float) -> int:
    """Degrees clockwise that turn the image upright: olmOCR's cumulative loop over ROTATE_PROMPT. An answer that is not
    0/90/180/270, or a failed call, ends the loop with the total so far (a first failure gives 0)."""
    cum = 0
    for _ in range(ROTATE_MAX_ASKS):
        view, vmime = img, mime
        if cum:
            view, vmime, _ = await asyncio.to_thread(prepare_image, img, ROTATE_LONG_SIDE, cum)
        msgs = [{"role": "user", "content": image_content_parts([view], vmime) + [{"type": "text", "text": ROTATE_PROMPT}]}]
        try:
            r = await llm.chat(msgs, enable_thinking=False, max_tokens=16, reasoning_effort="low", temperature=temperature)
        except Exception:
            return cum
        found = re.search(r"\b(0|90|180|270)\b", r.content or "")
        step = int(found.group(1)) if found else 0
        if step == 0:
            return cum
        cum = (cum + step) % 360
    return cum
# 2: one page per VLM call. 3: olmOCR temperature ladder on retries. Older VLM-route manifests are re-ingested once.
# The flag-dependent routes are not versions: the manifest records scan_route, layout_text and auto_rotate, and
# _cache_ok re-ingests when the current settings ask for something the cached ingest did not do.
INGEST_VERSION = 3
READABLE_EXTS = (".pdf", ".docx", ".pptx", ".xlsx") + tuple(IMAGE_EXTS)


class UnsupportedFormat(ValueError):
    """The upload is a file type ingest cannot read. Raised, never turned into junk text (GH2-08-04)."""


_OFFICE_HINT = {".doc": ".docx", ".xls": ".xlsx", ".ppt": ".pptx", ".xlsm": ".xlsx", ".xlsb": ".xlsx", ".odt": ".docx",
                ".ods": ".xlsx", ".odp": ".pptx", ".rtf": ".docx", ".pages": ".docx", ".numbers": ".xlsx", ".key": ".pptx"}


def read_plain_text(path: Path) -> str:
    """Decode a text upload (txt, csv, md, json, ...). UTF-16 and UTF-8-BOM exports are recognised by their BOM. A file
    with NUL bytes or bytes that are not valid text raises UnsupportedFormat with a message that says what to do."""
    ext = path.suffix.lower()
    raw = path.read_bytes()
    hint = f" Save it as {_OFFICE_HINT[ext]} (or PDF) and upload that." if ext in _OFFICE_HINT else ""
    if raw[:2] in (b"\xff\xfe", b"\xfe\xff"):
        try:
            return raw.decode("utf-16")
        except UnicodeDecodeError:
            pass
    elif raw[:3] == b"\xef\xbb\xbf":
        return raw[3:].decode("utf-8", errors="replace")
    elif raw[:4] == b"PK\x03\x04" or raw[:5] == b"%PDF-" or b"\x00" in raw[:8192]:
        pass
    else:
        try:
            return raw.decode("utf-8")
        except UnicodeDecodeError:
            pass
    raise UnsupportedFormat(f"{path.name}: unsupported file type '{ext or 'none'}'; ingest reads PDF, DOCX, PPTX, XLSX, "
                            f"PNG/JPG/GIF/WEBP images and plain text files, not this binary format.{hint}")


def file_hash(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()[:16]


# ---------------------------------------------------------------- office formats (stdlib)
def _xml_text(z: zipfile.ZipFile, name: str) -> str:
    try:
        root = ET.fromstring(z.read(name))
    except Exception:
        return ""
    return " ".join(t.strip() for t in root.itertext() if t and t.strip())


_W = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"


def _md_row(cells: List[str]) -> str:
    return "| " + " | ".join(c.replace("|", "\\|") for c in cells) + " |"


def _md_table(rows: List[List[str]]) -> str:
    """Rows of cells -> a pipe table (first row is the header); short rows are padded so columns line up."""
    width = max((len(r) for r in rows), default=0)
    if not width:
        return ""
    rows = [r + [""] * (width - len(r)) for r in rows]
    return "\n".join([_md_row(rows[0]), _md_row(["---"] * width)] + [_md_row(r) for r in rows[1:]])


def _docx_styles(z: zipfile.ZipFile) -> Dict[str, str]:
    """styleId -> lower-case style name ("heading 1"), from word/styles.xml."""
    try:
        root = ET.fromstring(z.read("word/styles.xml"))
    except Exception:
        return {}
    out = {}
    for st in root.iter(_W + "style"):
        nm = st.find(_W + "name")
        if nm is not None and st.get(_W + "styleId"):
            out[st.get(_W + "styleId")] = (nm.get(_W + "val") or "").lower()
    return out


def _docx_par_text(p: ET.Element) -> str:
    parts = []
    for el in p.iter():
        if el.tag == _W + "t":
            parts.append(el.text or "")
        elif el.tag in (_W + "tab", _W + "br", _W + "cr"):
            parts.append(" ")
    return re.sub(r"\s+", " ", "".join(parts)).strip()


def _docx_blocks(parent: ET.Element, styles: Dict[str, str], out: List[Tuple[str, str]]) -> None:
    for el in parent:
        if el.tag == _W + "p":
            text = _docx_par_text(el)
            if not text:
                continue
            ppr = el.find(_W + "pPr")
            pst = ppr.find(_W + "pStyle") if ppr is not None else None
            sid = pst.get(_W + "val") if pst is not None else ""
            name = styles.get(sid, sid or "").lower()
            m = re.match(r"heading\s*(\d)", name)
            if m or name == "title":
                out.append(("block", "#" * min(6, int(m.group(1)) if m else 1) + " " + text))
            elif ppr is not None and ppr.find(_W + "numPr") is not None:
                lvl = ppr.find(_W + "numPr").find(_W + "ilvl")
                depth = int(lvl.get(_W + "val")) if lvl is not None and str(lvl.get(_W + "val")).isdigit() else 0
                out.append(("item", "  " * depth + "- " + text))
            elif re.match(r"list (?:bullet|number|continue)", name):       # list styles whose numbering sits in the style
                depth = max(0, int(name[-1]) - 1) if name[-1].isdigit() else 0
                out.append(("item", "  " * depth + "- " + text))
            else:
                out.append(("block", text))
        elif el.tag == _W + "tbl":
            rows = []
            for tr in el.findall(_W + "tr"):
                cells: List[str] = []
                for tc in tr.findall(_W + "tc"):
                    cells.append(" ".join(t for t in (_docx_par_text(p) for p in tc.iter(_W + "p")) if t))
                    span = tc.find(_W + "tcPr/" + _W + "gridSpan")     # a merged cell keeps the columns after it in place
                    if span is not None and str(span.get(_W + "val")).isdigit():
                        cells.extend([""] * (int(span.get(_W + "val")) - 1))
                rows.append(cells)
            table = _md_table(rows)
            if table:
                out.append(("block", table))
        elif el.tag == _W + "sdt":                                       # content control wrapping blocks
            content = el.find(_W + "sdtContent")
            if content is not None:
                _docx_blocks(content, styles, out)


_OFFICE_MEDIA = re.compile(r"^(word|ppt)/media/[^/]+\.(png|jpe?g|gif|bmp|emf|wmf|tiff?|svg|webp)$", re.I)


def _office_pdf_copy(src: Path, out: Path) -> Optional[Tuple[str, int]]:
    """2026-11-06 (Files API docs: convert .docx / .pptx with pictures to PDF before sending; audit 05): the text
    extract never showed a document's pictures. When the file holds pictures, LibreOffice (tools\\libreoffice, as the
    docx/pptx skills use it) writes a PDF copy next to the parsed pages, so view_pages can show them. Returns
    (copy name, picture count) or None (no pictures, no LibreOffice, or the conversion failed: text only, as before)."""
    try:
        with zipfile.ZipFile(src) as z:
            n = sum(1 for name in z.namelist() if _OFFICE_MEDIA.match(name))
    except (zipfile.BadZipFile, OSError):
        return None
    if not n:
        return None
    from .sandbox import _lo_program
    prog = _lo_program()
    exe = str(prog / "soffice.exe") if prog else (shutil.which("soffice") or shutil.which("libreoffice"))
    if not exe:
        return None
    import tempfile
    with tempfile.TemporaryDirectory() as profile:           # own profile: never clashes with the user's LibreOffice
        cmd = [exe, f"-env:UserInstallation={Path(profile).as_uri()}", "--headless", "--convert-to", "pdf",
               "--outdir", str(out), str(src)]
        try:
            subprocess.run(cmd, capture_output=True, timeout=180, check=False)
        except (OSError, subprocess.TimeoutExpired):
            return None
    pdf = out / (src.stem + ".pdf")
    return (pdf.name, n) if pdf.is_file() and pdf.stat().st_size > 0 else None


def extract_docx(path: Path) -> List[str]:
    """Paragraph breaks, headings ("#"), list items ("-") and tables (pipe tables) are kept (GH2-08-08, GH1-04-06)."""
    with zipfile.ZipFile(path) as z:
        try:
            body = ET.fromstring(z.read("word/document.xml")).find(_W + "body")
        except Exception:
            return []
        blocks: List[Tuple[str, str]] = []
        if body is not None:
            _docx_blocks(body, _docx_styles(z), blocks)
    text = ""
    for i, (kind, t) in enumerate(blocks):
        text += t if i == 0 else (("\n" if kind == "item" and blocks[i - 1][0] == "item" else "\n\n") + t)
    return [text] if text.strip() else []


def extract_pptx(path: Path) -> List[str]:
    pages = []
    with zipfile.ZipFile(path) as z:
        slides = sorted([n for n in z.namelist() if re.match(r"ppt/slides/slide\d+\.xml", n)],
                        key=lambda n: int(re.search(r"(\d+)", n).group(1)))
        for s in slides:
            pages.append(_xml_text(z, s))
    return pages


XLSX_MAX_ROWS = 2000          # rows kept per sheet; a sheet cut at this says so ("first N of M rows")
_SS = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
_REL = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}"


def _col_index(ref: str) -> int:
    """'C7' -> 2 (zero-based column)."""
    n = 0
    for ch in re.match(r"[A-Za-z]*", ref or "").group(0).upper():
        n = n * 26 + ord(ch) - 64
    return n - 1


def _xlsx_sheets(z: zipfile.ZipFile) -> List[Tuple[str, str]]:
    """(sheet name, worksheet part) in workbook order; falls back to part order with the part name as the title."""
    names = z.namelist()
    out: List[Tuple[str, str]] = []
    try:
        wb = ET.fromstring(z.read("xl/workbook.xml"))
        rels = {r.get("Id"): r.get("Target") for r in ET.fromstring(z.read("xl/_rels/workbook.xml.rels"))}
        for sh in wb.iter(_SS + "sheet"):
            target = rels.get(sh.get(_REL + "id")) or ""
            part = target.lstrip("/") if target.startswith("/") else "xl/" + target
            if part in names:
                out.append((sh.get("name") or part, part))
    except Exception:
        out = []
    if not out:
        out = [(re.sub(r"^xl/worksheets/|\.xml$", "", n), n)
               for n in sorted(x for x in names if re.match(r"xl/worksheets/sheet\d+\.xml", x))]
    return out


def extract_xlsx(path: Path) -> List[str]:
    """One page per sheet: '## Sheet: <name>', then every non-empty row with every cell, empty cells kept as empty so
    columns stay in place (GH2-08-09). Cached values are read (like data_only=True). A sheet cut at XLSX_MAX_ROWS says
    so in its text."""
    with zipfile.ZipFile(path) as z:
        shared = []
        if "xl/sharedStrings.xml" in z.namelist():
            root = ET.fromstring(z.read("xl/sharedStrings.xml"))
            for si in root.findall(_SS + "si"):
                shared.append("".join(t.text or "" for t in si.iter(_SS + "t")))
        pages = []
        for name, part in _xlsx_sheets(z):
            root = ET.fromstring(z.read(part))
            rows: List[List[str]] = []
            for row in root.iter(_SS + "row"):
                cells: List[str] = []
                for c in row.findall(_SS + "c"):
                    idx = _col_index(c.get("r")) if c.get("r") else len(cells)
                    cells.extend([""] * (idx - len(cells)))          # a skipped cell keeps its column
                    v = c.find(_SS + "v")
                    t = c.get("t")
                    if t == "inlineStr":
                        val = "".join(x.text or "" for x in c.iter(_SS + "t"))
                    else:
                        val = (v.text or "") if v is not None else ""
                        if t == "s" and val.isdigit() and int(val) < len(shared):
                            val = shared[int(val)]
                        elif t == "b":
                            val = "TRUE" if val == "1" else "FALSE"
                    cells.append(re.sub(r"\s*[\r\n]+\s*", " ", val).replace("|", "/").strip())
                if any(cells):
                    rows.append(cells)
            width = max((len(r) for r in rows), default=0)
            text = f"## Sheet: {name}\n"
            if len(rows) > XLSX_MAX_ROWS:
                text += f"[first {XLSX_MAX_ROWS} of {len(rows)} rows shown; the other rows are not in this text]\n"
            text += "\n".join(" | ".join(r + [""] * (width - len(r))) for r in rows[:XLSX_MAX_ROWS])
            pages.append(text)
    return pages


# ---------------------------------------------------------------- pdf
_TAMIL = re.compile(r"[\u0b80-\u0bff]")
# U+FFFD replacement chars appear inside Tamil two-part vowel signs (ொ ோ ௌ) in many TN textbook PDFs
_FFFD_FIXES = [
    (re.compile("\ufffd\u0bbe"), "\u0bca"),   # � + ா -> ொ  (common case: ப�ொருள்)
    (re.compile("\u0bca\ufffd"), "\u0bca"),
    (re.compile("\ufffd\u0bc7"), "\u0bcb"),   # � + ே -> ோ
    (re.compile("\ufffd\u0bc6"), "\u0bca"),
    (re.compile("\ufffd\u0bb3"), "\u0bcc"),
    (re.compile("\ufffd"), ""),
]


def repair_tamil(text: str) -> str:
    """Fix the usual text-layer damage in Tamil PDFs: U+FFFD inside vowel signs, stray zero-width chars,
    split vowel signs (ெ + ா written as two glyphs)."""
    if not text:
        return text
    t = text
    # pdftotext emits ொ as "ெ" + "ா" glyph pairs in some fonts; recombine
    t = t.replace("\u0bc6\u0bbe", "\u0bca").replace("\u0bc7\u0bbe", "\u0bcb").replace("\u0bc6\u0bd7", "\u0bcc")
    for rx, rep in _FFFD_FIXES:
        t = rx.sub(rep, t)
    t = t.replace("\u200c", "").replace("\u200b", "")
    return t


def page_defect_ratio(text: str) -> float:
    """Share of 'broken' tokens (replacement chars, Latin/CJK garbage inside Tamil words)."""
    toks = text.split()
    if not toks:
        return 0.0
    bad = sum(1 for w in toks if "\ufffd" in w or (_TAMIL.search(w) and re.search(r"[\u4e00-\u9fff\u0600-\u06ff]", w)))
    return bad / len(toks)


def pdf_text_pages(path: Path) -> List[str]:
    """Reading-order text (NO -layout: that interleaves two-column textbook pages line by line)."""
    n = pdf_page_count(path)
    pages = []
    for i in range(1, n + 1):
        try:
            r = subprocess.run(["pdftotext", "-f", str(i), "-l", str(i), "-enc", "UTF-8", str(path), "-"],
                               capture_output=True, text=True, timeout=60)
            txt = r.stdout
            if _TAMIL.search(txt):
                txt = repair_tamil(txt)
            pages.append(txt)
        except Exception:
            pages.append("")
    return pages


class Ingestor:
    def __init__(self, llm: Optional[VLLMClient] = None, index: Optional[Index] = None):
        self.llm = llm or VLLMClient()
        self.index = index or Index()
        self.cfg = settings().ingest
        self.root = Path(settings().paths.uploads_dir)

    async def ingest(self, src: Path, scope: str, session_id: str = "ingest", force_vlm: bool = False) -> Dict[str, Any]:
        src = Path(src)
        display = re.sub(r"^[0-9a-f]{6}_", "", src.name)
        # 2026-11-10: hashing, pdftotext (one process per page), Office parsing, file copies and the index inserts ran
        # on the event loop and froze every chat while a book was ingested; they run in worker threads now
        # (asyncio.to_thread). The index serialises its own connection (Index._lock).
        h = await asyncio.to_thread(file_hash, src)
        out = self.root / h
        manifest = out / "manifest.json"
        m = None if force_vlm else await asyncio.to_thread(self._cached, manifest, scope, display, h)
        if m is not None:
            bus.emit(session_id, "ingest_progress", file=display, status="cached", pages=m.get("pages"))
            return m
        ext = src.suffix.lower()
        try:
            plain = await asyncio.to_thread(read_plain_text, src) if ext not in READABLE_EXTS else ""
        except UnsupportedFormat as e:
            if ext in _OFFICE_HINT:          # an old Office file: the error says which format to save it as
                raise
            return await asyncio.to_thread(self._keep_binary, src, out, display, h, str(e))
        await asyncio.to_thread(self._prepare_out, src, out)
        t0 = time.time()
        pages: List[str] = []
        route: List[str] = []
        layouts: Dict[int, List[Dict[str, Any]]] = {}   # page -> parser layout blocks (parser_backend on only)
        warnings: List[Dict[str, Any]] = []              # VLM pages not read cleanly: {"page", "issue"}
        image_route = self.cfg.scan_route == "image"
        scan_notes: Dict[int, str] = {}                  # image route: page -> "look at the image" line
        rotation: Dict[int, int] = {}                    # auto_rotate: page -> degrees clockwise to turn upright
        pdf_copy: Optional[Tuple[str, int]] = None       # .docx/.pptx with pictures: (PDF copy name, picture count)
        layout_pages: List[int] = []                     # layout_text: pages with pages/NNN.layout.txt
        orig = f"/work/docs/{h}/{src.name}"
        if ext == ".pdf":
            text_pages = await asyncio.to_thread(pdf_text_pages, src)
            n = len(text_pages)
            bus.emit(session_id, "ingest_progress", file=src.name, status="start", pages=n)
            need_vlm = [i for i, t in enumerate(text_pages, 1)
                        if force_vlm or len(t.strip()) < self.cfg.min_text_chars_for_text_route
                        or (self.cfg.tamil_vlm_on_defects and _TAMIL.search(t) and page_defect_ratio(t) > self.cfg.tamil_defect_threshold)]
            pages = list(text_pages)
            route = ["text"] * n
            parser = get_backend(self.cfg, self.llm)
            if parser is not None:
                parsed = await self._parse_pages(parser, src, n, session_id)
                for pg, pp in parsed.items():
                    pages[pg - 1] = repair_tamil(pp.markdown) if _TAMIL.search(pp.markdown) else pp.markdown
                    route[pg - 1] = parser.name
                    layouts[pg] = pp.blocks
                need_vlm = [i for i in need_vlm if i not in parsed]
            for i in need_vlm:
                route[i - 1] = "image" if image_route else "vlm"
            if self.cfg.layout_text:
                for i, t in enumerate(text_pages, 1):
                    if len(t.strip()) >= self.cfg.min_text_chars_for_text_route:
                        lt = await asyncio.to_thread(pdf_page_text, src, i, True)
                        if lt.strip():
                            await asyncio.to_thread((out / "pages" / f"{i:03d}.layout.txt").write_text, lt, "utf-8")
                            layout_pages.append(i)
            if self.cfg.auto_rotate and need_vlm:
                rotation = await self._detect_rotations(src, need_vlm, session_id)
            if image_route:
                # Claude's PDF route: no transcription; the agent sees the page image with this text layer alongside
                for pg in need_vlm:
                    scan_notes[pg] = (f"{SCAN_NOTE} page {pg} has no usable text layer (missing, too short or damaged) "
                                      f"and was not transcribed; look at it as an image with view_pages(path='{orig}', "
                                      f"pages=[{pg}]) or read(path='{orig}', pages=[{pg}])]")
                need_vlm = []
            # VLM pages in parallel, one page per call; text is filed by page position
            sem = asyncio.Semaphore(self.cfg.vlm_parallel)
            done = {"n": 0}

            async def do_page(pg: int):
                async with sem:
                    txt, issue = await self._vlm_page(src, pg, rotation.get(pg, 0))
                    pages[pg - 1] = repair_tamil(txt) if _TAMIL.search(txt) else txt
                    if issue:
                        warnings.append({"page": pg, "issue": issue})
                    done["n"] += 1
                    bus.emit(session_id, "ingest_progress", file=src.name, status="vlm", done=done["n"], total=len(need_vlm))

            await asyncio.gather(*[do_page(pg) for pg in need_vlm])
            warnings.sort(key=lambda w: w["page"])
        elif ext in IMAGE_EXTS:
            mime = "image/png" if ext == ".png" else ("image/webp" if ext == ".webp" else "image/jpeg")
            data = await asyncio.to_thread(src.read_bytes)
            if ext == ".gif" and not (image_route and not self.cfg.auto_rotate):
                data = await asyncio.to_thread(gif_to_png, data)       # the vision model takes PNG/JPEG/WebP (APP-06-03)
                if data is None:
                    raise UnsupportedFormat(f"{src.name}: a GIF needs Pillow to be converted to PNG; convert it and upload the PNG")
                mime = "image/png"
            if self.cfg.auto_rotate:
                small, smime, _ = await asyncio.to_thread(prepare_image, data, ROTATE_LONG_SIDE)
                deg = await self._ask_rotation(small, smime)
                if deg:
                    rotation[1] = deg
                    data, mime, _ = await asyncio.to_thread(prepare_image, data, MAX_IMAGE_PX, deg)
            if image_route:
                pages, route = [""], ["image"]
                scan_notes[1] = (f"{SCAN_NOTE} this upload is an image and was not transcribed; look at it with "
                                 f"view_pages(path='{orig}') or read(path='{orig}')]")
            else:
                txt, issue = await self._vlm_transcribe(data, mime, f"This is the image {display}. ")
                pages, route = [txt], ["vlm"]
                if issue:
                    warnings.append({"page": 1, "issue": issue})
        elif ext == ".docx":
            pages, route = await asyncio.to_thread(extract_docx, src), ["text"]
            pdf_copy = await asyncio.to_thread(_office_pdf_copy, src, out)
        elif ext == ".pptx":
            pages = await asyncio.to_thread(extract_pptx, src)
            route = ["text"] * len(pages)
            pdf_copy = await asyncio.to_thread(_office_pdf_copy, src, out)
        elif ext == ".xlsx":
            pages = await asyncio.to_thread(extract_xlsx, src)
            route = ["text"] * len(pages)
        else:
            pages, route = [plain], ["text"]
        labels = [_printed_page_label(p, i) for i, p in enumerate(pages, 1)]
        chars = sum(len(p or "") for p in pages)
        if scan_notes:
            pages = [((p or "").rstrip() + "\n" if (p or "").strip() else "") + scan_notes[i] if i in scan_notes else p
                     for i, p in enumerate(pages, 1)]
        m = {"file": display, "hash": h, "pages": len(pages), "route": route, "chars": chars,
             "page_labels": labels,
             "seconds": round(time.time() - t0, 1), "dir": str(out), "figures": sum(p.count("[Figure") for p in pages),
             "ingest_version": INGEST_VERSION, "source": src.name,
             "scan_route": "image" if image_route else "transcribe"}
        if pdf_copy:
            m["pdf_copy"], m["pictures"] = pdf_copy
        if warnings:
            m["warnings"] = warnings
        if layouts:
            m["parser"] = {"backend": self.cfg.parser_backend, "pages": sorted(layouts)}
        if self.cfg.layout_text and ext == ".pdf":
            m["layout_text"], m["layout_pages"] = True, layout_pages
        if self.cfg.auto_rotate:
            m["auto_rotate"], m["rotation"] = True, {str(k): v for k, v in sorted(rotation.items())}
            m["rotate_method"] = ROTATE_METHOD
        await asyncio.to_thread(self._write_out, out, pages, layouts, m)
        # keyed by the content hash too: another file with the same name in this scope keeps its own rows
        await asyncio.to_thread(self.index.add_document, scope, display, pages, True, labels, h)
        bus.emit(session_id, "ingest_progress", status="done", **{k: v for k, v in m.items() if k != "route"})
        return m

    def _cached(self, manifest: Path, scope: str, display: str, h: str) -> Optional[Dict[str, Any]]:
        """The manifest of an earlier ingest of the same content when it can be reused, else None. Makes sure the index
        has this file (name + content hash) for this scope; a kept binary file has no text to index."""
        if not manifest.exists():
            return None
        m = json.loads(manifest.read_text(encoding="utf-8"))
        if not _cache_ok(m):
            return None
        if not m.get("binary") and not self.index.has_document(scope, display, h):
            pages = [(manifest.parent / "pages" / f"{i:03d}.md").read_text(encoding="utf-8") for i in range(1, m["pages"] + 1)]
            self.index.add_document(scope, display, pages, labels=m.get("page_labels"), src=h)
        return m

    @staticmethod
    def _prepare_out(src: Path, out: Path) -> None:
        out.mkdir(parents=True, exist_ok=True)
        (out / "pages").mkdir(exist_ok=True)
        for old in (out / "pages").glob("*.layout.txt"):   # a re-ingest with layout_text off must not leave stale ones
            old.unlink()
        shutil.copy2(src, out / src.name)

    @staticmethod
    def _write_out(out: Path, pages: List[str], layouts: Dict[int, List[Dict[str, Any]]], m: Dict[str, Any]) -> None:
        for i, p in enumerate(pages, 1):
            (out / "pages" / f"{i:03d}.md").write_text(p or "", encoding="utf-8")
        for i, blocks in layouts.items():
            (out / "pages" / f"{i:03d}.layout.json").write_text(json.dumps(blocks, ensure_ascii=False), encoding="utf-8")
        (out / "full.md").write_text("\n\n".join(f"## Page {i}\n{p}" for i, p in enumerate(pages, 1)), encoding="utf-8")
        (out / "manifest.json").write_text(json.dumps(m, ensure_ascii=False, indent=1), encoding="utf-8")

    async def _parse_pages(self, parser: Any, src: Path, n: int, session_id: str) -> Dict[int, Any]:
        """Run the pluggable parser on every page; a page that fails is left out (default route)."""
        sem = asyncio.Semaphore(self.cfg.parser_parallel)
        parsed: Dict[int, Any] = {}

        async def one(pg: int):
            async with sem:
                try:
                    img = (await asyncio.to_thread(render_pdf_pages, src, [pg], self.cfg.parser_dpi))[0]
                    pp = await asyncio.wait_for(parser.parse(img, pg), timeout=self.cfg.parser_timeout_s)
                    if pp.markdown.strip():
                        parsed[pg] = pp
                except Exception as e:  # fall back to the default route for this page
                    bus.emit(session_id, "ingest_progress", file=src.name, status="parser_fallback", page=pg,
                             error=f"{type(e).__name__}: {e}"[:200])
                bus.emit(session_id, "ingest_progress", file=src.name, status=parser.name, done=len(parsed), total=n)

        await asyncio.gather(*[one(pg) for pg in range(1, n + 1)])
        return parsed

    async def _vlm_page(self, src: Path, pg: int, rotate: int = 0) -> Tuple[str, str]:
        """Transcribe one page. A reply that does not finish with "stop" or is (nearly) empty is retried at the next,
        warmer temperature; what is still wrong after the last try comes back with an issue for the manifest.
        rotate (auto_rotate): degrees clockwise that turn the page upright before it is transcribed."""
        try:
            img = await asyncio.to_thread(render_pdf_page_long_side, src, pg, self.cfg.vlm_long_side_px)
            if rotate:
                img = (await asyncio.to_thread(prepare_image, img, MAX_IMAGE_PX, rotate))[0]
        except Exception as e:
            return "", f"render failed: {type(e).__name__}: {e}"[:200]
        return await self._vlm_transcribe(img, "image/jpeg", f"This is page {pg} of {src.name}. ")

    async def _detect_rotations(self, src: Path, pages: List[int], session_id: str) -> Dict[int, int]:
        """Claude's PDF advice: rotate pages upright. One short vision question per scanned page on a small render
        (the VM has no Tesseract OSD). A page whose answer is not 90, 180 or 270 counts as upright."""
        sem = asyncio.Semaphore(self.cfg.vlm_parallel)
        rot: Dict[int, int] = {}

        async def one(pg: int):
            async with sem:
                try:
                    img = await asyncio.to_thread(render_pdf_page_long_side, src, pg, ROTATE_LONG_SIDE)
                except Exception:
                    return
                deg = await self._ask_rotation(img, "image/jpeg")
                if deg:
                    rot[pg] = deg

        await asyncio.gather(*[one(pg) for pg in pages])
        bus.emit(session_id, "ingest_progress", file=src.name, status="rotate", checked=len(pages), turned=sorted(rot))
        return rot

    async def _ask_rotation(self, img: bytes, mime: str) -> int:
        return await upright_rotation(self.llm, img, mime, self.cfg.vlm_temperatures[0])

    async def _vlm_transcribe(self, img: bytes, mime: str, lead: str) -> Tuple[str, str]:
        """One image -> text with the retry ladder (shared by PDF pages and uploaded images)."""
        msgs = [{"role": "user", "content": image_content_parts([img], mime) + [{"type": "text", "text": lead + VLM_PROMPT}]}]
        txt, issue = "", ""
        for temp in self.cfg.vlm_temperatures:
            try:
                r = await self.llm.chat(msgs, enable_thinking=False, max_tokens=self.cfg.vlm_page_max_tokens,
                                        reasoning_effort="low", temperature=temp)
            except Exception as e:
                issue = f"vision call failed: {type(e).__name__}: {e}"[:200]
                continue
            txt = re.sub(r"^\s*##\s*Page\s*\d+\s*\n", "", r.content or "")
            if r.finish_reason not in ("stop", ""):
                issue = f"cut off ({r.finish_reason}) at {self.cfg.vlm_page_max_tokens} tokens"
            elif len(txt.strip()) < self.cfg.vlm_min_chars:
                issue = "empty"
            else:
                return txt, ""
        return txt, issue

    def _keep_binary(self, src: Path, out: Path, display: str, h: str, reason: str) -> Dict[str, Any]:
        """A type ingest cannot read (a .7z, .zip, .bin ...) is kept as the original file, unparsed, for the agent's tools:
        ChatGPT's code interpreter puts every upload in /mnt/data whatever its type. Nothing goes into the search index,
        and nothing is turned into junk text (GH2-08-04)."""
        out.mkdir(parents=True, exist_ok=True)
        name = display if display not in ("manifest.json", "full.md", "pages") else src.name   # the name the user uploaded
        shutil.copy2(src, out / name)
        m = {"file": display, "hash": h, "pages": 0, "route": [], "chars": 0, "page_labels": [], "seconds": 0.0,
             "dir": str(out), "figures": 0, "ingest_version": INGEST_VERSION, "source": name, "binary": True,
             "size": src.stat().st_size, "reason": reason}
        (out / "manifest.json").write_text(json.dumps(m, ensure_ascii=False, indent=1), encoding="utf-8")
        return m

    def manifest_summary(self, m: Dict[str, Any]) -> str:
        if m.get("binary"):
            return (f"File {m['file']} ({m.get('size', 0)} bytes) is a binary file that was not parsed into text. The "
                    f"original is at /work/docs/{m['hash']}/{m['source']}; open it with the bash tool (for example file, "
                    "7z, unzip, tar or python), installing a tool if needed and the internet is on.")
        # 2026-11-10 (t_b81d2fd2d6): "figures" counts the [Figure: ...] notes of image-transcribed pages only; a page read
        # from its text layer was never looked at, so "0 figures" was false for GATE EC 2025 p.7 (a vector-drawn circle
        # of labels; the model took the labels' text order as the seating for 25 steps). Text-only extraction "cannot
        # see charts or layout" and Claude reads diagrams from each page's image (PDF support, BUILD-25-04, -07, -08).
        route = m.get("route") or []
        looked = sum(1 for r in route if r == "vlm")
        if looked and looked == len(route):
            fig = f"{m.get('figures', 0)} figures"
        elif looked:
            fig = (f"{m.get('figures', 0)} figures on the {looked} image-transcribed pages; figures on the other pages "
                   "not checked")
        else:
            fig = "figures not checked"
        s = (f"Document {m['file']}: {m['pages']} pages, {m['chars']} chars, {fig}. "
             f"Parsed text at /work/docs/{m['hash']}/pages/NNN.md (one file per PDF page; grep it; view_pages for figures).")
        if not (looked and looked == len(route)):
            s += (" The text layer has no pictures: diagrams, circuits, graphs and seating figures are missing from "
                  "NNN.md, and labels drawn inside a figure come out in reading order, not in their drawn positions. "
                  "When a question refers to a figure or diagram, look at its page with view_pages before solving.")
        src = m.get("source") or next((f.name for f in sorted(Path(m.get("dir", "")).glob("*"))
                                       if f.is_file() and f.name not in ("manifest.json", "full.md")), "")
        if src:
            s += f" Original file (for view_pages): /work/docs/{m['hash']}/{src}"
        vlm = [i for i, r in enumerate(m.get("route") or [], 1) if r == "vlm"]
        if vlm:
            s += (f" Pages {_ranges(vlm)} were transcribed from images and can contain misread digits: when numbers "
                  "disagree (a total or running balance does not add up), look at that page with view_pages before "
                  "calling it an error in the document.")
        orig = f"'/work/docs/{m['hash']}/{src}'" if src else "<original file>"
        img = [i for i, r in enumerate(m.get("route") or [], 1) if r == "image"]
        if img:
            s += (f" Pages {_ranges(img)} are scans with no usable text layer and were NOT transcribed: their "
                  f"pages/NNN.md holds only the text layer, if any. Look at them as images with view_pages(path={orig}, "
                  f"pages=[N]) or read(path={orig}, pages=[N]); you see each page image with its text.")
        elif m.get("scan_route") == "image" and str(src).lower().endswith(".pdf"):
            s += f" view_pages or read(path={orig}, pages=[N]) shows any page as an image with its text."
        if m.get("layout_pages"):
            s += (f" Pages {_ranges(m['layout_pages'])} also have pages/NNN.layout.txt (pdftotext -layout: table columns "
                  "stay lined up; use it for tables, bank statements and forms). NNN.md keeps reading order, which is "
                  "right for two-column text.")
        if m.get("rotation"):
            s += (f" Pages {_ranges(sorted(int(k) for k in m['rotation']))} were scanned sideways or upside down; they "
                  "are turned upright before you see them or they are transcribed.")
        if m.get("warnings"):
            s += (" Pages NOT read cleanly: " + ", ".join(f"{w['page']} ({w['issue']})" for w in m["warnings"])
                  + ". Look at those pages with view_pages before using or reporting anything from them.")
        if m.get("pdf_copy"):
            s += (f" It contains {m.get('pictures', 0)} picture(s) that the parsed text does not show: a PDF copy with "
                  f"them is at /work/docs/{m['hash']}/{m['pdf_copy']}; look at its pages with view_pages when the "
                  "pictures, charts or diagrams matter.")
        return s

    def link_into_workspace(self, m: Dict[str, Any], workdir: str) -> None:
        dst = Path(workdir) / "docs" / m["hash"]
        if dst.exists():
            old = dst / "manifest.json"
            if old.exists() and old.read_bytes() == (Path(m["dir"]) / "manifest.json").read_bytes():
                return
            shutil.rmtree(dst)   # re-ingested since this workspace copied it
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copytree(m["dir"], dst)


def _printed_page_label(page_text: str, pdf_page: int) -> str:
    """Try to read the printed page number (last/first short numeric line); fallback to the PDF page."""
    lines = [l.strip() for l in (page_text or "").splitlines() if l.strip()]
    # printed numbers sit at the bottom-left (even) or bottom-right/top-right (odd) — check line ends too
    cands = lines[-3:] + lines[:3]
    for l in cands:
        m = re.search(r"(?:^|\s)(\d{1,3})\s*$", l) or re.match(r"^\s*(\d{1,3})(?:\s|$)", l)
        if m and len(l) < 120:
            return m.group(1)
    for cand in cands:
        m = re.fullmatch(r"(?:page\s*)?(\d{1,3})", cand, re.I)
        if m:
            return m.group(1)
    return str(pdf_page)


def _ranges(pages: List[int]) -> str:
    """[1, 2, 3, 5] -> '1-3, 5'"""
    out, start = [], pages[0]
    for a, b in zip(pages, pages[1:] + [None]):
        if b != a + 1:
            out.append(f"{start}-{a}" if a > start else str(a))
            start = b
    return ", ".join(out)


def _cache_ok(m: Dict[str, Any]) -> bool:
    """A cached ingest is reused unless a VLM page failed (cut off / call failed) or it predates one-page VLM calls.
    Pages that came back empty are only warned about: a blank page is normal."""
    if any(w.get("issue") != "empty" for w in m.get("warnings") or []):
        return False
    cfg = settings().ingest
    route = m.get("route") or []
    scanned = any(r in ("vlm", "image") for r in route)
    # a manifest without scan_route predates the image route: it was transcribed
    if scanned and m.get("scan_route", "transcribe") != ("image" if cfg.scan_route == "image" else "transcribe"):
        return False
    if scanned and cfg.auto_rotate and (not m.get("auto_rotate") or m.get("rotate_method", 1) < ROTATE_METHOD):
        return False
    if cfg.layout_text and str(m.get("source") or m.get("file") or "").lower().endswith(".pdf") and not m.get("layout_text"):
        return False
    return "vlm" not in route or m.get("ingest_version", 1) >= INGEST_VERSION
