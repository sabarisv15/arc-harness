# ARCNAVE — Stage 1 & 2: Research, Reuse Strategy and Architecture

*The Super Intelligent Library — prepared 2026-10-22. No application code exists yet.*

Status legend: **Verified** = checked against an official source or measured on this machine.
**Estimate** = reasoned, must be measured. **Unverified** = could not confirm.

---

## 0. What was measured locally (Verified)

### Workspace
- Textbooks live in `Samacheer books/` (not `books/`): **178 PDFs, 9.7 GB**, Classes 8–12, TM + EM.
- 3 exact duplicates (SHA-256): `11th_Bussiness Maths_TM_Text (1).pdf`, `11th_Chemistry_Vol-2_English Medium_Text (1).pdf`, `12th_Basic Automobile Engineering_English Medium_Text (1).pdf`. Ingestion must de-duplicate by hash.
- Dev machine is an ASUS TUF A14:
  - Ryzen 7 8845HS (8C/16T) and **15.3 GB RAM**.
  - Radeon 780M iGPU **plus an RTX 4050 Laptop GPU (6 GB VRAM)**. The RTX 4050 was asleep (Optimus) during the first inventory and was wrongly reported as absent; corrected 2026-10-22.
  - Python 3.12.10, uv, Docker 29.6, Git, Node.
  - Installed tooling and measured speeds are in [02-setup-windows.md](02-setup-windows.md).
- Network during this session was slow (~17 KB/s to PyPI at one point). Model downloads (2–6 GB) may need to be scheduled.

### Text-layer quality of the Samacheer PDFs (pypdfium2 probe)
The Tamil text layer is **real Unicode in logical order**, not a legacy-font encoding. That is good news, because most pages do not need OCR. But there are systematic defects:

| Book | Pages | Pages with `U+FFFD` | **Heavily broken Tamil pages** | PDF index − printed page no. |
|---|---|---|---|---|
| 10th Science TM | 360 | 148 | 2 | 8 |
| 10th Tamil | 248 | 92 | **209** | 10 |
| 8th Science TM | 304 | 136 | **85** | 4 |
| 9th Social Science TM | 344 | 189 | **149** | 6 |
| 12th Physics Vol-1 TM | 352 | 43 | 0 (163 pages with symbol-font/PUA math) | 8 |
| 12th History TM | 312 | 157 | 4 | 4 |
| 10th Science EM | 360 | 27 | 0 | 8 |

The defects fall into four kinds:
1. **Split two-part vowel signs.** For example `ப�ொருளின்`: a `U+FFFD` sits between the consonant and ொ/ோ. These can be repaired with a deterministic normalisation rule.
2. **Duplicated marks and broken spacing.** For example `போோன்்றவற்்றறை` and `திரும ண த் ்ததை`. These pages need OCR or a repair pass, and must be detected per page. The rate is not per book: it ranges from 0.6 % to 84 % of pages.
3. **Equations.** These come out as garbage: symbol fonts, Private-Use-Area glyphs, flattened fractions. Text RAG cannot be trusted for formulas, so math answers must cite and show the **page image**.
4. **Printed page numbers differ from PDF page indices.** The offset is 4–10 depending on the book, and it changes inside front matter. Citations must show the printed page and store both numbers.

**Consequence:** a per-page quality score that routes each page to *direct text*, *normalise*, or *OCR* is ARCNAVE-specific work. None of the evaluated products does this.

---

## 1. Repository comparison (Stage 1)

