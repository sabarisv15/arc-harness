#!/bin/bash
# S2 live check: kill -9 serve mid-turn after the first send; a resumed turn must not repeat it.
cd /home/user/workspace/arc-harness/harness
export ARCMATE_HOME=/tmp/am-s2 ARCMATE_PORT=47972
rm -rf $ARCMATE_HOME
(set -m; /tmp/am-bin arcmate supervise --config arcmate/arcmate.yaml > /tmp/am-s2.log 2>&1 &)
for i in $(seq 40); do curl -sf localhost:47972/health >/dev/null && break; sleep 1; done
B=http://127.0.0.1:47972/v1/sessions
curl -s -XPOST $B -d '{"id":"s2t"}' -H 'content-type: application/json' >/dev/null
curl -s -XPOST $B/s2t/messages -H 'content-type: application/json' -d '{"text":"Do exactly this, in order: 1) send_message with text \"progress: step one\". 2) run the shell command `sleep 20`. 3) send_message with text \"progress: step two\". 4) reply with the single word done."}' >/dev/null
for i in $(seq 120); do
  n=$(curl -s "$B/s2t/messages" | python3 -c "import json,sys;print(sum('step one' in m['text'] and m['role']!='user' for m in json.load(sys.stdin)))")
  [ "$n" -ge 1 ] && break; sleep 1
done
echo "step one seen after ${i}s; killing serve"
sleep 3
C=$(python3 -c "import json;print(json.load(open('/tmp/am-s2/run/supervisor.json'))['child_pid'])"); kill -9 $C
for i in $(seq 240); do
  done_=$(curl -s "$B/s2t/messages" 2>/dev/null | python3 -c "import json,sys
try: ms=json.load(sys.stdin)
except: print(0); sys.exit()
print(int(any(m['kind']=='final' for m in ms)))")
  [ "$done_" = 1 ] && break; sleep 2
done
curl -s "$B/s2t/messages" | python3 -c "import json,sys
ms=json.load(sys.stdin)
for m in ms: print(m['id'], m['role'], m['kind'], repr(m['text'][:80]))
a=[m for m in ms if m['role']!='user']
print('STEP_ONE', sum('step one' in m['text'] for m in a), 'STEP_TWO', sum('step two' in m['text'] for m in a))"
curl -s localhost:47972/health | python3 -c "import json,sys;print('outbox',json.load(sys.stdin)['outbox'])"
grep supervise /tmp/am-s2.log
P=$(python3 -c "import json;print(json.load(open('/tmp/am-s2/run/supervisor.json'))['supervisor_pid'])"); kill -TERM $P
