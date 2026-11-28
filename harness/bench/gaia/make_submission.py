"""GAIA leaderboard submission file (the leaderboard's format: one JSON line per question with task_id, model_answer,
reasoning_trace). usage: python make_submission.py results.jsonl submission.jsonl"""
import json, sys
rows = {}
for l in open(sys.argv[1], encoding="utf-8"):
    if l.strip():
        r = json.loads(l); rows[r["task_id"]] = r          # a resumed task keeps its last answer
with open(sys.argv[2], "w", encoding="utf-8") as f:
    for tid, r in rows.items():
        f.write(json.dumps({"task_id": tid, "model_answer": r.get("final", ""),
                            "reasoning_trace": r.get("answer_tail", "")}, ensure_ascii=False) + "\n")
print(len(rows), "answers ->", sys.argv[2], "| empty:", sum(1 for r in rows.values() if not r.get("final")))
