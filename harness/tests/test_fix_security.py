"""Security fixes A1-A4 (and the UTF-16 read): path containment, symlinks, git hooks, sandbox network, BOM decoding.
Run: python -m pytest -q tests/test_fix_security.py   (bwrap-only checks skip on Windows)"""
from __future__ import annotations

import asyncio
import os
import shutil
import socket
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
os.environ.setdefault("ARCNAVE_DATA_DIR", tempfile.mkdtemp(prefix="arcnave_sec_"))

from harness import netguard, netproxy                      # noqa: E402
from harness.config import settings                         # noqa: E402
from harness.netproxy import AllowlistProxy                 # noqa: E402
from harness.sandbox import Sandbox                         # noqa: E402
from harness.tools import ToolContext                       # noqa: E402
from harness.tools import fs                                # noqa: E402
from harness.workspace import Workspace                     # noqa: E402


def run(coro):
    return asyncio.run(coro)


def _fake_proxy(folder: str = "/tmp/np"):
    p = mock.Mock()
    p.folder = Path(folder)
    return p


def _ctx(workdir: str) -> ToolContext:
    sb = Sandbox(workdir, backend="unsafe")
    return ToolContext(sb, sb.workdir, "sess-sec")


def _symlink(link: Path, target: Path) -> bool:
    try:
        os.symlink(target, link)
        return True
    except (OSError, NotImplementedError):          # Windows without the privilege
        return False


class TestA3PathPrefix(unittest.TestCase):
    def test_sibling_with_same_prefix_is_refused(self):
        base = Path(tempfile.mkdtemp()).resolve()
        (base / "a").mkdir()
        (base / "a2").mkdir()
        (base / "a2" / "x").write_text("secret")
        sb = Sandbox(str(base / "a"), backend="unsafe")
        with self.assertRaises(PermissionError):
            sb.host_path("/work/../a2/x")
        with self.assertRaises(PermissionError):
            sb.host_path("../a2/x")
        with self.assertRaises(PermissionError):
            sb.host_path("/workfoo/x")                     # not /work/...
        self.assertEqual(sb.host_path("/work/sub/y"), base / "a" / "sub" / "y")
        self.assertEqual(sb.host_path("/work"), base / "a")

    def test_spill_sibling_is_refused(self):
        sb = Sandbox(tempfile.mkdtemp(), backend="unsafe")
        spill = Path(settings().paths.data_dir) / "spill"
        spill2 = Path(settings().paths.data_dir) / "spill2"
        spill.mkdir(parents=True, exist_ok=True)
        spill2.mkdir(parents=True, exist_ok=True)
        with self.assertRaises(PermissionError):
            sb.host_path("/spill/../spill2/x")
        self.assertTrue(str(sb.host_path("/spill/s1/1-bash.txt")).startswith(str(spill.resolve())))

    def test_page_probe_uses_is_relative_to(self):
        src = (ROOT / "harness" / "tools" / "page_probe.py").read_text(encoding="utf-8")
        self.assertIn("is_relative_to(root)", src)
        self.assertNotIn("startswith(str(root))", src)


class TestA4Symlinks(unittest.TestCase):
    def setUp(self):
        base = Path(tempfile.mkdtemp()).resolve()
        self.ws = base / "ws"
        self.ws.mkdir()
        self.outside = base / "outside.txt"
        self.outside.write_text("HOSTSECRET line\n")
        (self.ws / "inside.txt").write_text("HOSTSECRET inside\n")
        if not _symlink(self.ws / "link.txt", self.outside):
            self.skipTest("cannot create symlinks here")
        self.ctx = _ctx(str(self.ws))

    def test_grep_skips_symlink_to_outside_and_says_so(self):
        out = run(fs.grep(self.ctx, "HOSTSECRET", "/work", output_mode="content"))
        self.assertIn("/work/inside.txt:1:", out)
        self.assertNotIn("link.txt", out)
        self.assertNotIn("HOSTSECRET line", out)
        self.assertIn("[skipped 1 file: outside the folders a search may read (the workspace, /spill and the skill files)]", out)

    def test_grep_of_a_symlink_itself_is_refused(self):
        with self.assertRaises(PermissionError):                     # host_path resolves the link and refuses it
            run(fs.grep(self.ctx, "HOSTSECRET", "/work/link.txt"))

    def test_glob_skips_symlink_to_outside(self):
        out = run(fs.glob_(self.ctx, "*.txt"))
        self.assertIn("/work/inside.txt", out)
        self.assertNotIn("link.txt", out)
        self.assertIn("[skipped 1 path: outside the folders a search may read (the workspace, /spill and the skill files)]", out)


