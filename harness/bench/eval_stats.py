"""Benchmark statistics, P0-E (2026-11-28). Every number this prints comes from a rule in the 2026-11-27 recount
(docs/reference/anthropic-rules/recount-20261127/applies/priorities.csv, features eval-statistics, eval-baseline,
eval-infra-confounds); the rule id is next to each step below. Written from the rules; no code was copied.

usage:
  python eval_stats.py RUN                 one run: score with its standard error and 95% CI, pass@k / pass^k
  python eval_stats.py RUN_A RUN_B         two runs: also the paired difference on the shared tasks

RUN is a Harbor jobs folder (one trial folder per task attempt, verifier/reward.txt; tb4_sched.py layout too) or a
.jsonl file with one row per trial: {"task": ..., "reward": 0..1, "status": "ok" | "infra_error" | "timeout" |
"truncated"} (GAIA / Harness-Bench results converted to rows).
"""
import json
import math
import random
import re
import sys
from collections import defaultdict
from pathlib import Path


def load(path):
    p = Path(path)
    rows = []
    if p.is_file():
        for line in p.read_text(encoding="utf-8").splitlines():
            if line.strip():
                r = json.loads(line)
                rows.append({"task": str(r["task"]), "reward": float(r.get("reward") or 0), "status": r.get("status", "ok")})
        return rows
    dirs = [d for d in p.iterdir() if d.is_dir()]
    trials = sorted(d for d in dirs + [x for j in dirs for x in j.iterdir() if x.is_dir()] if (d / "agent").exists())
    for d in trials:
        task = d.name.split("__")[0]
        rw = d / "verifier" / "reward.txt"
        res = {}
        rp = d / "agent" / "arcnave_result.json"
        if rp.exists():
            try:
                res = json.loads(rp.read_text(encoding="utf-8"))
            except ValueError:
                pass
        exc = (d / "exception.txt").read_text(encoding="utf-8", errors="replace") if (d / "exception.txt").exists() else ""
        # GH1-20-246 / GH1-20-247 / GH1-20-253 / ENG2-16-03: infra failures, timeouts and truncation are classed, not
        # scored as a wrong answer among real ones
        if not rw.exists():
            status, reward = "infra_error", 0.0
        else:
            try:
                reward = float(rw.read_text().strip() or 0)
            except ValueError:
                reward = 0.0
            status = "ok"
            if re.search(r"TimeoutError|timed out|AgentTimeout", exc):
                status = "timeout"
            elif res.get("context_overflow") or res.get("stopped_by") == "length":
                status = "truncated"
        rows.append({"task": task, "reward": reward, "status": status})
    return rows


def comb(n, k):
    return math.comb(n, k) if 0 <= k <= n else 0


def per_task(rows, scored_only):
    by = defaultdict(list)
    for r in rows:
        if scored_only and r["status"] == "infra_error":
            continue
        by[r["task"]].append(r["reward"])
    return by


