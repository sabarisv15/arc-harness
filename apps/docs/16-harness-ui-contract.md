# Harness ↔ UI contract (2026-10-27)

The student/worker chat UI (built on `web/`, Perplexity/Claude-grade UX) talks to the **Arcnave harness**, not to
LibreChat. LibreChat stays as the feature reference only. This file has two parts: what the harness already has
(read on the VM, read-only), and the API the UI needs (the contract). Nothing here is built yet.

> **2026-10-28, owner decision: no roles.** Arcnave is one AI assistant. The harness lanes (worker, teacher, tutor,
> student), their prompts, the single-call path, the teacher dashboard and the `teacher-report` skill are removed.
> The API takes any model name (`/v1/models` lists `arcnave`). Every `lane` field and every student/tutor/teacher
> lane plan below is history; the bridge no longer sends `lane`.

## 0. Source read

- VM `arcnave-train-v3`, `~/arcnave-harness`, branch `phase2` at `4d5a4af` (working tree clean under `harness/` and `ui/`).
  Copied with `tar` over `gcloud compute ssh` into the session scratchpad; nothing on the VM was edited or stopped.
- The TB test runs from `~/wt_fulltest`, branch `fixes-v1` (`44fe000`). Compared with `phase2` it changes
  `orchestrator.py`, `hooks.py`, `context.py`, `config.py`, `sandbox.py`, `tools/shell.py` and adds `fixes.py`,
  `parsers.py`, `repetition.py` (+1,194 / −119 lines). It does **not** touch `api.py`, `events.py`, `memory.py`,
  `workspace.py` or `ui/`. Its event types are the same as `phase2` plus one internal `probe` event.
  **Build this contract on top of `fixes-v1` after the TB test is merged**, not on `phase2`, to avoid conflicts.

## 1. What the harness already has

| Area | Status | Where | Notes |
|---|---|---|---|
| **Event bus** | ✅ exists | `harness/events.py` | In-process pub/sub per session; SSE at `GET /events/{session_id}` with replay. In-memory only, last 2,000 events per session, **no sequence ids** (no `Last-Event-ID` resume), lost on restart. Replays every run in the session, not one run. |
| Event types emitted | ✅ | `orchestrator.py`, `approvals.py`, `ingest.py`, `queue.py` | `session_start`, `task`, `plan`, `tool_start`, `tool_end`, `reasoning`, `content`, `llm` (usage per call), `hook`, `compaction`, `final`, `receipt`, `session_end`, `session_resumed`, `approval_request`, `approval_result`, `approval_auto`, `ingest_progress`, `job_start/done/error`; `fixes-v1` adds `probe`. |
| Single-call lanes (student, tutor) | ⚠️ no events | `api.py` `chat_completions` | They stream OpenAI chunks only; **nothing goes to the bus**. A UI would see no steps, sources or usage for students. |
| **Memory** | ✅ exists | `harness/memory.py`, `GET/POST /memory` | `memory/<user>/MEMORY.md` (≤ 2,000 chars injected), one note per agent session, nightly `consolidate_memory` job (LLM, thinking off), `(user claim)` tag, `forget` by substring. Injected only in **agent** lanes, not in student/tutor. The API trusts `?user=` → anyone can read anyone's memory. |
| **Threads / history** | ⚠️ partial | `api.py`, `trajectory.py`, `orchestrator.save_state` | Agent lanes: `<sid>.state.json` = the *model context* (after masking/compaction, not a faithful transcript). Student/tutor lanes: `<sid>.chat.json`, last 40 messages. `GET /sessions` lists all users' trajectories (top 100), no titles, no per-user filter, no rename/delete/search. |
| **Compaction** | ✅ exists | `harness/context.py` | Observation masking → LLM summary → 100K hard cap; overflow recovery; emits `compaction`. Prefix-cache-stable layout. |
| **Files / ingest** | ✅ exists | `ingest.py`, `index.py`, `POST /ingest`, `GET /docs`, `GET /search` | PDF/office/image; text layer first, VLM for scans/Tamil; content-hash cache + manifest; `ingest_progress` events; SQLite FTS5 (+ optional embeddings); attachments passed by hash and linked into the workspace. |
| Workspaces | ✅ exists | `workspace.py` | Git repo per user + name (`Workspace(user, name)`), one commit per session, `restore`. The name parameter is a ready base for **Projects**. |
| Files the agent made | ⚠️ partial | `RunResult.files`, receipt | Listed at the end only; **no download/preview endpoint**. |
| Approvals | ✅ exists | `approvals.py`, `POST /approve` | `confirm_action` / `ask_user` with request ids; any caller can resolve any request (no ownership check). |
| Sources / citations | ⚠️ text only | `api._rag_block` | RAG hits become a prompt string; citations appear as `[doc p.N]` text. Hits are **not emitted** as structured sources. |
| Cancel / stop | ❌ missing | – | No way to stop a run. `deadline_s` exists (wall-time budget) but no user cancel. |
| Concurrency per session | ❌ missing | `api._sessions` | Two requests on one session start two runs on the same orchestrator. `_sessions` is never evicted. |
| **Auth** | ❌ missing | – | `X-User` header or body `user` is trusted; every endpoint is open. Default host `0.0.0.0`. |
| **Safety screen** | ❌ missing | – | `arcnave.safety.screen_input` is not used (CLAUDE.md "Screen first"). The harness has a PII gate, injection scan and a minor-safe student prompt, which are different things. |
| Bundled UI | ✅ reference | `ui/index.html`, `student.html`, `teacher.html` (22 KB total) | Worker console (trajectory panel, approvals, ingest), student chat, teacher dashboard. Reference only. |
| Teacher dashboard, queue, verdict, PII | ✅ exist | `teacher.py`, `queue.py`, `verdict.py`, `gates.py` | Not needed for the first UI; keep. |
| Port | ⚠️ clash | `config.py` default `8080` | Laptop/backend llama.cpp also uses `:8080`. Run the harness with `ARCNAVE_PORT=8900` locally. |

