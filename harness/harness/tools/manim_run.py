"""Runs inside the manim venv (settings.manim.python), started by tools/animation.py:  python -I manim_run.py <json>
json: {"code", "scene", "name", "out_dir", "font", "quality"}. Prints one JSON line:
{"ok": true, "mp4": path, "duration": s, "frames": png path} or {"ok": false, "error": text}.

The scene is checked again here (manim_guard), its imports are removed, and it runs with manim / math / random / numpy
already in its namespace and a reduced set of builtins (no __import__, open, eval, exec), in a temp working folder.
"""
import json
import os
import re
import shutil
import subprocess
import sys
import traceback

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from manim_guard import check_scene  # noqa: E402

SAFE_BUILTINS = ["abs", "all", "any", "bool", "dict", "enumerate", "filter", "float", "int", "isinstance", "len",
                 "list", "map", "max", "min", "pow", "print", "range", "reversed", "round", "set", "sorted", "str",
                 "sum", "tuple", "zip", "super", "divmod", "frozenset", "complex", "hasattr", "iter", "next", "slice",
                 "property", "Exception", "ValueError", "IndexError", "KeyError", "TypeError", "ZeroDivisionError",
                 "True", "False", "None", "__build_class__", "__name__"]

_SAFE_NAME_RE = re.compile(r"^[A-Za-z0-9._-]{1,120}$")
_SENSITIVE_ENV_RE = re.compile(
    r"(?:KEY|TOKEN|SECRET|PASSWORD|PASSWD|CREDENTIAL|AUTH|COOKIE|SESSION|PRIVATE|CERT|"
    r"^AWS_|^GCP_|^GOOGLE_|^AZURE_|^ANTHROPIC_|^OPENAI_|^SARVAM_|^ARCNAVE_|^BRIDGE_|^GITHUB_|^GH_)",
    re.IGNORECASE,
)


def _scrubbed_env(out_dir: str) -> dict:
    """Return a minimal environment stripped of all credentials and tokens (PY-01)."""
    env = {}
    for k, v in os.environ.items():
        if _SENSITIVE_ENV_RE.search(k):
            continue
        if k in ("PATH", "LANG", "LC_ALL", "LC_CTYPE", "SYSTEMROOT", "WINDIR", "COMSPEC",
                 "VIRTUAL_ENV", "FONTCONFIG_PATH", "FONTCONFIG_FILE", "XDG_DATA_DIRS"):
            env[k] = v
    env["HOME"] = out_dir
    env["TMPDIR"] = out_dir
    env["TEMP"] = out_dir
    env["TMP"] = out_dir
    env["ARCNAVE_MANIM_IN_SANDBOX"] = "1"
    return env


def _apply_resource_limits() -> None:
    """Apply POSIX resource limits (CPU, open files, address space) as defense-in-depth (PY-01)."""
    try:
        import resource
    except ImportError:
        return
    for limit_name, val in (
        ("RLIMIT_CPU", 120),
        ("RLIMIT_NOFILE", 256),
        ("RLIMIT_AS", 4 * 1024 * 1024 * 1024),
    ):
        res = getattr(resource, limit_name, None)
        if res is None:
            continue
        try:
            soft, hard = resource.getrlimit(res)
            target = val if hard < 0 else min(val, hard)
            resource.setrlimit(res, (target, hard))
        except (OSError, ValueError):
            pass


def _maybe_reexec_in_sandbox(raw_arg: str, out_dir: str) -> bool:
    """On Linux with bwrap available, re-execute inside a network-isolated bwrap sandbox (PY-01)."""
    if os.environ.get("ARCNAVE_MANIM_IN_SANDBOX") == "1":
        return False
    bwrap = shutil.which("bwrap") if sys.platform.startswith("linux") else None
    if not bwrap:
        return False
    out_real = os.path.realpath(out_dir)
    script_real = os.path.realpath(__file__)
    cmd = [
        bwrap,
        "--unshare-net",
        "--die-with-parent",
        "--ro-bind", "/", "/",
        "--dev", "/dev",
        "--proc", "/proc",
        "--tmpfs", "/tmp",
        "--bind", out_real, out_real,
        "--chdir", out_real,
        sys.executable, "-I", script_real, raw_arg,
    ]
    res = subprocess.run(cmd, env=_scrubbed_env(out_real), timeout=180)
    sys.exit(res.returncode)


def _validate_name(name: str) -> str:
    s = str(name or "")
    if not _SAFE_NAME_RE.match(s) or ".." in s:
        raise ValueError("invalid output name (must match ^[A-Za-z0-9._-]+$)")
    return s


