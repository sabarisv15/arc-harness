#!/usr/bin/env bash
# Arcnave harness installer (Ubuntu 22.04/24.04). Run as a normal user with sudo.
#   ./install.sh            online install
#   ./install.sh --offline /media/usb/arcnave   offline from a USB bundle
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
OFFLINE=""; [[ "${1:-}" == "--offline" ]] && OFFLINE="${2:?bundle dir}"
echo "== system packages"
if [[ -n "$OFFLINE" ]]; then
  # 2026-11-07 (audit F13): offline, apt-get update/install reached for the network under set -e and aborted; the
  # bundle's debs install with dpkg (usb_bundle.sh puts them in debs/)
  if compgen -G "$OFFLINE/debs/*.deb" > /dev/null; then sudo dpkg -i "$OFFLINE"/debs/*.deb || sudo apt-get install -f -y --no-download || true
  else echo "(no debs in the bundle: bubblewrap, poppler-utils and LibreOffice must already be installed)"; fi
else
  sudo apt-get update -qq
  sudo apt-get install -y -qq bubblewrap poppler-utils git python3 python3-venv python3-pip fonts-noto-core tmux || { echo "!! apt install failed — fix and re-run"; exit 1; }
  sudo apt-get install -y -qq fonts-noto-tamil 2>/dev/null || echo "(fonts-noto-tamil not available on this release — Tamil glyphs are in fonts-noto-core)"
  echo "== sandbox python deps (the bwrap sandbox uses /usr/bin/python3, not the venv)"
  sudo apt-get install -y -qq python3-matplotlib python3-pil python3-openpyxl python3-docx python3-numpy >/dev/null || echo "!! sandbox python deps failed"
  # 2026-11-13 (GAIA run): scripts failed on `import pypdf` (the pdf skill's library; Anthropic's pdf skill uses it)
  # and pandas/bs4 were only on the bench VM; the system prompt lists them as installed
  sudo apt-get install -y -qq python3-pypdf python3-pandas python3-bs4 python3-lxml python3-requests >/dev/null || echo "!! sandbox python extras failed"
  # 2026-11-14 (GAIA run 2): Ubuntu 24.04 has no python3-pdfplumber, so `import pdfplumber` failed 219 times; the system
  # prompt lists it and Anthropic's pdf skill uses it. Installed like python-pptx above.
  python3 -c "import pdfplumber" 2>/dev/null || sudo pip3 install -q pdfplumber 2>/dev/null || sudo pip3 install -q --break-system-packages pdfplumber
  sudo apt-get install -y -qq python3-pdfplumber >/dev/null 2>&1 || echo "(python3-pdfplumber not packaged here: pdf-tools' table route falls back to bbox_rows.py)"
  python3 -c "import pptx" 2>/dev/null || sudo pip3 install -q python-pptx 2>/dev/null || sudo pip3 install -q --break-system-packages python-pptx
  echo "== LibreOffice (pptx/docx -> pdf, correct Tamil shaping; Calc for xlsx recalculation)"
  sudo apt-get install -y -qq --no-install-recommends libreoffice-core libreoffice-writer libreoffice-impress libreoffice-calc >/dev/null || echo "(libreoffice not installed — html2pdf falls back)"
fi
# Ubuntu 24.04: unprivileged user namespaces need an AppArmor profile for bwrap
if [[ -f /etc/apparmor.d/bwrap-userns-restrict ]]; then sudo apparmor_parser -r /etc/apparmor.d/bwrap-userns-restrict || true; fi
if ! bwrap --ro-bind / / --unshare-user --unshare-net true 2>/dev/null; then
  echo "!! bwrap user namespaces blocked. Fix: sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0 (and persist in /etc/sysctl.d/) — or install the apparmor profile. Harness is FAIL-CLOSED until this works."
fi
echo "== python env"
python3 -m venv "$HERE/.venv" && source "$HERE/.venv/bin/activate" && pip install -q --upgrade pip
if [[ -n "$OFFLINE" ]]; then pip install -q --no-index --find-links "$OFFLINE/wheels" -r "$HERE/requirements.txt" || { echo "!! offline wheel install failed (rebuild the bundle for this python: ARCNAVE_BUNDLE_PY=$(python3 -c 'import sys;print(f"{sys.version_info[0]}.{sys.version_info[1]}")'))"; exit 1; }
else pip install -q -r "$HERE/requirements.txt"; fi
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
if [[ -n "$OFFLINE" && -d "$OFFLINE/models" ]]; then
  # the model goes where HF_HUB_OFFLINE=1 looks for it (serve.sh loads the repo id): the hub cache, as `hf download`
  # laid it out in the bundle (models/<org>/<name>)
  mkdir -p "$HOME/.cache/huggingface/hub"
  for d in "$OFFLINE"/models/*/*/; do
    [[ -d "$d" ]] || continue
    org="$(basename "$(dirname "$d")")"; name="$(basename "$d")"
    tgt="$HOME/.cache/huggingface/hub/models--$org--$name/snapshots/offline"
    mkdir -p "$tgt" "$HOME/.cache/huggingface/hub/models--$org--$name/refs" && cp -rn "$d". "$tgt/" || true
    echo "offline" > "$HOME/.cache/huggingface/hub/models--$org--$name/refs/main"
  done
  export HF_HUB_OFFLINE=1
fi
echo "== systemd units (optional): sudo useradd -r -s /usr/sbin/nologin arcnave; sudo cp systemd/*.service systemd/*.timer /etc/systemd/system/;"
echo "   echo ARCNAVE_API_TOKEN=<secret> | sudo tee /etc/arcnave/harness.env; sudo systemctl enable --now arcnave-vllm arcnave-harness arcnave-nightly.timer"
echo "== sandbox self-test"; cd "$HERE"; ARCNAVE_DATA_DIR="$HERE/data" python - <<'PY'
from harness.sandbox import Sandbox; s=Sandbox("data/_probe"); s.self_test(); print("sandbox:", s.backend, s.ok, s.reason)
PY
echo "== done. Next: ./serve.sh mtp   (vLLM)   then   ./run.sh   (harness on :8080)"
