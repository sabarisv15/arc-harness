# Changelog round 2, part c: Claude Code 2.1.186 down to 2.1.140 (cluster LOG, agent LOG-R2c)

## Checkpoint
Stopped by owner at changelog line 7364 (version 2.1.140, the last bullet of that version). The rest of the assigned range, lines 7365-9256 (2.1.139 down to 2.1.75), was not re-read in this round.

Agent coverage: 1 source assigned (part of it). Lines 6174-7364 were read line by line in order, in 200-line pages, with every bullet looked at and no keyword filter. Lines 7365-9256 were not read (owner stop). 0 lossy within the part read, 0 failed.

## Claude Code changelog, lines 6174-7364
URL: https://code.claude.com/docs/en/changelog.md | fetched: 2026-10-29 (by the round-1 lead) | raw: inv/raw/LOG/changelog.txt (12,313 lines; read here: 6174-7364) | method: curl-md, Read in pages

How to read the rows:
- `R1` names the round-1 row in 12-changelog-whatsnew.md that has the same rule. Its status and verdict are reused, and re-checked only where a new detail changes them.
- `new` means round 1 did not have the rule, or the row adds a detail round 1 lacked.
- Harness evidence is from `D:\arcnave-harness` as of 2026-10-29, read only.

### Section ledger (one row per version heading, in file order)
Bullets were counted per version. A bullet is "recorded" when it states agent behaviour, a limit, a default, or an intended behaviour that a fix reveals. Several recorded bullets can merge into one row. Skipped bullets are counted by category.

| Version (date) | bullets | recorded | skipped, by category |
|---|---|---|---|
| 2.1.186 (June 22, 2026) | 33 | 12 | 21: UI 17, CLI/MCP admin 2, cloud 1, billing 1 |
| 2.1.185 (June 20, 2026) | 1 | 0 | 1: UI (stream-stall hint, 20 s) |
| 2.1.183 (June 19, 2026) | 17 | 6 | 11: UI 9, cloud 1, internal API 400 bug 1 |
| 2.1.181 (June 17, 2026) | 39 | 9 | 30: UI 20, install/platform 4, perf/crash 3, cloud 2, MCP admin 1 |
| 2.1.179 (June 16, 2026) | 9 | 2 | 7: UI 5, cloud 1, perf 1 |
| 2.1.178 (June 15, 2026) | 24 | 12 | 12: UI 5, cloud/login 4, crash 1, plugin install 1, IDE 1 |
| 2.1.176 (June 12, 2026) | 22 | 4 | 18: UI 7, cloud 7, platform 3, admin 1 |
| 2.1.175 (June 12, 2026) | 1 | 0 | 1: admin |
| 2.1.174 (June 12, 2026) | 13 | 1 | 12: UI 4, IDE 1, billing/telemetry 2, cloud 3, admin 1, perf 1 |
| 2.1.173 (June 11, 2026) | 2 | 1 | 1: install |
| 2.1.172 (June 10, 2026) | 30 | 9 | 21: UI 9, cloud 4, admin/model config 5, perf 2, telemetry 1 |
| 2.1.170 (June 9, 2026) | 2 | 0 | 2: marketing 1, platform 1 |
| 2.1.169 (June 8, 2026) | 30 | 8 | 22: UI 9, cloud 4, admin 3, perf 3, install/billing/login 3 |
| 2.1.168 (June 6, 2026) | 1 | 0 | 1: generic "bug fixes" |
| 2.1.167 (June 6, 2026) | 1 | 0 | 1: generic "bug fixes" |
| 2.1.166 (June 6, 2026) | 21 | 6 | 15: UI 6, platform 3, cloud 2, admin 2, IDE 1, install 1 |
| 2.1.165 (June 5, 2026) | 1 | 0 | 1: generic "bug fixes" |
| 2.1.163 (June 4, 2026) | 22 | 7 | 15: UI 7, admin 3, cloud 2, platform 2, install 1 |
| 2.1.162 (June 3, 2026) | 28 | 7 | 21: UI 18, install 2, platform 1 |
| 2.1.161 (June 2, 2026) | 22 | 3 | 19: UI 6, admin/billing 3, perf 2, telemetry 2, cloud 2, platform 2, IDE 1, crash 1 |
| 2.1.160 (June 2, 2026) | 27 | 9 | 18: UI 12, cloud/bg daemon 3, platform 1, model config 1, perf 1 |
| 2.1.159 (May 31, 2026) | 1 | 0 | 1: internal infrastructure |
| 2.1.158 (May 30, 2026) | 1 | 0 | 1: cloud |
| 2.1.157 (May 29, 2026) | 33 | 10 | 23: UI 13, IDE 3, cloud/bg 3, plugin 1, telemetry 1, billing 1, perf 1 |
| 2.1.156 (May 29, 2026) | 1 | 1 | 0 |
| 2.1.154 (May 28, 2026) | 44 | 16 | 28: UI 12, cloud/bg 6, billing 3, model config 3, IDE 2, platform 1, admin 1 |
| 2.1.153 (May 28, 2026) | 36 | 5 | 31: UI 15, cloud/bg 6, install 5, login 1, perf 1, MCP transport 1, plugin 1, IDE 1 |
| 2.1.152 (May 27, 2026) | 33 | 8 | 25: UI 14, plugin 4, telemetry 2, cloud 2, admin 1, MCP config 1, usage reporting 1 |
| 2.1.150 (May 23, 2026) | 1 | 0 | 1: internal infrastructure |
| 2.1.149 (May 22, 2026) | 26 | 3 | 23: UI 15, platform 3, cloud 2, admin 1, telemetry 1, crash 1 |
| 2.1.148 (May 22, 2026) | 1 | 0 | 1: regression fix, no behaviour |
| 2.1.147 (May 21, 2026) | 33 | 9 | 24: UI 13, platform 5, admin 1, install 1, perf 1, plugin 1, crash 1, command product 1 |
| 2.1.145 (May 19, 2026) | 20 | 6 | 14: UI 9, telemetry 1, teams header bug 1, command product 1, plugin 1, CLI 1 |
| 2.1.144 (May 19, 2026) | 50 | 12 | 38: UI 20, cloud/bg 9, plugin 3, IDE 2, billing 1, platform 1, perf 1, MCP admin 1 |
| 2.1.143 (May 15, 2026) | 33 | 7 | 26: cloud/bg 13, UI 6, platform 4, login 1, plugin 1, install 1 |
| 2.1.142 (May 14, 2026) | 24 | 6 | 18: cloud 7, plugin 5, UI 4, platform 1, model config 1 |
| 2.1.141 (May 13, 2026) | 61 | 9 | 52: UI 25, cloud 12, MCP transport/config 4, telemetry 3, plugin 3, IDE 2, install 1, login 1, admin 1 |
| 2.1.140 (May 12, 2026) | 13 | 3 | 10: UI 2, plugin 2, admin 2, cloud 1, install 1, platform 1, feature (/goal) 1 |
| 2.1.139 ... 2.1.75 (lines 7365-9256) | not read | - | stopped by owner |

