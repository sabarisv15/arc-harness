#!/usr/bin/env bash
# Arcnave harness installer (Ubuntu 22.04/24.04). Run as a normal user with sudo.
#   ./install.sh            online install
#   ./install.sh --offline /media/usb/arcnave   offline from a USB bundle
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
OFFLINE=""; [[ "${1:-}" == "--offline" ]] && OFFLINE="${2:?bundle dir}"
echo "== system packages"
sudo apt-get update -qq
sudo apt-get install -y -qq bubblewrap poppler-utils git python3 python3-venv python3-pip fonts-noto-core tmux || { echo "!! apt install failed — fix and re-run"; exit 1; }
sudo apt-get install -y -qq fonts-noto-tamil wkhtmltopdf 2>/dev/null || echo "(optional packages fonts-noto-tamil/wkhtmltopdf not available on this release — Tamil glyphs are in fonts-noto-core)"
echo "== sandbox python deps (the bwrap sandbox uses /usr/bin/python3, not the venv)"
sudo apt-get install -y -qq python3-matplotlib python3-pil python3-openpyxl python3-docx python3-numpy >/dev/null || echo "!! sandbox python deps failed"
python3 -c "import pptx" 2>/dev/null || sudo pip3 install -q python-pptx 2>/dev/null || sudo pip3 install -q --break-system-packages python-pptx
echo "== LibreOffice (pptx/docx -> pdf, correct Tamil shaping)"
sudo apt-get install -y -qq --no-install-recommends libreoffice-core libreoffice-writer libreoffice-impress >/dev/null || echo "(libreoffice not installed — html2pdf falls back)"
# Ubuntu 24.04: unprivileged user namespaces need an AppArmor profile for bwrap
if [[ -f /etc/apparmor.d/bwrap-userns-restrict ]]; then sudo apparmor_parser -r /etc/apparmor.d/bwrap-userns-restrict || true; fi
if ! bwrap --ro-bind / / --unshare-user --unshare-net true 2>/dev/null; then
  echo "!! bwrap user namespaces blocked. Fix: sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0 (and persist in /etc/sysctl.d/) — or install the apparmor profile. Harness is FAIL-CLOSED until this works."
fi
echo "== python env"
python3 -m venv "$HERE/.venv" && source "$HERE/.venv/bin/activate" && pip install -q --upgrade pip
if [[ -n "$OFFLINE" ]]; then pip install -q --no-index --find-links "$OFFLINE/wheels" starlette uvicorn pyyaml sse-starlette httpx pymupdf python-docx openpyxl python-pptx matplotlib vllm || true
else pip install -q starlette uvicorn pyyaml sse-starlette httpx pymupdf python-docx openpyxl python-pptx matplotlib; fi
echo "== vLLM (skipped if present). For Blackwell NVFP4 use vLLM >= 0.27; DFlash2 needs a build with dflash support."
python -c "import vllm" 2>/dev/null || { [[ -z "$OFFLINE" ]] && pip install -q vllm || true; }
echo "== FlashInfer prebuilt kernels (vLLM pins flashinfer-python; needs matching jit-cache OR nvcc on PATH)"
FI_VER=$(python -c "import flashinfer,sys;print(flashinfer.__version__)" 2>/dev/null || true)
if [[ -n "$FI_VER" && -z "$OFFLINE" ]]; then
  pip install -q "flashinfer-jit-cache==${FI_VER}+cu130" --extra-index-url https://flashinfer.ai/whl/cu130 2>/dev/null \
    || pip install -q "flashinfer-jit-cache==${FI_VER}+cu129" --extra-index-url https://flashinfer.ai/whl/cu129 2>/dev/null \
    || echo "(flashinfer-jit-cache ${FI_VER} not found; serve.sh adds /usr/local/cuda/bin to PATH so nvcc JIT works, else use ARCNAVE_VLLM_EXTRA='--attention-backend TRITON_ATTN')"
fi
echo "== dirs"; mkdir -p "$HERE/data"
if [[ -n "$OFFLINE" ]]; then mkdir -p "$HOME/.cache/huggingface" && cp -r "$OFFLINE/models/." "$HERE/data/models/" 2>/dev/null || true; export HF_HUB_OFFLINE=1; fi
echo "== systemd units (optional): sudo cp systemd/*.service /etc/systemd/system/ && sudo systemctl enable --now arcnave-vllm arcnave-harness"
echo "== sandbox self-test"; ARCNAVE_DATA_DIR="$HERE/data" python - <<'PY'
from harness.sandbox import Sandbox; s=Sandbox("data/_probe"); s.self_test(); print("sandbox:", s.backend, s.ok, s.reason)
PY
echo "== done. Next: ./serve.sh mtp   (vLLM)   then   ./run.sh   (harness on :8080)"
