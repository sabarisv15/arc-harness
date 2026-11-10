# Building blocks — sources (checked 2026-10-22)

[estimate] = reasoned, must be measured. "Unverified" = not confirmed.
Model licences marked ✔ were re-checked directly against the Hugging Face API in this session.

## LLM runtime (Windows + Radeon 780M)

### llama.cpp
- **Licence:** MIT — https://github.com/ggml-org/llama.cpp
- **Windows builds:** Vulkan, CPU, ROCm and OpenVINO zips on each release — https://github.com/ggml-org/llama.cpp/releases
- **Port change:** a recent release changed the default server port, so always pass `--port`.
- **Server:** OpenAI-compatible `/v1/chat/completions`, `/v1/embeddings` and `/v1/rerank` — https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md
- **Concurrency flags:**
  - `-np` sets the number of parallel slots; continuous batching is on by default.
  - `--kv-unified-per-slot` caps context per slot.
  - `-ctk/-ctv q8_0` quantises the KV cache.
- **Known Windows issues:**
  - Smart App Control blocks DLLs — https://github.com/ggml-org/llama.cpp/issues/30258
  - AMD Vulkan `DeviceLost` is sensitive to ubatch/context — https://github.com/ggml-org/llama.cpp/issues/20515
- **Docker GPU passthrough on Windows is NVIDIA-only** — https://docs.docker.com/desktop/features/gpu/

### Ollama
- **ROCm on Windows:** the list does not include the 780M (gfx1103) — https://docs.ollama.com/gpu
- **Vulkan:** supported. Users report needing `OLLAMA_VULKAN=1` and `OLLAMA_IGPU_ENABLE=1` on a 780M.
- **780M regressions:**
  - https://github.com/ollama/ollama/issues/16721
  - https://github.com/ollama/ollama/issues/17748
- **Default concurrency:** `OLLAMA_NUM_PARALLEL` is 1. RAM scales with NUM_PARALLEL × context — https://docs.ollama.com/faq

### LM Studio
- Licensed for "personal and / or internal business purposes" only. Service-bureau and SaaS use and sublicensing are prohibited — https://lmstudio.ai/terms

### Throughput references
- 780M with ROCm, Llama-2-7B Q4_0: prompt processing 263 tok/s, generation 19.6 tok/s. On CPU: 62 / 14.4 tok/s — https://llm-tracker.info/howto/AMD-GPUs
- gfx1103 iGPU with Vulkan, 7B Q4_0: prompt processing 199 tok/s, generation 18.8 tok/s — https://github.com/ggml-org/llama.cpp/discussions/10879
- [estimate] Qwen3.5-4B Q4_K_M: ~20–30 tok/s generation. Qwen3.5-9B: ~10–15 tok/s.

## Qwen models
- **Qwen3.5 family:** 0.8B / 2B / 4B / 9B / 27B / 35B-A3B / 122B-A10B / 397B-A17B (Feb 2026), all Apache-2.0 — https://huggingface.co/collections/Qwen/qwen35
  - ✔ Qwen/Qwen3.5-4B: apache-2.0, created 2026-02-27
  - ✔ Qwen/Qwen3.5-9B: apache-2.0, created 2026-02-27
  - ✔ unsloth/Qwen3.5-4B-GGUF: apache-2.0
- **Qwen3.5-9B card:** 262K native context, 201 languages (Tamil is not named), thinking on by default (`enable_thinking: False` turns it off), hybrid DeltaNet/attention architecture — https://huggingface.co/Qwen/Qwen3.5-9B
- **Non-Apache Qwen licences to avoid:**
  - Qwen2.5-3B (qwen-research) — https://huggingface.co/Qwen/Qwen2.5-3B-Instruct/blob/main/LICENSE
  - Qwen2.5-72B (qwen)
  - Qwen3.8-Flash-Next (Qwen Community License) — https://huggingface.co/Qwen/Qwen3.8-Flash-Next/blob/main/LICENSE
- **Tamil evidence (Qwen3 report, Belebele "Dravidian" average):** https://arxiv.org/html/2505.09388v1
  - Qwen3-4B: 74.3 thinking / 65.5 non-thinking
  - Qwen3-14B: 81.0
  - There is **no Tamil-specific figure for Qwen3.5**.
- **Fallback models:**
  - Gemma 4 E4B is Apache-2.0 — https://huggingface.co/google/gemma-4-E4B-it
  - Sarvam-30B is Apache-2.0 and lists Tamil — https://huggingface.co/sarvamai/sarvam-30b

