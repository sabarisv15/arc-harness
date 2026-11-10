# Changelog round 2: What's new pages and platform release notes, read line by line (cluster LOG, agent LOG-R2e)

## Checkpoint
- 2026-10-29 start. Brief read in full; round 1 (12-changelog-whatsnew.md) read in full (rules LOG-01-*, LOG-02-*, LOG-03-*).
- Pages done: index + all 24 weekly pages w13-w37 (no w31 exists), every line read. DONE.
- Release-note lines done: 0 / 848. Platform release notes SKIPPED by owner order (coordinator, 2026-10-29: tokens matter; round 1 covered them in part, LOG-03-* stand).

Agent coverage: 26 sources assigned (index, 24 weekly pages, platform release notes); 25 read in full; 0 lossy; 1 skipped by owner order (platform release notes); 0 failed. 201 rule rows: SAME 43, PARTIAL 38, MISSING 30, DIFFERENT 21, N/A 69. Verdict: ADOPT 11, CHECK 17, OWNER 6, NO 167.

Method: every source was already downloaded in full with curl (raw markdown) by round 1 and is read here with the Read
tool, every line, feature bodies and code samples included. ID scheme: `LOG2E-Wnn-k` for the weekly page of week nn,
`LOG2E-IDX-k` for the index, `LOG2E-PRN-k` for the platform release notes. Where round 1 already holds the same rule,
the row says "= LOG-01-xxx" (or LOG-02 / LOG-03) and reuses that status after a re-check of the cited code.
Harness evidence: `D:\arcnave-harness` as of 2026-10-29, read only.

