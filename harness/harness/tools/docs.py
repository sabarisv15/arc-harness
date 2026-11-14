"""view_pages — render PDF pages (or an image) and send them to the VLM.

Mirrors Perplexity local doc handling ("passes document pages and images
directly to the model"). Capped at ingest.max_pages_per_view pages per tool
call; each page is its own vision request (olmOCR: one page per request).

ingest.scan_route "image" (Claude's PDF design: the API "converts each page of the document into an image" and the page
text "is extracted and provided alongside each page's image"; Claude Code's Read shows images to the model itself):
read_media renders the pages at agent_image_long_side_px and attaches them to the agent's own context through
ctx.extra["attach_images"] (the orchestrator puts them in a user message right after the tool result), and returns
each page's text under its "## Page N" heading. A region crop with zoom replaces Claude Code's crop-for-detail advice.
"""
from __future__ import annotations

import asyncio
import base64
import hashlib
import io
import json
import re
import struct
import subprocess
import tempfile
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

from ..config import settings
from ..fixes import scan_record
from .base import tool, ToolContext, existing_path

IMAGE_EXTS = (".png", ".jpg", ".jpeg", ".webp", ".gif")      # Claude accepts JPEG, PNG, GIF and WebP (APP-06-03)
WHOLE_PDF_MAX_PAGES = 10          # Claude Code Read: a PDF over 10 pages must be read with explicit pages
MAX_IMAGE_PX = 8000               # Claude's per-side image limit; also bounds a zoomed render
MAX_ZOOM = 4.0
# Extraction rules (Claude cookbook / Anthropic vision docs): transcribe everything in document order, tables as pipe
# tables, chart values read off, and for a complex chart or table list every data point or row first, then answer.
DEFAULT_QUESTION = ("Transcribe all substantive text in document order, no summary. Write every table as a pipe table "
                    "(| a | b |), one row per line, every number exactly as printed. Describe each chart or figure and "
                    "read off its values. List every data point or row you see before any conclusion.")
SCAN_NOTE = "[scan page:"         # start of the line ingest writes into pages/NNN.md for an untranscribed scan


def render_pdf_pages(pdf: Path, pages: List[int], dpi: int) -> List[bytes]:
    """Render selected 1-based pages to PNG bytes using pdftoppm (poppler)."""
    out: List[bytes] = []
    with tempfile.TemporaryDirectory() as td:
        for pg in pages:
            prefix = Path(td) / f"p{pg}"
            cmd = ["pdftoppm", "-r", str(dpi), "-f", str(pg), "-l", str(pg), "-png", str(pdf), str(prefix)]
            subprocess.run(cmd, check=True, capture_output=True, timeout=120)
            cands = sorted(Path(td).glob(f"p{pg}*.png"))
            if cands:
                out.append(cands[0].read_bytes())
    return out


def render_pdf_page_long_side(pdf: Path, page: int, long_side_px: int) -> bytes:
    """Render one 1-based page as JPEG with its long side scaled to long_side_px, whatever the page size."""
    with tempfile.TemporaryDirectory() as td:
        prefix = Path(td) / "p"
        cmd = ["pdftoppm", "-scale-to", str(long_side_px), "-f", str(page), "-l", str(page),
               "-jpeg", "-jpegopt", "quality=90", str(pdf), str(prefix)]
        subprocess.run(cmd, check=True, capture_output=True, timeout=120)
        return sorted(Path(td).glob("p*.jpg"))[0].read_bytes()


def pdf_page_count(pdf: Path) -> int:
    try:
        r = subprocess.run(["pdfinfo", str(pdf)], capture_output=True, text=True, timeout=30)
        for line in r.stdout.splitlines():
            if line.lower().startswith("pages:"):
                return int(line.split(":")[1].strip())
    except Exception:
        pass
    return 0


def pdf_is_encrypted(pdf: Path) -> bool:
    """True when poppler says the PDF needs a password (pdfinfo: "Incorrect password" / "Encrypted: yes")."""
    try:
        r = subprocess.run(["pdfinfo", str(pdf)], capture_output=True, text=True, timeout=30)
        out = (r.stdout + r.stderr).lower()
        return "incorrect password" in out or "command line error: incorrect password" in out
    except Exception:
        return False


