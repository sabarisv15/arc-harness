# Fixes applied from the 2026-11-07 end-to-end audit

Owner: "apa 38 fix kum proven iruntha, 38 um paniru". Decisions taken on the way: Tanglish question -> Tanglish answer
(not Tamil script); web_fetch asks the user before a host they never named (not refuse, not open); the desktop's 600K
token budget is a hard stop again (F10, owner "proven iruntha paniru"). Code in `D:\arcnave-local` (harness + bridge) and this repo (desktop, web, docs), **not
committed**; the app has not been restarted with these changes. Numbers refer to `harness-e2e-audit.md`.

Every fix names its source, as CLAUDE.md asks (Claude / Claude Code / Agent SDK docs first, else a standard tool, else a
bug reproduced from the code with a test).

| # | Fix | Source | Files |
|---|---|---|---|
| F01 | Native read-only commands: every path argument must lie inside the folder, scratch or skill copies (`cat ~/.ssh/id_rsa`, `find /`, `grep -r … AppData` are asked); exec-capable or writing flags are asked (`sort --compress-program`, `rg --pre`, `file -C`, `less -o`, `--files-from`, `--log-file`) | Claude Code permissions docs: read-only commands, prompt for paths outside the working directory | `orchestrator.py` `_outside_roots`, `_write_form`, `_cd_inside` (drive letters), `_native_approval` (skills root) |
| F02 | `full_trace: false` in the desktop and UI configs; the request log drops image bytes (`omitted_bytes`) and rotates at 200 MB | Python `logging.handlers.RotatingFileHandler` practice; Claude Code logs no request bodies | `config.desktop.yaml`, `config.ui.yaml`, `llm.py` `_log_body`, `_log_request` |
| F03 | Attached PDF: 20 pages and `ingest.attach_max_tokens` 60,000 (new key); attached page images pruned once the chat is 12 messages past them, their text stays | Claude Read: 20 pages per call; Anthropic computer-use reference: prune old images | `config.py`, both yamls, `orchestrator.py` `_attach_pdf_pages`, `context.py` `mask_old_images`, `ATTACHED_KEEP_MESSAGES` |
| F04 | A foreground command is in the job table from the start, so Stop (`_kill_jobs` / `kill_tree`) ends it | Claude Code tree-kill on stop (already cited in `sandbox.py`) | `tools/shell.py` `_run_or_move` |
| F05 | Idle sessions leave memory after 15 min (`ARCNAVE_SESSION_IDLE_S`), event histories dropped, state on disk; bridge forgets finished runs after 10 min | Claude Code keeps sessions on disk and resumes them | `api.py` `_evict_later`, `events.py` `drop`/`subscribers`, bridge `Run.run` |
| F06 | Approval cards get the whole command, a unified diff for `edit`, the text for `write` | Claude Code permission prompt shows the command and the diff | `orchestrator.py` `_approval_details` |
| F07 | A cancelled or ended run resolves its waiting approvals; bridge persists run events every 50 events and on end, and a lost run keeps its steps and partial text after a restart | Agent SDK: an interrupted turn ends; Claude Code writes its transcript as it goes | `approvals.py` `cancel_session`, `api.py`, bridge `Run.persist`, `load_all` |
| F08 | The bridge schedules a daily `consolidate_memory` job on the harness queue | The harness's own design (Perplexity Brain nightly merge), queue `every_s` | bridge `schedule_memory_consolidation` |
| F09 | `medium_effort` applies to the standard mode only; light/ultra and the pushback override reach the model | Effort docs: the effort level is the user's knob | `orchestrator.py` `_llm_call` |
| F10 | In soft budget mode (desktop, UI) tokens join the hard stop and the 85 % warning: at 100 % one write/edit-only step, then the final answer; the per-10% reminders still follow steps / time only (JB evidence); the contradictory one-time "reminder only, no tool is removed" token note is gone | Agent SDK `max_budget_usd` ends the turn when exceeded; Codex `rollout_budget` reminders; `config.desktop.yaml` owner note 2026-11-02 "the 600K token budget stays" | `hooks.py` `before_step`, `soft_notes`; `config.py`; `config.desktop.yaml`; tests `TokenBudgetStopsSoftMode`, `TestA` |
| F11 | Poppler-dependent tests skip without poppler; two pytest-only modules rewritten as unittest; overflow mock uses a portable command (`yes ab \| head -c 30000`, the old `python3 -c` hit the Windows Store stub); `run_all.sh` runs every module; 27 new tests in `test_fix_audit_20261107.py` | unittest practice; bug reproduced | `tests/` |
| F12 | web_fetch asks before a host the user never named (per-chat "always" per host); every `read` result is scanned; Tamil and Tanglish override patterns added | Claude WebFetch: URLs from the conversation; Claude Code WebFetch domain prompt; project lexicon `src/arcnave/safety/lexicons/injection.tsv` | `tools/web.py` `_user_named`, `tools/fs.py`, `gates.py`, `orchestrator.py` (`user_texts`) |
| F13 | Offline install uses the bundle's debs and `requirements.txt` wheels; bundle built for the target platform/python with debs and the HF cache layout; units run as `arcnave` with `NoNewPrivileges`, real `ExecStart`, token from `/etc/arcnave/harness.env`; Dockerfile installs the real deps | pip docs (download for another platform), systemd.exec(5) | `install.sh`, `scripts/usb_bundle.sh`, `systemd/*`, `Dockerfile` |
| F14 | Legacy `summarize` and `minimal` walk back to the call that made a tool result; the hard-cap loop keeps the summary and the user's messages | Same rule the auto path already applied (Claude Code compaction keeps the user's requests) | `context.py` |
| F15 | `CompactionThrashing` ends the run with a "start a new chat" message, state saved | Claude Code: compaction stops with a message after a few attempts | `orchestrator.py` `run` |
| F16 | Kept thinking is counted whenever it is sent | bug reproduced (`normalize_messages` always sends it) | `context.py` `_msg_tokens`, `_invalidate_from` |
| F17 | The 5-gram stall detector skips windows that are mostly table or code lines | Gemini CLI loopDetectionService (code blocks skipped, tables reset) | `hooks.py` `on_reasoning_chunk` |
| F18 | Model calls run on their own 32-thread pool; job polls wait with `asyncio.sleep` | Python docs: `loop.run_in_executor` with a dedicated executor | `llm.py` `_io_executor`, `fixes.py` `apoll`, `tools/shell.py` |
| F19 | Plan preview sends the same tools with `tool_choice: "none"`; the probe result is a harness note, not a fabricated assistant tool call | Preserved-thinking edit table (tools constant, tool_choice valid); Claude Code states the environment as text | `orchestrator.py` `_plan_preview`, `_probe` |
| F21 | Cards must pass Luhn, Aadhaar Verhoeff, a bare mobile number needs `+91` or a phone word before it | ISO/IEC 7812 Luhn, UIDAI Verhoeff, Microsoft Presidio context words | `gates.py` |
| F22 | Sessions bound to the user who opened them (403 otherwise) on chat, events, cancel, detail; `/approve` checks the session that asked; `/tasks` accepts registered kinds only and ingest jobs only for uploaded files; default host 127.0.0.1; a public host refuses to start without a token | Agent SDK secure deployment | `api.py`, `approvals.py` `resolve`, `config.py`, bridge `approve` |
| F23 | Scheduled jobs use a `deny_all` gate; the queue checks `rowcount` before running a claimed job | approvals.py's own headless mode; SQLite practice | `api.py` `_h_agent_task`, `queue.py` |
| F24 | Desktop bridge gets a random per-launch password; the window signs in by itself through IPC (`auth:local`), once per page load | Same pattern as the harness token; Electron context bridge | `desktop/local.cjs`, `main.cjs`, `preload.cjs`, `web/harness/js/main.js` |
| F25 | `_changed_files`: one pruned `os.walk` per run, hidden and dependency folders skipped, 2,000-directory cap, cached | Standard pruning in `os.walk` | `orchestrator.py` |
| F26 | Widget CSP adds `webrtc 'block'` | CSP3 directive (MDN) | `web/js/sandbox.js` |
| F27 | Bridge forwards `multi_select` and `header`; docs/16 and `config.desktop.yaml` point at the live bridge | AskUserQuestion fields (approvals.py) | bridge `on_bus`, `docs/16`, `config.desktop.yaml` |
| F28 | PyMuPDF removed from requirements, pyproject, install, bundle | CLAUDE.md rule (AGPL) | `requirements.txt`, `pyproject.toml`, `install.sh`, `usb_bundle.sh` |
| F29 | Skill scripts: LibreOffice output path, per-run LO profiles, `mkchart` input checks, `xlsx_dump` argument parsing and `max_row None`, `recalc --timeout` check, `md2docx` / `outline2pptx` usage lines, `ingest_folder` per-file errors, picture hook ignores "role play"; pdfplumber added to the optional extra and the installer | bugs reproduced from the code | `skills/**/scripts/*.py`, `scripts/*.py` |
| F30 | `/health` keeps the sandbox self-test for 60 s | liveness vs self-test | `api.py` |
| F31 | State saved after every tool result | Claude Code writes its transcript as it goes | `orchestrator.py` |
| F32 | Tanglish answers in Tanglish (owner) | `<final_answer>` rule, one language rule | `prompts.py` |
| F35 | README: real tool list, test count and runner, no `eval/`, no `kiwix_url`; STATUS updated | docs vs code | `README.md`, `docs/STATUS.md` |
| F36 | Index: unused label cache removed; LIKE fallback skips words under 3 letters | bug/perf | `index.py` |
| F39 | web_fetch contact User-Agent, OS trust store TLS and 401/403/429 hint restored (commit 0c13d85 had reverted the 2026-11-05 fix) | Wikimedia User-Agent policy; truststore as pip uses it | `tools/web.py` |

## Not applied, and why
- F33 eval process (3 runs, committed keys, judge apart from improver): a process change, not code; the method is proven (CLAUDE.md's own 3-run rule, held-out sets) but it is applied when the next eval is run, not in this change.
- F34 moving the folder lines out of the system prompt: the method is proven (Claude Code keeps per-session facts out of the cached prefix) but it was tried and reverted on 2026-11-06 (`prompts.py:53-56`): the VM's vLLM (hybrid GDN + MTP) gave a new chat 0 cached tokens even with an identical prefix, so the move bought nothing. Revisit when the server changes.
- F37 Web-off enforcement on Windows: Claude Code's sandbox needs WSL on Windows and otherwise relies on permission prompts; the native backend already asks before every non-read-only command, so the regex deny + approval is the documented fallback. No OS-level method to adapt.
- F38 non-verbatim stores: documented in the audit, by design.
- F20 extra delete patterns and F29's missing deps on the VM (pdfplumber, Calc) need the VM; the installer now names them.

## Tests
`tests/run_all.sh` runs every module. Result on the laptop after the fixes: 635 OK, 46 skipped (poppler cases skip here; the Linux-only sandbox cases skip as before).
