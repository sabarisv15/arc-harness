"""Run by the picture job (tools/picture.py) with the browser venv's python (Playwright lives there). Standalone: no
harness imports. Opens a ```widget:html picture inside the app's picture kit (widget_kit_head.html, the same kit the
app wraps it in) with every request blocked, plays the step player through, and lists what a student would see go
wrong. Source: Claude Code verifies UI work in a browser before saying it works ("give Claude a way to verify its
work"); the checks are the faults found in real first drafts on 2026-11-07 (a needle rotated out of the frame, no
fence, ids the script names but the drawing lacks).

argv[1]: JSON {"head": kit head path, "body": picture fragment path}. Prints one JSON object:
{"problems": [...], "total_s": float, "scenes": int}."""
import json
import re
import sys
from pathlib import Path

from playwright.sync_api import sync_playwright

a = json.loads(sys.argv[1])
head = Path(a["head"]).read_text(encoding="utf-8")
body = Path(a["body"]).read_text(encoding="utf-8", errors="replace")
problems = []


def add(msg):
    if msg not in problems and len(problems) < 25:
        problems.append(msg)


# ids the script names, in getElementById('x') and '#x' selectors. A quoted part followed by + is only the start of
# an id built at run time ('#d' + i -> #d3), not an element (2026-11-07: the Bernoulli picture had #d1..#d8 and was
# rejected for "#d"; the fix rounds went to a problem that did not exist).
script = "\n".join(re.findall(r"<script[^>]*>(.*?)</script>", body, re.S | re.I))
named = set(re.findall(r"getElementById\(\s*['\"]([\w-]+)['\"](?!\s*\+)", script))
named |= set(re.findall(r"['\"]#([A-Za-z_][\w-]*)['\"](?!\s*\+)", script))

MEASURE = """() => {
  const svg = document.querySelector('svg'); if (!svg) return null;
  const vb = svg.viewBox && svg.viewBox.baseVal && svg.viewBox.baseVal.width ? svg.viewBox.baseVal : null;
  const sr = svg.getBoundingClientRect(); if (!vb || !sr.width) return {noViewBox: true};
  const k = vb.width / sr.width;
  const seen = el => { for (let e = el; e && e !== svg; e = e.parentElement) {
      const cs = getComputedStyle(e); if (cs.display === 'none' || cs.visibility === 'hidden' || +cs.opacity < 0.05) return false; }
    return true; };
  const out = [];
  svg.querySelectorAll('[id], text').forEach(e => {
    if (e.closest('defs') || e.closest('clipPath') || e.closest('mask') || e.tagName === 'linearGradient' ||
        e.tagName === 'radialGradient' || e.tagName === 'stop' || e.tagName === 'marker') return;
    const r = e.getBoundingClientRect(); if (!r.width && !r.height) return;
    out.push({id: e.id || '', tag: e.tagName, text: e.tagName === 'text' ? (e.textContent || '').trim().slice(0, 40) : '',
      x0: (r.left - sr.left) * k, y0: (r.top - sr.top) * k, x1: (r.right - sr.left) * k, y1: (r.bottom - sr.top) * k,
      seen: seen(e)});
  });
  const n = document.querySelector('.ak-n');
  return {w: vb.width, h: vb.height, parts: out, step: n ? n.textContent : ''};
}"""

