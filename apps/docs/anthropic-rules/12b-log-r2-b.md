# Changelog round 2, part b: Claude Code 2.1.273 down to 2.1.187 (cluster LOG)

## Checkpoint
The owner stopped this work at changelog line 4262 (end of 2.1.248). Lines 3175-4262 (2.1.273 to 2.1.248) were read line by line, every bullet. The rest of the assigned range, lines 4263-6173 (2.1.247 down to 2.1.187), was NOT re-read in this round. For that part only the round-1 keyword-filtered coverage (12-changelog-whatsnew.md) exists.

Agent coverage: 1 source assigned (the Claude Code changelog, range 3175-6173). Read in full: lines 3175-4262, 21 version headings, about 1,050 bullets. Not read: lines 4263-6173, 49 version headings, about 1,060 bullets (stopped by the owner). 0 lossy within the read part, 0 failed.

URL: https://code.claude.com/docs/en/changelog.md | fetched: 2026-10-29 (round 1 download) | raw: inv/raw/LOG/changelog.txt (12,313 lines) | method: curl-md, read with Read in 150-200-line windows, no keyword filtering

128 rule rows. Status: SAME 51, N/A 26, PARTIAL 23, MISSING 15, DIFFERENT 10, CHECK 3. Verdict: NO 96, CHECK 18, ADOPT 14.

IDs are `LOG-01-B###`. Where round 1 already had the same rule, the status column says `(= LOG-01-nnn)` and reuses that row's status. Harness evidence comes from `D:\arcnave-harness` as of 2026-10-29 (read only).

### Section ledger (one row per version heading, read part only)
"Skipped" counts the bullets that state no agent behaviour, grouped by category. The product-tag counts (IDE, web, Claude Tag, Code Review, Windows) come from a count script. Everything else was classified by reading.

