#!/bin/bash
# GAIA run 2: rerun the 29 questions that ran while the disk was full (2 validation, 27 test), after pdfplumber.
bash ~/start_harness_vm.sh qwen3.8-flash > ~/gaia2/restart3.log 2>&1 < /dev/null; tail -1 ~/gaia2/restart3.log
cd ~/arcnave/harness && . .venv/bin/activate
python ~/gaia_run.py --data ~/gaia/data --out ~/gaia2/out_val --hdata ~/gaia2/hdata --n 0 --conc 16 --clean-workspaces &
python ~/gaia_run.py --data ~/gaia2/tdata --out ~/gaia2/out_test --hdata ~/gaia2/hdata --n 0 --conc 16 --clean-workspaces &
wait
python ~/gaia_score.py ~/gaia2/out_val ~/gaia2/hdata > ~/gaia2/out_val/score2.txt 2>&1; tail -1 ~/gaia2/out_val/score2.txt
python ~/make_submission.py ~/gaia2/out_test/results.jsonl ~/gaia2/out_test/submission.jsonl
python ~/cheap_grep.py ~/gaia2/out_test/results.jsonl ~/gaia2/hdata > ~/gaia2/out_test/cheap_check2.txt 2>&1
grep -h "pdfplumber" ~/gaia2/out_test/cheap_check2.txt | head -2
cd ~/gaia2 && tar czf ~/gaia2_final.tgz out_val out_test
echo "RERUN_FINISHED $(date -u)"
sudo poweroff
