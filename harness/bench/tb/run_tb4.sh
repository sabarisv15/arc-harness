#!/bin/bash
# Terminal-Bench 4.0 (terminal-bench/terminal-bench@4.0.0, 66 tasks, every agent timeout 8 h) on the Rust harness with
# the self-hosted NVFP4 model on a Spot GPU VM arcnave-gpu (internal address in ~/tb/vllm_url.txt). tb4_sched.py is the queue
# that waits for the model and re-runs trials an outage broke; gpu_watch.sh (laptop) restarts the VM.
#   bash ~/tb/run_tb4.sh smoke "task1 task2 task3"   harness deadline capped at 25 min: lane check only, not a score
#   bash ~/tb/run_tb4.sh full                        the 63 tasks that need no GPU, official 8 h; needs a clean smoke gate
# Not run here (task.toml gpus = 1; the bench VM has no GPU): fp8-rmsnorm-gemm, jax-speedrun-gpu, math-eval-grader.
set -u
STAGE=${1:-smoke}; cd ~/tb
export ARCNAVE_TB_KEY_FILE=~/vllm_api_key PYTHONPATH=~/tb
DATA=$(dirname "$(dirname "$(find ~/tb4/ds -name task.toml | head -1)")")
MODEL=$(cat ~/tb/vllm_model.txt); URL=$(cat ~/tb/vllm_url.txt)     # written when the config is built
GPU_TASKS=fp8-rmsnorm-gemm,jax-speedrun-gpu,math-eval-grader
if [ "$STAGE" = smoke ]; then
  JOBS=~/tb4/smoke; rm -rf $JOBS; mkdir -p $JOBS
  for t in ${2:-music-harmony}; do echo "$t"; done > ~/tb4/smoke_tasks.txt
  ARCNAVE_TB_DEADLINE_CAP_S=1500 ~/tb-venv/bin/python ~/tb/tb4_sched.py --data "$DATA" --jobs $JOBS --url $URL --model "$MODEL" \
    --tasks ~/tb4/smoke_tasks.txt --max-attempts 4
else
  grep -q "^no alarms" ~/tb4/gate_ok.txt 2>/dev/null || { echo "no clean smoke gate (~/tb4/gate_ok.txt): full run NOT started"; exit 1; }
  JOBS=~/tb4/full; mkdir -p $JOBS                      # kept: state.json makes a restarted scheduler carry on
  ~/tb-venv/bin/python ~/tb/tb4_sched.py --data "$DATA" --jobs $JOBS --url $URL --model "$MODEL" --skip $GPU_TASKS \
    --cpus 28 --cpu-cap 4 --mem-mb 72000 --max-attempts 4
  # 16-vCPU / 64 GB VM. A task counts for at most 4 cpus in the admission sum (see tb4_sched.py), and the
  # memory sum may pass the VM's by ~12% (the numbers are limits, not use): about 7 to 10 tasks at once.
fi
echo "scheduler exit $?"
python3 ~/tb/tb_cheap_grep.py $JOBS > $JOBS/cheap_check.txt 2>&1; echo "gate exit $?"
[ "$STAGE" = smoke ] && cp $JOBS/cheap_check.txt ~/tb4/gate_ok.txt
tail -1 $JOBS/cheap_check.txt; head -3 $JOBS/cheap_check.txt
sudo docker system df | head -3; df -h / | tail -1
echo "RUN_FINISHED $STAGE $(date -u)"
