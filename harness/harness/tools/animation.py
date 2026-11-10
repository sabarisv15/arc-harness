"""render_animation — render one Manim Community scene to a short mp4 that the chat shows under the answer.

Manim (the engine behind 3Blue1Brown-style explainer videos, docs.manim.community) runs in its own venv outside the
sandbox, like check_page's browser (settings.manim.python). The scene is model-written Python that runs on the user's
laptop, so it is a locked tool, not the shell: the code is checked (manim_guard: an import / name allowlist before
exec, as RestrictedPython does), runs in a fresh temp folder with reduced builtins and a time limit, and only the
finished mp4 is copied into /work. Like check_page, three frames go back to the model (and to the vision model) so
it looks at the result once before answering: Claude Code checks UI work with a screenshot.
"""
from __future__ import annotations

import asyncio
import json
import re
import shutil
import tempfile
from pathlib import Path

from ..config import settings
from .base import tool, ToolContext
from .docs import ask_vlm, attach_image
from .manim_guard import check_scene

RUNNER = Path(__file__).with_name("manim_run.py")
LOOK = ("These are three frames (at about 15 %, 50 % and 85 % of the video) from a short explainer animation for a "
        "school student. Describe what each frame shows, read every piece of text exactly as written, and report: "
        "any text cut off at an edge or overlapping a shape or other text; anything drawn outside the frame; blank or "
        "near-empty frames. ")


async def reap_process(proc, wait_s: float = 10.0) -> None:
    """Kill a child process that is still running and wait until it has ended (at most wait_s). Nothing to do for
    None or a process that has already ended."""
    if proc is None or proc.returncode is not None:
        return
    try:
        proc.kill()
    except ProcessLookupError:
        return
    try:
        await asyncio.wait_for(proc.wait(), wait_s)
    except (asyncio.TimeoutError, OSError):
        pass


@tool("render_animation", "Render one short Manim animation (Manim Community, `from manim import *`) to an mp4 video "
      "that the chat shows under your answer. Write one Scene subclass with construct(self); use Text for all words "
      "and formulas (LaTeX, Tex and MathTex are not installed; Tamil text works). Only manim, math, random and numpy "
      "may be imported; no files, no network. The background is dark (#14191f) and Text is light by default; use bright colours (BLUE, YELLOW, GREEN, RED, ORANGE, TEAL). Returns the video "
      "length and three frames to check; fix and render again if something is wrong.",
      {"type": "object", "properties": {
          "code": {"type": "string", "description": "the complete Python source of the scene"},
          "scene": {"type": "string", "description": "the Scene class name to render"},
          "name": {"type": "string", "description": "file name for the video, a few words in snake_case, e.g. "
                                                    "bus_brake_inertia"}},
       "required": ["code", "scene", "name"]}, read_only=False, available=lambda: bool(settings().manim.python))
async def render_animation(ctx: ToolContext, code: str, scene: str, name: str = "animation") -> str:
    cfg = settings().manim
    name = re.sub(r"[^a-z0-9_-]+", "_", (name or "animation").lower()).strip("_")[:40] or "animation"
    problems = check_scene(code or "", scene or "")
    if problems:
        return "[error] scene not allowed, nothing rendered:\n- " + "\n- ".join(problems)
    work = ctx.sandbox.host_path("/work")
    # ignore_cleanup_errors: a file a killed renderer (or its ffmpeg child) still holds must not turn the tool result,
    # or a Stop (CancelledError), into a PermissionError from the folder's removal (Windows)
    with tempfile.TemporaryDirectory(prefix="arcnave_manim_", ignore_cleanup_errors=True) as td:
        args = {"code": code, "scene": scene, "name": name, "out_dir": td, "font": cfg.font, "quality": cfg.quality}
        proc = None
        try:
            proc = await asyncio.create_subprocess_exec(cfg.python, "-I", str(RUNNER), json.dumps(args), cwd=td,
                                                        stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE)
            out, err = await asyncio.wait_for(proc.communicate(), cfg.timeout_s)
        except asyncio.TimeoutError:
            return (f"[error] the render did not finish within {cfg.timeout_s}s; make the scene shorter or simpler "
                    "(fewer objects, about 10 s of animation)")
        except OSError as e:
            return f"[error] manim unavailable: {e}"
        finally:
            # on a timeout or a Stop the renderer still runs with this folder as its working folder: end it and wait
            # for it before the folder is removed
            await reap_process(proc)
        try:
            r = json.loads(out.decode("utf-8", "replace").strip().splitlines()[-1])
        except Exception:
            return "[error] render failed: " + err.decode("utf-8", "replace")[-800:]
        if not r.get("ok"):
            return "[error] render failed, nothing saved:\n" + str(r.get("error", ""))[:1500]
        dest = Path(work) / f"{name}.mp4"
        shutil.copyfile(r["mp4"], dest)
        size_kb = dest.stat().st_size // 1024
        look, shot_tokens = "(no frames)", 0
        if r.get("frames") and Path(r["frames"]).exists():
            data = Path(r["frames"]).read_bytes()
            look = await ask_vlm(ctx, [data], LOOK, "image/png")
            if settings().ingest.scan_route == "image":
                shot_tokens = attach_image(ctx, data, "image/png", f"Three frames of {name}.mp4 (15 %, 50 %, 85 %)")
    ctx.extra.setdefault("files_touched", set()).add(f"/work/{name}.mp4")
    lines = [f"[render_animation] saved /work/{name}.mp4 ({r.get('duration')} s, {size_kb} KB). The chat shows it under "
             "your answer by itself; do not paste the code or a link in the answer."]
    if shot_tokens:
        lines.append(f"Three frames are attached after this result (~{shot_tokens} tokens): look at them yourself; the "
                     "description below is a second model's.")
    lines.append("What the frames show:\n" + look.strip())
    return "\n".join(lines)
