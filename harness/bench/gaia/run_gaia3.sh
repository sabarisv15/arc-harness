#!/bin/bash
# GAIA run 3 (2026-11-26), Rust harness, bench VM arcnave-bench-2. Two stages, each ends with the cheap-bug gate:
#   bash ~/run_gaia3.sh smoke [CONC]   10 fixed pilot questions (levels and file / no-file spread)
#   bash ~/run_gaia3.sh full  [CONC]   validation 165, scored; refuses to start unless the smoke gate is clean
# The harness must be up (start_harness_vm.sh qwen3.8-flash ~/gaia3). Workspaces are deleted per question and the
# free disk is checked first (run 2's test split died on a full disk).
set -u
# Another model or run folder: RUN=~/gaia5 MODEL=claude-haiku-5-5 bash ~/run_gaia3.sh smoke
STAGE=${1:-smoke}; CONC=${2:-16}; RUN=${RUN:-~/gaia3}; PY=~/bench-venv/bin/python; MODEL=${MODEL:-qwen3.8-flash}
FREE=$(df --output=avail -BG / | tail -1 | tr -dc 0-9)
[ "$FREE" -lt 40 ] && { echo "only ${FREE}G free: not starting"; exit 1; }
curl -s -H "Authorization: Bearer gaia" http://127.0.0.1:8900/health | grep -q '"ok": *true\|"ok":true' || { echo "harness not healthy"; exit 1; }
if [ "$STAGE" = smoke ]; then
  OUT=$RUN/smoke; rm -rf $OUT
  $PY ~/gaia_run.py --data ~/gaia/data --out $OUT --hdata $RUN/hdata --n 10 --pilot --conc 10 --model $MODEL --clean-workspaces
else
  grep -q "^no alarms" $RUN/smoke/cheap_check.txt 2>/dev/null || { echo "smoke gate is not clean: full run NOT started"; exit 1; }
  OUT=$RUN/out_val
  timeout 6h $PY ~/gaia_run.py --data ~/gaia/data --out $OUT --hdata $RUN/hdata --n 0 --conc "$CONC" --model $MODEL --clean-workspaces
fi
echo "$STAGE run exit $?"
$PY ~/cheap_grep.py $OUT/results.jsonl $RUN/hdata $RUN/harness.log > $OUT/cheap_check.txt 2>&1; echo "gate exit $?"
$PY ~/gaia_score.py $OUT $RUN/hdata > $OUT/score.txt 2>&1; tail -1 $OUT/score.txt
tail -1 $OUT/cheap_check.txt
df -h / | tail -1
echo "STAGE_FINISHED $STAGE $(date -u)"