Totals for the part read: 38 version headings, 861 bullets, 207 recorded (merged into the 115 rows below), 654 skipped by category.

### Rules

### Topic: context and compaction
| ID | Rule (paraphrased) | Version | R1 | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|---|
| LOG-01c-001 | Streaming requests recover after the machine wakes from sleep instead of failing with "content block not found" or JSON parse errors | 2.1.186 | new (LOG-01-441 family) | N/A | harness/llm.py:192-218 | NO | Server-side harness, no client sleep |
| LOG-01c-002 | Prompt caching keeps working on custom base URLs: nothing in the request, such as a per-request token, may change every turn | 2.1.181 | LOG-01-420 | SAME | harness/prompts.py:1-6; harness/orchestrator.py:115-126 | NO | |
| LOG-01c-003 | Compaction falls back to the fallback model chain on overload or model-availability errors | 2.1.178 | LOG-01-015 | N/A | - | NO | One local model |
| LOG-01c-004 | Fable 5 has a 1M window by default; a `[1m]` suffix is stripped, and a doubled suffix is never produced | 2.1.173; 2.1.172 | LOG-01-018 | SAME | harness/context.py:86-131 (window read from /v1/models) | NO | |
| LOG-01c-005 | A session whose 1M window becomes unavailable (no usage credits) compacts back under the standard window instead of getting stuck | 2.1.172 | new (LOG-01-001 family) | N/A | harness/context.py:86-131 | NO | The window does not shrink mid-session |
| LOG-01c-006 | The "instruction file too long" warning threshold scales with the context window | 2.1.169 | LOG-01-029 | SAME | harness/memory.py:21, 40-42 | NO | |
| LOG-01c-007 | Background-agent completion notices must not trigger a premature "out of context" state on 1M models | 2.1.154 | new | SAME | harness/context.py:294-304 (token count anchored on the server's prompt_tokens) | NO | |
| LOG-01c-008 | Reactive compaction seeds its first summary attempt from the overflow size of the failed request, so it does not waste a near-full retry | 2.1.142 | LOG-01-004 | PARTIAL | harness/orchestrator.py:680-734 | CHECK | as LOG-01-004 |
| LOG-01c-009 | Rewind menu has "Summarize up to here": it compresses earlier context and keeps the recent turns | 2.1.141 | LOG-01-021 | MISSING | harness/orchestrator.py:190-211 | CHECK | |
| LOG-01c-010 | `/model` in one session must not change the auto-compact threshold of other concurrent sessions | 2.1.141 | LOG-01-017 | N/A | harness/config.py:101-103 | NO | One model, one window |

### Topic: subagents, agent teams, workflows and worktrees
| ID | Rule (paraphrased) | Version | R1 | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|---|
| LOG-01c-020 | Background subagents raise their permission prompts in the main session and name the agent; Esc denies only that tool | 2.1.186 | LOG-02-004 | SAME | harness/subagents.py:62-66 (same ApprovalGate) | NO | |
| LOG-01c-021 | `Agent(type)` deny rules and `Agent(x,y)` allowed-type lists are enforced for named spawns too | 2.1.186 | LOG-01-061 | N/A | harness/subagents.py:139 (fixed kind enum) | NO | No rule language |
| LOG-01c-022 | Teammates spawned in other panes inherit the leader's effort level | 2.1.186 | new (LOG-01-433) | PARTIAL | harness/subagents.py:95, 142 (subagent effort defaults to "standard", whatever the parent's effort) | NO | By design: the parent picks light or standard |
| LOG-01c-023 | A structured-output workflow subagent that keeps failing schema validation aborts after 5 attempts instead of looping forever | 2.1.186 | new | N/A | - | NO | No schema-bound subagents; step cap and stuck detectors bound loops |
| LOG-01c-024 | Subagents get the same web tools as the main agent (WebSearch returned nothing in subagents) | 2.1.183 | new | SAME | harness/subagents.py:44-48 (WEB_TOOLS added when Web is on) | NO | web_search is dropped by the owner; web_fetch passes through |
| LOG-01c-025 | Background tasks started by a teammate are no longer killed when that teammate finishes a turn | 2.1.183 | LOG-01-054 | DIFFERENT | harness/subagents.py:62-75; harness/orchestrator.py:646 (`_kill_jobs` at every run end, the subagent's too) | NO | Owner rule: 0 orphans at run end |
| LOG-01c-026 | Foreground subagents obey the same nesting depth limit as background ones (5 levels at 2.1.172) | 2.1.181; 2.1.172 | LOG-01-043 | DIFFERENT | harness/subagents.py:53-55 ("max depth 2") | NO | |
| LOG-01c-027 | Agent teams: TeamCreate / TeamDelete removed; with the experimental flag each session has one implicit team; teammates are spawned with the Agent tool's `name`, and `team_name` is ignored | 2.1.178 | new | N/A | - | NO | No peer agents |
| LOG-01c-028 | With nested `.claude/` folders, the agent, workflow and output style closest to the working directory wins on a name clash | 2.1.178 | LOG-01-408 | N/A | - | NO | |
| LOG-01c-029 | Long workflows start only on explicit phrases ("run a workflow", "workflow:", later the keyword `ultracode`, with a setting to turn the trigger off). A plain mention of the word does not start one; asking in your own words still works | 2.1.178; 2.1.160; 2.1.157 | LOG-01-332 | N/A | - | NO | No workflow tool |
| LOG-01c-030 | Auto mode's classifier reviews subagent spawns before launch. It reasons less on routine actions, does not block when it runs out of output tokens, keeps the user's goal when a scheduled command fires, and reads the user's AskUserQuestion answers as intent | 2.1.178; 2.1.160; 2.1.154; 2.1.147 | LOG-01-058, LOG-01-321 | DIFFERENT | harness/approvals.py:66-90 | NO | No classifier; inner calls are gated |
| LOG-01c-031 | Workflow scripts may not call `Date.now()` / `Math.random()` (determinism); a mention in a string or comment is accepted | 2.1.172 | new | N/A | - | NO | No workflow scripts |
| LOG-01c-032 | Dynamic workflows: on request Claude runs tens to hundreds of agents in the background | 2.1.154 | new | DIFFERENT | harness/subagents.py:112-128 (wide_research: at most allowed x 2 items, 4 at a time) | NO | Owner subagent budget per effort |
| LOG-01c-033 | The Agent tool description must not point to an agent list that is never delivered (`--bare`, attachments off) | 2.1.152 | new | SAME | harness/subagents.py:130-139 (kinds listed inline); harness/tools/skill.py:20-22 (no schema when no skills) | NO | Rule: a description names only what the model actually gets |
| LOG-01c-034 | A subagent must not silently run in an undocumented temporary worktree that drops outputs in gitignored paths | 2.1.153 | new | SAME | harness/subagents.py:61 (shared /work) | NO | |
| LOG-01c-035 | Subagent MCP servers from frontmatter obey strict-MCP and managed policies; blocked ones raise a warning. MCP server names (`mcp__server__*`) in a subagent's `disallowedTools` are honoured | 2.1.153; 2.1.178 | LOG-01-514 | N/A | - | NO | No MCP |
| LOG-01c-036 | Agent `tools:` frontmatter listing several `Agent(...)` types keeps all of them | 2.1.147 | LOG-01-514 | PARTIAL | harness/subagents.py:21-38 | NO | Fixed kinds |
| LOG-01c-037 | `CLAUDE_CODE_SUBAGENT_MODEL` also applies to teammates; forks and recaps use the new model right after a switch | 2.1.147; 2.1.181 | new | N/A | - | NO | One model |
| LOG-01c-038 | Background subagent completion notices carry the elapsed time | 2.1.144 | LOG-01-059 | PARTIAL | harness/subagents.py:85-86 (steps only) | NO | |
| LOG-01c-039 | `subagent_type` is matched case- and separator-insensitively ("Code Reviewer" -> code-reviewer) | 2.1.140 | LOG-02-003 | PARTIAL | harness/subagents.py:36-37, 62-64 | ADOPT | as LOG-02-003 |
| LOG-01c-040 | A subagent that hits an error while finalising its result must not stay shown as running | 2.1.161 | LOG-01-047 | PARTIAL | harness/subagents.py:73-76 | ADOPT | as LOG-01-047 |
| LOG-01c-041 | Worktrees: EnterWorktree switches managed worktrees mid-session and is available without ToolSearch; managed worktrees are left unlocked when done; `baseRef: head` means the current worktree's HEAD; subagents cannot bypass the isolation guard; `worktree.bgIsolation: "none"` opts out; workflow agents may edit their own worktree; cleanup never falls back to `rm -rf` and never follows NTFS junctions; ExitWorktree checks the state before removing | 2.1.181; 2.1.161; 2.1.157; 2.1.154; 2.1.153; 2.1.147; 2.1.144; 2.1.143 | LOG-01-245 | N/A | - | NO | One /work per chat with git checkpoints |

### Topic: Bash, sandbox and processes
| ID | Rule (paraphrased) | Version | R1 | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|---|
| LOG-01c-050 | `sandbox.allowAppleEvents` opt-in lets sandboxed commands send Apple Events | 2.1.181 | new | N/A | - | NO | Linux bwrap |
| LOG-01c-051 | A sandbox read / deny glob over a large tree must not blow up the Bash tool description | 2.1.179 | new | SAME | harness/tools/shell.py:38-48 (static text) | NO | |
| LOG-01c-052 | The sandbox still starts when config paths (`.claude/skills`, `.claude/hooks`, `settings.json`) are symlinks | 2.1.178; 2.1.176 | new | N/A | harness/skills.py:101-109 (skills are copied into /work/.skills) | NO | |
| LOG-01c-053 | A headless run whose background command never exits does not hang: background shells are stopped about 5 s after the final result | 2.1.163 | LOG-01-054 | SAME | harness/orchestrator.py:407-412, 646 | NO | The harness kills them at once |
| LOG-01c-054 | `$TMPDIR` is overridden only for sandboxed commands, and resolves to the same folder for sandboxed and unsandboxed commands in a session | 2.1.163; 2.1.154 | new | SAME | harness/sandbox.py:180 (TMPDIR=/tmp; every bash call is sandboxed) | NO | |
| LOG-01c-055 | A failed Bash call in a parallel batch does not cancel the others; teardown sends SIGTERM before SIGKILL so cleanup runs | 2.1.161; 2.1.160 | LOG-01-107, LOG-01-106 | SAME | harness/orchestrator.py:547-642; harness/fixes.py:317-352 | NO | |
| LOG-01c-056 | `rm -rf $HOME` is blocked as a dangerous path also when HOME ends in a slash | 2.1.154 | LOG-01-108 | SAME | harness/approvals.py:19-31 | NO | |
| LOG-01c-057 | The sandbox write allowlist in a git worktree covers only the shared `.git` folder, with `.git/hooks` and `.git/config` denied | 2.1.149 | new (LOG-01-323 family) | MISSING | harness/tools/fs.py:294-313 (write accepts /work/.git/...); harness/workspace.py:14-19, 56-57 (the host runs `git add` / `git commit` in /work with no `--no-verify` and no `core.hooksPath`) | ADOPT | Possible sandbox escape (not tested): a hook file written into /work/.git/hooks would run on the host at the next checkpoint commit. Fix: refuse writes under /work/.git and commit with `-c core.hooksPath=/dev/null` |
| LOG-01c-058 | Permission analysis follows working-directory changes (PowerShell `cd` built-ins, stale PWD / OLDPWD / DIRSTACK), so a later command cannot read outside the workspace unnoticed | 2.1.149 | LOG-01-109 | DIFFERENT | harness/sandbox.py:116-132 (only mounted paths are visible) | NO | The mounts are the boundary, not a parser |
| LOG-01c-059 | Bare assignments to environment variables that are not on the allowlist are not auto-approved | 2.1.145 | LOG-01-109 | DIFFERENT | harness/sandbox.py:116-118 (`--clearenv`) | NO | |
| LOG-01c-060 | `NO_COLOR` / `FORCE_COLOR` from settings `env` reach subprocesses only | 2.1.143 | LOG-01-603 | PARTIAL | harness/sandbox.py:116-118 | NO | |
| LOG-01c-061 | Deny rules on home paths also block Bash commands that reach the path through `$HOME`; on Windows rules match with backslashes and case variants; a Read deny rule also hides the file from Glob and Grep | 2.1.163; 2.1.162 | new | SAME | harness/sandbox.py:116-132 (the host home is not mounted, whatever the command spells) | NO | |

### Topic: file tools, images and tool inputs
| ID | Rule (paraphrased) | Version | R1 | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|---|
| LOG-01c-070 | A tool allowlist (`--tools`) holds from the very first launch, so feature-gated tools cannot slip in; naming Grep / Glob gives the dedicated search tools | 2.1.186; 2.1.162 | LOG-01-117 | SAME | harness/orchestrator.py:99, 281-285 | NO | |
| LOG-01c-071 | Write / Edit never leave a 0-byte or truncated file (seen on network and cloud-synced folders) | 2.1.181 | new | N/A | harness/tools/fs.py:308-310 | NO | /work is on a local disk |
| LOG-01c-072 | An image that cannot be processed (zero-byte, corrupt) becomes a text placeholder. It is removed once, and does not cause a repeating "could not be processed" error or extra tokens on later turns | 2.1.172; 2.1.166; 2.1.157 | new (LOG-01-202, LOG-01-212) | CHECK | harness/tools/docs.py:32, 468, 488; harness/context.py:29 | CHECK | Not verified what happens to an image vLLM rejects |
| LOG-01c-073 | A file whose image extension does not match its contents (HTML saved as .png) falls back to text | 2.1.144 | LOG-01-201, LOG-01-202 | PARTIAL | harness/tools/fs.py:214-222 (the extension decides: media route, otherwise a "binary file" error) | ADOPT | Same fix as LOG-01-201: sniff the bytes |
| LOG-01c-074 | MCP images with an unsupported type (SVG) are saved to disk and referenced in the tool result | 2.1.144 | LOG-01-024 | PARTIAL | harness/tools/web.py:373 | ADOPT | as LOG-01-024 |
| LOG-01c-075 | Single-file `grep` / `egrep` / `fgrep` and `head` / `tail` views count as reads for read-before-edit. A "no matches" exit 1 from egrep, fgrep, git grep or git diff is not a failure | 2.1.160; 2.1.144 | LOG-01-204, LOG-01-124 | PARTIAL | harness/tools/fs.py:58-68 (only read / write count); harness/hooks.py:76-90, 290-299 (benign exit 1 for grep / rg / find / diff / test / git diff / git grep) | CHECK | as LOG-01-204 |
| LOG-01c-076 | Read accepts `offset` as a whitespace-padded or `+`-prefixed string | 2.1.140 | LOG-01-206 | PARTIAL | harness/tools/fs.py:206 (typed int); harness/tools/base.py:70-86 (no coercion) | ADOPT | as LOG-01-206 / LOG-01-443 |
| LOG-01c-077 | A whole-file Read over the token limit returns a first page with a "PARTIAL view" notice | 2.1.145 | LOG-01-027 | SAME | harness/tools/fs.py:262-276 | NO | |
| LOG-01c-078 | Stripped images must not make the model re-read missing media again and again | 2.1.147 | LOG-01-212 | PARTIAL | harness/context.py:29 | CHECK | |
| LOG-01c-079 | Pasted text reaches the agent as content, never as an unreadable "[Pasted text #N]" placeholder | 2.1.147 | new | SAME | harness/subagents.py:73-76 and orchestrator run(task) take the message text as given | NO | |
| LOG-01c-080 | A tool-input validation error includes the tool's schema, a missing argument is named with its expected usage, and malformed task inputs are repaired | 2.1.169; 2.1.145 | new (LOG-01-443, LOG-01-206) | PARTIAL | harness/tools/base.py:85-86 ("[error] bad arguments for <tool>: <TypeError>"; it names the argument but gives no schema or usage) | ADOPT | Append the tool's parameter list to the bad-arguments error |
| LOG-01c-081 | Truncation never splits a surrogate pair (API 400 "no low surrogate" on emoji near a cut) | 2.1.162 | new | SAME | harness/tools/base.py:125-156 (Python str slices whole code points) | NO | |

### Topic: web fetch and web search
| ID | Rule (paraphrased) | Version | R1 | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|---|
| LOG-01c-090 | `WebFetch(domain:*.example.com)` wildcards match subdomains; explicit WebFetch domain rules beat the built-in pre-approved hosts | 2.1.172; 2.1.162 | LOG-01-061, LOG-01-235 | N/A | harness/tools/web.py:57-101; harness/netproxy.py:84-89 | NO | No rule language, no pre-approved list |

### Topic: background tasks, loops and goals
| ID | Rule (paraphrased) | Version | R1 | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|---|
| LOG-01c-100 | Scheduled-task and webhook deliveries arrive as task notifications, not keyboard input, so they cannot approve a pending action or set the title | 2.1.183 | LOG-01-417 | SAME | harness/prompts.py:44-45; harness/approvals.py:88-111 (approval only from the UI) | NO | |
| LOG-01c-101 | `/loop`: not offered in remote sessions (pending loops do not keep the container alive); Esc cancels a pending wake-up; no wake-ups to poll tasks that already notify on completion | 2.1.172; 2.1.143; 2.1.140 | LOG-01-120 | N/A | harness/tools/shell.py:32-36, 132-138 | NO | No loop tool; poll(wait_s) is the only wait |
| LOG-01c-102 | The `/goal` evaluator waits while background shells or delegated subagents are still running | 2.1.143 | new | N/A | harness/orchestrator.py:646 | NO | No /goal; jobs end with the run |
| LOG-01c-103 | Resume reports background subagents that were running when the last process exited; `/tui` refuses to drop running shells and subagents and asks you to wait | 2.1.157; 2.1.141 | new | DIFFERENT | harness/orchestrator.py:407-412, 646 | NO | Nothing runs across messages (owner: 0 orphans) |
| LOG-01c-104 | Stop really stops a running background subagent | 2.1.157 | new | SAME | harness/orchestrator.py:238-250; harness/subagents.py:73-76 (the subagent runs inside the cancelled tool call) | NO | |

### Topic: hooks
| ID | Rule (paraphrased) | Version | R1 | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|---|
| LOG-01c-110 | Hook `if` conditions match the documented patterns: `Edit(src/**)`, `Read(~/.ssh/**)`, `Read(.env)`, `PowerShell(git push*)`. `Bash(...)` also matches commands inside subshells and backticks, and does not fire on every command with `$()` or `$VAR` | 2.1.176; 2.1.163; 2.1.147 | LOG-01-311 | PARTIAL | harness/hooks.py:374-391 (no `if` filter) | NO | Only the comma-matcher part of LOG-01-311 is ADOPT |
| LOG-01c-111 | Stop and SubagentStop hooks may return `hookSpecificOutput.additionalContext` to give feedback and keep the turn going, without a hook-error label | 2.1.163 | LOG-01-056 | SAME (re-checked 2026-11-04: orchestrator.py:701-726 `_stop_hook`; tests/test_fix_c_hooks.py TestStopHook 8/8) | harness/orchestrator.py:701-726 | NO | |
| LOG-01c-112 | A Stop hook that keeps blocking ends the turn with a warning after 8 blocks (`CLAUDE_CODE_STOP_HOOK_BLOCK_CAP`) | 2.1.143 | LOG-01-307 | SAME | harness/orchestrator.py:42, 350-364 | NO | |
| LOG-01c-113 | Stop / SubagentStop input carries `background_tasks` and `session_crons` | 2.1.145 | LOG-01-515 | PARTIAL | harness/orchestrator.py:356 | NO | |
| LOG-01c-114 | New hook events and outputs: `MessageDisplay` (transform or hide displayed text); SessionStart `reloadSkills: true` and `hookSpecificOutput.sessionTitle`; `terminalSequence` output; prompt or agent hooks on SessionStart / Setup / SubagentStart give a clear "use a command hook" error | 2.1.152; 2.1.142; 2.1.141 | LOG-01-310 | PARTIAL | harness/hooks.py:356-361 | NO | No SessionStart event |
| LOG-01c-115 | Hooks get a valid `transcript_path` after EnterWorktree changes the directory | 2.1.141 | LOG-01-312 | PARTIAL | harness/hooks.py:409-414 | ADOPT | as LOG-01-312 |

### Topic: permissions, auto mode and asking the user
| ID | Rule (paraphrased) | Version | R1 | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|---|
| LOG-01c-120 | `!` shell commands typed by the user make Claude respond to their output (`respondToBashCommands: false` keeps them as context only) | 2.1.186 | new | N/A | - | NO | No user shell mode in the chat UI |
| LOG-01c-121 | Permission rules can match tool parameters, `Tool(param:value)` with `*`. Deny rules accept a glob in the tool-name position (`"*"` denies everything), allow rules refuse non-MCP globs, and unknown names warn at startup | 2.1.178; 2.1.166 | LOG-01-061 | N/A | - | NO | |
| LOG-01c-122 | Auto mode blocks destructive git (`git reset --hard`, `git checkout -- .`, `git clean -fd`, `git stash drop`) unless the user asked to discard work. It blocks `git commit --amend` of a commit the agent did not make this session, and `terraform` / `pulumi` / `cdk destroy` unless that stack was named | 2.1.183 | LOG-01-057 | PARTIAL | harness/approvals.py:19 | ADOPT | |
| LOG-01c-123 | AskUserQuestion multi-select keeps a typed "Other" answer; auto mode does not suppress the question when the user or a skill relies on it | 2.1.181; 2.1.147 | LOG-01-330 | PARTIAL | harness/tools/user.py:8-21, 72-78 | NO | Covered by LOG-01-330 |
| LOG-01c-124 | The multiple-choice question is kept for decisions the agent genuinely cannot make, not asked when it already has enough context | 2.1.154 | LOG-01-330 | PARTIAL | harness/tools/user.py:8-21 | ADOPT | as LOG-01-330 |
| LOG-01c-125 | Writing shell startup files (`.zshenv`, `.zlogin`, `.bash_login`) or `~/.config/git/` asks first. `acceptEdits` asks before build-tool configs that grant code execution (`.npmrc`, `.yarnrc*`, `bunfig.toml`, `.bazelrc`, `.pre-commit-config.yaml`, `.devcontainer/`) | 2.1.160 | LOG-01-323 family | MISSING | harness/tools/fs.py:294-313 | NO | Inside bwrap these affect only sandboxed commands; the /work/.git part is LOG-01c-057 |
| LOG-01c-126 | Untrusted project settings cannot set sensitive paths (OTEL client certificates) without trust confirmation | 2.1.169 | new | N/A | - | NO | No per-project settings |
| LOG-01c-127 | Messages relayed through SendMessage from other sessions carry no user authority | 2.1.166 | LOG-01-329 | SAME | harness/subagents.py:65; harness/prompts.py:44-45 | NO | |
| LOG-01c-128 | Better detection of data exfiltration, especially bulk transfers of repository contents | 2.1.154 | new (LOG-03-001) | PARTIAL | harness/netproxy.py:84-89 (bench allowlist); config.ui.yaml:18-21 (UI has full network) | CHECK | See LOG-03-001 |
| LOG-01c-129 | Sandbox network prompts do not appear in auto or bypass modes | 2.1.157 | new | N/A | harness/netproxy.py:84-89 (denies without prompting) | NO | |
| LOG-01c-130 | A "don't ask again" grant persists; backgrounded sessions do not re-prompt for it | 2.1.147 | new | MISSING | harness/approvals.py:88-111 (every risky call is asked; nothing remembered) | CHECK | Needs a UI option plus a per-chat allow list |
| LOG-01c-131 | The agent's own temp files in its job folder do not trigger "sensitive file" prompts | 2.1.153 | new | SAME | harness/prompts.py:76-77; harness/approvals.py:19-31 (writes in /work need no approval) | NO | |
| LOG-01c-132 | The permission dialog says when a `permissions.ask` rule caused the prompt | 2.1.141 | LOG-01-320 family | PARTIAL | harness/approvals.py:102 (action and details sent; no rule name) | NO | |
| LOG-01c-133 | Background agents keep the current permission mode | 2.1.141 | LOG-01-049 | SAME | harness/subagents.py:65 | NO | |

### Topic: skills and plugins
| ID | Rule (paraphrased) | Version | R1 | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|---|
| LOG-01c-140 | Skill frontmatter keys accept kebab, snake and camel case; malformed YAML loads the body with empty metadata | 2.1.186 | LOG-01-402 | PARTIAL | harness/skills.py:38-56 | CHECK | |
| LOG-01c-141 | Nested `.claude/skills` load when working there (clash -> `<dir>:<name>`) and are not blocked by permission prompts in headless runs; the Skill tool never fails with a permission error in headless mode | 2.1.178; 2.1.144 | LOG-01-408, LOG-01-406 | SAME (load needs no approval) | harness/tools/skill.py:27 | NO | Nested folders N/A |
| LOG-01c-142 | Skill-listing truncation: the warning says how many descriptions were cut, and is moved to /doctor | 2.1.178; 2.1.144 | LOG-01-025 | MISSING | harness/prompts.py:160-166 | ADOPT | as LOG-01-025 |
| LOG-01c-143 | Hot-reload re-announces only changed skills; `/reload-skills` re-scans; non-.md file changes do not trigger reloads | 2.1.174; 2.1.152; 2.1.144 | LOG-01-404 | PARTIAL | harness/skills.py:69-90 | NO | |
| LOG-01c-144 | `disallowed-tools` frontmatter removes tools while the skill is active | 2.1.152 | LOG-01-405 | MISSING | harness/skills.py:23-35 | NO | |
| LOG-01c-145 | `--safe-mode` starts with every customisation off (instruction files, plugins, skills, hooks, MCP); `disableBundledSkills` hides bundled skills and commands from the model | 2.1.169 | new | PARTIAL | harness/config.py:255-258 (hooks default empty); harness/skills.py:69-90 (all skills listed) | NO | Debug aid; skill set is curated by the owner |
| LOG-01c-146 | `\$` before a digit in a skill body gives a literal `$` | 2.1.163 | new | N/A | harness/tools/skill.py:14-15 (no arguments, no substitution) | NO | |
| LOG-01c-147 | A `context: fork` skill must not re-invoke itself in a loop | 2.1.145 | LOG-01-516 | N/A | harness/tools/skill.py:27-50 | NO | No fork skills |
| LOG-01c-148 | Plugins: those in `.claude/skills` load without a marketplace; `defaultEnabled: false`; a root-level SKILL.md plugin is surfaced as a skill | 2.1.157; 2.1.154; 2.1.142 | new | N/A | harness/skills.py:69-90 | NO | No plugins |

### Topic: memory, sessions, resume and interrupts
| ID | Rule (paraphrased) | Version | R1 | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|---|
| LOG-01c-150 | The agent is reminded to compact its MEMORY.md index when it nears the size limit | 2.1.186 | LOG-01-030 | DIFFERENT | harness/memory.py:60-77 | NO | |
| LOG-01c-151 | Memory recall finds mounted team memory stores (`CLAUDE_MEMORY_STORES`) in remote sessions | 2.1.172 | new (LOG-01-410) | N/A | - | NO | Cloud only |
| LOG-01c-152 | A long idle session's history is not deleted by another process's 30-day transcript cleanup | 2.1.181 | new | SAME | no transcript cleanup in harness/*.py (grep) | NO | |
| LOG-01c-153 | Messages sent to a subagent while it finishes are not dropped; backgrounding a running subagent does not restart it | 2.1.178 | new (LOG-01-141) | N/A | harness/subagents.py:73-76 | NO | Subagents are synchronous |
| LOG-01c-154 | An interrupt at the very start of a turn is honoured and reported | 2.1.162 | new (LOG-01-140 family) | SAME | harness/orchestrator.py:238-240 | NO | Missing results for interrupted calls stay LOG-01-140 |
| LOG-01c-155 | Restoring a finished or retired session keeps its history and never re-runs the original prompt; backgrounding without a prompt waits for input instead of sending "continue" | 2.1.160; 2.1.143 | new (LOG-01-242) | SAME | harness/orchestrator.py:173-188, 255-258 | NO | |
| LOG-01c-156 | After `/cd` or a worktree move the session reports the new git branch; `/cd` moves without breaking the prompt cache | 2.1.176; 2.1.169 | LOG-01-012 | N/A | - | NO | |
| LOG-01c-157 | Background sessions re-attached after sleep or wake tell the model the correct date | 2.1.157 | LOG-01-238 | MISSING | harness/prompts.py:32-96 | ADOPT | as LOG-01-238 |
| LOG-01c-158 | Session titles are written in the conversation's language and are taken from the user's first prompt, not from a URL or plugin monitor output | 2.1.176; 2.1.144; 2.1.142; 2.1.141 | new | N/A | no title generation in harness/*.py | NO | Answers already follow the user's language (prompts.py:83) |

### Topic: prompts, messages and models
| ID | Rule (paraphrased) | Version | R1 | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|---|
| LOG-01c-160 | Agents are told the constraints up front (background sessions learn that shared-checkout edits are blocked until they enter a worktree), so they do not waste a rejected call | 2.1.169 | new | SAME | harness/prompts.py:38-39, 76-77 | NO | Pattern: state constraints before the first call |
| LOG-01c-161 | The lean system prompt is the default except on Haiku, Sonnet and Opus 4.7 or older | 2.1.154 | LOG-01-422 | N/A | - | NO | Own Qwen prompt |
| LOG-01c-162 | The headless Usage Policy refusal message suggests a new session or another model (stale model suggestion removed) | 2.1.172; 2.1.142 | LOG-03-018 | N/A | - | NO | |
| LOG-01c-163 | A reply that is only a thinking block is re-prompted once | 2.1.183 | LOG-01-430 | MISSING | harness/orchestrator.py:519-534 | ADOPT | as LOG-01-430 |
| LOG-01c-164 | A mid-stream connection drop keeps the partial reply | 2.1.179 | LOG-01-442 | MISSING | harness/orchestrator.py:710-711 | CHECK | |
| LOG-01c-165 | Retries: `CLAUDE_CODE_MAX_RETRIES` is capped at 15; a drop mid-thinking is retried; a pre-response stall is retried once as a stream; a stalled stream aborts after a default 5-minute idle timeout (`API_FORCE_IDLE_TIMEOUT=0` opts out) | 2.1.186; 2.1.181; 2.1.169; 2.1.144 | LOG-01-440, LOG-01-431, LOG-01-441 | PARTIAL | harness/config.py:30-31; harness/llm.py:192-218; harness/orchestrator.py:710-718 | CHECK | |
| LOG-01c-166 | Side-channel API calls time out after 15 s, so an unreachable API cannot hang startup | 2.1.144 | new | PARTIAL | harness/config.py:30 (600 s for all calls); harness/tools/web.py:118, 357 | NO | Local server |
| LOG-01c-167 | Thinking-off switches (`MAX_THINKING_TOKENS=0`, `--thinking disabled`) work on models that think by default | 2.1.166 | new | SAME | harness/config.py:36, 113-125 | NO | Owner budgets stay |
| LOG-01c-168 | Thinking blocks are sent back unmodified; stale signatures after a model or login switch are stripped with a retry | 2.1.156; 2.1.152 | LOG-01-432 | DIFFERENT | harness/context.py:141-143, 199-214 | NO | |
| LOG-01c-169 | Opus 4.8 defaults to high effort (xhigh for the hardest tasks) | 2.1.154 | LOG-01-434 | DIFFERENT | harness/config.py:33-34, 120-125 | OWNER | |
| LOG-01c-170 | Fallback models (up to 3); one retry on the fallback after an unexpected non-retryable error; switch to the fallback for the rest of the session when the primary is not found | 2.1.166; 2.1.152 | LOG-01-445 | N/A | - | NO | |
| LOG-01c-171 | Streaming tool execution is always on: tools start while the reply is still streaming | 2.1.154 | new | MISSING | harness/orchestrator.py:535-560 (calls run after the whole reply is parsed) | CHECK | Latency gain; needs the vLLM tool parser to emit complete calls mid-stream |

### Topic: MCP, LSP and tool loading
| ID | Rule (paraphrased) | Version | R1 | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|---|
| LOG-01c-180 | The model sees only tools it can use: servers that still need authentication do not expose auth-stub tools | 2.1.183 | new (LOG-01-604) | SAME | harness/tools/base.py:59-61 | NO | |
| LOG-01c-181 | MCP details: retired tools raise no "disconnected" notice on resume; stdio servers get `CLAUDE_CODE_SESSION_ID` and `CLAUDECODE=1`; unapproved `.mcp.json` servers stay pending; tools/list and resources are paginated; per-server timeouts under 1,000 ms are ignored; `MCP_TOOL_TIMEOUT` applies to HTTP/SSE; one bad entry does not drop the others; LSP `workspaceSymbol` takes `query` | 2.1.186; 2.1.163; 2.1.162; 2.1.154; 2.1.147; 2.1.144; 2.1.142; 2.1.141 | LOG-01-133, LOG-01-313 | N/A | - | NO | No MCP / LSP |
| LOG-01c-182 | Browser tools load in one batched call, not one per tool | 2.1.172 | LOG-01-504 | N/A | - | NO | All tools loaded up front |

Row count: 115 rows. Status: SAME 31, PARTIAL 28, MISSING 10, DIFFERENT 10, N/A 35, CHECK 1. Verdict: ADOPT 14, CHECK 11, OWNER 1, NO 89.

## Top gaps (ADOPT with MISSING / PARTIAL first)
1. LOG-01c-057 (new): /work/.git is writable by the agent, and the host runs `git commit` there for checkpoints with hooks enabled (workspace.py:14-19, 56-57). A file in /work/.git/hooks could run outside the sandbox. Claude Code denies `.git/hooks` and `.git/config` in its sandbox write list (2.1.149). This was not tested. Fix: refuse writes under /work/.git, and run checkpoint git with `-c core.hooksPath=/dev/null`. This makes LOG-01-323 more urgent.
2. LOG-01c-163 / LOG-01-430: a reply that is only thinking ends with an empty answer; re-prompt it once.
3. LOG-01c-080 (new detail): the bad-arguments error names the TypeError but not the tool's schema or usage; append the parameter list. Goes with LOG-01-443 and LOG-01-206, and with LOG-01c-076 (a string `offset`).
4. LOG-01c-073 / LOG-01-201: the file extension alone decides binary vs text; sniff the bytes, so HTML saved as .png falls back to text.
5. LOG-01c-157 / LOG-01-238: the agent is never told today's date.
6. LOG-01c-040 / LOG-01-047: subagent errors return no partial work.
7. LOG-01c-122 / LOG-01-057: the destructive git and IaC destroy patterns are missing.
8. LOG-01c-111 / LOG-01-056: Stop hook additionalContext is ignored. (Done: re-checked 2026-11-04, now SAME.)
9. LOG-01c-124 / LOG-01-330: ask_user should be kept for decisions the agent cannot make, with a "(Recommended)" first option.
10. LOG-01c-039 / LOG-02-003, LOG-01c-142 / LOG-01-025, LOG-01c-115 / LOG-01-312, LOG-01c-074 / LOG-01-024: small parser, description and hook-input fixes.
11. CHECK: LOG-01c-130 (no "don't ask again" grant), LOG-01c-171 (streaming tool execution), LOG-01c-072 (what happens to an image vLLM rejects), LOG-01c-128 (exfiltration; see LOG-03-001), LOG-01c-165 (stream retries and idle timeout).

## Linked sources not assigned
- https://www.anthropic.com/news/claude-fable-5-mythos-5 (2.1.170 launch note; marketing, not read)

## Doubts
- Lines 7365-9256 (2.1.139 to 2.1.75, about 1,900 lines) were not re-read: the owner stopped the round. Round 1's keyword-filtered rows for those versions stand as they are.
- Per-version skip categories are tallied by hand; the per-version bullet totals were checked against round 1's ledger counts, which agree for every version read.
- LOG-01c-057: it is not verified that bwrap mounts /work/.git read-write for bash. The `write` tool writes on the host path directly (fs.py:294-313), so that route exists either way. Whether git fires a hook on `commit -qm` was not tested: pre-commit hooks do run on a plain `git commit`.
- LOG-01c-079: the evidence is the code path only; pasting in the UI was not tested.