| | AnythingLLM | RAGFlow | OpenAI Agents SDK | Claude Cookbooks |
|---|---|---|---|---|
| What | All-in-one desktop/Docker document-chat app | Heavy RAG engine with layout-aware parsing | Python orchestration library | Notebook recipes for the Claude API |
| Version (Oct 2026) | v1.18.0 (2026-10-13) | v0.27.2 stable; v1.0.0-rc2 (Go rewrite) | `openai-agents` 0.24.0 (pre-1.0) | Rolling, no releases |
| License | MIT | Apache-2.0 (no trademark grant); "EE" edition scope **unverified** | MIT | MIT |
| Runs on | Native Windows desktop; Docker | **Docker, Linux x86 only**; ES/Infinity + MySQL + MinIO + NATS + Kvrocks | Any Python ≥3.10 | Needs cloud Claude API |
| Min. hardware | 16 GB RAM, 8 cores recommended | 16 GB RAM, 4 cores, 50 GB disk **before** a local LLM | n/a | n/a |
| Local Qwen | Yes (built-in llama.cpp w/ Vulkan, Ollama, OpenAI-compatible) | Yes, via Ollama/vLLM | Yes, via any OpenAI-compatible endpoint | No |
| Tamil OCR | tesseract.js `tam`, but **only if the whole PDF has no text** | DeepDoc OCR languages undocumented (historically EN/ZH); PaddleOCR route possible, **unverified** | n/a | n/a |
| Page citations | **No.** Page numbers are dropped before chunking | Returns `positions` (format undocumented) | n/a | Cloud-only `page_location` schema |
| Roles | Admin/Manager/Default; **multi-user is Docker-only** | Team owner/invite/normal | n/a | n/a |
| Phones home by default | PostHog telemetry (`DISABLE_TELEMETRY=true`); first-run model downloads | HF model downloads; telemetry unverified | **Tracing exports to OpenAI** (`OPENAI_AGENTS_DISABLE_TRACING=1`) | Cloud APIs |

### Verdicts
- **AnythingLLM: reference and benchmark baseline, not the product.** It has the best Windows/AMD fit and an MIT licence. It fails three ARCNAVE essentials. It has no page citations. Its OCR fallback never fires for the partially broken pages measured above, because those PDFs still contain text. Its multi-user mode is Docker-only, with roles that don't map to student/teacher. Fixing these means forking a fast-moving Node codebase. Use it for a quick side-by-side answer-quality check against the ARCNAVE pipeline.
- **RAGFlow: reference only.** Its parser-pipeline design and positional citations are worth studying. Its footprint (5+ services, ≥16 GB before the LLM, Linux/Docker only, 1.0 still a release candidate) is wrong for a solo developer on a 15 GB Windows laptop and for small school servers. Revisit only if a 32 GB+ Linux server becomes the standard deployment.
- **OpenAI Agents SDK: optional library, added later.** It is not needed for the core retrieve → generate → validate path. A plain function is simpler and more testable with a small local model. Consider it in Stage 6 for quiz generation and guardrail chains, with tracing disabled and a local trace processor writing to ARCNAVE's own logs. Pin the version because it is pre-1.0.
- **Claude Cookbooks: design and evaluation reference only.** Borrow the contextual-retrieval idea, the `page_location`-style citation schema, test-case generation, and eval patterns. Nothing in it runs offline.

Source URLs for every claim above are in `docs/research/repositories.md` and `docs/research/building-blocks.md`.

---

## 2. License and commercial-use caveats

| Component | License | Caveat |
|---|---|---|
| Qwen3.5 0.8B/2B/4B/9B | Apache-2.0 (verified on HF) | Safe. Avoid Qwen2.5-3B (qwen-research) and Qwen2.5-72B / Qwen3.8-Flash-Next (custom licences) |
| bge-m3 | MIT (verified) | — |
| Qwen3-Embedding-0.6B (GGUF) | Apache-2.0 (verified) | — |
| llama.cpp | MIT | Windows Smart App Control may block bundled DLLs (open issue) |
| Tesseract + `tam` tessdata | Apache-2.0 | — |
| PaddleOCR / RapidOCR | Apache-2.0 | — |
| pypdfium2 / pypdf / pdfplumber | BSD/Apache, BSD, MIT | PDFium third-party notices must ship |
| **PyMuPDF** | **AGPL-3.0 or paid** | Avoid unless ARCNAVE is AGPL or a licence is bought |
| **Surya / Marker weights** | OpenRAIL-M variant: free < US$5M revenue/funding | Risky for a commercial vendor; avoid by default |
| **LM Studio** | Proprietary; internal-use terms | Cannot be bundled or redistributed to schools |
| Ollama | MIT | Usable, but 780M support is flag-dependent and regression-prone |
| AnythingLLM / Agents SDK / Cookbooks | MIT | Keep copyright notices if any code is reused |
| RAGFlow | Apache-2.0 | No trademark rights; keep NOTICE |
| **Textbook PDFs** | Govt. of Tamil Nadu / TNSCERT copyright | **Confirm redistribution rights** before shipping the PDFs, page images or extracted text in a commercial product. This is outside software licensing and needs legal advice |

