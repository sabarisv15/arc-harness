#!/bin/bash
# The Arcnave RUST harness API on the bench VM: config.cloud.yaml (= desktop config, bwrap sandbox), own data dir,
# auto-approve (= "Always allow" clicked), 127.0.0.1:8900. usage: start_harness_vm.sh [model] [run-dir]
# model: a picker row id (default qwen3.8-flash); run-dir: where hdata and harness.log go (default ~/gaia3).
set -e
MODEL="${1:-qwen3.8-flash}"; RUN="${2:-$HOME/gaia3}"
cd ~/arc/harness
~/bench-venv/bin/python ~/make_cloud_config.py "$MODEL"
bash ~/start_searxng.sh
export ARCNAVE_ROOT="$HOME/arc/harness" ARCNAVE_CONFIG="$HOME/arc/harness/config.cloud.yaml" \
  ARCNAVE_DATA_DIR="$RUN/hdata" ARCNAVE_API_TOKEN=gaia ARCNAVE_AUTO_APPROVE=1 ARCNAVE_PORT=8900
mkdir -p "$RUN/hdata"
pkill -f "arc-harness serve" || true
sleep 1
nohup ~/arc/harness/target/release/arc-harness serve "$ARCNAVE_CONFIG" > "$RUN/harness.log" 2>&1 &
for i in $(seq 1 60); do
  curl -s -H "Authorization: Bearer gaia" http://127.0.0.1:8900/health > /tmp/health.json && [ -s /tmp/health.json ] && { cat /tmp/health.json; echo; echo HARNESS_UP; exit 0; }
  sleep 2
done
echo "HARNESS NOT UP"; tail -40 "$RUN/harness.log"; exit 1