def summary(name, rows):
    by_all = per_task(rows, False)
    by = per_task(rows, True)
    n_err = sum(1 for r in rows if r["status"] == "infra_error")
    n_to = sum(1 for r in rows if r["status"] == "timeout")
    n_tr = sum(1 for r in rows if r["status"] == "truncated")
    # ENG2-19-05: each task's score is the mean over its trials; ENG2-19-03: the SE is clustered on the task (the unit
    # of randomisation), i.e. computed over the per-task means
    means = [sum(v) / len(v) for v in by.values() if v]
    n = len(means)
    m = sum(means) / n if n else 0.0
    sem = math.sqrt(sum((x - m) ** 2 for x in means) / (n - 1) / n) if n > 1 else float("nan")
    trials = [len(v) for v in by.values()]
    k_min = min(trials) if trials else 0
    print(f"== {name}: {len(rows)} trials, {len(by_all)} tasks, {k_min}-{max(trials) if trials else 0} trials per task")
    # ENG2-19-01 / ENG2-19-02: score with its standard error and 95% CI
    print(f"   score {100 * m:.1f} %  SEM {100 * sem:.1f} pp  95% CI {100 * (m - 1.96 * sem):.1f} to {100 * (m + 1.96 * sem):.1f}")
    # ENG2-16-03 / GH1-20-246: infra error rate on its own; GH1-20-253: timeouts as timeouts
    print(f"   infra errors {n_err} ({100 * n_err / max(1, len(rows)):.1f} % of trials, left out of the score), "
          f"timeouts {n_to}, truncated {n_tr}")
    # ENG2-14-22: pass@k = at least one of k succeeds, pass^k = all k succeed (unbiased estimates from n trials, c passes)
    for k in sorted({1, 3, k_min} - {0}):
        if k > k_min:
            continue
        at, hat = [], []
        for v in by.values():
            nn, c = len(v), sum(1 for x in v if x >= 1.0)
            at.append(1 - comb(nn - c, k) / comb(nn, k))
            hat.append(comb(c, k) / comb(nn, k))
        print(f"   pass@{k} {100 * sum(at) / len(at):.1f} %   pass^{k} {100 * sum(hat) / len(hat):.1f} %")
    if k_min < 3:
        # ENG2-14-02, CC2-15-9: one run of a non-deterministic agent says little; GH1-20-326: single-run reads are
        # pass/fail evidence, not rankings
        print("   note: fewer than 3 trials per task; read this as pass/fail evidence, not a ranking (ENG2-14-02, GH1-20-326)")
    # ENG2-14-26 / GH1-20-235: 0 % on every trial of a task (3 or more) usually means a broken task or grader
    zero = sorted(t for t, v in by.items() if len(v) >= 3 and all(x == 0 for x in v))
    if zero:
        print(f"   check task / grader: {len(zero)} tasks scored 0 on all of their >= 3 trials (ENG2-14-26): {', '.join(zero)}")
    # GH1-20-275: noise floor of a pass rate ~ 1/sqrt(n * R)
    if n:
        print(f"   noise floor ~ {100 / math.sqrt(n * max(1, k_min)):.1f} pp (1/sqrt(tasks x trials), GH1-20-275)")
    return {t: sum(v) / len(v) for t, v in by.items() if v}


def paired(a, b, name_a, name_b, seed=7):
    shared = sorted(set(a) & set(b))
    if len(shared) < 2:
        print("== paired: fewer than 2 shared tasks")
        return
    d = [b[t] - a[t] for t in shared]
    n = len(d)
    md = sum(d) / n
    se = math.sqrt(sum((x - md) ** 2 for x in d) / (n - 1) / n)
    xa, xb = [a[t] for t in shared], [b[t] for t in shared]
    ma, mb = sum(xa) / n, sum(xb) / n
    va, vb = sum((x - ma) ** 2 for x in xa), sum((x - mb) ** 2 for x in xb)
    corr = sum((x - ma) * (y - mb) for x, y in zip(xa, xb)) / math.sqrt(va * vb) if va and vb else float("nan")
    rnd = random.Random(seed)
    boots = sorted(sum(rnd.choice(d) for _ in range(n)) / n for _ in range(5000))
    # ENG2-19-07 / ENG2-19-08: paired difference on shared tasks, its SE, CI and the score correlation
    print(f"== paired ({name_b} minus {name_a}) on {n} shared tasks")
    print(f"   difference {100 * md:+.1f} pp  SE {100 * se:.1f}  95% CI {100 * (md - 1.96 * se):+.1f} to {100 * (md + 1.96 * se):+.1f}"
          f"  (bootstrap {100 * boots[124]:+.1f} to {100 * boots[4874]:+.1f})  correlation {corr:.2f}")
    print(f"   tasks up {sum(1 for x in d if x > 0)}, down {sum(1 for x in d if x < 0)}, same {sum(1 for x in d if x == 0)}")
    # ENG2-19-09 / ENG2-19-10: the smallest difference this comparison can detect (80 % power, two-sided 5 %)
    print(f"   smallest detectable difference at 80 % power ~ {100 * 2.8 * se:.1f} pp (ENG2-19-09)")
    if abs(md) < 0.03:
        # ENG2-16-13: distrust gaps under about 3 pp until setups are matched
        print("   note: under 3 pp; not a difference to act on until the setups are matched (ENG2-16-13)")


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    ra = load(sys.argv[1])
    a = summary(sys.argv[1], ra)
    if len(sys.argv) == 3:
        b = summary(sys.argv[2], load(sys.argv[2]))
        paired(a, b, Path(sys.argv[1]).name, Path(sys.argv[2]).name)