def image_content_parts(images: List[bytes], mime: str = "image/png") -> List[dict]:
    parts = []
    for b in images:
        parts.append({"type": "image_url", "image_url": {"url": f"data:{mime};base64," + base64.b64encode(b).decode()}})
    return parts


# ---------------------------------------------------------------- page images for the agent's own context
def _pil():
    try:
        from PIL import Image
        return Image
    except Exception:
        return None


def gif_to_png(data: bytes) -> Optional[bytes]:
    """First frame of a GIF as PNG bytes (the vision model takes PNG/JPEG/WebP); None when Pillow is missing or fails."""
    Image = _pil()
    if Image is None:
        return None
    try:
        im = Image.open(io.BytesIO(data))
        im.seek(0)
        buf = io.BytesIO()
        im.convert("RGBA" if "A" in im.getbands() or im.mode == "P" else "RGB").save(buf, "PNG")
        return buf.getvalue()
    except Exception:
        return None


def image_mime(data: bytes) -> str:
    if data[:8] == b"\x89PNG\r\n\x1a\n":
        return "image/png"
    if data[:2] == b"\xff\xd8":
        return "image/jpeg"
    if data[:4] == b"RIFF" and data[8:12] == b"WEBP":
        return "image/webp"
    return "application/octet-stream"


def image_size(data: bytes) -> Tuple[int, int]:
    """(width, height) of PNG or JPEG bytes read from the header (stdlib); other formats through Pillow; (0, 0) if unknown."""
    if data[:8] == b"\x89PNG\r\n\x1a\n" and len(data) >= 24:
        w, h = struct.unpack(">II", data[16:24])
        return int(w), int(h)
    if data[:2] == b"\xff\xd8":
        i = 2
        while i + 9 <= len(data):
            if data[i] != 0xFF:
                i += 1
                continue
            mk = data[i + 1]
            if mk == 0xFF:
                i += 1
            elif mk in (0xD8, 0x01) or 0xD0 <= mk <= 0xD7:
                i += 2
            elif 0xC0 <= mk <= 0xCF and mk not in (0xC4, 0xC8, 0xCC):    # start of frame: height, width
                h, w = struct.unpack(">HH", data[i + 5:i + 9])
                return int(w), int(h)
            else:
                i += 2 + struct.unpack(">H", data[i + 2:i + 4])[0]
    Image = _pil()
    if Image is not None:
        try:
            with Image.open(io.BytesIO(data)) as im:
                return im.size
        except Exception:
            pass
    return 0, 0


