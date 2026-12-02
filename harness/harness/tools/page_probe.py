"""Run by the check_page tool with the browser venv's python (Playwright lives there, not in the harness venv), outside
the bwrap sandbox, as Claude Code runs its browser outside its sandbox. Standalone: no harness imports.

argv[1]: JSON {"root", "rel", "allowed", "wait_ms", "shot", "width", "height", "actions", "shot_dir"}. Files under
root are served at http://page.local/ (Playwright route.fulfill); requests to an allowed host (or its subdomains) go
to the network; everything else is aborted and listed. Prints one JSON object: console, page_errors, blocked, failed,
title, controls, steps, shots.

2026-11-15 (eclipse page: only the first frame was checked, so a black totality frame went unseen): after the first
screenshot, optional actions run in order (Anthropic webapp-testing skill: interact with elements, screenshot
before and after; element discovery lists the page's buttons and inputs first)."""
import importlib.util
import json
import mimetypes
import sys
from pathlib import Path
from urllib.parse import unquote, urljoin, urlparse

from playwright.sync_api import sync_playwright

# the address policy shared with the sandbox proxy and web_fetch (harness/netguard.py, stdlib only, loaded by path)
_spec = importlib.util.spec_from_file_location("netguard", Path(__file__).resolve().parent.parent / "netguard.py")
netguard = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(netguard)

a = json.loads(sys.argv[1])
root = Path(a["root"]).resolve()
out = {"console": [], "page_errors": [], "blocked": [], "failed": [], "title": ""}
blocked_urls = set()


def allowed(host: str) -> bool:
    return "*" in a["allowed"] or any(host == d or host.endswith("." + d) for d in a["allowed"])


# three.js, kept on this machine (D:\arcnave\tools\vendor\three, the npm package three@0.170.0, MIT): a page that
# imports it from jsdelivr or unpkg gets the local copy, so a 3D page works with Web off (owner 2026-11-18 "three.js
# offline ah vendor pannu"). Any three@ version maps to the one kept; the page itself keeps its CDN address.
THREE = Path(__file__).resolve().parents[3] / "tools" / "vendor" / "three"
_THREE_PREFIX = {"cdn.jsdelivr.net": "/npm/three@", "unpkg.com": "/three@"}


def vendored(u):
    pre = _THREE_PREFIX.get(u.hostname or "")
    if not pre or not u.path.startswith(pre) or not THREE.is_dir():
        return None
    rest = u.path[len(pre):].split("/", 1)
    f = (THREE / unquote(rest[1] if len(rest) > 1 else "build/three.module.js")).resolve()
    return f if f.is_relative_to(THREE) and f.is_file() else None


def _url_allowed_external(url_str: str):
    if netguard.has_unsafe_url_authority(url_str):
        return False, "unsafe url authority"
    u = urlparse(url_str)
    if u.scheme not in ("http", "https") or not u.hostname:
        return False, "disallowed scheme"
    if not allowed(u.hostname):
        return False, "host not allowed"
    if netguard.any_private(u.hostname, u.port or (443 if u.scheme == "https" else 80)):
        return False, "local or private address"
    return True, ""


def route(r):
    req_url = r.request.url
    if netguard.has_unsafe_url_authority(req_url):
        blocked_urls.add(req_url)
        out["blocked"].append(req_url[:200] + " (unsafe url authority)")
        return r.abort()
    u = urlparse(req_url)
    v = vendored(u)
    if v:
        return r.fulfill(path=str(v), content_type="text/javascript" if v.suffix in (".js", ".mjs") else
                         mimetypes.guess_type(v.name)[0] or "application/octet-stream",
                         headers={"Access-Control-Allow-Origin": "*"})
    if u.hostname == "page.local":
        f = (root / unquote(u.path).lstrip("/")).resolve()
        if f.is_relative_to(root) and f.is_file():             # path-aware, not a string prefix (A3)
            return r.fulfill(path=str(f), content_type=mimetypes.guess_type(f.name)[0] or "application/octet-stream")
        return r.fulfill(status=404, body="not found")
    ok, reason = _url_allowed_external(req_url)
    if ok:
        # PY-02: validate every 3xx redirect hop instead of letting Chromium follow redirects unchecked
        cur_url = req_url
        try:
            for _ in range(5):
                resp = r.fetch(url=cur_url, max_redirects=0)
                if resp.status in (301, 302, 303, 307, 308):
                    loc = resp.headers.get("location") or resp.headers.get("Location") or ""
                    if not loc:
                        return r.fulfill(response=resp)
                    nxt = urljoin(cur_url, loc)
                    ok2, reason2 = _url_allowed_external(nxt)
                    if not ok2:
                        blocked_urls.add(nxt)
                        out["blocked"].append(f"{nxt[:200]} (redirect blocked: {reason2})")
                        return r.abort()
                    cur_url = nxt
                    continue
                return r.fulfill(response=resp)
            blocked_urls.add(cur_url)
            out["blocked"].append(cur_url[:200] + " (too many redirects)")
            return r.abort()
        except Exception:
            return r.abort()
    blocked_urls.add(req_url)
    suffix = f" ({reason})" if reason and reason != "host not allowed" else ""
    out["blocked"].append(req_url[:200] + suffix)
    return r.abort()


