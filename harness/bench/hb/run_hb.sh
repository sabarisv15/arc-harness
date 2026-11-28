#!/bin/bash
# Harness-Bench run of the Arcnave harness on the bench VM (controller = the benchmark's own tools/run_benchmark.py;
# limits = the paper's and the run book's: 150 model requests, 200K context, 32,768 output tokens, temperature 1,
# thinking high, each task once). Same run root = resume (finished tasks are kept).
#   bash run_hb.sh <run name> <workers> --tasks 003-git-pr-merge          one or more tasks, comma-separated
#   bash run_hb.sh <run name> <workers> --task-set standard274            the 274 general tasks
# Model: MODEL / BASE_URL / KEY_FILE (default: Qwen Cloud Token Plan, qwen3.8-flash). Start it with
# `nohup setsid bash run_hb.sh ... > log 2>&1 < /dev/null &` (a plain & keeps the ssh session open).
set -u
NAME=$1; WORKERS=$2; shift 2
MODEL=${MODEL:-qwen3.8-flash}
BASE_URL=${BASE_URL:-https://token-plan.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1}
KEY_FILE=${KEY_FILE:-$HOME/.hbkeys/qwencloud.key}
HARNESS=${HARNESS:-arcnave}
FREE=$(df --output=avail -BG / | tail -1 | tr -dc 0-9)
[ "$FREE" -lt 30 ] && { echo "only ${FREE}G free: not starting"; exit 1; }
cd ~/harness-bench
export PYTHONPATH=$PWD/src:$PWD/tools:$PWD/tools/task_maintenance NO_PROXY='*' no_proxy='*'
mkdir -p ~/hb-runs
~/hb-venv/bin/python tools/run_benchmark.py \
  --base-url "$BASE_URL" --model "$MODEL" --upstream-api-key-file "$KEY_FILE" \
  --harness "$HARNESS" --workers "$WORKERS" \
  --thinking high --temperature 1 --context-window 200000 --max-agent-turns 150 --max-tokens 32768 \
  --run-root ~/hb-runs/"$NAME" "$@"
echo "STAGE_FINISHED $NAME exit $? $(date -u)"
df -h / | tail -1
