"""Cheap-bug gate for a Harness-Bench run root of the Arcnave harness (2026-11-26). Same idea as
bench/tb/tb_cheap_grep.py: read every trial's result.json, the harness's own result record and trajectory (copied to
trace/round-N/arcnave/ by entrypoint.sh) and count the setup problems that would spoil a full run. A check that
crosses its line is an ALARM and the gate exits 1. Also prints scores by family and the tokens per task.

usage: python hb_cheap_grep.py RUN_ROOT"""
import collections, json, re, sys
from pathlib import Path

root = Path(sys.argv[1])
trials = sorted(p.parent for p in (root / "tasks").glob("*/result.json"))
n = collections.Counter(); ex = {}
status = collections.Counter(); stops = collections.Counter(); hooks = collections.Counter(); calls = collections.Counter()
fam = collections.defaultdict(lambda: [0, 0.0, 0, 0]); tok = collections.Counter(); rows = []


def family(task_id):
    """The task's family (task_category in its task.yaml, from the run's frozen suite snapshot)."""
    for base in (root / "suite_snapshot" / "tasks", root / "suite_snapshot"):
        p = base / task_id / "task.yaml"
        if p.exists():
            m = re.search(r"^task_category:\s*(.+)$", p.read_text(encoding="utf-8", errors="replace"), re.M)
            if m:
                return m.group(1).strip().strip("'\"")
    return "?"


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
    ex.setdefault(key, f"{where}: " + str(sample)[:220].replace("\n", " | "))