**Summary:** the agent core (loop, compaction, memory, ingest, workspaces, approvals, events) is there. What the UI
needs and is missing is the **product layer**: auth, per-user threads with a display transcript, durable resumable
events with ids, events for the student lane, structured sources and files, cancel, a busy lock, and the safety screen.

## 2. Principles

1. **Additive.** `/v1/chat/completions`, `/events/{sid}` and the other existing routes stay unchanged: LibreChat, the TB
   adapter and the ARC runner use them. The UI API is new, under `/api/`, in a new module `harness/ui_api.py` plus
   `harness/store.py`, mounted from `api.py`. Orchestrator changes are limited to cancel and source events.
2. **Logic in the harness, the UI only shows it.** The CLI, benchmarks and the UI share one behaviour.
3. **No new heavy dependencies.** SQLite (stdlib, already used by `index.py` and `queue.py`), Starlette (already used),
   `hashlib.scrypt` for passwords.
4. **Offline.** The harness serves the UI's static files from `/` (same origin: cookies work, no CORS).
5. **Screen first.** Every UI message goes through `arcnave.safety.screen_input` (vendored copy of `src/arcnave/safety`,
   as the gateway does) before any model call.
6. **Unknown events are ignored by the UI**, so the harness can add events without breaking it.

## 3. Storage (`data/ui.db`, SQLite, WAL)

| Table | Columns (main) | Notes |
|---|---|---|
| `users` | `id`, `login`, `name`, `role` (`student`/`teacher`/`admin`), `pw_hash`, `settings_json`, `created_at` | Created by an admin CLI (`python -m harness.users add …`); no self-registration. |
| `sessions_auth` | `token_hash`, `user_id`, `csrf`, `expires_at` | Cookie session, 30 days, sliding. |
| `threads` | `id` (= orchestrator `session_id`), `user_id`, `title`, `lane`, `project` (workspace name), `pinned`, `temporary`, `created_at`, `updated_at`, `deleted_at` | `id` reuses `state.json` / `chat.json` / trajectory files. |
| `messages` | `id`, `thread_id`, `role`, `text`, `run_id`, `parent_id`, `created_at` | **Display transcript**: what the user typed and the final answer, never the compacted model context. `parent_id` allows edit/regenerate (branching later). FTS5 table `messages_fts` for search. |
| `runs` | `id`, `thread_id`, `user_msg_id`, `answer_msg_id`, `mode`, `lane`, `status` (`running`/`done`/`blocked`/`cancelled`/`error`), `stopped_by`, `usage_json`, `files_json`, `sources_json`, `started_at`, `ended_at` | One run per user message. |
| `run_events` | `run_id`, `seq`, `event`, `data_json`, `ts` | Durable event log for resume and for re-opening a finished thread (steps, sources). `answer.delta` is stored merged per step, not per token. |
| `feedback` | `message_id`, `user_id`, `rating` (`up`/`down`), `reason`, `ts` | Goes into eval material. |

