# ARCNAVE — Windows setup (as actually installed, 2026-10-22)

Repo root is `D:\seva1stchallenge`. Large assets stay out of git: `Samacheer books/`, `models/`, `tools/` and `data/` (see `.gitignore`).

## Installed components

| Component | Version | Location | Licence |
|---|---|---|---|
| Python | 3.12.10 (uv-managed venv) | `.venv/` | PSF |
| Python libraries | pypdfium2 5.14.0, lancedb 0.40.0, pyarrow 26.0.0, fastapi 0.159.1, uvicorn 0.54.0, pydantic 2.14.1, structlog 26.1.0, pytesseract 0.3.13, pytest 9.1.1 (dev) | `uv.lock` | BSD/Apache/MIT |
| Tesseract OCR | 5.4.0.20240606 (UB-Mannheim, via winget) | `C:\Program Files\Tesseract-OCR\` | Apache-2.0 |
| OCR language data | tessdata_best `tam`, `eng`, `osd` | `tools/tessdata/` | Apache-2.0 |
| llama.cpp (Vulkan) | b11819, Windows Vulkan x64 (zip SHA-256 `c3b2484d18258425fe3f69d0b6d07dce01501d6e010578dad3e53150a30df557`) | `tools/llama.cpp/` | MIT |
| llama.cpp (CUDA) | b11819, Windows CUDA 13.4 x64 (`d10029e6…250938`) + cudart (`738f8c25…fe668`) | `tools/llama.cpp-cuda/` | MIT; cudart DLLs under the NVIDIA CUDA EULA (redistributable runtime) |
| LLM | Qwen3.5-4B Q4_K_M GGUF (unsloth), 2.55 GiB | `models/qwen3.5-4b/` | Apache-2.0 |
| Embeddings | bge-m3 FP16 GGUF (gpustack), 1.08 GiB | `models/bge-m3/` | MIT |

## Reproduce from scratch (PowerShell)

```powershell
cd D:\seva1stchallenge
git init -b main
uv sync                                   # installs exactly what uv.lock pins

# Tesseract
winget install --id UB-Mannheim.TesseractOCR -e
New-Item -ItemType Directory -Force tools\tessdata
foreach ($l in 'tam','eng','osd') {
  Invoke-WebRequest "https://github.com/tesseract-ocr/tessdata_best/raw/main/$l.traineddata" -OutFile "tools\tessdata\$l.traineddata"
}
$env:TESSDATA_PREFIX = "D:\seva1stchallenge\tools\tessdata"
& "C:\Program Files\Tesseract-OCR\tesseract.exe" --list-langs        # expect eng, osd, tam

# llama.cpp (Vulkan). Check https://github.com/ggml-org/llama.cpp/releases for newer builds.
Invoke-WebRequest https://github.com/ggml-org/llama.cpp/releases/download/b11819/llama-b11819-bin-win-vulkan-x64.zip -OutFile tools\llama.zip
Expand-Archive tools\llama.zip tools\llama.cpp
# llama.cpp CUDA build for the RTX 4050 (needs an NVIDIA driver with CUDA 13 support)
Invoke-WebRequest https://github.com/ggml-org/llama.cpp/releases/download/b11819/llama-b11819-bin-win-cuda-13.4-x64.zip -OutFile tools\llama-cuda.zip
Invoke-WebRequest https://github.com/ggml-org/llama.cpp/releases/download/b11819/cudart-llama-bin-win-cuda-13.4-x64.zip -OutFile tools\cudart.zip
Expand-Archive tools\llama-cuda.zip tools\llama.cpp-cuda; Expand-Archive tools\cudart.zip tools\llama.cpp-cuda -Force

# Models
New-Item -ItemType Directory -Force models\qwen3.5-4b, models\bge-m3
Invoke-WebRequest https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/main/Qwen3.5-4B-Q4_K_M.gguf -OutFile models\qwen3.5-4b\Qwen3.5-4B-Q4_K_M.gguf
Invoke-WebRequest https://huggingface.co/gpustack/bge-m3-GGUF/resolve/main/bge-m3-FP16.gguf -OutFile models\bge-m3\bge-m3-FP16.gguf
```

## GPUs and measured performance (ASUS TUF A14 FA401UU)

The laptop has **two GPUs**:
- **RTX 4050 Laptop GPU:** 6 GB VRAM, driver 617.42.
- **Radeon 780M iGPU:** shares system RAM.

The RTX 4050 is an Optimus GPU. It sleeps when idle, and while asleep it does not appear in `Win32_VideoController`, `nvidia-smi` or Vulkan device lists. Wake it with `llama-server.exe --list-devices`.

Measurements are from `llama-bench` with Qwen3.5-4B Q4_K_M, a 2048-token prompt and 128 generated tokens, 3 runs each:

| Device / backend | Prompt (tok/s) | Generation (tok/s) |
|---|---|---|
| Radeon 780M, Vulkan | 365 | 17.7 |
| RTX 4050, Vulkan | 1,876 | 47.4 |
| **RTX 4050, CUDA** | **2,345** | **51.5** |

**Chosen placement:**
- The **LLM runs on the RTX 4050 via CUDA.**
- **Embeddings run on the 780M via Vulkan,** which keeps VRAM free for LLM KV slots.

Start both with `scripts\start-models.ps1`.

**Measured with both servers running (4 slots × 8K context, q8_0 KV):**
- RTX 4050 VRAM used: 3.6 of 6.1 GB.
- Grounded Tamil answer at 46 tok/s, with the correct `[p.83]` citation.
- An unanswerable question was refused, but with an extra sentence before the refusal phrase. The validator must therefore check whether the reply *contains* the refusal phrase, not whether it *equals* it.
- bge-m3: the Tamil query ranked the matching Tamil passage first (cos 0.73). The English passage with the same meaning came second (0.58). Unrelated passages scored about 0.33.

**Tamil OCR check:** 10th Tamil, PDF page 63. Its text layer has 90 defects; OCR output has 0, at about 6 s per page (300 dpi, `tam+eng`). A few OCR word errors remain, for example `டுசய்தல்` for செய்தல்.

**Not yet tested:** Qwen3.5-9B. It is 5.3 GiB at Q4_K_M, so it will not fit fully in 6 GB VRAM with KV slots and would need partial CPU offload.

## Gotchas found during setup
- **Tamil data location.** Writing `tessdata` under `Program Files` needs admin rights, so language data lives in `tools/tessdata`. Point Tesseract there with `TESSDATA_PREFIX`. pytesseract's `--tessdata-dir` option breaks on Windows because of how it quotes the path.
- **Zero-width characters in OCR output.** Tesseract inserts ZWNJ (`U+200C`) after the Tamil pulli. Strip it before indexing.
- **Explicit ports.** Recent llama.cpp builds changed the default server port. Always pass `--port`.
- **Smart App Control.** It can block llama.cpp DLLs on Windows 11 (llama.cpp issue #30258).
