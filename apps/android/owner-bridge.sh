# Owner bridge for the phone app on the model VM:
# port 8910, data bridge-data/owner, Caddy host owner.<host>. Testers t1-t3 are not touched.
# Required environment variables (SEC-17: no hardcoded default credentials):
#   BRIDGE_USER       e.g. owner
#   BRIDGE_PASSWORD   high-entropy password (or pbkdf2_sha256$... hash)
#   BRIDGE_HOST       optional Caddy hostname (default: owner.example.com)
# Run from the laptop (repo root):
#   BRIDGE_USER=owner BRIDGE_PASSWORD='<secret>' bash apps/android/owner-bridge.sh
set -euo pipefail

if [ -z "${BRIDGE_USER:-}" ] || [ -z "${BRIDGE_PASSWORD:-}" ]; then
  echo "ERROR: BRIDGE_USER and BRIDGE_PASSWORD must be set in the environment (refusing to provision default credentials)." >&2
  exit 1
fi
if [ "${BRIDGE_PASSWORD}" = "arcnave-test" ] || [ "${#BRIDGE_PASSWORD}" -lt 12 ]; then
  echo "ERROR: BRIDGE_PASSWORD must be at least 12 characters and must not use weak/default values." >&2
  exit 1
fi

U="${BRIDGE_SYSTEM_USER:-sabarivigneshs_arcnave_in}"
H="${BRIDGE_HOME:-/home/$U/arcnave-ui}"
BRIDGE_HOST="${BRIDGE_HOST:-owner.136-65-120-219.sslip.io}"
TS=$(date +%Y%m%d-%H%M)

# 1. Provision credentials from environment with 0600 permissions
sudo -u "$U" env BRIDGE_USER="$BRIDGE_USER" BRIDGE_PASSWORD="$BRIDGE_PASSWORD" H="$H" bash -c '
  umask 077
  mkdir -p "$H/env" "$H/bridge-data/owner"
  printf "BRIDGE_USER=%s\nBRIDGE_PASSWORD=%s\n" "$BRIDGE_USER" "$BRIDGE_PASSWORD" > "$H/env/owner.env"
'
# 2. unit = copy of tester1's bridge, own port 8910 and data folder
sudo sed -e 's/Arcnave bridge tester1/Arcnave bridge owner (phone app)/' \
  -e 's#env/tester1.env#env/owner.env#' -e 's#bridge-data/t1#bridge-data/owner#' \
  -e 's#harness_bridge.py 8911#harness_bridge.py 8910#' \
  /etc/systemd/system/arc-bridge1.service | sudo tee /etc/systemd/system/arc-bridge0.service > /dev/null
sudo systemctl daemon-reload; sudo systemctl enable --now arc-bridge0
# 3. Caddy host -> :8910 (backup first)
sudo cp /etc/caddy/Caddyfile "/etc/caddy/Caddyfile.bak-$TS"
if ! grep -q "^${BRIDGE_HOST}" /etc/caddy/Caddyfile; then
  printf '\n%s {\n\trequest_body {\n\t\tmax_size 100MB\n\t}\n\treverse_proxy 127.0.0.1:8910 {\n\t\tflush_interval -1\n\t}\n}\n' "$BRIDGE_HOST" | sudo tee -a /etc/caddy/Caddyfile > /dev/null
fi
sudo caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile 2>&1 | tail -1
sudo systemctl reload caddy
sleep 3; systemctl is-active arc-bridge0 caddy; curl -s http://127.0.0.1:8910/livez; echo