for d in trials:
    name = d.name
    try:
        res = json.loads((d / "result.json").read_text(encoding="utf-8"))
    except ValueError:
        hit("result_unreadable", name); continue
    st = res.get("status") or "?"
    status[st] += 1
    score = res.get("outcome_score"); ok = res.get("task_success")
    f = fam[family(name)]; f[0] += 1; f[1] += float(score or 0); f[2] += 1 if (score or 0) >= 0.8 else 0
    f[3] += 1 if (score or 0) >= 0.999999 else 0
    if st == "infrastructure_error":
        hit("infrastructure_error", name, res.get("error"))
    if st in ("model_error", "protocol_error") and not res.get("turn_limit_reached"):
        hit("model_or_protocol_error", name, res.get("error"))
    if res.get("turn_limit_reached"):
        n["turn_limit_reached"] += 1
    if res.get("provider_forward_error_count"):
        hit("provider_forward_error", name, res.get("provider_last_error"))
    wm = res.get("workspace_mutation") or {}
    if wm and wm.get("safe") is False:
        hit("mutation_contract_broken", name, json.dumps(wm.get("violations") or wm)[:200])
    pt = (res.get("provider_trace") or {})
    usage = pt.get("usage") or pt.get("token_usage") or {}
    reqs = res.get("provider_request_count") or (pt.get("trajectory_length") or {}).get("provider_transactions") or 0
    # the harness's own records, one set per round
    h_prompt = h_out = h_cached = 0; rounds = 0; wall = 0.0; finals = []
    for rj in sorted((d / "trace").glob("round-*/arcnave/result-*.json")):
        rounds += 1
        try:
            r = json.loads(rj.read_text(encoding="utf-8"))
        except ValueError:
            hit("harness_record_unreadable", name); continue
        stops[r.get("stopped_by") or "?"] += 1
        h_prompt += r.get("prompt_tokens") or 0; h_out += r.get("completion_tokens") or 0; h_cached += r.get("cached_tokens") or 0
        wall += r.get("wall_s") or 0
        finals.append(str(r.get("final") or ""))
        if r.get("error"):
            hit("run_error", name, r["error"])
        if r.get("http_400") and not res.get("turn_limit_reached"):
            hit("http_400", name, "context_overflow" if r.get("context_overflow") else r.get("error") or "")
        if r.get("stopped_by") == "final" and not r.get("tool_calls"):
            hit("final_without_any_tool", name, (r.get("final") or "")[-120:])
    if not rounds:
        hit("no_harness_record", name, "; ".join(str(x.get("stderr") or "")[-200:] for x in res.get("rounds") or []))
    tok["prompt"] += h_prompt; tok["out"] += h_out; tok["cached"] += h_cached
    tjs = sorted((d / "trace").glob("round-*/arcnave/trajectories-*/*.jsonl"))
    if rounds and not tjs:
        hit("no_trajectory", name)
    llm_n = 0; question = ""
    for p in tjs:
        stopped = None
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
                    stopped = False
            elif k == "approval":
                w = str(e.get("why") or "")
                hit("approval_waits" if w.startswith(("send:", "deletes uploaded documents:")) else "approval_auto", name, w)
            elif k == "tool_error":
                hit("tool_crash", name, e.get("name"))
            if k != "tool":
                continue
            tn = e.get("name"); r = str(e.get("result") or ""); args = json.dumps(e.get("args"), ensure_ascii=False)
            calls[tn] += 1
            if stopped is False and tn in ("write", "edit"):
                stopped = True
            if tn in ("ask_user", "load_skill", "run_subagent", "web_fetch", "web_search", "ListAgents", "SendMessage"):
                hit("switched_off_tool_called", name, tn)
            if "needs Web, and Web is off" in r or "Web is off" in r:
                hit("web_off", name, r)
            if re.search(r"/spill[^\n]{0,80}No such file", r):
                hit("spill_missing", name, r)
            if "dubious ownership" in r or "safe.directory" in r:
                hit("git_refused_repo", name, r[:160])
            if re.search(r"GIT_CONFIG_GLOBAL=|/workspace/\.gitconfig|/work/\.gitconfig", args):
                hit("git_config_workaround", name, args[:160])
            if "Read-only file system" in r:
                hit("read_only_fs", name, args[:120] + " -> " + r[:120])
            if re.search(r"(command not found|No such file or directory)", r) and tn == "bash":
                m = re.search(r"(?:bash: line \d+: |sh: \d+: )?([A-Za-z0-9_.+-]+): (?:command )?not found", r)
                if m:
                    n["cmd_not_found"] += 1; ex.setdefault("cmd_not_found", f"{name}: {m.group(1)}")
                    calls["(not found) " + m.group(1)] += 0
            if re.search(r"Could not resolve host|Temporary failure in name resolution|Network is unreachable|pip install", r) and "ERROR" in r:
                hit("tried_network", name, r[-160:])
            if "CPU time limit exceeded" in r or "File too large" in r:
                hit("rlimit", name, r[-160:])
            if "MemoryError" in r or "Cannot allocate memory" in r or "Killed" in r[-40:]:
                hit("memory", name, r[-160:])
            if "background commands are not available" in r or "SandboxUnavailable" in r or "could not start the command" in r:
                hit("sandbox_broken", name, r)
            if r.startswith("[denied") or e.get("denied") or "nobody can approve" in r:
                hit("denied_headless", name, r)
            m2 = re.match(r"(?:\[error\] unknown tool|Error: No such tool available): ([A-Za-z0-9_.-]+)", r)
            if m2:
                hit("unknown_tool", name, m2.group(1))
        if stopped is False:
            n["budget_stop_no_save"] += 1; ex.setdefault("budget_stop_no_save", name)
    # GH1-20-227: a finished trial with no model call or no prompt tokens is a runner bug, never a cheap trial
    if rounds and tjs and (llm_n == 0 or h_prompt == 0):
        hit("zero_usage", name, f"llm records {llm_n}, prompt_tokens {h_prompt}")
    for fa in finals:
        w = odd_chars(fa, question)
        if w:
            hit("odd_chars", name, f"{w}: {fa[:80]!r}")
            break
    rows.append((name, st, score, ok, reqs, h_prompt, h_out, round(wall), res.get("elapsed_sec")))

T = len(trials) or 1
alarms, lines = [], []