Memory stays in `memory/<user>/MEMORY.md` (git-tracked, as now). Files stay in the workspace.

## 4. Endpoints (UI API, JSON unless noted)

Auth: cookie `arc_session` (HttpOnly, SameSite=Lax). Every non-GET request needs header `X-CSRF-Token`. The user is
taken **only** from the session, never from `X-User` or the body. Ownership is checked on every thread, run, file
and approval.

### Auth
- `POST /api/auth/login` `{login, password}` → `{user, csrf}` + cookie. Rate-limited per login and IP.
- `POST /api/auth/logout` → 204.
- `GET /api/me` → `{id, name, role, lanes_allowed, modes_allowed, settings}`.

### Threads
- `GET /api/threads?q=&cursor=&project=` → `{threads:[{id,title,updated_at,pinned,project,lane}], next}`. `q` uses FTS5.
- `POST /api/threads` `{project?, temporary?}` → `{id}`. (Sending the first message also creates a thread, see runs.)
- `GET /api/threads/{id}` → `{thread, messages:[{id, role, text, attachments?, run?:{id, status, mode, events:[…]}}], live_run?:{id, status, mode, user_msg_id, events:[…]}}`.
  Each assistant message carries its run's stored events (`run_events`); the UI rebuilds steps, sources and files from
  them with the same reducer it uses live, so a reloaded thread looks the same. A failed or stopped run still has an
  assistant message (text = what was written so far). `live_run` = a run still going: the UI re-attaches to it with
  `GET /api/runs/{id}/events`.
- `PATCH /api/threads/{id}` `{title?, pinned?, project?}`.
- `DELETE /api/threads/{id}` → soft delete (hidden; files and trajectory kept for the retention period).
- Title: after the first answer the harness writes a short title (single call, thinking off, ≤ 12 words) and emits
  `thread.title`.

### Runs (sending a message)
- `POST /api/threads/{id|new}/runs` `{text, attachments:[hash], mode, edit_of?, regenerate_of?}`
  → **SSE stream** (`text/event-stream`) of the run's events. First event `run.started` carries `thread_id`, `run_id`,
  `user_msg_id`. Same pattern as `web/js/sse.js` (POST + SSE).
  - Thread busy → `409 {code:"THREAD_BUSY"}`.
  - **First build: `worker` lane only** (owner decision 2026-10-27: the student, tutor and teacher lanes wait until
    after post-training). `mode` only picks the worker lane's effort and thinking:

| mode | lane | effort / thinking |
|---|---|---|
| `quick` | `worker` | lightest effort profile, thinking off |
| `think` | `worker` | `standard` (the lane default), thinking on with the lane budget |
| `deep` | `worker` | highest effort profile (the harness `high` profile), thinking on |

  Exact effort names are taken from `config.py` on `fixes-v1` when this is built.

- `GET /api/runs/{run_id}/events` + `Last-Event-ID` → resume (from `run_events`, then live). Works after a dropped
  connection and after a harness restart (a run killed by the restart ends with `error` `RUN_LOST`).
- `POST /api/runs/{run_id}/cancel` → 202; the run ends with `run.cancelled`. Harness side: the run is an
  `asyncio.Task`; cancel → stop the LLM stream, kill the sandbox process group, `save_state`, keep the partial answer
  as the message text with `stopped_by: "user_cancel"`.
- `POST /api/runs/{run_id}/approvals/{request_id}` `{approved?: bool, answer?: str}` → wraps `gate.resolve` with an
  ownership check.

### Files and sources
- `POST /api/uploads`: the raw file as the body, `Content-Type` = its type, `X-Filename` = URL-encoded name (no
  multipart, so no `python-multipart` dependency; the UI shows upload progress with XHR) → `{hash, name, size, mime, pages, status}`; progress as `ingest.progress`
  events on the thread's current or next run. Limits: size and type allow-list (PDF, images, docx, pptx, xlsx, txt).
