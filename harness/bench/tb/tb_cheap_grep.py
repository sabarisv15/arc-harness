"""Cheap-bug gate for a Terminal-Bench job (Harbor jobs dir), Rust harness, 2026-11-26. Same idea as
bench/gaia/cheap_grep.py: every check is a cheap bug an earlier run hit (apps/docs/21-benchmark-diagnosis.md section 3,
B1-B9, and the fixes made after the TB 2.1 runs); a check that crosses its line is an ALARM and the gate exits 1.

usage: python tb_cheap_grep.py JOB_DIR"""
import collections, json, re, sys
from pathlib import Path

job = Path(sys.argv[1])
# one Harbor job with many trials, or (tb4_sched.py: one job per task and attempt) a folder of such jobs
_dirs = [d for d in job.iterdir() if d.is_dir()]
trials = sorted(d for d in _dirs + [x for j in _dirs for x in j.iterdir() if x.is_dir()] if (d / "agent").exists())
n = collections.Counter(); ex = {}
stops = collections.Counter(); rewards = {}; excs = collections.Counter(); calls = collections.Counter()
hooks = collections.Counter(); mods = collections.Counter(); cmds = collections.Counter(); work = collections.Counter()
tok = {"prompt": 0, "cached": 0, "out": 0}
# ENG2-20-04: output corruption (wrong-language characters, U+FFFD, control characters) in a final answer
CJK = re.compile(r"[぀-ヿ㐀-䶿一-鿿가-힯豈-﫿]")
CTRL = re.compile(r"[\x00-\x08\x0b\x0c\x0e-\x1f\x7f-\x9f]")


def odd_chars(ans, question):
    why = []
    if "�" in ans:
        why.append("U+FFFD")
    if CTRL.search(ans):
        why.append("control character")
    if CJK.search(ans) and not CJK.search(question or ""):
        why.append("CJK, none in the question")
    return why


def hit(key, where, sample=""):
    n[key] += 1
    ex.setdefault(key, f"{where}: " + str(sample)[:200].replace("\n", " | "))