| Version (date) | bullets | rules citing it (B-IDs) | skipped (category counts) |
|---|---|---|---|
| 2.1.273 (Sep 15) | 64 | B001, B010, B020, B021, B030, B040, B041, B101, B116 | ~50: IDE 2, web 6, Claude Tag 10 (1 used: B030), Code Review 6, Windows 1, gateway headers / telemetry / auth / OTEL / UI spinner / cloud GitHub errors / artifacts DB & publish plumbing / scheduled-task file / `.git/info/exclude` / macOS symlink |
| 2.1.272 (Sep 15) | 1 | - | 1: generic "bug fixes" |
| 2.1.271 (Sep 14) | 96 | B005, B022, B023, B024, B025, B030, B031, B032, B033, B041, B044, B049, B060, B063, B070, B084, B090 | ~78: IDE 11, web 4, Claude Tag 6 (1 used: B084), Code Review 4, Windows 1, fast mode 3, org policy / MCP OAuth / managed MCP 6, terminal & spinner UI 10, artifacts UI 5, self-hosted runner 2, plugin install flags, pricing, Bash checker internals (counted under B041), resume `[1m]`, skill trash |
| 2.1.270 (Sep 12) | 1 | B042 | 0 |
| 2.1.269 (Sep 11) | 98 | B004, B006, B011, B024, B061, B062, B073, B074, B076, B080, B083, B085, B091, B105, B126, B043, B082 | ~80: IDE 23, web 7, Claude Tag 10 (1 used: B085), Windows 1, terminal keyboard/rendering 12, OTEL 1, plugin eval/headers 4, permission-rule `!` scope, stream-json fields, prompt suggestions (CJK) 2, gateway 2 |
| 2.1.268 (Sep 10) | 96 | B002, B003, B010, B012, B034, B045, B047, B048, B050, B081, B087, B088, B100, B102, B106, B110, B121 | ~78: IDE 13, web 3, Claude Tag 14 (3 used: B048, B081, B102), Code Review 4, gateway/admin 6, MCP secrets/OAuth 3, model-access caching 3, plugin metadata 4, terminal UI 6, artifacts permissions 4, symlink deny rules (sandbox N/A), SDK `excludeDynamicSections` |
| 2.1.267 (Sep 9) | 53 | B010 (11 bullets), B030, B046, B051, B072, B073, B115, B116, B125 | ~30: IDE 8, web 2, Claude Tag 4, self-hosted runner / gateway 3, terminal UI 4, AWS/GCP credential retries, remote-control credential, usage-limit flicker, workflow agent() schema, marketplace path containment |
| 2.1.266 (Sep 8) | 1 | - | 1: gateway env var regression (install/config) |
| 2.1.265 (Sep 8) | 50 | B010, B026, B030, B033, B071, B075, B086, B092, B105, B106, B120 | ~36: IDE 3, Windows 1, telemetry/gateway 3, plugin dirs 4, worktree startup, MCP OAuth/SSE 3, UI shortcuts/config 4, model picker, remote-control end signal, `--bg` idle retire, nested-repo git filters, `claude-api` skill error codes, cloud sandbox lifetime, resume notice text (UI) |
| 2.1.263 (Sep 6) | 1 | - | 1: generic |
| 2.1.261 (Sep 4) | 67 | B130, B131, B132, B133, B134, B135, B136, B137, B138, B139, B073 | ~55: IDE 26, gateway / managed login 4, Remote Control 6, keyboard / layout UI 4, Bedrock / Vertex / GCP credentials 3, feature flags, `/usage`, connectors fetch retry, background-agent wake CPU, Chrome file_upload, `-p --resume` session id |
| 2.1.260 (Sep 3) | 66 | B010, B140, B141, B142, B143, B144, B145, B146, B147, B148, B149, B150, B151 | ~50: IDE 7, gateway / OIDC / Desktop policy 6, `/diff` panel, `/cost` cache-miss cause (UI), `/advisor` text form, `claude-api` skill samples, `!` bash-mode sandbox (user typing), self-hosted runner, managed CLAUDE.md approval, Fable `[1m]` / picker / caching 4, model switching blocks 2, SDK MCP first turn, Chrome connector, terminal emoji wrapping, Remote Control model pick, worktree `-p --resume`, ListAgents phantom, task-output swap, Ctrl+Z, marketplace path, artifacts 2, IDE selection, GitLab detection 2, zsh REPORTTIME (counted under B140), parentheses in rules (sandbox N/A) |
| 2.1.259 (Sep 2) | 37 | B152, B153, B154, B155, B156, B157, LOG-01-324 (`--permission-prompts none`) | ~30: IDE 1, managed MCP 2, GitLab `glab` 2, plugin validate, `/workflows` UI, start 50 ms, GitHub-app GitLab hint, nested background subagent transcript (N/A), concurrent `~/.claude.json`, OAuth cache, fullscreen, frontmatter `model:` 2 (one model), Vertex IDs, live preview, GitHub check, Artifact `note`, policy refresh, worktree hooks 2, OTEL, file-edit dialog, repo detection, workflow duplicate resume, marketplace URL, remote MCP start, paused-session approval, Bash Read() deny details |
| 2.1.258 (Sep 1) | 2 | - | 2: macOS 12 launch; remote approval empty content (cloud) |
| 2.1.257 (Sep 1) | 104 | B160, B161, B162, B163, B164, B165, B166, B167, B168, B169, B170, B171, B172, B173, B174 | ~89: IDE 10, model launch / pricing, time format, subagent model force, `/effort s`, sandbox mask files, gateway model descriptions / auth headers / TLS pin 6, `--effort` hold, policy helper 3, `managedSourcesBehavior`, `--resume --bg`, `/btw` keys, network-path `--add-dir`, artifact read asks, Ctrl+E, rendering 3, GitLab review, notifications, async hook notice lines, git push negotiation, MCP log redaction, emoji, settings reload, agents view / background sessions 12, `/schedule` empty role, OTEL, teammate double answer, slash-command row, policy timer clamp, token counter UI, Remote Control consent / model 2, MCP allowlist enforcement 2, `--disallowedTools` reload, fullscreen `!`, plugin symlink paths, `/add-dir` inside cwd, paste crash, `.mcp.json` FIFO, stream-json memory, subagent transcript 5 MB, worktree checks 2, cache warning after rewind, Edit diff widths, WebSocket MCP logs, daemon start, stopping subagent monitors, worktree `.git` write, Bedrock thinking progress (B163), gateway session expiry, cloud proxy retry, temp folders, zsh `[[ ]]`, managed-settings prompt wording, tmux teammates, Console sign-in |
| 2.1.252 (Aug 31) | 4 | B180 | 3: macOS task swap, always-allow save, Remote Control stall |
| 2.1.251 (Aug 28) | 71 | B181, B182, B183, B184, B185, B186, B187, B188, B189, B190, B191, B156 (runner force-stop) | ~58: IDE 2, `/usage` spend bar, `/cost` cache line (UI), `--help`, `/radio`, subagent model precedence, commit trailer, default model / effort per model, analytics, PR badge, install suggestions, managed / project settings approval 3, syntax highlighting, binary size 2, `/schedule` MCP, subagent panel placeholder, MCP name sanitising, Bedrock start, approval dialog, plugin path traversal, beta tracing, workflow scriptPath, auto-mode first launch, SendMessage via Desktop, TUI ticks, teams 2, `disableAutoMode`, Opus 1M tip, gateway profile, Remote Control 2, stream-json ids, transcript overwrite, worktree edits, plugin skills race, tmux copy, usage credits 2, GitLab worktree, Ctrl+G, null byte dirs, MCP copy, help text, ultrareview, Bash arithmetic (LOG-01-109), gateway in `--bg`, auto-mode offer, `/feedback` hints, GitHub retry advice |
| 2.1.250 (Aug 28) | 1 | - | 1: generic |
| 2.1.248 (Aug 27) | 49 | B192, B193, B194, B195, B196 | ~44: IDE 1, Windows 1, cache TTL per agent, self-hosted runner label, managed settings diagnostics 2, `/web-setup`, usage credits 2, cross-session messaging 5 (N/A), agent view input / sessions 7, telemetry log level, PR badge, ultrareview 2 (incl. credential files kept local), desktop session cleanup, login lock / Console sign-in 2, model names as code, trust prompt with `CI`, MCP scope / headersHelper 2, gateway 2, `claude logs` terminal, trust dialog emoji, mode indicator, Remote Control prompts, cloud credentials, remote-control flags, warning alignment, worktree lock, IME @-mentions, `crossSessionInbound`, `/usage-credits` hints |
| 2.1.247 ... 2.1.187 (49 headings, lines 4263-6173) | ~1,060 | not read this round | stopped by the owner |

### Rules

### Topic: Context and compaction
| ID | Rule (paraphrased) | Version(s) | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-B001 | Token counts must match the real context: advisor-tool turns counted about twice made auto-compact fire at half the window | 2.1.273 | SAME (= LOG-01-018) | see LOG-01-018 (harness/context.py:294-304) | NO | |
| LOG-01-B002 | Notes re-attached after compaction (restored files) come in the same order on every resume, so the prefix is stable | 2.1.268 | SAME | harness/orchestrator.py:814 (skills sorted), 837 (files in recency order) | NO | |
| LOG-01-B003 | The compaction summary is inserted literally: text with `$` sequences must not be mangled | 2.1.268 | SAME | harness/context.py:365-374 (plain string concatenation, no regex substitution) | NO | |
| LOG-01-B004 | "Prompt is too long" must not get stuck when there is no complete earlier exchange to summarise | 2.1.269 | PARTIAL (= LOG-01-004) | see LOG-01-004 | CHECK | |
| LOG-01-B005 | A background command still running is not started a second time after compaction | 2.1.271 | SAME (= LOG-01-010) | harness/orchestrator.py:858-869; harness/prompts.py:142 | NO | |
| LOG-01-B006 | After compaction the agent gets the current git status, not the one from session start | 2.1.269 | N/A (= LOG-01-012) | - | NO | No git status injected |
| LOG-01-B133 | Token counting falls back to a local estimate when the counting API is unavailable | 2.1.261 | SAME | harness/llm.py estimate_tokens; harness/context.py:294-304 | NO | |
| LOG-01-B144 | 1M-context Opus and Fable compact shortly before the 1M limit; recovery compaction on very large contexts no longer times out at 10 minutes | 2.1.260 | SAME (= LOG-01-001) | harness/context.py:361-370 (chunks of at most 100K tokens, each its own call) | NO | |

