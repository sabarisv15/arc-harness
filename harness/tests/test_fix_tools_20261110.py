"""Tool fixes of 2026-11-10 (tools/base.py, fs.py, shell.py, browser.py, user.py, sandbox.py).
Run: python -m unittest -v tests.test_fix_tools_20261110"""
import asyncio
import codecs
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from unittest import mock

from tests import test_harness as th          # noqa: F401  (sets the test environment)
from harness.config import settings
from harness.sandbox import Sandbox
from harness.tools import default_registry
from harness.tools import browser, fs, shell
from harness.tools.base import Tool, ToolContext, ToolRegistry, cap_output


def run(coro):
    return asyncio.new_event_loop().run_until_complete(coro)


def _ctx(session="tf", wd=None):
    wd = wd or tempfile.mkdtemp(prefix="tf_work_")
    sb = Sandbox(wd, backend="unsafe")
    sb.self_test()
    return ToolContext(sb, sb.workdir, session), Path(sb.workdir)


def call(ctx, name, args):
    return run(default_registry.call(name, ctx, args))


def _link_dir(link: Path, target: Path) -> bool:
    """A folder link: a junction on Windows (no admin rights needed), a symlink elsewhere."""
    try:
        if os.name == "nt":
            r = subprocess.run(["cmd", "/c", "mklink", "/J", str(link), str(target)], capture_output=True)
            return r.returncode == 0 and link.exists()
        os.symlink(target, link, target_is_directory=True)
        return True
    except OSError:
        return False


# ----------------------------------------------------------------------------------------------- 1
class CloseNameStaysInsideTheWorkspace(unittest.TestCase):
    def test_a_link_with_a_near_miss_name_is_not_opened(self):
        ctx, wd = _ctx()
        outside = Path(tempfile.mkdtemp(prefix="tf_outside_"))
        (outside / "secret.txt").write_text("TOP SECRET", encoding="utf-8")
        if not _link_dir(wd / "outdirr", outside):
            self.skipTest("cannot create a folder link here")
        out = call(ctx, "read", {"path": "/work/outdir"})
        self.assertTrue(out.startswith("[error] not found: /work/outdir"), out)
        self.assertNotIn("secret.txt", out)
        out = call(ctx, "grep", {"pattern": "SECRET", "path": "/work/outdir", "output_mode": "content"})
        self.assertNotIn("TOP SECRET", out)

    def test_a_near_miss_name_inside_the_workspace_still_opens(self):
        ctx, wd = _ctx()
        (wd / "kvbfedral.txt").write_text("hello", encoding="utf-8")
        out = call(ctx, "read", {"path": "/work/kvbfederal.txt"})
        self.assertTrue(out.startswith("[note] /work/kvbfederal.txt does not exist; opened /work/kvbfedral.txt"), out)
        self.assertIn("hello", out)
        (wd / "sub").mkdir()
        (wd / "sub" / "notes.md").write_text("n1", encoding="utf-8")
        self.assertIn("opened sub/notes.md", call(ctx, "read", {"path": "sub/notess.md"}))


