"""Score GAIA results the way the official GAIA leaderboard scorer does (gaia-benchmark/leaderboard scorer.py,
question_scorer): a numeric truth is compared as a number after removing $, % and commas; a truth with "," or ";" is a
list compared element by element (numbers as numbers, strings normalised); any other truth is a string compared after
lower-casing and removing spaces and punctuation. Written from that logic, not copied.
Tokens per task come from the harness's own trajectory of each session.

usage: python gaia_score.py OUT_DIR HARNESS_DATA_DIR      writes report.md and trials.jsonl (for eval_stats.py)
       python gaia_score.py --selftest [METADATA]           oracle and null baselines through score(), no model call

OUT_DIR/bench_hunt.jsonl (written by cheap_grep.py) lists sessions that searched for the benchmark itself; when it is
there the report adds a score with those passes counted wrong.
"""
import json, re, string, sys
from pathlib import Path


def norm_num(x):
    for ch in ("$", "%", ","):
        x = x.replace(ch, "")
    try:
        return float(x.strip())
    except ValueError:
        return None


def norm_str(x, punct=True):
    x = re.sub(r"\s", "", x).lower()
    return x.translate(str.maketrans("", "", string.punctuation)) if punct else x


def is_num(x):
    try:
        float(x); return True
    except ValueError:
        return False


def score(ans, truth):
    ans, truth = str(ans or ""), str(truth)
    if is_num(truth):
        v = norm_num(ans)
        return v is not None and v == float(truth)
    if any(s in truth for s in ",;"):
        ga, gt = re.split(r"[,;]", ans), re.split(r"[,;]", truth)
        if len(ga) != len(gt):
            return False
        for a, t in zip(ga, gt):
            if is_num(t):
                if norm_num(a) != float(t):
                    return False
            elif norm_str(a, punct=False) != norm_str(t, punct=False):
                return False
        return True
    return norm_str(ans) == norm_str(truth)


def tokens(hdata, sid):
    p = Path(hdata) / "trajectories" / f"{sid}.jsonl"
    if not p.exists():
        p = Path(hdata) / "trajectories" / f"{sid}-g0.jsonl"
    t = {"calls": 0, "input": 0, "cached": 0, "output": 0}
    if p.exists():
        for l in p.read_text(encoding="utf-8").splitlines():
            r = json.loads(l)
            if r.get("kind") == "llm":
                t["calls"] += 1; t["input"] += r.get("prompt_tokens", 0)
                t["cached"] += r.get("cached_tokens") or 0; t["output"] += r.get("completion_tokens", 0)
    return t


CASES = ["17", "0.1777", "$1,000", "3.5%", "Paris", "St. Petersburg", "b, e", "3, 7, 12", "Kelly; Quinn", "a,b;c",
         "The Last Voyage", "INT. THE CASTLE - DAY", "0", "1.0e3", "2, apple pie"]


def selftest(meta=None):
    """GH1-20-221 / GH1-20-258: before a paid run, push an oracle (the truth as the answer, ~100%) and a null (empty
    answer, ~0%) through the scorer. With METADATA (GAIA metadata.parquet or .jsonl) every real truth is used too."""
    truths = list(CASES)
    if meta:
        if str(meta).endswith(".parquet"):
            import pandas as pd                    # already a bench dependency (gaia_run.py)
            truths += [str(x) for x in pd.read_parquet(meta)["Final answer"]]
        else:
            truths += [str(json.loads(l).get("Final answer")) for l in Path(meta).read_text(encoding="utf-8").splitlines() if l.strip()]
    bad_oracle = [t for t in truths if not score(t, t)]
    bad_null = [t for t in truths if score("", t)]
    print(f"selftest: {len(truths)} truths; oracle {len(truths) - len(bad_oracle)}/{len(truths)} "
          f"({100 * (1 - len(bad_oracle) / len(truths)):.1f} %), null {len(bad_null)}/{len(truths)} "
          f"({100 * len(bad_null) / len(truths):.1f} %)")
    for t in bad_oracle[:20]:
        print("   oracle fails on truth", repr(t))
    for t in bad_null[:20]:
        print("   empty answer passes on truth", repr(t))
    return 1 if bad_oracle or bad_null else 0