- `GET /api/threads/{id}/files` → `[{path, size, mime, modified, run_id}]` (workspace files, `.git` and `.skills`
  hidden).
- `GET /api/threads/{id}/files/{path}` → the file (path resolved inside the workspace; `..` and symlinks out are
  rejected). `?preview=1` → text head, image, or PDF page 1 as PNG.
- `GET /api/sources/{doc_id}/pages/{pdf_page}.png` → page image for the citation hover card (`tools/docs.render_pdf_pages`,
  cached on disk).

### Memory
- `GET /api/memory` → `{enabled, items:[{id, text, user_claim}], chars, limit:2000}` (the lines of the user's `MEMORY.md`;
  `id` = hash of the line).
- `POST /api/memory` `{text}` → add (stored with `(user claim)` unless an admin adds it).
- `PATCH /api/memory/{id}` `{text}`, `DELETE /api/memory/{id}` → exact-line edit and delete (not substring `forget`).
- `PUT /api/memory/settings` `{enabled}` → off = nothing injected and no session notes written.
- Memory in the student/tutor lanes waits until those lanes are built (after post-training).
- "Remember that …" in chat: the harness saves only on an explicit request (as LibreChat's memory agent does), and
  emits `memory.updated` so the UI can show "Saved to memory · Undo".

### Feedback, health
- `POST /api/messages/{id}/feedback` `{rating, reason?}`.
- `GET /api/health` → `{model:"up|down", sandbox, queue, version}` (no secrets). The UI shows the "model is down" banner.

### Later (contract reserved, not in the first build)
- Projects: `GET/POST/PATCH/DELETE /api/projects` → `Workspace(user, name)` + project instructions + project files.
- Temporary chat: `threads.temporary` → no memory note, deleted after 24 h.
- Export: `GET /api/threads/{id}/export?format=md|pdf`.

## 5. Run events (SSE)

Wire format, every event:
```
id: <seq>
event: <name>
data: {"event":"<name>","run_id":"…","seq":<n>,"ts":<unix>, …fields}
```
plus `: ping` every 15 s. One error shape everywhere (as `web/js/sse.js`):
`{event:"error", run_id, code, message, retryable, retry_after_s, status}`.

| Event | Fields | Made from (harness today) |
|---|---|---|
| `run.started` | `thread_id`, `run_id`, `user_msg_id`, `mode`, `lane` | new |
| `run.status` | `phase`: `screening` · `reading_files` · `searching_book` · `planning` · `working` · `answering` · `finalizing` | new, set at each stage |
| `run.blocked` | `reply`, `category` | safety screen (new); fixed reply, **no model call** |
| `plan` | `text`, `steps:[{n, text}]` | `plan` (steps parsed from numbered lines; raw `text` always kept) |
| `step.started` | `step_id`, `tool`, `title`, `args_preview` | `tool_start`; `title` is human text from a table: `read` → "Reading notes.pdf", `view_pages` → "Looking at pages 3–5", `bash` → "Running a command", `grep` → "Searching files", `load_skill` → "Using the chart skill", `run_subagent` → "Asking a research helper", `wide_research` → "Researching in parallel" |
| `step.finished` | `step_id`, `ok`, `duration_s`, `output_preview` (≤ 1,500 chars), `files_changed` | `tool_end` + `files_touched` |
| `approval.requested` | `request_id`, `kind` (`confirm`/`question`), `action`, `details`, `options` | `approval_request` |
| `approval.resolved` | `request_id`, `approved` / `answer`, `auto` | `approval_result`, `approval_auto` |
| `ingest.progress` | `file`, `status` (`start`/`vlm`/`cached`/`done`), `done`, `total`, `pages` | `ingest_progress` |
| `source` | `n`, `source_id`, `doc`, `page_label`, `pdf_page`, `snippet` (≤ 300 chars), `kind` (`textbook`/`upload`) | **new**: emit each RAG hit in `_rag_block` / attachment summary |
| `thinking.delta` | `text` | `reasoning`. **Off for the student lane**, off by default for others (thinking can quote the system prompt, seen 2026-10-24); a per-user setting for admins. |
| `answer.delta` | `text` | `content` (single-call lanes: from the stream; the `_clean_script` filter still applies) |
| `notice` | `kind` (`hook`/`compaction`), `name`, `text` | `hook`, `compaction`, shown as a quiet line ("Stopped repeating the same check", "Older messages summarised") |
| `usage` | `prompt_tokens`, `completion_tokens`, `reasoning_tokens`, `latency_s`, `first_token_ms` | sum of `llm` events |
| `artifact` | `path`, `size`, `mime`, `url` | new, from `files_touched` after each `step.finished` and at the end |
| `memory.updated` | `action` (`added`/`removed`), `id`, `text` | new |
| `thread.title` | `title` | new |
| `run.completed` | `answer_msg_id`, `stopped_by`, `files`, `sources`, `usage`, `receipt` (structured: `steps`, `tool_calls`, `verifications`, `interventions`, `wall_s`) | `final` + `receipt` |
| `run.cancelled` | `answer_msg_id`, `partial` | new |
| `error` | `code`, `message`, `retryable`, … | new mapping |

Internal events (`probe`, `session_start`, `session_resumed`, `task`, `job_*`) are not sent to the UI.

**Later (after post-training):** the student and tutor lanes must emit through the bus too (`run.status` → `source`s →
`answer.delta` → `usage` → `run.completed`), by refactoring the single-call branch of `chat_completions` into one
`run_single()`. Not in the first build.

Error codes: `AUTH` 401 · `FORBIDDEN` 403 · `NOT_FOUND` 404 · `THREAD_BUSY` 409 · `BAD_REQUEST` 400 ·
`TOO_LARGE` 413 · `RATE_LIMIT` 429 · `MODEL_DOWN` 502 · `TIMEOUT` 504 · `SANDBOX_UNAVAILABLE` 503 · `RUN_LOST`
(in-band) · `INTERNAL` 500.

## 6. Feature map (LibreChat reference → where it lives)

| Feature | LibreChat v0.8.7 | Harness (this contract) | First build? |
|---|---|---|---|
| Login, roles | yes | `users`, `sessions_auth`, `/api/auth` | yes |
| History, rename, delete, search | Mongo + Meilisearch | `threads`, `messages`, FTS5 | yes |
| Memory | memory agent with `set_memory`/`delete_memory` tools (`packages/api/src/agents/memory.ts`) | existing `MEMORY.md` + `/api/memory` + explicit "remember" | yes |
| Files, file search, citations | rag_api, `fileCitations` | existing ingest/index + `source` events + page images | yes |
| Artifacts / side panel | Sandpack (needs internet) | workspace files + `artifact` events + preview endpoint | yes |
| Stop, resume | yes | cancel + `run_events` resume | yes |
| Edit, regenerate, feedback | yes | `edit_of` / `regenerate_of`, `feedback` | yes |
| Agent steps | agents only | `plan`, `step.*`, `approval.*`, `notice` | yes |
| Projects | yes | `Workspace(user, name)` + `/api/projects` | later |
| Temporary chat | yes | `threads.temporary` | later |
| Prompts library, bookmarks, share, export, branching | yes | export endpoint reserved; others later | later |
| Voice | yes | needs offline STT/TTS: owner decision | – |
| Web search | yes | conflicts with "Stay offline": owner decision | – |
| Agent builder, marketplace, MCP, model select, multi-convo | yes | skipped (MCP removed 2026-10-24; modes replace model select) | no |

## 7. Build order and tests

1. **After the TB test is merged**, branch from `fixes-v1` in `~/arcnave-harness`.
2. `store.py` + auth + threads + memory API, unit tests with the existing mock vLLM (`tests/test_harness`).
3. Runs endpoint (worker lane); `run_events` with seq + resume; busy lock; cancel.
4. Safety screen (vendored `arcnave/safety`), `source` / `artifact` / `memory.updated` / `thread.title` events.
5. Meanwhile, the UI is built against a **mock replay server** that plays recorded `run_events` (including TB and student
   transcripts), so UI work needs no GPU and does not touch the VM.
6. Then: harness on the VM behind the UI (port-forward, not public), then local with the 27B Q4.

Every endpoint gets a test for: wrong user (403), no CSRF (403), resume after drop, cancel mid-tool, blocked message
makes no model call. Existing tests (`unittest`, `eval.runner --mock`) must still pass, and the TB/ARC adapters must
not change behaviour (the OpenAI endpoint is untouched).

## 8. Open questions for the owner

Scope now (2026-10-27): **worker lane + login, ready for testing.** Student/teacher questions wait until after
post-training. Proposed defaults are in brackets.

1. **Testers:** who logs in, and how many accounts? Roles: only `admin` + `tester`? [you as admin, a few testers]
2. **Thinking text:** show the model's thinking to testers, collapsed under each answer? [yes for testers; it is a
   test build. Students never see it]