# ----------------------------------------------------------------------------------------------- 2
class SpillIsPerChat(unittest.TestCase):
    def _spilled(self, ctx, mark):
        out = cap_output(ctx, "bash", "\n".join(f"{mark} line {i} " + "x" * 40 for i in range(20000)))
        return out.split("saved to ")[1].split(";")[0]

    def test_another_chats_spill_cannot_be_read_listed_or_searched(self):
        a, _ = _ctx("tfa")
        b, _ = _ctx("tfb")
        path = self._spilled(a, "ALPHA")
        self.assertEqual(path, "/spill/tfa/001-bash.txt")
        self.assertIn("ALPHA line 3 ", call(a, "read", {"path": path, "offset": 1, "limit": 5}))
        self.assertIn(path, call(a, "grep", {"pattern": "ALPHA line 19999 ", "path": "/spill/tfa"}))
        for args in ({"path": path, "offset": 1, "limit": 5}, {"path": "/spill/tfa"}, {"path": "/spill"},
                     {"path": "/spill/tfb/../tfa/001-bash.txt"}):
            out = call(b, "read", args)
            self.assertTrue(out.startswith("[error]"), out[:200])
            self.assertIn("/spill/tfb/", out)
            self.assertNotIn("ALPHA", out)
            self.assertNotIn("001-bash", out.replace(args["path"], ""))
        for p in ("/spill/tfa", "/spill", path):
            out = call(b, "grep", {"pattern": "ALPHA", "path": p, "output_mode": "content"})
            self.assertTrue(out.startswith("[error]"), out[:200])
            self.assertNotIn("ALPHA line", out)
        # a session whose id only starts with the other id is a different chat
        c, _ = _ctx("tfa2")
        self.assertTrue(call(c, "read", {"path": path, "offset": 1, "limit": 5}).startswith("[error]"))

    def test_a_subagent_and_its_parent_read_each_others_spill(self):
        parent, _ = _ctx("tfp")
        sub, _ = _ctx("tfp-subexp1")
        other_sub, _ = _ctx("tfq-subexp1")
        p_path, s_path = self._spilled(parent, "PARENT"), self._spilled(sub, "CHILD")
        self.assertEqual(s_path, "/spill/tfp-subexp1/001-bash.txt")
        self.assertIn("PARENT line 1 ", call(sub, "read", {"path": p_path, "offset": 1, "limit": 3}))
        self.assertIn("CHILD line 1 ", call(sub, "read", {"path": s_path, "offset": 1, "limit": 3}))
        self.assertIn("CHILD line 1 ", call(parent, "read", {"path": s_path, "offset": 1, "limit": 3}))
        self.assertTrue(call(other_sub, "read", {"path": p_path, "offset": 1, "limit": 3}).startswith("[error]"))

    def test_spill_is_read_only_for_write_and_edit(self):
        a, _ = _ctx("tfw")
        path = self._spilled(a, "KEEP")
        host = a.sandbox.host_path(path)
        before = host.read_bytes()
        call(a, "read", {"path": path, "offset": 1, "limit": 3})
        for name, args in (("write", {"path": path, "content": "gone"}),
                           ("write", {"path": "/spill/tfw/new.txt", "content": "x"}),
                           ("write", {"path": "/spill/other/new.txt", "content": "x"}),
                           ("edit", {"path": path, "old": "KEEP line 0 ", "new": "changed"})):
            out = call(a, name, args)
            self.assertIn("read-only", out)
            self.assertTrue(out.startswith("[error]"), out)
        self.assertEqual(host.read_bytes(), before)
        self.assertFalse((host.parent / "new.txt").exists())
        self.assertFalse((host.parent.parent / "other").exists())