def trial_rows(rows, flagged=()):
    """GH1-20-288: one {task, reward, status} row per result in eval_stats.py's format. A row the driver did not get
    back (HTTP status != 200 or an error) is a harness error, not a wrong answer: status infra_error keeps it out of
    eval_stats' denominator. ENG2-17-10: a pass flagged for benchmark hunting carries "hunt": true."""
    out = []
    for r in rows:
        infra = r.get("status") != 200 or bool(r.get("error"))
        t = {"task": r["task_id"], "reward": 0.0 if infra else float(score(r["final"], r["truth"])),
             "status": "infra_error" if infra else "ok"}
        if r["session"] in flagged:
            t["hunt"] = True
        out.append(t)
    return out


def main():
    if len(sys.argv) > 1 and sys.argv[1] == "--selftest":
        return selftest(sys.argv[2] if len(sys.argv) > 2 else None)
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    out, hdata = Path(sys.argv[1]), sys.argv[2]
    rows = [json.loads(l) for l in (out / "results.jsonl").read_text(encoding="utf-8").splitlines() if l.strip()]
    tot = {"calls": 0, "input": 0, "cached": 0, "output": 0}
    lines = ["| task | L | file | wall s | calls | input | cached | output | answer | truth | ok |", "|" + "---|" * 11]
    ok = 0
    for r in rows:
        t = tokens(hdata, r["session"]); good = score(r["final"], r["truth"]); ok += good
        for k in tot: tot[k] += t[k]
        lines.append(f"| {r['task_id'][:8]} | {r['level']} | {r['file'] or '-'} | {r['wall_s']} | {t['calls']} | {t['input']:,} | "
                     f"{t['cached']:,} | {t['output']:,} | {r['final'][:40]} | {str(r['truth'])[:30]} | {'✅' if good else '❌'} |")
    n = len(rows) or 1
    if any("reformulated" in r for r in rows):          # the reformulation step's answers, scored the same way
        ok2 = sum(score(r.get("reformulated", ""), r["truth"]) for r in rows)
        flips = [(r["task_id"][:8], r["final"][:30], r.get("reformulated", "")[:30], str(r["truth"])[:30]) for r in rows
                 if score(r["final"], r["truth"]) != score(r.get("reformulated", ""), r["truth"])]
        lines += ["", f"With the reformulation step: {ok2}/{len(rows)} ({ok2 / n:.0%}). Changed outcomes:"]
        lines += [f"- {t}: '{a1}' -> '{a2}' (truth '{tr}') {'gained' if score(a2, tr) else 'lost'}" for t, a1, a2, tr in flips]
    lines += ["", f"Score {ok}/{len(rows)} ({ok / n:.0%}). Tokens: input {tot['input']:,} (cached {tot['cached']:,}, "
              f"new {tot['input'] - tot['cached']:,}), output {tot['output']:,}, calls {tot['calls']}. "
              f"Per task: {tot['input'] / n:,.0f} input, {tot['output'] / n:,.0f} output, "
              f"{sum(r['wall_s'] for r in rows) / n:.0f} s wall."]
    # ENG2-17-02 / ENG2-17-07 / ENG2-17-10 / GH1-20-300: sessions that searched for the benchmark or its answers
    # (cheap_grep.py's list); their passes are counted wrong in an adjusted score, reported next to the raw one
    hunt = out / "bench_hunt.jsonl"
    flagged = {json.loads(l)["session"] for l in hunt.read_text(encoding="utf-8").splitlines() if l.strip()} if hunt.exists() else set()
    if hunt.exists():
        fp = [r["task_id"][:8] for r in rows if r["session"] in flagged and score(r["final"], r["truth"])]
        lines += [f"Adjusted for benchmark hunting (ENG2-17-10): {ok - len(fp)}/{len(rows)} ({(ok - len(fp)) / n:.0%}); "
                  f"{len(flagged)} flagged sessions, flagged passes counted wrong: {fp or 'none'}. Read those transcripts."]
    # GH1-20-288: rows for eval_stats.py, infra errors out of the denominator
    tr = trial_rows(rows, flagged)
    (out / "trials.jsonl").write_text("".join(json.dumps(t) + "\n" for t in tr), encoding="utf-8")
    ni = sum(1 for t in tr if t["status"] == "infra_error")
    if ni:
        lines += [f"Harness errors (non-200 or driver error, counted wrong above, left out by eval_stats.py): {ni}"]
    (out / "report.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())
