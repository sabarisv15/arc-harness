#!/bin/bash
# GAIA run 2, remaining test questions (resume after the disk filled at 31/301), workspaces removed per task.
bash ~/start_harness_vm.sh qwen3.8-flash > ~/gaia2/restart2.log 2>&1 < /dev/null; tail -1 ~/gaia2/restart2.log
cd ~/arcnave/harness && . .venv/bin/activate
python3 - <<'PY'
import json
p="/home/HAI/gaia2/out_test/results.jsonl"; good=[]
for l in open(p,encoding="utf-8"):
    try: json.loads(l); good.append(l if l.endswith("\n") else l+"\n")
    except ValueError: pass
open(p,"w",encoding="utf-8").writelines(good); print("kept",len(good))
PY
timeout 8h python ~/gaia_run.py --data ~/gaia2/tdata --out ~/gaia2/out_test --hdata ~/gaia2/hdata --n 0 --conc 16 --clean-workspaces
echo "test run exit $?"; df -h / | tail -1
python ~/cheap_grep.py ~/gaia2/out_test/results.jsonl ~/gaia2/hdata > ~/gaia2/out_test/cheap_check.txt 2>&1
python ~/make_submission.py ~/gaia2/out_test/results.jsonl ~/gaia2/out_test/submission.jsonl
echo "ALL_FINISHED $(date -u)"
sudo poweroff
