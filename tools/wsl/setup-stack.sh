#!/usr/bin/env bash
# Run from Windows with:
# wsl -d Ubuntu-24.04 -u root -- bash /mnt/d/arc-harness/tools/wsl/setup-stack.sh
# Run after setup-sandbox.sh. Uses the paths already selected by the WSL harness.
set -euo pipefail

if [[ $EUID != 0 || ! -x /opt/arcnave/venv/bin/python ]]; then
  echo 'Run setup-sandbox.sh first, then run this script as root.' >&2
  exit 1
fi

export DEBIAN_FRONTEND=noninteractive
umask 022
apt-get -o Acquire::Retries=3 update -q
apt-get -o DPkg::Lock::Timeout=300 -o Acquire::Retries=3 install -y --no-install-recommends \
  bubblewrap socat curl wget git gh jq ripgrep sqlite3 zip unzip build-essential pkg-config \
  poppler-utils tesseract-ocr tesseract-ocr-eng \
  libreoffice-core libreoffice-writer libreoffice-calc libreoffice-impress ure-java default-jre-headless \
  ghostscript imagemagick ffmpeg pandoc python3 python3-pip python3-venv

npm --prefix /usr/local install --global --no-audit --no-fund playwright sharp docx pptxgenjs
# https://playwright.dev/docs/browsers describes common browser storage and dependency installation.
install -d -m 0755 /opt/arcnave/ms-playwright
# Playwright launches apt itself. Wait if Ubuntu's unattended upgrade has the package lock.
apt_config=$(mktemp)
pip_tmp=$(mktemp -d /opt/arcnave/pip-tmp.XXXXXX)
trap 'rm -f -- "$apt_config"; rmdir -- "$pip_tmp" 2>/dev/null || true' EXIT
printf 'DPkg::Lock::Timeout "300";\nAcquire::Retries "3";\n' > "$apt_config"
APT_CONFIG="$apt_config" PLAYWRIGHT_BROWSERS_PATH=/opt/arcnave/ms-playwright \
  /usr/local/bin/playwright install --with-deps chromium

# Keep pip's download staging on the Linux filesystem under /opt/arcnave.
# https://docs.python.org/3.12/library/venv.html documents isolated package installation.
TMPDIR="$pip_tmp" /opt/arcnave/venv/bin/python -m pip install --disable-pip-version-check \
  pymupdf==1.28.2 pdfplumber pypdf pypdfium2 pdf2image pytesseract reportlab \
  openpyxl xlrd python-docx python-pptx \
  numpy pandas scipy matplotlib pillow pillow-heif opencv-python-headless \
  beautifulsoup4 lxml requests pyyaml markdown-it-py markdownify pytest
/opt/arcnave/venv/bin/python -m pip check

repo_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
for office in soffice libreoffice lowriter localc loimpress; do
  install -m 0755 "$repo_root/tools/wsl/libreoffice-headless" "/opt/arcnave/bin/$office"
done
install -D -m 0644 "$repo_root/harness/tools/page_probe.js" /opt/arcnave/tools/page_probe.js
bash "$repo_root/tools/wsl/setup-extra-tools.sh"
