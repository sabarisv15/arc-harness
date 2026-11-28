"""A fixed 10-task smoke over Harness-Bench's six families (the task_category of each task.yaml): the first tasks of
each family in task-id order, 3 Software Engineering, 2 Business Operations, 2 Systems Engineering, 1 each of
Research and Analysis, Web Development and Content Production. Prints the ids comma-separated.
usage: python pick_smoke.py <harness-bench checkout>"""
import sys
from pathlib import Path

import yaml

want = {"Software Engineering": 3, "Business Operations": 2, "Systems Engineering": 2, "Research and Analysis": 1,
        "Web Development": 1, "Content Production": 1}
ids = yaml.safe_load((Path(sys.argv[1]) / "catalog" / "standard274.yaml").read_text(encoding="utf-8"))["task_ids"]
got, seen = [], {}
for tid in ids:
    meta = yaml.safe_load((Path(sys.argv[1]) / "tasks" / tid / "task.yaml").read_text(encoding="utf-8"))
    fam = meta.get("task_category") or "?"
    seen[fam] = seen.get(fam, 0) + 1
    if tid != "003-git-pr-merge" and want.get(fam, 0) > 0:      # 003 is the canary, already run
        want[fam] -= 1
        got.append(tid)
print(",".join(got))
print("families:", seen, file=sys.stderr)