def image_tokens(w: int, h: int) -> int:
    """Context cost of an image for the agent: w*h/1024 (Qwen3.8 on vLLM, measured: a 2000-px-tall A4 page cost 2,745),
    capped at llm.image_max_tokens when set (Nemotron 3.5 Super VL, measured 2026-11-02: 1414x2000 -> 2,838,
    1980x2800 -> 3,315; its processor resizes to at most max_num_patches 13312 / 4 = 3,328 tokens)."""
    t = max(1, -(-int(w) * int(h) // 1024))
    cap = settings().llm.image_max_tokens
    return min(t, cap) if cap and cap > 0 else t


def attach_image(ctx: ToolContext, data: bytes, mime: str, label: str) -> int:
    """Show an image to the agent itself (contract with the orchestrator: it places ctx.extra["attach_images"] in a
    user message right after this tool's result). Returns the estimated token cost."""
    w, h = image_size(data)
    t = image_tokens(w, h)
    ctx.extra.setdefault("attach_images", []).append({"mime": mime, "data": data, "label": label, "tokens": t})
    return t


def prepare_image(data: bytes, long_side: int, rotate: int = 0, region: Optional[List[float]] = None,
                  upscale: float = 1.0, max_bytes: Optional[int] = None) -> Tuple[bytes, str, str]:
    """Turn an image upright (rotate = degrees clockwise), crop region ([x0, y0, x1, y1] fractions of the upright image,
    from the top left) and fit its long side to long_side; a crop may be enlarged by upscale, never past long_side.
    An image that needs no change keeps its bytes (re-encoding a JPEG blurs small text). PNG stays PNG, other formats
    become JPEG. Returns (bytes, mime, note); without Pillow the bytes come back unchanged with a note."""
    mime = image_mime(data)
    w, h = image_size(data)
    rotate = int(rotate or 0) % 360
    # 2026-11-14 (GAIA run 2, 872bfbb1): a 1800x1282 PNG of 4.7 MB was within the pixel limit, so its bytes went out
    # unchanged and the model service answered HTTP 400 "Download multimodal file timed out", ending the run. Anthropic:
    # downsample before sending, request size limits can come first (BUILD-26-07, BUILD-14-11). A file over max_bytes is
    # re-encoded as JPEG (a PNG re-saved as PNG stays about as large).
    if max_bytes is None:                         # every caller sends its result to a model: the setting applies
        max_bytes = int(getattr(settings().ingest, "agent_image_max_bytes", 0) or 0)
    heavy = bool(max_bytes and len(data) > max_bytes)
    change = bool(rotate or region or max(w, h) > long_side or heavy or mime not in ("image/png", "image/jpeg"))
    if not change:
        return data, mime, ""
    Image = _pil()
    if Image is None:
        return data, mime, "[note] Pillow is not installed, so this image is shown as stored (not turned, cropped or resized)\n"
    im = Image.open(io.BytesIO(data))
    im.load()
    if rotate:
        im = im.rotate(-rotate, expand=True)          # PIL turns counter-clockwise
    if region:
        x0, y0, x1, y1 = region
        W, H = im.size
        im = im.crop((int(x0 * W), int(y0 * H), max(int(x0 * W) + 1, round(x1 * W)), max(int(y0 * H) + 1, round(y1 * H))))
    lw = max(im.size)
    target = min(float(long_side), lw * (max(1.0, upscale) if region else 1.0))
    if abs(target - lw) >= 1:
        k = target / lw
        im = im.resize((max(1, round(im.width * k)), max(1, round(im.height * k))), Image.LANCZOS)
    buf = io.BytesIO()
    if mime == "image/png" and not heavy:
        im.save(buf, "PNG")
        if not (max_bytes and buf.tell() > max_bytes):
            return buf.getvalue(), "image/png", ""
        buf = io.BytesIO()
    if im.mode == "RGBA" or im.mode == "LA" or (im.mode == "P" and "transparency" in im.info):
        bg = Image.new("RGB", im.size, (255, 255, 255))          # transparent areas become white, not black
        im = im.convert("RGBA")
        bg.paste(im, mask=im.split()[-1])
        im = bg
    if im.mode not in ("RGB", "L"):
        im = im.convert("RGB")
    im.save(buf, "JPEG", quality=90)
    return buf.getvalue(), "image/jpeg", ""


def pdf_page_text(pdf: Path, page: int, layout: bool = False) -> str:
    """Text layer of one 1-based page (pdftotext, reading order; layout=True keeps table columns), Tamil repaired."""
    cmd = ["pdftotext", "-f", str(page), "-l", str(page), "-enc", "UTF-8"] + (["-layout"] if layout else []) + [str(pdf), "-"]
    try:
        txt = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=60).stdout
    except Exception:
        return ""
    from ..ingest import _TAMIL, repair_tamil       # ingest imports this module at load time
    return repair_tamil(txt) if _TAMIL.search(txt or "") else (txt or "")


def _parse_pages(pages: Any) -> List[int]:
    """[3, 5], 3, "3-5", "1-3, 8" -> sorted-as-given unique page numbers; ValueError on anything else."""
    if pages is None or pages == "" or pages == []:
        return []
    if isinstance(pages, (int, float)) and not isinstance(pages, bool):
        return [int(pages)]
    items = [pages.strip().strip("[]")] if isinstance(pages, str) else list(pages)   # "[3, 5]" as a string too
    out: List[int] = []
    for it in items:
        if isinstance(it, (int, float)) and not isinstance(it, bool):
            out.append(int(it))
            continue
        s = str(it)
        if re.sub(r"\d+\s*-\s*\d+|\d+|[,;\s]", "", s):
            raise ValueError(f"pages must be page numbers or ranges like '3-5', got {it!r}")
        for tok in re.findall(r"\d+\s*-\s*\d+|\d+", s):
            if "-" in tok:
                a, b = (int(x) for x in tok.split("-"))
                if b < a or b - a > 10000:
                    raise ValueError(f"bad page range {tok!r}")
                out.extend(range(a, b + 1))
            else:
                out.append(int(tok))
    seen: set = set()
    return [x for x in out if not (x in seen or seen.add(x))]


def _parse_region(region: Any) -> Optional[List[float]]:
    if region is None or region == "" or region == []:
        return None
    if isinstance(region, str):
        region = [x for x in re.split(r"[,\s]+", region.strip("[]() ")) if x]
    try:
        vals = [float(x) for x in region]
    except (TypeError, ValueError):
        vals = []
    if len(vals) != 4 or not (0 <= vals[0] < vals[2] <= 1 and 0 <= vals[1] < vals[3] <= 1):
        raise ValueError("region must be [x0, y0, x1, y1] as fractions of the page from the top left, with "
                         "0 <= x0 < x1 <= 1 and 0 <= y0 < y1 <= 1 (e.g. [0, 0.5, 1, 1] is the bottom half)")
    return None if vals == [0.0, 0.0, 1.0, 1.0] else vals


def _doc_of(p: Path) -> Tuple[Optional[Path], Dict[str, Any]]:
    """An uploaded document's folder (/work/docs/<hash>/, with manifest.json and pages/) and its manifest."""
    d = p.parent
    mf = d / "manifest.json"
    if not (mf.is_file() and (d / "pages").is_dir()):
        return None, {}
    try:
        return d, json.loads(mf.read_text(encoding="utf-8"))
    except Exception:
        return d, {}


def _rotation(man: Dict[str, Any], page: int) -> int:
    try:
        return int((man.get("rotation") or {}).get(str(page), 0)) % 360
    except (TypeError, ValueError):
        return 0


async def page_rotation(ctx: ToolContext, pdf: Path, man: Dict[str, Any], page: int) -> int:
    """ARCNAVE-DESKTOP: degrees clockwise that turn a PDF page upright. An uploaded file has them from ingest.auto_rotate
    (its manifest); a PDF read straight from the user's folder had none, so sideways scans were read sideways (2026-11-01,
    E-waste stock register photographed at 90 degrees: 15 of 38 pages looped on empty table rows up to the 8,000-token
    cap). The same short vision question ingest asks (ROTATE_PROMPT on a small render; olmOCR also corrects page
    rotation before transcribing), once per page, kept for the rest of the chat."""
    if man.get("auto_rotate") or man.get("rotation"):       # an uploaded file: ingest already decided
        return _rotation(man, page)
    cfg = settings().ingest
    if not cfg.auto_rotate or ctx.llm is None:
        return 0
    cache = ctx.extra.setdefault("page_rotation", {})
    try:
        key = (str(pdf.resolve()), pdf.stat().st_mtime_ns, page)
    except OSError:
        key = (str(pdf), 0, page)
    if key in cache:
        return cache[key]
    from ..ingest import ROTATE_LONG_SIDE, upright_rotation    # ingest imports this module
    deg = 0
    try:
        img = await asyncio.to_thread(render_pdf_page_long_side, pdf, page, ROTATE_LONG_SIDE)
        deg = await upright_rotation(ctx.llm, img, "image/jpeg", cfg.vlm_temperatures[0])   # olmOCR loop (see ingest)
    except Exception:
        deg = 0
    cache[key] = deg
    return deg


def _view_label(base: str, region: Optional[List[float]], zoom: float, rotate: int) -> str:
    s = base
    if region:
        s += (f", region x {region[0]:g}-{region[2]:g}, y {region[1]:g}-{region[3]:g} (fractions of the page from the "
              f"top left), zoom {zoom:g}")
    if rotate:
        s += f", turned upright (rotated {rotate} degrees clockwise)"
    return s


def _page_text_block(p: Path, pg: int, docdir: Optional[Path], man: Dict[str, Any]) -> str:
    """The text that goes alongside one page image: the uploaded document's pages/NNN.md (and NNN.layout.txt), else
    pdftotext for that page; a page without a text layer says so."""
    cfg = settings().ingest
    route, lay, src = "text", None, ""
    md = docdir / "pages" / f"{pg:03d}.md" if docdir is not None else None
    if md is not None and md.is_file():
        raw = md.read_text(encoding="utf-8", errors="replace")
        routes = man.get("route") or []
        route = routes[pg - 1] if pg - 1 < len(routes) else "text"
        body = "\n".join(l for l in raw.splitlines() if not l.startswith(SCAN_NOTE)).strip()
        src = f"/work/docs/{docdir.name}/pages/{pg:03d}"
        lay = docdir / "pages" / f"{pg:03d}.layout.txt"
    else:
        body = pdf_page_text(p, pg).strip()
    if not body:
        return "(no text layer: this page is a scan; read the image)"
    where = f", {src}.md" if src else ""
    if route == "vlm":
        label = ("Text transcribed from this page's image at upload (can contain misread digits; check them against "
                 f"the image{where})")
    elif route in ("text", "image") and len(body) < cfg.min_text_chars_for_text_route:
        label = f"Text layer: only {len(body)} characters, probably a scan; read the image (the text below is partial{where})"
    elif route in ("text", "image"):
        label = f"Text layer (pdftotext, reading order{where})"
    else:
        label = f"Page text ({route} parser{where})"
    out = f"{label}:\n{body}"
    if lay is not None and lay.is_file():
        lt = lay.read_text(encoding="utf-8", errors="replace").rstrip()
        if lt.strip():
            out += f"\n\nSame page with table columns kept (pdftotext -layout, {src}.layout.txt):\n{lt}"
    return out


async def read_media(ctx: ToolContext, path: str, pages: Any = None, region: Any = None, zoom: float = 1.0) -> str:
    """Claude-Read-style view of a PDF or an image: each page image is attached to the agent's own context
    (ctx.extra["attach_images"]) and the returned text gives, per page, a '## Page N' heading and that page's text.
    A PDF over 10 pages needs explicit pages, at most ingest.agent_image_max_pages per call. region = [x0, y0, x1, y1]
    fractions of the page with zoom (1-4) crops and enlarges that area. Errors come back as '[error] ...' text."""
    p, note = existing_path(ctx, path)
    if p is None:
        return note
    cfg = settings().ingest
    L = max(200, int(cfg.agent_image_long_side_px))
    cap = max(1, int(cfg.agent_image_max_pages))
    ext = p.suffix.lower()
    if ext not in IMAGE_EXTS and ext != ".pdf":
        return "[error] read_media shows PDF and PNG/JPG/GIF/WEBP files only; read text files with read"
    try:
        reg = _parse_region(region)
    except ValueError as e:
        return f"[error] {e}"
    try:
        z = float(zoom if zoom not in (None, "") else 1.0)
    except (TypeError, ValueError):
        z = 1.0
    z = min(MAX_ZOOM, max(1.0, z))
    if reg is None and z != 1.0:
        note += "[note] zoom applies only together with region; showing the whole page\n"
        z = 1.0
    if reg is not None and z > 1.0:
        note += (f"[note] each image is at most {L} px on its long side, so zoom gains most on a small region\n")
    docdir, man = _doc_of(p)

    if ext in IMAGE_EXTS:
        rot = _rotation(man, 1)
        data, mime, n2 = await asyncio.to_thread(prepare_image, p.read_bytes(), L, rot, reg, z)
        if mime not in ("image/png", "image/jpeg"):
            return f"[error] {p.name}: {mime} images need Pillow to be converted; convert it to PNG with python in bash"
        label = _view_label(f"Image {p.name}", reg, z, rot)
        t = attach_image(ctx, data, mime, label)
        w, h = image_size(data)
        out = f"{note}{n2}[{label}: attached after this result, {w}x{h} px, ~{t} tokens]"
        if docdir is not None and (docdir / "pages" / "001.md").is_file():
            out += "\n" + _page_text_block(p, 1, docdir, man)
        return out

    n = await asyncio.to_thread(pdf_page_count, p)
    if n <= 0:
        if await asyncio.to_thread(pdf_is_encrypted, p):
            # 2026-11-06 (audit 05): a password-protected PDF was reported as damaged or as poppler missing; Claude's
            # PDF support names it (pdf-support docs: password-protected or encrypted PDFs are not supported)
            return (f"[error] {p.name} is password-protected, so its pages cannot be opened. Ask the user for an "
                    "unprotected copy (for example printed again to PDF without a password).")
        return f"[error] could not read the page count of {p.name} (pdfinfo and pdftoppm from poppler-utils are needed, or the PDF is damaged)"
    try:
        want = _parse_pages(pages)
    except ValueError as e:
        return f"[error] {e}"
    if not want:
        if n > WHOLE_PDF_MAX_PAGES:
            return (f"[error] {p.name} has {n} pages; a PDF over {WHOLE_PDF_MAX_PAGES} pages must be read with "
                    f"pages=[...], at most {cap} pages per call (e.g. pages=[1, 2, 3])")
        want = list(range(1, n + 1))
    bad = [x for x in want if not 1 <= x <= n]
    if bad:
        return f"[error] page(s) {bad} do not exist: {p.name} has {n} pages (1-{n})"
    if len(want) > cap:
        return f"[error] {len(want)} pages asked for; at most {cap} pages per call. Read pages {want[0]}-{want[cap - 1]} first, then the rest"
    pil = _pil() is not None
    render_long = min(MAX_IMAGE_PX, int(L * z)) if (reg is not None and pil) else L
    sem = asyncio.Semaphore(max(1, cfg.vlm_parallel))

    async def one(pg: int) -> Tuple[Optional[bytes], str, str, str, int]:
        async with sem:
            rot = await page_rotation(ctx, p, man, pg)
            try:
                raw = await asyncio.to_thread(render_pdf_page_long_side, p, pg, render_long)
                img, mime, n3 = await asyncio.to_thread(prepare_image, raw, L, rot, reg, 1.0)
            except Exception as e:
                img, mime, n3 = None, "", f"[error] render failed: {type(e).__name__}: {e}"[:300] + "\n"
            txt = await asyncio.to_thread(_page_text_block, p, pg, docdir, man)
            return img, mime, n3, txt, rot

    results = await asyncio.gather(*(one(pg) for pg in want))
    labels = man.get("page_labels") or []
    blocks, total, shown = [], 0, 0
    for pg, (img, mime, n3, txt, rot) in zip(want, results):
        head = f"## Page {pg}"
        if pg - 1 < len(labels) and str(labels[pg - 1]) != str(pg):
            head += f" (printed page {labels[pg - 1]})"
        line = n3
        if img is not None:
            label = _view_label(f"Page {pg} of {p.name}", reg, z, rot)
            t = attach_image(ctx, img, mime, label)
            total, shown = total + t, shown + 1
            w, h = image_size(img)
            line += f"[image: {label}, {w}x{h} px, ~{t} tokens]"
            scan_record(ctx.extra, str(p), "seen", [pg])     # Z: this page's image is in the agent's own context
        blocks.append(f"{head}\n{line.rstrip()}\n{txt}")
    from ..ingest import _ranges
    top = (f"{note}[{p.name}: pages {_ranges(sorted(want))} of {n}. {shown} page image(s) attached after this result "
           f"(~{total} tokens); each page's text is under its heading]")
    return top + "\n\n" + "\n\n".join(blocks)


async def pdf_pages_for_message(p: Path, max_pages: int) -> List[Dict[str, Any]]:
    """Every page of an attached PDF of at most max_pages pages, as Claude's PDF support sends it (BUILD-25-07: each
    page as an image with that page's text alongside): [{page, label, mime, data, tokens, text}]. [] when the PDF is
    longer, unreadable, or a page fails to render (the agent then uses view_pages as before)."""
    cfg = settings().ingest
    n = await asyncio.to_thread(pdf_page_count, p)
    if n <= 0 or n > max_pages:
        return []
    L = max(200, int(cfg.agent_image_long_side_px))
    docdir, man = _doc_of(p)
    labels = man.get("page_labels") or []
    sem = asyncio.Semaphore(max(1, cfg.vlm_parallel))

    async def one(pg: int) -> Optional[Dict[str, Any]]:
        async with sem:
            rot = _rotation(man, pg)
            try:
                raw = await asyncio.to_thread(render_pdf_page_long_side, p, pg, L)
                img, mime, _ = await asyncio.to_thread(prepare_image, raw, L, rot)
            except Exception:
                return None
            label = _view_label(f"Page {pg} of {p.name}", None, 1.0, rot)
            if pg - 1 < len(labels) and str(labels[pg - 1]) != str(pg):
                label += f" (printed page {labels[pg - 1]})"
            w, h = image_size(img)
            text = await asyncio.to_thread(_page_text_block, p, pg, docdir, man)
            return {"page": pg, "label": label, "mime": mime, "data": img, "tokens": image_tokens(w, h), "text": text}

    pages = await asyncio.gather(*(one(pg) for pg in range(1, n + 1)))
    return [] if any(x is None for x in pages) else list(pages)


async def ask_vlm(ctx: ToolContext, images: List[bytes], question: str, mime: str = "image/png",
                  max_tokens: int = 4096) -> str:
    if ctx.llm is None:
        return "[error] no LLM client available for vision"
    msgs = [{"role": "user", "content": image_content_parts(images, mime) + [{"type": "text", "text": question}]}]
    # same retry ladder as ingest (olmOCR): low temperature first, warmer when a reply is cut off or empty
    content, finish = "", ""
    for temp in settings().ingest.vlm_temperatures:
        res = await ctx.llm.chat(msgs, enable_thinking=False, max_tokens=max_tokens, reasoning_effort="low", temperature=temp)
        content, finish = res.content, res.finish_reason
        if finish in ("stop", "") and content.strip():
            break
    if finish not in ("stop", ""):
        content += f"\n[this reply was cut off at {max_tokens} tokens: ask about fewer rows]"
    return content


def _view_pages_schema() -> Dict[str, Any]:
    """scan_route "image": the agent looks at the pages itself (read_media); otherwise the tool's own schema."""
    cfg = settings().ingest
    if cfg.scan_route != "image":
        return {}
    return {"description": (
        "Look at pages of a PDF (or an image file) yourself: each page is rendered as an image "
        f"({cfg.agent_image_long_side_px} px on its long side, about 2,700 tokens a page) and attached to your context "
        "right after this result, and the result gives each page's text under its '## Page N' heading (the text layer, "
        "or the transcript made at upload, labelled; a scan with no text layer says so). Use it for scans, tables, "
        "statements, charts, handwriting, stamps and Tamil pages, and to check digits in the text against the page. "
        f"A PDF of more than {WHOLE_PDF_MAX_PAGES} pages needs explicit pages, at most {cfg.agent_image_max_pages} per "
        "call. For fine detail (small digits, one table cell, a faint stamp) look again with region=[x0, y0, x1, y1] "
        "as fractions of the page from the top left (e.g. [0, 0.5, 1, 1] is the bottom half) and zoom 2-4; keep the "
        "row and column headers inside the region so you can tell where you are."),
        "parameters": {"type": "object", "properties": {
            "path": {"type": "string", "description": "PDF or image path under /work"},
            "pages": {"type": "array", "items": {"type": "integer"},
                      "description": f"1-based page numbers (PDF only; needed over {WHOLE_PDF_MAX_PAGES} pages)"},
            "question": {"type": "string", "description": "optional: what you are looking for (kept with the result)"},
            "region": {"type": "array", "items": {"type": "number"}, "minItems": 4, "maxItems": 4,
                       "description": "optional crop [x0, y0, x1, y1], fractions of the page from the top left"},
            "zoom": {"type": "number", "description": "with region: enlarge the crop 1-4 times", "default": 1}},
            "required": ["path"]}}


@tool("view_pages", "Look at pages of a PDF (or an image file) with a vision model and answer a question about them. "
      "Use it when the page text (/work/docs/<id>/pages/NNN.md) is missing, garbled or a scan, and for tables, "
      "charts, diagrams, handwriting and Tamil pages; read the page text first when it looks clean, because that "
      "is faster. At most 8 pages per call; each page is read on its own and answered under its own '## Page N' "
      "heading. Ask a specific question rather than 'describe the page': the question you need answered (e.g. 'which "
      "entries have a 2015 date of receipt?'), or, only when every row must become data, 'list every row of the "
      "transactions table: date, debit, credit, balance'. If a reply says it was cut off, ask again about fewer rows.",
      {"type": "object", "properties": {
          "path": {"type": "string", "description": "PDF or image path under /work"},
          "pages": {"type": "array", "items": {"type": "integer"}, "description": "1-based page numbers (PDF only)"},
          "question": {"type": "string", "description": "what to extract or answer", "default": DEFAULT_QUESTION}},
       "required": ["path"]}, read_only=True, schema_fn=_view_pages_schema)
async def view_pages(ctx: ToolContext, path: str, pages: Optional[List[int]] = None,
                     question: str = DEFAULT_QUESTION,
                     region: Optional[List[float]] = None, zoom: float = 1.0) -> str:
    cfg = settings().ingest
    if cfg.scan_route == "image":
        out = await read_media(ctx, path, pages, region, zoom)
        q = (question or "").strip()
        if q and q != DEFAULT_QUESTION and not out.startswith("[error]"):
            out = f"[view_pages] Look at the attached page images (and the text below) for: {q}\n" + out
        return out
    p, note = existing_path(ctx, path)
    if p is None:
        return note
    ext = p.suffix.lower()
    _, man = _doc_of(p)
    if ext in IMAGE_EXTS:
        mime = "image/png" if ext == ".png" else ("image/webp" if ext == ".webp" else "image/jpeg")
        data = p.read_bytes()
        if ext == ".gif":
            data = gif_to_png(data)
            if data is None:
                return f"[error] {p.name}: a GIF needs Pillow to be converted; convert it to PNG with python in bash"
            mime = "image/png"
        if _rotation(man, 1):                      # set only by ingest.auto_rotate
            data, mime, _ = prepare_image(data, MAX_IMAGE_PX, _rotation(man, 1))
        answer = await ask_vlm(ctx, [data], question, mime)
        return note + answer + _save_views(ctx, p, [(1, answer)], question)
    if ext != ".pdf":
        return "[error] view_pages supports PDF and PNG/JPG/GIF/WEBP only; use read for text files"
    n = pdf_page_count(p)
    if not pages:
        pages = list(range(1, min(n, cfg.max_pages_per_view) + 1))
    pages = [int(x) for x in pages if 1 <= int(x) <= max(n, 1)][: cfg.max_pages_per_view]
    if not pages:
        return f"[error] no valid pages (document has {n} pages)"
    # one page per vision call, rendered like ingest (2800 px long side, 8000 tokens): several pages in one call at
    # 110 dpi dropped table rows and gave different rows on a second look (2026-10-28 arrear sheet, bank statements)
    sem = asyncio.Semaphore(max(1, cfg.vlm_parallel))

    async def one(pg: int) -> str:
        async with sem:
            try:
                img = await asyncio.to_thread(render_pdf_page_long_side, p, pg, cfg.vlm_long_side_px)
                rot = await page_rotation(ctx, p, man, pg)   # ingest.auto_rotate, or asked now for a folder file
                if rot:
                    img = (await asyncio.to_thread(prepare_image, img, MAX_IMAGE_PX, rot))[0]
            except Exception as e:
                return f"[error] render failed: {e}"
            return await ask_vlm(ctx, [img], f"Page {pg} of {p.name}. {question}", "image/jpeg",
                                 max_tokens=cfg.vlm_page_max_tokens)
    answers = await asyncio.gather(*(one(pg) for pg in pages))
    scan_record(ctx.extra, str(p), "seen", [pg for pg, a in zip(pages, answers) if not a.lstrip().startswith("[error]")])
    body = "\n\n".join(f"## Page {pg}\n{a.strip()}" for pg, a in zip(pages, answers))
    return f"{note}[pages {pages} of {n}, one vision call per page]\n{body}" + _save_views(ctx, p, list(zip(pages, answers)), question)


def _save_views(ctx: ToolContext, p: Path, answers: List[Tuple[int, str]], question: str) -> str:
    """Keep each page answer in a file (/work/docs/<id>/views/NNN-<hash>.md, or <name>_views/ next to the file), so a
    result masked out of the context can be read back instead of paying the vision call again. Returns the closing
    line naming the files ("" when nothing was saved)."""
    try:
        root = ctx.sandbox.host_path("/work").resolve()
        docdir, _ = _doc_of(p)
        d = (docdir / "views") if docdir is not None else p.parent / f"{p.stem}_views"
        rel = d.resolve().relative_to(root).as_posix()
    except Exception:                                 # outside /work (e.g. /spill): nothing to save into
        return ""
    qh = hashlib.sha1((question or "").encode("utf-8")).hexdigest()[:8]
    saved = []
    for pg, a in answers:
        if not (a or "").strip() or a.lstrip().startswith("[error]"):
            continue
        try:
            d.mkdir(parents=True, exist_ok=True)
            f = d / f"{pg:03d}-{qh}.md"
            f.write_text(f"# Page {pg} of {p.name}\nQuestion: {question}\n\n{a.strip()}\n", encoding="utf-8")
        except OSError:
            continue
        saved.append(f"/work/{rel}/{f.name}")
    if not saved:
        return ""
    return "\n[saved: " + ", ".join(saved) + "; read these files to see the answers again instead of asking again]"