## What's new, Week 13 (March 23-27, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w13.md | fetched: 2026-10-29 (round 1 download) | raw: inv/raw/LOG/whatsnew-2026-w13.txt (118 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.83 -> v2.1.85, 6 features) | 0 (summary of the sections below) |
| Auto mode (research preview) | 2 |
| Computer use (Desktop) | 1 |
| PR auto-fix (Web) | 1 |
| Transcript search (v2.1.83) | 0 (terminal UI key bindings) |
| PowerShell tool (preview, v2.1.84) | 1 |
| Conditional hooks (v2.1.85) | 1 |
| Other wins | 6 (plugin userConfig, VS Code banner, deep links, Ctrl+X Ctrl+E, /status: UI or plugin admin, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W13-01 | Auto mode hands permission prompts to a classifier: safe edits and commands run without a prompt, destructive or suspicious actions are blocked and shown to the user; it sits between approving every write and skipping all permissions | Auto mode | DIFFERENT | harness/approvals.py:19-31, 66-88 (regex categories delete / send / network ask; everything else runs); harness/config.py:238-240 | NO | = LOG-01-058: rule gate, no classifier. The effect (reversible work runs, destructive asks) matches harness/prompts.py:75-80 |
| LOG2E-W13-02 | Auto mode can be made the default with `permissions.defaultMode: "auto"` | Auto mode | N/A | - | NO | Settings surface of Claude Code; the harness mode is set by ARCNAVE_AUTO_APPROVE (approvals.py:59-60) |
| LOG2E-W13-03 | Computer use (desktop control) is off by default and asks before each action; meant for things with no API (GUI-only apps) | Computer use | N/A | harness/tools/browser.py (check_page: headless page check only) | NO | No desktop in the sandbox |
| LOG2E-W13-04 | PR auto-fix: the agent watches CI, fixes failures and review nits and pushes until green | PR auto-fix | N/A | - | NO | Cloud / GitHub product |
| LOG2E-W13-05 | On Windows a native PowerShell tool runs cmdlets and Windows paths without going through Git Bash (`CLAUDE_CODE_USE_POWERSHELL_TOOL=1`) | PowerShell tool | N/A | harness/tools/shell.py:38 (Linux bash sandbox) | NO | Linux only |
| LOG2E-W13-06 | A hook handler can carry an `if` field in permission-rule syntax (e.g. `Bash(git commit *)`) so it only spawns for matching calls, cutting process overhead | Conditional hooks | PARTIAL | harness/hooks.py:374-391 (matcher is a tool-name regex; no `if` on the command) | NO | = LOG-01-311 (comma matcher part is ADOPT there); `if` itself not needed while no hooks are configured |
| LOG2E-W13-07 | `CwdChanged` and `FileChanged` hook events exist for direnv-style setup | Other wins | MISSING | harness/hooks.py:356-361 (PreToolUse, PostToolUse, Stop, SubagentStop) | NO | = LOG-01-310 |
| LOG2E-W13-08 | An agent definition may declare `initialPrompt` in frontmatter to submit a first turn automatically | Other wins | N/A | harness/subagents.py:21-37 (fixed kinds, task given per call) | NO | = LOG-01-514 |
| LOG2E-W13-09 | Pasted images get `[Image #N]` chips that can be referred to by position | Other wins | PARTIAL | harness/workspace.py:105-141 (attachments listed with their /work paths) | NO | Paths serve the same purpose (cf. LOG-01-600) |
| LOG2E-W13-10 | Interrupting before any response restores the user's input | Other wins | N/A | - | NO | UI |
| LOG2E-W13-11 | After 75+ minutes away the user is nudged to `/clear` (fresh context for a new task) | Other wins | N/A | - | NO | Terminal UX; the harness chat UI starts a new chat per task |
| LOG2E-W13-12 | `managed-settings.d/` drop-in directory merges layered policy fragments | Other wins | N/A | harness/config.py:336-346 (defaults, one YAML, env) | NO | Enterprise admin |

## What's new, Week 14 (March 30 - April 3, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w14.md | raw: inv/raw/LOG/whatsnew-2026-w14.txt (98 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.86 -> v2.1.91) | 0 |
| Computer use in the CLI (research preview) | 1 |
| /powerup (v2.1.90) | 0 (in-terminal lessons, UI) |
| Flicker-free rendering (v2.1.89) | 0 (renderer, `CLAUDE_CODE_NO_FLICKER`) |
| MCP result-size override (v2.1.91) | 1 |
| Plugin executables on PATH (v2.1.91) | 1 |
| Other wins | 6 (/buddy joke, voice mode, deep links: no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W14-01 | Computer use in the CLI lets the agent open GUI apps, test its own change and fix what breaks (closing the verification loop where no API exists); macOS, Pro/Max only | Computer use in the CLI | N/A | harness/tools/browser.py (check_page verifies /work web pages) | NO | The harness's own verify-the-output loop is check_page for pages, render checks in the skills |
| LOG2E-W14-02 | Tool results over the global cap are saved to disk with a file reference; a tool whose results are inherently large may raise its own inline cap (`anthropic/maxResultSizeChars`, hard ceiling 500,000 characters) | MCP result-size override | SAME | harness/tools/base.py:125-156 (one cap + spill file), 132-133 (read / view_pages get their own larger cap) | NO | Per-tool cap exists for the paging tools |
| LOG2E-W14-03 | Executables in a plugin's `bin/` are put on the Bash tool's PATH so the agent calls them as bare commands | Plugin executables on PATH | PARTIAL | harness/tools/skill.py:53-59 (skill scripts copied to /work/.skills/<name>/scripts and listed by path) | NO | Explicit paths work; a PATH entry is not needed |
| LOG2E-W14-04 | A `PermissionDenied` hook fires on classifier denials and can return `retry: true` so the agent tries a different approach; denied actions can be retried manually | Other wins | MISSING | harness/hooks.py:356-361 | NO | = LOG-01-310 |
| LOG2E-W14-05 | PreToolUse may return `permissionDecision: "defer"`: a headless run pauses at that call and exits with a `deferred_tool_use` payload so an app can ask the user, then resume | Other wins | MISSING | harness/hooks.py:430-438 (decision block / deny only) | NO | The harness UI already pauses on its own approval events (approvals.py:90-111) |
| LOG2E-W14-06 | `disableSkillShellExecution` blocks inline shell in skills and custom commands | Other wins | SAME | harness/tools/skill.py:27-59 (a skill body is returned as text; nothing in it is executed at load) | NO | |
| LOG2E-W14-07 | Edit works on a file viewed with `cat` or `sed -n`, without a separate Read | Other wins | MISSING | harness/tools/fs.py:58-68 (only read / write / bash redirect targets count) | CHECK | = LOG-01-204 |
| LOG2E-W14-08 | Hook output over 50K characters is saved to disk with a path and preview instead of being put into context | Other wins | MISSING | harness/orchestrator.py:320-364 (hook reason / context appended whole) | ADOPT | = LOG-01-305 (later lowered to 10,000 chars) |
| LOG2E-W14-09 | Thinking summaries are off by default in interactive sessions (`showThinkingSummaries: true` restores them) | Other wins | DIFFERENT | harness/api.py:6, 138-148 (tool steps streamed as reasoning_content for the UI) | NO | Display choice in the owner's chat UI |

## What's new, Week 15 (April 6-10, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w15.md | raw: inv/raw/LOG/whatsnew-2026-w15.txt (80 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.92 -> v2.1.101) | 0 |
| Ultraplan (research preview) | 1 |
| Monitor tool (v2.1.98) | 2 |
| /autofix-pr (CLI) | 0 (cloud PR auto-fix, same as LOG2E-W13-04) |
| /team-onboarding (v2.1.101) | 0 (generates a ramp-up guide; product command) |
| Other wins | 4 (Focus view, cloud wizards, /agents tabs, /cost, /release-notes, status line, CA store, Mantle: UI / install, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W15-01 | Ultraplan: the plan is drafted in a cloud session, the user comments on single sections and asks for revisions, then chooses where it runs | Ultraplan | N/A | harness/orchestrator.py:438-445 (plan_preview: a plan turn before acting, no review loop) | NO | Cloud product; = LOG-01-328 for plan mode |
| LOG2E-W15-02 | The Monitor tool starts a background watcher whose every event arrives as a new message the agent reacts to at once, instead of a Bash sleep loop holding the turn open | Monitor tool | PARTIAL | harness/tools/shell.py:32-36, 132-138 (poll with wait_s: a blocking wait inside a tool call) | NO | = LOG-01-120 / LOG-01-121 |
| LOG2E-W15-03 | `/loop` without an interval self-paces: the agent schedules the next check from the task, or uses Monitor to avoid polling at all | Monitor tool | N/A | - | NO | No scheduler in the harness (one run per user message) |
| LOG2E-W15-04 | Default effort became `high` for API-key, cloud-provider, Team and Enterprise users | Other wins | DIFFERENT | harness/config.py:33-34, 120-125 | OWNER | = LOG-01-434 (owner budgets 6K/12K/24K) |
| LOG2E-W15-05 | With `CLAUDE_CODE_PERFORCE_MODE`, Edit/Write fail on read-only files with a `p4 edit` hint instead of silently overwriting | Other wins | SAME | harness/tools/fs.py:308-310 (write_bytes on a read-only file raises), harness/tools/base.py:87-88 (error returned to the model) | NO | No hint text, but nothing is overwritten silently |
| LOG2E-W15-06 | Bash permission checks were hardened: backslash-escaped flags, env-var prefixes, `/dev/tcp` redirects and compound commands now prompt | Other wins | PARTIAL | harness/approvals.py:19, 28 (word search anywhere in the command catches prefixes, compounds and `rm \-rf`); `/dev/tcp` not matched | NO | `/dev/tcp` is harmless while the sandbox has no network (harness/config.py:48, 262; netproxy only for listed hosts) |
| LOG2E-W15-07 | A `UserPromptSubmit` hook can set the session title (`hookSpecificOutput.sessionTitle`) | Other wins | MISSING | harness/hooks.py:356-361 | NO | = LOG-01-310 |

## What's new, Week 16 (April 13-17, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w16.md | raw: inv/raw/LOG/whatsnew-2026-w16.txt (89 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.105 -> v2.1.113) | 0 |
| Claude Opus 4.7 (new model) | 1 |
| Routines (web) | 1 |
| /usage breakdown (CLI) | 1 |
| Mobile push notifications (mobile) | 1 |
| Native binaries (v2.1.113) | 0 (install packaging) |
| Other wins | 8 (/tui, /theme, /undo alias UI parts: no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W16-01 | `xhigh` effort sits between `high` and `max` and is recommended for most coding and agentic work; it is applied the first time a user switches to Opus 4.7 | Claude Opus 4.7 | DIFFERENT | harness/config.py:33-34 (medium default; "xhigh is the overthinking culprit"), 120-125 | OWNER | = LOG-01-434 |
| LOG2E-W16-02 | Routines: templated cloud agents fire on a schedule, a GitHub event or an API call (`/fire` endpoint with a token) | Routines | N/A | harness/queue.py (job queue for the local UI) | NO | Cloud product |
| LOG2E-W16-03 | `/usage` shows what drives usage (parallel sessions, subagents, cache misses, long context) with a share and a tip each | /usage breakdown | PARTIAL | harness/prompts.py:150-157 (receipt: tokens, thinking, steps, tool calls) | NO | Plan-limit UI; the receipt covers our need |
| LOG2E-W16-04 | With Remote Control the agent can send a push notification when a long task ends or it needs a decision ("Push when Claude decides") | Mobile push notifications | N/A | harness/events.py (UI event bus) | NO | Mobile product |
| LOG2E-W16-05 | `/ultrareview`: cloud review by parallel agents plus an adversarial critique pass | Other wins | PARTIAL | harness/subagents.py:27-34 (read-only checker subagent) | NO | Cloud product; the checker covers a single review pass |
| LOG2E-W16-06 | Session recap: a one-line summary of what happened while the user was away (`/recap`) | Other wins | N/A | - | NO | Terminal UI |
| LOG2E-W16-07 | Plugins can ship background watchers (`monitors` manifest key) that arm at session start or when a skill is invoked | Other wins | N/A | - | NO | No plugin system |
| LOG2E-W16-08 | `/fewer-permission-prompts` scans transcripts for common read-only calls and proposes an allowlist | Other wins | N/A | harness/approvals.py:66-88 (only delete / send / network ask; read-only calls never prompt) | NO | Nothing to allowlist |
| LOG2E-W16-09 | The agent can discover and run built-in commands (`/init`, `/review`, `/security-review`) through the Skill tool | Other wins | N/A | harness/tools/skill.py:19-24 (load_skill lists skills only) | NO | No slash commands in the harness |
| LOG2E-W16-10 | `PreCompact` hooks can block compaction (exit 2 or `{"decision":"block"}`) | Other wins | MISSING | harness/hooks.py:356-361 | NO | = LOG-01-022 |
| LOG2E-W16-11 | `ENABLE_PROMPT_CACHING_1H` opts API-key and cloud users into a 1-hour prompt cache TTL | Other wins | N/A | - | NO | API billing; vLLM prefix cache has no TTL (cf. LOG-01-016) |
| LOG2E-W16-12 | `sandbox.network.deniedDomains` carves domains out of a broader allowed wildcard | Other wins | SAME | harness/netproxy.py:84-89; harness/config.py:58 | NO | = LOG-01-113 |
| LOG2E-W16-13 | `/undo` is an alias of `/rewind`; `/proactive` an alias of `/loop` | Other wins | SAME | harness/api.py:16, 288-300 (rewind) | NO | = LOG-01-240 |
| LOG2E-W16-14 | Deny rules match through `env` / `sudo` / `watch` wrappers; `Bash(find:*)` allow rules never approve `-exec` / `-delete` | Other wins | SAME | harness/approvals.py:19-22 | NO | = LOG-01-110 |

## What's new, Week 17 (April 20-24, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w17.md | raw: inv/raw/LOG/whatsnew-2026-w17.txt (74 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.114 -> v2.1.119) | 0 |
| /ultrareview (research preview) | 1 |
| Session recap (CLI) | 0 (same as LOG2E-W16-06) |
| Custom themes (v2.1.118) | 0 (colour themes, UI) |
| Claude Code on the web (web) | 0 (redesign, UI) |
| Other wins | 6 (Vim visual mode, /cost + /stats merge, /config persistence, --from-pr hosts, `claude plugin tag`: UI / plugin admin, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W17-01 | Run a multi-agent bug hunt (ultrareview) before merging critical changes such as auth or data migrations | /ultrareview | N/A | harness/subagents.py:27-34 (checker kind) | NO | Cloud review product; guideline for users |
| LOG2E-W17-02 | Hooks can call an already-connected MCP tool directly (`type: "mcp_tool"`) | Other wins | N/A | harness/hooks.py:356-361 | NO | = LOG-02-001 |
| LOG2E-W17-03 | A forked subagent (`CLAUDE_CODE_FORK_SUBAGENT=1`) inherits the full conversation instead of starting fresh | Other wins | MISSING | harness/subagents.py:62-66 (fresh context only) | CHECK | = LOG-01-048 |
| LOG2E-W17-04 | Default effort for Pro/Max on Opus 4.6 and Sonnet 4.6 raised from `medium` to `high` | Other wins | DIFFERENT | harness/config.py:33-34 | OWNER | = LOG-01-434 |
| LOG2E-W17-05 | Native macOS/Linux builds drop the Glob and Grep tools and give the agent embedded `bfs` and `ugrep` through Bash, saving a tool round-trip | Other wins | DIFFERENT | harness/tools/fs.py:412, 501 (grep / glob tools); harness/tools/shell.py:47-48 (bash description steers to them) | NO | Dedicated tools give the harness its paging and output caps (= LOG-01-210 SAME for the older Claude design) |
| LOG2E-W17-06 | Auto-mode rule lists can include `"$defaults"` to add custom rules beside the built-in list instead of replacing it | Other wins | SAME | harness/config.py:238-240 (`require_approval_for` / `always_ask` lists extend fixed checks in approvals.py:19-31) | NO | Built-in patterns are always kept |
| LOG2E-W17-07 | Context use is computed against the model's native window (1M for Opus 4.7), so compaction does not fire early | Other wins | SAME | harness/config.py:98-103 (window = served max_model_len); harness/context.py:379-405 | NO | = LOG-01-018 / LOG-01-001 |
| LOG2E-W17-08 | `/resume` on a large stale session offers to summarise it before re-reading it | Other wins | PARTIAL | harness/orchestrator.py:173-188 (load_state restores as saved; compaction runs on the next call when near the window) | NO | Automatic compaction covers it |

## What's new, Week 18 (April 27 - May 1, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w18.md | raw: inv/raw/LOG/whatsnew-2026-w18.txt (80 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.120 -> v2.1.126) | 0 |
| Sign in without a browser callback (v2.1.126) | 0 (login) |
| claude project purge (v2.1.124) | 1 |
| Resume by PR URL (v2.1.122) | 0 (session picker, UI) |
| Windows without Git Bash | 1 |
| Other wins | 5 (plugin prune, /skills filter, `claude ultrareview` CI, Bedrock tier, /terminal-setup, mTLS, memory-leak fixes: no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W18-01 | `claude project purge` deletes a project's transcripts, tasks, file history and config, with `--dry-run` to preview and a confirmation unless `-y` | claude project purge | N/A | harness/approvals.py:40-41 (deleting uploads always asks) | NO | Admin command; the preview-then-confirm pattern for deletes is already the harness's rule |
| LOG2E-W18-02 | When Bash is absent, PowerShell becomes the shell tool | Windows without Git Bash | N/A | harness/tools/shell.py:38 | NO | Linux sandbox |
| LOG2E-W18-03 | An MCP server can opt out of tool-search deferral (`alwaysLoad: true`) so its tools are always loaded | Other wins | N/A | - | NO | = LOG-01-504 (no deferral; all tools loaded) |
| LOG2E-W18-04 | PostToolUse hooks can replace the output of any tool (`hookSpecificOutput.updatedToolOutput`) | Other wins | MISSING | harness/hooks.py:430-438 | NO | = LOG-02-002 |
| LOG2E-W18-05 | Bypass-permissions mode no longer prompts for writes to protected paths (`.claude/`, `.git/`, `.vscode/`, shell config), but catastrophic removal commands still prompt as a safety net | Other wins | SAME | harness/approvals.py:19-41 (rm / rmdir / shred / Python deletes ask; deleting uploads asks even in auto_allow) | NO | = LOG-01-108. Protected-path writes: see LOG-01-323 (ADOPT), still relevant because the harness keeps its rewind commits in /work/.git |
| LOG2E-W18-06 | The model list can come from the gateway's `/v1/models` endpoint | Other wins | SAME | harness/context.py:86-131 (window read from /v1/models) | NO | = LOG-01-018 |
| LOG2E-W18-07 | MCP servers that fail at startup with a transient error are retried up to 3 times instead of staying disconnected | Other wins | N/A | - | NO | No MCP; cf. LOG-01-604 for telling the agent a service is down |

## What's new, Week 19 (May 4-8, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w19.md | raw: inv/raw/LOG/whatsnew-2026-w19.txt (35 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.128 -> v2.1.136) | 0 |
| Plugins from .zip archives and URLs | 0 (plugin loading) |
| History search across all your projects (v2.1.129) | 0 (Ctrl+R, UI) |
| Other wins | 6 (alternate-screen opt-out, package-manager update, /mcp tool count, --channels, OAuth fixes, `parentSettingsBehavior`: UI / admin, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W19-01 | `worktree.baseRef` (`fresh` default / `head`): new worktrees branch from the remote default so unpushed commits stay out | Other wins | N/A | - | NO | = LOG-01-245 (no worktrees) |
| LOG2E-W19-02 | `autoMode.hard_deny` rules block matching actions unconditionally, whatever allow exceptions say | Other wins | PARTIAL | harness/config.py:240; harness/approvals.py:33-48, 93 (`always_ask`: asked of a person even in auto_allow, never auto-approved) | NO | The harness asks rather than blocks; a person still decides |
| LOG2E-W19-03 | Hooks receive the active effort level (`effort.level`, `$CLAUDE_EFFORT`) and Bash commands can read `$CLAUDE_EFFORT` | Other wins | MISSING | harness/hooks.py:409-414 (payload: session_id, transcript_path, cwd, hook_event_name, tool fields) | NO | No hook users today |
| LOG2E-W19-04 | `CLAUDE_CODE_SESSION_ID` is in the Bash subprocess environment, matching the hook `session_id` | Other wins | MISSING | harness/sandbox.py:116-132, 179 (only PATH, HOME, LANG ... are set) | NO | Not needed by skills |
| LOG2E-W19-05 | Subprocesses (Bash, hooks, MCP) do not inherit the CLI's `OTEL_*` variables | Other wins | SAME | harness/sandbox.py:116-118 (`--clearenv`) | NO | = LOG-01-112 |
| LOG2E-W19-06 | Subagent progress summaries are built to hit the prompt cache (about 3x less cache-creation cost) | Other wins | N/A | harness/subagents.py:21-31 (static subagent prompts) | NO | No progress summaries; static prompts already reuse vLLM's prefix cache |

## What's new, Week 20 (May 11-15, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w20.md | raw: inv/raw/LOG/whatsnew-2026-w20.txt (61 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.139 -> v2.1.142) | 0 |
| Agent view (research preview) | 1 |
| /goal (v2.1.139) | 2 |
| Fast mode on Opus 4.7 (research preview) | 0 (speed / pricing: about 2.5x speed at $30/$150 per MTok) |
| Other wins | 7 (`claude agents` flags, `terminalSequence`, Remote Control with API keys, `claude plugin details`, /feedback: UI / admin, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W20-01 | Agent view: every session on one screen (running, blocked on the user, done); background sessions keep running without a terminal | Agent view | N/A | harness/queue.py (UI job queue) | NO | UI product |
| LOG2E-W20-02 | `/goal <condition>`: after every turn a fast model checks whether the stated completion condition holds; if not, the agent starts another turn instead of handing back; the goal clears once met | /goal | PARTIAL | harness/fixes.py:190-224 (CompletionGate: rejects a final answer with no tool call, with an unrun write, or once for a verify pass; off by default, harness/config.py:213); harness/orchestrator.py:350-364 (Stop hooks can keep the agent working, cap 8) | CHECK | No user-set condition and no separate judge model; the gate is a fixed check list |
| LOG2E-W20-03 | A goal suits substantial work with a verifiable end state (e.g. every call site compiles and the tests pass) | /goal | N/A | - | NO | Usage guideline for users |
| LOG2E-W20-04 | Hooks may use an exec form (`args: string[]`) that spawns the command without a shell, so paths never need quoting | Other wins | MISSING | harness/hooks.py:394-398 (`shell=True`) | NO | = LOG-01-311 |
| LOG2E-W20-05 | `continueOnBlock` for PostToolUse hooks feeds the rejection reason back and continues the turn | Other wins | SAME | harness/orchestrator.py:336-348 | NO | = LOG-01-309 |
| LOG2E-W20-06 | Rewind menu "Summarize up to here" compresses earlier context while keeping recent turns intact | Other wins | MISSING | harness/orchestrator.py:190-211 (rewind only cuts) | CHECK | = LOG-01-021 |
| LOG2E-W20-07 | MCP stdio servers get `CLAUDE_PROJECT_DIR` like hooks | Other wins | MISSING | harness/hooks.py:409-414 | NO | = LOG-01-312 |
| LOG2E-W20-08 | A plugin's details show its projected per-session token cost | Other wins | N/A | - | NO | See LOG2E-W36-03 for the skill equivalent |
| LOG2E-W20-09 | A plugin with a root-level `SKILL.md` and no `skills/` folder is surfaced as a skill | Other wins | N/A | harness/skills.py:69-86 (skills/<name>/SKILL.md only) | NO | One skills folder |
| LOG2E-W20-10 | `subagent_type` matches case- and separator-insensitively ("Code Reviewer" -> `code-reviewer`) | Other wins | PARTIAL | harness/subagents.py:36-37, 45, 64 (unknown kind silently gets the general prompt and tools) | ADOPT | = LOG-02-003 |

## What's new, Week 21 (May 18-22, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w21.md | raw: inv/raw/LOG/whatsnew-2026-w21.txt (31 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.143 -> v2.1.149) | 0 |
| Auto mode on the Pro plan (CLI) | 1 |
| Other wins | 2 (usage credits rename, /resume `bg` marks, `claude agents --json`, PowerShell default for cloud providers, plugin dependency rules, marketplace context cost, `worktree.bgIsolation`, GFM checkboxes, status line, `allowAllClaudeAiMcps`: plan / UI / admin, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W21-01 | Auto mode (Pro, Sonnet 4.6 too) replaces prompts with background safety checks: routine actions run, destructive or suspicious ones are blocked and surfaced | Auto mode on the Pro plan | DIFFERENT | harness/approvals.py:66-88 | NO | = LOG2E-W13-01 |
| LOG2E-W21-02 | `/usage` attributes plan usage to skills, subagents, plugins and single MCP servers | Other wins | PARTIAL | harness/prompts.py:150-157 (receipt per run, not per skill or subagent) | NO | = LOG2E-W16-03 |
| LOG2E-W21-03 | `/code-review` reports correctness bugs at a chosen effort level; `/simplify` is a separate cleanup-only review | Other wins | N/A | harness/subagents.py:27-34 (checker) | NO | Product commands |

## What's new, Week 22 (May 25-29, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w22.md | raw: inv/raw/LOG/whatsnew-2026-w22.txt (80 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.150 -> v2.1.157) | 0 |
| Claude Opus 4.8 (new model) | 1 |
| Dynamic workflows (research preview) | 2 |
| Security guidance plugin (plugin) | 1 |
| Fast mode on Opus 4.8 (research preview) | 0 (pricing: $10/$50 per MTok, 2x standard rate for about 2.5x speed) |
| Other wins | 7 (`!` background jobs in agents view, `claude plugin init`, `defaultEnabled`, Vim search, agents view on cloud providers, Chrome browser picker, `claude mcp list` pending state: UI / plugin admin, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W22-01 | Opus 4.8 defaults to high effort; use xhigh for harder tasks | Claude Opus 4.8 | DIFFERENT | harness/config.py:33-34, 120-125 | OWNER | = LOG-01-434 |
| LOG2E-W22-02 | A dynamic workflow is an orchestration script the agent writes and runs across many background subagents (managed with `/workflows`) | Dynamic workflows | PARTIAL | harness/subagents.py:112-125 (wide_research: one question over a list, up to 2x allowed items, 4 at a time) | NO | Owner subagent budget per effort (= LOG-01-044 DIFFERENT) |
| LOG2E-W22-03 | Use a workflow only when a task is too large for one conversation to coordinate: a codebase-wide audit, a large migration, a research question that needs cross-checking | Dynamic workflows | SAME | harness/subagents.py:129-133, 145-149 (descriptions: use subagents only for side tasks or several independent items; work directly otherwise) | NO | Same "only when needed" guidance |
| LOG2E-W22-04 | Security guidance: a fast pattern check on each edit, a model review at the end of each turn and a deeper agentic review on commit or push, with project rules in a file | Security guidance plugin | MISSING | - | NO | The harness writes documents, not deployed code; gates.py scans for injection / PII only |
| LOG2E-W22-05 | `/reload-skills` re-scans skill folders; a `SessionStart` hook can return `reloadSkills: true` so skills it installed are usable at once | Other wins | PARTIAL | harness/skills.py:69-90 (reload() exists, called at start-up) | NO | = LOG-01-404 |
| LOG2E-W22-06 | Skill frontmatter `disallowed-tools` removes tools from the model while the skill is active | Other wins | MISSING | harness/skills.py:23-35 | NO | = LOG-01-405 |
| LOG2E-W22-07 | A `MessageDisplay` hook can transform or hide assistant text as it is displayed | Other wins | N/A | - | NO | Display hook; no hook users |
| LOG2E-W22-08 | When the primary model is not found, the configured fallback model is used for the rest of the session instead of failing every request | Other wins | N/A | - | NO | = LOG-01-445 (one local model) |
| LOG2E-W22-09 | Streaming tool execution is always on: tool calls start while the response is still streaming | Other wins | MISSING | harness/orchestrator.py:540-606 (tools run after the whole reply is parsed) | NO | Latency only; parallel read-only groups exist (orchestrator.py:302-317) |

## What's new, Week 23 (June 1-5, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w23.md | raw: inv/raw/LOG/whatsnew-2026-w23.txt (70 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.158 -> v2.1.165) | 0 |
| Auto mode on Amazon Bedrock, Google Cloud's Agent Platform, and Microsoft Foundry (v2.1.158) | 0 (availability; same rule as LOG2E-W13-01) |
| Safer automatic edits (v2.1.160) | 2 |
| List installed plugins with /plugin list (v2.1.163) | 0 (plugin admin) |
| Version requirements for managed deployments (v2.1.163) | 1 |
| Other wins | 5 (workflow keyword `ultracode`, autocomplete fill, `--tools Grep`, /effort confirm, OTEL labels, Devin rename, /btw copy: UI / admin, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W23-01 | Writes to files that can run code always prompt, even in acceptEdits mode: shell startup files (`.zshenv`, `.bash_login`), git config under `~/.config/git/`, build-tool configs (`.npmrc`, `.bazelrc`, `.pre-commit-config.yaml`); only bypass mode skips the prompt | Safer automatic edits | MISSING | harness/tools/fs.py:294-313 (write / edit accept any /work path, /work/.git included); harness/sandbox.py:118-120 (/work bound read-write, .git inside it); harness/workspace.py:14-19, 35-37, 70-73 and harness/api.py:109, 155, 161, 407 (the HOST runs `git add -A` / `git commit` in that folder with no `core.hooksPath` override) | ADOPT | Stronger than LOG-01-323: a file the agent writes to /work/.git/hooks/pre-commit, or a `core.fsmonitor` line in /work/.git/config, would run on the host, outside bwrap, when the harness commits. Fix (Claude protected paths): refuse agent writes under /work/.git and run host git with `-c core.hooksPath=/dev/null -c core.fsmonitor=false`. Not reproduced (read-only audit) |
| LOG2E-W23-02 | The protected set is never auto-approved in any mode but bypassPermissions | Safer automatic edits | MISSING | harness/approvals.py:66-88 (only bash commands are classified; write / edit are never gated) | ADOPT | Merge with LOG2E-W23-01 |
| LOG2E-W23-03 | A client outside the organisation's required version range exits at startup and says how to update; the update commands still work | Version requirements for managed deployments | N/A | - | NO | Enterprise admin |
| LOG2E-W23-04 | Stop and SubagentStop hooks can return `hookSpecificOutput.additionalContext` to give feedback and keep the turn going (not an error) | Other wins | SAME (re-checked 2026-11-04: orchestrator.py:701-726 `_stop_hook`; tests/test_fix_c_hooks.py TestStopHook 8/8) | harness/orchestrator.py:701-726 | NO | = LOG-01-056 |
| LOG2E-W23-05 | `claude mcp list/get/add` never print secrets: env references are not expanded, credential headers and URL secrets are redacted | Other wins | N/A | - | NO | No MCP config; cf. harness/sandbox.py:116-118 for keeping secrets out of the sandbox |
| LOG2E-W23-06 | A failed Bash call in a parallel batch does not cancel the others | Other wins | SAME | harness/orchestrator.py:547-642 | NO | = LOG-01-107 |
| LOG2E-W23-07 | A file viewed with a single-file `grep` / `egrep` / `fgrep` counts as read for Edit | Other wins | MISSING | harness/tools/fs.py:58-68 | CHECK | = LOG-01-204 |

## What's new, Week 24 (June 8-12, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w24.md | raw: inv/raw/LOG/whatsnew-2026-w24.txt (55 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.166 -> v2.1.176) | 0 |
| Move a session with /cd (v2.1.169) | 2 |
| Subagents can spawn subagents (v2.1.172) | 1 |
| Troubleshoot with safe mode (v2.1.169) | 1 |
| Other wins | 6 (session-title language, `claude agents --json`, /plugin search, Bedrock region, `enforceAvailableModels`, `claude update` message, `footerLinksRegexes`: UI / admin, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W24-01 | Moving a session to another folder keeps the prompt cache: the new folder's instruction file is appended as a message instead of replacing the system prompt | Move a session with /cd | SAME | harness/prompts.py:1-6 (static SYSTEM; per-turn state as bracketed notes); harness/llm.py:50-65 | NO | = LOG-01-420 / LOG-03-003 pattern |
| LOG2E-W24-02 | The user is asked to trust a folder the agent has not worked in before | Move a session with /cd | N/A | - | NO | One /work folder per chat |
| LOG2E-W24-03 | Subagents may spawn subagents; chains capped at five levels (later 3) to stop runaway concurrent trees; the panel shows the tree with descendant counts | Subagents can spawn subagents | DIFFERENT | harness/subagents.py:53-55 (no grandchildren) | NO | = LOG-01-043 (owner: two levels for the 27B model) |
| LOG2E-W24-04 | Safe mode starts with every customisation off (instruction files, skills, plugins, hooks, MCP, custom commands and agents) while built-in tools and permissions stay; if a problem disappears, a customisation caused it | Troubleshoot with safe mode | PARTIAL | harness/config.py:197-215 (fixes-v1 flags default off), 133 and 300 (skills folder can be pointed elsewhere); no single switch for memory / hooks / skills | NO | Debug aid |
| LOG2E-W24-05 | `fallbackModel` holds up to three fallback models tried in order when the primary is overloaded or unavailable | Other wins | N/A | - | NO | = LOG-01-445 |
| LOG2E-W24-06 | `disableBundledSkills` hides bundled skills, workflows and built-in commands from the model | Other wins | SAME | harness/config.py:133, 300 (`ARCNAVE_SKILLS_DIR`); harness/skills.py:69-90 | NO | |
| LOG2E-W24-07 | Deny rules accept a glob in the tool-name position (`"*"` denies all tools); unknown tool names in deny rules warn at start-up | Other wins | PARTIAL | harness/orchestrator.py:99, 281-285 (tool_allowlist; unknown names are silently ignored) | NO | No deny-rule language (= LOG-01-061) |
| LOG2E-W24-08 | Messages relayed from other agents through SendMessage carry no user authority and auto mode blocks them | Other wins | SAME | harness/subagents.py:65 (same ApprovalGate); harness/prompts.py:44-45 | NO | = LOG-01-329 |
| LOG2E-W24-09 | Chrome browser tools load in one batched call instead of one per tool | Other wins | N/A | - | NO | = LOG-01-504 (no deferred tools) |

## What's new, Week 25 (June 15-19, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w25.md | raw: inv/raw/LOG/whatsnew-2026-w25.txt (60 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.178 -> v2.1.183) | 0 |
| Artifacts | 2 |
| Match by input parameter (v2.1.178) | 1 |
| Set any setting from the prompt (v2.1.181) | 0 (`/config key=value`, settings UI) |
| Other wins | 6 (`attribution.sessionUrl`, /config keys, `sandbox.allowAppleEvents`, presence file, caching fix on custom base URL: UI / platform, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W25-01 | An artifact is a live page published from the session that updates in place; ask for one when terminal text is the wrong medium (an annotated PR walkthrough, a dashboard from session data) | Artifacts | PARTIAL | harness/prompts.py:40-42 (pages are written to /work and tested with check_page); harness/workspace.py:105-141 (files listed to the UI) | NO | No hosted publishing (offline) |
| LOG2E-W25-02 | Publishing an artifact needs the user's approval of a publish prompt | Artifacts | SAME | harness/prompts.py:76-79 (publishing needs confirm_action) | NO | |
| LOG2E-W25-03 | Deny and ask rules can match tool input parameters (`Tool(param:value)`, `*` wildcard), e.g. `Agent(model:opus)` | Match by input parameter | N/A | harness/approvals.py:66-88 | NO | = LOG-01-061 |
| LOG2E-W25-04 | Auto mode blocks destructive git (`git reset --hard`, `git clean -fd`, `git stash drop`) unless the user asked to discard local work, and `terraform destroy` unless the user named that stack | Other wins | PARTIAL | harness/approvals.py:19 (`git reset --hard`, `git push` only) | ADOPT | = LOG-01-057 |
| LOG2E-W25-05 | A connection dropped mid-thinking is retried automatically instead of failing with "Connection closed while thinking" | Other wins | PARTIAL | harness/orchestrator.py:710-718; harness/config.py:31 | CHECK | = LOG-01-431 |
| LOG2E-W25-06 | With agent teams enabled, every session has one implicit team and teammates are spawned with the Agent tool's `name` | Other wins | N/A | harness/subagents.py:94-109 | NO | No agent teams |
| LOG2E-W25-07 | Skills in nested `.claude/skills` folders load when working on files there; a name clash shows as `<dir>:<name>` | Other wins | N/A | - | NO | = LOG-01-408 |
| LOG2E-W25-08 | Write and Edit must not leave zero-byte or truncated files (bug fixed on network drives and synced folders) | Other wins | SAME | harness/tools/fs.py:308-310 (local workspace disk, one write_bytes) | NO | Not atomic (no temp + rename); fine on local disk |
| LOG2E-W25-09 | Long paragraphs stream line by line | Other wins | N/A | - | NO | UI |

## What's new, Week 26 (June 22-26, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w26.md | raw: inv/raw/LOG/whatsnew-2026-w26.txt (42 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.185 -> v2.1.193) | 0 |
| Authenticate MCP servers from the CLI (v2.1.186) | 0 (MCP OAuth commands) |
| Shell mode responds to command output (v2.1.186) | 1 |
| Other wins | 6 (org model restrictions, OTEL response event, /install-github-app, CPU use, /review engine, `!` autocomplete: admin / UI / telemetry, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W26-01 | A command the user runs with `!` gets a response to its output once it lands in the transcript (`respondToBashCommands: false` keeps output-only) | Shell mode responds to command output | N/A | - | NO | No user shell mode in the chat UI |
| LOG2E-W26-02 | `/rewind` can resume a conversation from before `/clear` | Other wins | N/A | harness/orchestrator.py:190-211 | NO | No /clear; a new chat is a new session |
| LOG2E-W26-03 | `sandbox.credentials` stops sandboxed commands from reading credential files and secret env vars | Other wins | SAME | harness/sandbox.py:116-132 (`--clearenv`; only /work and read-only system dirs bound) | NO | = LOG-01-112 |
| LOG2E-W26-04 | `autoMode.classifyAllShell` sends every shell command through the classifier; denial reasons show in the transcript, the toast and `/permissions` | Other wins | PARTIAL | harness/approvals.py:66-88, 110 (approval_result event: approved yes/no, no reason); harness/orchestrator.py:588-592 | NO | = LOG-01-320 for the denial text the model gets |
| LOG2E-W26-05 | Background subagents raise permission prompts in the main session, naming the agent; Esc denies only that tool | Other wins | SAME | harness/subagents.py:65 | NO | = LOG-02-004 |
| LOG2E-W26-06 | A host the user allows in the sandbox network dialog is remembered for the rest of the session instead of re-prompting on every connection | Other wins | PARTIAL | harness/approvals.py:76-80 (with "network" in require_approval_for, every curl / wget asks again); config.ui.yaml:79 (UI drops "network": no prompts) | NO | Only matters for config.yaml-style runs with network prompts |

## What's new, Week 27 (June 29 - July 3, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w27.md | raw: inv/raw/LOG/whatsnew-2026-w27.txt (65 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.195 -> v2.1.201) | 0 |
| Claude Sonnet 5 (new model) | 1 |
| Claude in Chrome is generally available (v2.1.198) | 1 |
| Subagents run in the background by default (v2.1.198) | 3 |
| Claude Desktop on Linux (Desktop) | 0 (install) |
| /radio (CLI) | 0 (music stream) |
| Other wins | 8 (Artifacts GA, org default model, "Manual" rename: plan / admin / UI, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W27-01 | Sonnet 5: native 1M window, adaptive thinking on by default | Claude Sonnet 5 | DIFFERENT | harness/config.py:33-36, 120-125 | OWNER | = LOG-03-009 (owner thinking budgets) |
| LOG2E-W27-02 | Through the Chrome extension the agent opens tabs, clicks, fills forms, reads console logs and uses the user's login state, so it tests the app it builds without the user switching context | Claude in Chrome is generally available | PARTIAL | harness/tools/browser.py:1-9, 25-30 (check_page: headless Chromium, console errors, failed requests, screenshot; no clicking or forms, no login state) | NO | Enough for checking pages the agent makes |
| LOG2E-W27-03 | Subagents run in the background by default: the main agent keeps working and picks up results when they finish | Subagents run in the background by default | DIFFERENT | harness/subagents.py:73-76 (awaited inside the tool call) | CHECK | = LOG-01-045 |
| LOG2E-W27-04 | A subagent still runs in the foreground when its result is needed before the agent can continue | Subagents run in the background by default | SAME | harness/subagents.py:73-76 | NO | Always foreground today |
| LOG2E-W27-05 | Background subagents surface every permission prompt in the main session; the `background` frontmatter field pins the behaviour | Subagents run in the background by default | SAME | harness/subagents.py:65 | NO | = LOG-02-004 |
| LOG2E-W27-06 | Stacked skill invocations (`/skill-a /skill-b do X`) load all leading skills, up to 5 | Other wins | N/A | harness/tools/skill.py:39-49 (one skill per call, plus its declared dependencies) | NO | No user slash invocation |
| LOG2E-W27-07 | AskUserQuestion dialogs no longer auto-continue by default; an idle timeout is opt-in | Other wins | DIFFERENT | harness/approvals.py:59, 129-132 (600 s, then None); harness/tools/user.py:21, 117-118 (then "proceed with the most reasonable assumption") | CHECK | Owner choice needed: wait for the user (Claude default) or keep the 10-minute auto-continue |
| LOG2E-W27-08 | A bundled `/dataviz` skill gives chart and dashboard design guidance with a runnable colour-palette validator | Other wins | PARTIAL | D:\arcnave-harness\skills\chart\ (chart skill) | CHECK | Compare the chart skill with the dataviz guidance (palette check) |
| LOG2E-W27-09 | The built-in Explore agent inherits the main session's model instead of running on a small model | Other wins | SAME | harness/subagents.py:62 (same llm client) | NO | One model |
| LOG2E-W27-10 | Background agents that finish code work in a worktree commit, push and open a draft PR instead of stopping to ask | Other wins | N/A | - | NO | No worktrees or PRs |
| LOG2E-W27-11 | Hook matchers that are plain identifiers with hyphens match exactly, not as substrings; use a regex such as `mcp__brave-search__.*` for a family | Other wins | SAME | harness/hooks.py:374-381 (re.fullmatch) | NO | |
| LOG2E-W27-12 | Transient server rate-limit errors are retried with backoff instead of failing the turn | Other wins | PARTIAL | harness/llm.py:192-218; harness/config.py:31 (2 retries, 1 s / 2 s) | NO | = LOG-01-440 |
| LOG2E-W27-13 | Stream idle watchdog on for every provider: a stream with no events for 5 minutes is aborted and retried (`CLAUDE_ENABLE_STREAM_WATCHDOG=0` disables) | Other wins | PARTIAL | harness/llm.py:192 (600 s socket timeout, then error) | CHECK | = LOG-01-441 |

## What's new, Week 28 (July 6-10, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w28.md | raw: inv/raw/LOG/whatsnew-2026-w28.txt (38 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.202 -> v2.1.206) | 0 |
| In-app browser on Desktop | 2 |
| /doctor is a full setup checkup (v2.1.205) | 2 |
| Other wins | 4 (/cd suggestions, /commit-push-pr remote, gateway login, background-agent upgrades, agent view rows, updater memory, /code-review quality: UI / install, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W28-01 | A built-in browser lets the agent read, click and interact with external sites as with local previews | In-app browser on Desktop | PARTIAL | harness/tools/web.py (web_fetch, read only); harness/tools/browser.py:25-30 (check_page for /work pages) | NO | Owner: web_fetch plus the Web toggle only |
| LOG2E-W28-02 | The browser is sandboxed; the user chooses whether browsing sessions persist; safety classifiers review actions on external sites | In-app browser on Desktop | PARTIAL | harness/tools/browser.py:1-9 (Chromium outside the sandbox, allowlisted hosts; config.ui.yaml:23 allows any host) | NO | No actions on external sites |
| LOG2E-W28-03 | `/doctor` checks setup health, finds unused skills / MCP servers / plugins against their context cost, de-duplicates instruction files, proposes trimming instructions the agent could derive from the code, flags slow hooks | /doctor is a full setup checkup | N/A | - | NO | Product command; see LOG2E-W36-03 for skill context cost |
| LOG2E-W28-04 | `/doctor` reports its findings first and asks before changing anything | /doctor is a full setup checkup | SAME | harness/prompts.py:75-80 (changes outside /work need confirm_action) | NO | Same report-then-ask pattern |
| LOG2E-W28-05 | Auto mode blocks tampering with session transcript files | Other wins | SAME | harness/config.py:130-133 (trajectories under data/, outside /work) | NO | = LOG-02-005 |
| LOG2E-W28-06 | Auto mode asks before `rm -rf` on a variable it cannot resolve from context | Other wins | SAME | harness/approvals.py:19, 28 (every rm asks) | NO | Stricter |
| LOG2E-W28-07 | `EnterWorktree` asks before entering a worktree outside `.claude/worktrees/` | Other wins | N/A | - | NO | = LOG-01-245 |
| LOG2E-W28-08 | Background task notifications say explicitly that no human input occurred, so fabricated in-transcript approvals are not acted on | Other wins | SAME | harness/prompts.py:44-45 | NO | = LOG-01-417 |

## What's new, Week 29 (July 13-17, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w29.md | raw: inv/raw/LOG/whatsnew-2026-w29.txt (44 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.207 -> v2.1.212) | 0 |
| Artifacts call your MCP connectors (web) | 1 |
| Screen reader mode (CLI) | 0 (accessibility display) |
| Other wins | 5 (auto mode opt-in on cloud providers, `claude auto-mode reset`, corporate launcher, vim remaps, worktree "Always allow" rules, cloud default model: admin / UI, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W29-01 | A published artifact calls MCP connectors through the viewer's own connections, and the viewer approves access before the first call | Artifacts call your MCP connectors | N/A | - | NO | Offline harness, no connectors |
| LOG2E-W29-02 | `/fork` copies the conversation into a new background session; the in-session forked subagent became `/subtask` | Other wins | MISSING | harness/subagents.py:62-66 | NO | = LOG-01-048 |
| LOG2E-W29-03 | MCP tool calls longer than 2 minutes move to the background automatically (`CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS`) | Other wins | SAME | harness/tools/shell.py:150-162 | NO | = LOG-01-122 |
| LOG2E-W29-04 | `--forward-subagent-text` includes subagent text and thinking in stream-json output | Other wins | DIFFERENT | harness/subagents.py:66 (`stream_content=False`) | NO | The parent gets only the report (= LOG-01-512) |
| LOG2E-W29-05 | Session-wide caps stop runaway loops: WebSearch calls and subagent spawns each default to 200 per session | Other wins | DIFFERENT | harness/subagents.py:104-107 (0/2/4/8 per message by effort) | NO | = LOG-01-044 / LOG-01-237 |
| LOG2E-W29-06 | Collapsed tool lines show a live elapsed-time counter so long calls do not look stuck | Other wins | MISSING | harness/orchestrator.py:296, 618 | CHECK | = LOG-01-123 (UI) |

## What's new, Week 30 (July 20-24, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w30.md | raw: inv/raw/LOG/whatsnew-2026-w30.txt (59 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.214 -> v2.1.219) | 0 |
| Claude Opus 5 (new model) | 0 (model availability, 1M window, fast mode pricing) |
| iOS Simulator in Claude Code Desktop (Desktop) | 1 |
| Claude Security plugin (plugin) | 2 |
| Other wins | 9 (emoji shortcodes, fast mode on Opus 4.7: UI / pricing, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W30-01 | When the agent builds or checks an app in a simulator, the device screen streams beside the conversation so the user can watch the agent verify its change | iOS Simulator in Claude Code Desktop | N/A | - | NO | Desktop / Xcode only |
| LOG2E-W30-02 | The security scan splits work across agents: map the architecture, build a threat model, hunt, then review every finding independently before the report is written | Claude Security plugin | PARTIAL | harness/subagents.py:27-34 (read-only checker can review work) | NO | Pattern (independent review of each finding) |
| LOG2E-W30-03 | Findings become reviewed patches that the user applies; the scan itself does not change the code | Claude Security plugin | N/A | - | NO | Product |
| LOG2E-W30-04 | `/code-review` runs as a background subagent with its own context window, so review work stays out of the conversation | Other wins | PARTIAL | harness/subagents.py:62-66, 83-86 (fresh context, short report back; foreground) | NO | = LOG-01-045 for background |
| LOG2E-W30-05 | `/verify`, `/code-review` and `/deep-research` run only when the user invokes them; the agent no longer launches them on its own | Other wins | N/A | harness/subagents.py:129-133 (subagents are model-chosen but budgeted) | NO | = LOG-01-332 |
| LOG2E-W30-06 | Skills with `context: fork` run in the background by default; `background: false` waits for the result in the same turn | Other wins | MISSING | harness/tools/skill.py:27-50 | NO | = LOG-01-516 |
| LOG2E-W30-07 | Up to 20 subagents run concurrently by default (`CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS`) | Other wins | DIFFERENT | harness/subagents.py:118 (semaphore 4) | NO | = LOG-01-044 |
| LOG2E-W30-08 | `--max-budget-usd` also caps subagents: at the cap no new ones start and running background ones stop | Other wins | PARTIAL | harness/subagents.py:62-76 (sub-run tokens not added to the parent's 600K budget) | CHECK | = LOG-01-055 |
| LOG2E-W30-09 | `sandbox.filesystem.disabled` skips filesystem isolation but keeps network egress control | Other wins | N/A | harness/config.py:46 (backend bwrap / unshare / unsafe) | NO | |
| LOG2E-W30-10 | In auto mode, dangerous `rm`, background jobs and suspicious Windows paths are judged by the classifier instead of opening dialogs | Other wins | DIFFERENT | harness/approvals.py:19-31 | NO | = LOG-01-058 |
| LOG2E-W30-11 | Bash permission checks fail closed on more shell forms: fd redirects, Zsh subscripts in `[[ ]]`, risky `help` / `man` options, commands over 10,000 characters | Other wins | DIFFERENT | harness/approvals.py:19-31 | NO | = LOG-01-109 (bwrap is the boundary) |
| LOG2E-W30-12 | Long-running tool calls emit a periodic progress heartbeat instead of going silent | Other wins | MISSING | harness/orchestrator.py:296, 618 | CHECK | = LOG-01-123 |

## What's new, Week 32 (August 3-7, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w32.md | raw: inv/raw/LOG/whatsnew-2026-w32.txt (69 lines) | method: curl-md, read in full. (No Week 31 page exists: the index jumps from Week 30 to Week 32.)
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.220 -> v2.1.224) | 0 |
| Cross-session messaging (v2.1.224) | 2 |
| Self-hosted environments (v2.1.224) | 0 (cloud runners on own infrastructure, admin) |
| Auto mode becomes the default (CLI) | 1 |
| Other wins | 9 (VS Code Focus view, marketplace zip source, `/review` alias, plugin activation, Remote Control auto-connect only from user settings, Ultraplan removed: UI / plugin admin, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W32-01 | Sessions find each other (`ListAgents`) and message each other (`SendMessage`), when the user asks or on the agent's own initiative after a change that affects another session | Cross-session messaging | N/A | - | NO | One session per chat |
| LOG2E-W32-02 | A cross-session message is text the agent writes for the other session, never the conversation history or files | Cross-session messaging | N/A | harness/subagents.py:71-76 (a subagent gets only the task text, cf. the same principle) | NO | |
| LOG2E-W32-03 | Auto mode becomes the default permission mode for new sessions (an explicit user or organisation default is kept); classifier calls do not count toward usage limits | Auto mode becomes the default | DIFFERENT | harness/approvals.py:59-60 (interactive default; auto_allow only with ARCNAVE_AUTO_APPROVE=1) | NO | = LOG-01-058 |
| LOG2E-W32-04 | Sandbox credential files can be masked (`mode: "mask"`): commands read a sentinel copy and the egress proxy substitutes the real value, with `extract`, JWT `decode` and AWS SigV4 re-signing options | Other wins | N/A | harness/sandbox.py:116-132 (no credentials are bound into the sandbox at all) | NO | Stricter: nothing to mask |
| LOG2E-W32-05 | Background sessions that changed code commit and push before finishing, open a draft PR only when the task calls for one, and follow the git instructions in the instruction file | Other wins | N/A | - | NO | No git remote work |
| LOG2E-W32-06 | The 200-subagent-per-session cap is removed; concurrency and depth limits still apply | Other wins | DIFFERENT | harness/subagents.py:104-118 | NO | = LOG-01-044 |
| LOG2E-W32-07 | Worktree isolation blocks file edits, Bash commands and git redirects that reach the main checkout, in subagents too | Other wins | N/A | harness/subagents.py:61 (shared /work by design) | NO | = LOG-01-060 |
| LOG2E-W32-08 | A Bash command can no longer hide part of itself from the permission check, and tab or invisible-Unicode padding can no longer hide part of a command in the approval dialog | Other wins | PARTIAL | harness/approvals.py:68-88 (regex runs on the whole command); but harness/approvals.py:72, 80, 83, 85, 87 show only `cmd[:120]` and harness/orchestrator.py:584 sends the arguments cut to 500 chars, so the end of a long command never reaches the user; invisible characters are not flagged | ADOPT | Show the whole command (or "N more characters" plus the matched part) and mark zero-width / bidi characters in the approval text |
| LOG2E-W32-09 | PreToolUse auto-allow hooks cannot bypass tool restrictions in internal side tasks (summaries, compaction) | Other wins | SAME | harness/context.py:367-369 (summariser call has no tools) | NO | |

## What's new, Week 33 (August 10-14, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w33.md | raw: inv/raw/LOG/whatsnew-2026-w33.txt (57 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.225 -> v2.1.233) | 0 |
| Auto-continue after a usage limit on Desktop | 1 |
| Fork mode on by default (v2.1.232) | 2 |
| GitLab merge requests and marketplaces (v2.1.232) | 1 |
| Other wins | 5 (@-mention sessions, unique session names, marketplace `command` sources, /plugin refresh, marketplace key aliases, VS Code groups: UI / plugin admin, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W33-01 | After a session usage limit the Desktop app can retry the interrupted turn once the limit resets | Auto-continue after a usage limit on Desktop | N/A | - | NO | Plan limits |
| LOG2E-W33-02 | Fork mode on by default: the `fork` subagent type inherits the full conversation and prompt cache, so side tasks need no re-explaining | Fork mode on by default | MISSING | harness/subagents.py:62-66 | CHECK | = LOG-01-048 |
| LOG2E-W33-03 | In interactive sessions the subagents the agent spawns run in the background by default (not those an agent-team teammate spawns) | Fork mode on by default | DIFFERENT | harness/subagents.py:73-76 | CHECK | = LOG-01-045 |
| LOG2E-W33-04 | GitLab token families (`glpat-`, `glrt-`) are redacted and the `glab` config store is protected like `gh` | GitLab merge requests and marketplaces | PARTIAL | harness/gates.py:26, 65-72 (generic `token=` / `api_key:` pattern redaction; no token-prefix families) | NO | No git hosting tokens in the harness |
| LOG2E-W33-05 | `CLAUDE_CODE_TOOL_MEMORY_LIMIT` (e.g. `4G`) caps the memory Bash commands may use on Linux / WSL | Other wins | SAME | harness/config.py:50; harness/sandbox.py:149-163 (RLIMIT_AS 4096 MB) | NO | = LOG-01-105 |
| LOG2E-W33-06 | Task-tracking tools (TaskCreate, TaskUpdate, TodoWrite) are not offered on Opus 4.8, Sonnet 5, Fable 5, Mythos 5 and later (`CLAUDE_CODE_ENABLE_TODO_TOOLS=1` re-enables) | Other wins | SAME | harness/tools/todo.py:1-5 (kept for the open model) | NO | = LOG-01-415 |
| LOG2E-W33-07 | On newer models Write may overwrite an existing file without a read in the session (as Edit); older models still need the read | Other wins | SAME | harness/tools/fs.py:300-306 | NO | = LOG-01-205 (older-model rule kept) |
| LOG2E-W33-08 | At a gateway spend limit the user is shown the limit period, the reset time and the operator's message | Other wins | N/A | - | NO | Billing |

## What's new, Week 34 (August 17-21, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w34.md | raw: inv/raw/LOG/whatsnew-2026-w34.txt (69 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.234 -> v2.1.239) | 0 |
| /design (research preview) | 1 |
| Concise output style (v2.1.237) | 3 |
| Start a session on your machine from your phone (mobile) | 0 (Remote Control device cards) |
| Other wins | 3 (spellcheck, MR badge, effort from phone, markdown in user prompts, `ANTHROPIC_DEFAULT_MODEL`, `notify_when_idle`, `keybindingFlavor`, Windows messaging, self-hosted runner flags: UI / admin, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W34-01 | `/design` drafts several editable options (artboards); the user picks one, then the agent implements it | /design | N/A | - | NO | Product skill on artifacts |
| LOG2E-W34-02 | Concise style: lead with the result, skip preamble and narration, while doing the work as thoroughly as the default style | Concise output style | SAME | harness/prompts.py:82-90 (result first; no narration of self-checks) | NO | = LOG-01-421 |
| LOG2E-W34-03 | When the user asks for an explanation or more detail, the agent answers in full even in Concise style | Concise output style | SAME | harness/prompts.py:84 (step-by-step explanation is the default) | NO | |
| LOG2E-W34-04 | Error reports, security warnings and confirmations for destructive actions always keep their complete content, whatever the output style | Concise output style | PARTIAL | harness/prompts.py:87 ("say plainly what is not done"); the approval text itself is cut (see LOG2E-W32-08) | ADOPT | Merge with LOG2E-W32-08: the destructive-action confirmation must show the whole action |
| LOG2E-W34-05 | The session continues automatically when a usage limit resets (can be turned off) | Other wins | N/A | - | NO | Plan limits |
| LOG2E-W34-06 | Permission rule changes made while the agent works apply to the rest of the current turn | Other wins | N/A | harness/approvals.py:66-67 (reads settings on each call) | NO | No live rule editing in the UI |
| LOG2E-W34-07 | While background tasks keep a `/goal` waiting, the agent checks in after 30 minutes instead of waiting forever, then at longer intervals while idle (`CLAUDE_CODE_GOAL_CHECKIN_MINUTES=0` opts out) | Other wins | N/A | harness/orchestrator.py:249-250, 407-412 (jobs are killed at run end; nothing waits across turns) | NO | No goals |

## What's new, Week 35 (August 24-28, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w35.md | raw: inv/raw/LOG/whatsnew-2026-w35.txt (65 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.240 -> v2.1.250) | 0 |
| Resume terminal sessions in the Desktop app (Desktop) | 0 (session picker) |
| Claude-drafted feedback (CLI) | 2 |
| Restricted mode (v2.1.248) | 3 |
| Other wins | 3 (`modelPicker`, `promptCacheTtl`, /usage Loops, `modelPricing`, Console login, Auto mode tab, "Yes, and switch to auto mode", /cd settings, 3P messaging, installer size: UI / billing / admin, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W35-01 | When a tool keeps failing, the agent cannot help with a request, or the user points out a mistake, the agent drafts a feedback report (`SendFeedback`) | Claude-drafted feedback | MISSING | - | NO | Product feedback channel; the owner rates runs in eval/ratings |
| LOG2E-W35-02 | Nothing in a drafted report leaves the machine until the user reviews and sends it | Claude-drafted feedback | N/A | - | NO | Offline harness |
| LOG2E-W35-03 | Restricted mode (for evaluation harnesses on shared machines) removes the built-in tools that run commands or code and WebFetch, confines file tools to the working folders, loads only managed settings and `--settings`, and refuses bypass mode | Restricted mode | SAME | harness/orchestrator.py:99, 281-285 (tool_allowlist); harness/sandbox.py:118-120 (only /work writable) | NO | = LOG-01-117 |
| LOG2E-W35-04 | `--tools` is an allowlist; its `default` preset does not bring back tools that restricted mode removed | Restricted mode | SAME | harness/orchestrator.py:281-285 | NO | |
| LOG2E-W35-05 | In restricted mode the user must list a removed tool explicitly in `--tools` to get it back | Restricted mode | SAME | harness/orchestrator.py:281-285 | NO | |
| LOG2E-W35-06 | In non-interactive runs (`-p`, Agent SDK, cloud) a response cut mid-stream by a server error, dropped connection or stall is continued when the partial reply holds text and no tool call | Other wins | MISSING | harness/orchestrator.py:710-718 (stream error ends the call unless it is a context overflow); harness/orchestrator.py:241-248 | CHECK | = LOG-01-442; the condition "text and no tool call" makes it safe to continue |
| LOG2E-W35-07 | A subagent stopped at `maxTurns` returns its output marked partial, with a hint to continue it with SendMessage | Other wins | SAME | harness/subagents.py:87-91 | NO | = LOG-01-046 |

## What's new, Week 36 (August 31 - September 4, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w36.md | raw: inv/raw/LOG/whatsnew-2026-w36.txt (72 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.251 -> v2.1.261) | 0 |
| Claude Fable 5.1 (new model) | 0 (model availability, 1M window, alias) |
| Computer use runs in the background on Desktop | 1 |
| Live diff panel in fullscreen rendering (v2.1.260) | 1 |
| Find unused skills with /skill-doctor | 2 |
| Other wins | 7 (`managedMcpServers`, per-model effort save, readline shortcuts, Enterprise default model, VS Code picker / output styles: admin / UI, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W36-01 | Background computer use acts only in apps the user approved | Computer use runs in the background on Desktop | N/A | - | NO | No desktop control |
| LOG2E-W36-02 | The diff panel lists changed files with added / removed line counts and refreshes after every edit or shell command | Live diff panel in fullscreen rendering | PARTIAL | harness/workspace.py:41-42 (diff_stat), 105-141 (files listed per message) | NO | UI |
| LOG2E-W36-03 | Every skill in the listing costs context on every turn whether or not it is used; measure each skill's context cost and use, and turn off unused ones | Find unused skills with /skill-doctor | MISSING | harness/prompts.py:160-166 (all skill descriptions on every turn, no size or use report) | ADOPT | With LOG-01-025 (cap per description + total budget) |
| LOG2E-W36-04 | In `-p` mode the skill report prints as text | Find unused skills with /skill-doctor | N/A | - | NO | |
| LOG2E-W36-05 | `PreModelSwitch` can block a requested model switch; `PostModelSwitch` can add context after it | Other wins | MISSING | harness/hooks.py:356-361 | NO | = LOG-01-310 |
| LOG2E-W36-06 | `/cost` shows the share of input served from the prompt cache, the misses, whether the cache is warm and a likely cause of the last miss | Other wins | PARTIAL | harness/hooks.py:336-343 (cached prompt tokens counted at 0.1 for the budget); harness/prompts.py:150-157 (receipt has no cache line) | NO | |
| LOG2E-W36-07 | The auto-mode classifier blocks by default requests for credentials from the cloud instance-metadata endpoint and connections to sibling containers the agent did not start | Other wins | MISSING | config.ui.yaml:18 (sandbox `network: true`), 79 (no network approvals); harness/sandbox.py:118-122 (`--unshare-net` only when network is off); no rule for 169.254.169.254 / metadata.google.internal in harness/*.py | ADOPT | The UI harness runs on a cloud VM: a sandboxed `curl` can reach the metadata server and its service-account token. web_fetch already refuses private hosts (LOG-01-233); bash does not. Fix (Claude default block list): deny metadata hosts in the sandbox network path. Not reproduced (read-only audit) |
| LOG2E-W36-08 | In auto mode the user is asked before the agent first reads a file outside the working folders, with an option to block such reads | Other wins | SAME | harness/sandbox.py:260-274 (file tools reach only /work and /spill; anything else is refused) | NO | Stricter |
| LOG2E-W36-09 | `bashOutputMaxChars` / `taskOutputMaxChars` can be raised up to 128,000 characters inline | Other wins | SAME | harness/config.py:93 (tool_output_max_tokens) | NO | = LOG-01-418 |
| LOG2E-W36-10 | `defaultMode: "bypassPermissions"` in a project's checked-in settings is ignored (Manual mode); only user or managed settings or the flag can set it | Other wins | N/A | harness/approvals.py:59-60 (auto_allow only from the environment) | NO | A repository cannot raise its own permissions |

## What's new, Week 37 (September 7-11, 2026)
URL: https://code.claude.com/docs/en/whats-new/2026-w37.md | raw: inv/raw/LOG/whatsnew-2026-w37.txt (42 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Page title and summary (v2.1.263 -> v2.1.269) | 0 |
| Test plugins with claude plugin eval (v2.1.269) | 2 |
| Pop Desktop panes out into their own windows (Desktop) | 0 (window layout) |
| Other wins | 4 (`--plugin-dir` folders, plugin `--json`, mid-prompt command list, VS Code agent map and settings, artifact tab icon, taking back a queued message: UI / plugin admin, no rule) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG2E-W37-01 | A plugin eval runs every case with the plugin and again without it, so the score shows what the plugin adds | Test plugins with claude plugin eval | PARTIAL | D:\arcnave-harness\bench\, eval\ (benchmark runs; no with/without-skill baseline per skill) | CHECK | Proven method for skill changes: score each skill against a no-skill run |
| LOG2E-W37-02 | `eval init` asks what a good result looks like, proposes cases and checks, tries the suite once and writes the files; every run and every model-judged check is a real model call | Test plugins with claude plugin eval | N/A | - | NO | Tooling |
| LOG2E-W37-03 | `maxEffortLevel` caps effort on every provider; a higher request runs at the cap | Other wins | DIFFERENT | harness/config.py:120-125 | OWNER | Owner budgets 6K/12K/24K |
| LOG2E-W37-04 | A WebFetch page not downloaded within five minutes fails with a deadline error instead of hanging (`CLAUDE_CODE_WEBFETCH_DEADLINE_MS`) | Other wins | SAME | harness/config.py:227 (fetch_timeout_s 300) | NO | |
| LOG2E-W37-05 | When the classifier blocks an action, the reason the agent receives usually names the rule that matched (e.g. `[Data Exfiltration]`) | Other wins | PARTIAL | harness/orchestrator.py:581-589 (the category `why` is known, but the model gets only "[denied by user] do not perform this action") | ADOPT | One string: add the category; with LOG-01-320 |

## What's new index
URL: https://code.claude.com/docs/en/whats-new/index.md | raw: inv/raw/LOG/whatsnew-index.txt (249 lines) | method: curl-md, read in full
### Section ledger
| Section heading | rules |
|---|---|
| Intro (weekly digest; changelog for every fix) | 0 |
| Week 37 ... Week 13 summaries (24 entries, no Week 31) | 0 new: each entry repeats its weekly page (rules under LOG2E-Wnn). Index-only fact: Week 24 summary says background chains were capped at five levels (same as LOG2E-W24-03) |

## Grouped view of this file's rows (weekly pages)
- Permissions and safety: W13-01, W21-01, W30-10, W30-11, W32-03 (classifier vs rule gate, DIFFERENT); W23-01/02 (files that can run code, MISSING, ADOPT); W32-08 + W34-04 (whole command in the approval, PARTIAL, ADOPT); W36-07 (metadata endpoint, MISSING, ADOPT); W37-05 (denial names the rule, PARTIAL, ADOPT); W25-04 (destructive git, = LOG-01-057); W27-07 (ask_user auto-continue, DIFFERENT, CHECK).
- Subagents: W17-03, W29-02, W33-02 (fork, = LOG-01-048); W27-03, W33-03 (background, = LOG-01-045); W20-10 (kind matching, = LOG-02-003); W30-08 (budget, = LOG-01-055); W24-03, W29-05, W30-07, W32-06 (caps, owner DIFFERENT).
- Context, output, streaming: W35-06 (continue a cut reply, = LOG-01-442); W25-05, W27-13 (stream retry / watchdog); W36-03 (skill listing cost); W22-09 (streaming tool execution); W29-06, W30-12 (heartbeat).
- Hooks: W13-06/07, W14-04/05/08, W15-07, W16-10, W18-04, W19-03, W20-04/07, W23-04, W36-05 (mostly = LOG-01-310 / 311 / 312 / 305 / 056).
- Model and effort: W15-04, W16-01, W17-04, W22-01, W27-01, W37-03 (all OWNER).
- Skills and evals: W22-05/06, W27-08 (chart vs dataviz), W30-06, W37-01 (with/without-skill eval).

## Top gaps (ADOPT and the main CHECK items from this round, most important first)
1. LOG2E-W23-01 / W23-02: the host runs `git add` / `git commit` in /work, and the agent can write /work/.git/hooks and /work/.git/config, so a hook it writes would run on the host outside bwrap. Refuse writes under /work/.git and run host git with `-c core.hooksPath=/dev/null -c core.fsmonitor=false` (Claude protected paths; extends LOG-01-323).
2. LOG2E-W36-07: with the UI's full sandbox network, bash can reach the cloud metadata endpoint; block metadata hosts (Claude auto-mode default block list).
3. LOG2E-W32-08 / W34-04: approval prompts show `cmd[:120]` and 500 characters of arguments; show the whole action and mark invisible characters.
4. LOG2E-W37-05: denial text to the model should name the matched category (with LOG-01-320).
5. LOG2E-W36-03: measure and cap skill-listing context (with LOG-01-025).
6. LOG2E-W20-10: normalise subagent `kind` and error on an unknown one (= LOG-02-003).
7. LOG2E-W25-04: add the other destructive git patterns (= LOG-01-057).
8. LOG2E-W23-04: Stop hook additionalContext (= LOG-01-056). (Done: re-checked 2026-11-04, now SAME.)
9. LOG2E-W14-08: cap hook output (= LOG-01-305).
10. CHECK: LOG2E-W27-07 (ask_user auto-continues after 600 s; Claude no longer does by default, owner to decide), LOG2E-W35-06 (continue a stream cut after text with no tool call, = LOG-01-442), LOG2E-W20-02 (goal-style completion check), LOG2E-W37-01 (with/without-skill evals), LOG2E-W27-08 (chart skill vs dataviz palette check).

## Linked sources not assigned
- https://code.claude.com/docs/en/goal.md, .../workflows.md, .../security-guidance.md, .../claude-security.md, .../artifacts.md, .../cross-session-messaging.md, .../plugin-evals.md, .../agent-view.md, .../auto-mode-config.md, .../debug-your-config.md, .../errors.md, .../accessibility.md, .../corporate-launcher.md, .../self-hosted-environments-quickstart.md, .../desktop-ios-simulator.md, .../code-review-local, .../ultrareview.md, .../ultraplan, .../routines.md, .../fast-mode.md (linked from the weekly pages).
- Pages already in other clusters: permission-modes, permissions, hooks, sub-agents, skills, tools-reference, sandboxing, settings-reference, model-config, output-styles, prompt-caching, mcp, worktrees.

## Doubts
- Platform release notes (848 lines) were NOT re-read in this round: skipped by owner order (coordinator message, 2026-10-29). Round 1's LOSSY coverage of them (123 of 346 bullets) stands; LOG-03-* rows are unchanged.
- The two new security gaps (W23-01, W36-07) come from reading the code, not from a run; a test in a scratch workspace would confirm them before the fix.
- w13-w30 pages were read in full in this round too, before the owner's order narrowed the scope to w32-w37.
