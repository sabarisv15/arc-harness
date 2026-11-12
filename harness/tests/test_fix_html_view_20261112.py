"""2026-11-12: an agent-made .html file is shown as a page in the file panel (Claude artifacts: Preview / Code), from
the bridge's sandboxed view route; with the composer's Web on it may load libraries from the CDNs Claude artifacts allow.
Run: python -m unittest -v tests.test_fix_html_view_20261112"""
import unittest
from pathlib import Path

from tests import test_harness as th          # noqa: F401  (sets the test environment)
from tests.test_fix_service_20261110 import BRIDGE

ROOT = Path(__file__).resolve().parents[2]


@unittest.skipUnless(BRIDGE is not None, "the bridge (bridge/harness_bridge.py with its safety package) is not here")
class HtmlView(unittest.TestCase):
    def setUp(self):
        from starlette.testclient import TestClient
        b = BRIDGE
        self.t = b.new_thread()
        ws = b.workspace(self.t["id"])
        ws.mkdir(parents=True, exist_ok=True)
        (ws / "page.html").write_text("<!doctype html><title>x</title><p>hi</p>", encoding="utf-8")
        (ws / "notes.txt").write_text("plain", encoding="utf-8")
        self.c = TestClient(b.app)
        self.c.post("/api/auth/login", json={"login": b.LOGIN, "password": b.PASSWORD})

    def url(self, kind, name):
        return f"/api/threads/{self.t['id']}/{kind}/{name}"

    def test_page_is_served_as_html_in_a_sandbox_with_no_network(self):
        r = self.c.get(self.url("view", "page.html"))
        self.assertEqual(r.status_code, 200, r.text)
        self.assertTrue(r.headers["content-type"].startswith("text/html"))
        csp = r.headers["content-security-policy"]
        self.assertTrue(csp.startswith("sandbox allow-scripts;"))          # opaque origin, even in its own tab
        self.assertNotIn("allow-same-origin", csp)
        self.assertIn("default-src 'none'", csp)
        self.assertNotIn("connect-src", csp)                                # falls back to 'none'
        self.assertNotIn("https://", csp)                                   # Web off: nothing from outside
        self.assertEqual(r.headers["x-content-type-options"], "nosniff")

    def test_web_on_allows_only_claudes_cdn_list(self):
        csp = self.c.get(self.url("view", "page.html") + "?web=1").headers["content-security-policy"]
        script = next(d for d in csp.split(";") if d.strip().startswith("script-src"))
        for host in ("https://cdnjs.cloudflare.com", "https://cdn.jsdelivr.net/npm/", "https://unpkg.com",
                     "https://cdn.tailwindcss.com", "https://code.jquery.com"):
            self.assertIn(host, script)
        self.assertIn("https://fonts.googleapis.com", next(d for d in csp.split(";") if "style-src" in d))
        self.assertIn("https://fonts.gstatic.com", next(d for d in csp.split(";") if "font-src" in d))
        self.assertNotIn("connect-src", csp)
        self.assertTrue(csp.startswith("sandbox allow-scripts;"))

    def test_only_html_inside_the_workspace(self):
        self.assertEqual(self.c.get(self.url("view", "notes.txt")).status_code, 404)
        self.assertEqual(self.c.get(self.url("view", "..%2F..%2Fsecret.html")).status_code, 404)
        self.assertEqual(self.c.get(self.url("view", "missing.html")).status_code, 404)

    def test_the_files_route_still_never_runs_html_on_the_app_origin(self):
        r = self.c.get(self.url("files", "page.html"))
        self.assertTrue(r.headers["content-type"].startswith("text/plain"))

    def test_needs_sign_in(self):
        from starlette.testclient import TestClient
        self.assertEqual(TestClient(BRIDGE.app).get(self.url("view", "page.html")).status_code, 401)


class PanelSource(unittest.TestCase):
    def test_panel_shows_the_page_as_a_sandboxed_srcdoc(self):
        # the desktop app lets a sandboxed frame load only its srcdoc (apps/desktop/main.cjs will-frame-navigate)
        s = (ROOT / "apps/web/harness/js/panel.js").read_text(encoding="utf-8")
        self.assertIn("fr.setAttribute('sandbox', 'allow-scripts')", s)
        self.assertIn("fr.srcdoc = pageSrcdoc(html, web)", s)
        self.assertNotIn("fr.src = viewUrl", s)
        self.assertIn("url.replace('/files/', '/view/')", s)                # "open in a new tab" -> view route
        self.assertIn("this.webOn() ? '?web=1' : ''", s)
        main = (ROOT / "apps/desktop/main.cjs").read_text(encoding="utf-8")
        self.assertIn("if (u === 'about:srcdoc' || u === 'about:blank') return;", main)

    def test_page_csp_matches_the_bridge_and_blocks_connections(self):
        import re
        js = (ROOT / "apps/web/js/sandbox.js").read_text(encoding="utf-8")
        cdn = re.search(r"PAGE_CDN = \[([^\]]*)\]", js).group(1)
        hosts = re.findall(r"'([^']+)'", cdn)
        self.assertEqual(" ".join(hosts), BRIDGE.VIEW_CDN if BRIDGE else " ".join(hosts))
        body = js[js.index("export function pageCsp"):js.index("export function pageSrcdoc")]
        self.assertIn("default-src 'none'", body)
        self.assertNotIn("connect-src", body)
        self.assertIn("webrtc 'block'", body)
        self.assertIn("<!doctype", js[js.index("export function pageSrcdoc"):])
        m = (ROOT / "apps/web/harness/js/main.js").read_text(encoding="utf-8")
        self.assertIn("webOn: () => !!(ui.composer && ui.composer.web)", m)


if __name__ == "__main__":
    unittest.main()
