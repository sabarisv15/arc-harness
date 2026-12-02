"""Regression tests for bridge, model-adapter, and Python helper/skill audit fixes."""

from __future__ import annotations

import asyncio
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import time
import types
import unittest
from pathlib import Path
from unittest import mock

REPO = Path(__file__).resolve().parents[2]


def _install_httpx_stub_if_missing() -> None:
    """Allow importing bridge/harness_bridge.py in minimal Python envs without httpx installed."""
    if "httpx" in sys.modules:
        return
    try:
        import httpx  # noqa: F401
        return
    except ImportError:
        pass

    stub = types.ModuleType("httpx")

    class HTTPError(Exception):
        pass

    class ConnectError(HTTPError):
        pass

    class RemoteProtocolError(HTTPError):
        pass

    class ReadError(HTTPError):
        pass

    class Timeout:
        def __init__(self, *args, **kwargs):
            pass

    class _DummyAsyncClient:
        def __init__(self, *args, **kwargs):
            pass

        async def __aenter__(self):
            return self

        async def __aexit__(self, *exc):
            return False

        async def get(self, *args, **kwargs):
            raise ConnectError("stubbed offline harness")

        async def post(self, *args, **kwargs):
            raise ConnectError("stubbed offline harness")

        async def request(self, *args, **kwargs):
            raise ConnectError("stubbed offline harness")

    stub.HTTPError = HTTPError
    stub.ConnectError = ConnectError
    stub.RemoteProtocolError = RemoteProtocolError
    stub.ReadError = ReadError
    stub.Timeout = Timeout
    stub.AsyncClient = _DummyAsyncClient
    stub.create_ssl_context = lambda: None
    sys.modules["httpx"] = stub


def _load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, str(path))
    assert spec and spec.loader
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