with sync_playwright() as p:
    b = p.chromium.launch()
    # PY-02: enforce context-level offline isolation, block service workers, WebSockets, and popups
    ctx = b.new_context(viewport={"width": 760, "height": 900}, offline=True, service_workers="block")
    ctx.route("**/*", lambda r: r.abort())
    if hasattr(ctx, "route_web_socket"):
        ctx.route_web_socket("**/*", lambda ws: ws.close())
    pg = ctx.new_page()
    ctx.on("page", lambda popup: popup.close() if popup is not pg else None)
    pg.on("pageerror", lambda e: add(f"script error: {str(e)[:300]}"))
    pg.on("console", lambda m: add(f"script error: {m.text[:300]}") if m.type == "error" else None)
    pg.set_content(head + body, wait_until="load")
    pg.wait_for_timeout(300)
    if not pg.evaluate("() => !!document.querySelector('svg')"):
        add("no <svg> drawing in the block")
    for i in sorted(named):
        if not pg.evaluate("(i) => !!document.getElementById(i)", i):
            add(f"the script uses #{i}, but no element has that id (the whole picture stops)")
    has_film = pg.evaluate("() => !!(window.Arcnave && Arcnave.film && Arcnave.film.seek)")
    total, scenes = 0.0, 0
    if not has_film:
        add("no step player: Arcnave.film(...) was not called, or no scene has an at(p) function")
    else:
        pg.evaluate("() => { Arcnave.film.pause(); Arcnave.film.seek(1e9); }")
        tm = pg.evaluate("() => (document.querySelector('.ak-time') || {}).textContent || ''")
        m = re.search(r"/\s*(\d+):(\d+)", tm)
        total = int(m.group(1)) * 60 + int(m.group(2)) if m else 0
        scenes = pg.evaluate("() => document.querySelectorAll('.ak-seg').length")
    # A part may start outside and slide in (a parked object). It is a fault when a visible part leaves the frame after
    # it was inside (the needle that turned about the corner), or is never inside at all (drawn but never seen).
    times = [total * i / 30 for i in range(31)] if has_film and total else [None]
    inside, left, cut = {}, {}, {}
    for t in times:
        if t is not None:
            pg.evaluate("(t) => Arcnave.film.seek(t)", t)
        m = pg.evaluate(MEASURE)
        if not m:
            break
        if m.get("noViewBox"):
            add("the <svg> has no viewBox (it cannot scale to the chat width)")
            break
        step = f" at step {m['step']}" if m.get("step") else ""
        W, H = m["w"], m["h"]
        for k, q in enumerate(m["parts"]):
            if not q["seen"]:
                continue
            name = f"#{q['id']}" if q["id"] else (f"label \"{q['text']}\"" if q["text"] else f"{q['tag']} {k}")
            out = q["x1"] < 0 or q["y1"] < 0 or q["x0"] > W or q["y0"] > H
            if not out:
                inside[name] = True
            elif inside.get(name) and name not in left:
                left[name] = step
            if q["tag"] == "text" and not out and name not in cut and (
                    q["x0"] < -6 or q["y0"] < -6 or q["x1"] > W + 6 or q["y1"] > H + 6):
                cut[name] = step
            inside.setdefault(name, False)
    # 2026-11-29 (owner's "AI Pathi Ena?" picture, t_c79af51ad9): arrows scaled past the right edge passed with no
    # problem, because only labels were checked for being cut off. A shape may slide in during its step, so shapes are
    # checked where the step has settled: at the end of each step, the same 6-unit margin as labels. Only shapes the
    # script moved out count: a road, wave or coverage circle drawn past the edge on purpose (inside nothing in the
    # drawing without its script) is not a fault (a sweep of 40 past pictures flagged 7 such designs otherwise).
    drawn_inside = set()
    # PY-04: use java_script_enabled=False + offline=True context instead of fragile <script> regex stripping
    ctx2 = b.new_context(
        viewport={"width": 760, "height": 900},
        offline=True,
        service_workers="block",
        java_script_enabled=False,
    )
    ctx2.route("**/*", lambda r: r.abort())
    pg2 = ctx2.new_page()
    pg2.set_content(head + body, wait_until="load")
    m0 = pg2.evaluate(MEASURE)
    if m0 and not m0.get("noViewBox"):
        for q in m0["parts"]:
            if q["id"] and q["x0"] >= -6 and q["y0"] >= -6 and q["x1"] <= m0["w"] + 6 and q["y1"] <= m0["h"] + 6:
                drawn_inside.add(f"#{q['id']}")
    ctx2.close()
    ends = []
    if has_film and total:
        durs = pg.evaluate("() => [...document.querySelectorAll('.ak-seg')].map(d => parseFloat(d.style.flexGrow) || 0)")
        acc = 0.0
        for d in durs:
            acc += d
            ends.append(acc - 0.02)
    for t in ends:
        pg.evaluate("(t) => Arcnave.film.seek(t)", t)
        m = pg.evaluate(MEASURE)
        if not m or m.get("noViewBox"):
            break
        step = f" at the end of step {m['step']}" if m.get("step") else ""
        W, H = m["w"], m["h"]
        for q in m["parts"]:
            if not q["seen"] or q["tag"] == "text" or not q["id"] or q["tag"] in ("svg", "rect") and q["x0"] <= 0 and q["y0"] <= 0 and q["x1"] >= W and q["y1"] >= H:
                continue
            name = f"#{q['id']}"
            if name in drawn_inside and name not in cut and name not in left and (q["x0"] < -6 or q["y0"] < -6 or q["x1"] > W + 6 or q["y1"] > H + 6):
                cut[name] = step
    for name, step in left.items():
        add(f"{name} leaves the picture{step} (it moved out of the frame or turned about the wrong point)")
    for name, seen_in in inside.items():
        if not seen_in:
            add(f"{name} is never inside the picture (drawn outside the frame, or moved there by the script)")
    for name, step in cut.items():
        add(f"{name} is cut off at the edge{step}")
    b.close()
print(json.dumps({"problems": problems, "total_s": total, "scenes": scenes}))
