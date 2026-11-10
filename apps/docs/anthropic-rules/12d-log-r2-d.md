# Changelog round 2, chunk D: Claude Code 2.1.74 down to 0.2.21 (cluster LOG, agent LOG-R2d)

## Checkpoint
- Range assigned: changelog.txt lines 9257-12313 (238 version headings, 1,520 bullets, counted by script r2d/count.py).
- **Stopped by owner at changelog line 10649 (version 2.1.0, mid-version); the rest of 9257-12313 not re-read**
  (lines 10650-12313: the rest of 2.1.0, then 2.0.76 down to 0.2.21, about 190 versions).
- Lines 9257-10576 (2.1.74 to 2.1.2) are complete, with a full ledger. Lines 10577-10649 (first part of 2.1.0) were
  read; the rules they hold are folded into the rows that cite 2.1.0 (D011, D022, D045, D066, D114, D132, plus round 1
  IDs LOG-01-028, 027, 061, 117, 311, 404, 405, 510, 516). 2.1.0 has no ledger row because it was not finished.
- To resume: start at line 10650 and append a part 2 under this file.

Agent coverage: 1 source assigned (Claude Code changelog, lines 9257-12313), read line by line in order with Read calls of
about 200 lines; no keyword filter. Downloaded earlier by the LOG lead with curl (raw markdown), reused, not re-fetched.

## Claude Code changelog, chunk D
URL: https://code.claude.com/docs/en/changelog.md | fetched: 2026-10-29 (by LOG lead) | raw: inv/raw/LOG/changelog.txt (12,313 lines; chunk D = lines 9257-12313) | method: curl-md, read in full

### How to read this file
- IDs are `LOG-01-D<nnn>` so they never collide with round 1 (`LOG-01-<nnn>`) or the other round 2 chunks.
- Where round 1 already has the rule, the bullet is cited against the round 1 ID (status and verdict reused, the
  version added to its history) and no new row is made. Those reuses are listed in the "Round 1 rules extended" table.
- "superseded?" marks a behaviour that a later release changed; the row keeps the old behaviour so the index can
  reconcile it.
- Skip codes in the ledger: U = terminal UI / keys / rendering; I = IDE (VS Code, JetBrains); N = install, update,
  plugin marketplace install, platform build; A = auth / login / cloud / Remote Control / admin policy / Bedrock-Vertex;
  B = billing, plan, model availability; F = fix with no stated behaviour (crash, leak, performance).
- Harness evidence is from `D:\arcnave-harness` (read only), 2026-10-29.