## Embeddings and rerankers

### Embedding models
| Model | Licence | Key facts | Source |
|---|---|---|---|
| ✔ BAAI/bge-m3 | MIT | 1024-d dense plus sparse and ColBERT outputs; 8192 tokens | https://huggingface.co/BAAI/bge-m3 |
| ✔ Qwen/Qwen3-Embedding-0.6B-GGUF | Apache-2.0 | Up to 1024-d (MRL); 32K tokens | https://huggingface.co/Qwen/Qwen3-Embedding-0.6B |
| intfloat/multilingual-e5-large | MIT | Lists `ta` | https://huggingface.co/intfloat/multilingual-e5-large |

### Tamil retrieval evidence
- IndicMSMARCO: bge-m3 leads 8 of 13 Indian languages, with Tamil MRR 0.49 — https://arxiv.org/pdf/2506.01615
- MIRACL has no Tamil — https://github.com/project-miracl/miracl

### Rerankers
| Model | Licence | Source |
|---|---|---|
| bge-reranker-v2-m3 | Apache-2.0 | https://huggingface.co/BAAI/bge-reranker-v2-m3 |
| Qwen3-Reranker-0.6B | Apache-2.0 | https://huggingface.co/Qwen/Qwen3-Reranker-0.6B |

## OCR and PDF
- **Tesseract 5.5.x:** Apache-2.0 — https://github.com/tesseract-ocr/tesseract
  - `tam.traineddata` comes in tessdata_best (6.0 MB) and fast (3.2 MB) variants — https://github.com/tesseract-ocr/tessdata_best
  - Windows build: https://github.com/UB-Mannheim/tesseract/wiki
- **PaddleOCR PP-OCRv5:** Apache-2.0. `ta_PP-OCRv5_mobile_rec` scores 94.2 % on PaddleOCR's own Tamil set — https://www.paddleocr.ai/latest/en/version3.x/algorithm/PP-OCRv5/PP-OCRv5_multi_languages.html
- **RapidOCR:** ONNX runtime for these models; Docling notes Tamil is on PP-OCRv5 — https://docling-project.github.io/docling/concepts/OCR/
- **Surya / Marker:**
  - Code is Apache-2.0.
  - **Weights are free only below US$5M revenue/funding** — https://github.com/datalab-to/surya#commercial-usage
  - Surya reports Tamil at 89.9 % — https://github.com/datalab-to/surya/blob/master/static/docs/multilingual.md
- **Docling:** MIT — https://github.com/docling-project/docling
- **PDF libraries:**
  - **PyMuPDF: AGPL-3.0 or commercial** — https://pymupdf.readthedocs.io/en/latest/about.html
  - pypdf: BSD-3 — https://pypi.org/project/pypdf/
  - pdfplumber: MIT — https://pypi.org/project/pdfplumber/
  - pypdfium2: BSD-3/Apache-2.0 — https://pypi.org/project/pypdfium2/
- **Legacy Tamil encodings (TSCII, TAM, TAB, Bamini…):** open-tamil `txt2unicode` (MIT) — https://github.com/Ezhil-Language-Foundation/open-tamil/tree/main/tamil/txt2unicode. The Samacheer PDFs we probed did *not* need it, because their text layer is Unicode.

## Vector stores
| Store | Licence | Search / notes | Source |
|---|---|---|---|
| LanceDB | Apache-2.0 | Embedded; full-text search with icu/ngram tokenizers and a Tamil stemmer | https://docs.lancedb.com/search/full-text-search |
| sqlite-vec | MIT/Apache-2.0 | Pre-v1 | https://github.com/asg017/sqlite-vec |
| SQLite FTS5 | public domain | `unicode61` tokenises only L*/N*/Co by default, so add `M*` for Tamil marks [inference; test it] | https://www.sqlite.org/fts5.html |
| Qdrant | Apache-2.0 | Local mode is intended for prototyping | https://github.com/qdrant/qdrant-client |

## KV cache sizing [estimate, from config.json]
- **Qwen3.5-4B/9B:** about 32 KiB per token in f16 (only 8 full-attention layers). An 8K slot is about 0.3 GB, so 8 slots × 8K ≈ 2.4 GB.
- **Qwen3-8B:** about 144 KiB per token. An 8K slot is about 1.1 GB.
- Sources:
  - https://huggingface.co/Qwen/Qwen3.5-9B/blob/main/config.json
  - https://huggingface.co/Qwen/Qwen3-8B/blob/main/config.json