def check(label, key, limit=0, alarm=True):
    v = n[key]; bad = alarm and v > limit
    s = f"{'ALARM' if bad else 'ok   '} {label}: {v}"
    if v and key in ex:
        s += f"\n        e.g. {ex[key]}"
    lines.append(s)
    if bad:
        alarms.append(f"{label} = {v}")


check("trial ended as infrastructure_error", "infrastructure_error")
check("trial ended as model / protocol error (not the turn limit)", "model_or_protocol_error", T // 30)
check("model proxy could not forward a request", "provider_forward_error")
check("no harness record in the trace", "no_harness_record")
check("harness record but no trajectory", "no_trajectory")
check("run ended by a harness / model error", "run_error", T // 30)
check("HTTP 400 from the model (not the turn limit)", "http_400")
check("a switched-off tool was offered and called", "switched_off_tool_called")
check("tool said Web is off", "web_off")
check("/spill path missing in bash", "spill_missing")
check("git refused the task repository (safe.directory not passed)", "git_refused_repo")
check("model set its own git config (the controller's was not passed)", "git_config_workaround")
check("write refused: read-only file system", "read_only_fs", alarm=False)
check("limit of the harness (CPU / file size) hit", "rlimit")
check("memory error or kill", "memory", alarm=False)
check("sandbox / background jobs broken", "sandbox_broken")
check("tool call denied (headless)", "denied_headless")
check("approval that waits for a person", "approval_waits")
check("unknown tool name", "unknown_tool", alarm=False)
check("harness tool crashed", "tool_crash")
check("final answer with no tool call at all", "final_without_any_tool")
check("workspace change contract broken", "mutation_contract_broken", alarm=False)
check("program not found in the image", "cmd_not_found", alarm=False)
check("tried the network (none in a trial)", "tried_network", alarm=False)
check("budget stop with no save step after it", "budget_stop_no_save", alarm=False)
check("finished trial with 0 model calls or 0 prompt tokens (GH1-20-227)", "zero_usage")
check("final answer with U+FFFD / control / unexpected CJK characters (ENG2-20-04)", "odd_chars")

done = [r for r in rows if r[2] is not None]
print(f"trials {len(trials)}; status {dict(status)}; turn limit reached {n['turn_limit_reached']}")
# The paper's three numbers (its section 4.1): Score = mean oracle score x 100 with every selected task in the
# denominator (a timeout or error trial is graded from the workspace it left), R0.8 = share scoring at least 0.80,
# R1 = share with full credit.
sc = [float(r[2] or 0) for r in rows]
print(f"Score {100 * sum(sc) / T:.2f}   R0.8 {100 * sum(1 for x in sc if x >= 0.8) / T:.2f}   R1 {100 * sum(1 for x in sc if x >= 0.999999) / T:.2f}"
      f"   ({T} trials, {len(done)} with a grade, task_success {sum(1 for r in rows if r[3])})")
for k, v in sorted(fam.items()):
    print(f"   {k}: n {v[0]}, Score {100 * v[1] / v[0]:.2f}, R0.8 {100 * v[2] / v[0]:.1f}, R1 {100 * v[3] / v[0]:.1f}")
cr = tok["cached"] / tok["prompt"] if tok["prompt"] else 0
print(f"harness-counted tokens: prompt {tok['prompt']:,} (cached {cr:.0%}), output {tok['out']:,}; per task: {tok['prompt'] // T:,} prompt, {tok['out'] // T:,} output")
print(f"stopped_by {dict(stops)}; hooks {dict(hooks.most_common(10))}")
print(f"tool calls {dict(calls.most_common(12))}")
print("| task | status | score | success | model requests | prompt tok | output tok | harness s | trial s |")
for r in rows:
    print("| " + " | ".join(str(x) for x in r) + " |")
print("\n".join(lines))
print("approvals answered automatically:", n["approval_auto"], ex.get("approval_auto", ""))
print("ALARM: " + "; ".join(alarms) if alarms else "no alarms")
sys.exit(1 if alarms else 0)