# element discovery (webapp-testing examples/element_discovery.py): the visible buttons and inputs, so the agent can
# name them in actions
CONTROLS_JS = """() => {
  const vis = e => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0; };
  const out = [];
  for (const e of document.querySelectorAll('button, input, select, textarea, [role=button], a[href]')) {
    if (!vis(e) || out.length >= 30) continue;
    const id = e.id ? '#' + e.id : '';
    const txt = (e.innerText || e.value || e.getAttribute('aria-label') || '').trim().slice(0, 40);
    const kind = e.tagName.toLowerCase() + (e.type && e.tagName === 'INPUT' ? '[type=' + e.type + ']' : '');
    let extra = '';
    if (e.type === 'range') extra = ' min=' + e.min + ' max=' + e.max + ' value=' + e.value;
    out.push(kind + (id ? ' ' + id : '') + (txt ? ' "' + txt + '"' : '') + extra);
  }
  return out;
}"""

SET_JS = """(el, v) => { el.value = v; el.dispatchEvent(new Event('input', {bubbles: true}));
  el.dispatchEvent(new Event('change', {bubbles: true})); return el.value; }"""

MAX_ACTIONS, MAX_SHOTS = 12, 4


def run_actions(pg, actions, shot_dir):
    """One step per object: {"click": sel} | {"fill": sel, "value": v} | {"press": key} | {"wait_ms": n} |
    {"shot": label}. A failed step is reported and the rest is skipped; a shot after it would show the wrong state."""
    out["steps"], out["shots"] = [], []
    done = []
    for i, st in enumerate(actions[:MAX_ACTIONS]):
        if not isinstance(st, dict):
            out["steps"].append(f"step {i + 1}: skipped, not an object"); break
        try:
            if "click" in st:
                pg.locator(str(st["click"])).first.click(timeout=5000)
                done.append(f"click {st['click']}")
            elif "fill" in st:
                loc = pg.locator(str(st["fill"])).first
                kind = (loc.get_attribute("type", timeout=5000) or "").lower()
                if kind in ("range", "color", "date", "time", "datetime-local", "month", "week"):
                    # a range slider cannot be typed into: set it and fire input/change, as a user's drag does
                    loc.evaluate(SET_JS, str(st.get("value", "")))
                else:
                    loc.fill(str(st.get("value", "")), timeout=5000)
                done.append(f"fill {st['fill']} = {st.get('value', '')}")
            elif "press" in st:
                pg.keyboard.press(str(st["press"]))
                done.append(f"press {st['press']}")
            elif "wait_ms" in st:
                ms = max(0, min(int(st["wait_ms"]), 20000))
                pg.wait_for_timeout(ms)
                done.append(f"wait {ms} ms")
            elif "shot" in st:
                if len(out["shots"]) >= MAX_SHOTS:
                    out["steps"].append(f"step {i + 1}: screenshot skipped (at most {MAX_SHOTS} extra)"); continue
                pg.wait_for_timeout(300)                       # let the frame after the last step paint
                f = shot_dir / f"shot{len(out['shots']) + 1}.png"
                pg.screenshot(path=str(f))
                out["shots"].append({"label": str(st["shot"])[:80] or f"after step {i}", "path": str(f),
                                     "after": "; ".join(done) or "no steps"})
                continue
            else:
                out["steps"].append(f"step {i + 1}: skipped, unknown step {list(st)[:3]}"); break
            out["steps"].append(f"step {i + 1}: ok, {done[-1]}")
        except Exception as e:
            out["steps"].append(f"step {i + 1}: FAILED {json.dumps(st)[:120]}: {str(e).splitlines()[0][:200]}")
            break
    if len(actions) > MAX_ACTIONS:
        out["steps"].append(f"only the first {MAX_ACTIONS} steps ran")


def on_console(m):
    if m.type in ("error", "warning"):
        line = f"{m.type}: {m.text}"[:2000]
        if line not in out["console"]:
            out["console"].append(line)


with sync_playwright() as p:
    # WebGL without a GPU: Chromium's software renderer (SwiftShader)
    # 2026-11-18: the laptop's GPU through ANGLE/Direct3D 11 (Chromium's default WebGL path on Windows): a heavy three.js
    # page took 41 s per check on SwiftShader (software) and 12 s here, same picture (campfire.html; the campfire run
    # spent ~9 min in 8 checks). SwiftShader stays as the fallback when the GPU path does not start.
    try:
        b = p.chromium.launch(args=["--use-angle=d3d11", "--enable-gpu", "--ignore-gpu-blocklist"])
    except Exception:
        b = p.chromium.launch(args=["--enable-unsafe-swiftshader", "--use-angle=swiftshader"])
    ctx = b.new_context(
        viewport={"width": a.get("width", 1280), "height": a.get("height", 800)},
        service_workers="block",
    )
    # PY-02: enforce routing at BrowserContext level, block WebSockets, and close any window.open() popups
    ctx.route("**/*", route)
    if hasattr(ctx, "route_web_socket"):
        ctx.route_web_socket("**/*", lambda ws: ws.close())
    pg = ctx.new_page()
    ctx.on("page", lambda popup: popup.close() if popup is not pg else None)
    pg.on("console", on_console)
    pg.on("pageerror", lambda e: out["page_errors"].append(str(e)[:2000]))
    pg.on("requestfailed", lambda q: None if q.url in blocked_urls else out["failed"].append(f"{q.url[:200]} ({q.failure})"))
    try:
        pg.goto("http://page.local/" + a["rel"], wait_until="load", timeout=30000)
    except Exception as e:
        out["page_errors"].append(f"page did not load: {e}"[:500])
    pg.wait_for_timeout(a["wait_ms"])
    out["title"] = pg.title()
    pg.screenshot(path=a["shot"])
    try:
        out["controls"] = pg.evaluate(CONTROLS_JS)
    except Exception:
        out["controls"] = []
    run_actions(pg, a.get("actions") or [], Path(a.get("shot_dir") or Path(a["shot"]).parent))
    b.close()
print(json.dumps(out))