Licence status changes. Re-verify every model and dependency licence before any commercial release.

---

## 3. Recommended reuse strategy

**Build a small Python application; integrate proven libraries; reuse no full platform.**

| Layer | Decision | Choice |
|---|---|---|
| LLM runtime | **Integrate as service** | `llama-server` (llama.cpp, Vulkan build), native Windows, OpenAI-compatible API |
| LLM | **Use as-is** | Qwen3.5-4B Q4_K_M (thinking off). 9B and Gemma 4 E4B as eval challengers |
| Embeddings | **Use as-is, chosen by bake-off** | bge-m3 (best published Tamil retrieval evidence) vs Qwen3-Embedding-0.6B |
| Reranker (Stage 4+) | Use as-is | bge-reranker-v2-m3 or Qwen3-Reranker-0.6B |
| PDF text + rendering | **Integrate as library** | pypdfium2 |
| OCR fallback | Integrate as library | Tesseract `tam+eng` first (simple on Windows); RapidOCR PP-OCRv5 `ta` as second engine to compare |
| Vector + keyword store | Integrate as library | LanceDB embedded (vector + FTS, `ngram`/`icu` tokenizer) with reciprocal-rank fusion. Fallback: SQLite + sqlite-vec + FTS5 with `categories 'L* N* Co M*'` |
| API/UI | Integrate frameworks | FastAPI backend; simple web UI (Stage 5) |
| Agents framework | Defer | Re-evaluate the Agents SDK in Stage 6 |
| **Build for ARCNAVE** | — | Everything in §7 |

Why no full platform: every candidate fails at least one hard requirement (Tamil page-level quality routing, page-exact citations, student/teacher roles, offline Windows on 15 GB). Adapting one means maintaining a fork bigger than the ARCNAVE code itself.

---

## 4. Smallest practical architecture (Stage 2)

```
             ┌───────────── offline ingestion (CLI) ─────────────┐
 PDF ──► hash/dedupe ──► per-page extract (pypdfium2)
                          └► quality score ──► ok │ normalise │ OCR (tesseract tam+eng)
                          └► printed-page map, chapter detection
                          └► chunk (chapter/section aware) + metadata
                          └► embed ──► LanceDB (vectors + FTS) ; page images (JPEG)
             └───────────────────────────────────────────────────┘

 Student question ──► FastAPI ──► retrieve (hybrid + RRF, filter by class/subject/medium)
                                    └► evidence gate: enough evidence? ── no ──► "not found in textbook"
                                    └► prompt w/ numbered evidence ──► llama-server (Qwen)
                                    └► validate: citations reference retrieved pages only
                                    └► answer + [book, printed page] + page thumbnail
                         every step ──► structured JSON log (trace id, timings, chunk ids)
```

Processes on one machine: **one Python app**, **one `llama-server` for chat**, and embeddings either in-process or through a second `llama-server`. There is no Docker, no database server and no message queue.

Repository layout (created in Stage 3):
```
arcnave/
  CLAUDE.md, README.md, pyproject.toml (uv), .env.example
  src/arcnave/{config,ingest,quality,retrieve,generate,validate,api,logging}.py
  tests/  eval/datasets/  eval/reports/
  data/   (gitignored: index, page images, logs)
  models/ (gitignored)
  docs/
```

---

## 5. Hardware and storage

### Dev machine (this laptop): fine for Stages 3–6

