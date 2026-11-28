#!/bin/bash
# SearXNG for the harness's web_search tool (owner choice 2026-11-10). Steps follow docs.searxng.org
# "Step by step installation" (admin/installation-searxng); uwsgi left out: we run searx.webapp directly.
# Run as root inside the Ubuntu-24.04 distro: bash /mnt/d/wsl/searxng_install.sh
set -euo pipefail
apt-get update -qq
apt-get install -y python3-dev python3-babel python3-venv python-is-python3 git build-essential \
  libxslt-dev zlib1g-dev libffi-dev libssl-dev
id searxng >/dev/null 2>&1 || useradd --shell /bin/bash --system --home-dir /usr/local/searxng \
  --comment 'Privacy-respecting metasearch engine' searxng
mkdir -p /usr/local/searxng && chown -R searxng:searxng /usr/local/searxng
sudo -H -u searxng bash -c '
set -e
cd /usr/local/searxng
[ -d searxng-src ] || git clone https://github.com/searxng/searxng searxng-src
[ -d searx-pyenv ] || python3 -m venv searx-pyenv
. searx-pyenv/bin/activate
pip install -q -U pip setuptools wheel pyyaml msgspec typing-extensions pybind11
cd searxng-src && pip install -q --use-pep517 --no-build-isolation -e .
git rev-parse HEAD
'
mkdir -p /etc/searxng
if [ ! -f /etc/searxng/settings.yml ]; then
  cp /usr/local/searxng/searxng-src/utils/templates/etc/searxng/settings.yml /etc/searxng/settings.yml
  sed -i -e "s/ultrasecretkey/$(openssl rand -hex 16)/g" /etc/searxng/settings.yml
fi
echo INSTALL_OK