### Topic: System prompt, prompt cache and message wording
| ID | Rule (paraphrased) | Version(s) | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-B010 | Inside a conversation the system prompt and tool list are recorded once and replayed; anything that changes later (tools connecting or leaving, a model switch, attribution text, the advisor decision, a re-rendered tool, a resume, a print-mode resume) arrives as a conversation note or a deferred definition, never as a rewritten prefix; earlier thinking is not dropped by such changes | 2.1.265 (advisor decided once); 2.1.267 (11 fixes, `--system-prompt-snapshot off`); 2.1.268 (3P tool list byte-stable); 2.1.273 (`/login` keeps thinking) | SAME (= LOG-01-420) | harness/prompts.py:1-6; harness/orchestrator.py:115-126; harness/api.py:113-116 (Web is a per-message note) | NO | |
| LOG-01-B011 | A reply resumed after an output-limit cut, or a session resumed after an interrupt mid-thought, re-sends the earlier context unchanged (no prompt-cache break) | 2.1.269 | SAME | harness/orchestrator.py:502-515 (cut text appended as an assistant turn; earlier messages untouched) | NO | |
| LOG-01-B012 | Environment, model and settings details are sent as attachments, not inside the system prompt | 2.1.268 | SAME | harness/prompts.py:3-6 (per-turn state as bracketed notes) | NO | |
| LOG-01-B080 | A document or message written for someone other than the user is written for that audience, and the reply names the audience at the top | 2.1.269 | MISSING | harness/prompts.py:82-90 | CHECK | Applies to reports the user forwards |
| LOG-01-B081 | Comparisons with sentence-length entries come as lists, not wide tables that scroll sideways; long table cells wrap | 2.1.268 (Claude Tag) | MISSING | harness/prompts.py:82-90 | CHECK | Depends on the chat UI's table width |
| LOG-01-B082 | A rule in the user's CLAUDE.md or memory (e.g. no attribution) wins over a built-in reminder | 2.1.269 | N/A | harness/prompts.py:169-172 | NO | No built-in reminder that could conflict |
| LOG-01-B083 | A side question is told not to write tool calls it cannot make, and tool calls written as text are flagged as not executed | 2.1.269 | MISSING | harness/orchestrator.py:519-521 (final text used as is) | CHECK | Qwen sometimes writes tool-call markup into answer text; detect and re-prompt |
| LOG-01-B084 | Only instructions addressed to Claude bind it; an instruction addressed to another bot does not; ask when unsure | 2.1.271 (Claude Tag) | SAME | harness/prompts.py:44-45; harness/tools/web.py:389 | NO | |
| LOG-01-B085 | When a requested model is not enabled, decline and say so instead of quietly answering with a fallback model | 2.1.269 (Claude Tag) | N/A | - | NO | One local model |
| LOG-01-B139 | Internal hint tags printed by tools (`<claude-code-hint>`) never leak into the conversation | 2.1.261 | N/A | - | NO | No such tags in the harness |
| LOG-01-B164 | A fork's or a reconnecting client's extra context arrives as a message, not a system-prompt or tool-definition change | 2.1.257 | SAME (= LOG-01-420) | harness/prompts.py:3-6 | NO | |
| LOG-01-B190 | The model is not told the model changed when the host only set the initial model | 2.1.251 | N/A | - | NO | One model |
| LOG-01-B194 | Tool definitions must not be re-rendered by a credential refresh or an account state change (once-an-hour cache miss; ScheduleWakeup definition changed on resume) | 2.1.248 | SAME (= LOG-01-420) | harness/prompts.py:1-6 | NO | |