for d in trials:
    name = d.name.split("__")[0]
    a = d / "agent"
    setup = (a / "arcnave_setup.txt").read_text(encoding="utf-8", errors="replace") if (a / "arcnave_setup.txt").exists() else ""
    m = re.search(r"WORK=(\w+)", setup)
    work[m.group(1) if m else "?"] += 1
    if "HARNESS_OK" not in setup:
        hit("harness_not_started", name, setup[-200:])
    rp = a / "arcnave_result.json"
    res = {}
    if rp.exists():
        try:
            res = json.loads(rp.read_text(encoding="utf-8"))
        except ValueError:
            hit("result_unreadable", name)
    else:
        hit("no_result_record", name)
    sb = res.get("stopped_by") or "?"
    stops[sb] += 1
    if res.get("error"):
        hit("run_error", name, res["error"])
    if res.get("http_400"):
        hit("http_400", name, "context_overflow" if res.get("context_overflow") else "")
    if rp.exists() and not res.get("deadline_s"):
        hit("no_deadline", name)
    tok["prompt"] += res.get("prompt_tokens") or 0; tok["cached"] += res.get("cached_tokens") or 0; tok["out"] += res.get("completion_tokens") or 0
    rw = d / "verifier" / "reward.txt"
    if rw.exists():
        rewards[name] = rw.read_text().strip()
    else:
        hit("no_reward", name)
    for f in ("exception.txt",):
        if (d / f).exists():
            t = (d / f).read_text(encoding="utf-8", errors="replace")
            last = [l for l in t.strip().splitlines() if l.strip()][-1] if t.strip() else ""
            excs[re.sub(r"[0-9.]+ seconds", "N seconds", last)[:90]] += 1
    tj = sorted((a / "arcnave_data" / "trajectories").glob("*.jsonl")) if (a / "arcnave_data" / "trajectories").exists() else []
    if rp.exists() and not tj:
        hit("no_trajectory", name)
    first_ls = True; tools_n = 0; wrote_after_stop = None; llm_n = 0; question = ""
    for p in tj[:1]:
        for l in p.read_text(encoding="utf-8", errors="replace").splitlines():
            try:
                e = json.loads(l)
            except ValueError:
                continue
            k = e.get("kind")
            if k == "llm":
                llm_n += 1
            elif k == "task" and not question:
                question = str(e.get("text") or "")
            if k == "hook":
                hooks[e.get("name")] += 1
                if e.get("name") == "budget_stop":
                    wrote_after_stop = False
            elif k == "approval":
                w = str(e.get("why") or "")
                hit("approval_waits" if w.startswith(("send:", "deletes uploaded documents:")) else "approval_auto", name, w)
            elif k == "tool_error":
                hit("tool_crash", name, e.get("name"))
            if k != "tool":
                continue
            tools_n += 1
            tn = e.get("name"); r = str(e.get("result") or ""); args = json.dumps(e.get("args"), ensure_ascii=False)
            calls[tn] += 1
            if wrote_after_stop is False and tn in ("write", "edit"):
                wrote_after_stop = True
            if tn == "ask_user":
                hit("ask_user_offered", name, args)
            if tn == "bash" and first_ls and re.search(r"\b(ls|find)\b[^|;&]*\s/work/?(\s|\"|$)", args):
                first_ls = False
                if re.search(r"/work -> /|^/work\s*$", r.strip().splitlines()[0] if r.strip() else "") and len(r.strip().splitlines()) <= 2:
                    hit("bare_work_link_listing", name, r)
            if "needs Web, and Web is off" in r or "Web is off" in r:
                hit("web_off", name, r)
            if re.search(r"/spill[^\n]{0,80}No such file", r):
                hit("spill_missing", name, r)
            if "CPU time limit exceeded" in r or "exit 152" in r[-60:]:
                hit("rlimit_cpu", name, r[-200:])
            if "MemoryError" in r or "Cannot allocate memory" in r:
                hit("memory_error", name, r[-200:])
            if "File too large" in r:
                hit("rlimit_fsize", name, r)
            if "background commands are not available" in r or "SandboxUnavailable" in r or "could not start the command" in r:
                hit("sandbox_broken", name, r)
            if r.startswith("[denied") or e.get("denied") or "nobody can approve" in r:
                hit("denied_headless", name, r)
            if tn == "read" and r.startswith("[error]") and "poppler-utils" in r:
                hit("read_pdf_no_poppler", name, r)
            if "certificate verify failed" in r and tn in ("web_fetch",):
                hit("harness_tls", name, r)
            m2 = re.match(r"\[error\] unknown tool: ([A-Za-z0-9_.-]+)", r)
            if m2 and m2.group(1) in ("read", "write", "edit", "grep", "glob", "bash", "web_fetch"):
                hit("base_tool_unknown", name, m2.group(1))
    # GH1-20-227: a finished trial with no model call or no prompt tokens is a runner bug, never a cheap trial
    if res and tj and (llm_n == 0 or not res.get("prompt_tokens")):
        hit("zero_usage", name, f"llm records {llm_n}, prompt_tokens {res.get('prompt_tokens')}")
    w = odd_chars(str(res.get("final") or ""), question)
    if w:
        hit("odd_chars", name, f"{w}: {str(res.get('final'))[:80]!r}")
    if sb == "final" and tools_n == 0 and rp.exists():
        hit("final_without_any_tool", name, (res.get("final") or "")[-120:])
    if wrote_after_stop is False:
        n["budget_stop_no_save"] += 1; ex.setdefault("budget_stop_no_save", name)

T = len(trials) or 1
alarms, lines = [], []


def check(label, value, alarm, before, key=None):
    tag = "ALARM" if alarm else "ok   "
    s = f"{tag} {label}: {value}   [before: {before}]"
    if key and n[key]:
        s += f"\n        e.g. {ex.get(key)}"
    lines.append(s)
    if alarm:
        alarms.append(f"{label} = {value}")


check("harness did not start in the container", n["harness_not_started"], n["harness_not_started"] > 0, "new: static binary", "harness_not_started")
check("trial with no result record", n["no_result_record"], n["no_result_record"] > 0,
      "B6: 4 trials lost their record on a Harbor kill", "no_result_record")