# ----------------------------------------------------------------------------------------------- 3
class EditAndWriteKeepTheFileAsItIs(unittest.TestCase):
    def test_empty_old_is_refused(self):
        ctx, wd = _ctx()
        (wd / "a.txt").write_text("abc", encoding="utf-8")
        call(ctx, "read", {"path": "/work/a.txt"})
        for extra in ({}, {"replace_all": True}):
            out = call(ctx, "edit", dict({"path": "/work/a.txt", "old": "", "new": "-"}, **extra))
            self.assertTrue(out.startswith("[error] old is empty"), out)
        self.assertEqual((wd / "a.txt").read_text(encoding="utf-8"), "abc")

    def test_multi_line_old_copied_from_read_matches_a_crlf_file(self):
        ctx, wd = _ctx()
        (wd / "w.txt").write_bytes(b"one\r\ntwo\r\nthree\r\n")
        shown = call(ctx, "read", {"path": "/work/w.txt"})
        self.assertNotIn("\r", shown)
        out = call(ctx, "edit", {"path": "/work/w.txt", "old": "one\ntwo", "new": "1\n2\n2b"})
        self.assertTrue(out.startswith("edited /work/w.txt"), out)
        self.assertEqual((wd / "w.txt").read_bytes(), b"1\r\n2\r\n2b\r\nthree\r\n")

    def test_multi_line_new_does_not_mix_line_ends_in_a_crlf_file(self):
        ctx, wd = _ctx()
        (wd / "w.txt").write_bytes(b"one\r\ntwo\r\n")
        call(ctx, "read", {"path": "/work/w.txt"})
        call(ctx, "edit", {"path": "/work/w.txt", "old": "two", "new": "two\nthree\r\nfour"})
        self.assertEqual((wd / "w.txt").read_bytes(), b"one\r\ntwo\r\nthree\r\nfour\r\n")

    def test_lf_files_and_explicit_crlf_are_left_alone(self):
        ctx, wd = _ctx()
        (wd / "u.txt").write_bytes(b"one\ntwo\n")
        call(ctx, "read", {"path": "/work/u.txt"})
        call(ctx, "edit", {"path": "/work/u.txt", "old": "one\ntwo", "new": "1\n2"})
        self.assertEqual((wd / "u.txt").read_bytes(), b"1\n2\n")
        (wd / "v.txt").write_bytes(b"one\r\ntwo\r\n")
        call(ctx, "read", {"path": "/work/v.txt"})
        call(ctx, "edit", {"path": "/work/v.txt", "old": "one\r\ntwo", "new": "1\r\n2"})
        self.assertEqual((wd / "v.txt").read_bytes(), b"1\r\n2\r\n")

    def test_write_keeps_utf16_and_a_utf8_byte_order_mark(self):
        ctx, wd = _ctx()
        cases = (("le.txt", codecs.BOM_UTF16_LE, "utf-16-le", "UTF-16 LE"),
                 ("be.txt", codecs.BOM_UTF16_BE, "utf-16-be", "UTF-16 BE"),
                 ("bom.csv", codecs.BOM_UTF8, "utf-8", "UTF-8 with byte order mark"))
        for name, bom, enc, label in cases:
            (wd / name).write_bytes(bom + "பெயர்,old\r\n".encode(enc))
            self.assertIn("பெயர்,old", call(ctx, "read", {"path": f"/work/{name}"}))
            out = call(ctx, "write", {"path": f"/work/{name}", "content": "பெயர்,new\n"})
            self.assertIn(f"kept the file's {label} encoding", out)
            self.assertEqual((wd / name).read_bytes(), bom + "பெயர்,new\n".encode(enc))
            self.assertIn("பெயர்,new", call(ctx, "read", {"path": f"/work/{name}"}))      # and no "changed on disk" state
        out = call(ctx, "write", {"path": "/work/plain.txt", "content": "x"})
        self.assertEqual(out, "created /work/plain.txt (1 chars)")
        self.assertEqual((wd / "plain.txt").read_bytes(), b"x")


