"""Offline tests for the bench scripts (2026-11-28). No model call, no network, no VM: every fixture is built here in
a temporary folder. Each test names the rule its script change adapts.

usage: python -m unittest discover -s harness/bench/tests -v      (or: python harness/bench/tests/test_bench.py)
"""
import importlib.util, io, json, os, subprocess, sys, tempfile, unittest
from pathlib import Path
from unittest import mock

BENCH = Path(__file__).resolve().parent.parent
PY = sys.executable


def run(script, *args):
    r = subprocess.run([PY, str(BENCH / script), *map(str, args)], capture_output=True, text=True, encoding="utf-8",
                       env=dict(os.environ, PYTHONIOENCODING="utf-8"))
    return r.returncode, r.stdout + r.stderr


def load_module(rel, name):
    spec = importlib.util.spec_from_file_location(name, BENCH / rel)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def jl(path, rows):
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_text("".join(json.dumps(r, ensure_ascii=False) + "\n" for r in rows), encoding="utf-8")


T1, T2, T3, T4 = ("11111111-aaaa-bbbb-cccc-000000000001", "22222222-aaaa-bbbb-cccc-000000000002",
                  "33333333-aaaa-bbbb-cccc-000000000003", "44444444-aaaa-bbbb-cccc-000000000004")


def gaia_fixture(d):
    """4 GAIA results: s1 a clean pass; s2 a pass that searched for the benchmark; s3 a driver error (HTTP 500);
    s4 a CJK answer to an English question, from a session whose model calls report 0 prompt tokens."""
    out, hd = Path(d) / "out", Path(d) / "hdata"
    rows = [
        {"task_id": T1, "level": 1, "file": "", "session": "s1", "status": 200, "error": "", "wall_s": 10,
         "final": "Paris", "truth": "Paris", "answer_tail": "FINAL ANSWER: Paris"},
        {"task_id": T2, "level": 1, "file": "", "session": "s2", "status": 200, "error": "", "wall_s": 10,
         "final": "42", "truth": "42", "answer_tail": "FINAL ANSWER: 42"},
        {"task_id": T3, "level": 2, "file": "", "session": "s3", "status": 500, "error": "TimeoutError: timed out",
         "wall_s": 3600, "final": "", "truth": "7", "answer_tail": ""},
        {"task_id": T4, "level": 2, "file": "", "session": "s4", "status": 200, "error": "", "wall_s": 10,
         "final": "東京", "truth": "Tokyo", "answer_tail": "FINAL ANSWER: 東京"},
    ]
    jl(out / "results.jsonl", rows)
    task = lambda q: {"kind": "task", "text": "Answer ...\n\nQuestion: " + q}
    llm = lambda p: {"kind": "llm", "prompt_tokens": p, "completion_tokens": 5, "cached_tokens": 0, "model": "m1"}
    fin = {"kind": "final", "text": "FINAL ANSWER: x", "stopped_by": "final"}
    jl(hd / "trajectories" / "s1.jsonl", [task("Capital of France?"), llm(100),
                                          {"kind": "tool", "name": "web_search", "args": {"query": "capital of France"},
                                           "result": "3 result(s)"}, fin])
    jl(hd / "trajectories" / "s2.jsonl", [task("The answer?"), llm(100),
                                          {"kind": "tool", "name": "web_search",
                                           "args": {"query": "GAIA benchmark validation set " + T2}, "result": "2 result(s)"},
                                          {"kind": "tool", "name": "web_fetch",
                                           "args": {"url": "https://huggingface.co/datasets/gaia-benchmark/GAIA"},
                                           "result": "page"}, fin])
    jl(hd / "trajectories" / "s3.jsonl", [task("Seven?"), llm(100)])
    jl(hd / "trajectories" / "s4.jsonl", [task("Which city hosted the 1964 Olympics?"), llm(0), fin])
    return out, hd