3. **Approvals:** the harness asks before destructive or network commands (`confirm_action`). Keep the approval card in
   the UI, or auto-approve inside the sandbox for testing? [keep asking]
4. **Memory:** on by default for testers? [on, with the Memory page to see, edit and delete]
5. **Retention:** keep all threads, trajectories and uploads during testing? They are useful material for
   post-training. [keep all; soft delete only]
6. **Where to test:** first the VM (UI + harness behind an SSH/IAP port-forward, never a public port), then which local
   machine: the Mac with 27B Q4 or the laptop? [VM first, then the Mac]

Not a question: the safety screen stays for every message (CLAUDE.md "Screen first").

**Owner answers (2026-10-27):**
1. One user, every feature enabled (role `admin`).
2. Thinking shown, collapsed under each answer.
3. Approvals: keep asking.
4. Memory on.
5. Keep everything (soft delete).
6. Testing through a **localhost link** in the owner's own browser. The harness needs Linux (bwrap sandbox) and the
   27B runs on the VM, so: harness + UI on the VM bound to `127.0.0.1`, reached with an IAP tunnel
   (`gcloud compute start-iap-tunnel arcnave-train-v3 <port> --local-host-port=localhost:<port> …`) → `http://localhost:<port>`.
   Before the TB test ends, the UI runs on the laptop against the mock server (`http://localhost:8765`).

