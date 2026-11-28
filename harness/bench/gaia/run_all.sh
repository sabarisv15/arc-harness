#!/bin/bash
# Full GAIA validation run on the VM, unattended: resumes from results.jsonl (the pilot's 10 count), at most 10 h,
# then scores, writes report.md, copies the trajectories' token totals, and powers the VM off (no idle cost).
# usage: nohup bash ~/run_all.sh CONC > ~/gaia/run_all.log 2>&1 &
CONC=${1:-16}
cd ~/arcnave/harness && . .venv/bin/activate
timeout 10h python ~/gaia_run.py --data ~/gaia/data --out ~/gaia/out --hdata ~/gaia/hdata --n 0 --conc "$CONC"
echo "run exit $?"
python ~/gaia_score.py ~/gaia/out ~/gaia/hdata > ~/gaia/out/score.txt 2>&1
tail -3 ~/gaia/out/score.txt
# cheap-bug grep over every trajectory: tool errors, blocks, missing deps
grep -h '"kind": "tool"' ~/gaia/hdata/trajectories/gaia_*.jsonl ~/gaia/hdata/trajectories/gaia_*-g0.jsonl 2>/dev/null | python3 -c '
import json,sys,re,collections
E=re.compile(r"(error|denied|blocked|refused|no module|timed out|traceback|unavailable|no httpx|failed)",re.I)
c=collections.Counter(); ex={}
for l in sys.stdin:
    e=json.loads(l); n=e.get("name") or e.get("tool"); r=str(e.get("result") or e.get("content") or "")[:400]
    if e.get("blocked") or e.get("exit") not in (None,0) or E.search(r):
        k=(n, E.search(r).group(0).lower() if E.search(r) else "exit/blocked"); c[k]+=1; ex.setdefault(k, r[:200])
for k,v in c.most_common(25): print(v, k, repr(ex[k]))
' > ~/gaia/out/tool_errors.txt
echo "ALL_FINISHED $(date -u)" >> ~/gaia/out/score.txt
sudo poweroff
