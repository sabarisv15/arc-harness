#!/usr/bin/env bash
# Build an offline update bundle (code + wheels + debs + models) for a school box with no internet.
# Usage: ./scripts/usb_bundle.sh /media/usb/arcnave   (then on the school box: ./install.sh --offline /media/usb/arcnave)
# 2026-11-07 (audit F13): the bundle now holds what install.sh --offline needs: wheels for the TARGET platform
# (pip download --platform/--python-version, pip docs "Downloading for a different platform"), the Debian packages
# (apt-get download: bubblewrap, poppler, LibreOffice, fonts), and the served model only. .venv / bench are left out.
set -euo pipefail
DST="${1:?dest dir}"; mkdir -p "$DST/models" "$DST/wheels" "$DST/debs" "$DST/zim"
SRC="$(cd "$(dirname "$0")/.." && pwd)"
PY="${ARCNAVE_BUNDLE_PY:-3.12}"            # the school box's python3 version (python3 --version there)
rsync -a --exclude data --exclude .git --exclude __pycache__ --exclude .venv --exclude '.venv-*' --exclude bench \
      --exclude '*.bak*' "$SRC/" "$DST/arcnave-harness/"
echo "== wheels (manylinux x86_64, python $PY)"
pip download -d "$DST/wheels" --only-binary=:all: --platform manylinux2014_x86_64 --python-version "$PY" \
    starlette uvicorn pyyaml sse-starlette python-multipart httpx truststore python-docx openpyxl python-pptx \
    matplotlib Pillow pdfplumber
echo "== debs (apt-get download on a box of the same Ubuntu release)"
( cd "$DST/debs" && apt-get download bubblewrap poppler-utils fonts-noto-core fonts-noto-tamil tmux \
    libreoffice-core libreoffice-writer libreoffice-impress libreoffice-calc python3-matplotlib python3-pil \
    python3-openpyxl python3-docx python3-numpy 2>/dev/null ) || echo "!! some debs missing: run on the same Ubuntu release as the school box"
for m in ${ARCNAVE_BUNDLE_MODELS:-Inferact/Qwen3.8-27B-NVFP4}; do
  hf download "$m" --local-dir "$DST/models/$m" || echo "skip $m"     # the same repo path HF_HUB_OFFLINE expects
done
[[ -n "${ARCNAVE_ZIM_DIR:-}" ]] && cp "$ARCNAVE_ZIM_DIR"/*.zim "$DST/zim/" || true
find "$DST" -type f -size +1M -print0 | xargs -0 sha256sum > "$DST/CHECKSUMS.txt"
echo "bundle at $DST ($(du -sh "$DST" | cut -f1))"
