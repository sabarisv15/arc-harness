"""2026-11-14 GAIA run 2 fixes (bugs reproduced from the run's trajectories):
- 872bfbb1: a 1800x1282 PNG of 4.7 MB was inside the pixel limit, so its bytes went out unchanged; the model service
  answered HTTP 400 "Download multimodal file timed out" and the run ended. (a) An image file over
  ingest.agent_image_max_bytes is re-encoded as JPEG before sending (Anthropic: downsample before sending, request size
  limits can come first, BUILD-26-07 / BUILD-14-11). (b) An HTTP 400 that blames an image removes the images and
  re-sends once, so the run continues (Claude Code, CC1-21-25 / CC1-21-26).
- Wayback / arXiv 429 bursts: web_fetch waits out a short Retry-After once (RFC 6585 / RFC 9110; Anthropic's API clients
  honour Retry-After, GH2-20-07).
Run: python -m unittest tests.test_fix_gaia_run2_20261114"""
import io
import os
import tempfile
import unittest

from tests import test_harness  # noqa: F401  (sets the test environment)
from harness.config import settings
from harness.context import Context
from harness.orchestrator import IMAGE_REFUSED_FMT, _is_image_refusal
from harness.tools import docs, web
from tests.test_fix_loop import ScriptLLM, final_step, patched
from tests.test_fix_c_loop import run

try:
    from PIL import Image
except ImportError:                                   # pragma: no cover
    Image = None


def _noise_png(w=1800, h=1282, mode="RGB"):
    im = Image.frombytes(mode, (w, h), os.urandom(w * h * len(mode)))
    buf = io.BytesIO()
    im.save(buf, "PNG")
    return buf.getvalue()


@unittest.skipIf(Image is None, "Pillow not installed")
class HeavyImage(unittest.TestCase):
    def test_heavy_png_within_pixels_becomes_small_jpeg(self):
        data = _noise_png()
        self.assertGreater(len(data), 4_000_000)
        out, mime, _ = docs.prepare_image(data, 2000, max_bytes=2_000_000)
        self.assertEqual(mime, "image/jpeg")
        self.assertLess(len(out), len(data))
        self.assertEqual(docs.image_size(out), (1800, 1282))          # same pixels, smaller file

    def test_setting_is_the_default(self):
        data = _noise_png(900, 700)
        with patched(settings().ingest, agent_image_max_bytes=100_000):
            _, mime, _ = docs.prepare_image(data, 2000)
        self.assertEqual(mime, "image/jpeg")

    def test_small_png_keeps_its_bytes(self):
        im = Image.new("RGB", (400, 300), (10, 20, 30))
        buf = io.BytesIO(); im.save(buf, "PNG"); data = buf.getvalue()
        out, mime, _ = docs.prepare_image(data, 2000, max_bytes=2_000_000)
        self.assertEqual((out, mime), (data, "image/png"))

    def test_transparent_heavy_png_gets_white_background(self):
        im = Image.new("RGBA", (300, 200), (0, 0, 0, 0))
        buf = io.BytesIO(); im.save(buf, "PNG"); data = buf.getvalue()
        out, mime, _ = docs.prepare_image(data, 2000, max_bytes=10)
        self.assertEqual(mime, "image/jpeg")
        px = Image.open(io.BytesIO(out)).convert("RGB").getpixel((5, 5))
        self.assertGreater(min(px), 240)


class RefusalText(unittest.TestCase):
    def test_detects_image_refusals_only(self):
        self.assertTrue(_is_image_refusal('HTTP 400 from /chat/completions: {"message":"Download multimodal file timed out"}'))
        self.assertTrue(_is_image_refusal("HTTP 400: Could not process image"))
        self.assertFalse(_is_image_refusal("HTTP 400: This model's maximum context length is 32768"))
        self.assertFalse(_is_image_refusal("HTTP 500: image server down"))


