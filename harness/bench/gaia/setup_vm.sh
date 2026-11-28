#!/bin/bash
# GAIA pilot VM (arcnave-bench-1, Ubuntu 24.04): the Arcnave harness on Linux with its bwrap sandbox, model from the
# Qwen Cloud API. Follows harness/install.sh (system packages, sandbox python deps, LibreOffice, venv) without vLLM;
# Node 22 + sandbox libs as D:\wsl\node22_install.sh; SearXNG as D:\wsl\searxng_install.sh; Playwright Chromium for
# check_page as the desktop's .venv-browser. Log: ~/setup.log
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
echo "== system packages"
sudo apt-get update -qq
sudo apt-get install -y -qq bubblewrap poppler-utils git python3 python3-venv python3-pip fonts-noto-core tmux ffmpeg \
  python3-matplotlib python3-pil python3-openpyxl python3-docx python3-numpy python3-pandas \
  python3-bs4 python3-lxml python3-requests >/dev/null
sudo apt-get install -y -qq --no-install-recommends libreoffice-core libreoffice-writer libreoffice-impress \
  libreoffice-calc >/dev/null
sudo apt-get install -y -qq python3-pdfplumber >/dev/null 2>&1 || echo "(no python3-pdfplumber package: as install.sh)"
python3 -c "import pptx" 2>/dev/null || sudo pip3 install -q --break-system-packages python-pptx
echo "== bwrap user namespaces (Ubuntu 24.04)"
if ! bwrap --ro-bind / / --unshare-user --unshare-net true 2>/dev/null; then
  echo 'kernel.apparmor_restrict_unprivileged_userns=0' | sudo tee /etc/sysctl.d/60-bwrap-userns.conf >/dev/null
  sudo sysctl -q -p /etc/sysctl.d/60-bwrap-userns.conf
fi
bwrap --ro-bind / / --unshare-user --unshare-net true && echo "bwrap ok"
echo "== harness"
mkdir -p ~/arcnave && tar xzf ~/harness.tgz -C ~/arcnave
cd ~/arcnave/harness
python3 -m venv .venv && . .venv/bin/activate && pip install -q --upgrade pip
pip install -q -r requirements.txt pyarrow pandas playwright
python -m playwright install --with-deps chromium >/dev/null 2>&1 && echo "chromium ok"
deactivate
echo "== node 22 + sandbox libs"
sudo bash ~/node22_install.sh
sudo /usr/local/bin/npm install -g --silent react react-dom react-icons sharp >/dev/null 2>&1 && echo "npm extra ok"
echo "== searxng"
sudo bash ~/searxng_install.sh
sudo cp ~/searxng_settings.yml /etc/searxng/settings.yml           # the desktop's settings (127.0.0.1:8888, json on)
grep -q secret_key /etc/searxng/settings.yml || sudo sed -i "s/^server:/server:\n  secret_key: \"$(openssl rand -hex 16)\"/" /etc/searxng/settings.yml
echo "SETUP_DONE"