def main():
    raw_arg = sys.argv[1]
    a = json.loads(raw_arg)
    _validate_name(a.get("name", ""))
    problems = check_scene(a["code"], a["scene"])
    if problems:
        print(json.dumps({"ok": False, "error": "scene not allowed:\n" + "\n".join(problems)}))
        return

    out_dir = os.path.realpath(a["out_dir"])
    _maybe_reexec_in_sandbox(raw_arg, out_dir)
    # Scrub in-process env and enforce rlimits even when bwrap is unavailable
    for k in list(os.environ.keys()):
        if _SENSITIVE_ENV_RE.search(k) and k != "ARCNAVE_MANIM_IN_SANDBOX":
            os.environ.pop(k, None)
    _apply_resource_limits()
    import ast
    import builtins
    import math
    import random
    import numpy as np
    import manim
    from manim import config

    os.chdir(a["out_dir"])
    config.media_dir = a["out_dir"]
    config.quality = a.get("quality") or "low_quality"
    config.disable_caching = True
    config.output_file = a["name"]
    # light, colourful look (owner 2026-11-05: the dark style read as "black and white"); Manim's own defaults are
    # white strokes for a black background, so the common shapes get a dark ink default instead
    ink = "#1d2724"
    config.background_color = "#f6f8fb"
    config.verbosity = "ERROR"
    config.progress_bar = "none"
    manim.Text.set_default(font=a.get("font") or "Nirmala UI", color=ink, font_size=34)
    manim.MarkupText.set_default(font=a.get("font") or "Nirmala UI", color=ink, font_size=34)
    for cls in ("Line", "DashedLine", "Arrow", "DoubleArrow", "Vector", "Dot", "Rectangle", "Square",
                "RoundedRectangle", "Polygon", "Triangle", "Arc", "Circle", "Ellipse", "Brace", "NumberLine"):
        if hasattr(manim, cls):
            try:
                getattr(manim, cls).set_default(color=ink)
            except Exception:
                pass
    # captions longer than the frame were cut at both edges in every run so far (2026-11-05 t12/t13 frames): any Text
    # wider than the frame is scaled down to fit, so a long Tamil line stays readable instead of losing its ends
    max_w = config.frame_width - 0.8
    for cls in (manim.Text, manim.MarkupText):
        orig = cls.__init__

        def fitted(self, *args, _orig=orig, **kw):
            _orig(self, *args, **kw)
            if self.width > max_w:
                self.scale_to_fit_width(max_w)
        cls.__init__ = fitted

    tree = ast.parse(a["code"])
    tree.body = [n for n in tree.body if not isinstance(n, (ast.Import, ast.ImportFrom))]
    ns = {k: getattr(manim, k) for k in dir(manim) if not k.startswith("_")}
    ns.update({"math": math, "random": random, "np": np, "numpy": np, "__name__": "scene"})
    ns.pop("config", None)
    ns["__builtins__"] = {k: getattr(builtins, k) for k in SAFE_BUILTINS if hasattr(builtins, k)}
    try:
        exec(compile(tree, "scene.py", "exec"), ns)
        sc = ns[a["scene"]]()
        sc.render()
        mp4 = str(sc.renderer.file_writer.movie_file_path)
    except Exception as e:
        tb = traceback.extract_tb(e.__traceback__)
        src = a["code"].splitlines()       # the scene is compiled from a string, so the traceback has no source text
        where = next((f"scene.py line {f.lineno}: {src[f.lineno - 1].strip() if 0 < f.lineno <= len(src) else ''}"
                      for f in reversed(tb) if f.filename == "scene.py"), "")
        print(json.dumps({"ok": False, "error": f"{type(e).__name__}: {e}\n{where}".strip()}))
        return
    import av
    from PIL import Image
    with av.open(mp4) as c:
        s = c.streams.video[0]
        dur = float(c.duration / 1e6) if c.duration else 0.0
        want = [dur * f for f in (0.15, 0.5, 0.85)]
        frames = []
        for fr in c.decode(s):
            t = float(fr.pts * s.time_base)
            if want and t >= want[0]:
                frames.append(fr.to_image())
                want.pop(0)
    strip = None
    if frames:
        w, h = frames[0].size
        strip = Image.new("RGB", (w, h * len(frames) + 6 * (len(frames) - 1)), "#888888")
        for i, im in enumerate(frames):
            strip.paste(im, (0, i * (h + 6)))
        strip_path = os.path.join(a["out_dir"], "frames.png")
        strip.save(strip_path)
    print(json.dumps({"ok": True, "mp4": mp4, "duration": round(dur, 1),
                      "frames": strip_path if strip else None, "n_frames": len(frames)}))


if __name__ == "__main__":
    try:
        main()
    except Exception as e:  # never die without a JSON line
        print(json.dumps({"ok": False, "error": f"renderer failed: {type(e).__name__}: {e}"}))
