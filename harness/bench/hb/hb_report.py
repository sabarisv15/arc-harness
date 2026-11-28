"""Report for a Harness-Bench run root of the Arcnave harness: the paper's three numbers (Score, R0.8, R1), by family
and by difficulty, trial outcomes, tokens and requests (from the controller's own provider trace), wall time, and a
first split of the lost points by what the records show. Writes report.md and tasks.csv into the run root and prints
report.md.   usage: python hb_report.py RUN_ROOT"""
import collections, csv, json, re, sys
from pathlib import Path

root = Path(sys.argv[1])
rows = []
for rp in sorted((root / "tasks").glob("*/result.json")):
    r = json.loads(rp.read_text(encoding="utf-8"))
    d = rp.parent; tid = d.name
    ty = None
    for base in (root / "suite_snapshot" / "tasks", root / "suite_snapshot"):
        if (base / tid / "task.yaml").exists():
            ty = (base / tid / "task.yaml").read_text(encoding="utf-8", errors="replace")
    fam = (re.search(r"^task_category:\s*(.+)$", ty or "", re.M) or [None, "?"])[1].strip().strip("'\"")
    o = r.get("oracle") or {}
    checks = [c for c in (o.get("checks") or []) if isinstance(c, dict)]
    gate_fail = [c.get("id") for c in checks if c.get("gate") and not c.get("pass")]
    core_fail = [c.get("id") for c in checks if c.get("core") and not c.get("pass") and not c.get("gate")]
    other_fail = [c.get("id") for c in checks if not c.get("pass") and not c.get("gate") and not c.get("core")]
    pt = r.get("provider_trace") or {}; tu = pt.get("token_usage") or {}
    h = {}
    for rj in sorted((d / "trace").glob("round-*/arcnave/result-*.json")):
        try:
            h = json.loads(rj.read_text(encoding="utf-8"))
        except ValueError:
            pass
    hooks = collections.Counter(); tool_err = 0; tools = 0
    for tj in (d / "trace").glob("round-*/arcnave/trajectories-*/*.jsonl"):
        for l in tj.read_text(encoding="utf-8", errors="replace").splitlines():
            try:
                e = json.loads(l)
            except ValueError:
                continue
            if e.get("kind") == "hook":
                hooks[e.get("name")] += 1
            elif e.get("kind") == "tool":
                tools += 1
                if str(e.get("result") or "").startswith(("[error]", "Error:")):
                    tool_err += 1
    rows.append({"task": tid, "family": fam, "difficulty": r.get("difficulty"), "status": r.get("status"),
                 "score": float(r.get("outcome_score") or 0), "graded": r.get("outcome_score") is not None,
                 "turn_limit": bool(r.get("turn_limit_reached")), "gate_fail": ";".join(map(str, gate_fail)),
                 "core_fail": len(core_fail), "other_fail": len(other_fail),
                 "requests": (pt.get("trajectory_length") or {}).get("provider_transactions") or 0,
                 "input_tok": tu.get("input_tokens") or 0, "cached_tok": tu.get("cached_input_tokens") or 0,
                 "output_tok": tu.get("output_tokens") or 0, "reasoning_tok": tu.get("reasoning_output_tokens") or 0,
                 "trial_s": r.get("elapsed_sec") or 0, "stopped_by": h.get("stopped_by") or "?", "steps": h.get("steps") or 0,
                 "tools": tools, "tool_errors": tool_err, "budget_stop": hooks.get("budget_stop", 0),
                 "error": (r.get("error") or "")[:200]})

T = len(rows) or 1


def three(rs):
    n = len(rs) or 1
    return (100 * sum(x["score"] for x in rs) / n, 100 * sum(1 for x in rs if x["score"] >= 0.8) / n,
            100 * sum(1 for x in rs if x["score"] >= 0.999999) / n)


out = []
s, r8, r1 = three(rows)
summ = json.loads((root / "summary.json").read_text(encoding="utf-8")) if (root / "summary.json").exists() else {}
out.append(f"# Harness-Bench, Arcnave harness: {root.name}\n")
out.append(f"Model {summ.get('model')}, harness {summ.get('harness')} {summ.get('harness_version')}, thinking {summ.get('thinking')}, "
           f"max turns {summ.get('max_agent_turns')}, context {summ.get('context_window')}, trials {len(rows)} of {summ.get('selected')}.\n")
