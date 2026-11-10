# Repository due diligence — sources (checked 2026-10-22)

Compiled from official READMEs, LICENSE files, docs and GitHub/PyPI APIs. "Unverified" = not confirmable from an official source.

## 1. Mintplex-Labs/anything-llm
- **Version:** v1.18.0, 2026-10-13 — https://api.github.com/repos/Mintplex-Labs/anything-llm/releases
- **License:** MIT, © Mintplex Labs Inc. — https://raw.githubusercontent.com/Mintplex-Labs/anything-llm/master/LICENSE. A paid hosted instance exists; no "Enterprise" edition was found — https://github.com/Mintplex-Labs/anything-llm
- **Telemetry:** PostHog, on by default. Disable with `DISABLE_TELEMETRY="true"` — README; https://raw.githubusercontent.com/Mintplex-Labs/anything-llm/master/docker/.env.example
- **Architecture:**
  - Node server plus a separate collector.
  - Prisma + SQLite by default — https://raw.githubusercontent.com/Mintplex-Labs/anything-llm/master/server/prisma/schema.prisma
  - LanceDB is the default vector store.
  - Native Windows desktop installer (x64/ARM64) — https://docs.anythingllm.com/installation-desktop/windows
- **Hardware:** 16 GB RAM and 8 cores recommended — https://docs.anythingllm.com/installation-desktop/system-requirements
- **Local models:** built-in llama.cpp engine with CUDA/Vulkan; Ollama, LM Studio and generic OpenAI-compatible endpoints — README
- **Native embedders:** include multilingual-e5-small — https://raw.githubusercontent.com/Mintplex-Labs/anything-llm/master/server/utils/EmbeddingEngines/native/constants.js
- **Offline:**
  - Embedders download from Hugging Face or `cdn.anythingllm.com` on first use — https://raw.githubusercontent.com/Mintplex-Labs/anything-llm/master/server/utils/EmbeddingEngines/native/index.js
  - The installer fetches the engine/GPU libraries from the CDN — Windows docs.
- **PDF parsing:** pdf-parse with pdf.js v1.10.100. Page numbers are recorded, then all pages are joined into one string:
  - https://raw.githubusercontent.com/Mintplex-Labs/anything-llm/master/collector/processSingleFile/convert/asPDF/PDFLoader/index.js
  - https://raw.githubusercontent.com/Mintplex-Labs/anything-llm/master/collector/processSingleFile/convert/asPDF/index.js
- **OCR:** runs only when the whole PDF yields no text. It uses tesseract.js, and `tam` is a valid language:
  - https://raw.githubusercontent.com/Mintplex-Labs/anything-llm/master/collector/utils/OCRLoader/index.js
  - https://raw.githubusercontent.com/Mintplex-Labs/anything-llm/master/collector/utils/OCRLoader/validLangs.js
- **API sources:** contain only `title` and `chunk`, with no page — https://raw.githubusercontent.com/Mintplex-Labs/anything-llm/master/server/swagger/openapi.json
- **Roles:** Admin/Manager/Default. Multi-user is Docker-only — https://docs.anythingllm.com/features/security-and-access

## 2. infiniflow/ragflow
- **Versions:** v1.0.0-rc2 (2026-10-16, Go rewrite; NATS replaces Redis); stable v0.27.2 (2026-09-10):
  - https://api.github.com/repos/infiniflow/ragflow/releases
  - https://raw.githubusercontent.com/infiniflow/ragflow/main/docs/release_notes.md
- **License:** Apache-2.0, no trademark grant — https://raw.githubusercontent.com/infiniflow/ragflow/main/LICENSE
- **Model weights:** DeepDoc weights are tagged Apache-2.0 — https://huggingface.co/InfiniFlow/deepdoc
- **"EE" edition:** referenced in PR titles; its scope is unverified.
- **Services:** Elasticsearch/Infinity/OceanBase, MySQL, MinIO, NATS, Kvrocks:
  - https://raw.githubusercontent.com/infiniflow/ragflow/main/README.md
  - https://raw.githubusercontent.com/infiniflow/ragflow/main/docs/quickstart.mdx
- **Platform:** Docker build target is Linux x86-64 only — https://raw.githubusercontent.com/infiniflow/ragflow/main/docs/develop/build_docker_image.mdx
- **Hardware:** 4 cores, 16 GB RAM, 50 GB disk; local models need more — quickstart
- **Local models:** Ollama/vLLM for offline use; the hosted PaddleOCR API needs internet, self-hosted works — https://ragflow.io/docs/faq
- **DeepDoc:** OCR, layout and TSR — https://raw.githubusercontent.com/infiniflow/ragflow/v0.27.2/deepdoc/README.md. Languages are undocumented; an older FAQ said EN/zh-Hans/zh-Hant.
- **Alternative parsers:** MinerU, MonkeyOCR, PaddleOCR-VL — release notes. PP-OCRv5 covers Tamil — https://www.paddleocr.ai/latest/en/version3.x/algorithm/PP-OCRv5/PP-OCRv5_multi_languages.html
- **Citations:** returns `positions` such as `[[12,11,11,11,11]]`, format undocumented. Also an OpenAI-compatible chat endpoint — https://raw.githubusercontent.com/infiniflow/ragflow/main/docs/references/http_api_reference.md
- **Teams/permissions:** https://raw.githubusercontent.com/infiniflow/ragflow/main/docs/guides/team/permission_system_overview/team_and_resource_permissions.md

## 3. openai/openai-agents-python
- **Version:** `openai-agents` 0.24.0, 2026-10-15, Python ≥3.10 — https://pypi.org/pypi/openai-agents/0.24.0/json
- **License:** MIT — https://raw.githubusercontent.com/openai/openai-agents-python/main/LICENSE
- **Local models:** any OpenAI-compatible endpoint via `AsyncOpenAI(base_url=...)`. Structured output needs JSON-schema support — https://openai.github.io/openai-agents-python/models/
- **Tracing:** on by default and exported to OpenAI. Disable with `OPENAI_AGENTS_DISABLE_TRACING=1` or `set_tracing_disabled(True)`. Custom processors are supported (Langfuse, Phoenix, MLflow…) — https://openai.github.io/openai-agents-python/tracing/
- **Scope:** no ingestion, OCR, citations or roles.

## 4. anthropics/claude-cookbooks
- **License:** MIT — https://raw.githubusercontent.com/anthropics/claude-cookbooks/main/LICENSE
- **Runtime requirement:** needs a Claude API key; RAG eval uses Promptfoo and a Voyage key — https://raw.githubusercontent.com/anthropics/claude-cookbooks/main/capabilities/retrieval_augmented_generation/evaluation/README.md
- **Relevant content:**
  - `capabilities/retrieval_augmented_generation`, `contextual-embeddings`
  - `misc/using_citations`, `building_evals`, `generate_test_cases` — https://github.com/anthropics/claude-cookbooks
- **Citation schema:** `page_location` uses 1-indexed `start_page_number` and exclusive `end_page_number` — https://platform.claude.com/docs/en/build-with-claude/citations