check("trial with a result but no trajectory", n["no_trajectory"], n["no_trajectory"] > 0, "B6", "no_trajectory")
check("run ended by a harness / model error", n["run_error"], n["run_error"] > max(0, T // 30), "-", "run_error")
check("HTTP 400 from the model (context overflow?)", n["http_400"], n["http_400"] > 0, "27B runs: window overflow", "http_400")
check("no deadline passed to the harness", n["no_deadline"], n["no_deadline"] > 0, "old bundles had no --deadline-s", "no_deadline")
check("first listing of /work shows only a link", n["bare_work_link_listing"], n["bare_work_link_listing"] > 0,
      "B2: 171 WB/JB trials", "bare_work_link_listing")
check("web tool said Web is off", n["web_off"], n["web_off"] > 0, "TB raman-fitting", "web_off")
check("/spill path missing in bash", n["spill_missing"], n["spill_missing"] > 0, "11 of 89 TB tasks", "spill_missing")
check("CPU limit killed a program", n["rlimit_cpu"], n["rlimit_cpu"] > 0, "B5: feal-linear at 300.2 s", "rlimit_cpu")
check("memory error (check against the task's own limit)", n["memory_error"], False, "B5: 4 GB MemoryError", "memory_error")
check("file-size limit hit", n["rlimit_fsize"], n["rlimit_fsize"] > 0, "B5", "rlimit_fsize")
check("ask_user was offered and called", n["ask_user_offered"], n["ask_user_offered"] > 0, "configure-git-webserver r1", "ask_user_offered")
check("approval that waits for a person", n["approval_waits"], n["approval_waits"] > 0, "always_ask in headless runs", "approval_waits")
check("tool call denied (headless)", n["denied_headless"], n["denied_headless"] > 0, "-", "denied_headless")
check("sandbox / background jobs broken", n["sandbox_broken"], n["sandbox_broken"] > 0, "bwrap had no background jobs", "sandbox_broken")
check("read tool could not open a PDF (no poppler in the container)", n["read_pdf_no_poppler"], n["read_pdf_no_poppler"] > 0,
      "TB 4.0 smoke 2026-11-26: music-harmony x2", "read_pdf_no_poppler")
check("final answer with no tool call at all", n["final_without_any_tool"], n["final_without_any_tool"] > 0,
      "B3: gpt2-codegolf r1 'undefined', 0 tool calls", "final_without_any_tool")
check("finished trial with 0 model calls or 0 prompt tokens (GH1-20-227)", n["zero_usage"], n["zero_usage"] > 0,
      "new 2026-11-28", "zero_usage")
check("final answer with U+FFFD / control / unexpected CJK characters (ENG2-20-04)", n["odd_chars"], n["odd_chars"] > 0,
      "-", "odd_chars")
check("budget stop with no save step after it", n["budget_stop_no_save"], False, "B7: chess-best-move r3 (the model may have saved before)", "budget_stop_no_save")
check("a base tool is 'unknown'", n["base_tool_unknown"], n["base_tool_unknown"] > 0, "-", "base_tool_unknown")
check("harness tool crashed", n["tool_crash"], n["tool_crash"] > 0, "-", "tool_crash")
check("trial without a reward file", n["no_reward"], n["no_reward"] > max(1, T // 20), "verifier crashes (qemu apt 404)", "no_reward")

passed = sum(1 for v in rewards.values() if v.strip() in ("1", "1.0"))
print(f"trials {len(trials)}; rewards: {passed} passed of {len(rewards)} graded; /work is {dict(work)}")
print(f"stopped_by {dict(stops)}; hooks {dict(hooks.most_common(10))}")
cr = tok["cached"] / tok["prompt"] if tok["prompt"] else 0
print(f"tokens: prompt {tok['prompt']:,} (cached {cr:.0%}), output {tok['out']:,}; tool calls {dict(calls.most_common(10))}")
print(f"Harbor exceptions: {dict(excs) or 0}")
print("\n".join(lines))
print("approvals answered automatically:", n["approval_auto"], ex.get("approval_auto", ""))
print("ALARM: " + "; ".join(alarms) if alarms else "no alarms")
sys.exit(1 if alarms else 0)