### Section ledger, part 1 (2.1.74 to 2.1.2)
| Version (date) | bullets | rule bullets -> IDs | skipped (code: n) |
|---|---|---|---|
| 2.1.74 (Mar 12 2026) | 17 | 7: D066, D140, D171, D001, D040, D020, D110 | I 2, F 2, A 2, U 2, N 2 |
| 2.1.73 (Mar 11 2026) | 26 | 7: LOG-01-420, D111, D161, D080, LOG-01-106, D021, LOG-01-314 | A 7, B 1, I 3, U 4, F 3, N 2 |
| 2.1.72 (Mar 10 2026) | 51 | 24: D190, LOG-01-245, D120, D002, LOG-01-514, D160, LOG-01-214, D170, D022, D063, D043 (x2), D042, D004, D151, D040, D008, D023, D102, D003, D073, LOG-01-443, D112, D086 | U 14, I 4, N 4, F 4, A 1 |
| 2.1.71 (Mar 7 2026) | 28 | 13: D120 (x2), D002, D180, D171, D170, D114, LOG-01-202, D003, LOG-01-032, D081, D041, D008 | U 6, F 2, A 4, N 3 |
| 2.1.70 (Mar 6 2026) | 29 | 5: LOG-01-014, D170, D067, D151, LOG-01-407 | I 4, F 5, A 3, U 10, N 2 |
| 2.1.69 (Mar 5 2026) | 103 | 33: D130, D090, D150, D171 (x3), LOG-01-403, D030 (x2), LOG-01-312, LOG-01-512, D170 (x2), D060, D197, LOG-01-024, D152, LOG-01-408, D087, D134, D142, LOG-01-501 (x2), D041, D061, D005, LOG-01-405, D006, D143, D024, LOG-01-402 (x2), D085 | U 30, F 21, A 13, N 4, B 1, I 1 |
| 2.1.68 (Mar 4 2026) | 3 | 2: D160 (x2) | B 1 |
| 2.1.66 (Mar 4 2026) | 1 | 0 | F 1 |
| 2.1.63 (Feb 28 2026) | 26 | 5: D130, D031, D140, D114, D108 | U 4, I 2, A 3, F 12 |
| 2.1.62 / 2.1.61 | 1 / 1 | 0 | F 1 / F 1 |
| 2.1.59 (Feb 26 2026) | 8 | 3: D140, D008, D082 | U 2, F 1, A 2 |
| 2.1.58 / 2.1.56 / 2.1.55 | 1 / 1 / 1 | 0 | A 1 / I 1 / F 1 |
| 2.1.53 (Feb 25 2026) | 8 | 1: D043 | U 1, A 1, N 1, F 4 |
| 2.1.52 | 1 | 0 | I 1 |
| 2.1.51 (Feb 24 2026) | 11 | 4: D083, LOG-01-023, D025, D135 | A 4, N 2, U 1 |
| 2.1.50 (Feb 20 2026) | 25 | 8: D030, D049, D065, D153 (x2), D170, D196, D116 | U 1, I 1, B 1, F 13, N 1 |
| 2.1.49 (Feb 19 2026) | 27 | 11: LOG-01-245, D030, D049 (x2), D171, D153, D006, D100, D026, D043 (x2) | B 2, A 4, F 7, U 3 |
| 2.1.47 (Feb 18 2026) | 68 | 25: LOG-01-515, D043, D103, D062, D007, D171, D069, LOG-01-224, D088, D135 (x2), D087, D046, D040, D190, LOG-01-010, D008, D015, D133, D142, D082, D032, LOG-01-133, D083, LOG-01-221 | U 25, I 3, F 9, N 3, A 3 |
| 2.1.46 (Feb 18 2026) | 2 | 1: D084 | A 1 |
| 2.1.45 (Feb 17 2026) | 15 | 3: D136, D171, D087 | B 1, N 1, U 4, A 2, F 3, I 1 |
| 2.1.44 / 2.1.43 | 2 / 3 | 0 | F 1 A 1 / A 2 F 1 |
| 2.1.42 (Feb 13 2026) | 5 | 2: D151, D070 | F 1, U 2 |
| 2.1.41 (Feb 13 2026) | 22 | 9: D115, D027 (x2), D101, D123, D064, D190, D008, D107 | A 4, N 2, U 6, F 1 |
| 2.1.39 (Feb 10 2026) | 5 | 0 | F 3, U 2 |
| 2.1.38 (Feb 10 2026) | 7 | 4: LOG-01-110, D068, D003, D010 | I 2, U 1 |
| 2.1.37 / 2.1.36 | 1 / 1 | 0 | B 1 / B 1 |
| 2.1.34 (Feb 6 2026) | 2 | 1: D009 | F 1 |
| 2.1.33 (Feb 6 2026) | 16 | 9: D024, D048, D049, D132, D195 (x3), D113, D069 | I 3, A 2, B 1, U 1 |
| 2.1.32 (Feb 5 2026) | 12 | 7: D041, LOG-01-021, D140, D133, D049, LOG-01-025, LOG-01-116 | I 2, B 1, U 2 |
| 2.1.31 (Feb 4 2026) | 11 | 4: LOG-01-210, D071 (x2), D087 | U 3, B 1, F 3 |
| 2.1.30 (Feb 3 2026) | 19 | 9: LOG-01-203, D072, D130, D002, LOG-01-059, D122, D068, D151, D044 | A 2, U 4, I 2, F 2 |
| 2.1.29 | 1 | 0 | F 1 |
| 2.1.27 (Jan 30 2026) | 9 | 1: D180 | A 4, U 2, N 2 |
| 2.1.25 | 1 | 0 | A 1 |
| 2.1.23 (Jan 29 2026) | 11 | 3: D087, D028, LOG-01-130 | U 4, F 2, A 1, I 1 |
| 2.1.22 | 1 | 0 | F 1 (structured outputs in -p) |
| 2.1.21 (Jan 28 2026) | 10 | 4: LOG-01-210, LOG-01-140, LOG-01-019, D197 | U 3, I 2, F 1 |
| 2.1.20 (Jan 27 2026) | 28 | 7: D143, D197, D013, D008, D063, LOG-01-141, D170 | U 18, N 2, F 1 |
| 2.1.19 (Jan 23 2026) | 14 | 7: D197, D131 (x2), LOG-01-406, D084, D040, D028 | F 1, I 1, U 4, A 1 |
| 2.1.18 / 2.1.17 | 1 / 1 | 0 | U 1 / F 1 |
| 2.1.16 (Jan 22 2026) | 7 | 1: D197 | I 3, F 1, U 2 |
| 2.1.15 (Jan 21 2026) | 4 | 1: D170 | N 1, F 1, U 1 |
| 2.1.14 (Jan 20 2026) | 16 | 1: LOG-01-001 | U 11, N 1, I 1, F 2 |
| 2.1.12 / 2.1.11 | 1 / 1 | 0 | U 1 / F 1 |
| 2.1.10 (Jan 17 2026) | 7 | 2: D030, LOG-01-116 | A 1, U 2, I 2 |
| 2.1.9 (Jan 16 2026) | 9 | 5: LOG-01-031, D190, LOG-01-304, LOG-01-403, LOG-01-501 | U 1, A 1, F 1, U 1 |
| 2.1.7 (Jan 14 2026) | 15 | 7: LOG-01-326, D046, LOG-01-031, D003, D104, LOG-01-444, LOG-01-019 | U 4, A 1, F 1, N 1, I 1 |
| 2.1.6 (Jan 13 2026) | 25 | 4: LOG-01-408, D141, D003, D104 | U 15, B 2, A 1, N 1, F 1, I 1 |
| 2.1.5 (Jan 12 2026) | 1 | 1: D087 | 0 |
| 2.1.4 (Jan 11 2026) | 2 | 1: D121 | A 1 |
| 2.1.3 (Jan 9 2026) | 13 | 7: D008, D132, D029, D114, D040 (x2), D025 | N 1, I 1, U 3, F 1 |
| 2.1.2 (Jan 9 2026) | 22 | 7: LOG-01-600, D021, LOG-01-211 (x2), D012, D003, D105 | U 6, N 4, A 2, F 3 |

### Rules, part 1 (2.1.74 to 2.1.2)

