#!/bin/bash
# GAIA / TB bench VM for the RUST harness (arcnave-bench-2, Ubuntu 24.04), 2026-11-26. Same parts as setup_vm.sh
# (2026-11-12, Python harness) except: the harness is built with cargo (no Python harness venv, no Playwright:
# check_page is not offered since fixes.claude_tools_only), and the sandbox Python packages the earlier runs found
# missing are installed up front (pypdf, pdfplumber: 219 "No module named" tracebacks in run 2's test split).
# Log: ~/setup.log     usage: bash ~/setup_vm_rs.sh > ~/setup.log 2>&1
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
echo "== system packages $(date -u)"
sudo apt-get update -qq
sudo apt-get install -y -qq bubblewrap poppler-utils git python3 python3-venv python3-pip fonts-noto-core tmux ffmpeg \
  python3-matplotlib python3-pil python3-openpyxl python3-docx python3-numpy python3-pandas \
  python3-bs4 python3-lxml python3-requests python3-yaml \
  build-essential pkg-config libssl-dev libsqlite3-0 curl ca-certificates file unzip >/dev/null
sudo apt-get install -y -qq --no-install-recommends libreoffice-core libreoffice-writer libreoffice-impress \
  libreoffice-calc >/dev/null
# the sandbox's python3 is the system one (/usr is read-only inside bwrap): these go to /usr/local/lib/python3.12
sudo pip3 install -q --break-system-packages pypdf pdfplumber python-pptx
python3 -c "import pypdf, pdfplumber, pptx, pandas, bs4, lxml, requests, openpyxl, docx, PIL, numpy, matplotlib; print('sandbox python packages ok')"
echo "== bwrap user namespaces (Ubuntu 24.04)"
if ! bwrap --ro-bind / / --unshare-user --unshare-net true 2>/dev/null; then
  echo 'kernel.apparmor_restrict_unprivileged_userns=0' | sudo tee /etc/sysctl.d/60-bwrap-userns.conf >/dev/null
  sudo sysctl -q -p /etc/sysctl.d/60-bwrap-userns.conf
fi
bwrap --ro-bind / / --unshare-user --unshare-net true && echo "bwrap ok"
echo "== rust (rustup, stable, minimal profile)"
if [ ! -x ~/.cargo/bin/cargo ]; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o /tmp/rustup-init.sh
  sh /tmp/rustup-init.sh -y --profile minimal --default-toolchain stable >/dev/null
fi
~/.cargo/bin/rustc --version
echo "== harness (Rust) build"
mkdir -p ~/arc/harness && tar xzf ~/arc-harness-src.tgz -C ~/arc/harness
cd ~/arc/harness && ~/.cargo/bin/cargo build --release 2>&1 | tail -3
ls -la target/release/arc-harness
echo "== driver venv"
python3 -m venv ~/bench-venv && ~/bench-venv/bin/pip install -q --upgrade pip && ~/bench-venv/bin/pip install -q pandas pyarrow httpx pyyaml
echo "== node 22 + sandbox libs"
sudo bash ~/node22_install.sh
sudo /usr/local/bin/npm install -g --silent react react-dom react-icons sharp >/dev/null 2>&1 && echo "npm extra ok"
echo "== searxng"
sudo bash ~/searxng_install.sh
sudo cp ~/searxng_settings.yml /etc/searxng/settings.yml           # the desktop's settings (127.0.0.1:8888, json on)
grep -q secret_key /etc/searxng/settings.yml || sudo sed -i "s/^server:/server:\n  secret_key: \"$(openssl rand -hex 16)\"/" /etc/searxng/settings.yml
df -h / | tail -1
echo "SETUP_DONE $(date -u)"
