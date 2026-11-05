"""web_fetch fixes 2026-11-05 (owner: "arcnave la web fetch work aagala"), reproduced against live sites:
Wikipedia answered 403 without a contact URL in the User-Agent (Wikimedia User-Agent policy), and nic.in sites failed
TLS verification under httpx's own bundle (fixed with the OS trust store, truststore, as pip does)."""
import ssl

from harness.tools import web


def test_user_agent_has_contact_url():
    assert "+https://" in web.USER_AGENT and web.USER_AGENT.startswith("ArcNave-User/")


def test_tls_uses_os_trust_store_when_available():
    v = web._tls_verify()
    try:
        import truststore  # noqa: F401
    except ImportError:
        assert v is True
    else:
        assert isinstance(v, ssl.SSLContext)


def test_blocked_status_gets_a_hint(monkeypatch):
    import asyncio

    async def fake(url):
        return url, "", "text/html", 403, b"no", False
    monkeypatch.setattr(web, "_download", fake)
    async def ok(host):
        return ""
    monkeypatch.setattr(web, "_resolves_private", ok)
    web._CACHE.clear()
    final, text, err, cached = asyncio.run(web._page("https://example.org/x"))
    assert "HTTP 403" in err and "another source" in err