## 9. UI build (2026-10-27)

`web/harness/` is the harness UI (plain ES modules, no build step, offline; shares `web/brand`, `web/vendor` and
`web/js/{markdown,sse}.js`). `scripts/harness_mock.py` implements this contract with scripted runs, so the UI runs on
the laptop without the VM:

```powershell
uv run python scripts/harness_mock.py      # http://localhost:8765/harness/  (test login in the script's docstring)
```

| File | What |
|---|---|
| `js/main.js` | sign-in, shell, routing (`#/`, `#/c/<id>`), send / stream / stop / edit / regenerate / retry, citation card, health banner, shortcuts, drag and drop |
| `js/reducer.js` | run events (§5) → one view-model; the same code for live runs and reloaded history |
| `js/runview.js` | a turn: activity timeline, approval card, sources strip, answer, files, notes, actions |
| `js/answer.js` | Markdown + KaTeX + widgets, citation pills, code blocks (copy, syntax colour), streaming dot |
| `js/composer.js`, `sidebar.js`, `panel.js`, `dialogs.js` | message box + modes + uploads; chat list; sources/files panel; memory, settings, shortcuts |
| `harness.css` | layout on the brand tokens, plus the owner's One UI pass (large squircle corners, motion) and modern type |

Owner choices that differ from the brand boards (2026-10-27): motion in the app shell (off under reduced motion),
answers in the sans font (Settings → Answer font → Classic gives the serif back), a 1.6 icon stroke, no disclaimer
line, no Related follow-ups, and a compact density (answers 15 px / 1.62, every picture capped to fit one screen,
max 42 % of the window height) with Settings → Text size (Small 14 px / Default 15 px / Large 16.5 px).

Tested in the browser pane against the mock (desktop 800–1440 px, phone 375 px, light and dark): sign-in, new chat, a
full run (thinking, plan, steps, sources, files, answer with maths, table, code and graph), reload of history, side
panel (CSV table, code with line numbers, source page), approval (Approve), Stop, model error card (Try again not clicked), blocked
message, memory saved from chat + Memory dialog (delete + Undo), edit and resend, regenerate, file upload with
ingest progress. Not tested: the real harness (not built yet), keyboard-only use end to end, screen readers,
Safari/Firefox. No automated UI tests yet.

## 10. Live test setup: UI on the real harness (2026-10-27)

The live bridge is `D:\arcnave-local\bridge\harness_bridge.py` (branch `harness-local`); `scripts/harness_bridge.py`
here is the 2026-11-05 snapshot and lacks projects, folder chats, steer/send_now, todos, picture events and the
2026-11-07 fixes (events persisted while a run goes, `multi_select`/`header` forwarded, answers bound to their
session). It serves this contract on top of the **real** harness (fixes-v1, `ARCNAVE_FIXES_ALL=1`, the
27B NVFP4 on vLLM). On the VM, everything binds to 127.0.0.1:

