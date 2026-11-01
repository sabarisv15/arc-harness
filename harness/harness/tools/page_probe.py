"""Run by the check_page tool with the browser venv's python (Playwright lives there, not in the harness venv), outside
the bwrap sandbox, as Claude Code runs its browser outside its sandbox. Standalone: no harness imports.

argv[1]: JSON {"root", "rel", "allowed", "wait_ms", "shot", "width", "height"}. Files under root are served at
http://page.local/ (Playwright route.fulfill); requests to an allowed host (or its subdomains) go to the network;
everything else is aborted and listed. Prints one JSON object: console, page_errors, blocked, failed, title."""
import importlib.util
import json
import mimetypes
import sys
from pathlib import Path
from urllib.parse import unquote, urlparse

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


def route(r):
    u = urlparse(r.request.url)
    if u.hostname == "page.local":
        f = (root / unquote(u.path).lstrip("/")).resolve()
        if f.is_relative_to(root) and f.is_file():             # path-aware, not a string prefix (A3)
            return r.fulfill(path=str(f), content_type=mimetypes.guess_type(f.name)[0] or "application/octet-stream")
        return r.fulfill(status=404, body="not found")
    if u.scheme in ("http", "https") and allowed(u.hostname or ""):
        # allowed_domains "*" means public sites, not this machine: loopback (vLLM, the harness API), link-local
        # (169.254.169.254 cloud metadata) and private addresses are refused, redirects included (TOOLS-23-17, TOOLS-24-10)
        if u.hostname and netguard.any_private(u.hostname, u.port or (443 if u.scheme == "https" else 80)):
            blocked_urls.add(r.request.url)
            out["blocked"].append(r.request.url[:200] + " (local or private address)")
            return r.abort()
        return r.continue_()
    blocked_urls.add(r.request.url)
    out["blocked"].append(r.request.url[:200])
    return r.abort()


def on_console(m):
    if m.type in ("error", "warning"):
        line = f"{m.type}: {m.text}"[:2000]
        if line not in out["console"]:
            out["console"].append(line)


with sync_playwright() as p:
    # WebGL without a GPU: Chromium's software renderer (SwiftShader)
    b = p.chromium.launch(args=["--enable-unsafe-swiftshader", "--use-angle=swiftshader"])
    pg = b.new_page(viewport={"width": a.get("width", 1280), "height": a.get("height", 800)})
    pg.route("**/*", route)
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
    b.close()
print(json.dumps(out))
