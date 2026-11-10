# Owner bridge for the phone app on the model VM: login owner / arcnave-test (owner's choice 2026-11-07),
# port 8910, data bridge-data/owner, Caddy host owner.136-65-120-219.sslip.io. Testers t1-t3 are not touched.
# Run from the laptop (repo root):
#   Get-Content -Raw android\owner-bridge.sh | gcloud compute ssh arcnave-train-v4 --zone us-central1-c --project arcnave-train-5959 --tunnel-through-iap --command "tr -d '\r' | bash"
set -e
U=sabarivigneshs_arcnave_in; H=/home/$U/arcnave-ui; TS=$(date +%Y%m%d-%H%M)
# 1. login for the owner bridge (owner asked: owner / arcnave-test)
sudo -u $U bash -c "umask 077; printf 'BRIDGE_USER=owner\nBRIDGE_PASSWORD=arcnave-test\n' > $H/env/owner.env; mkdir -p $H/bridge-data/owner"
# 2. unit = copy of tester1's bridge, own port 8910 and data folder
sudo sed -e 's/Arcnave bridge tester1/Arcnave bridge owner (phone app)/' \
  -e 's#env/tester1.env#env/owner.env#' -e 's#bridge-data/t1#bridge-data/owner#' \
  -e 's#harness_bridge.py 8911#harness_bridge.py 8910#' \
  /etc/systemd/system/arc-bridge1.service | sudo tee /etc/systemd/system/arc-bridge0.service > /dev/null
sudo systemctl daemon-reload; sudo systemctl enable --now arc-bridge0
# 3. Caddy host owner.<ip>.sslip.io -> :8910 (backup first)
sudo cp /etc/caddy/Caddyfile /etc/caddy/Caddyfile.bak-$TS
if ! grep -q '^owner\.' /etc/caddy/Caddyfile; then
  printf '\nowner.136-65-120-219.sslip.io {\n\trequest_body {\n\t\tmax_size 100MB\n\t}\n\treverse_proxy 127.0.0.1:8910 {\n\t\tflush_interval -1\n\t}\n}\n' | sudo tee -a /etc/caddy/Caddyfile > /dev/null
fi
sudo caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile 2>&1 | tail -1
sudo systemctl reload caddy
sleep 3; systemctl is-active arc-bridge0 caddy; curl -s http://127.0.0.1:8910/api/health; echo
