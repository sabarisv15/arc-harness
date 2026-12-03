#!/bin/bash
# Arcnave WSL sandbox setup (2026-11-24, new laptop). Prepares distro Ubuntu-24.04 for the harness's
# sandbox.native_isolation: wsl (harness/src/sandbox.rs wsl_prepare / wsl_self_test):
#   /usr/local/bin/srt (Anthropic sandbox-runtime 0.0.82, the version STATUS.md records), bubblewrap + socat + ripgrep
#   (srt's Linux dependencies), python3, /usr/bin/prlimit, /opt/arcnave/{bin,venv,cache/swc}, Windows interop off.
# Run as root from Windows:
#   wsl -d Ubuntu-24.04 -u root -- bash /mnt/d/arc-harness/tools/wsl/setup-sandbox.sh
# then: wsl --terminate Ubuntu-24.04   (wsl.conf changes apply on the next start)
set -euo pipefail

SRT_VERSION=0.0.82
NODE_MAJOR=22          # srt 0.0.82: engines node >= 22.12.0; Ubuntu 24.04 apt ships 18

echo "== apt packages"
export DEBIAN_FRONTEND=noninteractive
apt-get update -q
apt-get install -y -q bubblewrap socat ripgrep python3 python3-venv util-linux curl ca-certificates xz-utils

echo "== Node.js ${NODE_MAJOR} (nodejs.org, SHA-256 checked)"
if ! command -v node >/dev/null || [ "$(node -p 'process.versions.node.split(".")[0]')" -lt "$NODE_MAJOR" ]; then
  base="https://nodejs.org/dist/latest-v${NODE_MAJOR}.x"
  tmp=$(mktemp -d)
  curl -fsSL "$base/SHASUMS256.txt" -o "$tmp/SHASUMS256.txt"
  tarball=$(grep -o "node-v${NODE_MAJOR}\.[0-9.]*-linux-x64\.tar\.xz" "$tmp/SHASUMS256.txt" | head -n1)
  curl -fsSL "$base/$tarball" -o "$tmp/$tarball"
  (cd "$tmp" && grep " $tarball\$" SHASUMS256.txt | sha256sum -c -)
  tar -xJf "$tmp/$tarball" -C /usr/local --strip-components=1
  rm -rf "$tmp"
fi
node --version

echo "== srt ${SRT_VERSION}"
npm install -g --no-fund --no-audit "@anthropic-ai/sandbox-runtime@${SRT_VERSION}"
[ -x /usr/local/bin/srt ] || ln -sf "$(command -v srt)" /usr/local/bin/srt
/usr/local/bin/srt --version || true

echo "== /opt/arcnave"
user=$(id -nu 1000)   # the distro's default user (made at first start); commands run as this user, not root
mkdir -p /opt/arcnave/bin /opt/arcnave/cache
[ -d /opt/arcnave/venv ] || python3 -m venv /opt/arcnave/venv
mkdir -p /opt/arcnave/cache/swc
chown "$user:$user" /opt/arcnave/cache/swc        # sandbox.rs: root-owned parents, user-owned cache dir
[ -f /opt/arcnave/matplotlibrc ] || echo "backend: Agg" > /opt/arcnave/matplotlibrc

echo "== /etc/wsl.conf: WSL init and interop off"
touch /etc/wsl.conf
# The harness launches its tools directly. Avoid a systemd login session for each shell.
# https://learn.microsoft.com/en-us/windows/wsl/wsl-config#boot-settings
if grep -Eq '^[[:space:]]*systemd[[:space:]]*=' /etc/wsl.conf; then
  sed -i -E 's/^[[:space:]]*systemd[[:space:]]*=.*/systemd=false/' /etc/wsl.conf
elif grep -Eq '^\[boot\][[:space:]]*$' /etc/wsl.conf; then
  sed -i '/^\[boot\]/a systemd=false' /etc/wsl.conf
else
  printf '\n[boot]\nsystemd=false\n' >> /etc/wsl.conf
fi
if ! grep -q '^\[interop\]' /etc/wsl.conf; then
  printf '\n[interop]\nenabled=false\nappendWindowsPath=false\n' >> /etc/wsl.conf
fi
cat /etc/wsl.conf

echo "== done. Now on Windows: wsl --terminate Ubuntu-24.04"