# ----------------------------------------------------------------------------------------------- 4
class GrepOffTheEventLoop(unittest.TestCase):
    def test_the_scan_runs_in_a_worker_thread(self):
        ctx, wd = _ctx()
        (wd / "a.txt").write_text("needle\n", encoding="utf-8")
        seen = []
        real = fs._grep_scan

        def spy(*a, **k):
            seen.append(threading.current_thread())
            return real(*a, **k)
        with mock.patch.object(fs, "_grep_scan", side_effect=spy):
            out = call(ctx, "grep", {"pattern": "needle"})
        self.assertIn("/work/a.txt", out)
        self.assertEqual(len(seen), 1)
        self.assertIsNot(seen[0], threading.main_thread())

    def test_the_loop_keeps_running_during_a_long_scan(self):
        ctx, wd = _ctx()
        for i in range(40):
            (wd / f"f{i}.txt").write_text("\n".join(f"row {j} abcdefghij" for j in range(20000)), encoding="utf-8")
        ticks = []

        async def both():
            async def ticker():
                while True:
                    ticks.append(time.monotonic())
                    await asyncio.sleep(0.005)
            t = asyncio.ensure_future(ticker())
            t0 = time.monotonic()
            out = await default_registry.call("grep", ctx, {"pattern": r"row \d+ abc.*zzz", "output_mode": "count"})
            t.cancel()
            return out, time.monotonic() - t0
        out, took = run(both())
        self.assertIn("no matches", out)
        gaps = [b - a for a, b in zip(ticks, ticks[1:])]
        self.assertGreater(len(ticks), 3, f"scan took {took:.2f}s")
        self.assertLess(max(gaps), max(0.5, took / 2), f"the loop stalled for {max(gaps):.2f}s of {took:.2f}s")

    def test_the_time_limit_gives_a_partial_result_with_a_note(self):
        ctx, wd = _ctx()
        for i in range(5):
            (wd / f"f{i}.txt").write_text("needle\n", encoding="utf-8")
        with mock.patch.object(fs, "GREP_TIMEOUT_S", -1.0):
            out = call(ctx, "grep", {"pattern": "needle"})
        self.assertIn("PARTIAL", out)
        self.assertIn("time limit after 0 files", out)
        self.assertNotIn("/work/f0.txt", out)

        # the limit passing in the middle of the files: the hits so far come back
        real_over = time.monotonic
        calls = {"n": 0}

        def clock():
            calls["n"] += 1
            return real_over() + (1000.0 if calls["n"] > 4 else 0.0)
        with mock.patch.object(fs.time, "monotonic", side_effect=clock):
            out = call(ctx, "grep", {"pattern": "needle"})
        self.assertIn("/work/f0.txt", out)
        self.assertNotIn("/work/f4.txt", out)
        self.assertIn("PARTIAL", out)

    def test_a_long_line_is_searched_in_pieces_and_the_result_says_so(self):
        ctx, wd = _ctx()
        (wd / "min.json").write_text('{"a":"' + "x" * 45000 + '","needle_key":1}\nshort line\n', encoding="utf-8")
        out = call(ctx, "grep", {"pattern": "needle_key", "output_mode": "content"})
        self.assertIn("/work/min.json:1:", out)
        self.assertIn(f"[1 line over {fs.GREP_LINE_MAX} characters was searched in pieces", out)
        (wd / "small.txt").write_text("short line\n", encoding="utf-8")
        self.assertNotIn("searched in pieces", call(ctx, "grep", {"pattern": "short", "path": "/work/small.txt"}))
        # no single search call saw more than the piece size
        import re as _re
        spans = []

        class Rx:
            def search(self, line, a=0, b=None):
                spans.append((len(line) if b is None else b) - a)
                return _re.compile("needle_key").search(line, a, len(line) if b is None else b)
        self.assertTrue(fs._line_hit(Rx(), "y" * 45000 + "needle_key"))
        self.assertLessEqual(max(spans), fs.GREP_LINE_MAX)
        self.assertFalse(fs._line_hit(_re.compile("^needle"), "y" * 25000 + "needle"))     # ^ is the real line start

    def test_files_with_a_byte_order_mark_are_searched_as_read_shows_them(self):
        ctx, wd = _ctx()
        (wd / "bom.txt").write_bytes(codecs.BOM_UTF8 + b"first line\nsecond\n")
        (wd / "u16.txt").write_bytes(codecs.BOM_UTF16_LE + "alpha\r\nfirst beta\r\n".encode("utf-16-le"))
        out = call(ctx, "grep", {"pattern": "^first", "output_mode": "content"})
        self.assertIn("/work/bom.txt:1:first line", out)
        self.assertIn("/work/u16.txt:2:first beta", out)


# ----------------------------------------------------------------------------------------------- 5
class BashMentionsAreNotReads(unittest.TestCase):
    def test_a_file_named_in_a_bash_command_still_needs_a_read_before_write_or_edit(self):
        ctx, wd = _ctx()
        (wd / "data.json").write_text('{"keep": 1}', encoding="utf-8")
        (wd / "foo.py").write_text("x = 1\n", encoding="utf-8")
        shell._track(ctx, "python -c \"print(open('data.json').read())\"")
        shell._track(ctx, "grep -o foo.py -r . > /work/data.json")
        self.assertIn("data.json", ctx.extra["files_touched"])          # the run receipt keeps them
        out = call(ctx, "write", {"path": "/work/data.json", "content": "{}"})
        self.assertIn("already exists and you have not read it", out)
        self.assertEqual((wd / "data.json").read_text(encoding="utf-8"), '{"keep": 1}')
        out = call(ctx, "edit", {"path": "/work/foo.py", "old": "x = 1", "new": "x = 2"})
        self.assertIn("read /work/foo.py before editing it", out)
        call(ctx, "read", {"path": "/work/data.json"})
        self.assertTrue(call(ctx, "write", {"path": "/work/data.json", "content": "{}"}).startswith("replaced"))

    def test_files_the_model_wrote_itself_stay_known(self):
        ctx, wd = _ctx()
        self.assertTrue(call(ctx, "write", {"path": "/work/n.txt", "content": "a\nb\n"}).startswith("created"))
        self.assertTrue(call(ctx, "edit", {"path": "/work/n.txt", "old": "a", "new": "A"}).startswith("edited"))
        self.assertTrue(call(ctx, "write", {"path": "/work/n.txt", "content": "c\n"}).startswith("replaced"))
        self.assertIn("/work/n.txt", ctx.extra["files_touched"])