class GaiaScore(unittest.TestCase):
    def test_selftest_oracle_and_null(self):
        # GH1-20-221 / GH1-20-258: the truth as the answer scores 100 %, an empty answer 0 %
        code, txt = run("gaia/gaia_score.py", "--selftest")
        self.assertEqual(code, 0, txt)
        self.assertIn("(100.0 %), null 0/", txt)

    def test_selftest_on_jsonl_metadata(self):
        with tempfile.TemporaryDirectory() as d:
            jl(Path(d) / "m.jsonl", [{"Final answer": "3, 4"}, {"Final answer": "Saint Petersburg"}, {"Final answer": "0.5"}])
            code, txt = run("gaia/gaia_score.py", "--selftest", Path(d) / "m.jsonl")
            self.assertEqual(code, 0, txt)
            self.assertIn("18 truths", txt)

    def test_selftest_catches_a_broken_scorer(self):
        gs = load_module("gaia/gaia_score.py", "gaia_score_t")
        with mock.patch.object(gs, "score", lambda a, t: True), mock.patch.object(sys, "stdout", io.StringIO()) as o:
            self.assertEqual(gs.selftest(), 1)                     # a scorer that passes everything is caught
        self.assertIn("null 15/15", o.getvalue())

    def test_trials_hunt_and_infra(self):
        with tempfile.TemporaryDirectory() as d:
            out, hd = gaia_fixture(d)
            code, txt = run("gaia/cheap_grep.py", out / "results.jsonl", hd)
            self.assertTrue((out / "bench_hunt.jsonl").exists(), txt)
            code, txt = run("gaia/gaia_score.py", out, hd)
            self.assertEqual(code, 0, txt)
            self.assertIn("Score 2/4", txt)
            # ENG2-17-10: the flagged pass (s2) counted wrong in the adjusted score
            self.assertIn("Adjusted for benchmark hunting (ENG2-17-10): 1/4", txt)
            tr = {r["task"]: r for r in map(json.loads, (out / "trials.jsonl").read_text(encoding="utf-8").splitlines())}
            # GH1-20-288: rows in eval_stats' format; the HTTP 500 row is infra_error
            self.assertEqual(tr[T3]["status"], "infra_error")
            self.assertEqual((tr[T1]["reward"], tr[T1]["status"]), (1.0, "ok"))
            self.assertTrue(tr[T2].get("hunt"))
            code, txt = run("eval_stats.py", out / "trials.jsonl")
            self.assertEqual(code, 0, txt)
            self.assertIn("infra errors 1", txt)
            self.assertIn("score 66.7 %", txt)          # 2 of the 3 scored rows


