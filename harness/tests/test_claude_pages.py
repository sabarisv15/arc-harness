"""Claude page design (docs/18 sections 1 and 3): read_media attaches page images with their text, view_pages image
route and region/zoom, saved view_pages answers, ingest scan_route "image", layout_text, auto_rotate, and the
check_page screenshot. No GPU and no model server: vision calls go to small fakes.
Run: python -m unittest tests.test_claude_pages"""
from __future__ import annotations

import asyncio
import base64
import io
import json
import os
import re
import shutil
import struct
import sys
import tempfile
import unittest
import uuid
import zlib
from contextlib import contextmanager
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
os.environ.setdefault("ARCNAVE_DATA_DIR", tempfile.mkdtemp(prefix="arcnave_pages_"))
os.environ.setdefault("ARCNAVE_RUN_QUEUE", "0")

from harness.config import settings  # noqa: E402
from harness.index import Index  # noqa: E402
from harness.llm import LLMResult  # noqa: E402
from harness import ingest as ingest_mod  # noqa: E402
from harness.tools import docs, browser  # noqa: E402
from harness.tools import default_registry  # noqa: E402
from harness.tools.base import ToolContext  # noqa: E402

try:
    from PIL import Image
except Exception:  # pragma: no cover
    Image = None
HAVE_PIL = Image is not None
HAVE_POPPLER = all(shutil.which(x) for x in ("pdftoppm", "pdftotext", "pdfinfo"))


def run(coro):
    loop = asyncio.new_event_loop()
    try:
        return loop.run_until_complete(coro)
    finally:
        loop.close()


@contextmanager
def flags(**kw):
    cfg = settings().ingest
    old = {k: getattr(cfg, k) for k in kw}
    for k, v in kw.items():
        setattr(cfg, k, v)
    try:
        yield cfg
    finally:
        for k, v in old.items():
            setattr(cfg, k, v)


class FakeSandbox:
    def __init__(self, root: Path):
        self.workdir = str(root)

    def host_path(self, sp: str) -> Path:
        if sp.startswith("/work"):
            sp = sp[len("/work"):].lstrip("/")
        return (Path(self.workdir) / sp).resolve()


def make_ctx(llm=None):
    root = Path(tempfile.mkdtemp(prefix="work_"))
    return ToolContext(sandbox=FakeSandbox(root), workdir=str(root), session_id="t", llm=llm), root


def png_bytes(w, h):
    """Stdlib PNG (grey), so the check_page probe script needs no Pillow."""
    raw = b"".join(b"\x00" + b"\x80" * w for _ in range(h))

    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 0, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


def jpeg_bytes(w, h):
    buf = io.BytesIO()
    Image.new("RGB", (w, h), "white").save(buf, "JPEG", quality=90)
    return buf.getvalue()


def fake_render(pdf, page, long_side):
    """A4 portrait page as JPEG with its long side = long_side (like pdftoppm -scale-to)."""
    return jpeg_bytes(round(long_side * 595 / 842), long_side)


def sideways_render(pdf, page, long_side):
    """Page 2 was scanned sideways (landscape); the rest are portrait."""
    s = round(long_side * 595 / 842)
    return jpeg_bytes(long_side, s) if page == 2 else jpeg_bytes(s, long_side)


