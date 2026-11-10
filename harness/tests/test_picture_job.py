"""make_picture (2026-11-07): explanation first, the picture drawn and browser-checked in the background.
Run: python -m unittest -v tests.test_picture_job"""
import asyncio
import unittest
from types import SimpleNamespace
from unittest import mock

from tests import test_harness as th          # noqa: F401  (sets the test environment)
from harness.tools import picture
from harness import prompts


class Extract(unittest.TestCase):
    def test_fenced_block_and_try_line(self):
        frag, tr = picture.extract("```widget:html\n<svg viewBox=\"0 0 680 300\"></svg>\n<script>x()</script>\n```\n"
                                   "Press Play, then move the slider.\nmore")
        self.assertTrue(frag.startswith("<svg"))
        self.assertEqual(tr, "Press Play, then move the slider.")

    def test_missing_fence_taken_from_svg_to_script(self):
        frag, tr = picture.extract("Here it is:\n<svg viewBox=\"0 0 680 300\"></svg>\n<script>F()</script>\nTry it.")
        self.assertTrue(frag.startswith("<svg") and frag.endswith("</script>"))
        self.assertEqual(tr, "Try it.")

    def test_nothing(self):
        self.assertEqual(picture.extract("no picture here"), ("", ""))


class Edits(unittest.TestCase):
    block = "<g id=\"ndl\"></g>\n<script>Arcnave.place('#ndl', {r: 30});</script>"

    def test_applied_in_place(self):
        out = picture.apply_edits(self.block, '[{"old": "{r: 30}", "new": "{r: 30, ox: 313, oy: 252}"}]')
        self.assertIn("ox: 313", out)

    def test_old_not_unique_or_missing_is_refused(self):
        self.assertIsNone(picture.apply_edits(self.block, '[{"old": "nothing like this", "new": "x"}]'))
        self.assertIsNone(picture.apply_edits(self.block + self.block, '[{"old": "{r: 30}", "new": "x"}]'))
        self.assertIsNone(picture.apply_edits(self.block, "```widget:html\n<svg></svg>\n```"))


class Prompts(unittest.TestCase):
    def test_job_variant_replaces_inline_picture(self):
        j = prompts.VISUAL_EXPLAIN_JOB
        self.assertIn("call make_picture first", j)
        self.assertNotIn(prompts._VE_ONE_PASS, j)
        self.assertNotIn(prompts._VE_ORDER, j)
        self.assertIn("widget:lab", j)                                   # the Lab route stays inline
        self.assertIn("Arcnave.film", prompts.PICTURE_SYSTEM)            # the drawing rules go to the job
        fx = SimpleNamespace(prompt_visual_explain=True, picture_job=True)
        s = prompts.with_round_lines(prompts.SYSTEM, fx, 4000)
        self.assertIn("call make_picture first", s)
        fx.picture_job = False
        self.assertNotIn("call make_picture first", prompts.with_round_lines(prompts.SYSTEM, fx, 4000))


class Job(unittest.TestCase):
    def _ctx(self, replies):
        calls = []

        async def chat(msgs, **kw):
            calls.append(msgs)
            return SimpleNamespace(content=replies[len(calls) - 1], latency_s=0.1, completion_tokens=10)
        return SimpleNamespace(session_id="s1", extra={"user_task": "q"}, llm=SimpleNamespace(chat=chat)), calls

    def test_fixed_with_an_edit_round(self):
        good = "```widget:html\n<svg viewBox=\"0 0 680 300\"><g id=\"n\"></g></svg><script>A({r: 1})</script>\n```\nPress Play."
        ctx, calls = self._ctx([good, '[{"old": "{r: 1}", "new": "{r: 1, ox: 5, oy: 5}"}]'])
        results = iter([{"problems": ["#n leaves the picture at step 2/3"]}, {"problems": []}])

        async def fake_probe(fragment):
            return next(results)
        with mock.patch.object(picture, "probe", fake_probe):
            r = asyncio.run(picture._job(ctx, "t", "en", "plan"))
        self.assertTrue(r["shown"])
        self.assertEqual([x["how"] for x in r["rounds"]], ["draw", "edit"])
        self.assertIn("ox: 5", r["text"])
        self.assertIn("```widget:html", r["text"])
        self.assertIn("The current block is below", calls[1][-1]["content"])

    def test_script_error_left_is_not_shown(self):
        bad = "```widget:html\n<svg viewBox=\"0 0 680 300\"></svg><script>x()</script>\n```"
        ctx, _ = self._ctx([bad] * 3)

        async def fake_probe(fragment):
            return {"problems": ["script error: x is not defined"]}
        with mock.patch.object(picture, "probe", fake_probe):
            r = asyncio.run(picture._job(ctx, "t", "ta", "plan"))
        self.assertFalse(r["shown"])
        self.assertNotIn("widget:html", r["text"])
        self.assertEqual(len(r["rounds"]), picture.FIX_ROUNDS + 1)

    def test_one_picture_per_answer(self):
        ctx = SimpleNamespace(session_id="s1", extra={"picture_tasks": [object()]})
        out = asyncio.run(picture.make_picture.__wrapped__(ctx, "t", "en", "p")) if hasattr(picture.make_picture, "__wrapped__") \
            else asyncio.run(picture.make_picture(ctx, "t", "en", "p"))
        self.assertIn("one picture per answer", out)


BROWSER_PY = picture.Path("D:/arcnave-local/.venv-browser/Scripts/python.exe")


@unittest.skipUnless(BROWSER_PY.exists(), "browser venv (Playwright) not installed here")
class ProbeIds(unittest.TestCase):
    """2026-11-07: '#d' + i (ids built at run time) was reported as a missing element #d; a real missing id still counts."""

    def run_probe(self, script):
        import json, subprocess, tempfile
        from harness.tools.browser import KIT_HEAD
        body = ('<svg viewBox="0 0 200 100"><circle id="d1" cx="20" cy="50" r="5"/><circle id="d2" cx="60" cy="50" r="5"/>'
                f"</svg><script>{script}</script>")
        with tempfile.TemporaryDirectory() as td:
            p = picture.Path(td) / "b.html"
            p.write_text(body, encoding="utf-8")
            out = subprocess.run([str(BROWSER_PY), str(picture.PROBE), json.dumps({"head": str(KIT_HEAD), "body": str(p)})],
                                 capture_output=True, text=True, timeout=120).stdout
        return " | ".join(json.loads(out.strip().splitlines()[-1])["problems"])

    def test_built_up_ids_are_not_missing(self):
        probs = self.run_probe("for (let i = 1; i <= 2; i++) { document.querySelector('#d' + i); "
                               "document.getElementById('d' + i); }")
        self.assertNotIn("uses #d,", probs)

    def test_real_missing_id_still_reported(self):
        probs = self.run_probe("document.querySelector('#d' + 1); document.querySelector(\"#dot\");")
        self.assertIn("uses #dot,", probs)


if __name__ == "__main__":
    unittest.main()
