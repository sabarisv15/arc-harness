"""2026-11-10 (owner): native backend + sandbox.native_isolation = "wsl": bash runs inside WSL2 under Anthropic's
sandbox runtime (srt; CC2-15-46, CC2-22-21): reads deny-then-allow (only the folder, scratch folder, skill copies and
the command's own files), writes to the folder and scratch folder, the Unix-socket seccomp filter (CC2-17-92) except
for LibreOffice commands, and network only through srt's allow-only proxy: none with Web off, sandbox.wsl_web_domains
plus the chat's web_fetch hosts with Web on (CC2-17-89, CC2-17-97). Sandboxed bash needs no approval (CC2-17-57); a
command that runs a Windows program or names a Windows path runs unsandboxed through the normal approval flow.
These tests build the argv and settings only; they need no WSL.
Run: python -m unittest tests.test_fix_wsl_sandbox_20261110"""
import json
import os
import tempfile
import unittest
from pathlib import Path

from tests import test_harness  # noqa: F401  (sets the test environment)
from harness import sandbox as sbm


def _sb(folder: str, isolated: bool = True) -> sbm.Sandbox:
    sb = sbm.Sandbox(folder, backend="native")
    sb.isolation, sb.isolated, sb.ok, sb.reason = "wsl", isolated, True, "native ok"
    return sb


