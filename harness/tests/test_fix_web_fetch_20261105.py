"""web_fetch fixes 2026-11-05 (owner: "arcnave la web fetch work aagala"), reproduced against live sites:
Wikipedia answered 403 without a contact URL in the User-Agent (Wikimedia User-Agent policy), and nic.in sites failed
TLS verification under httpx's own bundle (fixed with the OS trust store, truststore, as pip does).
2026-11-07: rewritten as unittest cases (the bare pytest functions were never collected), and the fix itself restored
(commit 0c13d85 had reverted it; audit F39)."""
import asyncio
import ssl
import unittest
from unittest import mock

from tests import test_harness as th          # noqa: F401  (sets the test environment)
from harness.tools import web


class WebFetchLiveSiteFixes(unittest.TestCase):
    def test_user_agent_has_contact_url(self):
        self.assertIn("+https://", web.USER_AGENT)
        self.assertTrue(web.USER_AGENT.startswith("ArcNave-User/"))

    def test_tls_uses_os_trust_store_when_available(self):
        v = web._tls_verify()
        try:
            import truststore  # noqa: F401
        except ImportError:
            self.assertIs(v, True)
        else:
            self.assertIsInstance(v, ssl.SSLContext)

    def test_blocked_status_gets_a_hint(self):
        async def fake(url):
            return url, "", "text/html", 403, b"no", False

        async def ok(host):
            return ""
        with mock.patch.object(web, "_download", fake), mock.patch.object(web, "_resolves_private", ok):
            web._CACHE.clear()
            final, text, err, cached = asyncio.run(web._page("https://example.org/x"))
        self.assertIn("HTTP 403", err)
        self.assertIn("another source", err)


if __name__ == "__main__":
    unittest.main()
