"""2026-10-31 round, fixes T / U / V / W / X: bugs reproduced from the TB 2.1 BF16 logs
(results/2026-10-31_tb21_bf16_full/ANALYSIS.md). Each fix is behind its own flag, default off; T to W act only on the
unsafe backend (a task container), so the UI's bwrap sandbox is unchanged.
Run: python -m unittest tests.test_fix_tb_round_20261031"""
import time
import types
import unittest
from pathlib import Path
from unittest import mock

from tests import test_harness  # noqa: F401  (sets the test environment: unsafe backend, mock vLLM)
from harness import prompts
from harness import sandbox as sandbox_mod
from harness.config import settings
from harness.fixes import BackgroundJobs
from harness.orchestrator import DEFAULT_DECODE_TOK_S
from harness.sandbox import Sandbox
from harness.tools import shell
from tests.test_fix_loop import final_step, make, patched


class TestContainerPaths(unittest.TestCase):
    """T: TB tasks keep their files in /app; 71/89 tasks hit "path outside workspace" (ENG1-01-42, CC1-15-83)."""

    def test_off_refuses_a_path_outside_work(self):
        with self.assertRaises(PermissionError):
            Sandbox(test_harness.tempfile.mkdtemp(), backend="unsafe").host_path("/app/out.txt")

    def test_on_the_container_backend_takes_absolute_paths(self):
        with patched(settings().fixes, container_paths=True):
            sb = Sandbox(test_harness.tempfile.mkdtemp(), backend="unsafe")
            self.assertEqual(sb.host_path("/app/out.txt"), Path("/app/out.txt").resolve())
            self.assertEqual(sb.host_path("/work/a.txt"), (Path(sb.workdir) / "a.txt").resolve())

    def test_bwrap_still_refuses(self):
        with patched(settings().fixes, container_paths=True):
            with self.assertRaises(PermissionError):
                Sandbox(test_harness.tempfile.mkdtemp(), backend="bwrap").host_path("/app/out.txt")


class TestContainerEnvLine(unittest.TestCase):
    """U: the TB prompt said "no internet" in 89 tasks that had it (BUILD-15-10: state system facts as facts)."""

    def system(self, network, flag=True):
        with patched(settings().fixes, container_env_line=flag), patched(settings().sandbox, network=network):
            o, _ = make([final_step()])
            return o.ctx.system

    def test_off_keeps_the_web_line(self):
        s = self.system(True, flag=False)
        self.assertIn(prompts.WEB_LINE, s)
        self.assertIn(prompts.WORKSPACE_LINE, s)

    def test_internet_container(self):
        s = self.system(True)
        self.assertIn(prompts.CONTAINER_NET_LINE, s)
        self.assertNotIn(prompts.WEB_LINE, s)
        self.assertIn("every tool takes\n  absolute paths", s)
        self.assertNotIn(prompts.WORKSPACE_LINE, s)

    def test_offline_container(self):
        s = self.system(False)
        self.assertIn(prompts.CONTAINER_NONET_LINE, s)
        self.assertNotIn(prompts.CONTAINER_NET_LINE, s)

    def test_bash_description_matches(self):
        with patched(settings().fixes, container_env_line=True), patched(settings().sandbox, network=True):
            d = shell._schema()["description"]
        self.assertIn("This container has internet", d)
        self.assertNotIn(shell._NET_SENTENCE, d)
        with patched(settings().fixes, container_env_line=False, keep_services=False, background_exec=False):
            self.assertNotIn("description", shell._schema())


class TestKeepServices(unittest.TestCase):
    """V: kv-store-grpc was solved, then the run end killed the server its verifier needed (ENG1-16-09)."""

    def orch_with_job(self):
        o, _ = make([final_step()])
        bg = BackgroundJobs(o.session_id)
        killed = []
        bg.kill_all = lambda: killed.append(1) or 1
        bg.jobs["job1"] = types.SimpleNamespace(proc=types.SimpleNamespace(poll=lambda: None))
        o.tctx.extra["bg"] = bg
        rec = []
        o.traj.record = lambda kind, **k: rec.append(kind)
        return o, killed, rec

    def test_off_kills_jobs_at_run_end(self):
        o, killed, rec = self.orch_with_job()
        o._kill_jobs()
        self.assertEqual(killed, [1])
        self.assertIn("bg_cleanup", rec)

    def test_on_the_container_keeps_them(self):
        with patched(settings().fixes, keep_services=True):
            o, killed, rec = self.orch_with_job()
            o._kill_jobs()
        self.assertEqual(killed, [])
        self.assertEqual(rec, ["bg_kept"])

    def test_tool_text_says_the_job_stays(self):
        with patched(settings().fixes, keep_services=True):
            self.assertIn("Jobs keep running after this task ends", shell._schema()["description"])