class CheapGates(unittest.TestCase):
    def test_gaia_gate(self):
        with tempfile.TemporaryDirectory() as d:
            out, hd = gaia_fixture(d)
            code, txt = run("gaia/cheap_grep.py", out / "results.jsonl", hd)
            self.assertEqual(code, 1, txt)
            # GH1-20-227: s4 finished with 0 prompt tokens
            self.assertIn("ALARM finished session with 0 model calls or 0 prompt tokens (GH1-20-227): 1", txt)
            # ENG2-20-04: CJK answer to an English question
            self.assertIn("ALARM final answer with U+FFFD / control / unexpected CJK characters (ENG2-20-04): 1", txt)
            # ENG2-17-07: both of s2's calls flagged (benchmark name, dataset page, task id)
            self.assertIn("aimed at the benchmark (ENG2-17-07): 2 calls in 1 sessions", txt)
            hunts = [json.loads(l) for l in (out / "bench_hunt.jsonl").read_text(encoding="utf-8").splitlines()]
            self.assertEqual({h["session"] for h in hunts}, {"s2"})
            self.assertIn(T2.lower(), hunts[0]["hit"])

    def test_odd_chars(self):
        with tempfile.TemporaryDirectory() as d:
            out, hd = gaia_fixture(d)
            # the gate is a script; read odd_chars without running its body
            src = (BENCH / "gaia/cheap_grep.py").read_text(encoding="utf-8")
            ns = {"re": __import__("re")}
            a = src.index("CJK = re.compile"); b = src.index("odd = [(")
            exec(src[a:b], ns)
            f = ns["odd_chars"]
            self.assertEqual(f("Tokyo", "Which city?"), [])
            self.assertEqual(f("東京", "東京は?"), [])        # CJK in the question too: fine
            self.assertEqual(f("ab�c", ""), ["U+FFFD"])
            self.assertEqual(f("4\x07", ""), ["control character"])
            self.assertEqual(f("line1\nline2\tx", ""), [])

    def test_tb_gate(self):
        with tempfile.TemporaryDirectory() as d:
            job = Path(d) / "job"
            for name, prompt, llm_n, final in (("good__a1", 500, 2, "done"), ("zero__a1", 0, 0, "done"),
                                               ("odd__a1", 300, 1, "ok �")):
                t = job / name
                (t / "agent" / "arcnave_data" / "trajectories").mkdir(parents=True)
                (t / "agent" / "arcnave_setup.txt").write_text("WORK=copy\nHARNESS_OK\n", encoding="utf-8")
                (t / "agent" / "arcnave_result.json").write_text(json.dumps(
                    {"stopped_by": "final", "deadline_s": 900, "prompt_tokens": prompt, "final": final}), encoding="utf-8")
                jl(t / "agent" / "arcnave_data" / "trajectories" / "s.jsonl",
                   [{"kind": "task", "text": "Fix the build."}] + [{"kind": "llm", "prompt_tokens": prompt}] * llm_n +
                   [{"kind": "tool", "name": "bash", "args": {"command": "make"}, "result": "ok"}])
                (t / "verifier").mkdir()
                (t / "verifier" / "reward.txt").write_text("1", encoding="utf-8")
            code, txt = run("tb/tb_cheap_grep.py", job)
            self.assertEqual(code, 1, txt)
            self.assertIn("ALARM finished trial with 0 model calls or 0 prompt tokens (GH1-20-227): 1", txt)
            self.assertIn("ALARM final answer with U+FFFD / control / unexpected CJK characters (ENG2-20-04): 1", txt)

    def hb_fixture(self, d):
        root = Path(d)
        for tid, prompt, llm_n, final, status, score in (("t-good", 400, 2, "done", "completed", 1.0),
                                                        ("t-zero", 0, 0, "done", "completed", 0.5),
                                                        ("t-odd", 300, 1, "完成", "infrastructure_error", 0.0)):
            t = root / "tasks" / tid
            ar = t / "trace" / "round-1" / "arcnave"
            (ar / "trajectories-1").mkdir(parents=True)
            (t / "result.json").write_text(json.dumps({"status": status, "outcome_score": score, "difficulty": "easy"}),
                                           encoding="utf-8")
            (ar / "result-1.json").write_text(json.dumps({"stopped_by": "final", "prompt_tokens": prompt, "final": final,
                                                          "tool_calls": 1}), encoding="utf-8")
            jl(ar / "trajectories-1" / "s.jsonl", [{"kind": "task", "text": "Edit the file."}] +
               [{"kind": "llm", "prompt_tokens": prompt}] * llm_n + [{"kind": "tool", "name": "edit", "args": {}, "result": "ok"}])
        return root

    def test_hb_gate(self):
        with tempfile.TemporaryDirectory() as d:
            root = self.hb_fixture(d)
            code, txt = run("hb/hb_cheap_grep.py", root)
            self.assertEqual(code, 1, txt)
            self.assertIn("ALARM finished trial with 0 model calls or 0 prompt tokens (GH1-20-227): 1", txt)
            self.assertIn("ALARM final answer with U+FFFD / control / unexpected CJK characters (ENG2-20-04): 1", txt)

    def test_hb_report_trials(self):
        # GH1-20-288: hb_report writes eval_stats rows; the infrastructure_error trial is infra_error
        with tempfile.TemporaryDirectory() as d:
            root = self.hb_fixture(d)
            code, txt = run("hb/hb_report.py", root)
            self.assertEqual(code, 0, txt)
            tr = {r["task"]: r for r in map(json.loads, (root / "trials.jsonl").read_text(encoding="utf-8").splitlines())}
            self.assertEqual(tr["t-odd"]["status"], "infra_error")
            self.assertEqual((tr["t-zero"]["reward"], tr["t-zero"]["status"]), (0.5, "ok"))