class TestBridgeAuditFixes(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        _install_httpx_stub_if_missing()
        cls.tmpdir = tempfile.TemporaryDirectory()
        web_dir = Path(cls.tmpdir.name) / "web"
        web_dir.mkdir(parents=True, exist_ok=True)
        os.environ["BRIDGE_DATA"] = str(Path(cls.tmpdir.name) / "bridge-data")
        os.environ["ARCNAVE_DATA_DIR"] = str(Path(cls.tmpdir.name) / "harness-data")
        os.environ["BRIDGE_WEB"] = str(web_dir)
        os.environ["BRIDGE_SAFETY_PATH"] = str(REPO / "safety")
        os.environ["BRIDGE_USER"] = "owner"
        os.environ["BRIDGE_PASSWORD"] = "test-strong-pass-1234"
        cls.bridge = _load_module("harness_bridge_under_test", REPO / "bridge" / "harness_bridge.py")

    @classmethod
    def tearDownClass(cls) -> None:
        cls.tmpdir.cleanup()

    def test_sec4_folder_of_restricts_to_allowed_roots(self) -> None:
        b = self.bridge
        # Arbitrary host paths must be rejected
        self.assertIsNone(b.folder_of({"folder": "/etc"}))
        self.assertIsNone(b.folder_of({"folder": "/"}))
        with tempfile.TemporaryDirectory() as outside:
            self.assertIsNone(b.folder_of({"folder": outside}))
            # Registering a root allows it and its subdirectories
            b.register_allowed_root(outside)
            sub = Path(outside) / "project_a"
            sub.mkdir()
            self.assertEqual(b.folder_of({"folder": str(sub)}), os.path.realpath(str(sub)))
            # Sensitive subdirectory inside an allowed root is still blocked
            ssh_dir = Path(outside) / ".ssh"
            ssh_dir.mkdir()
            self.assertIsNone(b.folder_of({"folder": str(ssh_dir)}))
            # Symlink escaping outside allowed root is blocked
            escape_link = Path(outside) / "escape"
            escape_link.symlink_to("/etc")
            self.assertIsNone(b.folder_of({"folder": str(escape_link)}))

    def test_br01_valid_seg_blocks_path_traversal(self) -> None:
        b = self.bridge
        self.assertTrue(b._valid_seg("my-skill_1.0"))
        self.assertFalse(b._valid_seg("../admin"))
        self.assertFalse(b._valid_seg("foo/bar"))
        self.assertFalse(b._valid_seg("foo..bar"))
        self.assertFalse(b._valid_seg("foo:bar", allow_colon=False))
        self.assertTrue(b._valid_seg("plugin:p:s", allow_colon=True))

    def test_br02_and_m10_host_validation_and_allowed_hosts(self) -> None:
        b = self.bridge
        self.assertTrue(b.host_is_loopback("127.0.0.1:8766"))
        self.assertTrue(b.host_is_loopback("localhost"))
        self.assertTrue(b.host_is_loopback("[::1]:8766"))
        # Bypass payloads must fail
        self.assertFalse(b.host_is_loopback("[::1]evil.com"))
        self.assertFalse(b.host_is_loopback("[localhost]attacker.com"))
        self.assertFalse(b.host_is_loopback("evil.com:8766"))
        self.assertFalse(b.host_is_loopback(""))
        self.assertFalse(b.host_is_loopback("localhost:99999"))
        # ARCNAVE_ALLOWED_HOSTS support
        b.ALLOWED_HOSTS.add("app.example.com")
        try:
            self.assertTrue(b.host_is_allowed("app.example.com"))
            self.assertTrue(b.host_is_allowed("app.example.com:443"))
            self.assertFalse(b.host_is_allowed("evil.example.com"))
        finally:
            b.ALLOWED_HOSTS.discard("app.example.com")

    def test_m09_password_hashing_and_session_ttl(self) -> None:
        b = self.bridge
        # PBKDF2
        h_pbkdf2 = b.hash_password("S3cur3P@ss!", scheme="pbkdf2_sha256", iterations=5000)
        self.assertTrue(b.verify_password("S3cur3P@ss!", h_pbkdf2))
        self.assertFalse(b.verify_password("wrong", h_pbkdf2))
        # scrypt
        h_scrypt = b.hash_password("S3cur3P@ss!", scheme="scrypt")
        self.assertTrue(b.verify_password("S3cur3P@ss!", h_scrypt))
        self.assertFalse(b.verify_password("wrong", h_scrypt))
        # Plaintext backward compat
        self.assertTrue(b.verify_password("devpass", "devpass"))
        self.assertFalse(b.verify_password("wrong", "devpass"))

        # Runtime session TTL expiry (BR-18 / M-09)
        tok = "expired-session-token-test"
        th = b.hashlib.sha256(tok.encode()).hexdigest()
        b.SESSIONS[th] = {"csrf": "abc", "created": time.time() - (b.SESSION_DAYS + 1) * 86400}
        fake_req = types.SimpleNamespace(cookies={"arc_session": tok})
        self.assertIsNone(b.session_of(fake_req))
        self.assertNotIn(th, b.SESSIONS)

    def test_m12_livez_and_readyz_and_security_headers(self) -> None:
        b = self.bridge
        live = asyncio.run(b.livez())
        self.assertTrue(live["ok"])
        ready = asyncio.run(b.readyz())
        self.assertEqual(ready.status_code, 503)

        # Verify middleware security headers & Host rejection directly
        async def _call_mw(path: str, host: str, proto: str = "http"):
            scope = {
                "type": "http",
                "method": "GET",
                "scheme": proto,
                "path": path,
                "query_string": b"",
                "headers": [
                    (b"host", host.encode()),
                    (b"x-forwarded-proto", proto.encode()),
                ],
                "client": ("127.0.0.1", 12345),
            }
            req = b.Request(scope)
            async def _next(_r):
                return b.JSONResponse({"ok": True})
            return await b.auth_mw(req, _next)

        res_bad = asyncio.run(_call_mw("/livez", "[::1]evil.com"))
        self.assertEqual(res_bad.status_code, 403)

        res_ok = asyncio.run(_call_mw("/livez", "127.0.0.1:8766", proto="https"))
        self.assertEqual(res_ok.status_code, 200)
        self.assertEqual(res_ok.headers.get("x-content-type-options"), "nosniff")
        self.assertEqual(res_ok.headers.get("x-frame-options"), "DENY")
        self.assertEqual(res_ok.headers.get("referrer-policy"), "no-referrer")
        self.assertIn("max-age=", res_ok.headers.get("strict-transport-security", ""))

    def test_br06_br16_atomic_json_incognito_and_corrupt_quarantine(self) -> None:
        b = self.bridge
        # Incognito threads never persisted
        t = b.new_thread()
        t["incognito"] = True
        p = b.tpath(t["id"])
        p.unlink(missing_ok=True)
        b.save(t)
        self.assertFalse(p.exists())

        # Corrupt JSON quarantine
        corrupt = Path(self.tmpdir.name) / "bad.json"
        corrupt.write_text("{corrupt", encoding="utf-8")
        self.assertEqual(b.load_json_safe(corrupt, {"fallback": True}), {"fallback": True})
        self.assertFalse(corrupt.exists())
        self.assertTrue(any(Path(self.tmpdir.name).glob("bad.json.corrupt.*")))

    def test_sec26_share_page_hardening(self) -> None:
        b = self.bridge
        self.assertIn('nonce="__ARC_NONCE__"', b.SHARE_PAGE)
        self.assertIn("template,svg,style,meta,base,form", b.SHARE_PAGE)
        self.assertIn("marked.use", b.SHARE_PAGE)


class TestPythonHelpersAndAdapterAuditFixes(unittest.TestCase):
    def test_py01_manim_guard_blocks_frame_and_dunder_escapes(self) -> None:
        mg = _load_module("manim_guard_under_test", REPO / "harness" / "harness" / "tools" / "manim_guard.py")
        escapes = [
            "from manim import Scene\nclass Demo(Scene):\n    def construct(self):\n        g = (x for x in [1])\n        _ = g.gi_frame.f_back.f_globals\n",
            "from manim import Scene\nclass Demo(Scene):\n    def construct(self):\n        _ = ().__class__.__bases__[0].__subclasses__()\n",
            "from manim import Scene\nclass Demo(Scene):\n    def construct(self):\n        _ = int.__mro__\n",
            "from manim import Scene\nclass Demo(Scene):\n    def construct(self):\n        _ = __builtins__\n",
            "from manim import Scene\nclass Demo(Scene):\n    def construct(self):\n        _ = '{0.__class__}'.format(1)\n",
            "from manim import Scene\nclass Demo(Scene):\n    def construct(self):\n        yield 1\n",
        ]
        for code in escapes:
            errs = mg.check_scene(code, "Demo")
            self.assertTrue(errs, f"manim_guard failed to block:\n{code}")

        safe_scene = (
            "from manim import Scene, Circle, Create\n"
            "class Demo(Scene):\n"
            "    def construct(self):\n"
            "        self.play(Create(Circle()))\n"
        )
        self.assertEqual(mg.check_scene(safe_scene, "Demo"), [])

    def test_py03_netguard_dns_rebinding_ipv6_and_url_authority(self) -> None:
        ng = _load_module("netguard_under_test", REPO / "harness" / "harness" / "netguard.py")
        # Mixed public + loopback DNS must be flagged as local (any, not all)
        with mock.patch.object(ng, "resolve_ips", return_value=["93.184.216.34", "127.0.0.1"]):
            self.assertIsNotNone(ng.only_local("rebind.example.com"))
        # IPv6 metadata, ULA, link-local, CGNAT
        self.assertTrue(ng.private_or_local("fd00:ec2::254"))
        self.assertTrue(ng.private_or_local("fd20:ce::254"))
        self.assertTrue(ng.private_or_local("fc00::1"))
        self.assertTrue(ng.private_or_local("fe80::1"))
        self.assertTrue(ng.private_or_local("100.64.0.1"))
        # Backslash / userinfo authority bypass
        self.assertTrue(ng.has_unsafe_url_authority("https://127.0.0.1\\@example.com/"))
        self.assertTrue(ng.has_unsafe_url_authority("https://user:pass@example.com/"))
        self.assertFalse(ng.has_unsafe_url_authority("https://example.com/path"))

    def test_py06_picture_stop_hook(self) -> None:
        hook = _load_module("picture_stop_hook_under_test", REPO / "harness" / "scripts" / "picture_stop_hook.py")
        self.assertIsNone(hook._WIDGET_FENCE.search("Here is inline ```widget:html``` in prose."))
        self.assertIsNotNone(hook._WIDGET_FENCE.search("Intro\n```widget:html\n<div>hi</div>\n```\n"))
        self.assertTrue(hook._promises_picture("Here is a diagram of the circuit below."))
        self.assertFalse(hook._promises_picture("The diagram was great.\n\n" + ("x " * 120) + "See below."))

    def test_pkg01_soffice_uses_private_dir_not_fixed_tmp_path(self) -> None:
        soff = _load_module("soffice_under_test", REPO / "harness" / "skills" / "docx" / "scripts" / "office" / "soffice.py")
        src = (REPO / "harness" / "skills" / "docx" / "scripts" / "office" / "soffice.py").read_text(encoding="utf-8")
        self.assertNotIn("/tmp/lo_socket_shim.so", src)
        self.assertTrue(hasattr(soff, "_private_shim_dir"))
        self.assertTrue(hasattr(soff, "_is_safe_owned_file"))

    def test_ad01_and_sec16_model_adapter(self) -> None:
        ad = _load_module("model_adapter_under_test", REPO / "tools" / "model-adapter" / "adapter.py")
        # SEC-16 Host validation
        self.assertTrue(ad.is_loopback_host("127.0.0.1:47900"))
        self.assertTrue(ad.is_loopback_host("[::1]:47900"))
        self.assertFalse(ad.is_loopback_host("[::1]evil.com"))
        self.assertFalse(ad.is_loopback_host("evil.com"))

        # AD-01 BoundedLRU eviction & conversation isolation
        lru = ad.BoundedLRU(maxsize=2, ttl_s=60)
        lru.set(("c1", "m", "t1"), "sig1")
        lru.set(("c2", "m", "t1"), "sig2")
        self.assertEqual(lru.get(("c1", "m", "t1")), "sig1")
        lru.set(("c3", "m", "t1"), "sig3")
        self.assertIsNone(lru.get(("c2", "m", "t1")))

        k1 = ad.conversation_key({"messages": [{"role": "user", "content": "chat A"}]}, {})
        k2 = ad.conversation_key({"messages": [{"role": "user", "content": "chat B"}]}, {})
        self.assertNotEqual(k1, k2)

        # AD-01 list-typed user.content in sarvam_body() must not raise TypeError
        body = ad.sarvam_body({
            "model": "sarvam-105b",
            "messages": [{"role": "user", "content": [{"type": "text", "text": "hello"}]}],
        })
        self.assertIn("hello", body["messages"][-1]["content"])

    def test_sec17_owner_bridge_fails_closed_without_strong_password(self) -> None:
        script = REPO / "apps" / "android" / "owner-bridge.sh"
        env = {k: v for k, v in os.environ.items() if k not in ("BRIDGE_PASSWORD", "BRIDGE_USER")}
        r1 = subprocess.run(["bash", str(script)], env=env, capture_output=True, text=True)
        self.assertNotEqual(r1.returncode, 0)
        self.assertIn("BRIDGE_PASSWORD", r1.stderr)

        env["BRIDGE_PASSWORD"] = "arcnave-test"
        r2 = subprocess.run(["bash", str(script)], env=env, capture_output=True, text=True)
        self.assertNotEqual(r2.returncode, 0)


if __name__ == "__main__":
    unittest.main()
