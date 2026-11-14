"""check_page — open a web page the agent made in a real headless browser and report what happened.

Claude Code checks pages in a browser and reads the console before saying they work; a model without one counted
braces and reported "all shaders compile" for a page whose shaders did not (2026-10-28, GLSL `lerp`). Chromium runs
through Playwright from its own venv (settings.browser.python), outside the bwrap sandbox, as Claude Code's browser
runs outside its sandbox. The page may load only the allowlisted CDNs (settings.browser.allowed_domains); every other
request is blocked and listed, and so is any request to a loopback, link-local (cloud metadata) or private
address even when allowed_domains is "*" (netguard.py, same rule as the sandbox proxy). The screenshot goes to the vision model, so the agent sees what the user would see.
With ingest.scan_route "image" (the agent sees images itself) the screenshot is also attached to the agent's own
context (tools/docs.py attach_image), as Claude sees its browser screenshots; the short description stays as text."""
from __future__ import annotations

import asyncio
import json
import re
import tempfile
from pathlib import Path

from ..config import settings
from .base import tool, ToolContext, existing_path
from .docs import ask_vlm, attach_image

PROBE = Path(__file__).with_name("page_probe.py")
# Picture mode: a file named *.widget.html holds a ```widget:html fragment; it is opened inside the same picture kit the
# app wraps it in (widget_kit_head.html, exported from web/js/widgetkit.js by scripts/export_widget_kit.mjs), so the
# check sees what the student will see. Source: Claude Code verifies UI work with a screenshot before saying it works.
KIT_HEAD = Path(__file__).with_name("widget_kit_head.html")
PICTURE_LOOK = ("This is an explainer picture for a school student. Also check and report: is any label written on top of "
                "another object or far from the thing it names (say which label and what it sits on); is anything cut "
                "off at an edge; do the subtitle and the number cards match the drawing. ")
LOOK = ("This is a screenshot of a web page rendered in a browser. Describe exactly what is visible: text, controls, "
        "images, 3D or canvas content. Say plainly if the main content area is empty, black or blank. ")


@tool("check_page", "Open an HTML page from /work in a real headless browser (Chromium, WebGL works) and report the "
      "console errors and warnings, uncaught errors, failed or blocked requests, and what the screen shows. Use it "
      "after you write or change a web page, and before you say the page works; a page that throws an error often "
      "shows only a blank or black screen. External scripts and fonts load only when Web is on. It does not read "
      "PDFs or images; use view_pages for those. A file named *.widget.html is opened as a ```widget:html picture, "
      "inside the app's picture kit (window.Arcnave, styled controls), and also checked for misplaced labels.",
      {"type": "object", "properties": {
          "path": {"type": "string", "description": "the .html file under /work"},
          "question": {"type": "string", "description": "optional: what to look for on the screenshot", "default": ""},
          "wait_ms": {"type": "integer", "description": "time to let scripts run after load (ms)", "default": 4000}},
       "required": ["path"]}, read_only=True, available=lambda: bool(settings().browser.python))
async def check_page(ctx: ToolContext, path: str, question: str = "", wait_ms: int = 4000) -> str:
    cfg = settings().browser
    # 2026-11-13 (GAIA run, 2 tasks): a web address was given as the path and the error said "not found ... (this
    # folder does not exist)". Say what the tool is for and which tool reads a web page (Anthropic, Writing tools
    # for agents, ENG2-01-30: an error response states a specific, actionable fix).
    if re.match(r"^\s*https?://", str(path or ""), re.I):
        return ("[error] check_page opens an .html file you made under /work, not a web address. To read a web page, "
                "use web_fetch with that URL.")
    p, note = existing_path(ctx, path)
    if p is None:
        return note
    if p.suffix.lower() not in (".html", ".htm"):
        return "[error] check_page opens .html files; use read or view_pages for other files"
    wait_ms = max(500, min(int(wait_ms or 4000), 20000))
    if not (p.name.lower().endswith(".widget.html") and KIT_HEAD.exists()):
        return await _check(ctx, cfg, _served_root(ctx, p), p, path, note, question, wait_ms)
    # the wrapped picture goes to a temporary folder, never next to the user's file: check_page is read-only, and a
    # preview file there replaced and then deleted a user file of the same name. The fragment is shown in the chat
    # without its folder, so serving it alone is what the student gets.
    with tempfile.TemporaryDirectory() as td:
        wrapped = Path(td).resolve() / p.name
        wrapped.write_text(KIT_HEAD.read_text(encoding="utf-8") + p.read_text(encoding="utf-8", errors="replace"),
                           encoding="utf-8")
        return await _check(ctx, cfg, wrapped.parent, wrapped, path, note, PICTURE_LOOK + (question or ""), wait_ms)


def _served_root(ctx: ToolContext, p: Path) -> Path:
    """The folder the browser may load the page's files from: /work, or, for a page outside it (the desktop keeps the
    scratch folder and the skill copies outside the user's folder), that folder, else the page's own folder."""
    cands = [ctx.sandbox.host_path("/work"), getattr(ctx.sandbox, "scratch", None)]
    try:
        cands.append(ctx.sandbox.skills_root())
    except Exception:
        pass
    for c in cands:
        if c is None:
            continue
        for r in (Path(c), Path(c).resolve()):
            if p.is_relative_to(r):
                return r
    return p.parent


async def _check(ctx, cfg, root, p, path, note, question, wait_ms) -> str:
    with tempfile.TemporaryDirectory() as td:
        shot = Path(td) / "page.png"
        # Web off for this message (chat UI toggle): the page gets its own /work files only
        allowed = [] if ctx.extra.get("web") is False else cfg.allowed_domains
        args = {"root": str(root), "rel": p.relative_to(root).as_posix(), "allowed": allowed,
                "wait_ms": wait_ms, "shot": str(shot)}
        try:
            proc = await asyncio.create_subprocess_exec(cfg.python, str(PROBE), json.dumps(args),
                                                        stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE)
            out, err = await asyncio.wait_for(proc.communicate(), cfg.timeout_s)
        except asyncio.TimeoutError:
            proc.kill()
            return f"[error] the browser did not finish within {cfg.timeout_s}s"
        except OSError as e:
            return f"[error] browser unavailable: {e}"
        try:
            r = json.loads(out.decode("utf-8", "replace").strip().splitlines()[-1])
        except Exception:
            return "[error] browser failed: " + err.decode("utf-8", "replace")[-800:]
        look = await ask_vlm(ctx, [shot.read_bytes()], LOOK + (question or ""), "image/png") if shot.exists() else "(no screenshot)"
        shot_tokens = 0
        if settings().ingest.scan_route == "image" and shot.exists():
            shot_tokens = attach_image(ctx, shot.read_bytes(), "image/png",
                                       f"Screenshot of {path} in headless Chromium, {wait_ms} ms after load")
    lines = [f"{note}[check_page] {path} in headless Chromium, {wait_ms} ms after load. Title: {r['title']!r}"]
    for key, label in (("console", "Console errors and warnings"), ("page_errors", "Uncaught errors"),
                       ("failed", "Failed requests"), ("blocked", "Blocked requests (not on the allowlist)")):
        items = r.get(key) or []
        lines.append(f"{label} ({len(items)}):" + ("".join(f"\n- {x}" for x in items[:30]) if items else " none"))
    if shot_tokens:
        lines.append(f"The screenshot is attached after this result (~{shot_tokens} tokens): look at it yourself; the "
                     "description below is a second model's.")
    lines.append("What the screen shows:\n" + look.strip())
    return "\n".join(lines)