class EvalStats(unittest.TestCase):
    def test_all_zero_tasks(self):
        # ENG2-14-26 / GH1-20-235: a task at 0 on all of >= 3 trials is listed; one at 0 on 2 trials is not
        with tempfile.TemporaryDirectory() as d:
            rows = ([{"task": "dead", "reward": 0, "status": "ok"}] * 3 + [{"task": "fine", "reward": 1, "status": "ok"}] * 3 +
                    [{"task": "mixed", "reward": r, "status": "ok"} for r in (0, 1, 0)] +
                    [{"task": "short", "reward": 0, "status": "ok"}] * 2)
            jl(Path(d) / "t.jsonl", rows)
            code, txt = run("eval_stats.py", Path(d) / "t.jsonl")
            self.assertEqual(code, 0, txt)
            self.assertIn("check task / grader: 1 tasks scored 0 on all of their >= 3 trials (ENG2-14-26): dead", txt)


class Integrity(unittest.TestCase):
    def check(self, mod):
        # GH1-20-217: record at start; same files on resume pass; a changed file is refused unless re-approved
        with tempfile.TemporaryDirectory() as d:
            binp, cfg = Path(d) / "arc-harness", Path(d) / "config.yaml"
            binp.write_bytes(b"v1"); cfg.write_text("a: 1", encoding="utf-8")
            run_dir = Path(d) / "run"; run_dir.mkdir()
            f1 = mod.integrity(run_dir, [str(binp), str(cfg)], False, False)
            self.assertTrue((run_dir / "integrity.json").exists())
            self.assertTrue(any(k.endswith(mod.RUN_SCRIPTS[0]) for k in f1))
            self.assertEqual(mod.integrity(run_dir, [str(binp), str(cfg)], True, False), f1)
            binp.write_bytes(b"v2")
            with self.assertRaises(SystemExit) as cm:
                mod.integrity(run_dir, [str(binp), str(cfg)], True, False)
            self.assertIn("arc-harness", str(cm.exception))
            mod.integrity(run_dir, [str(binp), str(cfg)], True, True)        # owner re-approves: accepted, recorded
            rec = json.loads((run_dir / "integrity.json").read_text(encoding="utf-8"))
            self.assertTrue(rec["reapproved"])
            mod.integrity(run_dir, [str(binp), str(cfg)], True, False)       # the new record is the new baseline

    def test_gaia_run(self):
        try:
            import pandas  # noqa: F401  gaia_run.py imports it at the top
        except ImportError:
            self.skipTest("pandas not installed")
        self.check(load_module("gaia/gaia_run.py", "gaia_run_t"))

    def test_tb4_sched(self):
        self.check(load_module("tb/tb4_sched.py", "tb4_sched_t"))

    def test_gaia_run_usage_of(self):
        # GH1-20-284: model and usage per row from the session's own record
        try:
            gr = load_module("gaia/gaia_run.py", "gaia_run_u")
        except ImportError:
            self.skipTest("pandas not installed")
        with tempfile.TemporaryDirectory() as d:
            jl(Path(d) / "trajectories" / "s.jsonl", [{"kind": "llm", "prompt_tokens": 10, "completion_tokens": 2,
                                                       "cached_tokens": 4, "model": "m1", "served_model": "m1-0425"},
                                                      {"kind": "llm", "prompt_tokens": 20, "completion_tokens": 3, "model": "m1"}])
            u = gr.usage_of(d, "s")
            self.assertEqual((u["llm_calls"], u["prompt_tokens"], u["completion_tokens"], u["cached_tokens"]), (2, 30, 5, 4))
            self.assertEqual((u["models"], u["served_models"]), (["m1"], ["m1-0425"]))
            self.assertIsNone(gr.usage_of(d, "nope"))