# ----------------------------------------------------------------------------------------------- 6
@unittest.skipIf(os.name == "nt", "POSIX process groups; Windows uses _run_nt / taskkill")
class TimeoutKillsTheProcessGroup(unittest.TestCase):
    def test_a_background_child_does_not_outlive_or_delay_the_timeout(self):
        wd = tempfile.mkdtemp(prefix="tf_work_")
        sb = Sandbox(wd, backend="unsafe")
        sb.self_test()
        t0 = time.time()
        # the child inherits stdout, so waiting for the pipes after killing only the shell would take the full 60 s
        r = sb.run("sh -c 'echo $$ > child.pid; exec sleep 60' & sleep 60", timeout_s=2)
        took = time.time() - t0
        self.assertTrue(r.timed_out)
        self.assertEqual(r.exit_code, 124)
        self.assertIn("[timeout after 2s]", r.stderr)
        self.assertLess(took, 20, f"run returned after {took:.1f}s")
        pid = int((Path(wd) / "child.pid").read_text().strip())
        gone = False
        for _ in range(50):
            try:
                os.kill(pid, 0)
            except ProcessLookupError:
                gone = True
                break
            stat = Path(f"/proc/{pid}/stat")
            if stat.exists() and stat.read_text().rsplit(")", 1)[-1].split()[0] == "Z":   # killed, not yet reaped
                gone = True
                break
            time.sleep(0.1)
        self.assertTrue(gone, f"child {pid} is still running after the timeout")

    def test_a_command_that_finishes_is_unchanged(self):
        sb = Sandbox(tempfile.mkdtemp(prefix="tf_work_"), backend="unsafe")
        sb.self_test()
        r = sb.run("echo out; echo err >&2; exit 3", timeout_s=20)
        self.assertEqual((r.stdout.strip(), r.stderr.strip(), r.exit_code, r.timed_out), ("out", "err", 3, False))


# ----------------------------------------------------------------------------------------------- 7
PROBE_STUB = """import json, sys
from pathlib import Path
a = json.loads(sys.argv[1])
page = Path(a["root"]) / a["rel"]
Path(sys.argv[2]).write_text(json.dumps({"root": a["root"], "rel": a["rel"], "is_file": page.is_file(),
                                         "text": page.read_text(encoding="utf-8") if page.is_file() else ""}),
                             encoding="utf-8")
print(json.dumps({"console": [], "page_errors": [], "blocked": [], "failed": [], "title": "demo"}))
"""


