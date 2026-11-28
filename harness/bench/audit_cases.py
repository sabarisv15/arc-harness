"""Case audit for a GAIA split before it is run (2026-11-28). Tier-1 checks over the whole case set, written from the
rules (docs/reference/anthropic-rules/recount-20261127): GH1-20-231 "script over the full case set for exact/near
duplicates ... schema validity, missing fields", GH1-20-239 "no label leakage: the expected answer must not appear in
the prompt ... or any file the agent can read". No model call; nothing is changed, only reported.

usage: python audit_cases.py METADATA [FILES_DIR]
METADATA is GAIA's metadata.parquet (read with pandas, as gaia_run.py does) or a .jsonl with one case per line
(task_id, Question, Level, Final answer, file_name). FILES_DIR (default: METADATA's folder) holds the attached files.
Exit 1 when a case is broken (missing truth or attached file); duplicates and leaks are printed for reading.
"""
import difflib, json, re, sys
from pathlib import Path

NEAR = 0.92          # a near duplicate: difflib ratio of the normalised questions at or above this


def load(meta):
    if str(meta).endswith(".parquet"):
        import pandas as pd                    # already a bench dependency (gaia_run.py)
        return pd.read_parquet(meta).fillna("").to_dict("records")
    return [json.loads(l) for l in Path(meta).read_text(encoding="utf-8").splitlines() if l.strip()]


def norm(q):
    return re.sub(r"\s+", " ", str(q or "")).strip().lower()


def leaks(truth, question):
    """The truth string in the question text, as a whole word (case-insensitive). One-character truths are skipped:
    "3" or "a" in a question says nothing."""
    t = str(truth or "").strip()
    if len(t) < 2:
        return False
    return re.search(r"(?<!\w)" + re.escape(t.lower()) + r"(?!\w)", str(question or "").lower()) is not None


def audit(cases, files_dir):
    rep = {"cases": len(cases), "missing_fields": [], "missing_file": [], "dup_exact": [], "dup_near": [], "leak": []}
    seen = {}
    for c in cases:
        tid = str(c.get("task_id") or "?")
        # GH1-20-231: schema / missing fields
        for f in ("task_id", "Question", "Final answer", "Level"):
            if str(c.get(f) if c.get(f) is not None else "").strip() in ("", "None", "nan"):
                rep["missing_fields"].append((tid, f))
        fn = str(c.get("file_name") or "").strip()
        if fn and not (Path(files_dir) / fn).is_file():
            rep["missing_file"].append((tid, fn))
        q = norm(c.get("Question"))
        if q in seen:
            rep["dup_exact"].append((seen[q], tid))
        else:
            seen[q] = tid
        # GH1-20-239: label leakage into the prompt
        if leaks(c.get("Final answer"), c.get("Question")):
            rep["leak"].append((tid, str(c.get("Final answer"))[:60]))
    qs = list(seen.items())
    for i in range(len(qs)):
        for j in range(i + 1, len(qs)):
            a, b = qs[i][0], qs[j][0]
            if abs(len(a) - len(b)) > 0.2 * max(len(a), len(b), 1):
                continue
            if difflib.SequenceMatcher(None, a, b).ratio() >= NEAR:
                rep["dup_near"].append((qs[i][1], qs[j][1]))
    return rep


def main():
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    sys.stdout.reconfigure(errors="replace")   # questions hold any script; a Windows console must not crash on them
    meta = Path(sys.argv[1])
    rep = audit(load(meta), Path(sys.argv[2]) if len(sys.argv) == 3 else meta.parent)
    print(f"cases {rep['cases']}")
    for k, label in (("missing_fields", "missing / empty field (truth, question, level)"),
                     ("missing_file", "attached file named but not in the folder"),
                     ("dup_exact", "duplicate question (exact, after whitespace / case)"),
                     ("dup_near", f"near-duplicate question (ratio >= {NEAR})"),
                     ("leak", "truth string appears in the question (GH1-20-239)")):
        print(f"{'ALARM' if rep[k] and k in ('missing_fields', 'missing_file') else 'note ' if rep[k] else 'ok   '} "
              f"{label}: {len(rep[k])}" + "".join(f"\n        {x}" for x in rep[k][:20]))
    return 1 if rep["missing_fields"] or rep["missing_file"] else 0


if __name__ == "__main__":
    sys.exit(main())
