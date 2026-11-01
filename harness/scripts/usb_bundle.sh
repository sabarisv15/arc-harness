#!/usr/bin/env bash
# Build an offline update bundle (code + models + kiwix zim) for a school box with no internet.
# Usage: ./scripts/usb_bundle.sh /media/usb/arcnave   (then on the school box: ./install.sh --offline /media/usb/arcnave)
set -euo pipefail
DST="${1:?dest dir}"; mkdir -p "$DST/models" "$DST/wheels" "$DST/zim"
rsync -a --exclude data --exclude .git --exclude __pycache__ "$(dirname "$0")/.." "$DST/arcnave-harness"
pip download -d "$DST/wheels" vllm starlette uvicorn pyyaml sse-starlette pymupdf python-docx openpyxl python-pptx matplotlib 2>/dev/null || true
for m in ${ARCNAVE_BUNDLE_MODELS:-Inferact/Qwen3.8-27B-NVFP4 z-lab/Qwen3.8-27B-DFlash2 perplexity-ai/pplx-embed-v2-0.6b perplexity-ai/pplx-pii}; do
  hf download "$m" --local-dir "$DST/models/$(echo $m | tr / _)" || echo "skip $m"
done
[[ -n "${ARCNAVE_ZIM_DIR:-}" ]] && cp "$ARCNAVE_ZIM_DIR"/*.zim "$DST/zim/" || true
sha256sum $(find "$DST" -type f -size +1M) > "$DST/CHECKSUMS.txt"
echo "bundle at $DST ($(du -sh "$DST" | cut -f1))"