class TestA4SymlinksSimulated(unittest.TestCase):
    """Same checks where symlinks cannot be made (Windows): Path.resolve answers as it would for a link to a host file."""

    def test_grep_and_glob_skip_a_file_that_resolves_outside(self):
        base = Path(tempfile.mkdtemp()).resolve()
        ws = base / "ws"
        ws.mkdir()
        outside = base / "outside.txt"
        outside.write_text("HOSTSECRET line\n")
        (ws / "inside.txt").write_text("HOSTSECRET inside\n")
        (ws / "link.txt").write_text("HOSTSECRET line\n")           # stands in for a symlink to outside.txt
        ctx = _ctx(str(ws))
        real = Path.resolve

        def fake(self, *a, **k):
            return outside if self.name == "link.txt" else real(self, *a, **k)
        with mock.patch.object(Path, "resolve", fake):
            out = run(fs.grep(ctx, "HOSTSECRET", "/work", output_mode="content"))
            self.assertIn("/work/inside.txt:1:", out)
            self.assertNotIn("link.txt", out)
            self.assertIn("[skipped 1 file: outside the folders a search may read (the workspace, /spill and the skill files)]", out)
            with self.assertRaises(PermissionError):                 # a single file is refused by host_path
                run(fs.grep(ctx, "HOSTSECRET", "/work/link.txt"))
            g = run(fs.glob_(ctx, "*.txt"))
            self.assertIn("/work/inside.txt", g)
            self.assertNotIn("/work/link.txt", g)
            self.assertIn("[skipped 1 path: outside the folders a search may read (the workspace, /spill and the skill files)]", g)
        self.assertNotIn("skipped", run(fs.grep(ctx, "HOSTSECRET", "/work")))      # no symlink: nothing skipped


