# Arcnave Harness

> **Start here (2026-10-27):** scores from baseline Qwen to the fixes-v1 full test are in [docs/SCORES.md](docs/SCORES.md); where every file, branch and bucket prefix lives is in [docs/ARCHIVE.md](docs/ARCHIVE.md); quick map and next steps in [docs/WORKSPACE_NOTES.md](docs/WORKSPACE_NOTES.md). The student pipeline and UI are under `laptop/`; latest test results under `results/`.


An open-source, offline-first agent harness for **Qwen3.8-27B** (vLLM) that follows the
Perplexity Portable Computer design: a **deterministic orchestrator** (the model only
proposes the next action), a **minimal system prompt + small core toolset**, **on-demand
skills** (SKILL.md), **context compaction**, **trajectory-health hooks** (loop guard,
verification cap, pushback rule, budget), a **fail-closed OS sandbox** (bubblewrap),
**PII / prompt-injection gates**, **Git-versioned workspaces**, **Brain-lite memory**,
a **durable task queue**, and an **OpenAI-compatible API** (LibreChat or the bundled UI).

```
UI (bundled / LibreChat) ──► harness API :8080 ──► vLLM :8000 (Qwen3.8-27B NVFP4 + MTP/DFlash2)
                               │ orchestrator → hooks → tools → bwrap sandbox → workspace (git)
                               │ skills, index (FTS5 + optional embeddings), memory, PII gate, queue
```

## What is in the box

| Path | What |
|---|---|
| `harness/orchestrator.py` | deterministic loop, plan preview, receipts, effort modes |
| `harness/hooks.py` | loop guard, verification cap, error hints, budget, pushback, reasoning-stall detector |
| `harness/context.py` | observation masking → LLM summary → 100K hard cap; prefix-cache-stable layout |
| `harness/sandbox.py` | bwrap / unshare / unsafe(dev) backends, self-test, **fail-closed** |
| `harness/tools/` | `bash read write edit grep glob view_pages load_skill ask_user confirm_action` |
| `harness/subagents.py` | typed subagents (research/coding/asset/general), 2 levels, `wide_research` |
| `harness/skills.py` + `skills/` | SKILL.md registry; docx, xlsx, pptx, pdf, chart, research, neet-solver, tamil-terms |
| `harness/ingest.py` | PDF/office/image ingest: text layer first, VLM page batches for scans/Tamil; content-hash cache |
| `harness/index.py` | SQLite FTS5 BM25 (+ optional embeddings endpoint, e.g. pplx-embed-v2-0.6B) |
| `harness/verdict.py` | Blind-Commit-Verdict for "is the answer X or Y" (no loops), optional pplx-decider |
| `harness/gates.py` | PII regex (Aadhaar/PAN/phone/EMIS…) + optional PII-Tracer; injection scan + optional BrowseSafe |
| `harness/memory.py` | MEMORY.md per user, session notes, nightly consolidation (user claims tagged) |
| `harness/queue.py` | SQLite durable queue, recurring jobs, folder-watch triggers (Automations-lite) |
| `harness/api.py` | `/v1/chat/completions`, `/events/{sid}` SSE, `/approve`, `/ingest`, `/search`, `/verdict`, `/tasks`, `/sessions`, `/memory`, `/pii`, `/health` |
| `ui/` | test console (trajectory panel, approvals, ingest) |
| `eval/` | LKWB-style runner: 30 tasks, 3-trial scoring, 95% CI, overthinking + regressive-flip metrics |
| `tests/` | mock vLLM with scripted failure modes; 21 unit tests (no GPU) |
| `serve.sh` | vLLM launch: `mtp` (stable) · `dflash2` (fast, patched vLLM) · `plain` · `fast` (35B-A3B) |
| `scripts/bench.py` | tok/s, TTFT, thinking tokens per effort; concurrency sweep |
| `install.sh`, `run.sh`, `systemd/`, `docker-compose.yml`, `scripts/usb_bundle.sh` | deployment, offline bundles |

## Quick start (G4 / any Ubuntu GPU box)