@unittest.skipUnless(os.name == "nt", "WSL paths are Windows-only")
class TestWslArgv(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.folder = Path(self.tmp.name) / "my folder"
        (self.folder / ".git" / "hooks").mkdir(parents=True)
        (self.folder / ".git" / "config").write_text("x")
        self.cleanups = []

    def tearDown(self):
        for c in self.cleanups:
            c()
        self.tmp.cleanup()

    def _run(self, cmd="echo hi", network=False, web_hosts=()):
        sb = _sb(str(self.folder))
        sb.network = network
        sb.web_hosts = set(web_hosts)
        argv, cwd, penv, cleanup = sb._wsl_prepare(cmd, {})
        self.cleanups.append(cleanup)
        settings_path = sbm.from_bash(argv[argv.index("--settings") + 1])
        conf = json.loads(Path(settings_path).read_text(encoding="utf-8"))
        script = Path(sbm.from_bash(argv[-1])).read_text(encoding="utf-8")
        return sb, argv, penv, conf, script

    def test_wsl_path(self):
        self.assertEqual(sbm._wsl_path("D:\\a b\\c"), "/mnt/d/a b/c")
        self.assertIsNone(sbm._wsl_path("\\\\server\\share\\x"))

    def test_launcher_is_srt_with_rlimits(self):
        _, argv, _, _, _ = self._run()
        self.assertEqual(argv[:2], ["wsl.exe", "-d"])
        self.assertIn("/usr/local/bin/srt", argv)
        self.assertIn("/usr/bin/prlimit", argv)
        self.assertEqual(argv[argv.index("--cd") + 1], sbm._wsl_path(str(self.folder)))

    def test_reads_deny_then_allow_and_writes(self):
        _, _, _, conf, _ = self._run()
        fs = conf["filesystem"]
        folder = sbm._wsl_path(str(self.folder))
        self.assertIn("/mnt", fs["denyRead"])
        self.assertIn(folder, fs["allowRead"])
        self.assertIn(folder, fs["allowWrite"])
        self.assertNotIn("/tmp", fs["allowWrite"])
        self.assertIn(folder + "/.git/hooks", fs["denyWrite"])
        self.assertIn(folder + "/.git/config", fs["denyWrite"])

    def test_no_network_unless_web_on(self):
        _, _, _, conf, _ = self._run(network=False, web_hosts={"example.com"})
        self.assertEqual(conf["network"]["allowedDomains"], [])
        _, _, _, conf, _ = self._run(network=True, web_hosts={"example.com"})
        doms = conf["network"]["allowedDomains"]
        self.assertIn("pypi.org", doms)
        self.assertIn("example.com", doms)                      # a host web_fetch may read (CC2-17-89)
        self.assertNotIn("*", doms)                             # srt refuses it

    def test_unix_socket_filter_kept_except_libreoffice(self):
        _, _, _, conf, _ = self._run("python3 x.py")
        self.assertNotIn("allowAllUnixSockets", conf["network"])
        for cmd in ("soffice --headless --convert-to pdf a.docx",
                    "python3 /d/x/skillcopies/k/docx/scripts/office/soffice.py --headless --convert-to pdf a.docx",
                    "cd /d/x/skillcopies/k/xlsx && python scripts/recalc.py /d/y/b.xlsx",
                    "python3 /d/x/skillcopies/k/pptx/scripts/thumbnail.py deck.pptx",
                    "python3 /d/x/skillcopies/k/docx/scripts/accept_changes.py in.docx out.docx"):
            _, _, _, conf, _ = self._run(cmd)
            self.assertTrue(conf["network"].get("allowAllUnixSockets"), cmd)
        _, _, _, conf, _ = self._run("python3 - <<'EOF'\n# soffice is not run here\nEOF")
        self.assertNotIn("allowAllUnixSockets", conf["network"])

    def test_no_harness_secrets(self):
        os.environ["ARCNAVE_API_TOKEN"] = "secret-token"
        try:
            _, argv, penv, conf, script = self._run()
        finally:
            del os.environ["ARCNAVE_API_TOKEN"]
        self.assertNotIn("secret-token", " ".join(argv) + script + json.dumps(conf))
        self.assertNotIn("ARCNAVE_API_TOKEN", penv)

    def test_command_goes_in_a_file(self):
        _, argv, _, _, script = self._run("echo 'a'\nprint(\"b\")")
        self.assertNotIn('print("b")', " ".join(argv))
        self.assertIn('print("b")', script)
        self.assertIn("|| exit 1", script)                      # starts in the folder or stops

    def test_from_bash_maps_wsl_automount(self):
        self.assertEqual(sbm.from_bash("/mnt/d/a/b.png"), "D:/a/b.png")
        self.assertEqual(sbm.from_bash("/mnt/wsl/x"), "/mnt/wsl/x")


class TestRunsIsolated(unittest.TestCase):
    def test_linux_commands_run_isolated(self):
        sb = _sb(tempfile.gettempdir())
        for cmd in ("python x.py", "python3 - <<'EOF'\nprint(1)\nEOF", "ls -la; cat a.txt", "pdftotext a.pdf -",
                    "grep -r foo /d/x", "soffice --headless --convert-to pdf a.docx",
                    # t_f501c94ea0: words inside code or comments are not programs
                    "cd /c/x && cat > b.py << 'EOF'\n# start counting off steps from ref\nwhere = 1\nEOF\npython3 b.py",
                    "python -c \"print('cmd', 'start')\"", "echo where is it"):
            self.assertTrue(sb.runs_isolated(cmd), cmd)

    def test_windows_programs_and_paths_do_not(self):
        sb = _sb(tempfile.gettempdir())
        for cmd in ("C:/Windows/notepad.exe", "ls D:\\x", "cd /d/x && notepad.exe a.txt",
                    "cat C:/Users/me/a.txt", "powershell -c dir", "cmd /c dir", "./x.bat", "start a.html"):
            self.assertFalse(sb.runs_isolated(cmd), cmd)

    def test_not_isolated_when_self_test_failed(self):
        sb = _sb(tempfile.gettempdir(), isolated=False)
        self.assertFalse(sb.runs_isolated("python x.py"))

    def test_other_backends_never(self):
        sb = sbm.Sandbox(tempfile.gettempdir(), backend="bwrap")
        sb.isolated = True
        self.assertFalse(sb.runs_isolated("python x.py"))


if __name__ == "__main__":
    unittest.main()