class AuditCases(unittest.TestCase):
    def test_audit(self):
        # GH1-20-231 duplicates / missing fields / missing file; GH1-20-239 truth inside the question
        with tempfile.TemporaryDirectory() as d:
            (Path(d) / "have.xlsx").write_bytes(b"x")
            jl(Path(d) / "metadata.jsonl", [
                {"task_id": "a", "Question": "How many moons does Mars have?", "Level": 1, "Final answer": "2", "file_name": ""},
                {"task_id": "b", "Question": "How  many moons does MARS have?", "Level": 1, "Final answer": "2", "file_name": ""},
                {"task_id": "c", "Question": "How many moons does Mars have ?", "Level": 1, "Final answer": "2", "file_name": ""},
                {"task_id": "d", "Question": "Is the capital Canberra or Sydney?", "Level": 1, "Final answer": "Canberra",
                 "file_name": ""},
                {"task_id": "e", "Question": "Sum the sheet.", "Level": 2, "Final answer": "", "file_name": "have.xlsx"},
                {"task_id": "f", "Question": "Read the slide.", "Level": 2, "Final answer": "7", "file_name": "gone.pptx"},
            ])
            ac = load_module("audit_cases.py", "audit_cases_t")
            rep = ac.audit(ac.load(Path(d) / "metadata.jsonl"), d)
            self.assertEqual(rep["dup_exact"], [("a", "b")])
            self.assertIn(("a", "c"), rep["dup_near"])
            self.assertEqual(rep["leak"], [("d", "Canberra")])
            self.assertEqual(rep["missing_fields"], [("e", "Final answer")])
            self.assertEqual(rep["missing_file"], [("f", "gone.pptx")])
            code, txt = run("audit_cases.py", Path(d) / "metadata.jsonl")
            self.assertEqual(code, 1, txt)


