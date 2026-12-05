#!/usr/bin/env bash
# Qwen E2E for the connectors area (items 15/16/25/51/52/81/83), against `arcmate serve` and a mock Telegram/Slack API.
# Run from harness/: bash src/arcmate/connectors/e2e/run.sh   (needs a built target/debug/arc-harness)
set -u
W=/tmp/arcmate-conn-e2e; rm -rf $W; mkdir -p $W/home/connectors; export MOCK_LOG=$W/mock.log; : > $MOCK_LOG
P=47961; M=47962; A="authorization: Bearer e2etok"; U=http://127.0.0.1:$P
sed "s#^home: .*#home: $W/home#; s#port: 47950#port: $P#" arcmate/arcmate.yaml > arcmate/.e2e-conn.yaml
printf 'extensions:\n  connectors: {telegram_api: "http://127.0.0.1:%s", slack_api: "http://127.0.0.1:%s"}\n' $M $M >> arcmate/.e2e-conn.yaml
printf '{"kind":"mcp","name":"Echo App","description":"Team echo service (MCP)","command":"python3","args":["%s/tests/fixtures/fake_mcp_server.py"]}' "$PWD" > $W/home/connectors/echoapp.json
python3 src/arcmate/connectors/e2e/mock_chat_api.py $M & MP=$!
ARCMATE_TOKEN=e2etok ./target/debug/arc-harness arcmate serve --config arcmate/.e2e-conn.yaml > $W/serve.log 2>&1 & SP=$!
trap 'kill $AP $MP $SP 2>/dev/null; rm -f arcmate/.e2e-conn.yaml' EXIT
sleep 4; fails=0
# the "user": approves every confirmation raised in the web sessions t1/t2 (notification, webhook setup)
( while true; do for s in t1 t2; do for id in $(curl -s -H "$A" $U/v1/sessions/$s/approvals | python3 -c "import json,sys;[print(p['request_id']) for p in json.load(sys.stdin)['pending'] if p['kind']=='confirm']" 2>/dev/null); do
    curl -s -H "$A" -X POST $U/v1/approvals/$id -d '{"approved":true}' > /dev/null; echo "approved $s $id" >> $W/approvals.log; done; done; sleep 2; done ) & AP=$!
ok() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; fails=$((fails+1)); fi; }
say() { curl -s -H "$A" -X POST $U/v1/sessions/$1/messages -d "{\"text\":\"$2\",\"wait\":true,\"timeout_s\":240}" > /dev/null; }
approve() { for _ in $(seq 1 60); do id=$(curl -s -H "$A" $U/v1/sessions/$1/approvals | python3 -c "import json,sys;p=json.load(sys.stdin)['pending'];print(p[0]['request_id'] if p else '')"); [ -n "$id" ] && { curl -s -H "$A" -X POST $U/v1/approvals/$id -d "$2" >/dev/null; return; }; sleep 2; done; }
# 15/81: connect card -> secure form -> validated -> [connector] mail; 25: notification behind a confirmation
( say t1 "Set up the Telegram connector so you can message me." ) & T1=$!
for _ in $(seq 1 60); do F=$(curl -s -H "$A" $U/v1/sessions/t1/messages | grep -o 'forms/[0-9a-f]*' | head -1); [ -n "$F" ] && break; sleep 2; done
ok "15 connect card (form)" '[ -n "$F" ]'
curl -s -X POST $U/v1/connectors/$F -H 'content-type: application/json' -d '{"bot_token":"123:E2E_SECRET","chat_id":"4242"}' > /dev/null
wait $T1
ok "25 notification sent after confirm" 'grep -q sendMessage $MOCK_LOG'
ok "secrets never on disk/log in clear" '! grep -rq E2E_SECRET $W/home $W/serve.log'
# 51: inbound chat -> reply in the same chat
: > $MOCK_LOG; curl -s -H "$A" -X POST $U/v1/connectors/inbound/telegram -d '{"chat":"4242","user":"u","text":"What is 17 times 23? One line."}' > /dev/null
for _ in $(seq 1 60); do grep -q 391 $MOCK_LOG && break; sleep 2; done
ok "51 reply goes back to telegram" 'grep -q 391 $MOCK_LOG'
# 52: signed GitHub webhook wakes the session
say t2 "Create a GitHub webhook called ci for workflow_run events only; when a run fails, tell me which workflow failed. Do not ask me questions."
SEC=$(curl -s -H "$A" $U/v1/sessions/t2/messages | grep -o 'Secret: [0-9a-f]*' | head -1 | cut -d' ' -f2)
B='{"action":"completed","workflow_run":{"name":"Rust CI","conclusion":"failure","head_branch":"main","run_attempt":1,"html_url":"https://x/runs/9"},"repository":{"full_name":"o/r"}}'
SIG=$(printf '%s' "$B" | openssl dgst -sha256 -hmac "$SEC" | awk '{print $2}')
ok "52 bad signature rejected" '[ "$(curl -s -o /dev/null -w %{http_code} -X POST $U/v1/connectors/hooks/ci -H "x-github-event: workflow_run" -H "x-hub-signature-256: sha256=00" -d "$B")" = 401 ]'
curl -s -X POST $U/v1/connectors/hooks/ci -H "x-github-event: workflow_run" -H "x-hub-signature-256: sha256=$SIG" -d "$B" > /dev/null
for _ in $(seq 1 90); do curl -s -H "$A" $U/v1/sessions/t2/messages | grep -q "Rust CI" && break; sleep 2; done
ok "52 webhook woke the session" 'curl -s -H "$A" $U/v1/sessions/t2/messages | grep -q "Rust CI"'
# 15 (MCP) + 83 (premium data, live OpenAlex)
say t3 "Use the Echo App connector to echo the text: hello connectors. Report exactly what it returned."
ok "15 mcp connector_call" 'curl -s -H "$A" $U/v1/sessions/t3/messages | grep -q "echo: hello connectors"'
say t4 "List 2 papers about graph neural networks with year and citation count via the OpenAlex data connector."
ok "83 data connector used" 'python3 -c "import sqlite3,sys;c=sqlite3.connect(\"$W/home/arcmate.sqlite\");sys.exit(0 if any(\"connector_call\" in r[0] for r in c.execute(\"select data from trace where session=?\",(\"t4\",))) else 1)"'
# 16 + 51: a question asked and answered in the chat
: > $MOCK_LOG; curl -s -H "$A" -X POST $U/v1/connectors/inbound/telegram -d '{"chat":"4242","user":"u","text":"New topic: before a weekend plan, ask me one multiple-choice question: beach or hills."}' > /dev/null
for _ in $(seq 1 60); do grep -q '1\. ' $MOCK_LOG && break; sleep 2; done
ok "16 question asked in telegram" 'grep -q "1\. " $MOCK_LOG'
: > $MOCK_LOG; curl -s -H "$A" -X POST $U/v1/connectors/inbound/telegram -d '{"chat":"4242","user":"u","text":"2"}' > /dev/null
for _ in $(seq 1 60); do grep -qi hill $MOCK_LOG && break; sleep 2; done
ok "16 answer from telegram used" 'grep -qi hill $MOCK_LOG'
echo "failures: $fails"; exit $fails