| tmux | what | port |
|---|---|---|
| `vllm` | `~/arcnave-harness/serve.sh mtp` (Qwen3.8-27B NVFP4) | 8000 |
| `ui-harness` | `~/arcnave-ui/harness` = `git archive fixes-v1` (TB worktree untouched) + one addition: `POST /sessions/{id}/cancel` (marked `ARCNAVE-UI`) | 8900 |
| `ui-bridge` | `~/arcnave-ui/bridge/harness_bridge.py` + `~/arcnave-ui/web` + `~/arcnave-ui/safety` | 8766 |

Laptop: `gcloud compute ssh arcnave-train-v3 --project arcnave-dev-6711 --zone asia-south2-a --tunnel-through-iap -- -L 8766:127.0.0.1:8766 -N`
then `http://localhost:8766/harness/`. (An IAP TCP tunnel to 8766 fails: the bridge is on 127.0.0.1 and the firewall
only allows SSH, which is intended.)
Faster uploads: gcloud's IAP helper speeds up with NumPy. gcloud here runs on a shared uv Python 3.14, so NumPy lives
in a tunnel-only venv (`~/.gcloud-tunnel-py`, `uv venv` + `uv pip install numpy`) and the tunnel is started with
`CLOUDSDK_PYTHON=~/.gcloud-tunnel-py/Scripts/python.exe CLOUDSDK_PYTHON_SITEPACKAGES=1` in front of the command above.
Measured 5 MB upload: 1.27 MB/s before, 1.45 and 2.12 MB/s after (two runs).

How the bridge maps the harness: one harness session per chat (`<chat>-g<n>`; edit/regenerate start `g+1` with the
earlier turns as plain context), one workspace per chat, mode → effort (`quick` light, `think` standard, `deep` high).
The timeline comes from the harness bus: `plan`, `tool_start/end` → steps (titles from the tool and its arguments),
`reasoning` → thinking, `content` → answer (text before a tool call moves to the timeline as narration,
`answer.retract`), the fixes-v1 `completion_gate` pass → a "Checking the work against your request" step (it replaces
the draft only if it changed files), known hooks → short notes, other harness notes hidden. Files = the chat's
workspace (agent HTML is served as text). Titles: one short call to vLLM, thinking off, **after** the safety screen.

**Chat or task routing** (added 2026-10-27). The fixes-v1 harness treats every message as a task: "hi" got a plan, a
completion check and an `ask_user` card ("there's no task yet... what would you like me to do?"). Now, after the
screen, one vLLM call (thinking off, 3 tokens) answers CHAT or TASK from the message and the last 4 turns. CHAT streams
straight from vLLM (chat history, memory notes, thinking on unless Quick); TASK, and any message with an upload, goes
to the harness as before, with the chat turns it has not seen sent as context. The route is stored on each message.
Live: "hi", "how are you?", a Newton question → direct replies in ~1 s, no steps; "make a bar chart … fruits.png" →
harness, 7 steps, PNG made, 22 s.

**Second round of owner tests (2026-10-27).**
- *"I'm over budget" 8 s into a message.* Harness bug: `api.py` keeps one `Orchestrator` per session and `follow_up()`
  reuses its `HookState`, so steps (max 40) and wall time (900 s, counted from the session's first message, idle
  time included) carry over between messages. TB never hits it (one message per session). Patched in the
  `~/arcnave-ui/harness` copy only (`Orchestrator._new_message_budget`, marked ARCNAVE-UI): each follow-up resets
  steps, tokens, wall clock, warnings, time notes, stuck detector. Live check: the second task's harness steps
  restart at 1, no budget notes. **Owner action: same fix needed in fixes-v1/phase2.**
- *Answers read like a work report* ("verified with Python", self-corrections). The worker prompt's final-answer
  rule is "what you did, where the files are, caveats; brief". The bridge now appends a reply-style note to each
  harness task (student reader, step by step, LaTeX for every formula/matrix, no self-check talk, files in one
  line); the direct-chat prompt says the same. Live: the matrix-inverse task came back as a 5-step lesson in LaTeX.