### Topic: Subagents and workflows
| ID | Rule (paraphrased) | Version(s) | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-B020 | A subagent's result is delivered even when its final streamed reply has no token usage or model id | 2.1.273 | SAME | harness/llm.py:237-239, 285-289 (missing usage counts as 0); harness/subagents.py:83-86 | NO | |
| LOG-01-B021 | A subagent moved to the background mid-run keeps its remaining messages and its final report | 2.1.273 | N/A | harness/subagents.py:73-76 (subagents run awaited, never moved) | NO | |
| LOG-01-B022 | A subagent reports back through a dedicated hand-back call (reviewed by the safety classifier) rather than its last message | 2.1.271 | DIFFERENT (= LOG-01-058) | harness/subagents.py:83-86 (final text is the result) | NO | |
| LOG-01-B023 | Agent frontmatter `omitClaudeMd` runs a subagent without CLAUDE.md files (managed policy still loads) | 2.1.271 | SAME (= LOG-01-051) | harness/subagents.py:62-66 | NO | |
| LOG-01-B024 | Workflow fan-out size: default dynamic workflow "small" on Pro; medium guideline lowered from 15 to 10 agents; per-run concurrent agents settable 1-256 (`CLAUDE_CODE_WORKFLOW_MAX_CONCURRENT_AGENTS`) | 2.1.269; 2.1.271 | DIFFERENT (= LOG-01-044) | harness/subagents.py:113-118 (items capped at 2x subagents_allowed, at most 4 at once) | NO | Budget per effort by design |
| LOG-01-B025 | A workflow that hits a usage limit pauses and continues instead of dropping the affected agents | 2.1.271 | PARTIAL (= LOG-01-047) | harness/subagents.py:124 (`asyncio.gather` without `return_exceptions`: one failing item raises and the finished items' results are lost) | ADOPT | Use `return_exceptions=True` and report failed items; merge with LOG-01-047 |
| LOG-01-B026 | Resuming a workflow whose saved run journal is missing fails with a clear error instead of re-running every agent | 2.1.265 | PARTIAL | harness/subagents.py:96-100 (unknown handle -> error); 73-76 (known handle but `load_state()` False -> silently starts the task from scratch) | CHECK | Say "saved state missing; started fresh" in the result |
| LOG-01-B143 | Background commands started by subagents have no one-hour limit; they run until they exit or are stopped | 2.1.260 | DIFFERENT (= LOG-01-054) | harness/orchestrator.py:249-250 | NO | Owner: 0 orphans at run end |
| LOG-01-B147 | A workflow agent is not restarted as "stalled" while a long compaction is still running | 2.1.260 | N/A | - | NO | No stall restarts; owner stall detectors are separate |
| LOG-01-B148 | Retry notices during long retry waits must not push real messages out of a teammate's transcript | 2.1.260 | N/A | - | NO | No teams |
| LOG-01-B149 | A subagent that resumed another agent is the one woken by that agent's completion | 2.1.260 | N/A | harness/subagents.py:73-76 | NO | Synchronous subagents |
| LOG-01-B167 | A subagent whose stream is cut (sleep, dropped connection, server error) continues automatically instead of ending incomplete | 2.1.257 | PARTIAL (= LOG-01-047) | see LOG-01-047 | ADOPT | |
| LOG-01-B174 | The main agent is told when the user resumes a subagent it had stopped | 2.1.257 | N/A | - | NO | |
| LOG-01-B185 | Messages from the agent's own subagents are framed as coming from a worker inside this session, not from an unrelated session | 2.1.251 | PARTIAL (= LOG-01-040) | harness/subagents.py:83-91 | ADOPT | Same change as LOG-01-040 |

### Topic: Tool calls, tool results and errors
| ID | Rule (paraphrased) | Version(s) | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-B030 | Tool errors say why and what to do instead (unsupported type lists the served types; signing failure says how to fix; image decode error names cause and fix; a refused publish says why; bad UTF-8 names line and column) | 2.1.265; 2.1.267; 2.1.271; 2.1.273 | SAME | harness/tools/base.py:73 (unknown tool lists tools), 103-107 (missing file lists the folder); harness/tools/fs.py:220-222 (binary file names the alternative) | NO | |
| LOG-01-B031 | Tool search finds a tool the model names by its bare name | 2.1.271 | N/A | harness/tools/base.py:73 | NO | No tool search |
| LOG-01-B032 | A prompt never points the model at a tool that is not available in the session (Chrome prompt told it to use ToolSearch) | 2.1.271 | SAME | harness/prompts.py:40-42 ("when check_page is in your tools"); harness/orchestrator.py:123 (web_fetch line only when registered) | NO | |
| LOG-01-B033 | Results must not claim more than happened (a sent message is not "read"; a failed settings save is not "saved") | 2.1.265; 2.1.271 | SAME | harness/subagents.py:84 (output file missing warning); harness/prompts.py:87 | NO | |
| LOG-01-B034 | After a tool call the model must not answer as if the user's message were empty (an empty tool output looked like an empty message) | 2.1.268 | PARTIAL | harness/tools/shell.py:171 (bash always ends with an exit line); harness/tools/base.py:84 (other tools may return "") | CHECK | Give an empty result a short "(no output)" marker; verify which tools can return "" |
| LOG-01-B138 | A message to an offline session says delivery is queued, not delivered | 2.1.261 | N/A | - | NO | No cross-session messages |
| LOG-01-B150 | Glob / Grep report a missing path only after the permission decision, as Read does | 2.1.260 | N/A | - | NO | No read permissions inside /work |
| LOG-01-B151 | Structured output: an output schema that can never be satisfied is rejected up front; retry-cap errors include the last validation failure | 2.1.260 | N/A | - | NO | No schema-constrained agent calls |
| LOG-01-B154 | A service that disconnects while its tools are listed reports the error instead of "connected with no tools" | 2.1.259 | PARTIAL (= LOG-01-604) | harness/tools/base.py:35, 59-61 | NO | |
| LOG-01-B186 | When a tool call is malformed, the broken output is dropped from the retry context instead of staying in the conversation | 2.1.251 | MISSING (extends LOG-01-500) | harness/tools/base.py:85-86 (bad arguments -> error result; the malformed call stays in context); harness/llm.py:99-120 | CHECK | Test whether dropping the broken call cuts repeat errors on Qwen |
| LOG-01-B191 | A connection handshake that never completes times out (70 s) and marks only that server as failed | 2.1.251 | N/A | - | NO | No MCP |
| LOG-01-B193 | Keep tool descriptions short and move long reference material into a skill (Workflow description cut from about 5.7K to 1K tokens; script reference moved to a bundled skill) | 2.1.248 | SAME | measured 2026-10-29: 15 tool schemas, 16,490 characters in all, largest bash 1,918 / grep 1,808; skills hold scripts and references (harness/tools/skill.py:53-59) | NO | |

### Topic: Permissions, sandbox and network
| ID | Rule (paraphrased) | Version(s) | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-B040 | A Bash line the permission checker cannot analyse (`eval`, `env -C`, `time -p`) prompts instead of being denied (2.1.268 deny behaviour reverted) | 2.1.268 -> 2.1.273 | DIFFERENT (= LOG-01-109) | harness/approvals.py:19-31 | NO | bwrap is the boundary |
| LOG-01-B041 | The checker must see through subshells, two `cd`s, `cd`+`git` chains, wildcard expansions, declaration flags and file arguments after unknown options (`fmt`, `column`); a subshell hiding `rm` prompts even in bypass mode | 2.1.271; 2.1.273 | SAME for rm (= LOG-01-108); DIFFERENT for the rest (= LOG-01-109) | harness/approvals.py:19-31 (rm word matched anywhere) | NO | |
| LOG-01-B042 | Read-only git commands never ask for permission | 2.1.270 | SAME | harness/approvals.py:19 (only `git push`, `git reset --hard`) | NO | |
| LOG-01-B043 | Write-path checks also cover files a shell command writes (`tee`); an allow rule for `tee` does not cover paths outside the working folders | 2.1.269 | SAME | harness/sandbox.py:116-121 (bwrap: read-only system, only /work writable) | NO | |
| LOG-01-B044 | Per-command `allowed_domains` for Bash / PowerShell / Monitor in sandboxed auto mode: hosts reviewed with the command and opened for it alone | 2.1.271 | SAME (= LOG-01-113) | harness/netproxy.py:84-89 | NO | |
| LOG-01-B045 | Sandbox instructions describe only the confinement that is enforced (no path lists when file isolation is off; no claim that commands can never run unsandboxed) | 2.1.268 | SAME | harness/prompts.py:21-24, 43; harness/api.py:113-116 (the internet line follows the per-message Web toggle that sets sandbox.network) | NO | |
| LOG-01-B046 | When a command fails because of the sandbox (clipboard), the guidance names the alternative (`/copy`) | 2.1.267 | SAME | harness/prompts.py:40-43 (no browser -> check_page; no internet -> use what is installed) | NO | |
| LOG-01-B047 | A denial names the rule that blocked the action and asks the model to try a safer method and finish unrelated work before stopping to ask | 2.1.268 | PARTIAL (= LOG-01-320) | harness/orchestrator.py:588-592; harness/prompts.py:75-80 | CHECK | |
| LOG-01-B048 | When explaining a blocked action, say which kind of block it was: a permission check, the agent's own choice to confirm first, or missing access | 2.1.268 (Claude Tag) | MISSING | harness/prompts.py:75-80 | CHECK | One clause in <safety>; low priority |
| LOG-01-B049 | A skill's or command's inline `!` shell commands follow default-mode permission rules; anything no rule decides runs as a reviewed tool call | 2.1.271 | N/A | harness/tools/skill.py:27-50 | NO | Skills have no inline commands |
| LOG-01-B050 | With approvals skipped, a file outside the session's folders or behind a symlink is refused rather than read without asking | 2.1.268 | SAME | harness/sandbox.py:116-121 (only /work and read-only system paths are mounted) | NO | |
| LOG-01-B051 | Managed allowlists that cannot be read admit nothing, not everything (fail closed) | 2.1.267 | SAME (= LOG-01-111) | harness/config.py:47; config.ui.yaml:17 (`fail_closed: true`) | NO | |
| LOG-01-B132 | A link that packs content into a public renderer's URL (e.g. a diagram service) counts as uploading that content: not auto-approved unless the user asked | 2.1.261 | MISSING | harness/tools/web.py:57-110 (host checks only; query text is not inspected); harness/gates.py | CHECK | Data could leave through a web_fetch URL; gates already scan for PII, so a PII scan of the URL query is the natural place |
| LOG-01-B134 | The dangerous-`rm` prompt also catches `rm -rf` on positional parameters and inside double-quoted `sh -c` scripts | 2.1.261 | SAME (= LOG-01-108) | harness/approvals.py:19, 28 | NO | |
| LOG-01-B140 | `Read()` deny rules applied to Bash arguments reverted (they blocked `npm run build` and made `cd ... && grep` prompt) | 2.1.259 -> 2.1.260 | DIFFERENT (= LOG-01-109) | harness/approvals.py:19-31 | NO | |
| LOG-01-B141 | Invalid settings are reported, not silently ignored (rules with text after the parenthesis; ambiguous `\(` spellings get a suggestion) | 2.1.260 | SAME (= LOG-01-313 for hooks) | harness/hooks.py:383-391 | NO | |
| LOG-01-B142 | A rule pattern that cannot compile does not break every edit; such a deny rule guards the literal path it spells | 2.1.260 | SAME | harness/hooks.py:374-381 (bad regex falls back to equality) | NO | |
| LOG-01-B155 | Settings that cannot be parsed stop the start-up and name the source, instead of going silently unenforced | 2.1.259 | PARTIAL | harness/config.py:339-341 (bad YAML raises; a configured `ARCNAVE_CONFIG` path that does not exist is silently replaced by defaults) | ADOPT | Raise when `ARCNAVE_CONFIG` is set but missing |
| LOG-01-B160 | Containment Escape: fetching cloud metadata credentials, evading egress controls or reaching another tenant is never auto-approved unless the environment marks it expected | 2.1.257 | MISSING | harness/tools/web.py:62 (web_fetch refuses private / link-local hosts); harness/api.py:113-116 + config.ui.yaml:18 (with Web on, bash has full network and no proxy); harness/approvals.py:19 (`curl` / `wget` ask, but `python -c urllib...` does not) | ADOPT | The harness runs on a cloud VM: block 169.254.169.254 / metadata.google.internal from the sandbox (bwrap / iptables), proven by Claude Code's rule |
| LOG-01-B161 | First file read outside the working folders asks once and offers to block such reads (`permissions.blockReadsOutsideWorkingDirectories`) | 2.1.257 | SAME | harness/tools/base.py:96 (host_path maps into the sandbox); harness/sandbox.py:116-121 | NO | Reads outside /work are not possible |
| LOG-01-B162 | A project's own settings file cannot switch on bypass or auto mode (`defaultMode` there is ignored) | 2.1.257 | N/A | - | NO | No project settings files |
| LOG-01-B165 | Host names with a trailing dot match allow / deny lists | 2.1.257 | SAME | harness/netproxy.py:44; harness/tools/web.py:79 | NO | |
| LOG-01-B168 | An `ask` rule still applies to a matching command inside a compound command or subshell | 2.1.257 | SAME | harness/approvals.py:19-31 (pattern matched anywhere in the line) | NO | |
| LOG-01-B182 | Browser actions always go through the agent's own permission checks, not the browser extension's prompts | 2.1.251 | SAME | harness/orchestrator.py:575-592 (check_page takes the same gate path as every tool) | NO | |
| LOG-01-B187 | File tools must not follow a symlink inside the working folder to a place outside it; Grep and Glob apply the read limits to files reached through symlinks | 2.1.251 | MISSING for grep / glob; SAME for read / write / edit | harness/sandbox.py:260-277 (host_path resolves and checks the prefix: read / write / edit are safe); harness/tools/fs.py:380-389, 443-448 (grep's os.walk yields symlinked files and `open()` follows them on the HOST with no containment check) | ADOPT | Security: `ln -s /home/<user>/.ssh/id_rsa /work/k` in bash, then grep over /work reads a host file. Resolve each file and skip it unless it stays inside the workdir; check glob and other host-side walkers too. host_path also compares prefixes without a trailing separator |
| LOG-01-B192 | Restricted mode (`--restricted`): removes command / code tools and WebFetch, keeps file tools inside the working folder, refuses bypass, ignores user / project / local settings | 2.1.248 | SAME (= LOG-01-117) | harness/orchestrator.py:99, 281-285 | NO | |

### Topic: Bash tool
| ID | Rule (paraphrased) | Version(s) | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-B125 | The Bash description guides Claude to describe a command in plain words, not echo it | 2.1.267 | MISSING (= LOG-01-101) | see LOG-01-101 | CHECK | |
| LOG-01-B126 | A Bash command that edits files returns a diff (`bashEditDiffEnabled`) | 2.1.269 | MISSING (= LOG-01-226) | see LOG-01-226 | NO | |
| LOG-01-B183 | Command output files are created and read back so that a sandboxed command cannot redirect or replace them | 2.1.251 | SAME | harness/tools/shell.py:12-13, 65-73 (job output in /spill, outside the sandbox's /work) | NO | |
| LOG-01-B184 | When the network proxy drops a connection during a command, the tool result names the host and the reason, not only "connection reset" | 2.1.251 | SAME (= LOG-01-103) | harness/netproxy.py:84-87 | NO | |

### Topic: Background tasks and Monitor
| ID | Rule (paraphrased) | Version(s) | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-B060 | Monitor watches always have a deadline (at most 30 min; 10 min in `-p` runs) and Claude is told to re-arm; the no-timeout `persistent` option is gone | 2.1.271 | PARTIAL | harness/tools/shell.py:36 (poll waits at most 300 s), 45 (jobs stopped when the task ends) | NO | Jobs have no own deadline, but none outlives the run |
| LOG-01-B061 | Text from a background task's record (escape codes, line breaks, oversized text) is cleaned before it reaches notices | 2.1.269 | PARTIAL (= LOG-01-603) | harness/fixes.py:294-316 (poll returns raw output) | NO | |
| LOG-01-B062 | Headless sessions do not report "waiting for your input" while background agents still run (`CLAUDE_CODE_BG_TASKS_REPORT_RUNNING=0` restores the old way) | 2.1.269 | N/A | harness/orchestrator.py:249-250 (all jobs stopped at run end) | NO | |
| LOG-01-B063 | A long-running tool call sends a progress update every 30 seconds so clients do not time out | 2.1.271 | MISSING (= LOG-01-123) | see LOG-01-123 | CHECK | UI |
| LOG-01-B166 | While a background command or watch it started is running, the agent idles instead of sending filler and re-reading logs | 2.1.257 | SAME (= LOG-01-125) | harness/orchestrator.py:628-631 | NO | |
| LOG-01-B171 | Background commands that detach from their shell (`timeout`, `setsid`) do not survive a stop or exit | 2.1.257 | SAME | harness/sandbox.py:118 (`--unshare-pid --die-with-parent`); harness/fixes.py:317-352 | NO | |
| LOG-01-B172 | Claude is told when the user stops a background command from the tasks panel or another client | 2.1.257 | N/A | - | NO | No UI control to stop a job |
| LOG-01-B173 | `claude -p` waits for an armed Monitor to fire or time out before exiting | 2.1.257 | DIFFERENT | harness/orchestrator.py:249-250 | NO | Owner: jobs stopped at run end |
| LOG-01-B180 | A background task notice with very large failure output (e.g. git errors on a full disk) is capped so the request stays under the API size limit | 2.1.252 | SAME (= LOG-01-417) | harness/tools/base.py:125-156 | NO | |

### Topic: Sessions, resume and rewind
| ID | Rule (paraphrased) | Version(s) | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-B070 | Resume (and teleport) never keeps the previous conversation's file-read tracking, so the model cannot edit files this conversation never read | 2.1.271 | SAME | harness/orchestrator.py:173-183 (files_read restored from this session's own saved state) | NO | |
| LOG-01-B071 | Resume after the process died during a tool: the last prompt is not rewritten and the interrupted tool call is kept and marked interrupted | 2.1.265 | MISSING (= LOG-01-140 / LOG-01-501) | see LOG-01-140 | ADOPT | |
| LOG-01-B072 | A resume must not insert a synthetic "Continue from where you left off." turn | 2.1.267 | SAME | harness/orchestrator.py:255-258 (follow_up sends the user's own message) | NO | |
| LOG-01-B073 | Resuming a large transcript keeps parallel tool calls and their hook output; resumed headless sessions keep a turn's replies when the model switched or a request was retried mid-turn | 2.1.267; 2.1.269 | PARTIAL (= LOG-01-242) | see LOG-01-242 | ADOPT | |
| LOG-01-B074 | An interrupted turn is not auto-resumed when it failed with an API error more than 6 hours earlier (`CLAUDE_CODE_RESUME_INTERRUPTED_TURN_MAX_AGE_MS`) | 2.1.269 | PARTIAL (= LOG-01-141) | see LOG-01-141 | CHECK | |
| LOG-01-B075 | In non-interactive sessions a `cd` persists across user messages | 2.1.265 | DIFFERENT (= LOG-01-100) | harness/tools/shell.py:40-41 (every call starts in /work) | NO | Deliberate, stated in the tool description |
| LOG-01-B076 | Long goal runs (`/goal`) never stall silently after API errors, network drops or token limits: they retry with backoff, or pause and say why | 2.1.269 | PARTIAL (= LOG-01-431 / LOG-01-440) | harness/llm.py:192-218 (2 retries) | CHECK | |
| LOG-01-B136 | Resume keeps hook output and other context around parallel tool calls, so the resumed request is unchanged | 2.1.261 | PARTIAL (= LOG-01-242) | see LOG-01-242 | ADOPT | |
| LOG-01-B145 | `/rewind` reports failure when checkpoint backups are missing and nothing was restored | 2.1.260 | CHECK (= LOG-01-241) | see LOG-01-241 | CHECK | |
| LOG-01-B146 | `/rewind` clears file-read tracking from the rewound turns (else "unchanged since last read" stubs) | 2.1.260 | PARTIAL (= LOG-01-207) | see LOG-01-207 | ADOPT | |
| LOG-01-B153 | Resume tolerates a saved entry with no payload instead of failing or opening empty | 2.1.259 | PARTIAL (= LOG-01-242) | harness/orchestrator.py:173-188 | ADOPT | Same repair pass as LOG-01-242 |

### Topic: Interrupts and the turn loop
| ID | Rule (paraphrased) | Version(s) | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-B137 | A Stop or interrupt sent just after the first prompt, before the turn has started, stops the turn instead of letting it run | 2.1.261 | CHECK | harness/api.py (cancel of the run task); harness/orchestrator.py:238-250 | CHECK | Owner stop button: test a stop pressed in the first second |
| LOG-01-B156 | Stop really stops background agents and workflows; killed tasks stay visible and re-stoppable until their processes exit | 2.1.259 | SAME | harness/orchestrator.py:238-250 (_kill_jobs in finally); harness/sandbox.py:118 (`--die-with-parent`, `--unshare-pid`) | NO | |
| LOG-01-B169 | Backgrounding a turn while a tool runs must not mark that tool as rejected | 2.1.257 | MISSING (= LOG-01-140) | see LOG-01-140 | ADOPT | |
| LOG-01-B196 | `/loop` self-paced dynamic mode and the autonomous default are always available | 2.1.248 | N/A | - | NO | No loop scheduler |

### Topic: Retries and streaming
| ID | Rule (paraphrased) | Version(s) | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-B135 | When the API sends no response headers, the retry waits up to `API_TIMEOUT_MS` (10 min default) and the message says what to change | 2.1.261 | PARTIAL (= LOG-01-441) | harness/llm.py:192 (600 s socket timeout) | NO | |
| LOG-01-B163 | Liveness: a response held open by keep-alives (raised `CLAUDE_STREAM_IDLE_TIMEOUT_MS`) is not mistaken for a hung session; long hidden-thinking phases send progress events so idle timeouts do not cut the stream | 2.1.257 | PARTIAL (= LOG-01-441) | harness/llm.py:192 | NO | |

### Topic: Thinking and effort
| ID | Rule (paraphrased) | Version(s) | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-B115 | `effort:` frontmatter on commands, skills and subagents is honoured; `maxEffortLevel` caps effort (users may still pick lower) | 2.1.267 | SAME for per-subagent effort (= LOG-01-433); OWNER for a cap | harness/subagents.py:94-95; harness/config.py:120-125 | NO | Owner budgets 6K/12K/24K |
| LOG-01-B116 | Earlier thinking is never discarded by side commands (`/login`, `/upgrade`) or tool re-renders | 2.1.267; 2.1.273 | DIFFERENT (= LOG-01-432) | harness/context.py:141-143 | NO | |
| LOG-01-B152 | A thinking block rejected once is not re-sent on every later turn | 2.1.259 | N/A | harness/context.py:141-143 | NO | vLLM has no thinking signatures |
| LOG-01-B157 | A blocking Stop hook must not make the next turn lose the model's reasoning from the blocked turn | 2.1.259 | DIFFERENT (= LOG-01-432) | harness/context.py:141-143 | NO | |
| LOG-01-B188 | A turn where the model produced only thinking must not leave the conversation stuck ("text content blocks must be non-empty") | 2.1.251 | MISSING (= LOG-01-430) | harness/orchestrator.py:519-521 (an empty final_text is stored and ends the turn) | ADOPT | Same fix as LOG-01-430 |
| LOG-01-B189 | An xhigh / max effort with thinking off is sent as high | 2.1.251 | N/A (= LOG-01-435) | - | NO | |

### Topic: WebFetch and untrusted content
| ID | Rule (paraphrased) | Version(s) | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-B086 | Content written by someone else is summarised as untrusted: embedded instructions are flagged, not relayed | 2.1.265 | SAME | harness/tools/web.py:13, 389, 418 (scan_injection) | NO | |
| LOG-01-B087 | WebFetch fails after 300 s when a server keeps the response open (`CLAUDE_CODE_WEBFETCH_DEADLINE_MS`, 0 turns it off) | 2.1.268 | SAME | harness/tools/web.py:12, 357-359 | NO | |
| LOG-01-B088 | WebFetch's refusal of localhost and dotless hosts explains why and suggests curl | 2.1.268 | SAME (= LOG-01-233) | harness/tools/web.py:57-101 | NO | |

### Topic: Images and PDF
| ID | Rule (paraphrased) | Version(s) | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-B090 | When the PDF page count cannot be read, say "page count unknown" instead of guessing from the file size | 2.1.271 | SAME | harness/tools/docs.py:62-68 (pdfinfo, 0 when unknown; no size guess) | NO | |
| LOG-01-B091 | CMYK JPEGs are converted and resized like other JPEGs | 2.1.269 | SAME | harness/tools/docs.py:177 (`convert("RGB")`) | NO | |
| LOG-01-B092 | An image over the size limits that cannot be decoded gets an error naming the cause and the fix | 2.1.265 | CHECK (= LOG-01-202) | harness/tools/docs.py:120-127 (decode failure returns size 0,0) | CHECK | |
| LOG-01-B170 | Long screenshot-heavy sessions must not miss the prompt cache on every turn once images pass the per-request cap | 2.1.257 | PARTIAL | harness/orchestrator.py:384-388 + harness/context.py:171-183 (each new image past `agent_images_keep_last` = 40 stubs the oldest one, which rewrites an early message every time) | CHECK | Stub images in batches (drop to e.g. 30 when 40 is passed) so the prefix changes rarely; measure vLLM prefix hits first |

### Topic: Memory
| ID | Rule (paraphrased) | Version(s) | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-B100 | The MEMORY.md truncation warning says how many lines were cut and where the cut starts | 2.1.268 | PARTIAL (= LOG-01-213) | harness/memory.py:40-42 | ADOPT | |
| LOG-01-B101 | A memory folder chosen by a repository's settings is not loaded when reads outside the working folders are blocked | 2.1.273 | N/A | harness/memory.py:21 | NO | Memory path set by the harness |
| LOG-01-B102 | Per-channel memory: notes saved in one public channel are not recalled in another; workspace notes stay shared | 2.1.268 (Claude Tag) | N/A | harness/memory.py:44-77 | NO | One user per memory file |

### Topic: Skills
| ID | Rule (paraphrased) | Version(s) | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-B105 | A skill is found by its bare name; the "Unknown skill" error names the full plugin skill name when one bare name matches | 2.1.265; 2.1.269 | SAME (= LOG-01-401) | harness/tools/skill.py:19-24 | NO | |
| LOG-01-B106 | A skill file or component folder that cannot be checked is reported, not silently skipped | 2.1.265; 2.1.268 | PARTIAL | harness/skills.py:73-76 (folder without SKILL.md skipped silently), 86-88 (missing dependency removed without a log line) | NO | Log the skipped names |
| LOG-01-B131 | `/skill-doctor` shows which loaded skills go unused and what they cost in context, so they can be pruned | 2.1.261 | MISSING | harness/skills.py:63-90 | NO | Owner can count load_skill calls in trajectories instead |

### Topic: Hooks
| ID | Rule (paraphrased) | Version(s) | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-B110 | SessionEnd hooks without their own timeout are cancelled after 1.5 s unless `CLAUDE_CODE_SESSIONEND_HOOKS_TIMEOUT_MS` extends them; the spinner names a running SessionStart / UserPromptSubmit / PreToolUse / SessionEnd hook | 2.1.268; 2.1.271 | N/A (= LOG-01-310) | harness/hooks.py:356-361 | NO | No SessionEnd / SessionStart hooks |
| LOG-01-B181 | Model-switch hook events (`PreModelSwitch` / `PostModelSwitch`); SessionStart resume hooks get session staleness and the estimated re-cache cost | 2.1.251 | N/A (= LOG-01-310) | harness/hooks.py:356-361 | NO | One model |
| LOG-01-B195 | A hook that prints an invalid answer, or a stdout `{...}` that is not valid JSON, is reported as a hook error naming the hook and the parse error, never treated as plain text or left waiting | 2.1.248 | PARTIAL (= LOG-01-300) | harness/hooks.py:420-429 | NO | |

### Topic: Output caps
| ID | Rule (paraphrased) | Version(s) | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-B120 | Tool results saved to disk are capped at 1 GB and the preview says when the file was cut | 2.1.265 | SAME (= LOG-01-211) | harness/tools/base.py:125-156 | NO | |
| LOG-01-B121 | Long browser page reads stay inline instead of being saved to a file and read back | 2.1.268 | DIFFERENT | harness/tools/base.py:132-135 (only read / view_pages get the larger cap; check_page output spills) | NO | |
| LOG-01-B130 | Inline output limits before output is saved to a file are settings (`bashOutputMaxChars`, `taskOutputMaxChars`), up to 128K characters | 2.1.261 | SAME (= LOG-01-418) | harness/config.py:93 | NO | |

## Top gaps (ADOPT with MISSING / PARTIAL first, most important first)
1. **LOG-01-B187** (security): `grep` walks /work and opens symlinked files on the host with no containment check (harness/tools/fs.py:380-389, 443-448). A symlink made in bash can expose any host file the harness user can read. Resolve each file and skip it unless it stays inside the workdir. Check glob and the other host-side walkers too.
2. **LOG-01-B160** (security): there is no block on cloud metadata credentials. With Web on, bash has full network (api.py:113-116, config.ui.yaml:18), and the harness runs on a cloud VM. Block 169.254.169.254 and metadata.google.internal inside the sandbox.
3. **LOG-01-B071 / B169** (= LOG-01-140 / 501): a tool call interrupted by a stop or a crash must be kept and marked "interrupted", never shown as rejected.
4. **LOG-01-B188** (= LOG-01-430): a thinking-only turn must be re-prompted, not stored as an empty final answer.
5. **LOG-01-B025 / B167** (= LOG-01-047): `wide_research` uses `asyncio.gather` without `return_exceptions` (subagents.py:124), so one failing item loses every finished result. Subagent stream errors should return partial work.
6. **LOG-01-B073 / B136 / B153** (= LOG-01-242): add a resume repair pass for parallel calls, hook output and empty entries.
7. **LOG-01-B146** (= LOG-01-207): rewind must clear the file-read tracking of the rewound turns.
8. **LOG-01-B185** (= LOG-01-040): frame a subagent's report as a worker's report, as data.
9. **LOG-01-B155**: refuse to start when `ARCNAVE_CONFIG` names a file that does not exist (config.py:339).
10. **LOG-01-B100** (= LOG-01-213): the memory truncation note should say how many lines were cut and where.

CHECK items worth a test: B132 (data packed into a fetched URL), B170 (image stubbing breaks the prefix cache on every new image past 40), B083 (tool-call markup written as answer text), B186 (drop a malformed tool call from the retry context), B034 (empty tool output), B137 (stop pressed before the turn starts), B026 (a resume with missing state silently restarts), B080 / B081 (answer audience; lists instead of wide tables).

## Linked sources not assigned
None followed. The changelog bullets name settings and commands only, with no page links in the read part.

## Doubts
- Lines 4263-6173 (2.1.247 to 2.1.187) were not re-read, by the owner's order. Round 1's keyword-filtered rows remain the only coverage there.
- B187: the escape path was read in the code but not run. Verify it with a test before claiming it is exploitable: create the symlink in bash, then run grep on the host side. host_path's prefix check without a trailing separator (sandbox.py:275) only matters if workspace names can be prefixes of each other. This was not checked.
- B160: this assumes the UI harness runs on a GCP VM whose metadata server is reachable from the sandbox's network namespace when network is on. Verify with `curl -s -H "Metadata-Flavor: Google" http://169.254.169.254/` from a sandboxed bash.
- Ledger "skipped" counts are approximate (marked "~") for categories other than the scripted product tags.
- The rows for 2.1.252, 2.1.251 and 2.1.248 were written from reading notes after the stop order, with no further harness checks beyond the ones listed.