def _img_msg():
    return {"role": "user", "content": [{"type": "text", "text": "[Attached image] /work/a.png"},
                                        {"type": "image_url", "image_url": {"url": "data:image/png;base64,AAAA"},
                                         "_label": "a.png"}]}


class DropImages(unittest.TestCase):
    def test_replaces_every_image_with_the_note(self):
        c = Context("s")
        c.messages = [_img_msg(), {"role": "user", "content": "plain"}]
        self.assertEqual(c.drop_images(IMAGE_REFUSED_FMT), 1)
        parts = c.messages[0]["content"]
        self.assertFalse(any(p.get("type") == "image_url" for p in parts))
        self.assertIn("a.png", parts[1]["text"])
        self.assertEqual(c.drop_images(IMAGE_REFUSED_FMT), 0)


class RefuseOnceLLM(ScriptLLM):
    """The first request is refused because of its image (as 872bfbb1 was); later ones work."""

    def __init__(self, steps):
        super().__init__(steps)
        self.refuse = True

    async def stream(self, messages, should_stop=None, **kw):
        if self.refuse:
            self.refuse = False
            self.requests.append(messages)
            yield {"type": "error", "error": 'HTTP 400 from /chat/completions: {"message":"Download multimodal file timed out"}'}
            return
        async for ev in super().stream(messages, should_stop=should_stop, **kw):
            yield ev


class RefusedImageRecovery(unittest.TestCase):
    def test_run_continues_without_the_image(self):
        from harness.orchestrator import Orchestrator
        from tests.test_fix_loop import dump_registry
        llm = RefuseOnceLLM([final_step("answer")])
        o = Orchestrator(workdir=tempfile.mkdtemp(), llm=llm, effort="light", stream_content=False, tools=dump_registry())
        o.ctx.messages.append(_img_msg())
        r = run(o.run("task"))
        self.assertEqual(r.final, "answer")
        self.assertEqual(len(llm.requests), 2)
        sent = str(llm.requests[1])
        self.assertNotIn("image_url", sent)
        self.assertIn("could not process it", sent)


class RetryAfter(unittest.TestCase):
    def test_parse(self):
        self.assertEqual(web._retry_after_s("7"), 7.0)
        self.assertIsNone(web._retry_after_s(None))
        self.assertIsNone(web._retry_after_s("soon"))
        self.assertEqual(web._retry_after_s("Mon, 01 Jan 2001 00:00:00 GMT"), 0.0)   # a date in the past: no wait

    def test_short_429_is_waited_out_once(self):
        try:
            import httpx
        except ImportError:                                    # pragma: no cover
            self.skipTest("no httpx")
        calls = []

        def handler(req):
            calls.append(1)
            if len(calls) == 1:
                return httpx.Response(429, headers={"retry-after": "0"})
            return httpx.Response(200, headers={"content-type": "text/html"}, text="<p>ok</p>")

        real = httpx.AsyncClient

        def fake(*a, **kw):
            kw["transport"] = httpx.MockTransport(handler)
            return real(*a, **kw)

        from unittest import mock
        with mock.patch.object(httpx, "AsyncClient", fake), mock.patch.object(web, "_target", lambda u: (u, {})):
            out = run(web._download("https://web.archive.org/x"))
        self.assertEqual(out[3], 200)
        self.assertEqual(len(calls), 2)

    def test_second_429_is_returned(self):
        import httpx
        from unittest import mock
        calls = []

        def handler(req):
            calls.append(1)
            return httpx.Response(429, headers={"retry-after": "0"})

        real = httpx.AsyncClient
        with mock.patch.object(httpx, "AsyncClient", lambda *a, **kw: real(*a, **dict(kw, transport=httpx.MockTransport(handler)))), \
                mock.patch.object(web, "_target", lambda u: (u, {})):
            out = run(web._download("https://web.archive.org/x"))
        self.assertEqual(out[3], 429)
        self.assertEqual(len(calls), 2)


if __name__ == "__main__":
    unittest.main()