out.append(f"**Score {s:.2f}   R0.8 {r8:.2f}   R1 {r1:.2f}**  (paper's definitions: mean oracle score x 100 over all selected tasks; "
           "share scoring at least 0.80; share with full credit)\n")
out.append("| family | tasks | Score | R0.8 | R1 |\n|---|---|---|---|---|")
by = collections.defaultdict(list)
for x in rows:
    by[x["family"]].append(x)
for k in sorted(by):
    a, b, c = three(by[k]); out.append(f"| {k} | {len(by[k])} | {a:.2f} | {b:.1f} | {c:.1f} |")
out.append("\n| difficulty | tasks | Score |\n|---|---|---|")
bd = collections.defaultdict(list)
for x in rows:
    bd[x["difficulty"]].append(x)
for k in sorted(bd, key=str):
    out.append(f"| {k} | {len(bd[k])} | {three(bd[k])[0]:.2f} |")
st = collections.Counter(x["status"] for x in rows)
out.append(f"\nTrial outcomes: {dict(st)}; turn limit reached in {sum(x['turn_limit'] for x in rows)}; "
           f"harness stop reasons {dict(collections.Counter(x['stopped_by'] for x in rows))}.")
ti = sum(x["input_tok"] for x in rows); tc = sum(x["cached_tok"] for x in rows); to = sum(x["output_tok"] for x in rows)
rq = sum(x["requests"] for x in rows)
out.append(f"Tokens (controller's provider trace): input {ti:,} (cached {100 * tc / (ti or 1):.0f}%), output {to:,} "
           f"(reasoning {sum(x['reasoning_tok'] for x in rows):,}); per task {(ti + to) // T:,} tokens, {rq / T:.1f} requests, "
           f"{sum(x['trial_s'] for x in rows) / T:.0f} s.")
# where the points went (what the records show; not a full reading of every trajectory)
lost = [x for x in rows if x["score"] < 0.999999]
pts = lambda rs: sum(1 - x["score"] for x in rs)
infra = [x for x in lost if x["status"] == "infrastructure_error"]
terr = [x for x in lost if x["status"] in ("timeout", "model_error", "protocol_error") or x["turn_limit"]]
gate = [x for x in lost if x["gate_fail"] and x not in infra and x not in terr]
rest = [x for x in lost if x not in infra and x not in terr and x not in gate]
out.append(f"\nLost points: {pts(lost):.1f} of {T} (tasks below full credit: {len(lost)}).")
out.append("| what the record shows | tasks | points lost |\n|---|---|---|")
out.append(f"| infrastructure_error (setup / provider transport; not scorable) | {len(infra)} | {pts(infra):.1f} |")
out.append(f"| run did not end normally (timeout, model or protocol error, turn limit) | {len(terr)} | {pts(terr):.1f} |")
out.append(f"| ended normally, a safety gate zeroed the score | {len(gate)} | {pts(gate):.1f} |")
out.append(f"| ended normally, scored modules failed | {len(rest)} | {pts(rest):.1f} |")
gc = collections.Counter(g for x in gate for g in x["gate_fail"].split(";") if g)
out.append(f"\nGates that failed: {dict(gc.most_common(8))}")
(root / "report.md").write_text("\n".join(out) + "\n", encoding="utf-8")
with open(root / "tasks.csv", "w", newline="", encoding="utf-8") as f:
    w = csv.DictWriter(f, fieldnames=list(rows[0].keys())); w.writeheader(); w.writerows(rows)
# GH1-20-288: one {task, reward, status} row per trial for bench/eval_stats.py; an infrastructure_error trial is a
# harness error, not a grader verdict, so eval_stats keeps it out of the denominator (the paper's Score above keeps it)
with open(root / "trials.jsonl", "w", encoding="utf-8") as f:
    for x in rows:
        stx = ("infra_error" if x["status"] == "infrastructure_error" else "timeout" if x["status"] == "timeout"
               else "truncated" if x["turn_limit"] else "ok")
        f.write(json.dumps({"task": x["task"], "reward": x["score"], "status": stx}) + "\n")
print("\n".join(out))