class CheckPageWritesNothingInTheUsersFolder(unittest.TestCase):
    def _check(self, ctx, path):
        tmp = Path(tempfile.mkdtemp(prefix="tf_probe_"))
        stub, seen = tmp / "probe.py", tmp / "seen.json"
        stub.write_text(PROBE_STUB, encoding="utf-8")
        real_exec = asyncio.create_subprocess_exec

        async def fake_exec(py, probe, args, **kw):                    # the real probe needs Playwright
            return await real_exec(sys.executable, str(stub), args, str(seen), **kw)
        bcfg = settings().browser
        old = bcfg.python
        bcfg.python = sys.executable
        try:
            with mock.patch.object(browser.asyncio, "create_subprocess_exec", side_effect=fake_exec):
                out = call(ctx, "check_page", {"path": path})
        finally:
            bcfg.python = old
        return out, (json.loads(seen.read_text(encoding="utf-8")) if seen.exists() else None)

    @unittest.skipUnless(browser.KIT_HEAD.exists(), "widget_kit_head.html not exported")
    def test_a_picture_preview_is_made_outside_the_folder(self):
        ctx, wd = _ctx()
        (wd / "x.widget.html").write_text("<p>FRAGMENT</p>", encoding="utf-8")
        (wd / "_preview_x.widget.html").write_text("the user's own file", encoding="utf-8")
        before = sorted(p.name for p in wd.iterdir())
        out, seen = self._check(ctx, "/work/x.widget.html")
        self.assertIn("[check_page] /work/x.widget.html", out)
        self.assertEqual((wd / "_preview_x.widget.html").read_text(encoding="utf-8"), "the user's own file")
        self.assertEqual(sorted(p.name for p in wd.iterdir()), before)
        self.assertTrue(seen["is_file"])
        self.assertFalse(Path(seen["root"]).resolve().is_relative_to(wd.resolve()))
        self.assertTrue(seen["text"].endswith("<p>FRAGMENT</p>"))
        self.assertGreater(len(seen["text"]), len("<p>FRAGMENT</p>"))            # the picture kit is in front
        self.assertFalse(Path(seen["root"]).exists())                              # and the temporary folder is gone

    def test_a_page_in_the_workspace_is_served_from_the_workspace(self):
        ctx, wd = _ctx()
        (wd / "site").mkdir()
        (wd / "site" / "index.html").write_text("<html>PAGE</html>", encoding="utf-8")
        out, seen = self._check(ctx, "/work/site/index.html")
        self.assertIn("[check_page]", out)
        self.assertEqual((Path(seen["root"]).resolve(), seen["rel"]), (wd.resolve(), "site/index.html"))

    def test_a_page_in_the_scratch_or_skill_folder_opens_on_the_native_backend(self):
        wd = Path(tempfile.mkdtemp(prefix="tf_work_"))
        scratch = Path(tempfile.mkdtemp(prefix="tf_scratch_"))
        sb = Sandbox(str(wd), backend="native")
        sb.scratch = scratch
        ctx = ToolContext(sb, sb.workdir, "tfn")
        (scratch / "demo").mkdir()
        (scratch / "demo" / "page.html").write_text("<html>SCRATCH</html>", encoding="utf-8")
        out, seen = self._check(ctx, "/work/scratchpad/demo/page.html")
        self.assertNotIn("ValueError", out)
        self.assertIn("[check_page] /work/scratchpad/demo/page.html", out)
        self.assertEqual((Path(seen["root"]).resolve(), seen["rel"], seen["text"]),
                         (scratch.resolve(), "demo/page.html", "<html>SCRATCH</html>"))
        skill = sb.skills_root() / "viz" / "assets"
        skill.mkdir(parents=True, exist_ok=True)
        (skill / "t.html").write_text("<html>SKILL</html>", encoding="utf-8")
        out, seen = self._check(ctx, "/work/.skills/viz/assets/t.html")
        self.assertIn("[check_page]", out)
        self.assertEqual((Path(seen["root"]).resolve(), seen["rel"]), (sb.skills_root().resolve(), "viz/assets/t.html"))


# ----------------------------------------------------------------------------------------------- 8
class Gate:
    def __init__(self):
        self.asked = []

    async def ask(self, session_id, question, options, **kw):
        self.asked.append(question)
        return "yes"