> **Update 2026-10-22 (measured):** the laptop has an RTX 4050 with 6 GB VRAM.
> - Qwen3.5-4B Q4_K_M on CUDA: **2,345 tok/s prompt, 51.5 tok/s generation**.
> - The 780M alone: 365 / 17.7 tok/s.
> - The LLM now runs in VRAM (3.6 GB with 4 × 8K slots), which removes ~4 GB from the system-RAM budget below.
> - Embeddings run on the 780M.
>
> The original estimates are kept below for comparison.
**Estimate**, to be measured with `llama-bench`:
- Qwen3.5-4B Q4_K_M generates roughly 20–30 tok/s for a single user on the 780M via Vulkan.
- The iGPU's main win is prompt processing, about 3–4× faster than the CPU. That matters most for RAG.
- 9B is roughly 10–15 tok/s and tight on 15 GB.

### RAM budget for the prototype (Estimate)
| Item | RAM |
|---|---|
| Qwen3.5-4B Q4_K_M | ~2.6 GB |
| KV cache, 4 slots × 8K (q8_0) | ~1–1.5 GB |
| Embedder (bge-m3) | ~1.2–2.3 GB |
| App + LanceDB + OCR | ~1–1.5 GB |
| Windows + browser | ~5–6 GB |
| **Total** | **~11–13 GB.** This works but has little headroom. Close other apps |

### Concurrency
Concurrency targets of 5, 10 and 25 users are unproven until Stage 7. Plan on `-np 4–8` slots with queuing; 25 users rarely generate at the same instant.

**Suggested school server (Estimate; validate in Stage 7):**
| Users | Server |
|---|---|
| 5–10 | 32 GB RAM, 8+ core CPU. An iGPU like the 780M is acceptable |
| 25 | 32–64 GB RAM plus a discrete GPU with 12–16 GB VRAM. NVIDIA is the simplest; AMD works through Vulkan |

### Storage (Estimate)
| Item | Size |
|---|---|
| Source PDFs | 9.7 GB |
| Models (Qwen 4B + 9B challenger + embedder + reranker + OCR) | ~10 GB |
| Page images for citations: ~60k pages × ~150 KB | ~9 GB |
| Vector index: ~200k chunks × 1024-d float32 | ~1 GB |
| **Plan** | **≥ 40 GB free.** D: has 335 GB |

---

## 6. Minimal first milestone (Stage 3 → 4)

**Scope:** one book, `10th_Science_TM_Text.pdf` (Tamil medium, 360 pages). It has a mostly clean Unicode layer, 148 pages with fixable `U+FFFD` splits, 2 heavily broken pages, and an offset of 8 between PDF index and printed page. Its pair `10th_Science_EM_Text.pdf` is the English control.

**Deliverables:**
1. `arcnave ingest <pdf>` produces a page table (text, quality score, route, printed page, chapter), chunks, embeddings and page thumbnails.
2. `arcnave ask "<question>"` produces an answer with `[book, printed page]` citations. When evidence is insufficient, it refuses with "This is not in your textbook".
3. An eval set of ~40 hand-checked questions: 25 Tamil, 10 English, 5 deliberately unanswerable. Each lists its expected page(s).
4. An eval report covering four measures: retrieval hit@5 on the expected page, citation correctness, refusal correctness and latency (p50/p95).
5. Pytest tests for the normaliser, quality scorer, page-number mapping and citation validator.

**Exit criteria (proposed):** hit@5 ≥ 80 %, zero citations to non-retrieved pages, all 5 unanswerable questions refused, and p95 latency < 20 s on this laptop. If Tamil hit@5 is low, run the embedding bake-off (bge-m3 vs Qwen3-Embedding) before changing anything else.

**Explicitly out of scope:** UI, roles, quizzes, diagrams, analytics and more books.

---

## 7. Features that must be built specifically for ARCNAVE