```bash
git clone <this repo> ~/arcnave-harness && cd ~/arcnave-harness
./install.sh                       # apt: bubblewrap poppler wkhtmltopdf; venv; python deps; sandbox self-test
./serve.sh mtp                     # terminal 1: vLLM, Qwen3.8-27B NVFP4 + MTP spec decode, :8000
./run.sh                           # terminal 2: harness API + UI on :8080
# open http://<host>:8080   (test console)
python3 scripts/bench.py           # tok/s + TTFT per effort
python3 -m eval.runner --trials 3  # the benchmark (writes eval/results.json)
```

Offline tests without a GPU: `python3 -m unittest -v tests.test_harness` and
`python3 -m eval.runner --mock --trials 1`.

### LibreChat

`librechat.yaml`:

```yaml
endpoints:
  custom:
    - name: "Arcnave"
      apiKey: "none"
      baseURL: "http://<host>:8080/v1"
      models:
        default: ["arcnave"]
        fetch: true
      titleConvo: false
      modelDisplayLabel: "Arcnave"
      headers:
        X-User: "{{LIBRECHAT_USER_EMAIL}}"
```

Tool steps and hooks stream into LibreChat's reasoning/thinking block; approvals show as a line
with a request id (answer them from the bundled UI or `POST /approve`).

## Why the model stops looping now

| Problem | Mechanism | Where |
|---|---|---|
| xhigh default thinking | per-step `reasoning_effort` (plan: medium → tool steps: low) + `thinking_token_budget` ≤ max_tokens−256 | `llm.py`, `orchestrator._llm_call` |
| repeating the same call | OpenHands stuck detector: same call + same result 4× in a row (or the same call failing with a tool error 4×) → Gemini CLI feedback note; a second detection → one write/edit step, then finalize | `hooks.py` |
| "answer key says 3, confirm" sycophancy loop | pushback detector → *verify the user's claim once* rule, effort medium; `/verdict` solves blind (claim stripped) + logprobs + majority vote | `hooks.py`, `prompts.py`, `verdict.py` |
| thinking in circles mid-stream | 5-gram self/cross-window repetition → abort stream → answer with thinking off | `hooks.on_reasoning_chunk`, `llm.stream(should_stop)` |
| slow files / TTFT | parse once (content hash), text layer first, VLM only for scanned pages, 8-page cap per view; static prefix for cache hits | `ingest.py`, `tools/docs.py`, `context.py` |
| context collapse > 100K | masking → summary → hard cap | `context.py` |

## Safety
* One assistant, no roles: a full agent inside bwrap (read-only system, /work only; internet only when the chat's
  Web toggle is on). Commands in `gates.require_approval_for` need `confirm_action` approval. Sandbox self-test fails → harness refuses to run tools.
* PII gate (`/pii`, used before any cloud escalation if you enable it). Untrusted content is wrapped and scanned.

## Optional sidecars (all open weights)
* `perplexity-ai/pplx-embed-v2-0.6b` → serve as `/v1/embeddings` and set `Index(embed_url=...)`.
* `perplexity-ai/pplx-pii` (PII-Tracer) → `gates.pii_tracer_url`.
* `perplexity-ai/pplx-decider-flash-v1.2` / `pplx-decider-v1.2` (SGLang `/v1/systemone`) → `gates.decider_url`.
* Kiwix (`kiwix-serve` + Tamil/English Wikipedia ZIM) → `paths.kiwix_url`.

## Known limits (honest)
* Benchmark numbers only mean something on the real GPU; the mock proves mechanics, not quality.
* bwrap needs unprivileged user namespaces (Ubuntu 24.04 AppArmor note in `install.sh`). Firecracker/SPACE
  does not run on GCP G4 (no nested virtualization).
* DFlash2 mode needs a vLLM build with DFlash support; `mtp` mode works on stock vLLM ≥ 0.27.
* Tamil OCR quality of the VLM route is untested here — run the Tamil page check in `MORNING_CHECKLIST.md`.
* No Perplexity search, no cloud models by default. This is the local-first slice of the design.