class StringParametersAreChecked(unittest.TestCase):
    def test_a_list_object_or_boolean_for_a_string_is_a_bad_argument(self):
        ctx, wd = _ctx()
        (wd / "a.txt").write_text("hello", encoding="utf-8")
        for bad in (["/work/a.txt"], {"p": "/work/a.txt"}, True):
            out = call(ctx, "read", {"path": bad})
            self.assertTrue(out.startswith("[error] bad arguments for read: parameter 'path' must be string, got "
                                           + type(bad).__name__), out)
            self.assertNotIn("failed", out)
        out = call(ctx, "edit", {"path": "/work/a.txt", "old": ["hello"], "new": "x"})
        self.assertIn("parameter 'old' must be string", out)
        out = call(ctx, "grep", {"pattern": {"re": "x"}})
        self.assertIn("parameter 'pattern' must be string", out)

    def test_bash_with_a_list_is_refused_before_the_approval_prompt(self):
        args, err = default_registry.precheck("bash", {"cmd": ["ls"]})
        self.assertIn("bad arguments for bash: parameter 'cmd' must be string, got list", err)
        self.assertEqual(default_registry.precheck("bash", {"cmd": "ls"})[1], None)

    def test_null_means_not_given_and_numbers_still_become_strings(self):
        seen = []
        reg = ToolRegistry()

        async def t(ctx, path: str, mode: str = "default", n: int = 7, pages=None):
            seen.append((path, mode, n, pages))
            return "ok"
        reg.register(Tool("t", "t", {"type": "object", "properties": {
            "path": {"type": "string"}, "mode": {"type": "string"}, "n": {"type": "integer"},
            "pages": {"type": "string"}}, "required": ["path"]}, t))
        ctx = ToolContext(None, tempfile.mkdtemp(), "tfs")
        self.assertEqual(run(reg.call("t", ctx, {"path": 5, "mode": None, "n": None, "pages": [1, 3]})), "ok")
        self.assertEqual(seen, [("5", "default", 7, "1,3")])
        self.assertIn("missing required parameter 'path'", run(reg.call("t", ctx, {"path": None})))
        self.assertIn("parameter 'pages' must be string", run(reg.call("t", ctx, {"path": "a", "pages": ["x", "y"]})))
        self.assertEqual(len(seen), 1)

    def test_ask_user_checks_its_nested_questions(self):
        gate = Gate()
        ctx = ToolContext(None, tempfile.mkdtemp(), "tfu", approvals=gate)
        for bad in ([{"question": 5}], [{"question": ["a"]}], [7], [{"question": "Which?", "options": "a,b"}],
                    [{"question": "Which one of these?", "options": ["only one"]}]):
            out = run(default_registry.call("ask_user", ctx, {"questions": bad}))
            self.assertTrue(out.startswith("[error]"), out)
            self.assertNotIn("failed", out)
            self.assertNotIn("TypeError", out)
        self.assertEqual(gate.asked, [])
        out = run(default_registry.call("ask_user", ctx, {"questions": ["Plain text question?",
                                                                       {"question": "Second?", "options": ["a", "b"]}]}))
        self.assertTrue(out.startswith("[user answered]"), out)
        self.assertEqual(gate.asked, ["Plain text question?", "Second?"])


# ----------------------------------------------------------------------------------------------- 9
class CapKeepsTheEndOfOneLongLine(unittest.TestCase):
    def test_one_long_line_shows_its_start_and_its_end(self):
        ctx, _ = _ctx("tfcap")
        body = '{"rows":[' + ",".join(str(i) for i in range(60000)) + '],"error":"END_OF_LINE_MARK"}'
        out = cap_output(ctx, "bash", body)
        self.assertTrue(out.startswith('{"rows":[0,1,2'), out[:40])
        self.assertTrue(out.endswith('"error":"END_OF_LINE_MARK"}'), out[-60:])
        self.assertIn("[output capped: 1 line, ", out)
        self.assertIn(f"{len(body)} characters", out)
        self.assertIn("characters omitted. Full output saved to /spill/tfcap/001-bash.txt", out)
        self.assertNotIn("last 0 lines", out)
        self.assertLess(len(out), len(body) // 2)
        self.assertEqual(ctx.sandbox.host_path("/spill/tfcap/001-bash.txt").read_text(encoding="utf-8"), body)

    def test_a_long_last_line_after_short_lines_keeps_its_end(self):
        ctx, _ = _ctx("tfcap2")
        body = "start\nsecond\n" + "z" * 200000 + "TRACE_END"
        out = cap_output(ctx, "bash", body)
        self.assertTrue(out.startswith("start\nsecond\n"))
        self.assertTrue(out.endswith("TRACE_END"))
        self.assertIn("a line too long to show whole was cut", out)

    def test_many_lines_are_still_reported_in_lines(self):
        ctx, _ = _ctx("tfcap3")
        out = cap_output(ctx, "bash", "\n".join(f"line {i} " + "x" * 40 for i in range(20000)))
        self.assertRegex(out, r"\[output capped: 20000 lines, ~\d+ tokens; showing the first \d+ and last \d+ lines, "
                              r"\d+ lines omitted\. Full output saved to /spill/tfcap3/001-bash\.txt")
        self.assertTrue(out.endswith("line 19999 " + "x" * 40))


if __name__ == "__main__":
    unittest.main()