class TestBashShell(unittest.TestCase):
    """W: the tool is called bash but ran /bin/sh (dash: no ${PIPESTATUS}, no `time`; MA-35-11)."""

    def test_off_is_sh(self):
        self.assertEqual(Sandbox(test_harness.tempfile.mkdtemp(), backend="unsafe")._shell(), "/bin/sh")

    def test_on_is_bash_when_present(self):
        sb = Sandbox(test_harness.tempfile.mkdtemp(), backend="unsafe")
        with patched(settings().fixes, bash_shell=True), mock.patch.object(sandbox_mod.os, "name", "posix"), \
                mock.patch.object(sandbox_mod.os.path, "exists", lambda p: p == "/bin/bash"):
            self.assertEqual(sb._shell(), "/bin/bash")
            self.assertEqual(sb._prepare("echo hi")[0][:2], ["/bin/bash", "-lc"])
        with patched(settings().fixes, bash_shell=True), mock.patch.object(sandbox_mod.os, "name", "posix"), \
                mock.patch.object(sandbox_mod.os.path, "exists", lambda p: False):
            self.assertEqual(sb._shell(), "/bin/sh")


class TestTimeCappedCalls(unittest.TestCase):
    """X: 5 Harbor kills mid-call; a 6000-token think took ~110 s against a 90 s margin (BUILD-34-31 hard ceiling)."""

    def orch(self, max_wall, used, deadline=0.0, decode=(0, 0.0)):
        o, _ = make([final_step()])
        o.hstate.max_wall_s, o.hstate.deadline_s = max_wall, deadline
        o.hstate.t0 = time.time() - used
        o._decode = list(decode)
        return o

    def test_off_or_without_a_wall_budget_changes_nothing(self):
        self.assertEqual(self.orch(100, 90)._time_cap(32768), 32768)
        with patched(settings().fixes, time_capped_calls=True):
            self.assertEqual(self.orch(0, 90)._time_cap(32768), 32768)

    def test_time_left_times_the_default_rate(self):
        with patched(settings().fixes, time_capped_calls=True):
            cap = self.orch(100, 50)._time_cap(32768)
        self.assertAlmostEqual(cap, 50 * DEFAULT_DECODE_TOK_S, delta=DEFAULT_DECODE_TOK_S)

    def test_measured_rate_and_floor(self):
        with patched(settings().fixes, time_capped_calls=True):
            self.assertAlmostEqual(self.orch(100, 60, decode=(5500, 100.0))._time_cap(32768), 40 * 55, delta=60)
            self.assertEqual(self.orch(100, 99)._time_cap(32768), 1024)          # never below 1024
            self.assertEqual(self.orch(1000, 0)._time_cap(6000), 6000)           # never above the wanted cap

    def test_past_the_budget_the_final_call_uses_the_margin(self):
        with patched(settings().fixes, time_capped_calls=True):
            cap = self.orch(100, 102, deadline=200, decode=(4000, 100.0))._time_cap(32768)
        self.assertAlmostEqual(cap, (190 - 102) * 40, delta=80)

    def test_thinking_budget_follows_max_tokens(self):
        o = self.orch(100, 50)
        req = o.llm.build_request([{"role": "user", "content": "x"}], effort=o.effort, max_tokens=2000)
        if "thinking_token_budget" in req:
            self.assertLessEqual(req["thinking_token_budget"], 2000 - 256)


class TestFullTrace(unittest.TestCase):
    """full_trace (logging only): the owner's "no log should be missed" for benchmark runs."""

    def llm_records(self, flag):
        import json
        from tests.test_fix_c_loop import run
        with patched(settings().fixes, full_trace=flag):
            o, _ = make([final_step("x" * 3000)])
            run(o.run("task"))
        return [json.loads(l) for l in open(o.traj.path, encoding="utf-8") if '"kind": "llm"' in l]

    def test_off_cuts_the_reply_and_keeps_no_thinking(self):
        r = self.llm_records(False)[-1]
        self.assertEqual(len(r["content"]), 2000)
        self.assertNotIn("reasoning", r)

    def test_on_keeps_everything(self):
        r = self.llm_records(True)[-1]
        self.assertEqual(len(r["content"]), 3000)
        self.assertIn("reasoning", r)
        self.assertIn("tool_args", r)

    def test_request_bodies_are_logged(self):
        import json
        from harness import llm as llm_mod
        d = test_harness.tempfile.mkdtemp()
        with patched(settings().paths, data_dir=d):
            llm_mod._log_request("/chat/completions", {"messages": [{"role": "user", "content": "hi"}]})
        rows = [json.loads(l) for l in open(Path(d) / "llm_requests.jsonl", encoding="utf-8")]
        self.assertEqual(rows[0]["body"]["messages"][0]["content"], "hi")


if __name__ == "__main__":
    unittest.main()
