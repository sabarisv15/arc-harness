"""render_animation (tools/animation.py): the scene guard, and one real render when the manim venv is present."""
import asyncio
import os
import tempfile
import unittest
from pathlib import Path

from harness.tools.manim_guard import check_scene

GOOD = '''from manim import *
import numpy as np

class Bus(Scene):
    def construct(self):
        c = Circle(1, fill_color="#f2a93b", fill_opacity=1)
        t = Text("நிலைமம்", font_size=36).to_edge(UP)
        self.play(Create(c), Write(t), run_time=1)
        self.play(c.animate.shift(RIGHT * 2), run_time=1)
        self.wait(0.5)
'''

MANIM_PY = Path(r"D:/arcnave-local/.venv-manim/Scripts/python.exe")


class Guard(unittest.TestCase):
    def test_good_scene_passes(self):
        self.assertEqual(check_scene(GOOD, "Bus"), [])

    def test_missing_scene_class(self):
        self.assertTrue(any("no class named" in p for p in check_scene(GOOD, "Other")))

    def test_blocks_escapes(self):
        bad = {
            "import os": "import os",
            "import subprocess as s": "subprocess",
            "from pathlib import Path": "pathlib",
            "x = open('a.txt')": "open",
            "x = eval('1')": "eval",
            "x = ().__class__.__bases__": "__class__",
            "x = getattr(Scene, 'render')": "getattr",
            "x = '{0.__class__}'.format(1)": "__",
            "config.media_dir = 'C:/'": "config",
            "x = ImageMobject('C:/secret.png')": "ImageMobject",
            "x = np.load('a.npy')": ".load",
            "self.add_sound('a.wav')": "add_sound",
            "x = __import__('os')": "__import__",
        }
        for line, why in bad.items():
            code = GOOD + "\n" + line + "\n"
            probs = check_scene(code, "Bus")
            self.assertTrue(probs, f"not blocked: {line}")
            self.assertTrue(any(why.strip(".") in p for p in probs), f"{line}: {probs}")

    def test_latex_points_to_text(self):
        probs = check_scene(GOOD + "\nx = MathTex('V=IR')\n", "Bus")
        self.assertTrue(any("LaTeX" in p and "Text" in p for p in probs))

    def test_syntax_error(self):
        self.assertTrue(check_scene("class Bus(Scene:\n", "Bus")[0].startswith("line 1"))


@unittest.skipUnless(MANIM_PY.exists(), "manim venv not installed")
class RealRender(unittest.TestCase):
    def test_renders_mp4_and_frames(self):
        import json
        import subprocess
        runner = Path(__file__).resolve().parents[1] / "harness" / "tools" / "manim_run.py"
        with tempfile.TemporaryDirectory() as td:
            args = {"code": GOOD, "scene": "Bus", "name": "t_bus", "out_dir": td, "font": "Nirmala UI",
                    "quality": "low_quality"}
            p = subprocess.run([str(MANIM_PY), "-I", str(runner), json.dumps(args)], capture_output=True, timeout=180)
            r = json.loads(p.stdout.decode("utf-8", "replace").strip().splitlines()[-1])
            self.assertTrue(r["ok"], r)
            self.assertTrue(Path(r["mp4"]).exists())
            self.assertGreater(r["duration"], 2)
            self.assertEqual(r["n_frames"], 3)

    def test_runtime_import_is_blocked_inside_runner(self):
        import json
        import subprocess
        runner = Path(__file__).resolve().parents[1] / "harness" / "tools" / "manim_run.py"
        sneaky = GOOD.replace("self.wait(0.5)", "self.wait(0.5)\n        x = open")
        with tempfile.TemporaryDirectory() as td:
            args = {"code": sneaky, "scene": "Bus", "name": "t", "out_dir": td}
            p = subprocess.run([str(MANIM_PY), "-I", str(runner), json.dumps(args)], capture_output=True, timeout=180)
            r = json.loads(p.stdout.decode("utf-8", "replace").strip().splitlines()[-1])
            self.assertFalse(r["ok"])
            self.assertIn("not allowed", r["error"])


if __name__ == "__main__":
    unittest.main()
