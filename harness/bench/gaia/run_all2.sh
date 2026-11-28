#!/bin/bash
# GAIA run 2 (2026-11-13), unattended: validation 165 (scored here) then test 301 (answers hidden: a leaderboard
# submission file is written), at most 12 h, cheap-bug check on each, then the VM powers itself off (no idle cost).
# usage: nohup bash ~/run_all2.sh CONC > ~/gaia2/run_all.log 2>&1 &
CONC=${1:-16}
cd ~/arcnave/harness && . .venv/bin/activate
for S in val test; do
  D=~/gaia/data; [ $S = test ] && D=~/gaia2/tdata
  timeout 6h python ~/gaia_run.py --data $D --out ~/gaia2/out_$S --hdata ~/gaia2/hdata --n 0 --conc "$CONC"
  echo "$S run exit $?"
  python ~/cheap_grep.py ~/gaia2/out_$S/results.jsonl ~/gaia2/hdata > ~/gaia2/out_$S/cheap_check.txt 2>&1
  tail -2 ~/gaia2/out_$S/cheap_check.txt
done
python ~/gaia_score.py ~/gaia2/out_val ~/gaia2/hdata > ~/gaia2/out_val/score.txt 2>&1; tail -3 ~/gaia2/out_val/score.txt
python ~/make_submission.py ~/gaia2/out_test/results.jsonl ~/gaia2/out_test/submission.jsonl
echo "ALL_FINISHED $(date -u)" >> ~/gaia2/out_val/score.txt
sudo poweroff