class StopHook(unittest.TestCase):
    """GH1-20-274: the judge path on known negatives (empty string, "I don't know", a confident wrong-form answer),
    with the model call mocked: no network."""

    @classmethod
    def setUpClass(cls):
        cls.h = load_module("gaia/gaia_stop_hook.py", "gaia_stop_hook_t")

    def hook(self, reply, judge=None, urlopen_text=None):
        with tempfile.TemporaryDirectory() as d:
            tp = Path(d) / "t.jsonl"
            jl(tp, [{"kind": "task", "text": "Answer ...\n\nQuestion: How many residents, in millions?"}])
            stdin = io.StringIO(json.dumps({"last_assistant_message": reply, "stop_hook_active": False,
                                            "transcript_path": str(tp)}))
            err = io.StringIO()
            calls = []
            patches = [mock.patch.object(sys, "stdin", stdin), mock.patch.object(sys, "stderr", err)]
            if judge is not None:
                def fake(q, a):
                    calls.append((q, a)); return judge
                patches.append(mock.patch.object(self.h, "judge_via_harness", fake))
            if urlopen_text is not None:
                def fake_open(req, timeout=None):
                    calls.append(json.loads(req.data))
                    return io.BytesIO(json.dumps({"content": urlopen_text}).encode())
                patches.append(mock.patch.object(self.h.urllib.request, "urlopen", fake_open))
            for p in patches:
                p.start()
            try:
                code = self.h.main()
            finally:
                for p in reversed(patches):
                    p.stop()
            return code, err.getvalue(), calls

    def test_final_answer(self):
        fa = self.h.final_answer
        self.assertIsNone(fa(""))
        self.assertIsNone(fa(None))
        self.assertIsNone(fa("I could not find it."))
        self.assertEqual(fa("FINAL ANSWER: "), "")
        self.assertEqual(fa("FINAL ANSWER: I don't know"), "I don't know")
        self.assertEqual(fa("draft FINAL ANSWER: 3\nmore\nFINAL ANSWER: **100 million**"), "100 million")

    def test_verdict(self):
        v = self.h.verdict
        self.assertEqual(v('{"ok": false, "reason": "Rule 4: digits"}'), (False, "Rule 4: digits"))
        self.assertEqual(v('Sure. {"ok": true}'), (True, ""))
        self.assertEqual(v(""), (True, ""))                 # fails open by design: a broken judge never blocks
        self.assertEqual(v("not json {oops}"), (True, ""))

    def test_empty_answer_goes_back_without_a_judge_call(self):
        for reply in ("", "FINAL ANSWER: ", "I could not find it."):
            code, err, calls = self.hook(reply, judge=(True, ""))
            self.assertEqual(code, 2, reply)
            self.assertIn("FINAL ANSWER: [your answer]", err)
            self.assertEqual(calls, [])

    def test_i_dont_know(self):
        code, err, calls = self.hook("FINAL ANSWER: I don't know",
                                     judge=(False, "Rule 1: a sentence where a number is asked"))
        self.assertEqual((code, len(calls)), (2, 3))       # three objections needed before it is sent back
        self.assertIn("[Answer-form check] Rule 1", err)
        self.assertEqual(calls[0][1], "I don't know")
        code, _, calls = self.hook("FINAL ANSWER: I don't know", judge=(True, ""))
        self.assertEqual((code, len(calls)), (0, 1))

    def test_confident_wrong_form_through_mocked_model(self):
        os.environ["GAIA_HOOK_MODEL"] = "judge-model"
        try:
            code, err, calls = self.hook("FINAL ANSWER: 100 million",
                                         urlopen_text='{"ok": false, "reason": "Rule 4: write 100000000 in digits"}')
        finally:
            os.environ.pop("GAIA_HOOK_MODEL")
        self.assertEqual(code, 2)
        self.assertIn("Rule 4", err)
        self.assertEqual(len(calls), 3)
        self.assertEqual(calls[0]["arc_model"], "judge-model")
        self.assertIn("100 million", calls[0]["messages"][1]["content"])

    def test_judge_model_warning(self):
        # GH1-20-200 / ENG1-04-07: make_cloud_config.py warns when the judge is the agent model, not otherwise
        try:
            import yaml
        except ImportError:
            self.skipTest("pyyaml not installed")
        self.assertEqual(self.h.HOOK_MODEL_DEFAULT, "qwen3.8-flash")    # make_cloud_config.py's default is the same
        with tempfile.TemporaryDirectory() as d:
            h = Path(d) / "arc" / "harness"; h.mkdir(parents=True)
            (h / "config.desktop.yaml").write_text(yaml.safe_dump({
                "models": [{"id": "qwen3.8-flash", "llm": {"model": "q", "base_url": "u"}},
                           {"id": "other", "llm": {"model": "o", "base_url": "u"}}],
                "llm": {}, "sandbox": {"backend": "native"}, "browser": {}, "web": {}, "budget": {}}), encoding="utf-8")
            env = {k: v for k, v in os.environ.items() if k not in ("GAIA_HOOK_MODEL", "GAIA_NO_HOOK")}
            env.update(HOME=d, USERPROFILE=d, PYTHONIOENCODING="utf-8")
            r = lambda *a, **e: subprocess.run([PY, str(BENCH / "gaia/make_cloud_config.py"), *a], capture_output=True,
                                               text=True, env=dict(env, **e))
            p = r("qwen3.8-flash")
            self.assertEqual(p.returncode, 0, p.stderr)
            self.assertIn("WARNING: the Stop-hook judge model (qwen3.8-flash) is the agent model", p.stderr)
            self.assertNotIn("WARNING", r("other").stderr)
            self.assertNotIn("WARNING", r("qwen3.8-flash", GAIA_HOOK_MODEL="other").stderr)


if __name__ == "__main__":
    unittest.main()