class TestA2GitProtection(unittest.TestCase):
    def test_bwrap_argv_has_ro_binds_for_hooks_and_config(self):
        wd = Path(tempfile.mkdtemp()).resolve()
        (wd / ".git" / "hooks").mkdir(parents=True)
        (wd / ".git" / "config").write_text("[core]\n")
        with mock.patch.object(netproxy, "proxy", return_value=None):
            argv = Sandbox(str(wd), backend="bwrap")._bwrap_cmd("true", {"PATH": "/usr/bin"})
        for rel in (".git/hooks", ".git/config"):
            i = [k for k in range(len(argv) - 2) if argv[k] == "--ro-bind" and argv[k + 2] == f"/work/{rel}"]
            self.assertEqual(len(i), 1, argv)
            self.assertEqual(argv[i[0] + 1], str(wd / rel))
            self.assertGreater(i[0], argv.index("--bind"))          # on top of the /work bind

    def test_no_ro_bind_when_there_is_no_git_dir(self):
        with mock.patch.object(netproxy, "proxy", return_value=None):
            argv = Sandbox(tempfile.mkdtemp(), backend="bwrap")._bwrap_cmd("true", {"PATH": "/usr/bin"})
        self.assertFalse([a for a in argv if a.startswith("/work/.git")])

    def test_write_and_edit_under_dot_git_are_refused(self):
        wd = Path(tempfile.mkdtemp()).resolve()
        (wd / ".git" / "hooks").mkdir(parents=True)
        (wd / ".git" / "hooks" / "pre-commit").write_text("#!/bin/sh\n")
        ctx = _ctx(str(wd))
        for path in ("/work/.git/hooks/x", "/work/.git/config", ".git/hooks/y", "/work/./.git/hooks/z"):
            out = run(fs.write(ctx, path, "touch /tmp/pwned\n"))
            self.assertIn("protected path", out, path)
            self.assertIn("/work/.git", out)
        self.assertFalse((wd / ".git" / "hooks" / "x").exists())
        out = run(fs.edit(ctx, "/work/.git/hooks/pre-commit", "sh", "bash"))
        self.assertIn("protected path", out)
        self.assertEqual((wd / ".git" / "hooks" / "pre-commit").read_text(), "#!/bin/sh\n")
        self.assertTrue(run(fs.write(ctx, "/work/ok.txt", "hi")).startswith("created"))     # ordinary files still work

    @unittest.skipUnless(shutil.which("git"), "git not installed")
    def test_host_git_does_not_run_a_planted_hook(self):
        base = Path(tempfile.mkdtemp()).resolve()
        with mock.patch.object(settings().paths, "workspaces_dir", str(base)):
            ws = Workspace("u", "w")
        hook = ws.path / ".git" / "hooks" / "pre-commit"
        marker = ws.path.parent / "hook_ran"
        hook.write_bytes(f"#!/bin/sh\necho ran > '{marker.as_posix()}'\n".encode())
        hook.chmod(hook.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
        # control: plain git runs this hook here, so the assertion below means something
        (ws.path / "c.txt").write_text("c")
        subprocess.run(["git", "add", "-A"], cwd=ws.path, capture_output=True)
        subprocess.run(["git", "commit", "-qm", "control"], cwd=ws.path, capture_output=True)
        if not marker.exists():
            self.skipTest("git on this machine does not run the planted hook (control)")
        marker.unlink()
        (ws.path / "d.txt").write_text("d")
        ws.commit("through Workspace")
        ws.checkpoint("s1")
        self.assertFalse(marker.exists(), "the planted hook ran on the host")
        self.assertIn("through Workspace", ws.log())

    def test_workspace_git_calls_carry_the_safety_flags(self):
        from harness import workspace
        self.assertEqual(workspace.GIT_SAFE, ["-c", "core.hooksPath=/dev/null", "-c", "core.fsmonitor=false"])


class TestA1Network(unittest.TestCase):
    def _argv(self, network, proxy):
        with mock.patch.object(netproxy, "proxy", return_value=proxy) as m:
            sb = Sandbox(tempfile.mkdtemp(), backend="bwrap", network=network)
            return sb._bwrap_cmd("true", {"PATH": "/usr/bin"}), m

    def test_unshare_net_with_web_on_and_proxy_mounted(self):
        px = _fake_proxy("/data/netproxy-web")
        argv, m = self._argv(True, px)
        self.assertIn("--unshare-net", argv)
        i = argv.index("--ro-bind", argv.index("--unshare-net"))
        self.assertEqual(argv[i + 1:i + 3], [str(px.folder), netproxy.SANDBOX_DIR])
        m.assert_called_with(web=True)

    def test_unshare_net_with_web_off_and_no_proxy(self):
        argv, m = self._argv(False, None)
        self.assertIn("--unshare-net", argv)
        self.assertNotIn(netproxy.SANDBOX_DIR, argv)
        m.assert_called_with(web=False)

    def test_proxy_env_is_set_when_web_on_and_not_when_off(self):
        for network, proxy, expect in ((True, _fake_proxy(), True), (False, None, False)):
            with mock.patch.object(netproxy, "proxy", return_value=proxy):
                sb = Sandbox(tempfile.mkdtemp(), backend="bwrap", network=network)
                sb.ok = True
                argv, _, _ = sb._prepare("curl https://pypi.org")
            self.assertEqual("HTTPS_PROXY" in argv and "HTTP_PROXY" in argv, expect)
            self.assertEqual("fwd.py" in argv[-1], expect)
            if expect:
                self.assertIn(f"http://127.0.0.1:{netproxy.PORT}", argv)

    def test_web_domains_default_and_proxy_choice(self):
        c = settings().sandbox
        self.assertEqual(c.web_domains, ["*"])
        saved = (c.proxy_domains, c.web_domains, netproxy._proxy, netproxy._web_proxy)
        try:
            c.proxy_domains, c.web_domains, netproxy._proxy, netproxy._web_proxy = [], [], None, None
            self.assertIsNone(netproxy.proxy(web=False))          # Web off, no list: no network at all
            self.assertIsNone(netproxy.proxy(web=True))
            sentinel = AllowlistProxy(Path(tempfile.mkdtemp()), ["*"])
            netproxy._web_proxy = sentinel
            c.web_domains = ["*"]
            self.assertIs(netproxy.proxy(web=True), sentinel)
            self.assertIsNone(netproxy.proxy(web=False))
        finally:
            c.proxy_domains, c.web_domains, netproxy._proxy, netproxy._web_proxy = saved

    def test_ui_config_web_on_through_the_proxy(self):
        from harness.config import load_settings
        s = load_settings(str(ROOT / "config.ui.yaml"))
        self.assertEqual((s.sandbox.network, s.sandbox.web_domains, s.sandbox.proxy_domains), (True, ["*"], []))

    def test_netguard_kinds(self):
        for ip in ("127.0.0.1", "127.8.9.1", "::1", "169.254.169.254", "169.254.170.2", "fe80::1", "0.0.0.0", "::",
                   "::ffff:127.0.0.1", "fd20:ce::254"):
            self.assertTrue(netguard.local_kind(ip), ip)
        with mock.patch.object(netguard, "is_own_address", return_value=False):
            for ip in ("8.8.8.8", "1.1.1.1", "93.184.216.34", "10.1.2.3", "192.168.1.5", "2606:4700::1111"):
                self.assertEqual(netguard.local_kind(ip), "", ip)
            self.assertEqual(netguard.local_kind("not-an-ip"), "")
            # the strict rule of web_fetch / check_page also covers private ranges
            for ip in ("10.1.2.3", "192.168.1.5", "172.16.0.9"):
                self.assertTrue(netguard.private_or_local(ip), ip)
            self.assertFalse(netguard.private_or_local("93.184.216.34"))

    def test_machine_own_address(self):
        with mock.patch.object(netguard, "is_own_address", return_value=True):
            self.assertEqual(netguard.local_kind("10.128.0.2"), "this machine's own")
        with mock.patch.object(netguard, "_default_gateways", return_value={"172.17.0.1"}):
            self.assertTrue(netguard.is_own_address(netguard.parse_ip("172.17.0.1")))

    def test_web_fetch_uses_the_same_helper(self):
        from harness.tools import web
        with mock.patch.object(netguard, "is_own_address", return_value=False):
            self.assertTrue(web._blocked_ip("169.254.169.254"))
            self.assertTrue(web._blocked_ip("10.0.0.1"))
            self.assertFalse(web._blocked_ip("93.184.216.34"))


class TestA1Proxy(unittest.TestCase):
    """AllowlistProxy.resolve_target with getaddrinfo mocked (no sockets: runs on Windows too)."""

    def _px(self, domains=("*",)):
        return AllowlistProxy(Path(tempfile.mkdtemp()), list(domains))

    @staticmethod
    def _gai(table):
        def fake(host, port, *a, **k):
            if host not in table:
                raise socket.gaierror("no such host")
            return [(socket.AF_INET6 if ":" in ip else socket.AF_INET, socket.SOCK_STREAM, 6, "", (ip, port))
                    for ip in table[host]]
        return fake

    def resolve(self, px, host, table=None, port=443):
        with mock.patch("socket.getaddrinfo", self._gai(table or {})), \
                mock.patch.object(netguard, "is_own_address", return_value=False):
            return run(px.resolve_target(host, port))

    def test_loopback_and_metadata_literals_are_refused_under_wildcard(self):
        px = self._px()
        for host in ("127.0.0.1", "169.254.169.254", "[::1]", "0.0.0.0", "[fe80::1]"):
            ip, why = self.resolve(px, host)
            self.assertEqual(ip, "", host)
            self.assertIn("address", why)
        self.assertIn("link-local", self.resolve(px, "169.254.169.254")[1])

    def test_name_resolving_only_to_local_addresses_is_refused(self):
        px = self._px()
        table = {"metadata.google.internal": ["169.254.169.254"], "rebind.evil.com": ["127.0.0.1"],
                 "both.evil.com": ["127.0.0.1", "169.254.169.254"], "localhost": ["127.0.0.1", "::1"]}
        for host in table:
            ip, why = self.resolve(px, host, table)
            self.assertEqual(ip, "", host)
            self.assertIn("resolves to a", why)

    def test_public_address_is_allowed_and_pinned(self):
        px = self._px()
        self.assertEqual(self.resolve(px, "93.184.216.34"), ("93.184.216.34", ""))
        self.assertEqual(self.resolve(px, "pypi.org", {"pypi.org": ["151.101.0.223"]}), ("151.101.0.223", ""))
        # a mixed answer connects to the public address, never the local one
        self.assertEqual(self.resolve(px, "mixed.example", {"mixed.example": ["127.0.0.1", "93.184.216.34"]}),
                         ("93.184.216.34", ""))

    def test_private_ranges_still_connect(self):
        px = self._px()
        self.assertEqual(self.resolve(px, "10.1.2.3"), ("10.1.2.3", ""))          # CC2-22-80
        self.assertEqual(self.resolve(px, "intra.example", {"intra.example": ["192.168.4.4"]}), ("192.168.4.4", ""))

    def test_machine_own_address_is_refused(self):
        px = self._px()
        with mock.patch("socket.getaddrinfo", self._gai({"vm.example": ["10.128.0.2"]})), \
                mock.patch.object(netguard, "is_own_address", side_effect=lambda a: str(a) == "10.128.0.2"):
            self.assertEqual(run(px.resolve_target("vm.example", 443))[0], "")
            self.assertEqual(run(px.resolve_target("10.128.0.2", 443))[0], "")
            self.assertEqual(run(px.resolve_target("10.128.0.3", 443))[0], "10.128.0.3")

    def test_explicit_entry_overrides(self):
        px = self._px(["127.0.0.1", "pypi.org"])
        self.assertEqual(self.resolve(px, "127.0.0.1"), ("127.0.0.1", ""))
        self.assertEqual(self.resolve(px, "169.254.169.254")[0], "")

    def test_unresolvable_name(self):
        ip, why = self.resolve(self._px(), "nope.invalid")
        self.assertEqual(ip, "")
        self.assertIn("cannot resolve", why)

    @unittest.skipUnless(sys.platform.startswith("linux"), "Unix sockets")
    def test_handle_answers_403_naming_the_address(self):
        px = self._px()
        px.start()
        for req in (b"CONNECT 169.254.169.254:80 HTTP/1.1\r\n\r\n", b"GET http://127.0.0.1/v1/models HTTP/1.1\r\n\r\n"):
            s = socket.socket(socket.AF_UNIX)
            s.connect(str(px.sock))
            s.sendall(req)
            data = s.recv(400)
            s.close()
            self.assertTrue(data.startswith(b"HTTP/1.1 403"), data)
            self.assertIn(b"address", data)
        self.assertEqual(px.log, ["deny 169.254.169.254:80", "deny 127.0.0.1:80"])


class TestA1ProxyHandler(unittest.TestCase):
    """AllowlistProxy._handle over a TCP stream (the Unix socket only carries the same bytes): refuses local targets and,
    for an allowed one, connects to the address that passed the check, not to the name."""

    def _talk(self, px, req: bytes, upstream_port: int = 0) -> bytes:
        async def go():
            srv = await asyncio.start_server(px._handle, "127.0.0.1", 0)
            port = srv.sockets[0].getsockname()[1]
            r, w = await asyncio.open_connection("127.0.0.1", port)
            w.write(req)
            await w.drain()
            data = await asyncio.wait_for(r.read(500), 10)
            w.close()
            srv.close()
            return data
        return run(go())

    def test_local_targets_get_403(self):
        px = AllowlistProxy(Path(tempfile.mkdtemp()), ["*"])
        with mock.patch.object(netguard, "is_own_address", return_value=False):
            for req in (b"CONNECT 169.254.169.254:80 HTTP/1.1\r\n\r\n", b"CONNECT 127.0.0.1:80 HTTP/1.1\r\n\r\n",
                        b"GET http://127.0.0.1/v1/models HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n"):
                data = self._talk(px, req)
                self.assertTrue(data.startswith(b"HTTP/1.1 403"), data)
                self.assertIn(b"address", data)
        self.assertEqual(px.log, ["deny 169.254.169.254:80", "deny 127.0.0.1:80", "deny 127.0.0.1:80"])

    def test_allowed_host_is_reached_by_the_checked_address(self):
        async def stub(r, w):
            await r.readuntil(b"\r\n\r\n")
            w.write(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi")
            await w.drain()
            w.close()

        async def go():
            up = await asyncio.start_server(stub, "127.0.0.1", 0)
            up_port = up.sockets[0].getsockname()[1]
            px = AllowlistProxy(Path(tempfile.mkdtemp()), ["pypi.org"])
            seen = []
            real = asyncio.open_connection

            async def oc(host, port, *a, **k):               # the stub stands in for the public address
                seen.append((host, port))
                return await real("127.0.0.1", up_port)

            async def target(host, port):
                return "151.101.0.223", ""
            srv = await asyncio.start_server(px._handle, "127.0.0.1", 0)
            port = srv.sockets[0].getsockname()[1]
            with mock.patch.object(px, "resolve_target", target), mock.patch("asyncio.open_connection", oc):
                r, w = await real("127.0.0.1", port)
                w.write(b"GET http://pypi.org/simple/ HTTP/1.1\r\nHost: pypi.org\r\n\r\n")
                await w.drain()
                data = await asyncio.wait_for(r.read(500), 10)
                w.close()
            srv.close()
            up.close()
            return data, seen
        data, seen = run(go())
        self.assertTrue(data.startswith(b"HTTP/1.1 200"), data)
        self.assertEqual(seen, [("151.101.0.223", 80)])


class TestA1PageProbe(unittest.TestCase):
    def test_page_probe_blocks_local_addresses_even_under_wildcard(self):
        src = (ROOT / "harness" / "tools" / "page_probe.py").read_text(encoding="utf-8")
        self.assertIn("netguard.any_private", src)
        # the netguard module loads standalone, as page_probe does it in the browser venv
        import importlib.util
        spec = importlib.util.spec_from_file_location("ng", ROOT / "harness" / "netguard.py")
        ng = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(ng)
        with mock.patch.object(ng, "is_own_address", return_value=False):
            for host in ("127.0.0.1", "169.254.169.254", "[::1]", "10.0.0.5"):
                self.assertTrue(ng.any_private(host), host)
            with mock.patch("socket.getaddrinfo", return_value=[(socket.AF_INET, 1, 6, "", ("169.254.169.254", 80))]):
                self.assertTrue(ng.any_private("metadata.google.internal", 80))
            with mock.patch("socket.getaddrinfo", return_value=[(socket.AF_INET, 1, 6, "", ("151.101.1.1", 443))]):
                self.assertFalse(ng.any_private("cdn.jsdelivr.net", 443))


class TestBomRead(unittest.TestCase):
    def _read(self, data: bytes, name="f.txt"):
        wd = Path(tempfile.mkdtemp())
        (wd / name).write_bytes(data)
        return run(fs.read(_ctx(str(wd)), f"/work/{name}"))

    def test_utf16le_bom(self):
        out = self._read(b"\xff\xfe" + "name\tqty\nbüro\t3\n".encode("utf-16-le"))
        self.assertIn("1| name\tqty", out)
        self.assertIn("2| büro\t3", out)
        self.assertIn("UTF-16 LE", out)
        self.assertNotIn("\x00", out)
        self.assertNotIn("�", out)

    def test_utf16be_bom(self):
        out = self._read(b"\xfe\xff" + "héllo\nwörld\n".encode("utf-16-be"))
        self.assertIn("1| héllo", out)
        self.assertIn("2| wörld", out)

    def test_utf8_bom_is_dropped(self):
        out = self._read(b"\xef\xbb\xbfid,name\n1,a\n")
        self.assertIn("1| id,name", out)
        self.assertNotIn("﻿", out)

    def test_plain_utf8_unchanged(self):
        out = self._read("தமிழ்\nline2\n".encode("utf-8"))
        self.assertIn("1| தமிழ்", out)
        self.assertNotIn("[note]", out)


if __name__ == "__main__":
    unittest.main()
