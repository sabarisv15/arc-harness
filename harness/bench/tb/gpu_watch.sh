#!/bin/bash
# Keeps the Spot GPU VM that serves the model up while a benchmark run needs it (owner 2026-11-26: "preempt aanalum
# rerun and scheduling proper ah paniru"). Runs on the laptop (the bench VM's service account has no compute scope).
# Every 2 minutes: if the VM is TERMINATED (preempted, instanceTerminationAction STOP) it is started again; a
# STOCKOUT answer is retried on the next round. The model container has restart=unless-stopped, so it comes back
# with the VM. Ends when the flag file is removed or after MAX_HOURS.
#   usage: bash gpu_watch.sh [flag file] [max hours] [zone]  (the project GPU quota is 1: watch ONE zone)     stop: rm <flag file>
FLAG=${1:-$HOME/.arcnave/tb4_gpu_watch.on}; MAX_HOURS=${2:-96}; ZONE=${3:-us-central1-b}
G="--project project-678508f1-9b5b-4497-925 --zone $ZONE --account vldeena2008@gmail.com"
LOG=$HOME/.arcnave/tb4_gpu_watch.log
touch "$FLAG"; END=$(( $(date +%s) + MAX_HOURS * 3600 )); starts=0
echo "$(date -u +%FT%TZ) watch on $ZONE (max ${MAX_HOURS} h)" >> "$LOG"
while [ -f "$FLAG" ] && [ "$(date +%s)" -lt "$END" ]; do
  st=$(gcloud compute instances describe arcnave-gpu $G --format="value(status)" 2>/dev/null | tr -d '\r\n ')
  if [ "$st" = "TERMINATED" ]; then
    out=$(gcloud compute instances start arcnave-gpu $G 2>&1 | tr '\n' ' ')
    # no capacity comes back as STOCKOUT or ZONE_RESOURCE_POOL_EXHAUSTED (2026-11-26: both seen within 15 minutes)
    if echo "$out" | grep -q -E "STOCKOUT|RESOURCE_POOL_EXHAUSTED|failed|ERROR"; then
      why=$(echo "$out" | grep -o -E "STOCKOUT|ZONE_RESOURCE_POOL_EXHAUSTED[A-Z_]*|QUOTA[A-Z_]*" | head -1)
      echo "$(date -u +%FT%TZ) down, start refused: ${why:-$(echo "$out" | cut -c1-160)}" >> "$LOG"
    else starts=$((starts + 1)); echo "$(date -u +%FT%TZ) down, STARTED (#$starts)" >> "$LOG"; fi
  fi
  sleep 120
done
echo "$(date -u +%FT%TZ) watch off (flag removed or time up); starts sent: $starts" >> "$LOG"
