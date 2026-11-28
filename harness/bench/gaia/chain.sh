#!/bin/bash
# Smoke -> cheap-bug gate -> full run. The full run starts only when the smoke's cheap check has no alarm.
cd ~/arcnave/harness && . .venv/bin/activate
while pgrep -f "gaia_run.py.*smoke" >/dev/null; do sleep 20; done
python ~/cheap_grep.py ~/gaia2/smoke/results.jsonl ~/gaia2/hdata > ~/gaia2/smoke/cheap_check.txt 2>&1; rc=$?
echo "syntax errors: $(cat ~/gaia2/hdata/trajectories/*.jsonl | grep -c 'Syntax error')" >> ~/gaia2/smoke/cheap_check.txt
if [ $rc -ne 0 ]; then echo "GATE: alarm, full run NOT started" >> ~/gaia2/smoke/cheap_check.txt; exit 1; fi
cp ~/sandbox.py ~/arcnave/harness/harness/sandbox.py
bash ~/start_harness_vm.sh qwen3.8-flash > ~/gaia2/restart.log 2>&1 < /dev/null
echo "GATE: clean, full run started $(date -u)" >> ~/gaia2/smoke/cheap_check.txt
exec bash ~/run_all2.sh 16 > ~/gaia2/run_all.log 2>&1