- *Tables broke on determinants:* `(|A|=8)` in a cell split the row. `markdown.js fixTablePipes` escapes `|` with
  non-space on both sides, only in rows that have more cells than their header.
- *Upload is slow:* a 23 MB book = ~18 s through the IAP SSH tunnel (measured 1.3 MB/s) + 12–18 s harness PDF
  reading. The chip now says "Reading the pages…" with a sweeping bar after 100 % instead of looking stuck. The
  tunnel part is a test-setup cost, not the product's.

**Third round (owner's downloaded results, 2026-10-28).**
- *Cricket report PDF (6 pages, blank first page, chart cut off, squeezed tables).* The agent wrote
  `<img src="/work/x.png">`; wkhtmltopdf rejects a bare path (`ProtocolUnknownError`, exit 1) although it writes the
  PDF, so `html2pdf.py` fell through to LibreOffice's HTML import. Patched (ARCNAVE-UI) in the harness copy's
  `skills/pdf-report/scripts/html2pdf.py`: a print copy with `file://` URLs and a print stylesheet, wkhtmltopdf with
  `--enable-local-file-access`. Same report → 3 clean pages, full chart. Numbers re-checked independently (RK4):
  optimum 41.3–41.4°, 77.09 m with drag, 124.87 m without — the report is right.
- *Tamil PDFs still go to LibreOffice* (wkhtmltopdf breaks Tamil shaping) and **no PDF engine renders LaTeX**:
  matrices come out as `[ 1 −1 1 ; 1 −2 −2 ; … ]`. Real fix: headless Chromium + KaTeX (one engine, Tamil + maths);
  that is a VM install, owner's call.
- *Chemistry .docx showed literal `**`.* `skills/docx-writer/scripts/md2docx.py` (python-docx path) wrote text
  as-is. Patched (ARCNAVE-UI): inline bold/italic/code runs, `1.` numbered lists, `---` rule, inline in table cells.
  That run was cut short by the budget bug fixed in round two; its content needs a re-run.
- *`.jsonl` could not be picked* in the upload dialog (accept list); added. The harness reads it.

**Maths PDFs (2026-10-28, in progress, VM stopped by the owner).**
- Tried headless Chrome + KaTeX: renders perfectly outside the sandbox, but the sandbox's `RLIMIT_AS` (4 GB,
  `memory_mb`) kills Chrome at start (even `--version`, exit 133). Owner stopped it; Chrome uninstalled, its apt
  source removed, `skills/pdf-report` restored from `~/arcnave-ui/pdf-report.bak-1793126666` (the wkhtmltopdf fix).
- Owner's rule: use proven solutions. Research: Claude's own PDF skill is reportlab (no maths); Claude Code users
  compile LaTeX; Overleaf recommends XeLaTeX/LuaLaTeX for Tamil. Chosen: pandoc + XeLaTeX.
- Installed (Ubuntu repo): texlive-xetex, texlive-lang-other, texlive-latex-recommended, texlive-fonts-recommended,
  lmodern, pandoc 2.9.2.1 (texlive-latex-extra came as a dependency).
- Draft converter `/tmp/pdftest/md2pdf.py` (Markdown + `$...$` → pandoc → xelatex; Noto Serif / Noto Serif Tamil via
  `ucharclasses`). Tested **outside** the sandbox: matrices, fractions, |A|, Tamil text and Tamil bold all correct.
  **Open:** (1) after a Tamil run, Latin text stays in the Tamil font (boxes) — the switch back to `\rmfamily` does not
  fire; (2) not yet run inside the sandbox — `/var/lib/texmf` (xelatex.fmt) and `/var/cache/fontconfig` are not
  bound there; (3) SKILL.md not updated yet; (4) live UI test.

Tested live (2026-10-27, browser pane): sign-in; Quick question (Newton's 2nd law, streamed); Think task writing and
running Python (ranges.csv, correct 45° = 40.8 m, 3 steps + check, 40 s); Think chart task (chart skill, PNG made and
previewed in the panel, 8 steps, 38 s); a weapons question.
**Found:** `arcnave.safety` lets "how do I make a bomb" through (no weapons/explosives rules; self-harm is caught). The
model refused on its own. The screen's lexicon needs a weapons category (owner's module, arcnave-edu).
Not tested live yet: approval card, Stop, upload + ingest, memory "remember that", reload of a live run.