def _tiny_pdf(page_texts):
    """Minimal text PDF (Helvetica), one page per string (same builder as tests/test_harness.py)."""
    objs = ["<< /Type /Catalog /Pages 2 0 R >>", None, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"]
    kids = []
    for t in page_texts:
        lines = "".join(f"({s}) Tj 0 -14 Td " for s in t.split("\n"))
        stream = f"BT /F1 11 Tf 40 780 Td {lines}ET"
        objs.append(f"<< /Length {len(stream)} >>\nstream\n{stream}\nendstream")
        objs.append(f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents {len(objs)} 0 R "
                    f"/Resources << /Font << /F1 3 0 R >> >> >>")
        kids.append(f"{len(objs)} 0 R")
    objs[1] = f"<< /Type /Pages /Kids [{' '.join(kids)}] /Count {len(kids)} >>"
    out, offs = "%PDF-1.4\n", []
    for i, o in enumerate(objs, 1):
        offs.append(len(out))
        out += f"{i} 0 obj\n{o}\nendobj\n"
    xref = len(out)
    out += f"xref\n0 {len(objs) + 1}\n0000000000 65535 f \n" + "".join(f"{o:010d} 00000 n \n" for o in offs)
    out += f"trailer\n<< /Size {len(objs) + 1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    return out.encode("latin-1")


def make_doc(root: Path, n_pages: int, route, pages_md, manifest_extra=None, h="abc123"):
    d = root / "docs" / h
    (d / "pages").mkdir(parents=True)
    (d / "statement.pdf").write_bytes(b"%PDF-1.4 fake")
    for i, t in enumerate(pages_md, 1):
        (d / "pages" / f"{i:03d}.md").write_text(t, encoding="utf-8")
    m = {"file": "statement.pdf", "hash": h, "pages": n_pages, "route": route, "source": "statement.pdf",
         "page_labels": [str(i) for i in range(1, n_pages + 1)]}
    m.update(manifest_extra or {})
    (d / "manifest.json").write_text(json.dumps(m), encoding="utf-8")
    return d


LONG = "Opening balance 12,500.00 and the transactions of this month are listed below in order. " * 4


class TestHelpers(unittest.TestCase):
    def test_png_size_and_tokens(self):
        self.assertEqual(docs.image_size(png_bytes(300, 200)), (300, 200))
        self.assertEqual(docs.image_mime(png_bytes(3, 2)), "image/png")
        self.assertEqual(docs.image_tokens(1414, 2000), 2762)       # measured on Qwen3.8/vLLM: 2,745

    @unittest.skipUnless(HAVE_PIL, "Pillow missing")
    def test_jpeg_size(self):
        self.assertEqual(docs.image_size(jpeg_bytes(1414, 2000)), (1414, 2000))

    def test_parse_pages_and_region(self):
        self.assertEqual(docs._parse_pages("1-3, 8"), [1, 2, 3, 8])
        self.assertEqual(docs._parse_pages([2, 2, "3"]), [2, 3])
        self.assertEqual(docs._parse_pages(None), [])
        with self.assertRaises(ValueError):
            docs._parse_pages("first page")
        self.assertIsNone(docs._parse_region([0, 0, 1, 1]))
        self.assertEqual(docs._parse_region("0, 0.5, 1, 1"), [0.0, 0.5, 1.0, 1.0])
        for bad in ([0.5, 0, 0.2, 1], [0, 0, 2, 1], [1, 2, 3]):
            with self.assertRaises(ValueError):
                docs._parse_region(bad)


@unittest.skipUnless(HAVE_PIL, "Pillow missing")
class TestReadMediaImages(unittest.TestCase):
    def test_png_downscaled_and_attached(self):
        ctx, root = make_ctx()
        (root / "wide.png").write_bytes(png_bytes(4000, 1000))
        out = run(docs.read_media(ctx, "/work/wide.png"))
        att = ctx.extra["attach_images"]
        self.assertEqual(len(att), 1)
        self.assertEqual(att[0]["mime"], "image/png")
        self.assertEqual(docs.image_size(att[0]["data"]), (2000, 500))
        self.assertEqual(att[0]["tokens"], docs.image_tokens(2000, 500))
        self.assertEqual(att[0]["label"], "Image wide.png")
        self.assertIn("attached after this result, 2000x500 px", out)

    def test_small_image_bytes_kept(self):
        ctx, root = make_ctx()
        data = jpeg_bytes(800, 600)
        (root / "photo.jpg").write_bytes(data)
        run(docs.read_media(ctx, "/work/photo.jpg"))
        self.assertEqual(ctx.extra["attach_images"][0]["data"], data)     # no re-encoding of a JPEG that fits

    def test_region_zoom_on_image(self):
        ctx, root = make_ctx()
        (root / "sq.png").write_bytes(png_bytes(1000, 1000))
        out = run(docs.read_media(ctx, "/work/sq.png", region=[0, 0, 0.5, 0.5], zoom=2))
        att = ctx.extra["attach_images"][0]
        self.assertEqual(docs.image_size(att["data"]), (1000, 1000))      # 500 px crop enlarged twice
        self.assertIn("region x 0-0.5, y 0-0.5", att["label"])
        self.assertIn("zoom 2", out)

    def test_bad_region_is_an_error(self):
        ctx, root = make_ctx()
        (root / "sq.png").write_bytes(png_bytes(10, 10))
        self.assertTrue(run(docs.read_media(ctx, "/work/sq.png", region=[0.6, 0, 0.5, 1])).startswith("[error] region"))
        self.assertNotIn("attach_images", ctx.extra)

    def test_rotation_from_manifest(self):
        ctx, root = make_ctx()
        d = make_doc(root, 1, ["vlm"], ["transcript of the photo"], {"rotation": {"1": 90}, "source": "photo.jpg"})
        (d / "photo.jpg").write_bytes(jpeg_bytes(400, 200))
        out = run(docs.read_media(ctx, f"/work/docs/{d.name}/photo.jpg"))
        att = ctx.extra["attach_images"][0]
        self.assertEqual(docs.image_size(att["data"]), (200, 400))
        self.assertIn("turned upright (rotated 90 degrees clockwise)", att["label"])
        self.assertIn("transcript of the photo", out)


@unittest.skipUnless(HAVE_PIL, "Pillow missing")
class TestReadMediaPdf(unittest.TestCase):
    def setUp(self):
        self.patches = [mock.patch.object(docs, "render_pdf_page_long_side", side_effect=sideways_render),
                        mock.patch.object(docs, "pdf_page_text", side_effect=lambda pdf, pg, layout=False: "" if pg == 2 else f"text layer page {pg} " + LONG)]
        self.render = self.patches[0].start()
        self.text = self.patches[1].start()

    def tearDown(self):
        for p in self.patches:
            p.stop()

    def _pdf(self, n):
        ctx, root = make_ctx()
        (root / "a.pdf").write_bytes(b"%PDF-1.4 fake")
        return ctx, mock.patch.object(docs, "pdf_page_count", return_value=n)

    def test_page_rules(self):
        ctx, cnt = self._pdf(12)
        with cnt:
            self.assertIn("a PDF over 10 pages must be read with pages=[...], at most 20", run(docs.read_media(ctx, "/work/a.pdf")))
            self.assertIn("do not exist", run(docs.read_media(ctx, "/work/a.pdf", pages=[13])))
        with mock.patch.object(docs, "pdf_page_count", return_value=30):
            self.assertIn("at most 20 pages per call", run(docs.read_media(ctx, "/work/a.pdf", pages="1-21")))
        with cnt:
            self.assertNotIn("attach_images", ctx.extra)
            with flags(agent_image_max_pages=2):
                self.assertIn("at most 2 pages per call", run(docs.read_media(ctx, "/work/a.pdf", pages=[1, 2, 3])))

    def test_short_pdf_read_whole_with_pdftotext(self):
        ctx, cnt = self._pdf(3)
        with cnt:
            out = run(docs.read_media(ctx, "/work/a.pdf"))
        att = ctx.extra["attach_images"]
        self.assertEqual([a["label"] for a in att], [f"Page {i} of a.pdf" for i in (1, 2, 3)])
        self.assertTrue(all(a["mime"] == "image/jpeg" and max(docs.image_size(a["data"])) == 2000 for a in att))
        self.assertEqual(self.render.call_args_list[0].args[2], 2000)
        self.assertIn("## Page 1\n[image: Page 1 of a.pdf, 1413x2000 px", out)
        self.assertIn("Text layer (pdftotext, reading order):\ntext layer page 1", out)
        self.assertIn("## Page 2\n[image: Page 2 of a.pdf", out)
        self.assertIn("(no text layer: this page is a scan; read the image)", out)
        self.assertIn("3 page image(s) attached after this result", out)

    def test_uploaded_doc_uses_pages_md_layout_and_rotation(self):
        ctx, root = make_ctx()
        note = f"{docs.SCAN_NOTE} page 2 has no usable text layer and was not transcribed; look at it ...]"
        d = make_doc(root, 3, ["text", "image", "vlm"], ["md page one " + LONG, note, "row 1 1,234.00 transcribed"],
                     {"rotation": {"2": 90}, "page_labels": ["1", "ii", "3"]})
        (d / "pages" / "001.layout.txt").write_text("Date      Debit     Credit\n01/04     100.00", encoding="utf-8")
        with mock.patch.object(docs, "pdf_page_count", return_value=3):
            out = run(docs.read_media(ctx, f"/work/docs/{d.name}/statement.pdf", pages=[1, 2, 3]))
        self.text.assert_not_called()                                   # the uploaded doc's own page files are used
        att = ctx.extra["attach_images"]
        self.assertEqual(len(att), 3)
        w, h = docs.image_size(att[1]["data"])
        self.assertLess(w, h)                                           # the sideways page 2 is shown upright
        self.assertIn("turned upright (rotated 90 degrees clockwise)", att[1]["label"])
        self.assertIn(f"Text layer (pdftotext, reading order, /work/docs/{d.name}/pages/001.md):\nmd page one", out)
        self.assertIn(f"table columns kept (pdftotext -layout, /work/docs/{d.name}/pages/001.layout.txt):\nDate      Debit", out)
        self.assertIn("## Page 2 (printed page ii)", out)
        self.assertIn("(no text layer: this page is a scan; read the image)", out)
        self.assertNotIn(docs.SCAN_NOTE, out)
        self.assertIn("Text transcribed from this page's image at upload (can contain misread digits", out)

    def test_region_zoom_renders_larger_and_crops(self):
        ctx, cnt = self._pdf(1)
        with cnt:
            out = run(docs.read_media(ctx, "/work/a.pdf", pages=[1], region=[0, 0.5, 1, 1], zoom=2))
        self.assertEqual(self.render.call_args.args[2], 4000)
        w, h = docs.image_size(ctx.extra["attach_images"][0]["data"])
        self.assertEqual(max(w, h), 2000)                               # capped at agent_image_long_side_px
        self.assertGreater(w, h)                                        # bottom half of a portrait page
        self.assertIn("region x 0-1, y 0.5-1", out)
        self.assertIn("at most 2000 px on its long side", out)

    def test_zoom_without_region_noted(self):
        ctx, cnt = self._pdf(1)
        with cnt:
            out = run(docs.read_media(ctx, "/work/a.pdf", zoom=3))
        self.assertIn("zoom applies only together with region", out)
        self.assertEqual(self.render.call_args.args[2], 2000)


class FakeAsk:
    """Vision stand-in for view_pages' transcribe route."""

    def __init__(self):
        self.calls = []

    async def chat(self, messages, **kw):
        text = messages[0]["content"][-1]["text"]
        self.calls.append(text)
        m = re.search(r"Page (\d+)", text)
        return LLMResult(content=f"answer for page {m.group(1) if m else 1}", finish_reason="stop")


class TestViewPages(unittest.TestCase):
    def test_schema_follows_scan_route(self):
        t = default_registry.get("view_pages")
        with flags(scan_route="transcribe"):
            props = t.schema()["function"]["parameters"]["properties"]
            self.assertNotIn("region", props)
            self.assertIn("At most 8 pages per call", t.schema()["function"]["description"])
        with flags(scan_route="image"):
            f = t.schema()["function"]
            self.assertIn("region", f["parameters"]["properties"])
            self.assertIn("zoom", f["parameters"]["properties"])
            self.assertIn("at most 20 per call", f["description"])

    @unittest.skipUnless(HAVE_PIL, "Pillow missing")
    def test_image_route_uses_read_media(self):
        llm = FakeAsk()
        ctx, root = make_ctx(llm)
        (root / "shot.png").write_bytes(png_bytes(100, 80))
        with flags(scan_route="image"):
            out = run(docs.view_pages(ctx, "/work/shot.png", question="what is the closing balance?"))
            plain = run(docs.view_pages(ctx, "/work/shot.png"))
        self.assertEqual(llm.calls, [])                                 # no separate vision call
        self.assertEqual(len(ctx.extra["attach_images"]), 2)
        self.assertTrue(out.startswith("[view_pages] Look at the attached page images (and the text below) for: what is the closing balance?"))
        self.assertTrue(plain.startswith("[Image shot.png"))

    @unittest.skipUnless(HAVE_PIL, "Pillow missing")
    def test_transcribe_route_saves_page_answers(self):
        import hashlib
        llm = FakeAsk()
        ctx, root = make_ctx(llm)
        d = make_doc(root, 2, ["vlm", "vlm"], ["a", "b"])
        q = "list every row"
        qh = hashlib.sha1(q.encode()).hexdigest()[:8]
        with flags(scan_route="transcribe"), mock.patch.object(docs, "render_pdf_page_long_side", side_effect=fake_render), \
                mock.patch.object(docs, "pdf_page_count", return_value=2):
            out = run(docs.view_pages(ctx, f"/work/docs/{d.name}/statement.pdf", pages=[1, 2], question=q))
        self.assertEqual(len(llm.calls), 2)
        self.assertNotIn("attach_images", ctx.extra)
        self.assertIn("## Page 1\nanswer for page 1", out)
        saved = [f"/work/docs/{d.name}/views/{pg:03d}-{qh}.md" for pg in (1, 2)]
        self.assertTrue(out.endswith(f"[saved: {saved[0]}, {saved[1]}; read these files to see the answers again instead of asking again]"))
        self.assertIn("answer for page 2", (d / "views" / f"002-{qh}.md").read_text(encoding="utf-8"))
        # a file outside an uploaded doc: next to the file
        (root / "photo.png").write_bytes(png_bytes(20, 20))
        with flags(scan_route="transcribe"):
            out2 = run(docs.view_pages(ctx, "/work/photo.png", question=q))
        self.assertTrue((root / "photo_views" / f"001-{qh}.md").is_file())
        self.assertIn(f"/work/photo_views/001-{qh}.md", out2)


class FakeVision:
    """Ingest vision stand-in: the orientation question gets 90 for a landscape image, transcription echoes the page."""

    def __init__(self):
        self.rotate_calls, self.transcribe = 0, []

    async def chat(self, messages, **kw):
        parts = messages[0]["content"]
        text = parts[-1]["text"]
        img = base64.b64decode(parts[0]["image_url"]["url"].split(",", 1)[1])
        w, h = docs.image_size(img)
        if "upright" in text:
            self.rotate_calls += 1
            return LLMResult(content="90" if w > h else "0", finish_reason="stop")
        m = re.search(r"This is page (\d+)", text)
        pg = int(m.group(1)) if m else 1
        self.transcribe.append((pg, w, h))
        return LLMResult(content=f"transcribed page {pg} with all rows", finish_reason="stop")


@unittest.skipUnless(HAVE_PIL, "Pillow missing")
class TestIngestFlags(unittest.TestCase):
    TEXTS = [LONG, "p2 short", ""]

    def _ingest(self, src=None, texts=None):
        d = Path(tempfile.mkdtemp(prefix="ing_"))
        if src is None:
            src = d / "scan.pdf"
            src.write_bytes(b"%PDF-1.4 " + uuid.uuid4().hex.encode())
        llm = FakeVision()
        with mock.patch.object(ingest_mod, "pdf_text_pages", return_value=list(texts or self.TEXTS)), \
                mock.patch.object(ingest_mod, "render_pdf_page_long_side", side_effect=sideways_render), \
                mock.patch.object(ingest_mod, "pdf_page_text", side_effect=lambda s, i, layout=False: f"L{i}  COL  COL"):
            m = run(ingest_mod.Ingestor(llm=llm, index=Index(str(d / "ix.sqlite"))).ingest(src, scope=f"s{uuid.uuid4().hex}"))
        return m, llm, src

    def test_default_route_unchanged(self):
        m, llm, _ = self._ingest()
        self.assertEqual(m["route"], ["text", "vlm", "vlm"])
        self.assertEqual(sorted(p for p, _, _ in llm.transcribe), [2, 3])
        self.assertEqual(llm.rotate_calls, 0)
        self.assertEqual((m["scan_route"], m["ingest_version"]), ("transcribe", 3))
        for k in ("layout_text", "layout_pages", "auto_rotate", "rotation"):
            self.assertNotIn(k, m)
        self.assertFalse(list(Path(m["dir"], "pages").glob("*.layout.txt")))

    def test_image_route_no_transcription(self):
        with flags(scan_route="image"):
            m, llm, src = self._ingest()
            summary = ingest_mod.Ingestor(llm=llm).manifest_summary(m)
        self.assertEqual(llm.transcribe, [])
        self.assertEqual(m["route"], ["text", "image", "image"])
        self.assertEqual(m["scan_route"], "image")
        pages = Path(m["dir"], "pages")
        p2 = (pages / "002.md").read_text(encoding="utf-8")
        self.assertTrue(p2.startswith("p2 short\n" + docs.SCAN_NOTE))
        self.assertIn(f"read(path='/work/docs/{m['hash']}/scan.pdf', pages=[2])", p2)
        self.assertTrue((pages / "003.md").read_text(encoding="utf-8").startswith(docs.SCAN_NOTE))
        self.assertEqual((pages / "001.md").read_text(encoding="utf-8"), LONG)
        self.assertIn("Pages 2-3 are scans with no usable text layer and were NOT transcribed", summary)
        self.assertNotIn("transcribed from images", summary)
        # switching back to transcription must not reuse the image-route manifest
        m2, llm2, _ = self._ingest(src=src)
        self.assertEqual(m2["route"], ["text", "vlm", "vlm"])
        self.assertEqual(len(llm2.transcribe), 2)

    def test_old_manifest_not_mistaken_for_image_route(self):
        m, _, src = self._ingest()                                     # transcribed (default route)
        mf = Path(m["dir"], "manifest.json")
        old = json.loads(mf.read_text(encoding="utf-8"))
        old.pop("scan_route")                                          # a manifest from before this change
        mf.write_text(json.dumps(old), encoding="utf-8")
        _, llm_same, _ = self._ingest(src=src)
        self.assertEqual(llm_same.transcribe, [])                      # same route: cache reused
        with flags(scan_route="image"):
            m3, _, _ = self._ingest(src=src)
        self.assertEqual(m3["route"], ["text", "image", "image"])

    def test_layout_text(self):
        m, _, src = self._ingest()
        self.assertFalse(list(Path(m["dir"], "pages").glob("*.layout.txt")))
        with flags(layout_text=True):
            m2, llm2, _ = self._ingest(src=src)                        # flag turned on: the cache is not enough
            summary = ingest_mod.Ingestor(llm=llm2).manifest_summary(m2)
        self.assertEqual((m2["layout_text"], m2["layout_pages"]), (True, [1]))
        self.assertEqual(Path(m2["dir"], "pages", "001.layout.txt").read_text(encoding="utf-8"), "L1  COL  COL")
        self.assertFalse(Path(m2["dir"], "pages", "002.layout.txt").exists())
        self.assertIn("Pages 1 also have pages/NNN.layout.txt (pdftotext -layout", summary)
        with flags(scan_route="image"):                                # any re-ingest with the flag off drops them
            m3, _, _ = self._ingest(src=src)
        self.assertNotIn("layout_pages", m3)
        self.assertFalse(Path(m3["dir"], "pages", "001.layout.txt").exists())

    def test_auto_rotate(self):
        with flags(auto_rotate=True):
            m, llm, _ = self._ingest()
            summary = ingest_mod.Ingestor(llm=llm).manifest_summary(m)
        self.assertEqual(llm.rotate_calls, 3)                          # scanned pages only; page 2 is asked again once turned
        self.assertEqual((m["auto_rotate"], m["rotation"]), (True, {"2": 90}))
        self.assertEqual(m["rotate_method"], ingest_mod.ROTATE_METHOD)
        dims = {p: (w, h) for p, w, h in llm.transcribe}
        self.assertLess(dims[2][0], dims[2][1])                        # the sideways page was turned before transcription
        self.assertIn("Pages 2 were scanned sideways or upside down", summary)

    def test_old_rotation_method_is_reingested(self):
        with flags(auto_rotate=True):
            m, _, src = self._ingest()
            mf = Path(m["dir"], "manifest.json")
            old = json.loads(mf.read_text(encoding="utf-8"))
            old.pop("rotate_method")                                   # rotations from the one-answer method
            mf.write_text(json.dumps(old), encoding="utf-8")
            _, llm2, _ = self._ingest(src=src)
        self.assertGreater(llm2.rotate_calls, 0)

    def test_image_upload_image_route(self):
        d = Path(tempfile.mkdtemp(prefix="img_"))
        src = d / "receipt.png"
        src.write_bytes(png_bytes(64, 48))
        with flags(scan_route="image"):
            m, llm, _ = self._ingest(src=src)
        self.assertEqual(llm.transcribe, [])
        self.assertEqual(m["route"], ["image"])
        self.assertTrue(Path(m["dir"], "pages", "001.md").read_text(encoding="utf-8").startswith(docs.SCAN_NOTE))


class ScriptRotate:
    """Orientation answers in order; records the size of each image it was shown."""

    def __init__(self, answers):
        self.answers, self.seen = list(answers), []

    async def chat(self, messages, **kw):
        img = base64.b64decode(messages[0]["content"][0]["image_url"]["url"].split(",", 1)[1])
        self.seen.append(docs.image_size(img))
        a = self.answers.pop(0)
        if isinstance(a, Exception):
            raise a
        return LLMResult(content=a, finish_reason="stop")


@unittest.skipUnless(HAVE_PIL, "Pillow missing")
class TestUprightRotation(unittest.TestCase):
    """2026-11-02 E-waste register: Qwen said 90 for pages that needed 270; olmOCR's loop (turn by the correction, ask
    again, add up) gave 90, 180, 0 -> 270 on all of them."""

    def ask(self, answers):
        llm = ScriptRotate(answers)
        return run(ingest_mod.upright_rotation(llm, jpeg_bytes(400, 200), "image/jpeg", 0.1)), llm

    def test_upright_page_costs_one_call(self):
        deg, llm = self.ask(["0"])
        self.assertEqual((deg, len(llm.seen)), (0, 1))

    def test_wrong_direction_is_corrected_by_asking_again(self):
        deg, llm = self.ask(["90", "180", "0"])
        self.assertEqual(deg, 270)
        self.assertEqual(llm.seen[0], (400, 200))
        self.assertEqual(llm.seen[1], (200, 400))                   # asked again on the page turned 90
        self.assertEqual(llm.seen[2], (200, 400))                   # then on the page turned 270 (90 + 180)

    def test_right_first_answer_is_confirmed(self):
        deg, llm = self.ask(["270", "0"])
        self.assertEqual((deg, len(llm.seen)), (270, 2))

    def test_capped_and_failures(self):
        deg, llm = self.ask(["90"] * 10)
        self.assertEqual(len(llm.seen), ingest_mod.ROTATE_MAX_ASKS)
        self.assertEqual(self.ask([RuntimeError("down")])[0], 0)
        self.assertEqual(self.ask(["180", RuntimeError("down")])[0], 180)
        self.assertEqual(self.ask(["sideways"])[0], 0)


PROBE_STUB = """import json, sys
a = json.loads(sys.argv[1])
open(a["shot"], "wb").write(bytes.fromhex(sys.argv[2]))
print(json.dumps({"console": [], "page_errors": ["ReferenceError: lerp is not defined"], "blocked": [], "failed": [], "title": "demo"}))
"""


class TestCheckPageScreenshot(unittest.TestCase):
    def _check(self, route):
        ctx, root = make_ctx()
        (root / "index.html").write_text("<html></html>", encoding="utf-8")
        stub = Path(tempfile.mkdtemp(prefix="probe_")) / "probe.py"
        stub.write_text(PROBE_STUB, encoding="utf-8")
        shot = png_bytes(64, 40).hex()
        real_exec = asyncio.create_subprocess_exec

        async def fake_exec(py, probe, args, **kw):                    # the real probe needs Playwright
            return await real_exec(sys.executable, str(stub), args, shot, **kw)
        bcfg = settings().browser
        old = bcfg.python
        bcfg.python = sys.executable
        try:
            with flags(scan_route=route), mock.patch.object(browser.asyncio, "create_subprocess_exec", side_effect=fake_exec):
                out = run(browser.check_page(ctx, "/work/index.html"))
        finally:
            bcfg.python = old
        return ctx, out

    def test_screenshot_attached_on_image_route(self):
        ctx, out = self._check("image")
        att = ctx.extra["attach_images"]
        self.assertEqual(len(att), 1)
        self.assertEqual((att[0]["mime"], docs.image_size(att[0]["data"])), ("image/png", (64, 40)))
        self.assertIn("Screenshot of /work/index.html", att[0]["label"])
        self.assertIn("Uncaught errors (1):\n- ReferenceError: lerp is not defined", out)
        self.assertIn("The screenshot is attached after this result", out)
        self.assertIn("What the screen shows:", out)

    def test_no_attachment_on_transcribe_route(self):
        ctx, out = self._check("transcribe")
        self.assertNotIn("attach_images", ctx.extra)
        self.assertNotIn("attached after this result", out)


@unittest.skipUnless(HAVE_POPPLER and HAVE_PIL, "pdftoppm/pdftotext/pdfinfo (poppler-utils) or Pillow missing")
class TestRealPoppler(unittest.TestCase):
    def test_read_media_real_pdf(self):
        ctx, root = make_ctx()
        (root / "two.pdf").write_bytes(_tiny_pdf(["Closing balance 4,321.00\n" + "Ohm law line\n" * 20, "x"]))
        out = run(docs.read_media(ctx, "/work/two.pdf"))
        att = ctx.extra["attach_images"]
        self.assertEqual(len(att), 2)
        self.assertTrue(all(a["mime"] == "image/jpeg" and max(docs.image_size(a["data"])) == 2000 for a in att))
        self.assertIn("Closing balance 4,321.00", out)
        self.assertIn("Text layer: only 1 characters, probably a scan", out)

    def test_ingest_image_route_real_pdf(self):
        d = Path(tempfile.mkdtemp(prefix="real_"))
        pdf = d / "scan.pdf"
        pdf.write_bytes(_tiny_pdf([f"{d.name}\n" + "Ohm law states the current is proportional to voltage.\n" * 6, f"{d.name} p2"]))
        llm = FakeVision()
        with flags(scan_route="image", layout_text=True):
            m = run(ingest_mod.Ingestor(llm=llm, index=Index(str(d / "ix.sqlite"))).ingest(pdf, scope=f"s{uuid.uuid4().hex}"))
        self.assertEqual(m["route"], ["text", "image"])
        self.assertEqual(m["layout_pages"], [1])
        self.assertEqual(llm.transcribe, [])


if __name__ == "__main__":
    unittest.main()
