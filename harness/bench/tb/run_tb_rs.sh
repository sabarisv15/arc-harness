#!/bin/bash
# Terminal-Bench 2.1 on the Rust harness through Harbor (TB VM). Each stage ends with the cheap-bug gate.
#   bash ~/tb/run_tb_rs.sh smoke NAME "task1 task2 ..."   the named tasks, 1 attempt
#   bash ~/tb/run_tb_rs.sh full  NAME [CONC] [TASKFILE]   all 89 tasks (or the ones in TASKFILE), 1 attempt; refuses
#                                                         unless a smoke gate is clean (~/tb/gate_ok.txt)
set -u
STAGE=${1:-smoke}; NAME=${2:-run}; cd ~/tb
export PYTHONPATH=~/tb ARCNAVE_TB_KEY_FILE=~/qwencloud_api_key
DATA=~/tbdata/terminal-bench_terminal-bench-2-1/terminal-bench-2-1
FREE=$(df --output=avail -BG / | tail -1 | tr -dc 0-9)
[ "$FREE" -lt 40 ] && { echo "only ${FREE}G free: not starting"; exit 1; }
if [ "$STAGE" = smoke ]; then
  INC=""; for t in ${3:-fix-git}; do INC="$INC -i $t"; done
  ~/tb-venv/bin/harbor run -p $DATA -a arcnave_agent_rs:ArcnaveRustAgent -m qwen3.8-flash $INC -n 4 -k 1 -o ~/tb/jobs --job-name "$NAME" -y -q
else
  grep -q "^no alarms" ~/tb/gate_ok.txt 2>/dev/null || { echo "no clean smoke gate (~/tb/gate_ok.txt): full run NOT started"; exit 1; }
  # optional 4th argument: a file with task names (one per line), when the 89 tasks are split over two VMs
  INC=""; [ -n "${4:-}" ] && for t in $(cat "$4"); do INC="$INC -i $t"; done
  ~/tb-venv/bin/harbor run -p $DATA -a arcnave_agent_rs:ArcnaveRustAgent -m qwen3.8-flash $INC -n "${3:-6}" -k 1 -o ~/tb/jobs --job-name "$NAME" -y -q
fi
echo "harbor exit $?"
python3 ~/tb/tb_cheap_grep.py ~/tb/jobs/$NAME > ~/tb/jobs/$NAME/cheap_check.txt 2>&1; echo "gate exit $?"
[ "$STAGE" = smoke ] && cp ~/tb/jobs/$NAME/cheap_check.txt ~/tb/gate_ok.txt
tail -1 ~/tb/jobs/$NAME/cheap_check.txt; head -3 ~/tb/jobs/$NAME/cheap_check.txt
sudo docker system df | head -3; df -h / | tail -1
echo "STAGE_FINISHED $STAGE $NAME $(date -u)"