#### Topic: permissions, sandbox and shell security
| ID | Rule (paraphrased) | Versions | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-D001 | Managed-policy `ask` rules win over a user's `allow` rules and over a skill's `allowed-tools` | 2.1.74 | N/A | harness/approvals.py:96-111 (one gate, no policy layers) | NO | No managed settings |
| LOG-01-D002 | Common read-only commands run without a prompt: lsof, pgrep, tput, ss, fd, fdfind; fmt, comm, cmp, numfmt, expr, test, printf, getconf, seq, tsort, pr; extra `git log` / `git show` flags | 2.1.72; 2.1.71; 2.1.30 | SAME | harness/approvals.py:18-31 (only destructive / delete / send categories ask); harness/prompts.py:76-78 | NO | |
| LOG-01-D003 | Shell syntax must not smuggle commands past rules: wildcard rules never match compound commands with operators, line continuations cannot run a blocked command, heredoc delimiters are parsed, malformed input cannot inject commands; rules still match heredoc, newline and no-argument forms | 2.1.2; 2.1.6; 2.1.7; 2.1.38; 2.1.72 | DIFFERENT | harness/approvals.py:18, 21-28 (re.search over the whole command text, so newlines, continuations and compound forms are still matched) | NO | No rule parser (LOG-01-109); bwrap is the boundary |
| LOG-01-D004 | Sandboxed writes outside the allowed folders must prompt; output redirects into allowed folders (e.g. /tmp/claude/) must not | 2.1.72 | SAME | harness/sandbox.py:118-130 (/work bound read-write, /tmp tmpfs, system dirs read-only), 106-110 (self-test proves system dirs are not writable) | NO | |
| LOG-01-D005 | Creating files through a symlinked parent folder must not escape the working directory | 2.1.69 | SAME | harness/sandbox.py:260-277 (host_path resolves symlinks before the prefix check) | NO | See Doubts on the prefix check |
| LOG-01-D006 | A permission prompt says why it asks (path-safety, working-directory block) and shows the whole chained command, not just "allow reading from dir" | 2.1.49; 2.1.69 | SAME | harness/approvals.py:84-87 ("destructive command: <cmd>", "deletes files: <cmd>"); harness/api.py:145-146 | NO | |
| LOG-01-D007 | When a classifier names the rule that allowed a command, the name is checked against the real rules, so an invented description cannot grant permission | 2.1.47 | N/A | - | NO | No classifier |
| LOG-01-D008 | Saved permission rules: re-read when settings change on disk; unreachable rules are reported with a fix; "Always allow" saves rules that match again (no invalid patterns from multi-line commands; per-subcommand prefixes for compound commands); `Bash(*)` equals `Bash`; `cd <cwd> && git ...` with a mingw path does not prompt | 2.1.3; 2.1.20; 2.1.41; 2.1.47; 2.1.59; 2.1.71; 2.1.72 | N/A | harness/approvals.py:96-111 (yes / no per action, nothing saved) | NO | No rule language |
| LOG-01-D009 | Commands excluded from the sandbox still go through the Bash `ask` rules, even with `autoAllowBashIfSandboxed` | 2.1.34 | SAME | harness/sandbox.py:115-134 (every command runs in bwrap); harness/approvals.py:96 | NO | No unsandboxed path exists |
| LOG-01-D010 | In sandbox mode, writes into `.claude/skills` are blocked | 2.1.38 | PARTIAL | harness/tools/skill.py:53-59 (instructions come from the registry, not from /work); harness/sandbox.py:120 (/work/.skills copies are writable) | NO | A changed copy affects only that chat; see LOG-01-323 for /work/.git |
| LOG-01-D011 | Entering plan mode needs no approval | 2.1.0 | N/A | - | NO | No plan mode (LOG-01-328) |
| LOG-01-D012 | The permission explainer does not mark routine work (git fetch / rebase, npm install, tests, PRs) as medium risk | 2.1.2 | N/A | harness/prompts.py:75-80 (only irreversible or outward actions need confirm_action) | NO | No explainer |
| LOG-01-D013 | Background agents ask for their tool permissions before they start (superseded?: later subagents inherit the session's mode, LOG-01-049) | 2.1.20 | N/A | harness/subagents.py:65 (subagents run in the call under the same gate) | NO | |
| LOG-01-D015 | Read-only git commands use `--no-optional-locks` so they do not trigger file-watcher loops | 2.1.47 | N/A | - | NO | No file watcher, no git commands by the agent's tools |
| LOG-01-D090 | `sandbox.enableWeakerNetworkIsolation` (macOS) lets Go tools (gh, gcloud, terraform) verify TLS through a custom MITM proxy on `httpProxyPort` | 2.1.69 | N/A | harness/netproxy.py (unix-socket allowlist proxy) | NO | macOS only |

#### Topic: hooks
| ID | Rule (paraphrased) | Versions | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-D020 | SessionEnd hooks honour their own timeout (`CLAUDE_CODE_SESSIONEND_HOOKS_TIMEOUT_MS`) instead of being killed after 1.5 s | 2.1.74 | N/A | harness/hooks.py:356-361 (no SessionEnd event) | NO | See LOG-01-310 |
| LOG-01-D021 | SessionStart hooks fire once when a session is resumed or continued; their input carries `agent_type` when `--agent` is used | 2.1.73; 2.1.2 | N/A | harness/hooks.py:356-361 | NO | |
| LOG-01-D022 | Hooks can be declared in skill and agent frontmatter, scoped to that skill's or agent's lifetime, and fire once per event | 2.1.0; 2.1.72 | MISSING | harness/hooks.py:356-361 (hooks only from settings) | NO | No hook users |
| LOG-01-D023 | Async hooks get the event JSON on stdin; `transcript_path` is right for resumed and forked sessions; a PostToolUse block reason is shown once | 2.1.72 | PARTIAL | harness/hooks.py:409-418 (stdin JSON; synchronous only) | NO | See LOG-01-312 |
| LOG-01-D024 | TeammateIdle and TaskCompleted hook events; both accept `{"continue": false, "stopReason": ...}` to stop the teammate, as Stop does | 2.1.33; 2.1.69 | N/A | - | NO | No teams |
| LOG-01-D025 | Hook commands (including statusLine and fileSuggestion) run only after the workspace trust prompt is accepted; trust accepted in the home folder enables hooks for the session | 2.1.3; 2.1.51 | N/A | harness/hooks.py:356-361 (hooks come from the operator's settings file) | NO | |
| LOG-01-D026 | `disableAllHooks` in user or project settings cannot switch off hooks set by managed policy | 2.1.49 | N/A | - | NO | Admin |
| LOG-01-D027 | A blocking hook (exit 2) shows its stderr to the user (2.1.41); the same release stops stderr showing in the UI (superseded? the two fixes pull in opposite directions) | 2.1.41 | PARTIAL | harness/api.py:141-142 (UI gets "[harness:<name>]" only); harness/orchestrator.py:327-333 (reason goes to the model) | NO | |
| LOG-01-D028 | Pending async hooks are cancelled when a headless session ends; a hook that backgrounds a process returns at once instead of holding the session | 2.1.19; 2.1.23 | PARTIAL | harness/hooks.py:394-400 (subprocess.run with captured output waits for the pipe, so a backgrounded child holding stdout keeps the hook until its timeout) | NO | No hook users |
| LOG-01-D029 | The default timeout for tool hooks is 10 minutes (was 60 s) | 2.1.3 | DIFFERENT | harness/hooks.py:417 (60 s default) | NO | Per-hook `timeout` can raise it |
| LOG-01-D030 | More hook events: Setup (`--init`, `--init-only`, `--maintenance`), ConfigChange, WorktreeCreate / WorktreeRemove (also from plugins), InstructionsLoaded | 2.1.10; 2.1.49; 2.1.50; 2.1.69 | MISSING | harness/hooks.py:356-361 | NO | Adds to LOG-01-310 |
| LOG-01-D031 | HTTP hooks POST the event JSON to a URL and read JSON back | 2.1.63 | MISSING | harness/hooks.py:394-418 (command hooks only) | NO | Adds to LOG-01-311 |
| LOG-01-D032 | On Windows, hooks run through Git Bash, not cmd.exe | 2.1.47 | N/A | - | NO | Linux host |

#### Topic: subagents, background agents and teams
| ID | Rule (paraphrased) | Versions | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-D040 | Subagent model: the `model` field takes the same values as `--model` (full IDs too); with no model set an agent inherits the parent's; teammates use the leader's model or their agent file's `model`; subagents keep the right model during compaction and web search | 2.1.3; 2.1.19; 2.1.47; 2.1.72; 2.1.74 | SAME | harness/subagents.py:62-66 (sub-Orchestrator on the same local model) | NO | |
| LOG-01-D041 | Agent teams (research preview, token-heavy, `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1`); a teammate cannot spawn nested teammates through the Agent tool's `name`; `--print` does not wait on long-lived teammates | 2.1.32; 2.1.69; 2.1.71 | N/A | harness/subagents.py:53-55 (subagents only, no peers, no grandchildren) | NO | |
| LOG-01-D042 | Resuming a subagent restores its working directory; background-task notices carry `worktreePath` and `worktreeBranch` | 2.1.72 | N/A | harness/subagents.py:61 (shared /work) | NO | See LOG-01-060 |
| LOG-01-D043 | Background agents keep running when the user interrupts the main thread; they are stopped by a separate kill (Ctrl+F, or Ctrl+C / ESC twice within 3 s when the main thread is idle) that sends one aggregate notice; `/clear` stops only foreground tasks; a Ctrl+B-backgrounded query keeps its transcript across `/clear` | 2.1.47; 2.1.49; 2.1.53; 2.1.72 | DIFFERENT | harness/orchestrator.py:238-250 (stop cancels the whole run and kills its jobs); harness/subagents.py:73-76 (subagents run inside the call) | NO | Owner: stop button, no orphans at run end |
| LOG-01-D044 | Subagents can use the MCP tools the SDK host gave the session | 2.1.30 | DIFFERENT | harness/subagents.py:21-38 (each kind has a fixed tool list) | NO | By design |
| LOG-01-D045 | Async agents stream incremental output to the main thread, giving it more control and visibility | 2.1.0 | DIFFERENT | harness/subagents.py:73-76 (result returned when the run ends) | NO | See LOG-01-045 |
| LOG-01-D046 | A background agent hands back its final answer, not raw transcript data; task notices show that final response inline | 2.1.7; 2.1.47 | SAME | harness/subagents.py:83-86 | NO | Adds to LOG-01-512 |
| LOG-01-D048 | An agent's `tools` can restrict which subagent types it may spawn (`Task(agent_type)`) | 2.1.33 | N/A | harness/subagents.py:53-55 | NO | Adds to LOG-01-061 |
| LOG-01-D049 | Agent definitions gain `memory` (user / project / local scope), `isolation: worktree`, `background: true`; `--resume` reuses the previous `--agent` | 2.1.32; 2.1.33; 2.1.49; 2.1.50 | PARTIAL | harness/subagents.py:21-38 | NO | Adds to LOG-01-514 |

#### Topic: context, compaction and history
| ID | Rule (paraphrased) | Versions | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-D060 | After a compaction the agent continues the work without first writing a recap of what happened | 2.1.69 | PARTIAL | harness/prompts.py:138 (COMPACTED_NOTE only says earlier messages were summarized) | CHECK | Pair with LOG-01-009: one line "continue from the next step; do not recap" |
| LOG-01-D061 | The compaction call respects the configured output-token cap (`CLAUDE_CODE_MAX_OUTPUT_TOKENS`) | 2.1.69 | SAME | harness/context.py:369 (summary call has its own max_tokens) | NO | |
| LOG-01-D062 | PDF document blocks are stripped together with images before the compaction request, so chats with many PDFs can compact | 2.1.47 | SAME | harness/context.py:367-369 (summary request is text only) | NO | |
| LOG-01-D063 | Resume loads the compacted conversation, not the full pre-compaction history; `--continue` after `--compact` resumes from the latest point | 2.1.20; 2.1.72 | SAME | harness/orchestrator.py:159-169, 173-179 (state saves the current, compacted messages) | NO | |
| LOG-01-D064 | Auto-compaction failures are not shown to the user as error notices | 2.1.41 | SAME | harness/orchestrator.py:484-485 (summary_error left out of the UI event) | NO | |
| LOG-01-D065 | `CLAUDE_CODE_DISABLE_1M_CONTEXT` switches off the 1M window | 2.1.50 | N/A | harness/context.py:86-131 (window read from the server) | NO | |
| LOG-01-D066 | `/context` gives actionable tips: context-heavy tools, memory bloat, capacity warnings; skills are shown as their own category | 2.1.0; 2.1.74 | MISSING | - | NO | UI diagnostics |
| LOG-01-D067 | Failure mode: text with system-prompt-style tags placed at the very end of the prompt (tool schemas after ToolSearch) made models stop early with empty replies | 2.1.70 | CHECK | harness/context.py:149-150 (per-turn notes are `system` messages at the tail) | CHECK | Watch trajectories for empty finals right after a [Harness note]; see LOG-01-430 |
| LOG-01-D068 | History hygiene: no phantom "(no content)" text blocks; text the model wrote between tool calls is kept | 2.1.30; 2.1.38 | SAME | harness/context.py:137-144; harness/orchestrator.py:540 | NO | |
| LOG-01-D069 | Thinking blocks go back to the API unmodified, also with concurrent agents' interleaved streams and after an abort that left whitespace text beside a thinking block | 2.1.33; 2.1.47 | DIFFERENT | harness/context.py:141-143 (reasoning kept on the latest turn only) | NO | See LOG-01-432 |
| LOG-01-D070 | An image-dimension limit error suggests `/compact` | 2.1.42 | N/A | harness/tools/docs.py:32 (images resized to 8000 px first) | NO | |
| LOG-01-D071 | A too-large PDF error must not lock the session; size errors give the real limits (100 pages, 20 MB) | 2.1.31 | SAME | harness/tools/fs.py:37, 115-172 (PDFs read as text pages or in page ranges) | NO | See LOG-01-203 |
| LOG-01-D072 | A PDF over 10 pages that is @-mentioned is attached as a light reference, not inlined | 2.1.30 | SAME | harness/api.py:118-127 ("[Attached]" summary plus the /work path) | NO | |
| LOG-01-D073 | Images in Bash data-URL output are not put into context oversized or truncated | 2.1.72 | N/A | harness/tools/fs.py:215-219 (images reach context only through read / view_pages) | NO | |

#### Topic: Bash and processes
| ID | Rule (paraphrased) | Versions | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-D080 | Bash output is not lost when several sessions work in the same project folder | 2.1.73 | SAME | harness/tools/shell.py:65-73 (job output under /spill/<session>/jobs) | NO | |
| LOG-01-D081 | A non-zero exit shows the command's output once, not twice | 2.1.71 | SAME | harness/tools/shell.py:171 (output, then one exit line) | NO | |
| LOG-01-D082 | If the working directory was deleted, shell commands say so clearly, and a command that deletes its own cwd does not break later commands | 2.1.47; 2.1.59 | SAME | harness/tools/shell.py:40-41 (each call starts a new shell in /work) | NO | |
| LOG-01-D083 | Bash skips the login shell when a shell snapshot exists; shell functions (also `__`-prefixed) carry over through the snapshot | 2.1.47; 2.1.51 | DIFFERENT | harness/sandbox.py:133 (fresh `/bin/sh -lc` per call, no snapshot) | NO | Nothing carries over by design (tools/shell.py:40-41) |
| LOG-01-D084 | Claude Code's own and child processes do not linger after the terminal closes or disconnects (EIO caught, SIGKILL fallback) | 2.1.19; 2.1.46 | SAME | harness/sandbox.py:118 (`--die-with-parent`), 166 (setsid) | NO | Adds to LOG-01-106 |
| LOG-01-D085 | Windows shell quirks: CMD-style `2>nul` in Git Bash must not create a file named `nul` | 2.1.69 | N/A | - | NO | Linux sandbox |
| LOG-01-D086 | In a parallel batch a failed Read, WebFetch or Glob does not cancel its siblings; only Bash errors cascade (superseded? 2.1.161 stopped Bash cascading too, LOG-01-107) | 2.1.72 | SAME | harness/orchestrator.py:547-642 | NO | |
| LOG-01-D087 | Sandbox hygiene: no ghost dotfiles left after sandboxed commands, zsh heredocs and temp files work, no false "Read-only file system" failures, per-user temp dirs, `CLAUDE_CODE_TMPDIR` override | 2.1.5; 2.1.23; 2.1.31; 2.1.45; 2.1.47; 2.1.69 | SAME | harness/sandbox.py:119 (fresh tmpfs /tmp per command) | NO | |
| LOG-01-D088 | Backslash-newline continuations give no spurious empty arguments | 2.1.47 | SAME | harness/sandbox.py:133 (command handed to the shell as one string) | NO | Adds to LOG-01-116 |

#### Topic: Read, Write, Edit, Glob
| ID | Rule (paraphrased) | Versions | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-D100 | A file-not-found error suggests the corrected path when the model drops a folder from it | 2.1.49 | PARTIAL | harness/tools/base.py:91-107 (one close name in the same folder is opened, else the folder is listed; a missing folder level is not searched) | ADOPT | Small: when not found, look for the same file name anywhere under /work and name it |
| LOG-01-D101 | Read never blocks on a FIFO, /dev/stdin or a device | 2.1.41 | PARTIAL | harness/tools/fs.py:211-224 (directory checked, then read_bytes; a FIFO under /work would hang the call) | CHECK | Check `p.is_file()` before reading |
| LOG-01-D102 | Read results with U+2028 / U+2029 do not break the session | 2.1.72 | SAME | harness/tools/fs.py:233 (plain decoded text) | NO | |
| LOG-01-D103 | Write keeps intentional trailing blank lines | 2.1.47 | SAME | harness/tools/fs.py:308-310 (content written as given) | NO | |
| LOG-01-D104 | A file whose timestamp changed but whose content did not is not "unexpectedly modified" (cloud sync, antivirus, watchers) | 2.1.6; 2.1.7 | SAME | harness/tools/fs.py:44-45, 344-345 (change judged by SHA-1 of the content) | NO | |
| LOG-01-D105 | Binary files are never pulled into memory through `@include` in CLAUDE.md | 2.1.2 | N/A | harness/memory.py:40-42 | NO | |
| LOG-01-D107 | @-mentions with an anchor (`@README.md#installation`) resolve to the file | 2.1.41 | N/A | - | NO | No @-mentions |
| LOG-01-D108 | File listings honour the configured ignore patterns | 2.1.63 | PARTIAL | harness/tools/fs.py:505-507 (hidden folders skipped; no ignore file) | NO | |

#### Topic: sessions, messages, interrupts
| ID | Rule (paraphrased) | Versions | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-D110 | An unknown slash command with arguments is shown back as a warning, never silently dropped | 2.1.74 | N/A | - | NO | No slash commands in the chat |
| LOG-01-D111 | Up-arrow after an interrupt restores the prompt and rewinds the conversation in one step | 2.1.73 | N/A | harness/api.py:288-300 (rewind endpoint) | NO | UI |
| LOG-01-D112 | Queued messages keep their attached images | 2.1.72 | CHECK | harness/api.py:118-127 (attachments linked per POST) | CHECK | Mid-run queue path not verified |
| LOG-01-D113 | A message sent while the model is in extended thinking is queued and does not interrupt the thinking | 2.1.33 | SAME | harness/api.py:131 (a new message becomes a follow_up) | NO | See LOG-01-141 |
| LOG-01-D114 | `/clear` resets cached skills and starts a fresh plan file; `/fork` gets its own plan file; resume re-discovers files and skills | 2.1.0; 2.1.3; 2.1.63; 2.1.71 | SAME | harness/orchestrator.py:112-130, 181 (each chat has its own Orchestrator and skills_loaded set) | NO | |
| LOG-01-D115 | Claude Code refuses to start inside another Claude Code session | 2.1.41 | N/A | - | NO | |
| LOG-01-D116 | Session data is flushed before hooks and analytics on shutdown, so an SSH disconnect loses nothing | 2.1.50 | SAME | harness/orchestrator.py:238-240 (state saved on cancel) | NO | |

#### Topic: cron, loops and background tasks
| ID | Rule (paraphrased) | Versions | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-D120 | `/loop <interval> <prompt>` and cron tools schedule recurring prompts inside a session; `CLAUDE_CODE_DISABLE_CRON` stops them at once | 2.1.71; 2.1.72 | PARTIAL | harness/queue.py:1-8 (durable scheduler with interval jobs); harness/api.py:264-272 (GET/POST /tasks) | NO | Round 1 (LOG-01-010) said "no scheduler": there is one, but the agent has no tool for it |
| LOG-01-D121 | `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS` turns off all background work (auto-backgrounding, Ctrl+B) | 2.1.4 | SAME | harness/tools/shell.py:51-56 (`fixes.background_exec` off removes the background parameters) | NO | |
| LOG-01-D122 | TaskStop's result names the command or task it stopped | 2.1.30 | PARTIAL | harness/fixes.py:324 ("[job <id> killed]") | NO | |
| LOG-01-D123 | Background-task notices reach streaming Agent SDK sessions | 2.1.41 | N/A | - | NO | |

#### Topic: skills
| ID | Rule (paraphrased) | Versions | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-D130 | Bundled skills and commands: `/claude-api`, `/simplify`, `/batch`, `/debug` (Claude troubleshoots the session) | 2.1.30; 2.1.63; 2.1.69 | N/A | - | NO | Own skill set |
| LOG-01-D131 | Skill arguments: `$0`, `$1` shorthand and `$ARGUMENTS[0]` index syntax | 2.1.19 | N/A | harness/tools/skill.py:14-15 (load_skill takes a name only) | NO | Model-invoked skills |
| LOG-01-D132 | Slash commands and skills are one thing; skills show in the slash menu unless `user-invocable: false`; plugin name shown in skill descriptions | 2.1.0; 2.1.3; 2.1.33 | N/A | - | NO | UI |
| LOG-01-D133 | Skills in `--add-dir` folders load automatically; from a git worktree, the main repo's project agents and skills are found | 2.1.32; 2.1.47 | N/A | - | NO | One skills folder (LOG-01-408) |
| LOG-01-D134 | `--setting-sources user` also blocks dynamically discovered project skills | 2.1.69 | N/A | - | NO | |
| LOG-01-D135 | Frontmatter values are coerced: a bare number `name: 3000`, a YAML-sequence `argument-hint`, a YAML-array description do not crash | 2.1.47; 2.1.51 | PARTIAL | harness/skills.py:38-56 (flat key: value parser) | NO | Adds to LOG-01-402 |
| LOG-01-D136 | Skills a subagent invoked do not appear in the main context after compaction | 2.1.45 | SAME | harness/subagents.py:62-67 | NO | Adds to LOG-01-407 |

#### Topic: memory and instruction files
| ID | Rule (paraphrased) | Versions | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-D140 | Claude records and recalls memories by itself as it works; `autoMemoryDirectory` sets the folder; project config and auto memory are shared across worktrees of one repo | 2.1.32; 2.1.59; 2.1.63; 2.1.74 | DIFFERENT | harness/memory.py:44-77 | CHECK | Same as LOG-01-410 (owner design) |
| LOG-01-D141 | External CLAUDE.md imports need approval; the dialog names the files and where they come from | 2.1.6 | N/A | harness/memory.py (memory written by the harness only) | NO | |
| LOG-01-D142 | The same CLAUDE.md is never loaded twice (nested worktree, drive-letter case) | 2.1.47; 2.1.69 | SAME | harness/api.py:95-100 (one memory file, read once) | NO | |
| LOG-01-D143 | CLAUDE.md from `--add-dir` folders loads with `CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD=1`; conditional rules and nested CLAUDE.md also load in print mode | 2.1.20; 2.1.69 | N/A | - | NO | Adds to LOG-01-412 |

#### Topic: system prompt, prompt cache, modes
| ID | Rule (paraphrased) | Versions | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-D150 | The system prompt carries built-in git commit and PR workflow instructions; `includeGitInstructions: false` / `CLAUDE_CODE_DISABLE_GIT_INSTRUCTIONS` removes them | 2.1.69 | N/A | harness/prompts.py:32-96 (no git workflow section) | NO | Document assistant |
| LOG-01-D151 | Prompt-cache stability: output style fixed at session start, MCP instructions that connect later do not bust the cache, the cache is invalidated when tool descriptions or schemas change (not only names), date moved out of the system prompt | 2.1.30; 2.1.42; 2.1.70; 2.1.72; 2.1.73 | SAME | harness/prompts.py:1-6 (static SYSTEM) | NO | Adds to LOG-01-420 |
| LOG-01-D152 | `--system-prompt-file` and `--append-system-prompt-file` also work in interactive mode | 2.1.69 | N/A | - | NO | |
| LOG-01-D153 | Minimal mode (`CLAUDE_CODE_SIMPLE`): Bash and the file edit tool only; no MCP, attachments, hooks, CLAUDE.md, skills, session memory or custom agents | 2.1.49; 2.1.50 | PARTIAL | harness/orchestrator.py:99, 281-285 (tool_allowlist) | NO | See LOG-01-117 |
| LOG-01-D160 | Effort levels low / medium / high, max removed (superseded? later releases have xhigh and max, LOG-01-435); Opus 4.6 defaults to medium on Max / Team; "ultrathink" gives high effort for the next turn | 2.1.68; 2.1.72 | DIFFERENT | harness/config.py:33-34, 120-125 | OWNER | Owner thinking budgets (LOG-01-434) |
| LOG-01-D161 | Effort can be changed while a turn runs | 2.1.73 | N/A | - | NO | UI |
| LOG-01-D190 | Plan mode: `/plan <description>` enters it and starts; `plansDirectory` sets where plans go; plan mode survives compaction; no proactive ticks while in plan mode | 2.1.9; 2.1.41; 2.1.47; 2.1.72 | N/A | - | NO | No plan mode (LOG-01-328) |

#### Topic: MCP, plugins, logging, connections
| ID | Rule (paraphrased) | Versions | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-D170 | MCP: a plugin server that duplicates a manual one is skipped; `.mcp.json` servers need per-server approval; a timed-out stdio server's child is killed; failed connectors show a notice instead of silently losing their tools; tool search works behind `ANTHROPIC_BASE_URL` with `ENABLE_TOOL_SEARCH`, disables `tool_reference` on proxies and finds tools when the prompt is a launch argument; responses with special Unicode parse | 2.1.15; 2.1.20; 2.1.50; 2.1.69; 2.1.70; 2.1.71; 2.1.72 | N/A | - | NO | No MCP |
| LOG-01-D171 | Plugins: `--plugin-dir` overrides an installed plugin of the same name unless managed settings force it; `/reload-plugins`; plugin hooks keep firing after `/plugin` changes and two plugins with the same command template both run; plugins ship `settings.json`; plugin commands, agents and hooks work right after install; uninstalling a project plugin writes `settings.local.json`; bare-name agent skills resolve | 2.1.45; 2.1.47; 2.1.49; 2.1.69; 2.1.71; 2.1.74 | N/A | - | NO | No plugins |
| LOG-01-D180 | Debug logs are not written by default (`/debug` turns them on mid-session); tool failures and denials are written to the debug log | 2.1.27; 2.1.71 | DIFFERENT | harness/trajectory.py (every run is logged) | NO | Trajectories are the harness's audit log |
| LOG-01-D195 | Connection errors name their cause (ECONNREFUSED, SSL); a 404 from a proxy on the streaming endpoint falls back to non-streaming; WebFetch uses the proxy set in settings env | 2.1.33 | N/A | harness/llm.py:192-218 | NO | Local vLLM |
| LOG-01-D196 | File-history snapshots are capped so long sessions do not grow memory without bound | 2.1.50 | N/A | harness/workspace.py:52-76 (git checkpoints) | NO | |
| LOG-01-D197 | Task tools: dependency tracking; tasks can be deleted with TaskUpdate; ids never reused after delete; `CLAUDE_CODE_ENABLE_TASKS=false` keeps the old todo list; `activeForm` no longer required | 2.1.16; 2.1.19; 2.1.20; 2.1.21; 2.1.69 | DIFFERENT | harness/tools/todo.py:21-46 (whole-list todo_write) | NO | See LOG-01-416 |

#### Round 1 rules extended by part 1 (status and verdict unchanged; versions to add to their history)
| Round 1 ID | Versions found in chunk D |
|---|---|
| LOG-01-001 | 2.1.14 (blocking limit hit at ~65% instead of ~98%) |
| LOG-01-010 | 2.1.47 (session name and plan mode survive compaction) |
| LOG-01-014 | 2.1.70 (images kept in the summary request for cache reuse) |
| LOG-01-019 | 2.1.7, 2.1.21 |
| LOG-01-021 | 2.1.32 |
| LOG-01-023 | 2.1.51 (50K, was 100K) |
| LOG-01-024 | 2.1.69 |
| LOG-01-025 | 2.1.32 (2% budget) |
| LOG-01-031 | 2.1.7 (10% default), 2.1.9 (`auto:N`) |
| LOG-01-032 | 2.1.71 |
| LOG-01-059 | 2.1.30 |
| LOG-01-106 | 2.1.73 |
| LOG-01-110 | 2.1.38 |
| LOG-01-116 | 2.1.10, 2.1.32 |
| LOG-01-130 | 2.1.23 (ripgrep timeout returned empty instead of an error) |
| LOG-01-133 | 2.1.47 |
| LOG-01-140 | 2.1.21 |
| LOG-01-141 | 2.1.20 (agents ignored messages sent while working) |
| LOG-01-202 | 2.1.71 |
| LOG-01-203 | 2.1.30, 2.1.31 |
| LOG-01-210 | 2.1.21, 2.1.31 |
| LOG-01-211 | 2.1.2 (bash and tool output saved to disk instead of cut) |
| LOG-01-214 | 2.1.72 |
| LOG-01-221 | 2.1.47 |
| LOG-01-224 | 2.1.47 |
| LOG-01-245 | 2.1.49, 2.1.72 |
| LOG-01-304 | 2.1.9 |
| LOG-01-312 | 2.1.69 (`agent_id`, `agent_type`) |
| LOG-01-314 | 2.1.73 |
| LOG-01-326 | 2.1.7 |
| LOG-01-402 | 2.1.69 |
| LOG-01-403 | 2.1.9, 2.1.69 |
| LOG-01-405 | 2.1.69 (interactive tools in allowed-tools still ask) |
| LOG-01-406 | 2.1.19 |
| LOG-01-407 | 2.1.70 |
| LOG-01-408 | 2.1.6, 2.1.69 (never from gitignored folders) |
| LOG-01-420 | 2.1.73 |
| LOG-01-443 | 2.1.72 |
| LOG-01-444 | 2.1.7 |
| LOG-01-501 | 2.1.9, 2.1.69 |
| LOG-01-512 | 2.1.69 (more concise subagent reports) |
| LOG-01-514 | 2.1.72 (Agent `model` restored) |
| LOG-01-515 | 2.1.47 |
| LOG-01-600 | 2.1.2 |

## Top gaps (ADOPT / CHECK with MISSING or PARTIAL, most important first)
1. LOG-01-D100 (ADOPT, PARTIAL): when a path is not found, also look for that file name elsewhere under /work and
   name it. Claude Code 2.1.49 fixed exactly the "model dropped a folder from the path" case; the harness only matches
   close names in the same folder (harness/tools/base.py:91-107).
2. LOG-01-D060 (CHECK, PARTIAL): after compaction, tell the model to carry on from the next step without a recap
   (2.1.69). Do it together with LOG-01-009 in COMPACTED_NOTE (harness/prompts.py:138).
3. LOG-01-D067 (CHECK): a documented failure mode where tag-style text at the end of the prompt made models stop
   early with empty replies (2.1.70). The harness puts its per-turn notes at the tail as `system` messages
   (harness/context.py:149-150). Check trajectories for empty finals that follow a note (links to LOG-01-430).
4. LOG-01-D101 (CHECK, PARTIAL): read can hang on a FIFO or device under /work (harness/tools/fs.py:211-224). Check
   `is_file()` before reading.
5. LOG-01-D112 (CHECK): queued mid-run messages keep their images. Not verified.
6. LOG-01-D120 (correction to round 1): the harness does have a scheduler (harness/queue.py, /tasks API), so round
   1's LOG-01-010 note "no scheduler" is wrong. No change proposed.

## Linked sources not assigned
- https://code.claude.com/docs/en/settings.md#settings-files (linked from 2.1.51)
- https://code.claude.com/docs/en/fast-mode.md (2.1.36)
- https://code.claude.com/docs/en/keybindings.md (2.1.18)
- https://code.claude.com/docs/en/setup.md (2.1.15)

## Doubts
- Coverage stopped at line 10649 on the owner's order. Lines 10650-12313 (the rest of 2.1.0, then 2.0.76 down to
  0.2.21) were not re-read in round 2. For those versions only round 1's keyword-filtered reading exists.
- The 2.1.0 bullet saying sensitive data (OAuth tokens, API keys, passwords) could leak into debug logs was read but
  has no row. Whether the harness trajectory logs ever hold secrets was not checked (harness/trajectory.py has no
  redaction code).
- The ledger's skip counts per category come from my own reading and were not computed by a script. The bullet totals
  per version were computed by a script (r2d/count.py).
- harness/sandbox.py:275 checks the workspace prefix without a trailing separator. Session folder names are
  fixed-length ids, so a sibling folder cannot pass the check in practice. It is noted here only.
- LOG-01-D081 (Bash output shown once) is judged from the format line at harness/tools/shell.py:171, not from a run.