1. **Per-page Tamil quality scoring and routing.** Route each page to direct, normalise or OCR, with a `U+FFFD`/vowel-sign repair normaliser.
2. **Printed-page mapping and chapter/section detection** for Samacheer layouts.
3. **Citation contract.** Answers may only cite retrieved chunks. Show the printed page and a thumbnail, and use page images for equations.
4. **Evidence gate.** Refuse with "not in your textbook" instead of answering from model memory.
5. **Curriculum filters.** Class, subject, medium, volume, chapter; plus cross-medium lookup (TM question → EM page).
6. **Library-period UX.** Explore a book, ask, see the page, practise. Not a chatbot shell.
7. **Quiz generation grounded in pages,** with teacher review before use.
8. **Visual learning.** Schema-validated graph, diagram and animation templates, plus a calculator tool.
9. **Roles.** Student / teacher / administrator, with a school-local auth model.
10. **Privacy-conscious teacher analytics.** Aggregate topic-level doubt patterns, with no per-student conversation history by default and minimum group sizes.
11. **Human-in-the-loop queues.** Low-quality OCR pages, flagged answers, teacher feedback.
12. **Evaluation harness and datasets** for Samacheer content in Tamil and English.
13. **Offline packaging.** Pre-downloaded models, telemetry off, no CDN assets, one-command start on Windows.

---

## 8. Windows setup commands

> Superseded by **[02-setup-windows.md](02-setup-windows.md)**, which lists exactly what was installed on 2026-10-22. The repo root is `D:\seva1stchallenge` itself, not an `arcnave/` subfolder. The original plan is kept below for reference.

```powershell
# 1. Project skeleton and Python env (uv + Python 3.12 already present)
cd D:\seva1stchallenge
git init
uv init --package arcnave --python 3.12
uv add pypdfium2 lancedb pyarrow fastapi uvicorn pydantic pydantic-settings structlog httpx pytest

# 2. Tesseract OCR with Tamil (UB-Mannheim build)
winget install --id UB-Mannheim.TesseractOCR -e
#   then place tessdata_best tam.traineddata into C:\Program Files\Tesseract-OCR\tessdata
#   https://github.com/tesseract-ocr/tessdata_best/raw/main/tam.traineddata
tesseract --list-langs   # must list: eng, tam

# 3. llama.cpp (Vulkan build, native Windows)
#   Download the latest  llama-<build>-bin-win-vulkan-x64.zip  from
#   https://github.com/ggml-org/llama.cpp/releases  and unzip to D:\seva1stchallenge\tools\llama.cpp
#   (Verify the exact asset name on the release page; the GitHub API was rate-limited during research.)

# 4. Models (one-time online download)
uv tool install "huggingface_hub[cli]"
hf download unsloth/Qwen3.5-4B-GGUF --include "*Q4_K_M*" --local-dir models\qwen3.5-4b
hf download BAAI/bge-m3 --local-dir models\bge-m3          # embedding bake-off candidate A
hf download Qwen/Qwen3-Embedding-0.6B-GGUF --local-dir models\qwen3-embed   # candidate B

# 5. Start the model server (set the port explicitly; recent builds changed the default)
tools\llama.cpp\llama-server.exe -m models\qwen3.5-4b\<file>.gguf --port 8080 -c 32768 -np 4 -ctk q8_0 -ctv q8_0
tools\llama.cpp\llama-bench.exe -m models\qwen3.5-4b\<file>.gguf   # record real tok/s

# 6. Offline hardening (applies later)
$env:HF_HUB_OFFLINE = "1"; $env:OPENAI_AGENTS_DISABLE_TRACING = "1"
```

Download budget for Stage 3 is roughly 5–6 GB.

---

## 9. Open risks
- **No published Tamil score for Qwen3.5 small models.** Our own eval decides between 4B, 9B and Gemma 4 E4B.
- **Tamil keyword search tokenisation is untested.** Default FTS tokenisers may split words at vowel signs.
- **Equations and diagrams are not text-retrievable.** Page-image citations are the mitigation.
- **Textbook content rights for commercial distribution are unconfirmed.**
- **The 15 GB dev RAM is tight** when the embedder, the LLM and a browser run together.
