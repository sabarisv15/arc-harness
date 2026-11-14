# CC1: Claude Code core (how it works, context, memory, tools, sessions, models, costs, errors)
<!-- CHECKPOINT START -->
## Checkpoint
- Sources done (full section with ledger, rules, gaps written below): 01-32 (all sources) + Top gaps, Linked sources, Doubts, coverage line
- In progress: none: CC1 complete
- Not started: none
- Source numbers are listed in the header below; raw files in scratchpad inv/raw/CC1/. Final Top gaps / Linked sources / Doubts sections are written last.
<!-- CHECKPOINT END -->
Agent coverage: 32 sources assigned (30 + overview, platforms), 32 read, 3 partly lossy (prompt-library cards and claude-directory explorer are client components not in the markdown; errors.md account/billing entries scanned by heading), 0 failed. 1,086 rules.

Harness compared: `D:\arcnave-harness` (local copy, HEAD d77f921). Live chat UI settings = `config.ui.yaml`; benchmark
settings = `config.yaml` / `bench\config_bench.yaml`. Line numbers were read on 2026-10-29.
Source numbers: 01 how-claude-code-works, 02 features-overview, 03 claude-directory, 04 context-window, 05 prompt-caching,
06 memory, 07 sessions, 08 common-workflows, 09 best-practices, 10 prompt-library, 11 large-codebases, 12 checkpointing,
13 interactive-mode, 14 commands, 15 tools-reference, 16 output-styles, 17 model-config, 18 fast-mode, 19 advisor, 20 costs,
21 errors, 22 troubleshooting, 23 debug-your-config, 24 goal, 25 workflows, 26 security-guidance, 27 computer-use,
28 chrome, 29 artifacts, 30 glossary, 31 overview, 32 platforms. Sections appear in the order they were finished.

## Tools reference
URL: https://code.claude.com/docs/en/tools-reference.md | fetched: 2026-10-29 | raw: inv/raw/CC1/tools-reference.txt (724 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Tools reference (intro + tool table) | 22 |
| Configure tools with permission rules and hooks | 4 |
| Agent tool behavior | 7 |
| AskUserQuestion tool behavior | 2 |
| Question auto-continue timeout | 3 |
| Bash tool behavior / What persists between commands | 4 |
| Timeout and output limits | 2 |
| Output limits | 5 |
| Background commands | 1 |
| When a background command stops | 2 |
| Time limit for background commands | 3 |
| Raise the time limit for background commands | 1 |
| Foreground commands that move to the background | 3 |
| Memory limit on Linux and WSL | 2 |
| Edit tool behavior | 6 |
| Non-UTF-8 files | 3 |
| EndConversation tool behavior | 2 |
| Glob tool behavior | 5 |
| Grep tool behavior | 7 |
| LSP tool behavior | 1 |
| Monitor tool / WebSocket source | 3 |
| NotebookEdit tool behavior | 1 |
| PowerShell tool (+ Enable, Bash deny rules, Shell selection, Exit code 1, Windows encoding, Preview limitations) | 1 (Windows/PowerShell only) |
| Read tool behavior | 8 |
| Large files | 4 |
| SendFeedback tool behavior (+ What you see, Review and edit, Send, Discard or keep, Turn off, Sessions without) | 1 (product feedback to Anthropic) |
| Task tool availability | 2 |
| Task-tracking tools in subagents and agent teams | 1 |
| WebFetch tool behavior | 10 |
| WebFetch availability | 1 |
| WebSearch tool behavior | 3 |
| Session search limit | 1 |
| Write tool behavior | 4 |
| Check which tools are available | 1 |
| See also | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-15-1 | Tool names are exact strings reused in permission rules, subagent tool lists and hook matchers. | intro | SAME | tools/__init__.py:10-12 (AGENT_TOOLS), subagents.py:33-37, hooks.py:374-381 | NO | one name space already |
| CC1-15-2 | Custom tools come from MCP servers; skills run through the one `Skill` tool, not as new tools. | intro | PARTIAL | tools/skill.py:27 (load_skill = Skill tool); no MCP client in harness | NO | MCP is CC2's topic; offline harness |
| CC1-15-3 | Read, Grep, Glob need no permission inside the working dir; outside it they prompt. Bash prompts but a built-in read-only command set runs without a prompt. | intro note | DIFFERENT | sandbox.py:260 (host_path confines to /work); approvals.py:66-88 (only destructive/send patterns ask) | NO | sandbox replaces path prompts |
| CC1-15-4 | `Agent` spawns a subagent with its own context window. | tool table | SAME | subagents.py:62-66 | NO | |
| CC1-15-5 | `Artifact` publishes an HTML/Markdown page (claude.ai plan + login). | tool table | N/A | - | NO | claude.ai hosting; see CC1-29 |
| CC1-15-6 | `AskUserQuestion` asks multiple-choice questions; questions stay open until answered by default. | tool table | PARTIAL | tools/user.py:72-91; approvals.py:59,104 (600 s timeout -> no answer) | CHECK | harness closes after 600 s (see CC1-15-31) |
| CC1-15-7 | `Bash` runs shell commands (permission: yes). | tool table | SAME | tools/shell.py:127 | NO | |
| CC1-15-8 | `CronCreate/CronDelete/CronList`: session-scoped scheduled prompts restored on resume. | tool table | MISSING | - | NO | chat UI has no scheduler; not asked |
| CC1-15-9 | `Edit` makes targeted edits (permission: yes). | tool table | SAME | tools/fs.py:316-373 | NO | |
| CC1-15-10 | `EnterPlanMode` / `ExitPlanMode`: plan first, present the plan for approval. | tool table | PARTIAL | orchestrator.py:234-235,438-445; prompts.py:148; config.ui.yaml:40 (plan_preview off) | NO | owner turned plan preview off in UI |
| CC1-15-11 | `EnterWorktree` / `ExitWorktree`: isolated git worktree; paths outside `.claude/worktrees/` prompt. | tool table | N/A | - | NO | code-repo feature; harness has one /work per chat |
| CC1-15-12 | `LSP`, `NotebookEdit`, `PowerShell`, `ListMcpResourcesTool`, `ReadMcpResourceTool`, `WaitForMcpServers`, `RemoteTrigger`, `PushNotification`, `ShareOnboardingGuide`, `ReportFindings`, `SendFeedback`, `EndConversation`, `ListAgents`, `SendMessage`, `ScheduleWakeup` exist as listed (see their rows). | tool table | MISSING | tools/__init__.py:10-12 | NO | none needed for documents/benchmarks; each covered below or out of scope |
| CC1-15-13 | `Monitor` runs a background command and feeds each output line back as an event. | tool table | PARTIAL | tools/shell.py:32-36 (run_in_background + poll) | CHECK | harness polls; no push of lines into the conversation |
| CC1-15-14 | `Read` reads files (no permission). | tool table | SAME | tools/fs.py:205 | NO | |
| CC1-15-15 | `SendUserFile` sends a generated file to the user's device with an optional caption (render or attach). | tool table | PARTIAL | prompts.py:88-89 ("Files:" line); config.ui.yaml:76 (workspace_files) | NO | UI shows /work files already |
| CC1-15-16 | `Skill` executes a skill in the main conversation. | tool table | SAME | tools/skill.py:27-50 | NO | |
| CC1-15-17 | `SubagentHandback` delivers a subagent's final report (auto mode, local non-fork subagents). | tool table | PARTIAL | subagents.py:71-91 (output_file + final text) | NO | file hand-back is the harness equivalent |
| CC1-15-18 | `TaskCreate/TaskGet/TaskList/TaskUpdate` (task list with status, dependencies), `TodoWrite` legacy. | tool table | PARTIAL | tools/todo.py:21-46 (whole-list todo_write, 3 statuses, no dependencies/ids) | NO | todo_write = TodoWrite; enough for chat |
| CC1-15-19 | `TaskOutput` removed (v2.1.277): Claude reads a background task's output file with Read instead. | tool table | SAME | tools/shell.py:12-13,145 (job output file under /spill readable by read) | NO | |
| CC1-15-20 | `TaskStop` stops a background task by ID; unknown ID lists running ones. | tool table | SAME | tools/shell.py:134-135; fixes.py:294-300 (unknown id lists known) | NO | bash(kill=) |
| CC1-15-21 | `ToolSearch` loads deferred tools when tool search is on. | tool table | MISSING | - | NO | 15 tools only; schema cost small |
| CC1-15-22 | `WebFetch` (yes), `WebSearch` (yes), `Workflow` (runs a background multi-subagent script), `Write` (yes). | tool table | PARTIAL | tools/web.py:383; subagents.py:112-125 (wide_research fixed fan-out); tools/fs.py:285 | OWNER | web_search dropped by owner; Workflow see CC1-25 |
| CC1-15-23 | Permission rules use `ToolName(specifier)` in allow/deny, CLI flags, SDK options, skill `allowed-tools`, hook `if`. | Configure tools | DIFFERENT | config.py:238-241 (require_approval_for / always_ask categories); approvals.py:66-88 | NO | category gate, not a rule language; CC2 covers permissions |
| CC1-15-24 | Specifier formats: Bash/Monitor command pattern, Read/Grep/Glob/LSP path, Edit/Write/NotebookEdit path, Skill name, Agent type, WebFetch domain, WebSearch none. | Configure tools | MISSING | - | NO | no per-user rules in chat UI |
| CC1-15-25 | An Edit allow rule grants read on the same path; a Read deny also blocks Edit and Write there. | Configure tools | N/A | - | NO | no path rules (sandbox is the boundary) |
| CC1-15-26 | Hook `matcher` uses bare tool names (not the rule format). | Configure tools | SAME | hooks.py:374-381 (regex fullmatch on tool name) | NO | |
| CC1-15-27 | The parent sees only the subagent's final result, not its intermediate calls. | Agent tool | SAME | subagents.py:83-86 (final[:1500]) | NO | |
| CC1-15-28 | Fork mode: a forked subagent inherits the full parent conversation. | Agent tool | MISSING | subagents.py:62-66 (fresh Orchestrator) | CHECK | useful for parallel work that needs the chat context |
| CC1-15-29 | `maxTurns` caps a subagent; at the cap the result is marked partial and can be resumed. | Agent tool | SAME | subagents.py:85-101 | NO | |
| CC1-15-30 | Subagent tools: none set = all subagent tools; `tools` = only those; `disallowedTools` = all but those; both set = disallowed wins; never more than subagent-available tools; all-unmatched list = error, not a launch. | Agent tool | PARTIAL | subagents.py:33-48 (fixed KIND_TOOLS per kind) | NO | per-kind lists cover the need |
| CC1-15-31 | Launching a subagent does not prompt; its own tool calls are checked against the rules as it runs; background subagents surface prompts in the main session naming the subagent. | Agent tool | SAME | subagents.py:65 (same ApprovalGate passed to the child) | NO | prompt does not name the subagent; minor |
| CC1-15-32 | Subagents run in the background by default (main conversation keeps working). | Agent tool | DIFFERENT | subagents.py:76 (awaited inline); 112-125 (wide_research runs children concurrently) | CHECK | parent blocks while a run_subagent child works |
| CC1-15-33 | A typed (own-words) answer to AskUserQuestion is relayed with neutral wording so Claude follows it, including "wait"/"explain first". | AskUserQuestion | SAME | tools/user.py:50-52,120-122 | NO | |
| CC1-15-34 | Optional auto-continue timeout `askUserQuestionTimeout` = 60s, 5m or 10m; on expiry submits selected options and tells Claude the user may be away so it proceeds on its own judgment and can re-ask; 20 s countdown; not in background sessions. | Question timeout | PARTIAL | approvals.py:59,104-107 (600 s -> None); tools/user.py:21 (NO_ANSWER: proceed with an assumption) | CHECK | harness always times out at 600 s; Claude default is no timeout. Pre-selected options are not submitted |
| CC1-15-35 | Permission prompts (incl. plan approval) never auto-resolve on idle. | Question timeout | DIFFERENT | approvals.py:4 ("timeout -> denied") | NO | denial on timeout is safe |
| CC1-15-36 | Each Bash command runs in its own process. | Bash | SAME | tools/shell.py:7,38-41 | NO | |
| CC1-15-37 | `cd` in the main session carries over to later commands while inside the project dir; outside it resets and appends "Shell cwd was reset to <dir>"; subagents never carry cwd; `CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR=1` disables carry-over. | Bash persists | DIFFERENT | tools/shell.py:7,40-41 (every call starts in /work; told in the description) | NO | equals Claude with the env var set; stated to the model |
| CC1-15-38 | Environment variables do not persist between commands (`export` is lost). | Bash persists | SAME | tools/shell.py:40-41 | NO | |
| CC1-15-39 | Aliases/functions from the shell startup file are captured at session start and applied to every command; `CLAUDE_ENV_FILE` or a SessionStart hook persists env vars. | Bash persists | MISSING | - | NO | sandbox has a fixed env |
| CC1-15-40 | Claude sets the per-command `timeout` itself; `BASH_DEFAULT_TIMEOUT_MS` default 2 min; `BASH_MAX_TIMEOUT_MS` ceiling 10 min. | Timeout | SAME | tools/shell.py:30-31,149 (default 120 s, max 600 s) | NO | |
| CC1-15-41 | Output streams to a working file; a command whose output passes 5 GB is killed. | Output limits | PARTIAL | config.py:52-54 (RLIMIT_FSIZE 2048 MB, 1,000,000 chars captured per stream) | NO | bounded differently |
| CC1-15-42 | Valid result: inline up to ~30,000 chars; over it, a saved file path (truncated past 64 MiB) plus a preview of the first 2,000 chars. | Output limits | PARTIAL | tools/base.py:125-156 (over 8,000 tokens: head+tail+/spill path); config.py:93 | CHECK | harness inlines ~4K head + ~4K tail (about 32K chars) instead of a 2K preview; same idea |
| CC1-15-43 | Failure result: inline up to ~10,000 chars; over it a head-and-tail excerpt, no file path. | Output limits | DIFFERENT | tools/base.py:125-156 (same cap for failures, with path) | NO | harness keeps the full failing log on disk, which is more |
| CC1-15-44 | Exit 1 counts as valid only for grep, rg, egrep, fgrep, find, diff, test, `[`, git diff, git grep; every other exit 1 is a failure (pgrep, jq -e, cmp too). | Output limits | PARTIAL | hooks.py:72-73 (grep, rg, find, diff, test, [ ; git diff/grep) | ADOPT | add egrep and fgrep to BENIGN_EXIT1 |
| CC1-15-45 | `BASH_MAX_OUTPUT_LENGTH` read-back window default 30,000, hard ceiling 150,000; `bashOutputMaxChars` up to 128,000 sizes inline + read-back together. | Output limits | SAME | config.py:93 (tool_output_max_tokens knob) | NO | one knob in tokens |
| CC1-15-46 | `run_in_background: true` starts a background task; `/tasks` lists and stops them. | Background | SAME | tools/shell.py:32-35,132-146 | NO | no UI list of jobs |
| CC1-15-47 | A foreground subagent's background command stops when that subagent ends; one from the main conversation keeps running after the final response until it exits, is stopped or times out. | Background stops | DIFFERENT | orchestrator.py:250,407-412 (_kill_jobs at every run end) | NO | chat UI: a server left running after the answer has no owner; deliberate cleanup (0 orphans) |
| CC1-15-48 | A `-p` run stays open after its result until a main-conversation background command exits. | Background stops | N/A | - | NO | CLI print mode |
| CC1-15-49 | Unattended sessions: background command time limit 30 min (or the given `timeout`, max 2 h); moved commands get 30 min from the move; `-p` text prompt: 10 min; at the limit it is stopped with a notice and can be restarted with a longer timeout. | Time limit | PARTIAL | fixes.py:300 (poll window 300 s); config.py:205; orchestrator.py:407-412 (killed at run end) | NO | run-end kill bounds them |
| CC1-15-50 | `BASH_DEFAULT_TIMEOUT_MS` > 1,800,000 / `BASH_MAX_TIMEOUT_MS` > 7,200,000 raise the background limits; lower values cannot shorten them. | Raise limit | N/A | - | NO | env knobs of Claude Code |
| CC1-15-51 | A foreground command at its timeout moves to the background instead of stopping, unless it starts with `sleep`. | Foreground moves | SAME | tools/shell.py:150-158 | NO | |
| CC1-15-52 | `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS=1` / bare mode stops at the timeout instead. | Foreground moves | SAME | tools/shell.py:163-164 (sandbox without background support) | NO | |
| CC1-15-53 | The move result says "did not complete within its Ns timeout and was moved to the background" + task ID + output path; a cd inside it never carries over and the result says the cwd remains. | Foreground moves | SAME | tools/shell.py:155-161 | NO | |
| CC1-15-54 | `CLAUDE_CODE_TOOL_MEMORY_LIMIT` (e.g. 4G) caps memory of all Bash/PowerShell/Monitor commands of a session together via a cgroup; off values `0/off/false/no/none`; kernel kill gives no named reason. | Memory limit | PARTIAL | config.py:50 (memory_mb 4096); sandbox.py:143-152 (RLIMIT_AS per process) | NO | per-command cap, not per-session |
| CC1-15-55 | `CLAUDE_CODE_TOOL_MEMORY_CGROUP_EXCLUDE` kinds mcp, lsp, hooks, plugin, helper, agent; permission-gating hooks are never capped. | Memory limit | N/A | - | NO | no such process kinds |
| CC1-15-56 | Edit is exact string replacement (`old_string` -> `new_string`), no regex/fuzzy. | Edit | SAME | tools/fs.py:316-363 (`old`/`new`) | NO | parameter names differ |
| CC1-15-57 | A path matched by a Read deny rule is refused before any check. | Edit | N/A | - | NO | no deny rules |
| CC1-15-58 | Read-before-edit; a PARTIAL view read does not count; older models always need the read, newer ones may edit unread files that need no prompt. | Edit | SAME | tools/fs.py:58-68,332-336 | NO | strict rule suits Qwen |
| CC1-15-59 | `old_string` must match exactly (one whitespace char misses) and be unique, else longer context or `replace_all: true`. | Edit | SAME | tools/fs.py:346-362 | NO | |
| CC1-15-60 | A file changed on disk since the read can still be edited when old matches exactly once; the result notes other changes so Claude re-reads; otherwise re-read. | Edit | SAME | tools/fs.py:344-372 | NO | |
| CC1-15-61 | Viewing a file with a single-file Bash `cat/nl/bat/batcat/head/tail/sed -n 'X,Yp'/grep/egrep/fgrep/rg` (no pipes/redirects) counts as a read; printing none of it does not. | Edit | DIFFERENT | tools/shell.py:60-62 (_track adds any file-like name in the command to files_touched); tools/fs.py:64-65 | CHECK | harness counts any mention (e.g. `ls x.md`) as known, which is looser than Claude; tighten to the listed viewers |
| CC1-15-62 | Edit/NotebookEdit refuse non-UTF-8 files (UTF-16 LE BOM excepted for Edit) and leave them untouched; the error says to use a shell command that keeps the encoding or ask to convert. | Non-UTF-8 | SAME | tools/fs.py:338-341 | NO | no UTF-16 BOM case; error suggests python in bash |
| CC1-15-63 | Write may replace a non-UTF-8 file unless the content contains U+FFFD; saved as UTF-8. | Non-UTF-8 | SAME | tools/fs.py:295-298,309-310 | NO | |
| CC1-15-64 | Viewing a file also loads subdirectory CLAUDE.md and path-scoped rules for it. | Edit | MISSING | - | NO | no nested instruction files in /work |
| CC1-15-65 | EndConversation: last resort against sustained abuse after a warning, or on explicit demo request; locks the session; cannot be denied; not for subagents; interactive terminal only. | EndConversation | MISSING | - | NO | claude.ai-style safeguard; owner has the stop button |
| CC1-15-66 | General frustration, profanity or a bad task never qualify; harmful requests are declined, not ended. | EndConversation | N/A | - | NO | |
| CC1-15-67 | Glob/Grep are absent by default on macOS/Linux/WSL (Claude uses embedded bfs/ugrep through Bash); present on Windows or when Bash is removed or named. | Glob | DIFFERENT | tools/__init__.py:10 (grep, glob always offered); tools/shell.py:47-48 (prefer read/grep/glob over cat/find) | NO | dedicated tools suit a smaller model |
| CC1-15-68 | Glob supports `**`, brace sets; results sorted by modification time, capped at 100 with a truncation flag. | Glob | SAME | tools/fs.py:496-519 | NO | brace sets unsupported by pathlib glob |
| CC1-15-69 | Glob does not respect .gitignore by default (`CLAUDE_CODE_GLOB_NO_IGNORE=false` to respect). | Glob | DIFFERENT | tools/fs.py:506-507 (skips hidden folders) | NO | |
| CC1-15-70 | Permission is decided before the path existence check; a prompt does not mean the path exists. | Glob/Grep | N/A | - | NO | no path prompts |
| CC1-15-71 | A null byte in pattern or path returns an error asking to remove it. | Glob | MISSING | tools/fs.py:501-503 | NO | trivial; Python raises ValueError, caught as "[error] glob failed" (tools/base.py:87-88) |
| CC1-15-72 | Grep uses ripgrep regex; metacharacters need escaping (`interface\{\}`). | Grep | DIFFERENT | tools/fs.py:392,427 (Python re) | NO | told in the description |
| CC1-15-73 | A pattern/glob/type ripgrep rejects returns an error with the diagnostic (not "No files found"). | Grep | SAME | tools/fs.py:426-429 | NO | |
| CC1-15-74 | Modes: files_with_matches (default), content (file + line number; offset past last match -> "No entries at this offset"), count (per file + total covering every match even when paged). | Grep | SAME | tools/fs.py:376-377,456-484 | NO | |
| CC1-15-75 | `glob` filter and `type` language filter; `multiline: true` matches across lines. | Grep | PARTIAL | tools/fs.py:403 (glob only) | NO | no `type` or `multiline`; not needed for page text |
| CC1-15-76 | Grep respects .gitignore; pass a path directly to search an ignored file. | Grep | DIFFERENT | tools/fs.py:384-386 (skips dot folders) | NO | |
| CC1-15-77 | Grep head_limit/offset paging. | Grep | SAME | tools/fs.py:409-410,476-482 (default 100) | NO | Claude default 250 (from the live tool schema, not this page) |
| CC1-15-78 | LSP reports type errors after each edit and navigates symbols; inactive until a plugin is installed. | LSP | N/A | - | NO | code-intel plugin; not our work type |
| CC1-15-79 | Monitor deadline 5 min default, max 30 min, 10 min in `-p`; one notice at the deadline; same permission rules as Bash. | Monitor | MISSING | tools/shell.py:36 (poll wait_s max 300) | NO | poll covers it |
| CC1-15-80 | WebSocket source: text messages are events, binary -> placeholder, >1 MiB ends the watch; private/link-local/metadata hosts refused. | WebSocket | N/A | - | NO | |
| CC1-15-81 | NotebookEdit: cell-based replace (default) / insert / delete by cell_id; refuses non-UTF-8. | NotebookEdit | MISSING | - | NO | no notebook deliverables |
| CC1-15-82 | PowerShell tool: Windows native shell; deny of Bash also turns PowerShell off; exit 1 of searches benign; encoding rules. | PowerShell | N/A | - | NO | Linux sandbox only |
| CC1-15-83 | Read returns contents with line numbers; Claude always passes absolute paths. | Read | SAME | tools/fs.py:96-97,175 | NO | /work paths |
| CC1-15-84 | Empty file -> notice that it exists but is empty; offset past last line -> notice with the line count. | Read | SAME | tools/fs.py:234-242 | NO | |
| CC1-15-85 | Images (PNG, JPEG, GIF, WebP) come back as visual content, resized to the model's limits; ask for a crop for fine detail. | Read | SAME | tools/fs.py:34,215-219; tools/docs.py:299-326 (region + zoom); prompts.py:26-28 | NO | image route only (config.ui.yaml:50) |
| CC1-15-86 | Read refuses an image over 128 MB with advice to resize. | Read | MISSING | tools/docs.py:32 (8000 px per side) | NO | uploads are small |
| CC1-15-87 | PDFs: short ones whole; over 10 pages need `pages` ("1-5"), at most 20 pages per call; page renders use pdftoppm (error "pdftoppm is not installed" without it). | Read | SAME | tools/fs.py:37,152-168; tools/docs.py:44,56,344 | NO | |
| CC1-15-88 | .ipynb returns all cells with outputs; over 256 KB or the token limit -> error; over 100 MB refused. | Read | MISSING | tools/fs.py:33 | NO | no notebooks |
| CC1-15-89 | Read does not read directories; Claude lists them with `ls`. | Read | DIFFERENT | tools/fs.py:211-213 (lists up to 300 names) | NO | harmless convenience |
| CC1-15-90 | Binary extensions (.xlsx, .parquet, .heic, .zip) are refused; the error suggests a matching skill, else a script; an @-mention of such a file passes only its path. | Read | SAME | tools/fs.py:33,220-222 | NO | |
| CC1-15-91 | One Read returns at most 25,000 tokens (`CLAUDE_CODE_FILE_READ_MAX_OUTPUT_TOKENS`) and refuses a whole file over 256 KB. | Large files | SAME | config.ui.yaml:30 (25000); tools/fs.py:35,228-232 | NO | config.py:90 default 8,000 for benchmarks |
| CC1-15-92 | `allow_large: true` reads a whole file or long range in one call, sized to the room left in the context window (images/PDF/notebooks keep limits). | Large files | MISSING | tools/fs.py:187-191 | CHECK | useful when the user asks for a whole long file |
| CC1-15-93 | Whole file over the token limit -> first page + PARTIAL view notice saying how much and how to continue with offset/limit. | Large files | SAME | tools/fs.py:268-276 | NO | |
| CC1-15-94 | Whole file over 256 KB, or a ranged read over the token limit -> error advising a smaller range or Grep. | Large files | SAME | tools/fs.py:228-232,248-254 | NO | |
| CC1-15-95 | SendFeedback drafts product feedback to Anthropic, queued locally (max 3 cards/session, 10 drafts, 30-day expiry). | SendFeedback | N/A | - | NO | Anthropic product feedback |
| CC1-15-96 | Task tools are on by default only on Opus 4.7, Sonnet 4.6, Haiku 4.5 and older; on every other model, and on unrecognised model IDs (e.g. gateway names), they are left out unless opted in (`CLAUDE_CODE_ENABLE_TODO_TOOLS=1`, `--allowedTools`, `--tools`); newer models track work without a checklist and the tools cost context. | Task tool availability | DIFFERENT | tools/todo.py:3-4 (docstring says unrecognised models keep it: no longer true), tools/__init__.py:10 | CHECK | keep todo_write for Qwen (it behaves like the older models the list is for) but correct the docstring source claim |
| CC1-15-97 | Background and cloud sessions get the task tools on every model. | Task tool availability | SAME | tools/__init__.py:10 | NO | |
| CC1-15-98 | Subagents have task tools only when the session does. | Task tools in subagents | DIFFERENT | subagents.py:33 (no todo_write for subagents) | NO | subagent tasks are bounded |
| CC1-15-99 | WebFetch takes URL + prompt, converts HTML to Markdown, runs the prompt in a separate model call; lossy by design (re-fetch with a sharper prompt or curl for the raw page). | WebFetch | SAME | tools/web.py:383-389,410-424 | NO | |
| CC1-15-100 | localhost and dotless hostnames are refused before any request; the error says use curl through Bash. | WebFetch | SAME | tools/web.py:83-85 | NO | also refuses private IPs (stricter) |
| CC1-15-101 | HTTP URLs are upgraded to HTTPS. | WebFetch | SAME | tools/web.py:75-76 | NO | |
| CC1-15-102 | Up to 100,000 characters per call; a longer page's result says how much went unread. | WebFetch | SAME | config.py:226; tools/web.py:425-428 | NO | |
| CC1-15-103 | Responses cached 15 min (`CLAUDE_CODE_WEBFETCH_CACHE_TTL_MS`). | WebFetch | SAME | config.py:228 | NO | |
| CC1-15-104 | Download deadline 5 min including redirects (`CLAUDE_CODE_WEBFETCH_DEADLINE_MS`, 0 = none). | WebFetch | SAME | config.py:227 | NO | |
| CC1-15-105 | A redirect to another host is returned as text naming both URLs, not followed. | WebFetch | SAME | tools/web.py:120-125 | NO | |
| CC1-15-106 | The extraction call is retried with backoff when the API is overloaded; still failing -> error result. | WebFetch | PARTIAL | tools/web.py:418-422; llm.py:183-207 (POST retries 2x with 1 s/2 s waits) | NO | covered by the client retry |
| CC1-15-107 | Manual mode prompts per fetch (Yes / Yes and don't ask for domain / No); preapproved doc domains; explicit domain rules beat the preapproved set. | WebFetch | OWNER | tools/web.py:400-401 (Web toggle per message) | OWNER | owner keeps the Web toggle |
| CC1-15-108 | User-Agent begins `Claude-User`; Accept header prefers Markdown over HTML. | WebFetch | SAME | tools/web.py:35-36 | NO | ArcNave-User |
| CC1-15-109 | Sandboxed commands do not inherit WebFetch's preapproved domains; WebFetch never reads the sandbox allowlist. | WebFetch | SAME | config.py:57-58 (proxy_domains); tools/web.py:1-2 (outside the sandbox) | NO | separate paths |
| CC1-15-110 | `CLAUDE_CODE_DISABLE_WEB_FETCH=1` turns WebFetch off; org policy can withhold it. | WebFetch availability | SAME | config.py:222 (fetch_enabled) | NO | |
| CC1-15-111 | WebSearch returns titles and URLs only (up to 8 backend searches per call), allowed/blocked domains, then WebFetch to read. | WebSearch | OWNER | config.py:221-223 | OWNER | dropped by owner |
| CC1-15-112 | 200 WebSearch calls per interactive session (main + subagents), refill ~100/h; at the limit Claude is told to continue with what it has and say so. | Session search limit | OWNER | - | OWNER | no web_search |
| CC1-15-113 | Write creates or fully overwrites (no append/merge). | Write | SAME | tools/fs.py:285-313 | NO | |
| CC1-15-114 | Overwriting an existing file needs a prior read (older models always; partially-read files and notebooks on every model); new files need none; Bash viewing counts. | Write | SAME | tools/fs.py:300-306 | NO | |
| CC1-15-115 | For partial changes use Edit, not Write. | Write | SAME | tools/fs.py:286-287 (description) | NO | |
| CC1-15-116 | Ask "What tools do you have access to?" for the live set; the advisor is a server tool with no permission name. | Check tools | N/A | - | NO | user tip |

### Gaps (tools-reference)
- CC1-15-44 ADOPT: add `egrep` and `fgrep` to `BENIGN_EXIT1` (hooks.py:72).
- CC1-15-61 CHECK: bash "view counts as read" is looser than Claude (any file-like name in a command marks it known, tools/shell.py:60-62).
- CC1-15-96 CHECK: tools/todo.py:3-4 cites a rule the page no longer states (unrecognised models now get no task tools); keep the tool, fix the source claim.
- CC1-15-92 CHECK: `allow_large` read for a whole long file sized to the room left.
- CC1-15-34 CHECK: ask_user always closes after 600 s (Claude: open until answered unless `askUserQuestionTimeout`).
- CC1-15-28 / CC1-15-32 CHECK: fork subagents and background (non-blocking) subagents.
- CC1-15-42 CHECK: valid-output overflow preview (Claude: 2,000-char preview + file path; harness ~8K tokens head+tail + path).

## Explore the context window
URL: https://code.claude.com/docs/en/context-window.md | fetched: 2026-10-29 | raw: inv/raw/CC1/context-window.txt (75 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Explore the context window (intro) | 1 |
| What the timeline shows | 4 |
| What survives compaction | 16 |
| When your context fills up | 8 |
| Check your own session | 1 |
| Related resources | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-04-1 | The context holds instructions, files read, Claude's own replies and content never shown in the terminal. | intro | SAME | context.py:91-104 | NO | |
| CC1-04-2 | Before the first prompt: CLAUDE.md (or AGENTS.md), auto memory, MCP tool names and skill descriptions load; output style / `--append-system-prompt` may add more. | timeline | PARTIAL | context.py:91-98 (SYSTEM + skills index + memory); prompts.py:160-172 | CHECK | no project/user instruction file (see CC1-06-1) |
| CC1-04-3 | Each file read adds to context; path-scoped rules load with matching files; a PostToolUse hook can fire after each edit. | timeline | PARTIAL | orchestrator.py:620,336-348 (PostToolUse hooks) | NO | no path-scoped rules |
| CC1-04-4 | A subagent keeps large reads in its own window; only a summary and a small metadata trailer come back. | timeline | SAME | subagents.py:83-91 ("[subagent kind finished in N steps]" + final[:1500]) | NO | |
| CC1-04-5 | `/compact` replaces the conversation with a structured summary; most startup content reloads. | timeline | PARTIAL | context.py:347-377 (auto summary); no user-triggered compact route in api.py | CHECK | no manual compact |
| CC1-04-6 | Since v2.1.198 the summarisation request inherits the session's extended-thinking setting (thinking only shapes the summary). | survives compaction | DIFFERENT | context.py:367-369 (enable_thinking=False, effort low) | CHECK | summary quality on long bank-statement chats may gain from thinking; test |
| CC1-04-7 | System prompt and output style still apply after compaction. | survives compaction | SAME | context.py:91-98 (system messages are outside the rewritten history) | NO | |
| CC1-04-8 | Project-root CLAUDE.md and unscoped rules are re-injected from disk. | survives compaction | N/A | - | NO | no such files (CC1-06-1) |
| CC1-04-9 | Auto memory is re-injected from disk. | survives compaction | PARTIAL | context.py:96-97 (memory text kept, not re-read from disk) | NO | read once per session at api.py:101 |
| CC1-04-10 | Skill descriptions are rebuilt from the current skills and re-injected (v2.1.304+). | survives compaction | SAME | context.py:93-94 (skills index in the system message) | NO | not rebuilt mid-session |
| CC1-04-11 | A fresh git status snapshot is read if the session started with one. | survives compaction | N/A | - | NO | no git status in the prompt |
| CC1-04-12 | The plan written in plan mode is re-injected from disk. | survives compaction | SAME | orchestrator.py:811-812 (todo list re-attached) | NO | todo list is the plan |
| CC1-04-13 | Path-scoped rules and nested CLAUDE.md reload on demand. | survives compaction | N/A | - | NO | none exist |
| CC1-04-14 | Up to five files Claude read or edited are re-read, most recently modified first; a file over 5,000 tokens comes back as a path reference ("Referenced file"). | survives compaction | SAME | config.py:104-105; orchestrator.py:826-856 | NO | harness orders by most recently used, not mtime (orchestrator.py:837) |
| CC1-04-15 | Invoked skill bodies re-injected, capped 5,000 tokens per skill and 25,000 total; oldest dropped first; truncation keeps the start, so put key rules near the top of SKILL.md. | survives compaction | PARTIAL | orchestrator.py:41,813-822 (20,000 chars / 100,000 chars; sorted by name, stops at the cap) | ADOPT | drop the OLDEST loaded skills first, not alphabetical order; keep load order in skills_loaded |
| CC1-04-16 | Background commands and background subagents keep running; Claude is reminded which are running so it does not start duplicates. | survives compaction | SAME | orchestrator.py:826-827,858-869; prompts.py:142 | NO | |
| CC1-04-17 | Context that hooks added is summarised with the rest. | survives compaction | SAME | context.py:357-362 (system notes are summarised) | NO | |
| CC1-04-18 | SessionStart hooks matching `compact` run and their output is added. | survives compaction | MISSING | hooks.py:355-360 (PreToolUse/PostToolUse/Stop/SubagentStop only) | NO | no SessionStart event |
| CC1-04-19 | Path-scoped rules and nested CLAUDE.md enter history when triggered and are summarised away; a rule that must persist belongs in the root file. | survives compaction | N/A | - | NO | |
| CC1-04-20 | Claude Code compacts automatically near the limit; a full window does not end the session. | context fills up | SAME | context.py:379-405; config.ui.yaml:33 | NO | |
| CC1-04-21 | Idle compaction exists for a conversation left idle (see linked page). | context fills up | MISSING | - | NO | details not on this page |
| CC1-04-22 | `/compact <focus>` before a long new task keeps what the user chooses. | context fills up | MISSING | api.py routes (no compact) | CHECK | UI could send a focus to summarize_all_users |
| CC1-04-23 | `/rewind` + "Summarize from here" / "Summarize up to here" compacts part of the conversation. | context fills up | MISSING | orchestrator.py:190-211 (rewind cuts only) | NO | |
| CC1-04-24 | `/autocompact 500k` sets how full the window gets before auto-compaction. | context fills up | SAME | config.py:102-103 (auto_compact_window, reserve 33,000) | NO | config only, no per-chat command |
| CC1-04-25 | `/clear` between unrelated tasks: old conversation crowds out what is needed and costs tokens each message. | context fills up | SAME | api.py:89 (new session id = fresh context) | NO | UI "new chat" |
| CC1-04-26 | Delegate large reads to a subagent. | context fills up | SAME | subagents.py:129-133 (description says so) | NO | |
| CC1-04-27 | 1M windows exist for Fable, Sonnet 5+, Haiku 5.5, Opus 4.6+, Sonnet 4.6; compaction works the same there. | context fills up | SAME | config.ui.yaml:31 (1,048,576 served with YaRN) | NO | |
| CC1-04-28 | The compaction point depends on model and config; a gateway or custom model ID may need the window corrected. | context fills up | SAME | context.py:293-304 (served max_model_len, override auto_compact_window) | NO | |
| CC1-04-29 | `/context` gives a live breakdown by category with suggestions; `/memory` edits the loaded files. | Check your session | MISSING | - | CHECK | the UI has no context breakdown; tokens are in the receipt only (prompts.py:150-157) |

### Gaps (context-window)
- CC1-04-15 ADOPT: re-attach skills oldest-dropped-first after compaction (orchestrator.py:813-822 sorts by name).
- CC1-04-6 CHECK: compaction summary with thinking when the session has it (context.py:369 forces it off).
- CC1-04-22 CHECK: focused compact from the UI. CC1-04-29 CHECK: context breakdown view.

## Checkpointing
URL: https://code.claude.com/docs/en/checkpointing.md | fetched: 2026-10-29 | raw: inv/raw/CC1/checkpointing.txt (111 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Checkpointing (intro) | 1 |
| How checkpoints work | 1 |
| Automatic tracking | 4 |
| Rewind and summarize | 6 |
| Rewound messages can return if you exit before your next prompt | 1 |
| Rewind past a cleared conversation | 1 |
| Guide a summary | 2 |
| Common use cases | 1 |
| Limitations / Bash command changes not tracked | 2 |
| Subagent edits not restored | 1 |
| External changes not tracked | 1 |
| Messages sent mid-turn not checkpointed | 1 |
| Symlinked and hard-linked paths not restored | 1 |
| Not a replacement for version control | 1 |
| See also | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-12-1 | File edits are tracked automatically so changes can be undone. | intro | SAME | workspace.py:54-93 | NO | git per user workspace |
| CC1-12-2 | Every prompt that starts a turn creates a checkpoint of the state before it. | How checkpoints work | SAME | api.py:109; workspace.py:71-77 | NO | |
| CC1-12-3 | Snapshots are kept for the 100 most recent checkpoints in a session; older ones are pruned (each file's first snapshot kept). | Automatic tracking | DIFFERENT | workspace.py:54-61 (git history, 5,000 commits scanned) | NO | git keeps all |
| CC1-12-4 | Checkpoints are saved with the conversation, so `/rewind` works after resume. | Automatic tracking | SAME | workspace.py:79-84; orchestrator.py:173-188 | NO | |
| CC1-12-5 | Snapshots are deleted by the retention sweep about 30 days after the last one (`cleanupPeriodDays`); a rewind past that fails with "No files were restored". | Automatic tracking | DIFFERENT | - | NO | no sweep; git history kept |
| CC1-12-6 | `/rewind` or Esc twice on an empty prompt opens the rewind menu (text in the prompt: Esc twice clears it into history). | Rewind | PARTIAL | api.py:287-337 (POST /sessions/{id}/rewind) | NO | UI-side control |
| CC1-12-7 | Actions: restore code and conversation; restore conversation only; restore code only; summarize from here; summarize up to here; never mind. | Rewind | PARTIAL | api.py:309-331 (files / conversation flags) | CHECK | no summarize options |
| CC1-12-8 | Code-restore options appear only when the checkpoint has tracked file changes. | Rewind | DIFFERENT | workspace.py:76 (empty commit per message) | NO | |
| CC1-12-9 | After restoring the conversation (or summarize from here) the original prompt is put back in the input box. | Rewind | SAME | orchestrator.py:210 (returns the removed user message) | NO | UI fills the box |
| CC1-12-10 | "Summarize up to here" leaves the input empty; a "Summarized conversation" marker shows where messages were compressed. | Rewind | MISSING | - | NO | |
| CC1-12-11 | (Harness check of the restore-conversation action) a conversation-only rewind must report success. | Rewind | PARTIAL | orchestrator.py:210-211 (result has no "ok" key); api.py:330,333 (success needs out[k]["ok"]) | ADOPT | bug from code reading: a conversation-only rewind (files:false) returns 409 and skips mark_rewind; with files it still reports only files. Add "ok": True to Orchestrator.rewind's result |
| CC1-12-12 | Rewound messages can come back if you exit before the next prompt; the rewound state is saved with the next prompt. | Rewound messages return | DIFFERENT | orchestrator.py:209 (save_state right after the cut) | NO | harness saves at once |
| CC1-12-13 | After `/clear`, the rewind menu offers `/resume <id> (previous session)` until exit. | Rewind past clear | N/A | - | NO | UI keeps old chats listed |
| CC1-12-14 | Summaries do not change files; originals stay in the transcript; typed guidance can steer a summary. | Guide a summary | PARTIAL | trajectory.py:23-28 (full log kept) | NO | |
| CC1-12-15 | Summarize stays in the session; to branch use `/branch` or `--fork-session`. | Guide a summary | MISSING | - | NO | see CC1-07 |
| CC1-12-16 | Use cases: alternatives, recovery from mistakes, iteration, freeing context. | Common use cases | SAME | - | NO | |
| CC1-12-17 | Once a file was edited with file tools, later Bash changes to it are undone by rewind; files only Bash changed are not tracked. | Bash changes | DIFFERENT | workspace.py:54-55 (git covers bash changes too) | NO | harness is broader |
| CC1-12-18 | The menu counts changes per prompt to files already edited, whatever made them. | Bash changes | MISSING | - | NO | |
| CC1-12-19 | Subagent edits are usually not captured (except a foreground forked skill); use git. | Subagent edits | DIFFERENT | subagents.py:61 (same /work, so the git checkpoint covers them) | NO | |
| CC1-12-20 | External / concurrent-session edits are not tracked unless they touch the same files. | External changes | DIFFERENT | workspace.py:74-76 (`git add -A`) | NO | |
| CC1-12-21 | A message typed mid-turn has no checkpoint ("No code restore"); restore from the turn's starting prompt. | Mid-turn | N/A | - | NO | no mid-turn messages in harness |
| CC1-12-22 | Symlinked and hard-linked paths are skipped on restore with "Restored the code, but skipped N files". | Symlinks | DIFFERENT | workspace.py:46-52 (git read-tree) | NO | |
| CC1-12-23 | Checkpoints are session-level recovery, not a replacement for git. | Not version control | SAME | workspace.py:1-2 | NO | |

### Gaps (checkpointing)
- CC1-12-11 ADOPT (bug): conversation-only rewind returns 409; Orchestrator.rewind result lacks `ok`.
- CC1-12-7 CHECK: summarize-from/up-to-here rewind options.

## How Claude Code works
URL: https://code.claude.com/docs/en/how-claude-code-works.md | fetched: 2026-10-29 | raw: inv/raw/CC1/how-claude-code-works.txt (232 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| How Claude Code works (intro) | 1 |
| The agentic loop | 4 |
| Models | 2 |
| Tools | 4 |
| What Claude can access | 6 |
| Environments and interfaces / Execution environments / Interfaces | 1 |
| Work with sessions | 3 |
| Work across branches | 2 |
| Resume or fork sessions | 2 |
| The context window | 2 |
| Context Claude Code adds on its own | 4 |
| When context fills up | 4 |
| Manage context with skills and subagents | 3 |
| Stay safe with checkpoints and permissions | 1 |
| Undo changes with checkpoints | 3 |
| Control what Claude can do | 3 |
| Work effectively with Claude Code | 0 (pointer to best practices) |
| Ask Claude Code for help | 2 |
| It's a conversation | 1 |
| Interrupt and steer | 2 |
| Delegate, don't dictate | 1 |
| What's next | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-01-1 | Claude Code is a general command-line agent: docs, builds, file search, research, not only coding. | intro | SAME | prompts.py:32-35 | NO | |
| CC1-01-2 | The loop has three blended phases: gather context, take action, verify results; tools are used throughout. | agentic loop | SAME | prompts.py:48-73 (working_method + grounding "check the work once at the end") | NO | |
| CC1-01-3 | The loop adapts: a question may only gather context; a fix cycles all phases; Claude decides each step from the last result and course-corrects. | agentic loop | SAME | orchestrator.py:457-534 (model decides tool or final each turn); config.ui.yaml:6-7 | NO | |
| CC1-01-4 | The user can interrupt at any point to steer. | agentic loop | PARTIAL | api.py:340-346 (stop button cancels the run) | CHECK | no steer-without-stop (see CC1-01-36) |
| CC1-01-5 | The harness is the layer around the model that provides the tools and manages the context. | agentic loop | SAME | orchestrator.py:1-11 | NO | |
| CC1-01-6 | For complex tasks the model breaks work into steps, executes and adjusts. | Models | SAME | prompts.py:50-51 (short plan, re-plan only on failure) | NO | |
| CC1-01-7 | Several models with tradeoffs; switch with `/model` or `--model`. | Models | PARTIAL | config.py:28 (one served model); config.py:120-125 (effort profiles chosen per message) | NO | single local model by design |
| CC1-01-8 | Without tools the model only writes text; each tool result feeds the next decision. | Tools | SAME | orchestrator.py:535-644 | NO | |
| CC1-01-9 | Built-in tool categories: file operations, search, execution, web, code intelligence; plus subagents, questions, orchestration. | Tools | PARTIAL | tools/__init__.py:10-12 | NO | no code intelligence (LSP); web = web_fetch only (owner) |
| CC1-01-10 | Worked example: run tests, read the error, search, read, edit, re-run to verify. | Tools | SAME | prompts.py:69-70 (check against each part of the request) | NO | |
| CC1-01-11 | Extensions (skills, MCP, hooks, subagents) form a layer on the core loop. | Tools | PARTIAL | skills.py; hooks.py:355; subagents.py | NO | no MCP |
| CC1-01-12 | Access: project files (elsewhere with permission), the terminal, git state. | What Claude can access | PARTIAL | sandbox.py:260-278 (/work only); prompts.py:38-42 | NO | sandbox boundary by design |
| CC1-01-13 | CLAUDE.md (or AGENTS.md) carries project instructions every session. | What Claude can access | MISSING | context.py:91-98 (no instruction file) | CHECK | per-user custom instructions would be the chat-UI equivalent (see CC1-06-1) |
| CC1-01-14 | Auto memory: the first 200 lines or 25KB of MEMORY.md (whichever first) load at session start. | What Claude can access | DIFFERENT | memory.py:21 (MAX_INJECT = 2000 chars); memory.py:40-42 | CHECK | 2,000 chars is about 1/12 of Claude's 25KB |
| CC1-01-15 | Extensions configured: MCP servers, skills, subagents, Claude in Chrome. | What Claude can access | PARTIAL | tools/browser.py:36 (check_page) | NO | |
| CC1-01-16 | Because it sees the whole project it searches, reads several files, makes coordinated edits, tests, and commits only if asked. | What Claude can access | SAME | prompts.py:54-55 | NO | |
| CC1-01-17 | Commits only when asked. | What Claude can access | SAME | workspace.py:35-38 (harness commits, not the model) | NO | |
| CC1-01-18 | The loop and tools are identical across local, cloud and Remote Control; only where code runs and the interface change. | Environments | SAME | api.py (one Orchestrator for UI and queue) | NO | |
| CC1-01-19 | Every message, tool use and result is written to a plaintext JSONL transcript, enabling rewind, resume, fork. | Work with sessions | SAME | trajectory.py:14-28; orchestrator.py:159-171 | NO | |
| CC1-01-20 | Before code changes, affected files are snapshotted. | Work with sessions | SAME | api.py:109 | NO | per message, not per edit |
| CC1-01-21 | Sessions are independent: each new one starts fresh; memory and CLAUDE.md carry knowledge across. | Work with sessions | SAME | api.py:96-106; memory.py:40-42 | NO | |
| CC1-01-22 | A session is tied to its directory; `/resume` lists the current worktree first. | Across branches | SAME | api.py:94 (workspace per user) | NO | |
| CC1-01-23 | Switching branches changes the files Claude sees, not the conversation. | Across branches | N/A | - | NO | no branches in /work |
| CC1-01-24 | Resume (`--continue`/`--resume`) keeps the session ID and appends. | Resume or fork | SAME | api.py:104-105 (load_state) | NO | |
| CC1-01-25 | Fork (`--fork-session`, `/branch`) copies history into a new session ID. | Resume or fork | MISSING | - | NO | see CC1-07 |
| CC1-01-26 | Context holds history, file contents, outputs, CLAUDE.md, memory, skills, system instructions; early instructions can be lost after compaction, so put persistent rules in CLAUDE.md. | The context window | PARTIAL | context.py:347-377 (user messages kept verbatim) | NO | |
| CC1-01-27 | Run `/context` to see what uses space. | The context window | MISSING | - | CHECK | same as CC1-04-29 |
| CC1-01-28 | Claude Code adds its own context: CLAUDE.md, output-style instructions, the git attribution lines. | Context added | PARTIAL | prompts.py:44-45 (bracketed harness notes explained to the model) | NO | |
| CC1-01-29 | It adds a note when a file Claude read earlier changes on disk. | Context added | MISSING | tools/fs.py:344-372 (detected only when edit runs) | ADOPT | a file the user replaces (re-upload) or a script rewrites goes unnoticed until an edit; add a "[Harness note] <path> changed since you read it" at the next step for files in files_read whose stamp changed |
| CC1-01-30 | `attribution` and `includeGitInstructions: false` change or remove the commit/PR lines. | Context added | N/A | - | NO | no git instructions |
| CC1-01-31 | Near the limit the conversation is summarised; the summary keeps requests and key code snippets; early detailed instructions may be lost. | When context fills up | SAME | context.py:347-377; prompts.py:106-114 | NO | |
| CC1-01-32 | A "Compact Instructions" section in CLAUDE.md or `/compact <focus>` controls what is kept. | When context fills up | MISSING | - | CHECK | see CC1-04-22 |
| CC1-01-33 | If one huge output refills the context after each summary, auto-compaction stops after a few attempts with a thrashing error instead of looping. | When context fills up | SAME | context.py:32,35-37,398-403 (3 in a row freeing <10%) | NO | |
| CC1-01-34 | MCP tool definitions are deferred and loaded by tool search; only names and server instructions use context. | When context fills up | N/A | - | NO | no MCP |
| CC1-01-35 | Skills load on demand: descriptions at start, body when used; `disable-model-invocation: true` / `skillOverrides` keep descriptions out. | Skills and subagents | PARTIAL | prompts.py:160-166; tools/skill.py:27-50 | NO | no per-skill hide flag; 9 skills |
| CC1-01-36 | A subagent starts fresh (a fork copies the conversation); its tool calls stay out of the parent; the parent gets a summary. | Skills and subagents | PARTIAL | subagents.py:62-91 | NO | no fork (CC1-15-28) |
| CC1-01-37 | Two safety mechanisms: checkpoints undo file changes; permissions limit what runs without asking. | Checkpoints and permissions | SAME | workspace.py:71-93; approvals.py:58-110 | NO | |
| CC1-01-38 | Before editing a file Claude snapshots it; Esc twice rewinds; or ask Claude to undo. | Undo changes | SAME | api.py:109,287 | NO | |
| CC1-01-39 | Checkpoints are separate from git and survive resume; they cover files only; restores skip symlinks/hard links. | Undo changes | DIFFERENT | workspace.py:54-93 (git based) | NO | |
| CC1-01-40 | Remote actions (databases, APIs, deployments) cannot be checkpointed; permission mode and rules control them. | Undo changes | SAME | prompts.py:75-80; config.py:238-240 | NO | |
| CC1-01-41 | Permission modes: Auto (classifier blocks risky actions; default start mode from v2.1.283), Manual, Accept edits, Plan. | Control what Claude can do | PARTIAL | approvals.py:1-7 (interactive / auto_allow / deny_all) | NO | CC2 covers modes |
| CC1-01-42 | Trusted commands can be pre-allowed in `.claude/settings.json`, scoped from org to personal. | Control what Claude can do | PARTIAL | config.py:238-241 | NO | |
| CC1-01-43 | Plan mode explores and proposes a plan without editing source files. | Control what Claude can do | PARTIAL | orchestrator.py:438-445 (plan preview, no tools) | NO | off in UI by owner choice |
| CC1-01-44 | Ask Claude Code how to use itself; `/init` makes a starter CLAUDE.md; `/doctor` checks setup. | Ask for help | PARTIAL | api.py:377 (/health) | NO | |
| CC1-01-45 | It is a conversation: start with what you want, then refine; iterate instead of starting over. | It's a conversation | SAME | orchestrator.py:255-258 (follow_up keeps context) | NO | |
| CC1-01-46 | Esc stops at once (running tool call cancelled), then queued messages are sent. | Interrupt and steer | SAME | api.py:340-346; orchestrator.py:238-240 (state saved on cancel) | NO | |
| CC1-01-47 | A correction typed while Claude works is queued and read as soon as the running tool calls finish, inside the same turn, before the next step. | Interrupt and steer | MISSING | api.py:81-109 (one run per request) | CHECK | mid-run steering would need a queue the loop drains between steps |
| CC1-01-48 | Delegate, don't dictate: give context and direction; no need to name files or commands. | Delegate | SAME | - | NO | user guidance |

### Gaps (how-claude-code-works)
- CC1-01-29 ADOPT: note to the model when a file it read changed on disk (system reminder behaviour).
- CC1-01-14 CHECK: memory injection cap 2,000 chars vs Claude's 200 lines / 25KB.
- CC1-01-47 CHECK: queue a user message mid-run and deliver it between steps.
- CC1-01-13 CHECK: per-user/project instruction file (CLAUDE.md equivalent).

## How Claude remembers your project (memory)
URL: https://code.claude.com/docs/en/memory.md | fetched: 2026-10-29 | raw: inv/raw/CC1/memory.txt (664 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| How Claude remembers your project (intro) | 2 |
| CLAUDE.md vs auto memory | 4 |
| CLAUDE.md files | 1 |
| When to add to CLAUDE.md | 2 |
| Choose where to put CLAUDE.md files | 2 |
| Set up a project CLAUDE.md | 2 |
| Write effective instructions | 4 |
| Audit your instruction files | 1 |
| Import additional files | 4 |
| How CLAUDE.md files load | 4 |
| Load from additional directories | 1 |
| Organize rules with `.claude/rules/` / Set up rules | 2 |
| Path-specific rules | 4 |
| Rule frontmatter reference | 2 |
| Share rules across projects with symlinks | 1 |
| User-level rules | 1 |
| Manage CLAUDE.md for large teams / Deploy organization-wide CLAUDE.md / Exclude specific CLAUDE.md files | 2 |
| AGENTS.md / When Claude Code reads AGENTS.md / Choose which instruction files load / When AGENTS.md support is unavailable / Where AGENTS.md differs / Remove an earlier workaround / Share one file / Migrate instructions | 2 |
| Auto memory | 4 |
| Enable or disable auto memory | 1 |
| Storage location | 3 |
| How it works | 6 |
| Audit and edit your memory | 1 |
| View and edit with `/memory` | 2 |
| Troubleshoot memory issues / Claude isn't following my CLAUDE.md | 3 |
| My AGENTS.md isn't loading | 0 (AGENTS.md product steps) |
| I don't know what auto memory saved | 1 |
| My CLAUDE.md is too large | 2 |
| Claude ignores the end of my subdirectory CLAUDE.md | 1 |
| Instructions seem lost after `/compact` | 1 |
| Related resources | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-06-1 | Two cross-session mechanisms: CLAUDE.md (instructions the user writes) and auto memory (notes Claude writes from corrections and preferences). | intro | PARTIAL | memory.py:1-9 (per-user MEMORY.md + session notes); no instruction file | CHECK | the chat UI has no user-written instruction file; claude.ai's equivalent is project / custom instructions (APP cluster) |
| CC1-06-2 | Both load at the start of every conversation; they are context, not enforced configuration; to block an action use a PreToolUse hook. | CLAUDE.md vs auto memory | SAME | context.py:96-97; hooks.py:355 (PreToolUse blocks) | NO | |
| CC1-06-3 | More specific and concise instructions are followed more consistently. | CLAUDE.md vs auto memory | SAME | prompts.py:1-6 (rules with reasons) | NO | |
| CC1-06-4 | Auto memory scope: per repository, shared across worktrees; first 200 lines or 25KB loaded. | CLAUDE.md vs auto memory | DIFFERENT | memory.py:21,34 (per user, 2,000 chars) | CHECK | see CC1-01-14 |
| CC1-06-5 | Subagents can keep their own auto memory. | CLAUDE.md vs auto memory | DIFFERENT | subagents.py:1-3 ("no memory tools"); subagents.py:62 (no memory_text) | NO | |
| CC1-06-6 | Add to CLAUDE.md when Claude repeats a mistake, review catches missing knowledge, you repeat a correction, or a newcomer would need it. | When to add | N/A | - | NO | user guidance |
| CC1-06-7 | Keep it to facts for every session; multi-step procedures or part-specific rules go to a skill or path rule. | When to add | SAME | skills/*/SKILL.md (procedures in skills) | NO | |
| CC1-06-8 | Locations in load order: managed policy, user `~/.claude/CLAUDE.md`, project `./CLAUDE.md` or `./.claude/CLAUDE.md`, local `./CLAUDE.local.md`; broader first so project text comes later. | Choose where | MISSING | - | NO | single-tenant chat; see CC1-06-1 |
| CC1-06-9 | Files above the working dir load at launch; subdirectory files load on demand. | Choose where | N/A | - | NO | |
| CC1-06-10 | `/init` drafts a CLAUDE.md from the codebase and suggests improvements if one exists; `CLAUDE_CODE_NEW_INIT=1` gives a multi-phase flow with a subagent and a proposal before writing. | Set up | N/A | - | NO | coding projects |
| CC1-06-11 | Confirm loading with `/context` under Memory files. | Set up | MISSING | - | NO | |
| CC1-06-12 | Write verifiable instructions ("Use 2-space indentation", not "format properly"). | Write effective instructions | SAME | prompts.py:48-60 (concrete steps) | NO | |
| CC1-06-13 | Target under 200 lines per CLAUDE.md; longer files cost context and reduce adherence; imports do not reduce cost. | Write effective instructions | SAME | prompts.py:32-96 (SYSTEM ~65 lines) | NO | |
| CC1-06-14 | Group instructions under headers and bullets. | Write effective instructions | SAME | prompts.py:32-96 (XML sections + bullets) | NO | |
| CC1-06-15 | Contradicting instructions make Claude pick one arbitrarily; review periodically. | Write effective instructions | SAME | - | NO | process rule; SYSTEM vs SKILL.md conflicts are checked by hand |
| CC1-06-16 | `/doctor prompt-audit` finds outdated (older-model) instructions, missing files/commands and contradictions, and proposes edits without changing files. | Audit | MISSING | - | NO | could be a manual review step |
| CC1-06-17 | `@path` imports, relative to the importing file, max depth four hops; escape spaces with backslashes; quoted paths are not imported; code spans/blocks are skipped. | Import additional files | N/A | - | NO | no instruction files |
| CC1-06-18 | CLAUDE.local.md for private per-project preferences (gitignored). | Import additional files | N/A | - | NO | |
| CC1-06-19 | Imports outside the working dir show a one-time approval dialog (declined = stay disabled); user-scope files are trusted. | Import additional files | N/A | - | NO | |
| CC1-06-20 | Cowork sessions skip user-scope imports outside the working dir and symlinked user files. | Import additional files | N/A | - | NO | |
| CC1-06-21 | CLAUDE.md and CLAUDE.local.md from the working dir and every parent are concatenated, root first, local after main at each level. | How files load | N/A | - | NO | |
| CC1-06-22 | Subdirectory CLAUDE.md files load when Claude reads, writes or edits a file there (a counting Bash view included). | How files load | N/A | - | NO | |
| CC1-06-23 | `claudeMdExcludes` skips other teams' files in monorepos (globs on absolute paths; arrays merge across layers; managed file cannot be excluded). | How files load | N/A | - | NO | |
| CC1-06-24 | Block-level HTML comments are stripped before injection (kept in code blocks and in direct Reads). | How files load | MISSING | skills.py:269-272 (SKILL.md body sent as written) | ADOPT | strip `<!-- -->` maintainer comments from SKILL.md bodies and memory before injection: free tokens, proven pattern |
| CC1-06-25 | `--add-dir` dirs do not load CLAUDE.md unless `CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD=1`. | Additional directories | N/A | - | NO | |
| CC1-06-26 | `.claude/rules/*.md` (recursive) hold one topic per file; rules without `paths` load at launch with `.claude/CLAUDE.md` priority. | Set up rules | N/A | - | NO | |
| CC1-06-27 | Rules are skipped when `project` is excluded from `--setting-sources`. | Set up rules | N/A | - | NO | |
| CC1-06-28 | `paths:` frontmatter scopes a rule; it loads when Read/Write/Edit (or a counting Bash view) touches a matching file, also via symlinked paths. | Path-specific rules | MISSING | - | NO | document types already route through skills |
| CC1-06-29 | Patterns are relative to the rule's base dir (project: the folder holding `.claude`; user: the primary working dir). | Path-specific rules | N/A | - | NO | |
| CC1-06-30 | Brace expansion; one rule's paths share a budget of 1,000 expanded patterns and 4 MiB; over budget = used unexpanded. | Path-specific rules | N/A | - | NO | |
| CC1-06-31 | A `[` that is not a valid bracket expression makes that pattern match nothing; escape as `\[`. | Path-specific rules | N/A | - | NO | |
| CC1-06-32 | `paths` is the only frontmatter field read (list or comma string); frontmatter removed before loading. | Rule frontmatter | SAME | skills.py:269-272 (SKILL.md frontmatter removed before the body is sent) | NO | analogous |
| CC1-06-33 | Unparseable YAML: the frontmatter is ignored and the rule loads as unscoped; `claude --debug` shows the error. | Rule frontmatter | PARTIAL | skills.py:275-293 (flat parser, no error report) | NO | |
| CC1-06-34 | `.claude/rules/` supports symlinks (cycles handled); external targets need the import approval; network-path links (UNC, /net, /Network) never load. | Symlinks | N/A | - | NO | |
| CC1-06-35 | `~/.claude/rules/` apply to every project and load before project rules; neither overrides; keep them consistent. | User-level rules | N/A | - | NO | |
| CC1-06-36 | Managed CLAUDE.md (or `claudeMd` in managed settings) loads first and cannot be excluded; use settings (`permissions.deny`, `sandbox.enabled`) for enforcement and CLAUDE.md for behaviour. | Large teams | SAME | config.py:6-7 ("every policy knob lives here, not inside the model prompt") | NO | same split |
| CC1-06-37 | Settings rules are enforced by the client; CLAUDE.md shapes behaviour but is not enforcement. | Large teams | SAME | approvals.py:66-88; hooks.py | NO | |
| CC1-06-38 | AGENTS.md is read when no CLAUDE.md/CLAUDE.local.md exists in the working dir or above (default `claude-md-or-agents-md`; other values `claude-md-and-agents-md`, `claude-md`, `managed-only`); not read: AGENTS.local.md, AGENTS.override.md, `.agents/`. | AGENTS.md | N/A | - | NO | repository convention |
| CC1-06-39 | `/import` and `/init` migrate other tools' instruction files. | Migrate | N/A | - | NO | |
| CC1-06-40 | Auto memory note types: `user` (role, expertise, preferences), `feedback` (corrections and confirmed approaches), `project` (work, deadlines, decisions not derivable), `reference` (where outside info lives), recorded as a `type` frontmatter field. | Auto memory | PARTIAL | memory.py:13-17 (CONSOLIDATE_SYSTEM keeps facts, preferences, projects); memory.py:49-52 | CHECK | no types; feedback (user corrections) is the most valuable kind and is not singled out |
| CC1-06-41 | Claude skips what it can derive from the code (architecture, paths, debug fixes) and what CLAUDE.md already says. | Auto memory | PARTIAL | memory.py:17 (drops one-off task details) | NO | |
| CC1-06-42 | Claude does not save every session; it saves only what would help a future conversation. | Auto memory | DIFFERENT | api.py:156,162 (a note for every session); memory.py:60-78 (consolidated later) | NO | consolidation filters later |
| CC1-06-43 | Claude itself writes memory during the session (e.g. "remember that ..." goes to auto memory). | Auto memory / `/memory` | MISSING | tools/__init__.py:10-12 (no memory tool); api.py:362-368 (POST /memory from the UI) | CHECK | the model cannot save a correction itself; user claims must stay tagged "(user claim)" (memory.py:7-9) |
| CC1-06-44 | Auto memory on by default locally; toggle in `/memory` (`autoMemoryEnabled`), per-project setting, or `CLAUDE_CODE_DISABLE_AUTO_MEMORY=1`; background/child sessions cannot turn it back on. | Enable or disable | MISSING | - | NO | no off switch for a user |
| CC1-06-45 | Storage `~/.claude/projects/<project>/memory/` (from the git repo, shared by worktrees); `CLAUDE_CODE_PROJECT_DIR_NAME`; `autoMemoryDirectory` (absolute or `~/`), trusted like hooks; `blockReadsOutsideWorkingDirectories` blocks repo-chosen dirs. | Storage location | DIFFERENT | config.py:134 (data/memory/<user>) | NO | per user |
| CC1-06-46 | The directory holds a `MEMORY.md` index (one line per memory) plus one topic file per memory; Claude uses the index to find them. | Storage location | DIFFERENT | memory.py:3-5 (MEMORY.md facts + sessions/*.md notes) | CHECK | index + topic files keeps the injected part small while allowing more memory |
| CC1-06-47 | Memory is machine-local and excluded from the transcript retention sweep (stays until edited or deleted). | Storage location | SAME | memory.py:31-38 (git-tracked folder, no sweep) | NO | |
| CC1-06-48 | Only the first 200 lines or 25KB of MEMORY.md load at start; Claude keeps it concise by moving detail to topic files. | How it works | DIFFERENT | memory.py:40-42 (first 2,000 chars) | CHECK | |
| CC1-06-49 | After a write to MEMORY.md the harness measures it: near a limit -> reminder to shorten (one line per entry, move detail, merge stale); over -> the write succeeds but an error says to rewrite the index. | How it works | PARTIAL | memory.py:13,74 (consolidate keeps under 2,000 chars; >4,000 rejected) | NO | |
| CC1-06-50 | CLAUDE.md files load whole up to 4 MiB (a larger file is skipped entirely). | How it works | N/A | - | NO | |
| CC1-06-51 | Topic files are not loaded at start; Claude reads them on demand with its file tools. | How it works | MISSING | - | NO | goes with CC1-06-46 |
| CC1-06-52 | Main-conversation memory is not loaded into subagents (except forks); a subagent's own memory is separate. | How it works | SAME | subagents.py:62-66 (no memory_text passed) | NO | |
| CC1-06-53 | Memory file writes with frontmatter get a `modified` ISO 8601 timestamp so staleness is visible. | How it works | MISSING | memory.py:49-52 (no date on facts) | ADOPT | add the date to each remembered line so the model can judge how current it is |
| CC1-06-54 | Memory files are plain markdown the user can edit or delete; `/memory` browses them. | Audit and edit | SAME | api.py:357-368 (GET/POST /memory, forget) | NO | |
| CC1-06-55 | `/memory` lists all instruction and memory files (creating missing ones on open) and toggles auto memory. | View and edit | PARTIAL | api.py:357-368 | NO | |
| CC1-06-56 | "Remember X" goes to auto memory; "add this to CLAUDE.md" goes to the instruction file. | View and edit | MISSING | - | CHECK | same as CC1-06-43 |
| CC1-06-57 | CLAUDE.md is delivered as a user message after the system prompt, with no guarantee of strict compliance. | Troubleshoot | DIFFERENT | context.py:96-97 (memory is a second system message) | NO | |
| CC1-06-58 | Debug: check the loaded list, make instructions specific, remove conflicts, check competition with built-in guidance; must-run steps belong in hooks; system-level text via `--append-system-prompt`. | Troubleshoot | SAME | hooks.py:355-443 | NO | |
| CC1-06-59 | `InstructionsLoaded` hook logs which files load and why. | Troubleshoot | MISSING | - | NO | |
| CC1-06-60 | Browse the auto-memory folder via `/memory` to see what was saved. | I don't know what auto memory saved | SAME | api.py:357-359 | NO | |
| CC1-06-61 | Over 200 lines costs adherence; a startup and `/status` warning when one file is over the recommended length or files add up past a combined limit. | Too large | MISSING | - | NO | |
| CC1-06-62 | `/doctor` proposes trims: cut what is derivable (layouts, dependency lists, architecture), keep pitfalls, rationale, non-default conventions. | Too large | SAME | prompts.py:1-6 (SYSTEM keeps rules with reasons) | NO | principle followed |
| CC1-06-63 | On-demand files over a per-file limit are cut, ending with a note to Read the rest: 40,000 chars at 200K context; 1M context: 200,000 chars (Opus 4.6 / Sonnet 4.6), 150,000 on later models. | Subdirectory file cut | PARTIAL | orchestrator.py:41 (re-attached skills cut at 20,000 chars, no "read the rest" note) | ADOPT | when a re-attached skill is cut, end it with a note that the full file is /work/.skills/<name>/SKILL.md |
| CC1-06-64 | Project-root CLAUDE.md survives `/compact` (re-read from disk); conversation-only instructions are lost, so move them to CLAUDE.md. | Lost after compact | PARTIAL | context.py:351-374 (every user message kept verbatim) | NO | harness keeps the user's own instructions instead |

### Gaps (memory)
- CC1-06-24 ADOPT: strip HTML comments from SKILL.md bodies before injection.
- CC1-06-53 ADOPT: date stamp on remembered facts.
- CC1-06-63 ADOPT: cut re-attached skills with a "read the rest at <path>" note.
- CC1-06-43 / CC1-06-56 CHECK: let the model save a memory during the chat (with the user-claim tag kept).
- CC1-06-46 / CC1-06-48 CHECK: index + topic files and a larger load cap (Claude 200 lines / 25KB vs 2,000 chars).
- CC1-06-40 CHECK: memory note types, especially `feedback` (user corrections).
- CC1-06-1 CHECK: a user-written instruction file for the chat UI.

## Best practices for Claude Code
URL: https://code.claude.com/docs/en/best-practices.md | fetched: 2026-10-29 | raw: inv/raw/CC1/best-practices.txt (634 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Best practices (intro) | 6 |
| Deterministic and non-deterministic instructions | 4 |
| Tell Claude what it can't see | 2 |
| Write a specific prompt | 5 |
| Brainstorm with Claude first | 2 |
| Keep CLAUDE.md short | 4 |
| Scope rules to one part of the codebase | 1 |
| Put team procedures in skills | 3 |
| Connect the tools Claude needs | 2 |
| Give Claude a check to run | 5 |
| Review against your spec | 1 |
| Enforce the check with a Stop hook | 2 |
| Enforce the rules that can't have exceptions | 1 |
| Enforce steps with hooks | 3 |
| Limit access with permission rules and the sandbox | 4 |
| Choose who a rule applies to | 2 |
| Change a default | 2 |
| Change the permission mode | 5 |
| Change the model and effort | 5 |
| Know what subagents cost | 7 |
| Keep cost and context down | 5 |
| Steer the session | 5 |
| Let Claude run without you | 2 |
| Run Claude from a script | 3 |
| Start runs on a schedule or an event | 2 |
| Run sessions in parallel | 3 |
| What you can stop doing | 7 |
| Related resources | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-09-1 | A first plain prompt in a fresh session should already do the right thing with no setup. | intro | SAME | config.ui.yaml:6-7 (tools on every call, model decides) | NO | |
| CC1-09-2 | Defaults: auto mode, delegation to subagents with check-ins only when needed, automatic compaction. | intro | PARTIAL | config.ui.yaml:33 (auto_compact); subagents.py:129 | NO | no auto mode classifier |
| CC1-09-3 | Failure: Claude built the wrong thing / rediscovers facts each session -> missing information it cannot read. | intro | SAME | memory.py; tools/user.py:72 | NO | diagnosis guide |
| CC1-09-4 | Failure: "done" but not done -> it had no check to run. | intro | SAME | prompts.py:69-70 | NO | |
| CC1-09-5 | Failure: did a forbidden thing / skipped a required step -> a prompt cannot guarantee it; enforce. | intro | SAME | approvals.py; hooks.py:355 | NO | |
| CC1-09-6 | Failure: right but too costly in time/tokens/prompts -> change a default. | intro | SAME | config.py:120-125 | NO | |
| CC1-09-7 | Instructions are non-deterministic (prompt, CLAUDE.md, skills: the model decides) or deterministic (hooks, deny rules, managed settings: the harness enforces every time). | Deterministic vs not | SAME | config.py:6-7; orchestrator.py:1-5 | NO | design matches |
| CC1-09-8 | Pairs: what to do (prompt vs hooks); what it can touch (classifier vs deny/sandbox); when done (evidence request, /goal, /code-review vs tests, Stop hook, CI); spend (effort vs `--max-turns`/`--max-budget-usd`); last word (summary vs branch protection / approver). | Deterministic vs not | SAME | hooks.py:140-188 (budget caps); orchestrator.py:350-364 (Stop hook); sandbox.py | NO | |
| CC1-09-9 | Mostly let Claude decide; current models judge whether a guideline fits better than a rule written in advance. | Deterministic vs not | SAME | prompts.py:92-95 (fallback) | NO | |
| CC1-09-10 | If emphasis keeps being added and the line is still missed, it belongs in a hook; hooks for mere preferences should be deleted. | Deterministic vs not | SAME | prompts.py:3-4 (calm wording) | NO | |
| CC1-09-11 | Only write down what Claude cannot find by reading, or would rediscover every session. | Tell Claude | SAME | prompts.py:1-6 | NO | |
| CC1-09-12 | Test before writing something down: could it find it by reading, and would it look? Both yes -> leave it out. | Tell Claude | SAME | - | NO | authoring rule for SYSTEM/skills |
| CC1-09-13 | A specific prompt names the file, the symptom and what "fixed" looks like; state preferences between two reasonable approaches. | Specific prompt | N/A | - | NO | user guidance |
| CC1-09-14 | Hand over what you have: @file, a pasted image, piped command output. | Specific prompt | SAME | api.py:118-126 (attachments as [Attached] before the question) | NO | |
| CC1-09-15 | "think step by step" / "be thorough" are plain text; effort is the control and wording cannot lift it. | Specific prompt | SAME | config.py:120-125; api.py:90 (effort per message) | NO | |
| CC1-09-16 | "be ambitious" helps: Claude otherwise builds the smallest thing that satisfies the request. | Specific prompt | N/A | - | NO | user phrase |
| CC1-09-17 | A vague exploratory prompt is fine; expect more corrections. | Specific prompt | N/A | - | NO | |
| CC1-09-18 | When unsure, ask Claude to interview you (multiple-choice questions) until it can write a spec, then build from it in a fresh session. | Brainstorm | SAME | tools/user.py:72-91 (1-4 questions, 2-4 options) | NO | |
| CC1-09-19 | The spec file is the definition of done and the reviewer's reference. | Brainstorm | N/A | - | NO | |
| CC1-09-20 | CLAUDE.md loads every session, so every line costs attention on every task; keep only what cannot be worked out. | Keep CLAUDE.md short | SAME | prompts.py:5-6 (tool procedure in tool descriptions, not SYSTEM) | NO | |
| CC1-09-21 | Good contents: how to confirm work (exact test/typecheck/lint commands), misleading places, decisions not in the repo, anything corrected twice. | Keep CLAUDE.md short | N/A | - | NO | repo authoring |
| CC1-09-22 | Knowing the command lets Claude check itself; enforcing it is a Stop hook's job. | Keep CLAUDE.md short | SAME | orchestrator.py:350-364 | NO | |
| CC1-09-23 | Adding IMPORTANT will not fix an ignored line: the file is too long or the rule needs a hook. | Keep CLAUDE.md short | SAME | prompts.py:3-4 | NO | |
| CC1-09-24 | Part-specific rules go in `.claude/rules/` with `paths:`. | Scope rules | N/A | - | NO | |
| CC1-09-25 | Team procedures go in skills: name + description always visible, body read only when needed, lighter than CLAUDE.md. | Skills | SAME | prompts.py:160-166; tools/skill.py:27 | NO | |
| CC1-09-26 | Skills too: only what Claude cannot find on its own. | Skills | SAME | - | NO | authoring rule |
| CC1-09-27 | Side-effect workflows get `disable-model-invocation: true` so only the user starts them. | Skills | MISSING | skills.py:310-323 (no such field) | NO | no side-effect skills today |
| CC1-09-28 | Prefer an existing CLI for other systems (`--help` is enough); MCP for systems without one. | Connect tools | N/A | - | NO | offline |
| CC1-09-29 | Connected MCP servers add names and instructions even unused; turn off unneeded ones. | Connect tools | N/A | - | NO | |
| CC1-09-30 | Claude stops when work looks done; give it a pass/fail check so it closes the loop itself. | Check to run | SAME | prompts.py:69-70; skills/*/SKILL.md checks | NO | |
| CC1-09-31 | Checks: a test file, exit code, linter, a fixture diff, a browser screenshot next to the mockup. | Check to run | SAME | tools/browser.py:36 (check_page) | NO | |
| CC1-09-32 | Strictness ladder: in the prompt; `/goal` (separate model checks after each turn); Stop hook (exit 2 sends Claude back); an independent reviewer. | Check to run | PARTIAL | orchestrator.py:350-364 (Stop hook); config.ui.yaml:71 (completion_gate off) | NO | /goal see CC1-24 |
| CC1-09-33 | Ask for evidence: the command run and its output, or the screenshot; "all tests pass" alone says little. | Check to run | DIFFERENT | prompts.py:86 ("no 'verified with Python', no self-corrections") | CHECK | the final-answer rule removes evidence the user could read; consider allowing a short "how this was checked" line |
| CC1-09-34 | `/verify` builds and runs the app and looks at the result. | Check to run | PARTIAL | tools/browser.py:36 | NO | |
| CC1-09-35 | A spec review: subagent checks every requirement and edge-case test; report correctness gaps and skip style (a reviewer always finds something; fixing every finding over-builds). | Review against spec | PARTIAL | subagents.py:27-30 (checker: "list each problem") | ADOPT | add "report only problems that affect correctness; skip style" to the checker prompt |
| CC1-09-36 | Stop hook example: exit 2 blocks the stop; stderr is the reason sent back. | Stop hook | SAME | hooks.py:355-360,420-423; orchestrator.py:350-364 | NO | |
| CC1-09-37 | After eight blocked stops in a row with no tool call between them, the next block is overridden and the turn ends (`CLAUDE_CODE_STOP_HOOK_BLOCK_CAP`). | Stop hook | PARTIAL | orchestrator.py:42,354,360 (8 per run in total, tool calls in between not considered) | ADOPT | reset the count when a tool call happens between stops |
| CC1-09-38 | Must-always rules go in a hook, deny rule or managed setting; CLAUDE.md is guidance Claude may judge inapplicable. | Enforce | SAME | config.py:6-7 | NO | |
| CC1-09-39 | Hook kinds: shell command, HTTP POST, MCP tool call, `prompt`/`agent` hooks (a model decides, so not deterministic). | Hooks | PARTIAL | hooks.py:355-360 (command only) | NO | CC2 covers hooks |
| CC1-09-40 | For enforcement use command/http hooks with `onFailure: "block"` so a crashed or timed-out hook blocks too. | Hooks | MISSING | hooks.py:394-402,435-436 (timeout/crash -> logged, run continues) | CHECK | needed only once real enforcement hooks exist |
| CC1-09-41 | A hook is for zero-exception rules only; preferences stay in instructions. | Hooks | SAME | - | NO | |
| CC1-09-42 | Deny rules hold in every mode, including auto and bypass. | Permission rules | SAME | config.py:240 (always_ask holds even in auto_allow); approvals.py:45-49 | NO | |
| CC1-09-43 | Rules match tool calls, not intent: a Read rule catches `cat .env` but not a script opening it; a WebFetch domain deny does not stop curl unless the sandbox is on. | Permission rules | SAME | approvals.py:22-24 (deletes in python/find caught too); sandbox.py (network off) | NO | |
| CC1-09-44 | OS-level sandbox confines shell commands and picks up deny/domain rules; strict mode removes the retry-outside-sandbox path. | Permission rules | SAME | config.py:46-48 (bwrap, fail_closed, no network); sandbox.py:74-114 | NO | |
| CC1-09-45 | Auto mode is a classifier and can be wrong; "never" rules belong in deny rules or hooks. | Permission rules | SAME | approvals.py:66-88 (deterministic patterns) | NO | |
| CC1-09-46 | Scope: local/user settings are personal (saved "don't ask again"); `.claude/settings.json` is the repo's (allow rules wait for workspace trust); managed settings belong to the org. | Who a rule applies to | N/A | - | NO | single admin config |
| CC1-09-47 | Keep the enforced set small; forty hooks/rules are mostly preferences. | Who a rule applies to | SAME | config.py:238-241 (two categories) | NO | |
| CC1-09-48 | Leave defaults until a task costs too much; `/usage` shows where it went. | Change a default | PARTIAL | prompts.py:150-157 (receipt per message) | NO | |
| CC1-09-49 | Defaults: auto mode, Opus 5.5 at medium effort, subagent delegation, compaction. | Change a default | SAME | config.py:34 (medium) | NO | |
| CC1-09-50 | Manual mode: approving every command leads to approving without reading; bypassPermissions only in a disposable container. | Permission mode | SAME | approvals.py:1-7 (auto_allow dev/eval only) | NO | |
| CC1-09-51 | Auto mode classifier stops: `curl | bash`, production deploys/migrations, force pushes over others' work, sensitive data sent outside, actions driven by content Claude read rather than the user. | Permission mode | PARTIAL | approvals.py:17-31 (curl, wget, ssh, git push, rm ... patterns); gates.py:87-99 (injection scan on read content) | NO | patterns, not a classifier; network is the Web toggle |
| CC1-09-52 | After 3 blocks in a row or 20 in total, auto mode pauses and asks the user. | Permission mode | SAME | orchestrator.py:40,790-806; prompts.py:136 | NO | |
| CC1-09-53 | Deny/ask rules and PreToolUse hooks run before the classifier. | Permission mode | SAME | orchestrator.py:575-592 (PreToolUse hook before the approval gate) | NO | |
| CC1-09-54 | A spoken "don't push until reviewed" is a block signal for the classifier but can be lost in compaction; use a deny rule. `autoMode.allow/environment` with "$defaults" (user settings only); `/fewer-permission-prompts`. | Permission mode | N/A | - | NO | no classifier |
| CC1-09-55 | Effort is the main control of thinking; Opus/Sonnet/Haiku 5.5 default `medium`. | Model and effort | SAME | config.py:33-34; config.ui.yaml:11 | NO | |
| CC1-09-56 | Raise to high/xhigh when correctness depends on easy-to-miss cases. | Model and effort | SAME | config.py:123-124 (high, ultra profiles) | NO | |
| CC1-09-57 | Lower to low for quick back-and-forth that the user reviews anyway. | Model and effort | SAME | config.py:121 (light) | NO | |
| CC1-09-58 | `max` only for hard unattended problems; on ordinary tasks it overthinks. | Model and effort | SAME | config.py:33 ("xhigh is the overthinking culprit") | NO | |
| CC1-09-59 | `ultrathink` in one prompt raises reasoning for that turn only. | Model and effort | SAME | api.py:90 (effort chosen per message) | NO | UI picker |
| CC1-09-60 | Claude delegates on its own: broad searches to Explore; side tasks forked (fork mode on by default); subagents run in the background by default. | Subagent cost | PARTIAL | subagents.py:21-31 (kinds, checker read-only); no fork, no background | CHECK | see CC1-15-28/32 |
| CC1-09-61 | Subagents pay off for parallel independent work, keeping long output out, a fresh reviewer, fewer tools than the main session. | Subagent cost | SAME | subagents.py:129-138 (description) | NO | |
| CC1-09-62 | They cost tokens against the same usage; a fresh one must re-gather context and can be slower. | Subagent cost | SAME | subagents.py:132-133 ("costs many model calls") | NO | |
| CC1-09-63 | Same (or smaller) model: parallelism or fresh eyes, not a smarter answer. | Subagent cost | SAME | subagents.py:129-133 | NO | |
| CC1-09-64 | Cheaper model for simple subagent work (`model: haiku`). | Subagent cost | SAME | subagents.py:142 (effort light/standard); subagents.py:122 (wide_research uses light) | NO | |
| CC1-09-65 | Ask for short summaries back. | Subagent cost | SAME | subagents.py:72 ("3-line summary"), 83 (1,500 chars) | NO | |
| CC1-09-66 | A reviewer with only Read, Grep, Glob is enforced read-only by the harness. | Subagent cost | SAME | subagents.py:34,36-37 (checker) | NO | |
| CC1-09-67 | Every request resends the whole conversation; unrelated tasks in one session keep costing; discounted only while the cache is warm. | Cost and context | SAME | config.py:67-70 (cached prefix weighted 0.1) | NO | |
| CC1-09-68 | `/usage` breaks usage down by skill, subagent, plugin, MCP and flags long context or cache misses past 10% of usage. | Cost and context | MISSING | prompts.py:150-157 (receipt has totals only) | CHECK | per-subagent / per-skill split would show where tokens go |
| CC1-09-69 | `/clear` between unrelated tasks; `/clear <name>` names the session left. | Cost and context | SAME | api.py:89 (new chat) | NO | |
| CC1-09-70 | `/compact <focus>`; a compact is itself a big request, more so with an expired cache. | Cost and context | PARTIAL | context.py:361-370 (chunked summary) | NO | see CC1-04-22 |
| CC1-09-71 | Background work (`/loop`, goal checks, subagents) keeps sending requests while idle; cache lasts ~1 h on a subscription, 5 min on API keys/cloud/credits, 5 min for subagents; idle sessions past ~200K are compacted just before a 1 h cache expires. | Cost and context | N/A | - | NO | Anthropic cache TTLs; vLLM prefix cache has no TTL |
| CC1-09-72 | Watch the first minute, Esc on drift, after two failed corrections `/clear` and re-prompt instead of a third. | Steer | SAME | prompts.py:58-59 ("After 2 failed attempts ... change the approach or ask the user") | NO | |
| CC1-09-73 | Esc stops and keeps work so far. | Steer | SAME | orchestrator.py:238-240 | NO | |
| CC1-09-74 | `/rewind` makes bold attempts low-risk; it can also summarise a stale part. | Steer | PARTIAL | api.py:287-337 | NO | no summarise |
| CC1-09-75 | `/btw` asks a side question without adding to history. | Steer | MISSING | - | NO | |
| CC1-09-76 | `/rename` + `claude --resume <name>`; `--continue` resumes the latest. | Steer | PARTIAL | api.py:275-285 (session list) | NO | |
| CC1-09-77 | Before an unattended run: definition of done, a self-check, limited access, a turn/spend cap, a person approving the result. | Run without you | SAME | hooks.py:140-188; config.py:63-67 | NO | |
| CC1-09-78 | Unattended mistakes compound; nobody corrects a wrong assumption overnight. | Run without you | SAME | tools/user.py:72-77 (ask when the choice changes the result) | NO | |
| CC1-09-79 | Scripts: `claude -p`; `--bare` skips hooks, skills, plugins, MCP, CLAUDE.md for reproducibility; pass needs explicitly; `--allowedTools` + `--permission-mode dontAsk`; `--output-format json` / `stream-json`. | Script | PARTIAL | bench/harbor_runner.py; queue.py:5 (agent_task jobs); api.py:81 (JSON / stream) | NO | |
| CC1-09-80 | A run that hits the turn limit exits with an error; try three items first. | Script | DIFFERENT | hooks.py:162-165 (budget_stop gives one final answer turn) | NO | harness answers instead of erroring |
| CC1-09-81 | Auto mode in `-p`: a block denies that action and the run continues; repeated blocks do not pause. | Script | N/A | - | NO | |
| CC1-09-82 | `/loop` repeats a prompt on an interval; `/schedule` runs cloud tasks; protect main with a branch rule first and watch the first runs. | Schedule | MISSING | - | NO | |
| CC1-09-83 | Parallel sessions each get their own checkout (worktrees, `.worktreeinclude`, cleanup rules, `cleanupPeriodDays`). | Parallel | N/A | - | NO | one /work per user |
| CC1-09-84 | `/batch` splits a mechanical change into 5-30 units, each in its own worktree with a PR. | Parallel | PARTIAL | subagents.py:112-125 (wide_research: items capped at 2x subagents_allowed) | NO | |
| CC1-09-85 | A second session is the easiest independent reviewer. | Parallel | SAME | subagents.py:27-30 | NO | |
| CC1-09-86 | Stop managing the window aggressively (1M + auto-compaction); `/clear` between tasks still helps. | Stop doing | SAME | config.ui.yaml:31-33 | NO | |
| CC1-09-87 | Stop adding IMPORTANT/ALL CAPS; current models over-apply emphasised rules. | Stop doing | SAME | prompts.py:3-4 | NO | Qwen may differ; measured choice |
| CC1-09-88 | Subagents are not for protecting context or a better answer; they cost tokens. | Stop doing | SAME | subagents.py:132-133 | NO | |
| CC1-09-89 | Stop writing "think hard/harder"; `ultrathink` still works per turn. | Stop doing | SAME | - | NO | |
| CC1-09-90 | Stop "keep going / don't be lazy": it causes over-work; give a check instead; say `continue` if it stops short; `/goal` or Stop hook for unattended runs. | Stop doing | SAME | prompts.py:69-70 ("then stop. Re-deriving ... only spends budget") | NO | |
| CC1-09-91 | Stop describing architecture and layout in CLAUDE.md. | Stop doing | N/A | - | NO | |
| CC1-09-92 | Advice that feels like busywork probably belongs in the stop-doing table. | Stop doing | N/A | - | NO | |

### Gaps (best-practices)
- CC1-09-35 ADOPT: checker subagent prompt: report only correctness problems, skip style.
- CC1-09-37 ADOPT: Stop-hook block cap counts consecutive stops without a tool call between them.
- CC1-09-33 CHECK: final-answer rule forbids the evidence Claude's guidance asks for.
- CC1-09-68 CHECK: usage split by subagent / skill.
- CC1-09-40 CHECK: `onFailure: "block"` for enforcing hooks.

## Manage costs effectively
URL: https://code.claude.com/docs/en/costs.md | fetched: 2026-10-29 | raw: inv/raw/CC1/costs.txt (411 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Manage costs effectively (intro) | 2 |
| Track your costs / Using the `/usage` command | 3 |
| Prompt cache statistics | 4 |
| Plan usage breakdown | 3 |
| Apply recommendations with the fix shortcut | 1 |
| Check your usage-credits spend | 0 (Anthropic billing) |
| When the usage request fails | 0 (Anthropic usage endpoint) |
| Read the token count beside the spinner | 2 |
| Analyze your usage patterns | 1 |
| Add usage credits to your subscription | 0 (Anthropic billing) |
| Manage costs for your organization | 1 |
| Report spend at your contracted rates | 1 |
| Claude for Teams and Enterprise | 1 |
| Claude Console / Rate limit recommendations | 1 |
| Cloud providers | 0 (cloud billing) |
| When a developer asks about a limit | 2 |
| Agent team token costs | 2 |
| Reduce token usage | 1 |
| Manage context proactively | 2 |
| Choose the right model | 2 |
| Reduce MCP server overhead | 1 |
| Install code intelligence plugins | 1 |
| Offload processing to hooks and skills | 3 |
| Move instructions from CLAUDE.md to skills | 1 |
| Adjust extended thinking | 3 |
| Delegate verbose operations to subagents | 2 |
| Manage agent team costs | 1 |
| Write specific prompts | 1 |
| Work efficiently on complex tasks | 4 |
| Background token usage | 2 |
| Why usage climbs in a long session | 8 |
| Understanding changes in Claude Code behavior | 0 (support contacts) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-20-1 | Cost scales with token consumption; varies with model, codebase size, parallel instances, automation. | intro | SAME | hooks.py:336-344 | NO | |
| CC1-20-2 | Enterprise average ~$13 per developer per active day, $150-250 per month, under $30/day for 90%; pilot first to get a baseline. | intro | N/A | - | NO | Anthropic billing figures |
| CC1-20-3 | `/usage` Session block: total cost (local estimate at list price unless `modelPricing`), API and wall durations, code changes, usage by model with input, output, cache read, cache write. | /usage | PARTIAL | prompts.py:150-157 (receipt: prompt, completion, thinking tokens, wall time, steps, tool calls, files) | ADOPT | add cached-prompt tokens (already estimated, orchestrator.py:683,757) to the receipt |
| CC1-20-4 | Totals reset when `/clear` starts a new session. | /usage | SAME | orchestrator.py:149 (per Orchestrator) | NO | receipt counts the whole session, not per message (orchestrator.py:647,655) |
| CC1-20-5 | The 1.1x data residency rate is applied to cost and to `--max-budget-usd`. | /usage | N/A | - | NO | API billing |
| CC1-20-6 | A `Prompt cache (main)` line: request count, share of input tokens from cache, misses (with time and re-cached tokens, likely cause such as "tool definitions changed"), expected rebuilds (compaction or tool-result clearing), warm/cold with TTL. | Prompt cache statistics | PARTIAL | orchestrator.py:756-761 (trajectory records cached_est per call); context.py:246-260 (_invalidate_from keeps the cached prefix) | CHECK | no aggregate cache-hit share or miss count shown; useful to catch prefix-breaking changes |
| CC1-20-7 | Misses are counted from the API's cache token fields, so it works on every provider. | Prompt cache statistics | DIFFERENT | orchestrator.py:683 (estimate from the anchor, not a server field) | CHECK | vLLM can report `prompt_tokens_details.cached_tokens`; would replace the estimate |
| CC1-20-8 | Compaction or tool-result clearing count as expected rebuilds, not misses. | Prompt cache statistics | SAME | context.py:246-260,288,375 (anchor dropped / cut on rewrite) | NO | |
| CC1-20-9 | The cache line covers the main conversation only, not subagents. | Prompt cache statistics | SAME | - | NO | |
| CC1-20-10 | Plan breakdown attributes recent usage to skills, subagents, plugins and MCP servers as percentages. | Plan usage breakdown | MISSING | - | CHECK | see CC1-09-68 |
| CC1-20-11 | Recommendations (each >= 10% of recent usage) such as trimming a large CLAUDE.md; shares can sum past 100%. | Plan usage breakdown | MISSING | - | NO | |
| CC1-20-12 | Loops rows list the heaviest scheduled tasks by tokens. | Plan usage breakdown | N/A | - | NO | no scheduler |
| CC1-20-13 | The `f` shortcut applies `/effort` rows and sends Claude one prompt to apply the rest, showing each change first. | fix shortcut | N/A | - | NO | UI feature |
| CC1-20-14 | The spinner shows elapsed time and a live count of this turn's output tokens (thinking, tool calls, foreground subagents); resets each turn and at compaction. | Spinner token count | PARTIAL | orchestrator.py:762-763 (llm event with tokens per call to the UI) | NO | UI shows per call |
| CC1-20-15 | The spinner count differs from session totals and from verbose context size. | Spinner token count | N/A | - | NO | |
| CC1-20-16 | `/insights` writes an HTML report of up to 200 unseen sessions: work, friction points, suggestions; kept `cleanupPeriodDays` (30). | Analyze usage | PARTIAL | trajectory.py; bench/audit.md | NO | offline analysis exists for benchmarks |
| CC1-20-17 | Per-setup spend controls (Teams/Enterprise analytics, Console workspaces, cloud billing); OpenTelemetry streams per-user metrics. | Manage org costs | N/A | - | NO | billing |
| CC1-20-18 | `modelPricing` managed setting reports at contracted rates (multiplier, per-model overrides). | Contracted rates | N/A | - | NO | |
| CC1-20-19 | Teams/Enterprise seat allowance resets on a rolling five-hour and a weekly window; coding seats need more budget than chat. | Teams and Enterprise | N/A | - | NO | |
| CC1-20-20 | TPM/RPM per user by team size: 1-5 users 200k-300k / 5-7; 5-20 100k-150k / 2.5-3.5; 20-50 50k-75k / 1.25-1.75; 50-100 25k-35k / 0.62-0.87; 100-500 15k-20k / 0.37-0.47; 500+ 10k-15k / 0.25-0.35. | Rate limit recommendations | N/A | - | NO | Anthropic org limits |
| CC1-20-21 | Session/weekly limit messages are seat windows (switching model does not help except after a model-family limit); spend-limit messages are usage-credit caps. | Asks about a limit | N/A | - | NO | |
| CC1-20-22 | A context / auto-compact warning is not a usage limit; unexpectedly high spend usually comes from never-cleared sessions or Opus as default. | Asks about a limit | SAME | context.py:379-405 | NO | |
| CC1-20-23 | Agent teams: use Sonnet for teammates, keep teams small, focused spawn prompts, shut teammates down when done; disabled by default (`CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1`). | Agent team costs | N/A | - | NO | no agent teams |
| CC1-20-24 | Agent teams in plan mode use about 7x the tokens of a normal session. | Manage agent team costs | N/A | - | NO | |
| CC1-20-25 | Prompt caching and auto-compaction reduce cost automatically. | Reduce token usage | SAME | prompts.py:3-4 (static SYSTEM for prefix caching); context.py:379-405 | NO | |
| CC1-20-26 | `/clear` between tasks (`/rename` first to find it again). | Manage context | SAME | api.py:89 | NO | |
| CC1-20-27 | Custom compaction focus via `/compact <focus>` or a "Compact instructions" section in CLAUDE.md. | Manage context | MISSING | prompts.py:106-114 (fixed summary prompt) | CHECK | see CC1-04-22 |
| CC1-20-28 | Sonnet for most work; Opus for complex reasoning; switching the session model also switches inheriting subagents. | Choose model | PARTIAL | subagents.py:62 (child uses the same llm) | NO | one served model |
| CC1-20-29 | `model: haiku` for simple subagent tasks. | Choose model | SAME | subagents.py:122,142 (light effort) | NO | |
| CC1-20-30 | MCP definitions deferred; prefer CLI tools (gh, aws, gcloud, sentry-cli) over MCP; disable unused servers. | MCP overhead | N/A | - | NO | no MCP |
| CC1-20-31 | Code intelligence replaces grep + many reads with one go-to-definition. | Code intelligence | N/A | - | NO | |
| CC1-20-32 | A hook can preprocess data before Claude sees it (e.g. grep a 10,000-line log for ERROR). | Offload to hooks | PARTIAL | tools/base.py:125-156 (cap + spill + head/tail) | NO | |
| CC1-20-33 | A skill can carry domain knowledge so Claude need not explore. | Offload to skills | SAME | skills/*/SKILL.md | NO | |
| CC1-20-34 | A PreToolUse hook can rewrite the tool input (`hookSpecificOutput.updatedInput`), e.g. pipe test output through a failure filter. | Offload to hooks | MISSING | hooks.py:425-434 (block / deny / additionalContext only) | CHECK | CC2 covers the hook protocol |
| CC1-20-35 | Move workflow-specific instructions from CLAUDE.md to skills; keep CLAUDE.md under 200 lines. | Move to skills | SAME | prompts.py:5-6 | NO | |
| CC1-20-36 | Extended thinking is on by default; thinking is billed as output; the default budget can be tens of thousands of tokens per request. | Adjust thinking | SAME | config.py:36,120-125 (thinking budgets 2,048 / 6,000 / 12,000 / 24,000) | OWNER | budgets are an owner decision |
| CC1-20-37 | Lower effort or disable thinking for simple tasks; Opus/Sonnet/Haiku 5.5 and Fable always think. | Adjust thinking | SAME | config.py:121 (light: low effort, 2,048) | NO | |
| CC1-20-38 | `MAX_THINKING_TOKENS` (e.g. 8000) lowers a fixed budget; adaptive models ignore nonzero budgets and use effort instead. | Adjust thinking | SAME | config.py:35-36 (vLLM thinking_token_budget per request) | NO | |
| CC1-20-39 | Delegate verbose operations (tests, docs, logs) to subagents so only a summary returns. | Delegate | SAME | subagents.py:129-133 | NO | |
| CC1-20-40 | Subagent requests still draw on the same usage. | Delegate | DIFFERENT | orchestrator.py:752-755 (only the orchestrator's own calls count); subagents.py:62-77 (child has its own budget, nothing added to the parent) | OWNER | subagent, compaction-summary, web_fetch-extraction and view_pages VLM calls are outside the 600K message budget and the receipt; owner to decide whether the 600K should include them |
| CC1-20-41 | Specific prompts avoid broad scanning. | Specific prompts | N/A | - | NO | user guidance |
| CC1-20-42 | Plan mode for complex tasks prevents expensive rework. | Complex tasks | PARTIAL | orchestrator.py:438-445 (plan preview off in UI) | NO | owner choice |
| CC1-20-43 | Course-correct early with Esc and `/rewind`. | Complex tasks | SAME | api.py:287,340 | NO | |
| CC1-20-44 | Give verification targets (tests, screenshots, expected output). | Complex tasks | SAME | prompts.py:69-70 | NO | |
| CC1-20-45 | Test incrementally: write one file, test it, continue. | Complex tasks | PARTIAL | prompts.py:48-60 | NO | not stated |
| CC1-20-46 | Background use while idle: conversation summaries for `--resume`, status commands (under $0.04 per session). | Background usage | PARTIAL | api.py:415-419 (nightly memory consolidation job) | NO | |
| CC1-20-47 | Prompt suggestions send a short cached request after each reply (skipped near the usage limit; can be turned off). | Background usage | MISSING | - | NO | |
| CC1-20-48 | Long sessions: every request resends the full conversation, and every tool batch is another request. | Usage climbs | SAME | orchestrator.py:493 | NO | |
| CC1-20-49 | The first message after a break longer than the cache lifetime misses the cache. | Usage climbs | N/A | - | NO | vLLM cache is evicted by memory pressure, not TTL |
| CC1-20-50 | Scheduled tasks and cross-session messages send the full context each time (`crossSessionInbound: hold`). | Usage climbs | N/A | - | NO | |
| CC1-20-51 | Goal check-ins: at most three idle check-ins per goal between prompts (`CLAUDE_CODE_GOAL_CHECKIN_MINUTES=0` turns them off). | Usage climbs | N/A | - | NO | no /goal |
| CC1-20-52 | Subagents and workflow agents add their own requests; attribution shows their share. | Usage climbs | PARTIAL | trajectory per subagent session id (subagents.py:60) | NO | see CC1-20-40 |
| CC1-20-53 | Teammates consume until they exit. | Usage climbs | N/A | - | NO | |
| CC1-20-54 | `/compact` reads the whole conversation, so compacting a large context is a large request; `/clear` is free. | Usage climbs | SAME | context.py:361-370 | NO | |
| CC1-20-55 | `/usage` recommends a change for any behaviour behind 10% or more of recent usage. | Usage climbs | MISSING | - | NO | |

### Gaps (costs)
- CC1-20-40 OWNER: subagent / summary / web_fetch / VLM tokens are outside the 600K message budget and the receipt.
- CC1-20-3 ADOPT: put cached-prompt tokens in the receipt.
- CC1-20-6 / CC1-20-7 CHECK: real cache-hit statistics from vLLM `cached_tokens`.
- CC1-20-27 CHECK: focused compaction.

## Prompt library
URL: https://code.claude.com/docs/en/prompt-library.md | fetched: 2026-10-29 | raw: inv/raw/CC1/prompt-library.txt (70 lines); also prompt-library.html (+ .html.txt, 195 lines) | method: curl-md + curl-html
Note: the prompt cards themselves are drawn by a client-side component; neither the markdown nor the server HTML contains them (only the six pattern examples). See Doubts.

### Section ledger
| Section heading | rules |
|---|---|
| Prompt library (intro) | 1 |
| What makes these prompts work | 6 |
| Where these come from | 0 (source list) |
| Related resources | 2 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-10-1 | Library prompts are starting points, each with a "why this works" pattern. | intro | N/A | - | NO | |
| CC1-10-2 | Describe the outcome, not the steps; Claude finds the files. | patterns | SAME | prompts.py:48-60 (model plans its own steps) | NO | |
| CC1-10-3 | Ask for run/test/compare/verify in the same prompt so Claude iterates; `/verify` checks against the running app. | patterns | SAME | prompts.py:69-70; tools/browser.py:36 | NO | |
| CC1-10-4 | Point at a reference file or pattern to match. | patterns | N/A | - | NO | user phrasing |
| CC1-10-5 | State a measurable target (metric + threshold) so completion is unambiguous. | patterns | N/A | - | NO | |
| CC1-10-6 | Give the artifact itself (errors, logs, screenshots, @file) instead of describing it. | patterns | SAME | api.py:118-126 (attachments) | NO | |
| CC1-10-7 | Say how you want the answer (format, length, audience); an output style makes it the default. | patterns | SAME | prompts.py:82-90 (final_answer format) | NO | |
| CC1-10-8 | A prompt that works should become a skill (`/command`); conventions learned go in CLAUDE.md. | Related | SAME | skills/ | NO | |
| CC1-10-9 | Plan mode shows the file list before edits for risky changes. | Related | PARTIAL | orchestrator.py:438-445 | NO | off in UI |

### Gaps (prompt-library)
- none ADOPT.

## How Claude Code uses prompt caching
URL: https://code.claude.com/docs/en/prompt-caching.md | fetched: 2026-10-29 | raw: inv/raw/CC1/prompt-caching.txt (382 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| How Claude Code uses prompt caching (intro) | 2 |
| How the cache is organized | 6 |
| Where the cache lives | 3 |
| Actions that invalidate the cache | 1 |
| Switching models | 4 |
| Changing effort level | 2 |
| Turning on fast mode | 1 |
| Connecting or removing an MCP server | 2 |
| Enabling or disabling a plugin (+ Plugin components that keep the cache, Plugins that provide MCP servers, Code intelligence plugins, When plugin changes apply, Plugins you enable and then disable) | 1 |
| Denying an entire tool | 2 |
| Compacting the conversation | 5 |
| Accumulating many images | 3 |
| Upgrading Claude Code | 1 |
| Actions that keep the cache | 1 |
| Editing files in your repository | 1 |
| Editing CLAUDE.md mid-session | 2 |
| Changing permission mode | 1 |
| Changing output style | 1 |
| Invoking skills and commands | 1 |
| Running `/recap` | 1 |
| Rewinding the conversation | 1 |
| Resuming a session | 2 |
| Cache lifetime / Which TTL each request gets / Choose the TTL yourself | 2 |
| Cache scope | 2 |
| Check cache performance | 2 |
| Subagents and the cache | 3 |
| Disable prompt caching | 1 |
| Related resources | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-05-1 | Caching reuses the processed prefix, bills it at the cached rate and processes only what changed. | intro | SAME | prompts.py:3-4 (static SYSTEM for vLLM prefix caching); config.py:67-70 | NO | |
| CC1-05-2 | Some actions invalidate the cache and make the next turn slower and dearer. | intro | SAME | context.py:246-260 | NO | |
| CC1-05-3 | Each request re-sends the full context; new content is appended at the end, so most of each request equals the previous one. | organized | SAME | orchestrator.py:493 (ctx.build: system + history + notes) | NO | |
| CC1-05-4 | Matching is an exact prefix match; any change recomputes everything after it; no per-segment caching. | organized | SAME | context.py:246-260 (anchor cut at the first changed message) | NO | |
| CC1-05-5 | Order by stability: system prompt + tool definitions, then project context (CLAUDE.md, memory, rules), then conversation. | organized | SAME | context.py:91-98 (SYSTEM + skills index, then memory, then messages) | NO | |
| CC1-05-6 | A system-prompt change invalidates everything; a conversation change leaves the upper layers cached. | organized | SAME | orchestrator.py:116-126 (per-session lines set once, then static) | NO | |
| CC1-05-7 | Plan mode and skill loading append instructions as conversation messages, keeping the prefix. | organized | SAME | tools/skill.py:27-50 (skill body is a tool result); orchestrator.py:438-443 | NO | |
| CC1-05-8 | Each model has its own cache; on most models each effort level too (Opus/Sonnet/Haiku 5.5 and Fable 5.1 keep the cache across effort with an API key or subscription). Pick model and effort at the start; `/compact` at breaks. | organized | DIFFERENT | orchestrator.py:673-677 (effort may switch low/medium between steps); llm.py:133 | NO | vLLM prefix cache is shared across reasoning_effort values (same tokens) unless the chat template renders effort into the prompt; worth checking once |
| CC1-05-9 | Mid-conversation system context (file-change notices) is appended and marked for caching. | Where the cache lives | DIFFERENT | orchestrator.py:493-494; context.py:100-104,149 (notes are sent for one call and never stored; add_note is unused) | ADOPT | see CC1-05-24: notes vanish from the next request |
| CC1-05-10 | Gateways: forwarded `cache_control` caches as normal; a 400 naming cache_control -> marker moved to the last message; stripped markers -> everything uncached. | Where the cache lives | N/A | - | NO | Anthropic API markers |
| CC1-05-11 | Cache location depends on provider (Anthropic, Bedrock, Vertex, Foundry, gateway). | Where the cache lives | N/A | - | NO | local vLLM |
| CC1-05-12 | Invalidating actions: model switch, effort change, fast mode, MCP connect/remove, plugin toggle, denying a whole tool, compaction, many images, upgrade. | Invalidate | PARTIAL | orchestrator.py:494-499 (tools=None on a forced final changes the tool block); context.py:179 (image stubbing) | NO | |
| CC1-05-13 | `/model` asks to confirm only while the cache is warm and the new model differs; PreModelSwitch hook can force or skip. | Switching models | N/A | - | NO | one model |
| CC1-05-14 | `opusplan` = Opus in plan mode, Sonnet in execution, so each toggle is a model switch. | Switching models | N/A | - | NO | |
| CC1-05-15 | Automatic model fallback after a safety classifier flag is a model switch. | Switching models | N/A | - | NO | |
| CC1-05-16 | A skill/command naming another `model` switches for that turn. | Switching models | N/A | - | NO | skills have no model field |
| CC1-05-17 | Effort change asks to confirm while warm on models where it breaks the cache. | Changing effort | N/A | - | NO | |
| CC1-05-18 | Fast mode and standard speed keep separate caches; turn fast mode on at session start. | Fast mode | N/A | - | NO | |
| CC1-05-19 | Tool definitions sit in the system layer: changing the tool set invalidates the cache unless tool search defers tools (the first request's tool list is kept all conversation); the advisor tool sits after the breakpoint. | MCP server | PARTIAL | tools/base.py:59-61 (schemas filtered by available()); orchestrator.py:495-499 (write-only / no-tools steps change the tool list) | NO | the tool list is fixed per process (web_fetch and check_page availability come from config, tools/web.py:53-54, tools/browser.py:35; the Web toggle only changes the result). It changes only on forced-final / write-only steps, where Qwen's template renders tools at the top, so that one call is uncached; acceptable at run end |
| CC1-05-20 | Without tool search: a connecting server or added tool invalidates; a dropped server keeps definitions; a deliberate removal invalidates. | MCP server | N/A | - | NO | |
| CC1-05-21 | Plugin skills, commands, agents, hooks, monitors, themes never invalidate (appended); plugin MCP servers follow the MCP rules; `/reload-plugins --force`. | Plugins | N/A | - | NO | |
| CC1-05-22 | A bare-name deny rule removes the tool from the next request (invalidates without tool search); scoped deny rules and allow/ask rules do not change the visible tools. | Denying a tool | SAME | approvals.py:66-88 (checks at call time, schema unchanged) | NO | |
| CC1-05-23 | Compaction replaces the history (conversation layer invalidated) while system prompt and project context stay cached; project context reloads from disk. | Compacting | SAME | context.py:374-375 (history rewritten, system messages unchanged) | NO | |
| CC1-05-24 | After compaction, re-injected content (plan, skills, files) is part of the new context for the rest of the conversation. | Compacting (with CC1-04-12..16) | DIFFERENT | orchestrator.py:491-494 (COMPACTED_NOTE goes into pending_notes for ONE call); context.py:100-104 | ADOPT | bug from code reading: the re-attached todo list, skill bodies and recent files are gone from the second request after a compaction; store the note in history (ctx.add_note) or inside the summary message |
| CC1-05-25 | The summary is a separate request that repeats system prompt, tools and history, so a warm cache makes it cheap. | Compacting | DIFFERENT | context.py:362-370 (own short system prompt + rendered transcript chunks) | NO | the summariser prompt does not reuse the agent prefix; acceptable on local vLLM (no billing) |
| CC1-05-26 | A cold-cache compaction reprocesses everything (most expensive on resumed old sessions). | Compacting | N/A | - | NO | |
| CC1-05-27 | Compact at natural breaks; to abandon a path, `/rewind` (truncates to an already cached prefix) instead of compacting. | Compacting | SAME | orchestrator.py:190-211 (rewind truncation) | NO | |
| CC1-05-28 | Idle compaction on the one-hour TTL (`idleCompaction: false` to turn off). | Compacting | N/A | - | NO | |
| CC1-05-29 | The API limits images/PDFs per request and Claude Code caps their total size; near a limit a batch of the oldest is removed (Claude can no longer see them; share again). | Images | SAME | config.py:180 (agent_images_keep_last 40); context.py:171-186; prompts.py:26-28 ("view a page again if you need it") | NO | |
| CC1-05-30 | Removing images rewrites history from the earliest touched message; removing a batch at a time gives one slow turn per batch. | Images | DIFFERENT | orchestrator.py:386-388 (mask_old_images after every image add: one at a time) | ADOPT | stub images in batches (e.g. drop the oldest 10 when over 40) so the prefix breaks once per batch, not on every new page view past 40 |
| CC1-05-31 | An upgrade changes system prompt/tools, so the first conversation after it builds the cache from the top; updates apply on next launch. | Upgrading | SAME | - | NO | restart rebuilds |
| CC1-05-32 | Actions that keep the cache: editing repo files, editing CLAUDE.md, permission mode change, output style change, skills/commands, `/recap`, rewind, spawning a subagent. | Keep the cache | SAME | - | NO | |
| CC1-05-33 | Editing a file read earlier does not change the old read; a `<system-reminder>` notes the change and Claude re-reads if needed. | Editing files | MISSING | - | ADOPT | same as CC1-01-29 |
| CC1-05-34 | Root/user CLAUDE.md are read once at session start; mid-session edits apply only after `/clear`, `/compact` or restart. | Editing CLAUDE.md | SAME | api.py:101 (memory read once per session) | NO | |
| CC1-05-35 | Nested CLAUDE.md and path rules load on demand; edits before loading apply. | Editing CLAUDE.md | N/A | - | NO | |
| CC1-05-36 | A new output style arrives as a message from the next turn, so the cache stays. | Output style | N/A | - | NO | |
| CC1-05-37 | Skills and commands inject instructions as user messages at invocation. | Skills | SAME | tools/skill.py:27-50 | NO | tool result |
| CC1-05-38 | `/recap` appends a display summary without replacing history. | /recap | MISSING | - | NO | |
| CC1-05-39 | `/rewind` hits the earlier cache entry; restoring files has no cache effect. | Rewinding | SAME | orchestrator.py:204-205 | NO | |
| CC1-05-40 | Resume re-sends everything and reads the unchanged prefix; a resumed conversation keeps its original system prompt until compaction or a new conversation. | Resuming | DIFFERENT | orchestrator.py:116-126 (SYSTEM rebuilt from code on every new Orchestrator) | NO | a harness upgrade changes the prompt of resumed chats at once |
| CC1-05-41 | Prefixes expire after inactivity; each hit resets the timer; TTL 5 min or 1 h (1 h writes cost more); defaults: main conversation 1 h on a subscription within plan usage, else 5 min; everything else 5 min; `promptCacheTtl`, `subagentPromptCacheTtl`, `FORCE_PROMPT_CACHING_5M`, `ENABLE_PROMPT_CACHING_1H`, precedence order. | Cache lifetime | N/A | - | NO | Anthropic TTLs; vLLM evicts by memory |
| CC1-05-42 | Cache scope is one machine and directory: memory paths in the system prompt and a working-directory/platform announcement; parallel sessions in one dir share prefixes. | Cache scope | SAME | prompts.py:32-46 (no per-user or per-dir text in SYSTEM, so every chat shares the system prefix) | NO | harness is better here |
| CC1-05-43 | Sequential sessions share only if the startup git status snapshot matches. | Cache scope | N/A | - | NO | |
| CC1-05-44 | Watch `cache_creation_input_tokens` vs `cache_read_input_tokens`; high read:creation is healthy; constant creation means a changing prefix. | Check performance | PARTIAL | orchestrator.py:683,757 (cached_est from the anchor) | CHECK | read vLLM's cached_tokens (CC1-20-7) |
| CC1-05-45 | `/usage` shows a "Prompt cache (main)" line; OpenTelemetry reports cache tokens per user. | Check performance | MISSING | - | NO | see CC1-20-6 |
| CC1-05-46 | A subagent has its own system prompt and tools, so it does not read the parent's cache; the parent's prefix is unaffected. | Subagents | SAME | subagents.py:62-66 | NO | |
| CC1-05-47 | A fork inherits system prompt, tools and history exactly, so it reads the parent's cache. | Subagents | MISSING | - | NO | goes with CC1-15-28 |
| CC1-05-48 | `/fork` copies get their isolation note at the end; resumed subagents reuse their warmed cache; workflow fan-outs hold all but the first agent up to 5 s so they share the first one's prefix. | Subagents | PARTIAL | subagents.py:112-125 (wide_research starts children together) | CHECK | staggering the first child would let the others hit its cached prefix (all share one SYSTEM + task header) |
| CC1-05-49 | `DISABLE_PROMPT_CACHING` (and per-model `_HAIKU/_SONNET/_OPUS/_FABLE`) disable caching for debugging. | Disable | N/A | - | NO | vLLM flag |

### Gaps (prompt-caching)
- CC1-05-24 ADOPT (bug): the post-compaction note (todo, skills, recent files, jobs) is sent for one call only and then lost.
- CC1-05-9 ADOPT: harness notes are transient (never stored), unlike Claude's appended system context; decide per note which must persist.
- CC1-05-30 ADOPT: stub old images in batches, not one per new image.
- CC1-05-33 ADOPT: file-changed reminder (same as CC1-01-29).
- (CC1-05-19 checked: tool list is fixed per process; no gap.)
- CC1-05-48 CHECK: stagger wide_research children so they share the first one's cached prefix.

## Extend Claude Code (features overview)
URL: https://code.claude.com/docs/en/features-overview.md | fetched: 2026-10-29 | raw: inv/raw/CC1/features-overview.txt (364 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Extend Claude Code (intro) | 1 |
| Overview | 2 |
| Match features to your goal | 2 |
| Build your setup over time | 2 |
| Compare similar features (Skill vs Subagent, CLAUDE.md vs Skill, CLAUDE.md vs Output style, CLAUDE.md vs Rules vs Skills, Subagent vs Dynamic workflow, MCP vs Skill, Hook vs Skill) | 11 |
| Understand how features layer | 4 |
| Combine features | 1 |
| Understand context costs / Context cost by feature | 8 |
| Understand how features load (CLAUDE.md, Skills, MCP servers, Code intelligence, Subagents, Hooks tabs) | 7 |
| Learn more | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-02-1 | Built-in tools cover most tasks; extensions customise knowledge, connections and automation. Start with CLAUDE.md, add others when a trigger appears. | intro | SAME | tools/__init__.py:10-12 | NO | |
| CC1-02-2 | Extension points: CLAUDE.md, output styles, skills, code intelligence, MCP, subagents, dynamic workflows, cross-session messaging, hooks, plugins/marketplaces. | Overview | PARTIAL | skills.py; subagents.py; hooks.py:355 | NO | no CLAUDE.md, MCP, workflows, plugins |
| CC1-02-3 | Skills are the most flexible extension: invoked by command or loaded automatically; run inline or in a subagent. | Overview | PARTIAL | tools/skill.py:27 (model-loaded only; no user /command, no fork context) | NO | |
| CC1-02-4 | Feature table: CLAUDE.md always-on; output style for whole-session voice; skill for reusable content; subagent for isolation; workflow when work outgrows a few subagents or needs cross-checking; MCP for external services; hooks for must-run automation; artifacts for visual output. | Match features | PARTIAL | subagents.py:112-125 | NO | |
| CC1-02-5 | Plugins package skills, hooks, subagents and MCP servers; plugin skills are namespaced (`/plugin:skill`). | Match features | N/A | - | NO | |
| CC1-02-6 | Add features on triggers: wrong twice -> CLAUDE.md; repeated format requests -> output style; same start prompt -> user skill; playbook pasted a third time -> skill; copying from a browser -> MCP; many reads to find a symbol -> code intelligence; side task floods output -> subagent; must happen every time -> hook; second repo -> plugin. | Build over time | SAME | - | NO | authoring guidance; skills/ follows it |
| CC1-02-7 | A repeated mistake is an instruction-file edit, not a one-off correction; a hand-tweaked workflow is a skill needing revision. | Build over time | SAME | - | NO | |
| CC1-02-8 | Skill = reusable content added to the main window; subagent = isolated worker with its own window, only a summary returns. | Skill vs Subagent | SAME | tools/skill.py:27-50; subagents.py:83 | NO | |
| CC1-02-9 | Skills can be reference (knowledge used throughout) or action (do a specific workflow). | Skill vs Subagent | SAME | skills/tamil-terms (reference), skills/docx-writer (action) | NO | |
| CC1-02-10 | Subagents can preload skills (`skills:` field); a skill can run in a fork (`context: fork`). | Skill vs Subagent | MISSING | subagents.py:62-66 (child gets load_skill, no preload) | NO | |
| CC1-02-11 | CLAUDE.md loads every session and cannot trigger workflows; skills load on demand and can (`/<name>`); both support `@path` imports. | CLAUDE.md vs Skill | PARTIAL | tools/skill.py:56-58 (resource files listed, not imported) | NO | |
| CC1-02-12 | Keep CLAUDE.md under 200 lines; move reference content to skills or rules. | CLAUDE.md vs Skill | SAME | prompts.py:32-96 | NO | |
| CC1-02-13 | CLAUDE.md holds facts and rules; an output style holds role, tone and format, one active at a time and switchable; neither is enforced. | CLAUDE.md vs Output style | PARTIAL | prompts.py:82-90 (format fixed in SYSTEM) | NO | see CC1-16 |
| CC1-02-14 | Rules (`.claude/rules/`) load every session or on matching files; skills load on demand. | CLAUDE.md vs Rules vs Skills | N/A | - | NO | |
| CC1-02-15 | Subagents: Claude decides turn by turn; workflows: a script decides and returns one result; named subagents can message each other. | Subagent vs Workflow | PARTIAL | subagents.py:112-125 (fixed fan-out) | NO | see CC1-25 |
| CC1-02-16 | Cross-session messaging passes a finding from one session to another. | Subagent vs Workflow | MISSING | - | NO | |
| CC1-02-17 | MCP gives tools and data access; skills teach how to use them. | MCP vs Skill | N/A | - | NO | |
| CC1-02-18 | Hook = fires on its event without Claude deciding, zero context cost unless it outputs; skill = Claude interprets. | Hook vs Skill | SAME | hooks.py:355-443 | NO | |
| CC1-02-19 | Use a hook for same-every-time actions (format on save, reject `rm -rf /`, notify at session end). | Hook vs Skill | PARTIAL | approvals.py:17 (destructive patterns built in) | NO | |
| CC1-02-20 | Guardrails belong in hooks: "never edit .env" in text is a request; a PreToolUse block is enforcement. | Hook vs Skill | SAME | orchestrator.py:575-579 | NO | |
| CC1-02-21 | Hook output lands in context (a PostToolUse linter result is text Claude reads). | Hook vs Skill | SAME | orchestrator.py:336-348 | NO | |
| CC1-02-22 | CLAUDE.md files are additive across levels; conflicts are reconciled by judgment. | Layering | N/A | - | NO | |
| CC1-02-23 | Skills and subagents override by name (skills: managed > user > project; subagents: managed > CLI > project > user > plugin). | Layering | PARTIAL | skills.py:310-323 (one skills dir; later folder with the same name wins) | NO | |
| CC1-02-24 | MCP servers override by name: local > project > user. | Layering | N/A | - | NO | |
| CC1-02-25 | Hooks merge: every registered hook fires for its event. | Layering | SAME | hooks.py:383-392 | NO | |
| CC1-02-26 | Combine: skill + MCP, skill + subagent (an /audit skill spawning parallel reviewers), CLAUDE.md + skills, hook + MCP. | Combine | PARTIAL | skills/research/SKILL.md | NO | |
| CC1-02-27 | Every feature costs context; too much adds noise (skills mis-trigger, conventions lost). | Context costs | SAME | prompts.py:5-6 | NO | |
| CC1-02-28 | CLAUDE.md: full content every request. | Context cost table | N/A | - | NO | |
| CC1-02-29 | Output style: the active style's full text every request (nothing for Default). | Context cost table | N/A | - | NO | |
| CC1-02-30 | Skills: descriptions every request, full content when used (low cost). | Context cost table | SAME | prompts.py:160-166 | NO | |
| CC1-02-31 | MCP: tool names at start, schemas on demand. | Context cost table | N/A | - | NO | |
| CC1-02-32 | Code intelligence: diagnostics after edits, low cost, fewer reads. | Context cost table | N/A | - | NO | |
| CC1-02-33 | Subagents: isolated from the main session. | Context cost table | SAME | subagents.py:62 | NO | |
| CC1-02-34 | Hooks: zero unless they return context. | Context cost table | SAME | orchestrator.py:327-328 | NO | |
| CC1-02-35 | `disable-model-invocation: true` or `skillOverrides` keeps a skill's description out of context. | Context cost table | MISSING | skills.py:310-323 | NO | |
| CC1-02-36 | Bundled skills (`/code-review`, `/batch`, `/debug`) work without setup. | How features load | N/A | - | NO | |
| CC1-02-37 | Claude picks skills by matching the task to descriptions; vague or overlapping descriptions load the wrong skill or miss one; `/<name>` forces one. | How features load | SAME | prompts.py:56-57 ("If a listed skill matches the task, call load_skill once") | NO | description quality is a skill-authoring concern (GH1) |
| CC1-02-38 | Skills listed in a subagent's `skills` field load in full at launch; others remain discoverable via the Skill tool. | How features load | PARTIAL | subagents.py:33 (load_skill in SUB_TOOLS) | NO | |
| CC1-02-39 | `/mcp` shows status; `/context all` shows tokens per MCP tool; remote servers reconnect automatically. | How features load | N/A | - | NO | |
| CC1-02-40 | A subagent's context: its own system prompt (not Claude Code's), listed skills, CLAUDE.md and git status (Explore/Plan start without them; `omitClaudeMd`), and what the lead passes in the prompt; a fork gets the parent's conversation, prompt and tools. | How features load | SAME | subagents.py:21-31,62-66,71-76 (own prompt; the task text is all it knows) | NO | |
| CC1-02-41 | Use subagents for work that does not need the full conversation. | How features load | SAME | subagents.py:129-138 | NO | |
| CC1-02-42 | Hooks run at lifecycle events (tool execution, session boundaries, prompt submit, permission requests, compaction); nothing loads by default. | How features load | PARTIAL | hooks.py:355-360 (PreToolUse, PostToolUse, Stop, SubagentStop) | NO | CC2 covers events |

### Gaps (features-overview)
- none ADOPT beyond those in other sections (CC1-02-10 / CC1-02-35 are NO for this harness).

## Manage sessions
URL: https://code.claude.com/docs/en/sessions.md | fetched: 2026-10-29 | raw: inv/raw/CC1/sessions.txt (297 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Manage sessions (intro) | 1 |
| Resume a session | 2 |
| Resume a running background session | 1 |
| What a resumed session restores | 9 |
| Permission mode on resume / Resume in plan mode with `-p` | 1 |
| The "Resume this conversation?" dialog | 1 |
| Where the session picker looks / `/loop`, `-p`, Agent SDK, and background sessions / Sessions in other worktrees and projects / Resume by session ID or name | 3 |
| Name your sessions | 2 |
| Use the session picker | 1 |
| Branch a session | 3 |
| Manage context within a session | 3 |
| Export and locate session data / Access conversations from scripts | 2 |
| Where transcripts are stored | 2 |
| Delete session data | 1 |
| Name the project directory yourself | 0 (multi-tenant config-dir naming; covered by CC1-07-24) |
| See also | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-07-1 | A session is a saved conversation tied to a project directory, saved continuously so it can be resumed, branched or switched. | intro | SAME | orchestrator.py:159-171,252; api.py:94-106 | NO | saved at run end and on stop/error, not after every step |
| CC1-07-2 | Entry points: `--continue` (latest here), `--resume` (picker / name / transcript path), `--from-pr`, `/resume`. | Resume | PARTIAL | api.py:96-106 (resume by session_id); api.py:275-285 (list) | NO | UI picks the chat |
| CC1-07-3 | Resuming a still-running background session attaches to it instead of loading the transcript. | Resume | SAME | api.py:96 (_sessions keeps the live Orchestrator) | NO | |
| CC1-07-4 | Resumed state: history; after a compaction, the last summary + unsummarised messages + everything since (summarised messages are not reloaded). | Restores | SAME | orchestrator.py:162,179 (the compacted message list is what is saved) | NO | |
| CC1-07-5 | A tool that was still running when the process ended is not rerun on resume. | Restores | PARTIAL | orchestrator.py:238-240,540-542 (a stop mid-tool saves an assistant tool call with no result) | CHECK | the saved history can hold a tool call without a result; add an "[interrupted by the user]" result when saving or loading so the template and the model see a closed call |
| CC1-07-6 | The model continues as before. | Restores | SAME | config.py:28 | NO | |
| CC1-07-7 | An `--agent` session keeps its agent (tools, model). | Restores | N/A | - | NO | |
| CC1-07-8 | The permission mode is restored on terminal resume (except bypass). | Restores | N/A | - | NO | approval mode is process-wide |
| CC1-07-9 | An active goal carries over (counters reset). | Restores | N/A | - | NO | |
| CC1-07-10 | Unexpired session-scoped scheduled tasks are restored; background Bash and monitor tasks are not. | Restores | SAME | orchestrator.py:250,407-412 (jobs end with the run) | NO | |
| CC1-07-11 | Background work that ended with the old process appears as a "did not finish" note that Claude reads with the next prompt. | Restores | MISSING | - | NO | jobs never outlive a run |
| CC1-07-12 | Session state needed by the tools must survive a resume. | Restores (harness check) | PARTIAL | orchestrator.py:159-169 (saves files_read, files_touched, todos, skills_loaded, recent_files); not saved: files_ranged, files_partial, read_stamps (tools/fs.py:71-93); load_state ignores the saved "effort" (orchestrator.py:163 vs 173-188) | ADOPT | bug from code reading: after a resume, a file that was read only in part counts as read whole (tools/fs.py:68), so write may replace it, and edits lose the changed-on-disk check; save and load files_ranged, files_partial and read_stamps |
| CC1-07-13 | Launch flags (`--mcp-config`, `--settings`, `--plugin-dir`, `--add-dir` ...) are not restored; settings files are re-read. | Restores | SAME | config.py:336-346 (settings re-read at start) | NO | |
| CC1-07-14 | Resume dialog estimates the share of the 5-hour limit a saved conversation would use. | Resume dialog | N/A | - | NO | plan limits |
| CC1-07-15 | Picker shows sessions of the current worktree (bg marked) and those that added this dir; Ctrl+W / Ctrl+A widen. | Picker | PARTIAL | api.py:275-285 (up to 100 sessions) | NO | not filtered per user |
| CC1-07-16 | `-p`, SDK and `/loop`-first sessions are hidden from the picker and `--continue` (resumable by ID). | Picker | N/A | - | NO | |
| CC1-07-17 | Resume by ID searches the current project then all others (only one match counts; else "No conversation found with session ID"); by name across the repo and worktrees (ambiguous -> picker or error). | Resume by ID or name | PARTIAL | api.py:96-106 | NO | |
| CC1-07-18 | Name sessions (`-n`, `/rename`, Ctrl+R, plan accept, claude.ai, desktop) to find and resume them by name. | Name | MISSING | - | NO | UI titles chats |
| CC1-07-19 | Unnamed sessions get a display name (dir + suffix, not a resume handle) and a generated title from the first prompt by a small model (none for `-p`). | Name | PARTIAL | api.py:279-281 (summarize_session) | NO | |
| CC1-07-20 | Picker rows show name/title/summary/first prompt, age, branch, size; failure to load prints "Failed to resume the conversation" and exits 1. | Picker | N/A | - | NO | UI |
| CC1-07-21 | `/branch [name]` or `--fork-session` copies the conversation into a new ID and switches to it; the original stays unchanged. | Branch | MISSING | - | CHECK | "try another way" from a chat point; needs copying the state file and a workspace copy |
| CC1-07-22 | After `/branch`: history copied; in-process "allow for session" grants kept (not across processes); background work keeps running and reports into the branch; Remote Control follows. | Branch | N/A | - | NO | |
| CC1-07-23 | The same session resumed in two terminals interleaves into one transcript. | Branch | SAME | api.py:302-304 (409 while a run is in progress for rewind) | NO | chat requests to a busy session are not serialised: see Doubts |
| CC1-07-24 | `/clear` starts empty (old session saved); `/compact [instructions]`; `/context`. | Context within a session | PARTIAL | api.py:89 (new chat); context.py:379 | NO | see CC1-04-22 / 29 |
| CC1-07-25 | `/export` writes a readable transcript; scripts use `-p --output-format json`, `-p --resume`, hook `transcript_path`, or the SDK. | Export | PARTIAL | api.py:349-354 (GET /sessions/{id}: trajectory records); hooks.py:404-410 (transcript_path) | NO | |
| CC1-07-26 | Transcripts are JSONL at `~/.claude/projects/<project>/<session-id>.jsonl` (project dir name from the path, over 200 chars truncated + hash); the format is internal and changes, so use the interfaces. | Where stored | SAME | config.py:132; trajectory.py:14-28 | NO | |
| CC1-07-27 | Location/retention knobs: `CLAUDE_CONFIG_DIR`, `CLAUDE_CODE_PROJECT_DIR_NAME`, `cleanupPeriodDays` (30), `desktopSessionCleanupPeriodDays`, `CLAUDE_CODE_TRANSCRIPT_LOCAL_GC`, `CLAUDE_CODE_SKIP_PROMPT_HISTORY`, `--no-session-persistence`. | Where stored | PARTIAL | config.py:299,326-333 (ARCNAVE_DATA_DIR) | NO | no retention sweep |
| CC1-07-28 | `claude purge` deletes a project's transcripts; `claude rm` on a background session keeps its transcript. | Delete | MISSING | - | NO | |

### Gaps (sessions)
- CC1-07-12 ADOPT (bug): resume loses files_ranged / files_partial / read_stamps (partial reads count as whole after resume).
- CC1-07-5 CHECK: close an interrupted tool call with a result on save/load.
- CC1-07-21 CHECK: branch a chat.

## Common workflows
URL: https://code.claude.com/docs/en/common-workflows.md | fetched: 2026-10-29 | raw: inv/raw/CC1/common-workflows.txt (517 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Common workflows (intro) | 0 (contents list) |
| Prompt recipes | 1 |
| Understand new codebases / Get a quick codebase overview | 1 |
| Find relevant code | 1 |
| Fix bugs efficiently | 1 |
| Refactor code | 1 |
| Work with tests | 2 |
| Create pull requests | 2 |
| Handle documentation | 1 |
| Work in notes and non-code folders | 2 |
| Work with images | 3 |
| Reference files and directories | 6 |
| Run Claude on a schedule | 2 |
| Ask Claude about its capabilities / Example questions | 1 |
| Resume previous conversations | 1 |
| Run parallel sessions with worktrees | 1 |
| Plan before editing | 1 |
| Delegate research to subagents | 1 |
| Pipe Claude into scripts | 1 |
| Next steps | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-08-1 | Recipes work on every surface; adapt wording. | Prompt recipes | N/A | - | NO | |
| CC1-08-2 | Explore broad to narrow; ask for conventions and a glossary of project terms. | Overview | N/A | - | NO | user guidance |
| CC1-08-3 | Find code by asking, then how parts interact, then trace the flow; use domain language. | Find relevant code | N/A | - | NO | |
| CC1-08-4 | Bugs: share the error and the reproduce command, say if intermittent; ask for options, then apply one. | Fix bugs | SAME | prompts.py:58-59 | NO | |
| CC1-08-5 | Refactor in small, testable increments; keep behaviour; run tests after. | Refactor | SAME | prompts.py:69-70 | NO | |
| CC1-08-6 | Tests follow existing patterns, frameworks and assertions found in the repo. | Work with tests | N/A | - | NO | |
| CC1-08-7 | Ask Claude for edge cases: error conditions, boundary values, unexpected inputs. | Work with tests | N/A | - | NO | |
| CC1-08-8 | PRs: Claude can summarise changes and run `gh pr create`; the session is linked to the PR (`--from-pr`). | Create PRs | N/A | - | NO | no git remote |
| CC1-08-9 | Review generated PRs and ask for risks before submitting. | Create PRs | N/A | - | NO | |
| CC1-08-10 | Docs: specify the style, ask for examples, verify against standards. | Documentation | N/A | - | NO | |
| CC1-08-11 | Claude works in any folder (notes, docs) like in code. | Non-code folders | SAME | prompts.py:32-35 | NO | |
| CC1-08-12 | Files are read fresh on each tool call, so outside edits are seen on the next read. | Non-code folders | SAME | tools/fs.py:224 | NO | |
| CC1-08-13 | Images: drag-drop, paste (Ctrl+V / Alt+V), or give a path; ask what it shows. | Images | SAME | api.py:118-126; tools/fs.py:215-219 | NO | |
| CC1-08-14 | Several images can be in one conversation; references like `[Image #1]` open in a viewer. | Images | SAME | context.py:152-169 ("Image k:" labels) | NO | |
| CC1-08-15 | Use images when text would be unclear (errors, designs, diagrams). | Images | SAME | prompts.py:26-28 | NO | |
| CC1-08-16 | `@file` includes the file content when it fits the Read limit (25,000 tokens; text over 256KB not included). | Reference files | DIFFERENT | api.py:118-126 (an attachment adds a manifest summary; the model reads the pages itself) | CHECK | for a small text upload the content could be included at once, as @-mention does |
| CC1-08-17 | `@dir` shows a listing, not contents; several files per message; relative or absolute paths. | Reference files | SAME | workspace.py:106 (files note lists exact /work paths) | NO | |
| CC1-08-18 | `@` references add CLAUDE.md files of that directory and its parents. | Reference files | N/A | - | NO | |
| CC1-08-19 | `@server:resource` fetches MCP resources. | Reference files | N/A | - | NO | |
| CC1-08-20 | `CLAUDE_CODE_DISABLE_FILE_MENTIONS=1` sends only paths with a note to read them. | Reference files | SAME | api.py:118-126 (paths + summary only) | NO | harness default equals this mode |
| CC1-08-21 | PreToolUse hooks do not run for @-included files (no tool call); use Read deny rules or disable mentions. | Reference files | SAME | api.py:118-126 (no content included, so reads go through tools and hooks) | NO | |
| CC1-08-22 | Scheduling options: cloud tasks, desktop tasks, GitHub Actions, `/loop`. | Schedule | PARTIAL | queue.py:5 (agent_task jobs) | NO | |
| CC1-08-23 | Scheduled prompts must state success and what to do with results, since they cannot ask questions. | Schedule | PARTIAL | tools/user.py:21 (no answer -> proceed with an assumption) | NO | |
| CC1-08-24 | Claude answers questions about its own features from current documentation. | Capabilities | MISSING | - | NO | not needed |
| CC1-08-25 | `claude --continue` resumes the latest session ("No conversation found to continue" if none). | Resume | SAME | api.py:104-105 | NO | |
| CC1-08-26 | `claude --worktree <name>` for isolated parallel sessions (needs one commit). | Worktrees | N/A | - | NO | |
| CC1-08-27 | Plan mode reads and proposes, no edits until approval (`--permission-mode plan`). | Plan before editing | PARTIAL | orchestrator.py:438-445 | NO | |
| CC1-08-28 | Delegate exploration to a subagent so only findings come back. | Subagents | SAME | subagents.py:129-133 | NO | |
| CC1-08-29 | Pipe data into `claude -p` like any Unix tool for CI and batch work. | Pipe | PARTIAL | api.py:81 (OpenAI-style endpoint) | NO | |

### Gaps (common-workflows)
- CC1-08-16 CHECK: include small text uploads directly.

## Set up Claude Code in a monorepo or large codebase
URL: https://code.claude.com/docs/en/large-codebases.md | fetched: 2026-10-29 | raw: inv/raw/CC1/large-codebases.txt (478 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Set up ... large codebase (intro) | 1 |
| What this guide covers / Settings on this page | 1 |
| The example monorepo | 0 (example tree) |
| Choose where to start Claude | 2 |
| Layer CLAUDE.md files by directory | 4 |
| Choose between per-directory CLAUDE.md and path-scoped rules | 1 |
| Exclude irrelevant CLAUDE.md files | 1 |
| Reduce what Claude reads / Block reads of generated and vendored code | 4 |
| Reduce file reads with code intelligence | 1 |
| Scope worktrees and file access / Check out only the directories you need | 1 |
| Grant access across packages or repositories | 2 |
| Add per-directory skills | 2 |
| Keep skills discoverable | 4 |
| Centralize conventions when layering stops scaling | 2 |
| Recommend the right plugin at session start | 1 |
| Put it together | 0 (combined example) |
| Scope and plan changes that span packages | 2 |
| Next steps | 1 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-11-1 | As a codebase grows, defaults can fill context with unrelated instructions and reads; scope Claude to the part a task touches. | intro | SAME | prompts.py:54-55 (grep first, read with offset/limit) | NO | |
| CC1-11-2 | Settings layer independently: per-directory CLAUDE.md, `claudeMdExcludes`, Read deny rules, code intelligence, sparse worktrees, `--add-dir`, per-directory skills, plugins. | Settings | N/A | - | NO | repo tooling |
| CC1-11-3 | Starting from the root gives access to every file with only the root CLAUDE.md at launch; from a subdirectory, only that subtree plus its and its ancestors' CLAUDE.md. | Where to start | N/A | - | NO | |
| CC1-11-4 | Project `.claude/settings.json` is not inherited from parent directories. | Where to start | N/A | - | NO | |
| CC1-11-5 | Split instructions: root file for repo-wide rules, one per subsystem for local conventions. | Layer CLAUDE.md | N/A | - | NO | |
| CC1-11-6 | Review instruction-file edits in PRs. | Layer CLAUDE.md | N/A | - | NO | |
| CC1-11-7 | Revisit instructions after major model releases: workarounds for an older model's limits become overhead. | Layer CLAUDE.md | SAME | CLAUDE.md (harness rule: proven fixes only, documented sources) | NO | applies to SYSTEM and skills when the served model changes |
| CC1-11-8 | A Stop hook can read the transcript and propose instruction updates while the gap is fresh. | Layer CLAUDE.md | PARTIAL | memory.py:60-78 (consolidation from session notes); hooks.py:404-410 (transcript_path in the hook payload) | NO | |
| CC1-11-9 | Per-directory CLAUDE.md (owned with the code) vs path-scoped rules (central, scattered paths). | CLAUDE.md vs rules | N/A | - | NO | |
| CC1-11-10 | `claudeMdExcludes` is a static list; to focus elsewhere, start from that directory. | Exclude | N/A | - | NO | |
| CC1-11-11 | Content searches respect .gitignore, so ignored build/dependency folders stay out of results. | Block reads | DIFFERENT | tools/fs.py:384-386,506-507 (hidden folders skipped) | NO | |
| CC1-11-12 | Checked-in generated/vendored code is blocked with Read deny rules (`/**/*` keeps the directory itself listable). | Block reads | N/A | - | NO | |
| CC1-11-13 | Deny rules cover the file tools and recognised Bash file commands and redirections; Grep/Glob results leave denied paths out best-effort; `grep -r`/`find` over a directory still show them; subprocesses are not covered. | Block reads | N/A | - | NO | |
| CC1-11-14 | Scope by settings file: repo (committed), yourself (`settings.local.json`; `//` absolute patterns from subdirectories), everyone (managed). | Block reads | N/A | - | NO | |
| CC1-11-15 | Code intelligence plugins (`/plugin install typescript-lsp@claude-plugins-official`) replace scans with definitions/references; need the server binary and network to GitHub. | Code intelligence | N/A | - | NO | |
| CC1-11-16 | `worktree.sparsePaths` checks out only listed directories (+ root files) for faster worktrees; `symlinkDirectories` avoids copies of node_modules; settings read from the start dir. | Worktrees | N/A | - | NO | |
| CC1-11-17 | `additionalDirectories` / `--add-dir` grant read+edit outside the working dir; relative paths resolve from the start dir. | Grant access | N/A | - | NO | sandbox exposes /work only |
| CC1-11-18 | `additionalDirectories` never loads CLAUDE.md or skills; `--add-dir` loads skills, and CLAUDE.md only with the env var. | Grant access | N/A | - | NO | |
| CC1-11-19 | Per-directory skills under `<dir>/.claude/skills/` load on demand when relevant. | Per-directory skills | N/A | - | NO | one skills dir |
| CC1-11-20 | A skill can be scoped by file pattern with `paths` frontmatter (loads automatically for matching files). | Per-directory skills | MISSING | skills.py:310-323 | NO | |
| CC1-11-21 | Skill scope: from a subdirectory, that dir + parents + user/enterprise; from the root, root skills + those of touched subdirectories (can reach hundreds). | Discoverable | N/A | - | NO | |
| CC1-11-22 | With many skills some lose their descriptions entirely; keep descriptions short and lead with words a request would contain. | Discoverable | SAME | prompts.py:160-166 (9 skills, full descriptions) | NO | rule for skill authors (GH1) |
| CC1-11-23 | Shared skills go at the repo root or in a plugin (namespaced `plugin:skill`). | Discoverable | N/A | - | NO | |
| CC1-11-24 | Find unused skills with OpenTelemetry `skill_activated` events (`OTEL_LOG_TOOL_DETAILS=1`, `invocation_trigger`). | Discoverable | PARTIAL | trajectory.py:23-28 (load_skill calls are logged as tool records) | NO | |
| CC1-11-25 | When layering stops scaling, move conventions into on-demand skills, centrally owned plugins, or an MCP code search/RAG index. | Centralize | SAME | index.py (local search index) | NO | |
| CC1-11-26 | A SessionStart hook can print a recommendation into context before the first prompt. | Recommend plugin | MISSING | hooks.py:355-360 (no SessionStart) | NO | |
| CC1-11-27 | Give Claude a whole cross-package change in one session so decisions stay consistent. | Span packages | N/A | - | NO | |
| CC1-11-28 | Plan in plan mode; the plan is written to a file and re-injected after each compaction. | Span packages | PARTIAL | orchestrator.py:811-812 (todo list re-attached, but only for one call: CC1-05-24) | ADOPT | covered by the CC1-05-24 fix |
| CC1-11-29 | Use hooks to run per-directory linters/type-checkers after edits. | Next steps | PARTIAL | hooks.py:355 (PostToolUse supported, none configured) | NO | |

### Gaps (large-codebases)
- CC1-11-28 ADOPT: same fix as CC1-05-24.

## Explore the .claude directory
URL: https://code.claude.com/docs/en/claude-directory.md | fetched: 2026-10-29 | raw: inv/raw/CC1/claude-directory.txt (301 lines) | method: curl-md
Note: the interactive file-tree explorer ("Click files in the tree") is a client component; its per-file text is not in the markdown. The file reference table below it is.

### Section ledger
| Section heading | rules |
|---|---|
| Explore the .claude directory (intro) | 2 |
| Explore the directory | 0 (interactive explorer, not in markdown) |
| What's not shown | 1 |
| Choose the right file | 1 |
| File reference | 2 |
| Frontmatter fields by file | 2 |
| Troubleshoot configuration | 0 (pointer) |
| Application data | 1 |
| Cleaned up automatically | 4 |
| Session scratchpad directory | 3 |
| Kept until you delete them | 1 |
| State files to keep | 0 (local credential files) |
| Plaintext storage | 2 |
| Clear local data | 1 |
| Related resources | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-03-1 | Instructions, settings, skills, subagents and memory come from the project dir and `~/.claude` (or `CLAUDE_CONFIG_DIR`); project files are committed, home files are personal. | intro | PARTIAL | config.py:129-138 (paths), 336-346 (one YAML + env) | NO | single deployment config |
| CC1-03-2 | Most users edit only CLAUDE.md and settings.json; the rest is optional. | intro | SAME | config.ui.yaml | NO | |
| CC1-03-3 | `managed-settings.json` overrides user settings (narrow exceptions); CLAUDE.local.md private; AGENTS.md alternative; plugins under `~/.claude/plugins`. | What's not shown | N/A | - | NO | |
| CC1-03-4 | Where a change belongs: context -> CLAUDE.md; allow/block -> permissions or hooks; scripts around tools -> hooks; env -> `env`; personal -> settings.local.json; `/name` prompts -> skills; specialised workers -> agents; orchestration -> workflows/*.js; MCP -> .mcp.json; response format -> output-styles. | Choose the right file | PARTIAL | config.py:255-258 (hooks), 238-241 (approvals); skills/; subagents.py:21-31 (kinds in code) | NO | subagent kinds are code, not files |
| CC1-03-5 | Overrides: managed settings > CLI flags > settings files; some env vars beat their setting. | File reference | SAME | config.py:3-4,336-346 (env over YAML over defaults) | NO | |
| CC1-03-6 | Files: CLAUDE.md, rules/*.md, settings.json, settings.local.json, .mcp.json, .worktreeinclude, skills/<name>/SKILL.md, commands/*.md (same mechanism as skills), output-styles/*.md, agents/*.md, workflows/*.js, agent-memory/<name>/, ~/.claude.json, projects/<p>/memory/, keybindings.json, themes/*.json. | File reference | PARTIAL | skills/; config.py:132-137 | NO | |
| CC1-03-7 | SKILL.md frontmatter fields: name, description, when_to_use, argument-hint, arguments, disable-model-invocation, user-invocable, allowed-tools, disallowed-tools, model, effort, context, agent, background, hooks, paths, shell, metadata, license, compatibility. | Frontmatter | PARTIAL | skills.py:275-293,314-320 (name, description, metadata.arcnave-depends; compatibility noted in docstring) | NO | CC2 / GH1 own skill fields; `when_to_use` could extend the catalog line |
| CC1-03-8 | Subagent frontmatter: name, description, tools, disallowedTools, model, permissionMode, maxTurns, autoCompactWindow, skills, mcpServers, hooks, memory, background, effort, isolation, color, initialPrompt, omitClaudeMd, experimental; output styles: name, description, keep-coding-instructions, force-for-plugin; rules: paths. | Frontmatter | PARTIAL | subagents.py:21-37,139-143 (kind, tools per kind, effort) | NO | CC2 covers subagents |
| CC1-03-9 | Anything that passes through a tool is written to the transcript in plaintext, plus the system prompt, tool definitions, parameters and loaded instruction files. | Application data | PARTIAL | orchestrator.py:619 (tool results cut to 4,000 chars), 756-761 | NO | system prompt and tool schemas are not logged; harder to replay a run exactly |
| CC1-03-10 | `cleanupPeriodDays` (default 30, minimum 1, 0 is a validation error) sweeps transcripts, subagent transcripts, spilled tool results, file history (100 checkpoints), plans, debug logs, caches, uploads, task lists; also orphaned worktrees. | Cleaned up | MISSING | - | NO | no retention sweep; data/spill and data/trajectories grow without bound |
| CC1-03-11 | Large tool outputs are spilled to `projects/<p>/<session>/tool-results/`. | Cleaned up | SAME | tools/base.py:137-146 (data/spill/<session>/) | NO | |
| CC1-03-12 | Subagent transcripts are kept beside the parent's and removed with it. | Cleaned up | SAME | subagents.py:60 (sub session id <parent>-sub...) | NO | |
| CC1-03-13 | Auto memory, `sessions/` liveness files, desktop transcripts have their own retention; bare mode or an unreadable settings file pauses the sweep (with a `/status` warning). | Cleaned up | N/A | - | NO | |
| CC1-03-14 | A per-session scratchpad directory holds temporary files (intermediate results, helper scripts, drafts) instead of `/tmp`; no permission prompt; lives under the temp dir; deleted with the transcript; hooks get `scratchpad_dir`. | Scratchpad | MISSING | prompts.py:38-39,54-55 (helpers and intermediate files go into /work with the deliverables); prompts.py:88-89 (Files line must leave them out) | CHECK | a /work scratch subfolder would keep deliverables apart from helper scripts in the workspace list (config.ui.yaml:76) |
| CC1-03-15 | To keep a scratchpad file, move it into the project. | Scratchpad | N/A | - | NO | |
| CC1-03-16 | Scratchpad needs a claude.ai login, the Anthropic API, and `enableArtifact` not false. | Scratchpad | N/A | - | NO | |
| CC1-03-17 | `history.jsonl`, `stats-cache.json`, remote-settings and policy caches are kept until deleted. | Kept until deleted | N/A | - | NO | |
| CC1-03-18 | Transcripts and history are not encrypted; OS permissions are the only protection; a `.env` read lands in the transcript. | Plaintext | SAME | trajectory.py:23-28 (plaintext JSONL); memory.py:47 (PII scrubbed only for memory notes) | NO | |
| CC1-03-19 | Reduce exposure: shorter `cleanupPeriodDays`, `CLAUDE_CODE_SKIP_PROMPT_HISTORY`, `--no-session-persistence`, deny reads of credential files. | Plaintext | PARTIAL | gates.py:64-85 (scan_pii) | NO | |
| CC1-03-20 | `claude purge [path] [--dry-run] [--yes] [--all] [-i]` deletes a project's transcripts, memory, tasks, debug, file history and history lines after one confirmation; scratchpad and temp images are not touched. | Clear local data | MISSING | api.py:362-368 (memory forget only) | NO | |

### Gaps (claude-directory)
- CC1-03-14 CHECK: a scratch folder for helper files, apart from deliverables.
- CC1-03-10 (NO for now): no retention sweep for data/spill and trajectories (disk growth on the VM).

## Output styles
URL: https://code.claude.com/docs/en/output-styles.md | fetched: 2026-10-29 | raw: inv/raw/CC1/output-styles.txt (204 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Output styles (intro) | 3 |
| Built-in output styles | 1 |
| Default | 1 |
| Proactive | 3 |
| Concise | 3 |
| Explanatory | 2 |
| Learning | 2 |
| Change your output style | 4 |
| Create a custom output style | 4 |
| Frontmatter reference | 2 |
| Choose between an output style and other features | 1 |
| How output styles work | 4 |
| Related resources | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-16-1 | An output style sets role, tone and response format for every response of a session, so the user need not repeat it. | intro | DIFFERENT | prompts.py:82-90 (one fixed final_answer format) | CHECK | a per-chat "short answers" vs "explain step by step" switch is the documented way to vary length without editing SYSTEM |
| CC1-16-2 | A custom style can make Claude something other than an engineer (writing assistant, data analyst). | intro | SAME | prompts.py:32-35 (general assistant identity) | NO | |
| CC1-16-3 | A style is an instruction, not a guarantee; project knowledge -> CLAUDE.md; must-happen -> hook. | intro | SAME | config.py:6-7 | NO | |
| CC1-16-4 | Four built-ins (Proactive, Concise, Explanatory, Learning) keep the default instructions and add their own. | Built-in | N/A | - | NO | |
| CC1-16-5 | Default = no style instructions; the standard engineering system prompt. | Default | SAME | prompts.py:32 | NO | |
| CC1-16-6 | Proactive: start at once, make reasonable assumptions on routine decisions, no plan mode unless asked. | Proactive | SAME | tools/user.py:72-77 ("for small details, pick the sensible default and say which one you chose"); prompts.py:92-95 | NO | |
| CC1-16-7 | Proactive still checks in conversation before deleting data or changing shared/production systems (separate from permission prompts). | Proactive | SAME | prompts.py:75-80 (confirm_action) | NO | |
| CC1-16-8 | A style does not change the permission mode. | Proactive | SAME | approvals.py | NO | |
| CC1-16-9 | Concise: the first sentence states the outcome or answer; no lead-in, step narration or closing recap; simple questions in one to three sentences; same thoroughness of work. | Concise | PARTIAL | prompts.py:84-86 (result first; no narration of checks) but also "then explain it step by step" | NO | the harness default is closer to Explanatory for students; owner choice of format |
| CC1-16-10 | Concise still writes in full when asked for detail, and for error reports, failing tests, security warnings and destructive-action confirmations. | Concise | SAME | prompts.py:87 ("Say plainly what is not done or still uncertain") | NO | |
| CC1-16-11 | Concise requires v2.1.237+. | Concise | N/A | - | NO | |
| CC1-16-12 | Explanatory adds 2-3 point `Insight` blocks in the conversation (not in files) explaining choices. | Explanatory | N/A | - | NO | |
| CC1-16-13 | Explanatory and Learning produce longer responses by design (more output tokens). | Explanatory | N/A | - | NO | |
| CC1-16-14 | Learning leaves real design decisions for the user (`TODO(human)`), sends a Context / Your Task / Guidance request, waits, then gives one Insight. | Learning | N/A | - | NO | |
| CC1-16-15 | Claude handles routine parts itself in Learning mode. | Learning | N/A | - | NO | |
| CC1-16-16 | Switch with `/output-style <style>` (lists when no argument; works in -p/SDK/Remote Control for built-ins), `/config`, VS Code menu, or `outputStyle` in settings (saved to settings.local.json). | Change style | MISSING | - | NO | |
| CC1-16-17 | `outputStyle` is case-sensitive (a mismatch gives Default); the command ignores case. | Change style | N/A | - | NO | |
| CC1-16-18 | `~/.claude/settings.json` sets a cross-project default; project settings win. | Change style | N/A | - | NO | |
| CC1-16-19 | A mid-session switch applies from the next message (v2.1.251+). | Change style | N/A | - | NO | |
| CC1-16-20 | Custom style = Markdown with frontmatter; file name is the name unless set; saved at user, project or managed level; nested project dirs: the closest wins. | Create | N/A | - | NO | |
| CC1-16-21 | `keep-coding-instructions: true` keeps the engineering section; leave it out for non-engineering roles. | Create | N/A | - | NO | |
| CC1-16-22 | Style files are read at start; edits need a restart. | Create | N/A | - | NO | |
| CC1-16-23 | Plugins can ship styles. | Create | N/A | - | NO | |
| CC1-16-24 | All frontmatter fields optional (name, description, keep-coding-instructions default false, force-for-plugin default false); misspelled fields ignored; bad YAML loads with no fields. | Frontmatter | N/A | - | NO | |
| CC1-16-25 | `force-for-plugin` applies a plugin's style automatically (first loaded wins). | Frontmatter | N/A | - | NO | |
| CC1-16-26 | Choose: style (every response), CLAUDE.md (knowledge), skill (one task type), hook (guaranteed), subagent (focused helper), `--append-system-prompt` (an addition at launch). | Choose | SAME | - | NO | |
| CC1-16-27 | The active style's instructions go with every request. | How it works | N/A | - | NO | |
| CC1-16-28 | Custom styles drop the built-in engineering section of the full prompt unless `keep-coding-instructions`; the short prompt has no such section (`CLAUDE_CODE_SIMPLE_SYSTEM_PROMPT=0` selects the full one). | How it works | N/A | - | NO | |
| CC1-16-29 | Styles apply to the main conversation and forks, not to other subagents (they have their own prompt). | How it works | SAME | subagents.py:21-31 | NO | |
| CC1-16-30 | A style adds input tokens, reduced by caching after the first request. | How it works | N/A | - | NO | |

### Gaps (output-styles)
- CC1-16-1 CHECK: per-chat response-style switch (short vs step-by-step) delivered as a message, not a SYSTEM edit.

## Commands
URL: https://code.claude.com/docs/en/commands.md | fetched: 2026-10-29 | raw: inv/raw/CC1/commands.txt (190 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Commands (intro) | 4 |
| Commands across a typical workflow | 1 |
| All commands (table, every command below) | 44 |
| How the command menu matches what you type | 1 (terminal menu matching) |
| MCP prompts | 1 |
| See also | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-14-1 | `/` lists available commands; a command is recognised only at the start of a message; the rest is its arguments. | intro | MISSING | api.py:81-90 (text goes to the agent as is) | NO | chat UI has buttons instead |
| CC1-14-2 | Up to six skills can be chained at the start of one message (`/skill-a /skill-b do X`), each getting the trailing text. | intro | MISSING | - | NO | user-invoked skills do not exist in the harness |
| CC1-14-3 | A command sent while Claude responds is queued until the turn ends; `/status`, `/tasks`, `/usage` (and dialogs in fullscreen) run at once. | intro | PARTIAL | api.py:340-346 (stop works mid-run); api.py:302-304 | NO | |
| CC1-14-4 | Bundled skills are prompts handed to Claude (`/verify` user-only since v2.1.215); bundled workflows fan out (`/deep-research` user-only). | intro | N/A | - | NO | |
| CC1-14-5 | Typical flow: `/init` + `/memory`, `/mcp`, `/permissions`; `/plan`, `/model`, `/effort`, `/context`, `/compact`, `/btw`; `/tasks`, `/background`, `/batch`; `/diff`, `/code-review`, `/security-review`; `/clear`, `/resume`, `/branch`, `/fork`, `/teleport`, `/remote-control`; `/rewind`, `/doctor`, `/debug`, `/feedback`. | Typical workflow | PARTIAL | api.py:275-354 (sessions, rewind, cancel, detail), 357-368 (memory) | NO | |
| CC1-14-6 | `/add-dir`, `/cd`: add a working directory / move the session (network paths refused; DirectoryAdded hooks). | All commands | N/A | - | NO | fixed /work |
| CC1-14-7 | `/advisor [model\|off]`: consult a second model at key moments (fable, opus, sonnet or an ID). | All commands | MISSING | - | NO | see CC1-19 |
| CC1-14-8 | `/agents`, `/list-agents` (`/peers`): subagent definitions; messageable agents. | All commands | N/A | - | NO | |
| CC1-14-9 | `/artifacts`, `/artifact-capabilities`, `/artifact-diagramming`, `/design*`, `/slides`, `/dataviz`: artifact and design skills (claude.ai). | All commands | PARTIAL | skills/chart, skills/pptx-deck | NO | chart/pptx skills are the local equivalents (GH1 compares) |
| CC1-14-10 | `/auto-mode-setup`, `/permissions` (`/allowed-tools`), `/fewer-permission-prompts`, `/sandbox`: permission rules, auto mode, sandbox. | All commands | N/A | - | NO | CC2 |
| CC1-14-11 | `/autocompact [auto\|<tokens>]` sets the auto-compact window and saves it. | All commands | PARTIAL | config.py:102-103 | NO | config, not per chat |
| CC1-14-12 | `/autofix-pr`, `/install-github-app`, `/install-slack-app`, `/web-setup`, `/remote-env`, `/teleport`, `/remote-control` (`/rc`), `/desktop`, `/mobile`, `/ide`, `/chrome`, `/claude-in-chrome`: integrations. | All commands | N/A | - | NO | cloud/IDE integrations |
| CC1-14-13 | `/background` (`/bg`), `/fork`, `/subtask`, `/stop`, `/tasks` (`/bashes`): background sessions, forked subagents, background work list. | All commands | PARTIAL | tools/shell.py:32-35 (background jobs); subagents.py | NO | no task list in the UI |
| CC1-14-14 | `/subtask <task>`: a background forked subagent with the full conversation; its result returns here. | All commands | MISSING | - | CHECK | same as CC1-15-28 |
| CC1-14-15 | `/batch <instruction>`: research, split into 5-30 units, plan, then one background subagent per unit in a worktree; each tests and publishes. | All commands | PARTIAL | subagents.py:112-125 | NO | |
| CC1-14-16 | `/branch [name]`: branch the conversation and switch to it. | All commands | MISSING | - | CHECK | CC1-07-21 |
| CC1-14-17 | `/btw [question]`: side question without adding to the conversation. | All commands | MISSING | - | NO | |
| CC1-14-18 | `/bug` (`/share`), `/feedback`: product feedback with a consent screen. | All commands | N/A | - | NO | |
| CC1-14-19 | `/claude-api`: Claude API reference skill. | All commands | N/A | - | NO | |
| CC1-14-20 | `/clear [name]` (`/reset`, `/new`): new empty conversation; the old one stays resumable. | All commands | SAME | api.py:89 | NO | |
| CC1-14-21 | `/code-review`, `/review`, `/ultrareview`, `/security-review`, `/simplify`: diff reviews (simplify = four parallel cleanup reviewers, no bug hunting). | All commands | PARTIAL | subagents.py:27-30 (checker) | NO | code product |
| CC1-14-22 | `/color`, `/theme`, `/tui`, `/focus`, `/scroll-speed`, `/statusline`, `/terminal-setup`, `/keybindings`, `/vim` (removed), `/voice`, `/radio`, `/stickers`, `/passes`, `/powerup`, `/help`, `/exit` (`/quit`): terminal UI. | All commands | N/A | - | NO | terminal UI |
| CC1-14-23 | `/compact [instructions]`: summarise with an optional focus. | All commands | MISSING | - | CHECK | CC1-04-22 |
| CC1-14-24 | `/config [key=value]` (`/settings`): settings panel or direct set; some settings need panel confirmation to turn on. | All commands | N/A | - | NO | |
| CC1-14-25 | `/context [all]`: context grid with optimisation suggestions and an over-limit warning naming the command that frees space. | All commands | MISSING | - | CHECK | CC1-04-29 |
| CC1-14-26 | `/copy [N]`, `/export [filename]`: copy a response / export the conversation as text. | All commands | PARTIAL | api.py:349-354 | NO | |
| CC1-14-27 | `/usage` (`/cost`, `/stats`), `/insights`, `/skill-doctor`: cost, limits, activity; session analysis report; per-skill context cost and use. | All commands | PARTIAL | prompts.py:150-157 (receipt) | NO | CC1-20 |
| CC1-14-28 | `/debug [description]`, `/doctor [prompt-audit]` (`/checkup`), `/heapdump`, `/status`, `/release-notes`: diagnostics. | All commands | PARTIAL | api.py:377-390 (/health) | NO | CC1-22/23 |
| CC1-14-29 | `/deep-research <question>`: workflow fanning out web searches, cross-checking sources, cited report. | All commands | PARTIAL | skills/research/SKILL.md; subagents.py:112-125 | OWNER | no web_search (owner) |
| CC1-14-30 | `/diff`: review working-tree changes including Claude's edits. | All commands | PARTIAL | workspace.py:43-44 (diff_stat) | NO | |
| CC1-14-31 | `/effort [level\|auto\|status\|ultracode]`: `low`..`xhigh`, `max` (session-only). | All commands | SAME | api.py:90 (effort per message) | NO | |
| CC1-14-32 | `/fast [on\|off]`: fast mode toggle. | All commands | N/A | - | NO | CC1-18 |
| CC1-14-33 | `/goal [condition\|clear]`: keep working across turns until a condition holds. | All commands | MISSING | - | CHECK | CC1-24 |
| CC1-14-34 | `/hooks`: view hook config; `/update-config`: Claude edits settings.json from a description. | All commands | N/A | - | NO | |
| CC1-14-35 | `/import`, `/init`: bring in other tools' config; start CLAUDE.md. | All commands | N/A | - | NO | |
| CC1-14-36 | `/login`, `/logout`, `/upgrade`, `/usage-credits`, `/rate-limit-options`, `/privacy-settings`, `/setup-bedrock`, `/setup-vertex`, `/team-onboarding`: account and provider. | All commands | N/A | - | NO | |
| CC1-14-37 | `/loop [interval] [prompt]` (`/proactive`): repeat a prompt while open; self-paced without an interval. `/schedule` (`/routines`): cloud schedules. | All commands | MISSING | - | NO | |
| CC1-14-38 | `/mcp [...]`, `/plugin`, `/reload-plugins`, `/reload-skills`, `/plugin-authoring`: MCP, plugins, re-scan skills. | All commands | PARTIAL | skills.py:306-327 (reload exists, no route) | NO | |
| CC1-14-39 | `/memory`: edit instruction files, toggle and view auto memory. | All commands | PARTIAL | api.py:357-368 | NO | CC1-06 |
| CC1-14-40 | `/model [model]`: switch and save as default; arrows adjust effort; confirm while cache is warm. | All commands | N/A | - | NO | one model |
| CC1-14-41 | `/output-style [style]`. | All commands | MISSING | - | CHECK | CC1-16-1 |
| CC1-14-42 | `/plan [description]`, `/ultraplan` (removed): plan mode. | All commands | PARTIAL | orchestrator.py:438-445 | NO | |
| CC1-14-43 | `/recap`: one-line session summary on demand (and automatically after being away). | All commands | MISSING | - | NO | |
| CC1-14-44 | `/rename [name]`: rename (auto-name from history; control chars replaced; 200-char cap; empty rejected). | All commands | MISSING | - | NO | |
| CC1-14-45 | `/resume [session]` (`/continue`). | All commands | SAME | api.py:96-106 | NO | |
| CC1-14-46 | `/rewind` (`/checkpoint`, `/undo`): rewind code and/or conversation, or summarise. | All commands | PARTIAL | api.py:287-337 | NO | CC1-12 |
| CC1-14-47 | `/run`, `/verify`, `/run-skill-generator`: launch and drive the app to see a change work, not only tests. | All commands | PARTIAL | tools/browser.py:36 (check_page for web pages) | NO | |
| CC1-14-48 | `/skills`: list skills, sort by tokens, toggle visibility. | All commands | PARTIAL | prompts.py:160-166 | NO | |
| CC1-14-49 | `/workflows`, `/workflow-authoring`: watch/pause/resume/save workflows; script API reference. | All commands | MISSING | - | NO | CC1-25 |
| CC1-14-50 | Menu matching: highlight only on name/alias match ignoring separators; typos highlight nothing and `Enter` reports Unknown command; unavailable commands hidden ("No commands match"); hidden commands appear only when typed in full. | Menu matching | N/A | - | NO | terminal UI |
| CC1-14-51 | MCP servers can expose prompts as commands. | MCP prompts | N/A | - | NO | |

### Gaps (commands)
- no new ADOPT; CHECK items point to CC1-04-22/29, CC1-07-21, CC1-15-28, CC1-16-1, CC1-24.

## Interactive mode
URL: https://code.claude.com/docs/en/interactive-mode.md | fetched: 2026-10-29 | raw: inv/raw/CC1/interactive-mode.txt (860 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Interactive mode / Keyboard shortcuts / General controls | 4 (the rest terminal keybindings) |
| Text editing / Word boundaries / Theme and display / Multiline input | 0 (terminal keybindings) |
| Quick commands | 1 |
| Transcript viewer | 1 |
| Voice input | 0 (terminal UI) |
| Commands / Complete a command mid-prompt | 0 (terminal menu; see CC1-14) |
| Vim editor mode (+ Mode switching, Remap INSERT-mode, Navigation, Editing, Text objects, Visual mode, Cancel a question in vim mode) | 0 (terminal editor keys) |
| Command history / Bring back a cleared draft / Reverse search with Ctrl+R | 1 |
| Background Bash commands / How backgrounding works | 7 |
| Shell mode with `!` prefix | 3 |
| Queue messages while Claude works / When Claude Code sends what you queued / Background a session with messages queued / Take back what you queued | 4 |
| Prompt suggestions / When Claude Code skips suggestions / Turn prompt suggestions off | 2 |
| You should know suggestions / Cost of checks / Answer a note / Turn off | 3 |
| Emoji shortcodes / Check spelling as you type (+ Prerequisites, Turn on/off, What it underlines, When it underlines nothing) | 0 (terminal input aids) |
| Invisible characters in prompts | 2 |
| Review changes with /diff / Diff panel / Diff dialog | 2 |
| Side questions with /btw | 4 |
| Task list | 4 |
| Session recap | 2 |
| Wait for a usage limit to reset / Cancel the wait / Start a wait yourself / Turn automatic continue off | 2 |
| PR review status / GitLab merge requests / Issue reference links | 0 (git hosting UI) |
| See also | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-13-1 | Ctrl+C interrupts a running operation; Esc stops the response or tool call mid-turn, keeps the work so far, then sends queued messages. | General controls | SAME | api.py:340-346; orchestrator.py:238-240 | NO | stop button |
| CC1-13-2 | Ctrl+X Ctrl+K stops all running background subagents (press twice within 3 s). | General controls | PARTIAL | api.py:340-346 (cancelling the run also ends child runs and jobs: orchestrator.py:250) | NO | |
| CC1-13-3 | Ctrl+B backgrounds the running Bash command or agent; Ctrl+T toggles the task checklist (not the background view). | General controls | PARTIAL | orchestrator.py:213-214 (todo events to the UI) | NO | |
| CC1-13-4 | Double Esc on an empty prompt opens rewind; with text, clears it into history. | General controls | PARTIAL | api.py:287 | NO | |
| CC1-13-5 | `!` at the start runs a shell command directly and adds its output to the session; `@` mentions files. | Quick commands | MISSING | - | NO | chat users do not need a shell |
| CC1-13-6 | Transcript viewer (Ctrl+O) shows tool usage with timestamps and the model per message. | Transcript viewer | SAME | api.py:349-354; trajectory.py | NO | |
| CC1-13-7 | Input history per working directory; identical consecutive prompts recorded once; recalled pasted text is resent in full. | Command history | N/A | - | NO | terminal |
| CC1-13-8 | A background command returns a task ID at once; Claude can answer new prompts while it runs. | Background Bash | PARTIAL | tools/shell.py:132-146 | NO | jobs end with the run (CC1-15-47) |
| CC1-13-9 | A command at its timeout moves to the background unless it starts with `sleep`; `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS` / bare mode stop it instead. | Background Bash | SAME | tools/shell.py:150-164 | NO | |
| CC1-13-10 | Output goes to a file read with the Read tool; tasks have unique IDs. | Background Bash | SAME | tools/shell.py:12-13,145 | NO | |
| CC1-13-11 | Background tasks are cleaned up at exit, including detached processes (setsid, timeout) on macOS/Linux. | Background Bash | SAME | orchestrator.py:407-412; sandbox.py:166 (setsid in preexec, so the process group can be killed) | NO | |
| CC1-13-12 | A task whose output passes 5 GB is terminated with a stderr note. | Background Bash | PARTIAL | config.py:52 (RLIMIT_FSIZE 2048 MB, no note) | NO | |
| CC1-13-13 | Under critical memory pressure, background tasks of a session idle 30+ minutes are stopped (`CLAUDE_CODE_DISABLE_BG_SHELL_PRESSURE_REAP=1` off). | Background Bash | N/A | - | NO | |
| CC1-13-14 | Local sessions: no time limit on background commands; unattended runs: time limit; a foreground subagent's command ends with it. | Background Bash | DIFFERENT | orchestrator.py:250 | NO | see CC1-15-47 |
| CC1-13-15 | `!` shell mode adds the command and output to context, runs outside the sandbox (unless strict), and Claude responds to the output automatically (`respondToBashCommands: false` to just add it). | Shell mode | N/A | - | NO | |
| CC1-13-16 | Shell mode history autocomplete and path autocomplete. | Shell mode | N/A | - | NO | |
| CC1-13-17 | Pasting text that starts with `!` enters shell mode. | Shell mode | N/A | - | NO | |
| CC1-13-18 | Messages typed while Claude works are queued; if Claude is running tool calls, the message is passed as soon as they finish, within the same turn; leftovers go out in order when the turn ends. | Queue messages | MISSING | api.py:81-109 | CHECK | same as CC1-01-47 |
| CC1-13-19 | Queued commands and shell commands wait until the turn ends and run in order. | Queue messages | N/A | - | NO | |
| CC1-13-20 | Ctrl+Enter sends queued messages now (work that can background keeps running; otherwise the turn is interrupted). | Queue messages | MISSING | - | NO | |
| CC1-13-21 | `/model`, `/effort`, `/fast` apply at once; `/effort` takes effect on the next message (or mid-turn if a message is queued during tool calls). | Queue messages | SAME | api.py:90 (effort per message) | NO | |
| CC1-13-22 | After each reply a short cached background request suggests the next prompt (skipped with a cold cache, after an error, in plan mode, near the usage limit); `promptSuggestionEnabled` / `CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION`. | Prompt suggestions | MISSING | - | NO | |
| CC1-13-23 | In print mode no suggestions unless `--prompt-suggestions` with stream-json. | Prompt suggestions | N/A | - | NO | |
| CC1-13-24 | "You should know": an optional side agent (same model, no tools) rereads the conversation and shows one note about a missed tradeoff or a result that may be off; the main agent sees it only if the user sends it; off by default. | You should know | MISSING | - | NO | built-in mod, off by default |
| CC1-13-25 | Its checks cost several thousand instruction tokens each, billed in full; known topics are stored and not repeated. | You should know | N/A | - | NO | |
| CC1-13-26 | Answer a note: Learn more / Knew this already / Dismiss; turn off via `/plugin disable`. | You should know | N/A | - | NO | |
| CC1-13-27 | Invisible Unicode (tag characters, bidirectional controls, zero-width spaces) is removed from the prompt and pasted text before sending, keeping the joiners Persian and Indic scripts need and emoji selectors; a prompt that had any removed is shown back for review ("Removed N invisible characters"). | Invisible characters | MISSING | api.py:81-90 (user text used as is); ingest.py:128-137 (only Tamil page cleanup) | ADOPT | strip tag chars (U+E0000-E007F), bidi controls and U+200B from user messages and attachment text before the agent sees them; KEEP U+200C/U+200D (Tamil and other Indic text use them) |
| CC1-13-28 | On a command-line prompt the cleaned text is sent with a notice (or held for review if it would start with `/`). | Invisible characters | N/A | - | NO | |
| CC1-13-29 | `/diff` shows working-tree changes and per-turn views of Claude's own edits; bash changes appear only in the working-tree view. | /diff | PARTIAL | workspace.py:43-44,71-77 (git per message) | NO | |
| CC1-13-30 | Diff panel: refreshes after each edit or shell command; `ask` attaches one file's diff to the next prompt; test and generated files hidden by default. | /diff | MISSING | - | NO | UI |
| CC1-13-31 | `/btw` answers from what is already in context (messages, replies, tool results), with no tools; the Q&A never enters history; the newest 20 exchanges are replayed with each ask. | /btw | MISSING | - | NO | |
| CC1-13-32 | `/btw` runs while Claude works without interrupting; single response; `f` forks it into a background subagent with tools. | /btw | MISSING | - | NO | |
| CC1-13-33 | If `/btw` writes tool calls as text, the answer ends with a note that nothing ran. | /btw | MISSING | - | NO | |
| CC1-13-34 | Use `/btw` for what Claude already knows, a subagent to find out something new. | /btw | N/A | - | NO | |
| CC1-13-35 | The task list shows pending / in progress / complete; it fills only where the task tools exist (Opus 4.7, Sonnet 4.6, Haiku 4.5 and older by default; unrecognised model IDs: empty unless `CLAUDE_CODE_ENABLE_TODO_TOOLS=1`). | Task list | DIFFERENT | tools/todo.py:13-46 (always on) | NO | see CC1-15-96 |
| CC1-13-36 | Up to five tasks shown; "show me all tasks" / "clear all tasks" by asking. | Task list | SAME | tools/todo.py:40 (up to 30 items) | NO | |
| CC1-13-37 | Tasks persist across compactions. | Task list | PARTIAL | orchestrator.py:811-812,491-494 (re-attached for one call only) | ADOPT | CC1-05-24 |
| CC1-13-38 | `CLAUDE_CODE_TASK_LIST_ID` shares a task list across sessions. | Task list | N/A | - | NO | |
| CC1-13-39 | After 3+ minutes away (terminal unfocused, 3+ turns) a one-line recap is generated in the background; `/recap` on demand; capped at 400 characters; never in -p. | Session recap | MISSING | - | NO | |
| CC1-13-40 | Recap is on by default; off in `/config`. | Session recap | N/A | - | NO | |
| CC1-13-41 | When a claude.ai usage limit stops Claude mid-task, Claude Code waits and continues the task itself after the reset (no resend of the last message); re-arms at most twice; ends on a new prompt, exit, account change, clear/rewind, blocked continuation. | Usage limit wait | N/A | - | NO | plan limits |
| CC1-13-42 | No automatic wait for resets more than 24 h away, background or -p sessions, API keys; `autoContinueAtUsageLimit: false` turns it off. | Usage limit wait | N/A | - | NO | |

### Gaps (interactive-mode)
- CC1-13-27 ADOPT: strip invisible Unicode from user messages (keep U+200C/U+200D for Tamil).
- CC1-13-37 ADOPT: tasks must persist after compaction (CC1-05-24).
- CC1-13-18 CHECK: queued mid-run messages (CC1-01-47).

## Model configuration
URL: https://code.claude.com/docs/en/model-config.md | fetched: 2026-10-29 | raw: inv/raw/CC1/model-config.txt (1096 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Model configuration / Available models | 1 |
| Model aliases | 2 |
| Work with Fable / Fable and usage credits | 2 |
| Setting your model / Set a default model for new sessions / A new session starts on a different model | 4 |
| Restrict model selection / Surface coverage / Default model behavior / Enforce the allowlist / Control the model users run on / Merge behavior / Mantle model IDs / Block specific models / Organization model restrictions | 1 (org admin) |
| Organization default model / Organization effort limits | 1 (org admin) |
| Special model behavior / `default` / `opusplan` | 2 |
| Fallback model chains | 3 |
| Automatic model fallback (+ Effort after fallback, Check what triggered, Ask before switching, Enable on Bedrock/Agent Platform/Foundry, Security research and biology) | 2 |
| Adjust effort level | 5 |
| Choose an effort level | 3 |
| Use ultrathink for one-off deep reasoning | 1 |
| Set the effort level / Check the effort level / When a new effort level starts / Send no effort level | 3 |
| Adaptive reasoning and fixed thinking budgets | 2 |
| Extended thinking | 3 |
| Extended context (+ Select 1M, Context window behind an LLM gateway, Turn off 1M, Haiku 5.5) | 2 |
| Context window and auto-compaction / Set the auto-compact window / Values and warnings | 3 |
| Default auto-compact thresholds | 2 |
| Correct the window for a gateway or custom model ID / Which IDs `CLAUDE_CODE_MAX_CONTEXT_TOKENS` applies to | 2 |
| Checking your current model / Add a custom model option | 1 |
| Environment variables / Pin models for third-party deployments / Customize pinned model display and capabilities / Override model IDs per version | 1 |
| Prompt caching configuration | 0 (same as CC1-05-49) |
| Version history | 0 (alias history) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-17-1 | `model` takes an alias or a full name (provider forms: Bedrock ARN, Foundry deployment, Vertex version); `ANTHROPIC_BASE_URL` changes where requests go, not which model answers. | Available models | SAME | config.py:27-28 (base_url + served model name) | NO | |
| CC1-17-2 | Aliases `default`, `best`, `fable`, `sonnet`, `opus`, `haiku`, `sonnet[1m]`, `opus[1m]`, `opusplan`; they move to newer versions over time, pin with a full ID. | Aliases | N/A | - | NO | one local model |
| CC1-17-3 | Aliases resolve differently per provider (e.g. Anthropic API: Opus 5.5 / Sonnet 5.5 / Haiku 5.5). | Aliases | N/A | - | NO | |
| CC1-17-4 | Fable: describe the outcome not the steps, hand it ambiguous problems, skip verification reminders, size up larger tasks. | Work with Fable | DIFFERENT | prompts.py:69-70 (explicit check rule) | NO | Qwen needs the check reminder; the advice is model-specific |
| CC1-17-5 | Fable usage may bill to usage credits with a consent prompt (held `dialogExpiry`, 5 min, when nobody is at the terminal). | Fable credits | N/A | - | NO | billing |
| CC1-17-6 | Model priority: `/model` in session > `--model` > `ANTHROPIC_MODEL` > `model` setting > `ANTHROPIC_DEFAULT_MODEL`. | Setting your model | N/A | - | NO | |
| CC1-17-7 | Switching the session model also switches subagents that inherit it; pin a smaller subagent with its own `model`. | Setting your model | SAME | subagents.py:62 (child uses ctx.llm) | NO | |
| CC1-17-8 | Resumed sessions keep their model; a retired/excluded one falls through precedence. | Setting your model | SAME | config.py:28 | NO | |
| CC1-17-9 | A mistyped model is not validated up front ("There's an issue with the selected model" on the first request); retirement/remap warnings at start. | Setting your model | PARTIAL | llm.py:345-372 (models_sync / context_window read from /v1/models) | NO | |
| CC1-17-10 | Admin model allowlists (`availableModels`, `enforceAvailableModels`, `deniedModels`, `availableModelsMatch`), organization restrictions, organization default model, `maxEffortLevel` and per-role effort caps. | Restrict / org | N/A | - | NO | org admin |
| CC1-17-11 | `default` resolves per account type (Opus 5.5 on most; Foundry Sonnet 4.5); Fable is never the default. | default | N/A | - | NO | |
| CC1-17-12 | `opusplan`: Opus in plan mode, Sonnet for execution; each phase keeps its model's window. | opusplan | N/A | - | NO | |
| CC1-17-13 | Fallback chains: on overloaded/unavailable/non-retryable server errors switch to the next model (at most 3), for the current turn only, with a notice; never for auth, billing, rate-limit, request-size or transport errors. | Fallback chains | MISSING | llm.py:183-207 (retries the same model only) | NO | one served model |
| CC1-17-14 | Compaction never falls back to a model with a smaller window than the primary (it would cut the conversation). | Fallback chains | N/A | - | NO | |
| CC1-17-15 | Subagents use the fallback chain too and continue on the accepting model. | Fallback chains | N/A | - | NO | |
| CC1-17-16 | Safety-classifier content fallback (cyber/biology) re-runs a flagged request on another model; effort level carries over; `switchModelsOnFlag`. | Automatic fallback | N/A | - | NO | Anthropic classifiers |
| CC1-17-17 | The first request can trip the classifier on workspace context alone; `claude --safe-mode` disables customisations to test. | Automatic fallback | N/A | - | NO | |
| CC1-17-18 | Effort controls adaptive reasoning: the model decides whether and how much to think per step. | Adjust effort | DIFFERENT | config.py:33-36,120-125 (reasoning_effort + a fixed thinking_token_budget per request) | OWNER | budgets 6K/12K/24K are an owner decision |
| CC1-17-19 | Levels per model: Fable and 5.x/4.8/4.7 `low`..`max`; 4.6 `low`,`medium`,`high`,`max`; an unsupported level runs as the highest supported below it. | Adjust effort | SAME | config.py:33 (Qwen3.8: low, medium, xhigh) | NO | mapping in EffortProfile |
| CC1-17-20 | Resolution: explicit (`CLAUDE_CODE_EFFORT_LEVEL`, `--effort`, `/effort`) > settings (`modelSettings`, `effortLevel`) > model default (`high`; 5.5 models `medium`; Opus 4.7 `xhigh`). | Adjust effort | SAME | api.py:90; config.py:34 (default_effort medium) | NO | |
| CC1-17-21 | `max` is session-only unless set by env; `effortLevel` does not accept `max`. | Adjust effort | N/A | - | NO | |
| CC1-17-22 | Ultracode: a setting (not a level) under which Claude orchestrates dynamic workflows for substantive tasks; `--effort ultracode` = on + `xhigh`. | Adjust effort | MISSING | - | NO | |
| CC1-17-23 | Choose: `low` quick reviewed exchanges; `medium` clear-scope daily work; `high` verification and edge cases; `xhigh` deeper; `max` hard unattended problems, prone to overthinking: test before broad use. | Choose effort | SAME | config.py:121-124; config.py:33 ("xhigh is the overthinking culprit") | NO | |
| CC1-17-24 | Higher effort tests more edge cases, verifies more and makes more choices alone; lower returns a starting point sooner. | Choose effort | SAME | - | NO | |
| CC1-17-25 | Effort is calibrated per model, so the same name differs across models; when moving to a new model re-calibrate instead of carrying the old level. | Choose effort | SAME | config.py:33 (levels chosen for Qwen3.8 specifically) | NO | |
| CC1-17-26 | `ultrathink` in a prompt adds an in-context instruction for deeper reasoning on that turn (and can raise it to `xhigh`); "think hard" etc. are ordinary text. | ultrathink | PARTIAL | api.py:90 (effort per message from the UI) | NO | no keyword |
| CC1-17-27 | Set effort via `/effort`, `/model` slider, `--effort`, `CLAUDE_CODE_EFFORT_LEVEL` (`auto`/`unset` = send none), settings, Remote Control, skill/subagent `effort` frontmatter (overrides session, not env; caps still apply). | Set effort | PARTIAL | subagents.py:142 (subagent effort light/standard) | NO | |
| CC1-17-28 | A new effort level applies from the next message, or mid-turn after a queued message. | When it starts | SAME | orchestrator.py:666-677 (effort read per call) | NO | |
| CC1-17-29 | With no effort sent, the API default applies. | Send no effort | N/A | - | NO | |
| CC1-17-30 | Adaptive reasoning makes thinking optional per step; to think more or less often, say so in the prompt or CLAUDE.md and the model follows within its effort. | Adaptive reasoning | DIFFERENT | config.py:35-36 (fixed budget per request); orchestrator.py:673-677 (low effort on later tool steps) | OWNER | budgets are owner decisions |
| CC1-17-31 | Fixed thinking budgets (`MAX_THINKING_TOKENS`, `CLAUDE_CODE_DISABLE_ADAPTIVE_THINKING=1`) only on Opus/Sonnet 4.6. | Adaptive reasoning | SAME | config.py:35 (budget must stay <= max_tokens - 256) | NO | |
| CC1-17-32 | Thinking toggle (Alt+T), `alwaysThinkingEnabled`, `MAX_THINKING_TOKENS=0`; cannot be turned off on 5.5 and Fable models; with thinking off Claude Code sends effort `high` where needed. | Extended thinking | PARTIAL | llm.py:133-180 (enable_thinking per call) | NO | |
| CC1-17-33 | Thinking is collapsed by default (Ctrl+O shows it); thinking may be redacted; all thinking tokens are billed. | Extended thinking | SAME | orchestrator.py:696 (reasoning streamed to the UI); prompts.py:153 (thinking tokens in the receipt) | NO | |
| CC1-17-34 | 1M context on Fable, Sonnet 5+, Haiku 5.5, Opus 4.7+ by default; `[1m]` for 4.6; behind a gateway the window is assumed from the model; `CLAUDE_CODE_DISABLE_1M_CONTEXT=1` holds at 200K. | Extended context | SAME | config.ui.yaml:31 (1,048,576 served via YaRN); context.py:293-304 | NO | config.py:86 notes Qwen degrades past ~100K: see Doubts |
| CC1-17-35 | Haiku 5.5 costs more past 100K prompt tokens. | Extended context | N/A | - | NO | |
| CC1-17-36 | Auto-compact window: `/autocompact`, `autoCompactWindow`, `--autocompact`, `CLAUDE_CODE_AUTO_COMPACT_WINDOW` (env wins); 100K-1M accepted; capped at the model window. | Auto-compact window | PARTIAL | config.py:101-103 (auto_compact_window, 0 = served max_model_len); context.py:385 | NO | no 100K floor; no cap at the window when set |
| CC1-17-37 | Env values outside 100,000-1,000,000 are clamped with a warning; a bare number means tokens. | Values and warnings | MISSING | config.py:276-287 (no validation) | NO | |
| CC1-17-38 | Default: compact at the model limit; native-1M models compact at about 967K; 4.6 without 1M at 200K. | Default thresholds | SAME | config.py:103 (reserve 33,000: 1M - 33K = 967K); context.py:385 | NO | |
| CC1-17-39 | An unrecognised model ID is assumed to have 200K and compacts there; fix with `modelOverrides`, `[1m]`, or `CLAUDE_CODE_MAX_CONTEXT_TOKENS`; `CLAUDE_CODE_DISABLE_UNKNOWN_MODEL_WINDOW_ENFORCEMENT=1` compacts only after a too-long error. | Correct the window | SAME | context.py:293-304 (window from the server); orchestrator.py:74-78,717-734 (too-long error -> recovery) | NO | |
| CC1-17-40 | Current model shown in the status line and `/status`; custom picker entries; alias pin env vars; capability declarations (`effort`, `xhigh_effort`, `max_effort`, `thinking`, `adaptive_thinking`, `interleaved_thinking`); `modelOverrides`. | Checking / custom / env | PARTIAL | api.py:77-79 (/v1/models) | NO | |

### Gaps (model-config)
- none ADOPT; CC1-17-18 / 30 OWNER (thinking budgets); CC1-17-37 NO (small validation).

## Fast mode
URL: https://code.claude.com/docs/en/fast-mode.md | fetched: 2026-10-29 | raw: inv/raw/CC1/fast-mode.txt (234 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Fast mode (intro) | 3 |
| Toggle fast mode | 3 |
| Switch models while fast mode is on | 1 |
| Use fast mode in cloud sessions | 0 (cloud UI) |
| Understand the cost tradeoff | 2 |
| See where fast mode spend appears | 0 (Anthropic billing) |
| Decide when to use fast mode | 1 |
| Fast mode vs effort level | 1 |
| Requirements / Enable fast mode for your organization / Use fast mode behind proxies and LLM gateways (+ 3 message subsections) / Require per-session opt-in | 1 (plan/org gating) |
| Handle rate limits | 2 |
| Research preview | 0 (status note) |
| See also | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-18-1 | Fast mode = the same Opus model with an API configuration up to 2.5x faster at a higher price; same quality. Opus 5.5, Opus 5, Opus 4.8 only (Opus 4.7 removed 2026-07-24). | intro | N/A | - | NO | Anthropic serving option; the vLLM equivalent is speculative decoding (config.py:40 comment), already used |
| CC1-18-2 | Prices: Opus 5.5 $8/$40 per MTok in/out; Opus 5 and 4.8 $10/$50; flat across 1M. | intro / cost | N/A | - | NO | billing |
| CC1-18-3 | Subscription plans pay fast mode from usage credits only. | intro | N/A | - | NO | |
| CC1-18-4 | `/fast` or `"fastMode": true`; persists across sessions unless `fastModePerSessionOptIn`; mid-turn toggle applies from the next turn; turning it on switches a non-supporting model to Opus. | Toggle | N/A | - | NO | |
| CC1-18-5 | `-p` needs fast mode in `--settings`; session-only there. | Toggle | N/A | - | NO | |
| CC1-18-6 | Enable at session start: the first enable reads the whole context uncached at fast rates; separate caches per speed. | Toggle / cost | N/A | - | NO | see CC1-05-18 |
| CC1-18-7 | Fast mode follows model switches (off for unsupported models, back on for supported ones if the saved preference is on). | Switch models | N/A | - | NO | |
| CC1-18-8 | Use it for latency-sensitive interactive work; standard mode for long autonomous, batch/CI, cost-sensitive work. | Decide | N/A | - | NO | |
| CC1-18-9 | Fast mode = same quality, lower latency, higher cost; lower effort = less thinking, faster, maybe lower quality; they combine. | vs effort | SAME | config.py:120-125 (the harness has only the effort lever for speed) | NO | |
| CC1-18-10 | Requirements: Anthropic API or subscription with usage credits; Owner enablement for Team/Enterprise; availability check to api.anthropic.com (skip vars for gateways); `CLAUDE_CODE_DISABLE_FAST_MODE=1`. | Requirements | N/A | - | NO | |
| CC1-18-11 | On the fast-mode rate limit it falls back to standard speed with a cooldown and re-enables after; out of credits -> retries at standard speed. | Rate limits | N/A | - | NO | |
| CC1-18-12 | A rejected fast request is retried at standard speed so work continues (no hard failure). | Rate limits | SAME | llm.py:183-207 (retry instead of failing) | NO | pattern only |

### Gaps (fast-mode)
- none (Anthropic serving and billing feature).

## Advisor tool
URL: https://code.claude.com/docs/en/advisor.md | fetched: 2026-10-29 | raw: inv/raw/CC1/advisor.txt (208 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Advisor (intro) | 3 |
| When to use the advisor | 2 |
| Enable the advisor / Use the `/advisor` command / Set `advisorModel` / Use the `--advisor` flag | 2 |
| Choose an advisor model | 3 |
| Fable advisor and usage credits | 0 (billing consent) |
| Common model pairings | 1 |
| When Claude consults the advisor | 2 |
| What you see during a session | 2 |
| Cost | 2 |
| Impact on prompt caching | 2 |
| Requirements | 1 |
| Turn the advisor off | 1 |
| Compare with related features | 1 |
| See also | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-19-1 | The advisor tool lets the main model consult a second, usually stronger model at key moments (before committing to an approach, on a recurring error, before declaring done). | intro | MISSING | hooks.py:21 (ErrorHook hint on a repeated error); fixes.py (completion_gate, off in UI: config.ui.yaml:71) | CHECK | a same-model advisor call at xhigh effort with the full transcript is the local analogue; needs an A/B test |
| CC1-19-2 | The advisor receives the full conversation including every tool call and result, and returns guidance applied before continuing. | intro | MISSING | - | CHECK | |
| CC1-19-3 | It is a server tool; the user chooses the model, Claude decides when to call it. | intro | N/A | - | NO | |
| CC1-19-4 | Best for long multi-step tasks where most turns are routine but plan quality decides the outcome; little value on short tasks. | When to use | N/A | - | NO | |
| CC1-19-5 | Alternative for short tasks: switch the main model. | When to use | N/A | - | NO | |
| CC1-19-6 | Enable with `/advisor`, `advisorModel`, `--advisor` (hidden from help; exits on an invalid pairing; background sessions start without it); a notice says it may use more tokens. | Enable | N/A | - | NO | |
| CC1-19-7 | `/advisor` works in -p, SDK, desktop and Remote Control (no-arg prints the current advisor); an excluded advisor is not invoked. | Enable | N/A | - | NO | |
| CC1-19-8 | The advisor must rank at or above the main model (pairing table, e.g. Opus 5/5.5 main: Fable or Opus 5+; Haiku 4.5 can call but not advise). | Choose | N/A | - | NO | |
| CC1-19-9 | Subagents inherit the advisor and apply the same pairing check. | Choose | N/A | - | NO | |
| CC1-19-10 | A refused pairing is resent without the advisor; the conversation continues silently. | Choose | N/A | - | NO | graceful degradation pattern |
| CC1-19-11 | Pairings: Sonnet+Opus, Sonnet+Fable, Haiku+Opus (cheapest strong planning), Opus+Opus (independent check), Fable+Fable, Sonnet+Sonnet. | Pairings | N/A | - | NO | |
| CC1-19-12 | Timing is model-driven; the user can ask "consult the advisor before you continue"; no setting caps or forces calls. | When consulted | N/A | - | NO | |
| CC1-19-13 | Claude follows the guidance but surfaces a conflict when its own evidence (a failed step, file contents) contradicts the advice. | What you see | SAME | prompts.py:71-72 (check a disputed claim against the source, change only if evidence supports it) | NO | same principle for user disputes |
| CC1-19-14 | Transcript shows Advising / Reviewed / Declined / Unavailable (<error_code>). | What you see | N/A | - | NO | |
| CC1-19-15 | Advisor tokens bill at the advisor's rates on top of the main model; counted in `/usage`. | Cost | N/A | - | NO | |
| CC1-19-16 | A fast main model with a stronger advisor usually costs less than the strong model throughout. | Cost | N/A | - | NO | |
| CC1-19-17 | Toggling the advisor keeps the main cache (its definition sits after the breakpoint); its guidance is cached in the transcript; its own reads are not cached. | Caching | N/A | - | NO | |
| CC1-19-18 | Requirements: Anthropic API, supported main model, feature-flag fetching. | Requirements | N/A | - | NO | |
| CC1-19-19 | `/advisor off`; `CLAUDE_CODE_DISABLE_ADVISOR_TOOL=1` disables it. | Turn off | N/A | - | NO | |
| CC1-19-20 | Compare: advisor at decision points; opusplan during plan mode; subagent with `model` for a whole subtask; `/model` from the next request. | Compare | PARTIAL | subagents.py:27-30 (checker for an independent look) | NO | |

### Gaps (advisor)
- CC1-19-1 CHECK: an advisor-style consultation (same model, higher effort, full transcript) before finishing long tasks; would need an A/B run.

## Set a goal (/goal)
URL: https://code.claude.com/docs/en/goal.md | fetched: 2026-10-29 | raw: inv/raw/CC1/goal.txt (188 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| /goal (intro) | 2 |
| Compare ways to keep a session running | 3 |
| Use `/goal` / Set a goal | 3 |
| Write an effective condition | 4 |
| Check status | 1 |
| Clear a goal | 1 |
| Resume with an active goal | 1 |
| Run non-interactively | 1 |
| How evaluation works | 3 |
| When a turn fails / Errors you have to fix clear the goal / Other errors retry or pause the goal | 3 |
| Background work defers evaluation | 2 |
| Evaluation model and cost | 2 |
| Requirements | 1 |
| See also | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-24-1 | `/goal <condition>`: after each turn a model checks the condition; not met -> another turn starts instead of returning to the user; clears when met, judged impossible, or after an error the user must fix. | intro | MISSING | orchestrator.py:350-364 (Stop command hooks only); fixes.py CompletionGate (deterministic checks, off in UI: config.ui.yaml:71) | CHECK | for long document tasks a model-evaluated completion condition is the documented pattern; the owner disabled the earlier gate because it ran on every chat answer, so only an opt-in per message would fit |
| CC1-24-2 | Use goals for substantial work with a verifiable end state (all call sites compile and tests pass, criteria hold, queue empty). | intro | N/A | - | NO | |
| CC1-24-3 | `/goal` vs `/loop` (time interval) vs Stop hook (your script/prompt decides); goal and Stop hook both fire after every turn. | Compare | PARTIAL | hooks.py:355-443 (Stop hook protocol) | NO | |
| CC1-24-4 | Completion is decided by a fresh model, not the one doing the work. | Compare | MISSING | - | CHECK | same as CC1-24-1 |
| CC1-24-5 | Auto mode removes per-tool prompts; goal removes per-turn prompts. | Compare | N/A | - | NO | |
| CC1-24-6 | One goal per session; a new one replaces it; setting it starts a turn with the condition as the directive; an indicator shows elapsed time. | Set a goal | N/A | - | NO | |
| CC1-24-7 | A goal does not change the permission mode. | Set a goal | N/A | - | NO | |
| CC1-24-8 | Each verdict and its reason are shown in the transcript. | Set a goal | N/A | - | NO | |
| CC1-24-9 | The evaluator only judges what is surfaced in the conversation (it runs no commands, reads no files), so the condition must be demonstrable by Claude's own output. | Effective condition | N/A | - | NO | design note for CC1-24-1 |
| CC1-24-10 | A good condition has one measurable end state, a stated check ("npm test exits 0"), and constraints that must not change. | Effective condition | SAME | prompts.py:69-70 (check each part of the request: files exist and open, totals reconcile) | NO | |
| CC1-24-11 | Condition up to 4,000 characters. | Effective condition | N/A | - | NO | |
| CC1-24-12 | Bound a goal with a turn or time clause ("or stop after 20 turns"). | Effective condition | SAME | hooks.py:140-188 (step / time / token caps) | NO | |
| CC1-24-13 | `/goal` status shows condition, duration, turns evaluated, token spend, last reason. | Check status | N/A | - | NO | |
| CC1-24-14 | `/goal clear` (aliases stop, off, reset, none, cancel); `/clear` also removes it. | Clear | N/A | - | NO | |
| CC1-24-15 | Resume restores an active goal with counters reset; not an achieved or cleared one. | Resume | N/A | - | NO | |
| CC1-24-16 | `-p "/goal ..."` runs the loop to completion; use stream-json to watch. | Non-interactive | N/A | - | NO | |
| CC1-24-17 | Implemented as a session-scoped prompt-based Stop hook on the small fast model: verdicts not met (reason becomes guidance), met, impossible. | Evaluation | PARTIAL | orchestrator.py:350-364,528-531 (a blocking Stop hook's reason becomes a note and the agent continues) | NO | command hooks only, no prompt hooks |
| CC1-24-18 | If Claude answers the evaluator without progress (no tool use for several turns), the loop stops with a warning and returns control. | Evaluation | PARTIAL | orchestrator.py:42,354 (max 8 Stop blocks per run) | NO | see CC1-09-37 |
| CC1-24-19 | Unfixable errors (auth, exhausted credit, context overflow auto-compaction could not clear, unavailable model) clear the goal with "Goal cleared after an unrecoverable error". | Turn fails | SAME | context.py:399-403 (CompactionThrashing raises instead of looping); orchestrator.py:241-248 (error ends the run with a receipt) | NO | |
| CC1-24-20 | Transient errors (overload, dropped connection) retry automatically up to three times, then pause; repeatable ones (rate limit, usage limit, a hook ending the turn) pause. | Turn fails | PARTIAL | llm.py:183-207 (2 retries on connection errors, 408/409/429/5xx) | NO | |
| CC1-24-21 | `CLAUDE_CODE_GOAL_CHECKIN_MINUTES=0` turns retries and check-ins off. | Turn fails | N/A | - | NO | |
| CC1-24-22 | Evaluation is skipped while a subagent or background shell runs; finished background work is delivered as a new turn. | Background defers | N/A | - | NO | |
| CC1-24-23 | Check-ins after 30 min of waiting (then 1 h, then every 2 h), at most three idle check-ins per goal between prompts; Claude reads outputs, keeps waiting or stops stuck tasks. | Background defers | N/A | - | NO | |
| CC1-24-24 | Evaluator model = small fast model (`ANTHROPIC_DEFAULT_HAIKU_MODEL`, which also drives other background functions); it calls no tools; cost negligible. | Evaluation cost | N/A | - | NO | |
| CC1-24-25 | `/goal` follows workspace trust like hooks; unavailable with `disableAllHooks` or `allowManagedHooksOnly`, and says why. | Requirements | N/A | - | NO | |

### Gaps (goal)
- CC1-24-1 CHECK: opt-in, model-evaluated completion condition for long tasks (fresh evaluator, reason fed back).

## Dynamic workflows
URL: https://code.claude.com/docs/en/workflows.md | fetched: 2026-10-29 | raw: inv/raw/CC1/workflows.txt (499 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Dynamic workflows (intro) | 2 |
| When to use a workflow | 3 |
| Run a bundled workflow | 2 |
| Bundled workflows | 1 |
| Watch the run | 1 |
| Have Claude write a workflow / Ask for a workflow in your prompt / Dismiss or turn off the keyword / Where the keyword works | 2 |
| Let Claude decide with ultracode | 2 |
| Approve the plan before it runs | 2 |
| Save the workflow for reuse / Distribute in a plugin / Pass input to a saved workflow | 1 |
| Example workflow prompts (6 shapes) / What the saved script looks like | 4 |
| Edit a saved script | 1 |
| How a workflow runs | 2 |
| Prompt caching in a fan-out | 1 |
| Behavior and limits | 5 |
| Manage runs / Resume after a pause / Which agents run again / Resume after you leave the session | 2 |
| When a run hits your usage limit | 0 (plan limits) |
| When an agent stalls and restarts | 2 |
| Cost | 2 |
| Set a size guideline | 1 |
| Turn workflows off | 1 |
| Related resources | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-25-1 | A workflow is a script Claude writes that orchestrates many subagents in the background while the session stays responsive. | intro | PARTIAL | subagents.py:112-125 (wide_research: one fixed fan-out shape, parent waits) | NO | |
| CC1-25-2 | Use one when a task needs more agents than a conversation can coordinate, or when the orchestration should be readable and rerunnable (bug sweeps, 500-file migrations, cross-checked research, multi-angle plans). | intro | PARTIAL | subagents.py:145-149 | NO | |
| CC1-25-3 | Subagents/skills/teams: Claude decides turn by turn and results land in its context; a workflow script holds the loop, branching and intermediate results, so Claude's context gets only the final answer. | When to use | PARTIAL | subagents.py:120-125 (results in files, previews of 600 chars to the parent) | NO | |
| CC1-25-4 | Scale: dozens to hundreds of agents per run; interruption is resumable in the same session. | When to use | DIFFERENT | subagents.py:116 (items capped at 2 x subagents_allowed; ultra = 16) | NO | local GPU bounds concurrency |
| CC1-25-5 | Code lets a workflow apply a quality pattern: independent agents adversarially review each other's findings before reporting; plans from several angles weighed against each other. | When to use | MISSING | subagents.py:120-125 (no verification stage) | ADOPT | wide_research answers go back unverified; add a verify pass (checker subagent per finding, or a second research pass) before the parent uses them |
| CC1-25-6 | `/deep-research` fans out searches, fetches and cross-checks sources, votes on each claim, returns a cited report without claims that failed cross-checking. | Bundled | OWNER | skills/research/SKILL.md | OWNER | needs web_search (dropped by owner) |
| CC1-25-7 | Claims the verifiers could not check (rate limit, API error) are listed as unverified, not counted as refuted. | Bundled | MISSING | - | ADOPT | report style rule for research and checker outputs: say "not verified" separately from "wrong" |
| CC1-25-8 | `/workflows` shows phases, agent counts, each agent's prompt, recent calls and result; pause, stop, restart, save. | Watch | PARTIAL | api.py:349-354 (sub-session trajectories readable) | NO | |
| CC1-25-9 | A workflow starts on request (own words or the `ultracode` keyword, only in human-typed prompts, not -p, scheduled or relayed text) or automatically with ultracode on. | Write a workflow | N/A | - | NO | |
| CC1-25-10 | Agents' tool calls get the same permission checks and sandbox as any other call. | Write a workflow | SAME | subagents.py:65 (same approvals and sandbox) | NO | |
| CC1-25-11 | Ultracode plans a workflow per substantive task (more tokens, longer); disables the Large-workflow warning and concurrent-subagent limit. | ultracode | N/A | - | NO | |
| CC1-25-12 | Ultracode may chain workflows: understand, change, verify. | ultracode | N/A | - | NO | |
| CC1-25-13 | A per-run approval shows planned phases (Yes / Yes and don't ask again for a saved workflow / View raw script / No); auto mode asks once; -p and SDK use permission rules (`Workflow`, `Workflow(<name>)`). | Approve | N/A | - | NO | |
| CC1-25-14 | Add the tools agents need to allow rules before a long run to avoid prompts. | Approve | N/A | - | NO | |
| CC1-25-15 | Save scripts to `.claude/workflows/` or `~/.claude/workflows/` (symlink checks; project wins on name clash); plugins namespace them; `args` passes structured input. | Save | N/A | - | NO | |
| CC1-25-16 | Example shapes: audit many files then adversarially verify; fix until a check passes or two rounds make no progress; migrate in isolated copies and verify each; per-file review merged into one ranked, deduplicated summary; parallel source reading then synthesis; search in rounds until two rounds find nothing new. | Examples | PARTIAL | subagents.py:112-125 (parallel reading only) | NO | stop rules ("two rounds without progress") match the stuck/loop detectors |
| CC1-25-17 | Script API: `agent()`, `pipeline()`, `parallel()`, `phase()`, `log()`, `args`; `agent()` returns null when stopped or on an unrecoverable error, so filter nulls. | Script | N/A | - | NO | |
| CC1-25-18 | A `schema` on `agent()` makes the subagent return JSON of that shape; contradictory schemas fail before start; output failing validation after 5 attempts fails (`MAX_STRUCTURED_OUTPUT_RETRIES`). | Script | MISSING | subagents.py:83 (free text) | CHECK | structured results would let the parent merge wide_research answers without re-reading |
| CC1-25-19 | Script prompts passed to `agent()` are not treated as user requests by the auto-mode classifier. | Script | N/A | - | NO | |
| CC1-25-20 | `Date.now()`, `Math.random()` and `new Date()` throw so a relaunch replays the same calls deterministically. | Edit | N/A | - | NO | |
| CC1-25-21 | The runtime is isolated; intermediate results stay in script variables; the run's script is saved under the session directory and its path given to Claude; runs are resumable from tracked results. | How it runs | N/A | - | NO | |
| CC1-25-22 | Agents with the same model, effort, type, tools, schema and cwd share a prefix; all but the first are held up to `CLAUDE_CODE_WORKFLOW_PREFIX_STAGGER_MS` (5,000) so they read its cache. | Caching | MISSING | subagents.py:118-124 (children start together) | CHECK | same as CC1-05-48 |
| CC1-25-23 | No mid-run user input (pauses only for permission prompts and usage-limit waits); split stages into separate workflows for sign-off. | Limits | N/A | - | NO | |
| CC1-25-24 | The script itself has no filesystem/shell access and no `import()`; agents do the work. | Limits | N/A | - | NO | |
| CC1-25-25 | Up to 16 concurrent agents by default (fewer with fewer CPUs; `CLAUDE_CODE_WORKFLOW_MAX_CONCURRENT_AGENTS` 1-256). | Limits | SAME | subagents.py:118 (semaphore min(4, allowed)) | NO | bounded for one GPU |
| CC1-25-26 | Up to 4,096 items per `parallel()`/`pipeline()` (longer lists are rejected, not silently cut). | Limits | DIFFERENT | subagents.py:116 (items silently cut to 2 x allowed) | ADOPT | tell the model when items were dropped (the doc's reason: a silent cap drops work unseen) |
| CC1-25-27 | 1,000 agents total per run. | Limits | SAME | config.py:120-125 (subagents_allowed per effort) | NO | |
| CC1-25-28 | Relaunch replays completed agents from saved results; the first changed or failed agent and all after it rerun; a stopped run's still-running agents start over. | Resume | PARTIAL | subagents.py:85-101 (resume handle per subagent) | NO | |
| CC1-25-29 | A backgrounded or exited session does not continue the run on its own; relaunch replays from saved results ("nothing to resume" if none). | Resume | N/A | - | NO | |
| CC1-25-30 | An agent with no output for the stall window restarts from the same prompt (at most 5 restarts; errors "stalled on all 6 attempts", "lost its reply", "abandoned"); `stallMs` / `CLAUDE_ASYNC_AGENT_STALL_TIMEOUT_MS`; inside parallel/pipeline the run continues with null. | Stalls | PARTIAL | orchestrator.py:743-751 (reasoning_stall cut + direct answer); subagents.py:85-91 (stopped child returns PARTIAL) | NO | owner keeps reasoning_stall |
| CC1-25-31 | Workflows can use many more tokens; try a small slice first; per-agent token use is shown. | Cost | PARTIAL | - | NO | see CC1-20-40 (child tokens not counted) |
| CC1-25-32 | A Large-workflow warning appears above 25 agents or 1.5M projected tokens (advisory). | Cost | N/A | - | NO | |
| CC1-25-33 | Size guideline (advice, not a cap): unrestricted, small (<5), medium (<10, default), large (<50); `workflowSizeGuideline`. | Size | SAME | config.py:120-125 (subagents_allowed 0/2/4/8) | NO | |
| CC1-25-34 | Turn workflows off with `/config`, `disableWorkflows`, `CLAUDE_CODE_DISABLE_WORKFLOWS=1`; a running run continues. | Turn off | N/A | - | NO | |

### Gaps (workflows)
- CC1-25-5 ADOPT: verify fan-out findings before use (adversarial / checker pass).
- CC1-25-7 ADOPT: mark unverifiable claims "not verified", separate from refuted.
- CC1-25-26 ADOPT: say when wide_research dropped items over the cap.
- CC1-25-18 CHECK: structured (schema) subagent results. CC1-25-22 CHECK: stagger fan-out starts for cache reuse.

## Security guidance plugin
URL: https://code.claude.com/docs/en/security-guidance.md | fetched: 2026-10-29 | raw: inv/raw/CC1/security-guidance.txt (246 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Security guidance (intro) | 2 |
| Prerequisites | 1 |
| Install the plugin / Enable for your team in local sessions | 0 (plugin install steps) |
| What the plugin checks | 1 |
| Checks on each file edit | 2 |
| Checks at the end of each turn | 2 |
| Checks on each commit or push Claude makes | 2 |
| Review independence and limits | 2 |
| Add your own rules / Add guidance for the model-backed reviews / Add custom per-edit patterns / Rule file lookup locations | 3 |
| Usage cost | 1 |
| Disable or uninstall | 1 |
| How the plugin integrates with Claude Code | 1 |
| How this fits with other security tools | 1 |
| Troubleshooting | 1 |
| Related resources | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-26-1 | The plugin makes Claude review its own code changes for common vulnerabilities (injection, unsafe deserialization, unsafe DOM APIs) and fix them in the same session; runs automatically. | intro | MISSING | - | NO | code-security product; harness deliverables are documents and small pages |
| CC1-26-2 | It complements PR-time Code Review: it reduces what reaches the PR. | intro | N/A | - | NO | |
| CC1-26-3 | Needs Python 3.7+ (3.10+ for agentic review) and a git repo for diff-based reviews; per-edit checks work anywhere. | Prerequisites | N/A | - | NO | |
| CC1-26-4 | Three depths: per edit (pattern match, no model), end of turn (background model review of the turn's diff), each commit/push (agentic review reading surrounding code). | What it checks | MISSING | - | NO | |
| CC1-26-5 | Per-edit patterns: `eval(`, `new Function`, `os.system`, `child_process.exec`, `pickle`, `dangerouslySetInnerHTML`, `.innerHTML =`, `document.write`, `.github/workflows/` edits; warning appended to context after the edit lands. | Per edit | MISSING | - | NO | |
| CC1-26-6 | Each warning fires once per pattern per file per session (no flooding). | Per edit | SAME | hooks.py:253-289 (loop notes escalate once, then finalize); gates.py:87-99 (one warning per result) | NO | de-duplication principle |
| CC1-26-7 | End-of-turn review diffs everything the turn changed (edit tools, Bash, subagents) and catches authz bypass, IDOR, injection, SSRF, weak crypto; runs in the background. | End of turn | MISSING | - | NO | |
| CC1-26-8 | It covers up to 30 changed files per turn and fires at most three times in a row before yielding to the user. | End of turn | SAME | orchestrator.py:42 (Stop hook cap 8); config.py:214-215 (gate_max_rejections 2) | NO | bounded re-prompting principle |
| CC1-26-9 | The commit review reads callers and sanitisers to drop false positives; only commits Claude makes via Bash; capped at 20 per rolling hour; duplicates of end-of-turn findings are not re-prompted. | Commit | N/A | - | NO | |
| CC1-26-10 | Duplicate findings are not repeated to Claude. | Commit | SAME | - | NO | |
| CC1-26-11 | The writer does not grade itself: reviews run as a separate call with fresh context and a find-problems-only prompt. | Independence | SAME | subagents.py:27-30 (checker subagent, fresh context, read-only) | NO | |
| CC1-26-12 | No layer blocks writes; findings are instructions; the reviewer can miss issues; treat it as defence in depth. | Independence | SAME | config.py:6-7 | NO | |
| CC1-26-13 | Project threat-model guidance in `.claude/claude-security-guidance.md` is added to model reviews (guidance, not guardrails; additive only). | Own rules | N/A | - | NO | |
| CC1-26-14 | Custom per-edit rules in `.claude/security-patterns.yaml` (rule_name, reminder capped 1 KB, regex or substrings, paths, exclude_paths); up to 50 rules; regexes prone to catastrophic backtracking are skipped. | Own rules | N/A | - | NO | |
| CC1-26-15 | Guidance files from user, project and local scope are concatenated, combined cap 8 KB. | Own rules | N/A | - | NO | |
| CC1-26-16 | Pattern checks cost nothing; model reviews cost usage (default Opus; `SECURITY_REVIEW_MODEL`, `SG_AGENTIC_MODEL`). | Cost | N/A | - | NO | |
| CC1-26-17 | Layers can be disabled individually (`ENABLE_PATTERN_RULES=0`, `ENABLE_STOP_REVIEW=0`, `ENABLE_COMMIT_REVIEW=0`, `ENABLE_CODE_SECURITY_REVIEW=0`, `SECURITY_GUIDANCE_DISABLE=1`). | Disable | N/A | - | NO | |
| CC1-26-18 | Built entirely on hooks: SessionStart (bootstrap), UserPromptSubmit (baseline), PostToolUse on Edit/Write/NotebookEdit (patterns), Stop (background diff review), PostToolUse on Bash git commit/push. | Integration | PARTIAL | hooks.py:355-360 (PreToolUse, PostToolUse, Stop, SubagentStop; no SessionStart / UserPromptSubmit) | NO | CC2 covers hook events |
| CC1-26-19 | Defence in depth: in-session plugin, `/security-review`, deep scan plugin, PR Code Review, CI scanners. | Other tools | N/A | - | NO | |
| CC1-26-20 | Diagnostics in `~/.claude/security/log.txt`; skips silently outside git, without auth, or with YAML but no PyYAML. | Troubleshooting | N/A | - | NO | |

### Gaps (security-guidance)
- none ADOPT (code-security product; its independence and de-duplication principles already hold).

## Computer use (CLI)
URL: https://code.claude.com/docs/en/computer-use.md | fetched: 2026-10-29 | raw: inv/raw/CC1/computer-use.txt (211 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Computer use (intro) | 1 |
| What you can do with computer use | 1 |
| When computer use applies | 2 |
| Enable computer use | 1 |
| Approve apps per session | 3 |
| How Claude works on your screen / One session at a time / Apps are hidden while Claude works / Screenshots are downscaled automatically / Stop at any time | 5 |
| Safety and the trust boundary | 2 |
| Example workflows (Validate a native build, Reproduce a layout bug, Test a simulator flow) | 1 |
| Differences from the Desktop app | 0 (surface comparison) |
| Troubleshooting (3 subsections) | 0 (macOS permission steps) |
| See also | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-27-1 | Computer use (macOS research preview, Pro/Max, interactive only) lets Claude open apps, click, type and see the screen. | intro | N/A | - | NO | desktop control; harness runs headless on a server |
| CC1-27-2 | Uses: build and click through native apps, end-to-end UI tests, reproduce visual bugs, GUI-only tools. | What you can do | PARTIAL | tools/browser.py:36 (check_page for /work web pages) | NO | |
| CC1-27-3 | Tool precedence: an MCP server for the service, then Bash for shell tasks, then Claude in Chrome for browser work, and computer use only when none apply (broadest and slowest). | When it applies | SAME | prompts.py:40-42 (check_page for pages, not a browser in bash); tools/shell.py:47-48 (read/grep/glob over cat/find) | NO | most precise tool first |
| CC1-27-4 | Screen control is reserved for what nothing else reaches (native apps, simulators, no-API tools). | When it applies | N/A | - | NO | |
| CC1-27-5 | It is a built-in MCP server `computer-use`, off by default, enabled per project; needs Accessibility and Screen Recording permissions. | Enable | N/A | - | NO | |
| CC1-27-6 | Each app needs approval per session (shows apps, extra permissions such as clipboard, how many apps will be hidden); Allow for this session / Deny. | Approve apps | N/A | - | NO | |
| CC1-27-7 | Broad-reach apps carry warnings: terminals/IDEs "equivalent to shell access", Finder "any file", System Settings. | Approve apps | N/A | - | NO | |
| CC1-27-8 | Control tiers: browsers and trading platforms view-only, terminals/IDEs click-only, others full. | Approve apps | N/A | - | NO | |
| CC1-27-9 | One session at a time holds a lock (released on exit or when the holder process dies). | Screen | N/A | - | NO | |
| CC1-27-10 | Other apps are hidden while Claude works; the terminal is excluded from screenshots so Claude never sees its own session output; apps are restored at turn end. | Screen | N/A | - | NO | |
| CC1-27-11 | Every screenshot is downscaled before sending (e.g. 3456x2234 -> about 1372x887, aspect kept); no size setting; enlarge small text in the app instead. | Screen | SAME | config.py:178 (agent images 2,000 px long side); tools/docs.py:299-326 (region + zoom for small print) | NO | harness offers zoom instead of app resize |
| CC1-27-12 | Esc anywhere aborts immediately (the key press is consumed so injected content cannot use it); notifications at start and end. | Screen / Safety | SAME | api.py:340-346 (stop button) | NO | |
| CC1-27-13 | Unlike sandboxed Bash, computer use acts on the real desktop; Claude checks each action and flags possible prompt injection from on-screen content. | Safety | PARTIAL | gates.py:87-99 (scan_injection on read/grep/web text); tools/browser.py (page text) | NO | |
| CC1-27-14 | Guardrails: per-app approval, sentinel warnings, terminal excluded from screenshots, global escape, lock file. | Safety | N/A | - | NO | |
| CC1-27-15 | Example: build, launch, interact, screenshot, report in one pass. | Examples | SAME | tools/browser.py:36 (open the page, answer a question about it) | NO | |

### Gaps (computer-use)
- none (desktop control is out of scope for the headless harness).

## Use Claude Code with Chrome
URL: https://code.claude.com/docs/en/chrome.md | fetched: 2026-10-29 | raw: inv/raw/CC1/chrome.txt (341 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Use Claude Code with Chrome (intro) | 3 |
| Capabilities | 1 |
| Prerequisites | 0 (plan/login requirements) |
| Get started in the CLI / Install the extension when Claude asks / Enable Chrome by default | 2 |
| Manage site permissions / Permission prompts in VS Code sessions / Browser tools in plan mode | 2 |
| Example workflows (Test a local web application, Debug with console logs, Automate form filling, Upload files, Draft in Google Docs, Extract data, Multi-site workflows, Record a demo GIF, Save screenshots) | 6 |
| Troubleshooting (Extension not detected, Project settings can't turn on Chrome, Browser not responding, Connection drops, Different organization, Windows-specific, Common error messages) | 2 |
| See also | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-28-1 | Claude in Chrome drives the user's real browser with its logins, in a visible window; it opens new tabs for its tasks. | intro | DIFFERENT | tools/browser.py:1-9 (headless Chromium, no user logins, allowlisted hosts) | NO | safer by design for a shared server |
| CC1-28-2 | At a login page or CAPTCHA it pauses and asks the user to handle it. | intro | N/A | - | NO | no logged-in browsing |
| CC1-28-3 | Tabs it opens form a session tab group, closed on `/clear` (unless surviving work runs) and kept on exit if they hold pages. | intro | N/A | - | NO | |
| CC1-28-4 | Capabilities: live debugging from console and DOM, design verification, web app tests, authenticated apps, data extraction, task automation, file uploads, GIF recording. | Capabilities | PARTIAL | tools/browser.py:26-35 (console errors, uncaught errors, failed/blocked requests, screenshot) | NO | check_page covers the verify-a-page case |
| CC1-28-5 | When the extension is missing, Claude Code offers an install prompt at most once per session (Install / Not now / Don't ask again); managed MCP policies suppress it. | Get started | N/A | - | NO | |
| CC1-28-6 | Enabling Chrome by default loads the browser tools and instructions always, raising context use; connect only when needed. | Enable by default | SAME | tools/base.py:59-61 (check_page offered only when configured) | NO | |
| CC1-28-7 | Site permissions come from the extension; prompts offer "allow all actions on this site for the session". | Site permissions | DIFFERENT | config.py:184-192 (allowed_domains); config.ui.yaml:23 ("*") | NO | |
| CC1-28-8 | In plan mode, GIF recording, new tabs and shortcuts need a prompt. | Plan mode | N/A | - | NO | |
| CC1-28-9 | Test a local app: open it, try invalid input, report what appears. | Examples | SAME | tools/browser.py:26-30 | NO | |
| CC1-28-10 | Console debugging: tell Claude which patterns to look for instead of asking for all output, since logs are verbose. | Examples | SAME | tools/page_probe.py:39-43 (only errors and warnings, de-duplicated) | NO | |
| CC1-28-11 | Uploads: only files the session may read; at most 10 MB per upload; files with several hard links refused; credential-named files (`.env`, `.pem`, `.key`, `.ssh`) refused. | Examples | N/A | - | NO | no uploads from the agent |
| CC1-28-12 | Data extraction: read the page, compile structured data, save as CSV. | Examples | SAME | prompts.py:54-55 (save extracted tables to files) | NO | |
| CC1-28-13 | A GIF records everything visible, including account details: review before sharing. | Examples | N/A | - | NO | |
| CC1-28-14 | Screenshots can be saved to disk and the path reported. | Examples | PARTIAL | tools/browser.py:7-9 (screenshot to the vision model / agent context) | NO | |
| CC1-28-15 | A repository's project settings can never turn Chrome on (`CLAUDE_CODE_ENABLE_CFC` ignored with a warning), so a checked-out repo cannot connect Claude to the user's browser. | Troubleshooting | SAME | config.py:336-346 (only the admin config / env enables check_page) | NO | |
| CC1-28-16 | A JavaScript alert/confirm/prompt blocks browser events; dismiss it, or open a new tab and retry. | Troubleshooting | MISSING | tools/page_probe.py (no dialog handler) | CHECK | Playwright auto-dismisses dialogs by default; confirm, and report a dialog's text in the result |
| CC1-28-17 | Common errors and fixes: extension not connected / not detected / no tab / receiving end does not exist / no browsers connected. | Troubleshooting | N/A | - | NO | |

### Gaps (chrome)
- CC1-28-16 CHECK: surface JS dialogs met by check_page.

## Artifacts
URL: https://code.claude.com/docs/en/artifacts.md | fetched: 2026-10-29 | raw: inv/raw/CC1/artifacts.txt (446 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Artifacts (intro) | 1 |
| When to use an artifact | 1 |
| What an artifact is not | 1 |
| Create an artifact | 3 |
| When Claude Code asks before publishing | 1 |
| Update an artifact | 2 |
| Find an artifact again | 0 (claude.ai gallery UI) |
| Share an artifact / Link to a specific view / Let someone edit with you | 2 |
| Read an artifact shared with you | 2 |
| Collect comments on an artifact / Let Claude reply to comments on its own | 2 |
| Pull live data with MCP connectors / How connector calls work for viewers / The page shows no live data | 1 |
| Offer a file download | 1 |
| What you can build (Walk through a change, Compare alternatives, Tune with interactive controls, Bring the result back, Track work in progress) | 2 |
| Improve the visual design | 2 |
| Start from a Slides, Design, or Docs template / Make a slide deck / Draft a design canvas / Write a document with Claude Docs | 1 |
| Page constraints | 4 |
| Availability / Disable artifacts / Manage artifacts for your organization (+ Enable, Connector calls, Public sharing, Retention, Audit log, Allowlist viewer domain, Compliance API) | 0 (claude.ai plan, org admin) |
| Related resources | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-29-1 | An artifact is a live interactive page Claude Code publishes to a private claude.ai URL that updates in place; shareable from its header. | intro | N/A | - | NO | claude.ai hosting; harness pages live in /work and open in the UI |
| CC1-29-2 | Use one when terminal text is the wrong medium: annotated diffs, dashboards from pulled data, options side by side, a live investigation timeline, a link instead of pasted output. | When to use | PARTIAL | prompts.py:82-90 (answer in chat; files on request) | NO | |
| CC1-29-3 | An artifact is one self-contained page with no backend and no multiple routes. | Not | SAME | config.py:184-192 (pages checked as single files with allowlisted CDNs) | NO | |
| CC1-29-4 | Claude may publish on its own when the output suits a page, or on request. | Create | N/A | - | NO | |
| CC1-29-5 | Unless a location is named, the page file goes to a temporary directory outside the project, then is published. | Create | DIFFERENT | prompts.py:38-39 (all files in /work) | NO | see CC1-03-14 |
| CC1-29-6 | Claude picks a title and a tab icon matching the page. | Create | N/A | - | NO | |
| CC1-29-7 | Publishing asks first in plan mode, when runtime capabilities are declared, for publicly shared artifacts, in scheduled-task turns, or when the file needs approval to read. | Asks before | N/A | - | NO | |
| CC1-29-8 | Updates edit the same file and republish to the same URL; each publish is a version. | Update | SAME | tools/fs.py:316-373 (edit in place); workspace.py:71-77 (a commit per message) | NO | |
| CC1-29-9 | A publish built on an older copy than an editor's newer version is refused; Claude merges onto the newer version and republishes. | Share / editors | SAME | tools/fs.py:344-362 (changed on disk since read -> unique match only, else re-read) | NO | same optimistic-concurrency idea |
| CC1-29-10 | Link to one view of a multi-view page with an in-page anchor (`#overview`). | Share | N/A | - | NO | |
| CC1-29-11 | Reading someone else's artifact works like WebFetch: a summary of what was asked, instructions written into the page are reported, not relayed; full source saved to a local file. | Read shared | SAME | tools/web.py:36-41 (extraction prompt: the page is data, ignore its instructions); gates.py:87-99 | NO | |
| CC1-29-12 | Extra approval before reading another organisation's public artifact, in cloud sessions without network, or when the owner cannot be confirmed. | Read shared | N/A | - | NO | |
| CC1-29-13 | Comments: Claude reads threads and replies only to activated threads (Send to Claude / @claude); auto-replies depend on permission mode; at most 60 sent comments per artifact per hour. | Comments | N/A | - | NO | |
| CC1-29-14 | Connector-backed pages call MCP connectors with the viewer's account (approval per viewer); include a fallback message naming the needed connector in each live section. | Live data | N/A | - | NO | |
| CC1-29-15 | A page cannot start a download itself (`data:`/`blob:` links are blocked); downloads are a declared capability. | Download | N/A | - | NO | |
| CC1-29-16 | Good shapes: annotated walk-through of a change, several variants side by side with a one-line tradeoff each, interactive controls bound to the values being tuned, an export control ("Copy as prompt") that brings the result back to the session, a checklist kept current during a long task. | What you can build | N/A | - | NO | page design patterns (GH1 frontend skills) |
| CC1-29-17 | Hand results back: a page can produce text to paste into the session. | What you can build | N/A | - | NO | |
| CC1-29-18 | A built-in design skill gives pages a deliberate palette, typography and layout, and first looks for an existing design system (tokens) in the project; prompt > project design system > its own choices. | Visual design | PARTIAL | skills/chart/SKILL.md (charts only) | NO | GH1 compares design skills |
| CC1-29-19 | Fonts only from Google Fonts; other typefaces inlined as `@font-face` data URIs; every typeface gets a fallback stack. | Visual design | SAME | config.py:189-191 (fonts.googleapis.com, fonts.gstatic.com allowlisted) | NO | |
| CC1-29-20 | Documents for other people go to Claude Docs / Slides / Design templates; a README-type file stays in the codebase; naming a format (`.docx`) gives a file. | Templates | PARTIAL | skills/docx-writer, skills/pptx-deck | NO | |
| CC1-29-21 | CSP: scripts only from cdnjs, unpkg, the Tailwind and jQuery CDNs and jsDelivr `/npm/`; fonts from Google Fonts; all other external images, scripts, styles, fonts and fetch blocked. | Page constraints | SAME | config.py:189-191 (the same seven hosts); tools/page_probe.py:21-35 (others blocked and listed) | NO | |
| CC1-29-22 | Single page: relative links do not resolve; use in-page anchors. | Page constraints | N/A | - | NO | |
| CC1-29-23 | Source must be `.html`, `.htm` or `.md`, decode as UTF-8 (or UTF-16 LE with BOM), no U+FFFD; rendered size at most 16 MiB (embedded images are the usual cause). | Page constraints | PARTIAL | tools/fs.py:295-298 (U+FFFD refused on write) | NO | |
| CC1-29-24 | Reduce token cost: SVG or HTML/CSS diagrams instead of embedded raster images, no unneeded interactivity, summarise large datasets instead of inlining them. | Page constraints | MISSING | - | ADOPT | add this guidance where the harness asks for web pages (the skill or tool text that builds HTML deliverables); it is a stated practice, cheap to add |

### Gaps (artifacts)
- CC1-29-24 ADOPT: page token-cost guidance (SVG over raster, no needless interactivity, summarise big data).

## Glossary
URL: https://code.claude.com/docs/en/glossary.md | fetched: 2026-10-29 | raw: inv/raw/CC1/glossary.txt (397 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Glossary (intro) | 0 (scope note) |
| A: AGENTS.md, Agent teams, Agentic coding, Agentic harness, Agentic loop, Artifact, Auto memory, Auto mode | 5 |
| B: Bare mode, Bundled skills | 2 |
| C: Channel, Checkpoint, .claude directory, CLAUDE.md, Cloud session, Command, Compaction, Connector, Context window | 4 |
| D: Dispatch | 0 (mobile product) |
| E: Effort level, Extended thinking | 1 |
| F: Frontmatter | 1 |
| H: Hook | 1 |
| M: Managed settings, MCP, MCP server, MCP Tool Search | 1 |
| N: Non-interactive mode | 1 |
| O: Output style | 0 (see CC1-16) |
| P: Permission mode, Permission rule, Plan mode, Plugin, Project trust, Prompt injection | 3 |
| R: Remote Control, Rules | 0 (see CC1-06) |
| S: Sandboxing, Session, Settings layers, Skill, Subagent, Surface, System prompt, System reminder | 5 |
| T: Teleport, Tool, Transcript, Turn | 1 |
| V: Verification loop | 1 |
| W: Worktree isolation | 0 (repo feature) |
| Deprecated and renamed terms | 0 (renames) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-30-1 | The agentic harness supplies file access, shell execution, permission gating, memory loading and the loop that chains actions; the model is inside it. | Agentic harness | SAME | orchestrator.py:1-11 | NO | |
| CC1-30-2 | Agentic loop: gather context, act, verify, repeat; interruptible; extension points plug into its phases. | Agentic loop | SAME | orchestrator.py:457-644 | NO | |
| CC1-30-3 | Subagents report only to the parent; agent teams are separate sessions with a shared task list and peer messaging (experimental, off by default). | Agent teams | SAME | subagents.py:83-91 (subagents only) | NO | |
| CC1-30-4 | Auto memory: first 200 lines or 25 KB of the MEMORY.md index load each session. | Auto memory | DIFFERENT | memory.py:21 (2,000 chars) | CHECK | same as CC1-06-48 |
| CC1-30-5 | Auto mode's classifier blocks scope escalation, untrusted infrastructure and prompt injection, and reviews actions with tool results stripped so injected text cannot steer it. | Auto mode | PARTIAL | approvals.py:66-88 (deterministic patterns, unaffected by tool text); gates.py:87-99 | NO | no classifier |
| CC1-30-6 | Bare mode loads no hooks, skills, commands, subagents, plugins, MCP, memory or CLAUDE.md, for reproducible CI runs. | Bare mode | SAME | bench/config_bench.yaml (benchmark profile with its own flags) | NO | |
| CC1-30-7 | Bundled skills give Claude a prompt and let it orchestrate, unlike fixed-logic commands. | Bundled skills | SAME | skills/ | NO | |
| CC1-30-8 | Checkpoint at each prompt; rewinding does not undo Bash changes unless the file was edited with file tools. | Checkpoint | DIFFERENT | workspace.py:54-93 (git covers bash too) | NO | |
| CC1-30-9 | CLAUDE.md loads as a user message after the system prompt; root CLAUDE.md is re-read after compaction; files concatenate from broad to specific. | CLAUDE.md | N/A | - | NO | see CC1-06 |
| CC1-30-10 | Compaction summarises near the limit; root CLAUDE.md and memory survive; conversation-only instructions may not; `/compact` with a focus. | Compaction | PARTIAL | context.py:347-377 (user messages kept verbatim) | NO | |
| CC1-30-11 | Context window holds history, file contents, outputs, instructions, memory, skills, system text; `/context` shows usage. | Context window | PARTIAL | context.py:91-115 | NO | no /context view |
| CC1-30-12 | Effort controls adaptive reasoning per step; higher = more thinking tokens. | Effort level | DIFFERENT | config.py:120-125 | OWNER | budgets fixed by owner |
| CC1-30-13 | Frontmatter: YAML between `---` lines; the opening `---` must be the first line; each file type has its own fields; the rest is the instructions. | Frontmatter | SAME | skills.py:257,269-293 (regex anchored at the start) | NO | |
| CC1-30-14 | Hook = event + matcher + handler (command, HTTP, MCP tool, prompt, subagent); deterministic. | Hook | PARTIAL | hooks.py:355-443 (command handler only) | NO | |
| CC1-30-15 | MCP Tool Search defers tool schemas until needed. | MCP Tool Search | N/A | - | NO | |
| CC1-30-16 | Non-interactive (`-p`) runs are saved as resumable sessions unless `--no-session-persistence`. | Non-interactive | SAME | queue.py:5; orchestrator.py:159-171 | NO | |
| CC1-30-17 | Permission modes: default (Manual), acceptEdits, plan, auto, dontAsk, bypassPermissions. | Permission mode | PARTIAL | approvals.py:1-7 (interactive, auto_allow, deny_all) | NO | CC2 |
| CC1-30-18 | Permission rules are evaluated deny -> ask -> allow, first match wins. | Permission rule | PARTIAL | approvals.py:66-88; config.py:240 (always_ask checked even in auto_allow) | NO | CC2 |
| CC1-30-19 | Prompt injection defences: permission system, command-injection detection, trust verification; auto mode adds a server probe scanning tool results and a classifier that never sees tool results. | Prompt injection | PARTIAL | gates.py:87-99 (scan_injection on read/grep/web results); tools/web.py:36-41 | NO | |
| CC1-30-20 | Project trust: until a directory is trusted, repo-supplied allow rules and marketplaces are held back. | Project trust | N/A | - | NO | |
| CC1-30-21 | Sandboxing: OS-level filesystem and network isolation for Bash, separate from permission rules, so work inside it needs no per-command prompts. | Sandboxing | SAME | sandbox.py:55-140; config.py:46-48 | NO | |
| CC1-30-22 | Settings layers, highest first: managed, `--settings`, local, project, user; arrays merge, scalars override. | Settings layers | PARTIAL | config.py:336-346 (env > YAML > defaults; lists replace) | NO | |
| CC1-30-23 | A subagent has its own context, system prompt, tool access and permissions and returns a summary; built-ins Explore, Plan, general-purpose. | Subagent | SAME | subagents.py:21-37 (research, coding, asset, general, checker) | NO | |
| CC1-30-24 | System prompt = tools use, safety, formatting; the first layer of the prompt cache; CLAUDE.md and output style are not part of it but arrive as system reminders. | System prompt | SAME | prompts.py:32-96 (static); context.py:96-97 | NO | |
| CC1-30-25 | System reminders are harness-added context (CLAUDE.md, output style, hook additionalContext, skills list, a changed-file note, attribution lines), wrapped in `<system-reminder>` inside a user message (or a system-role message on some models). | System reminder | PARTIAL | llm.py:50-65 (later system notes sent as user turns tagged [Harness note]); prompts.py:44-45 | ADOPT | the changed-file note is missing (CC1-01-29) and notes are not kept in history (CC1-05-9) |
| CC1-30-26 | A turn runs from the user's message until Claude finishes responding; Stop hooks fire at its end. | Turn | SAME | orchestrator.py:350-364,528-531 | NO | |
| CC1-30-27 | A verification loop (a runnable check Claude iterates on) is the prerequisite for `/goal`, unattended runs and workflows; without one the agent alone decides it is finished. | Verification loop | SAME | prompts.py:69-70; tools/browser.py:26-30 | NO | |

### Gaps (glossary)
- CC1-30-25 ADOPT: system-reminder behaviour (changed-file note; keep notes that must persist).

## Troubleshooting (performance, stability, search)
URL: https://code.claude.com/docs/en/troubleshooting.md | fetched: 2026-10-29 | raw: inv/raw/CC1/troubleshooting.txt (206 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Troubleshooting (intro, symptom table) | 2 |
| Performance and stability / High CPU or memory usage | 3 |
| Large tables are cut off in the terminal | 1 |
| Auto-compaction stops with a thrashing error | 2 |
| Command hangs or freezes | 1 |
| Garbled text / Stray `>0q` / Mouse wheel / Clipboard in sandbox / Clipboard over SSH | 0 (terminal display issues) |
| Search and discovery issues | 1 |
| Slow or incomplete search results on WSL | 1 |
| Get more help | 0 (support contacts) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-22-1 | Symptom routing: install/login, config not applying, mode surprises, API 5xx/529/429, model not found, disk full (`Disk full:`, `ENOSPC`, `Command output was lost`), IDE issues, performance. | intro | PARTIAL | api.py:377-390 (/health) | NO | |
| CC1-22-2 | `/doctor` checks installation, settings, extensions and context usage and proposes fixes after confirmation; `claude doctor` when it will not start. | intro | PARTIAL | api.py:377-390; sandbox.py:74-114 (self_test) | NO | |
| CC1-22-3 | High resource use: `/compact` regularly ("Not enough messages to compact." when too few turns, even if one paste filled the context), restart between tasks, gitignore build dirs, `--safe-mode` to isolate customisations. | High CPU or memory | PARTIAL | context.py:358-359 (returns 0 when nothing to summarise) | NO | |
| CC1-22-4 | Heap over 2.5 GB shows a critical warning; restart and `--continue`. | High CPU or memory | N/A | - | NO | client process |
| CC1-22-5 | `/heapdump` writes a snapshot (contains the full conversation and credentials: never share) and a diagnostics JSON (safe to attach). | High CPU or memory | N/A | - | NO | |
| CC1-22-6 | Tables over 200 rows render their first 200 plus "N more rows not shown"; the full table stays in context; for very large tables ask for a file. | Large tables | SAME | prompts.py:54-55 (save extracted tables to files) | NO | |
| CC1-22-7 | Thrashing error: compaction succeeded but an output refilled the window several times; it stops instead of looping. | Thrashing | SAME | context.py:32,398-403 | NO | |
| CC1-22-8 | Recovery: read the oversized file in smaller chunks, `/compact` with a focus that drops it, move the work to a subagent, or `/clear`; if it returns after clear, compare the Messages row with startup rows in `/context`. | Thrashing | PARTIAL | context.py:400-403 (message: start a new chat or split the request) | ADOPT | name the documented recovery steps in the CompactionThrashing message (read in smaller ranges, use a subagent for the big file, new chat) |
| CC1-22-9 | A hang: Ctrl+C, else restart; the conversation is kept (`claude --resume`). | Hangs | SAME | api.py:340-346; orchestrator.py:238-240 | NO | |
| CC1-22-10 | If search misses files, the bundled ripgrep may not run; install the system one and set `USE_BUILTIN_RIPGREP=0`; `claude doctor` shows the Search line. | Search | N/A | - | NO | Python grep |
| CC1-22-11 | Cross-filesystem WSL search can silently return fewer matches: search narrower, keep the project on the Linux filesystem. | WSL | N/A | - | NO | |

### Gaps (troubleshooting)
- CC1-22-8 ADOPT: thrashing error names the recovery steps.

## Debug your configuration
URL: https://code.claude.com/docs/en/debug-your-config.md | fetched: 2026-10-29 | raw: inv/raw/CC1/debug-your-config.txt (174 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Debug your configuration (intro) | 1 |
| See what loaded into context | 4 |
| Check resolved settings | 2 |
| Check MCP servers | 0 (MCP; CC2) |
| Check hooks | 4 |
| Test against a clean configuration | 2 |
| Check common causes | 4 |
| Related resources | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-23-1 | When a feature does not appear, the usual cause is that the file did not load, loaded from elsewhere, or was overridden: inspect what actually loaded. | intro | PARTIAL | api.py:377-390 (/health) | NO | |
| CC1-23-2 | `/context` shows the context by category (system prompt, tools, MCP tools, subagents with source, memory files, skills, messages); follow with `/memory`, `/skills`, `/hooks`, `/mcp`, `/permissions`, `/doctor`, `/debug`, `/status`. | What loaded | MISSING | - | CHECK | a /context-style breakdown (CC1-04-29) |
| CC1-23-3 | `/doctor` reports invalid settings files, unused extensions, duplicate subagent names and derivable CLAUDE.md content. | What loaded | MISSING | config.py:276-287 (unknown keys are skipped silently) | ADOPT | log a warning for unknown or mistyped keys in config.yaml / config.ui.yaml at load (a typo now silently keeps the default) |
| CC1-23-4 | If a file loaded but is not followed, the cause is how it is written (vague, conflicting, too long). | What loaded | SAME | - | NO | |
| CC1-23-5 | Instructions shape decisions; permissions and hooks enforce limits. | What loaded | SAME | config.py:6-7 | NO | |
| CC1-23-6 | Settings merge: managed first, then local > project > user; flags and env vars are a further override layer. | Resolved settings | SAME | config.py:336-346 (defaults < YAML < env) | NO | |
| CC1-23-7 | `claude doctor` prints read-only diagnostics; `/status` shows active setting sources. | Resolved settings | PARTIAL | api.py:377-390 | NO | which config file loaded is not reported |
| CC1-23-8 | `/hooks` lists hooks per event; hooks belong under the `"hooks"` key in settings, not a standalone file; skill-frontmatter hooks appear after the skill runs. | Check hooks | PARTIAL | config.py:255-258 (hooks key in Settings) | NO | |
| CC1-23-9 | A `matcher` that is a JSON array is an invalid setting (under PreToolUse/PermissionRequest none of the file's other hooks load). | Check hooks | DIFFERENT | hooks.py:374-381 (str() of a list never matches; no warning) | CHECK | warn on a non-string matcher |
| CC1-23-10 | `|` or `,` separate tool names in a matcher (comma since v2.1.191); a misspelled or lowercase name matches nothing (case-sensitive). | Check hooks | PARTIAL | hooks.py:374-381 (regex fullmatch: `a|b` works, `a,b` does not; case-sensitive) | NO | |
| CC1-23-11 | Settings edits apply in the running session after a short file-stability delay. | Check hooks | DIFFERENT | config.py:349-361 (settings loaded once per process) | NO | restart needed |
| CC1-23-12 | `claude --debug` logs each hook event, matchers checked, exit code and output. | Check hooks | SAME | orchestrator.py:366-368 (hook_command records in the trajectory); hooks.py:430-441 | NO | |
| CC1-23-13 | `--safe-mode` disables CLAUDE.md, skills, plugins, hooks, MCP, custom commands/agents/styles/keybindings (managed policy still applies) to isolate a cause. | Clean config | PARTIAL | config.py:313-321 (fix flags all off by default; ARCNAVE_FIXES_ALL toggles) | NO | |
| CC1-23-14 | A fully clean run: empty directory, fresh `CLAUDE_CONFIG_DIR`, `--setting-sources user`; then add files back one at a time. | Clean config | N/A | - | NO | |
| CC1-23-15 | Common causes: hooks in `~/.claude.json` instead of settings.json; local overrides project; skill file not in a folder (`.claude/skills/name/SKILL.md`); `disable-model-invocation` or a non-matching description; subdirectory CLAUDE.md on demand; Explore/Plan skip CLAUDE.md. | Common causes | PARTIAL | skills.py:310-313 (only folders with SKILL.md load) | NO | |
| CC1-23-16 | No `SessionEnd` hook means cleanup never runs at session end. | Common causes | MISSING | hooks.py:355-360 | NO | |
| CC1-23-17 | MCP config pitfalls (`.mcp.json` at repo root under `mcpServers`, approval, absolute paths, per-server env). | Common causes | N/A | - | NO | |
| CC1-23-18 | `Bash(rm *)` deny does not block `/bin/rm` or `find -delete`: rules match the literal string; use a PreToolUse hook or the sandbox for a guarantee. | Common causes | SAME | approvals.py:22-31 (_DELETE_CODE, _DELETE_WORD also catch find -delete, os.remove, `rm /abs`) | NO | |

### Gaps (debug-your-config)
- CC1-23-3 ADOPT: warn on unknown config keys at load.
- CC1-23-9 CHECK: warn on a non-string hook matcher.

## Overview
URL: https://code.claude.com/docs/en/overview.md | fetched: 2026-10-29 | raw: inv/raw/CC1/overview.txt (244 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Overview (intro) | 0 (product description) |
| Get started (Terminal, VS Code, Desktop, Web, JetBrains tabs) | 0 (installation steps) |
| What you can do | 3 |
| Use Claude Code everywhere | 1 |
| Next steps | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-31-1 | For features and bugs Claude plans the approach, writes code across files and verifies it works; for a bug it traces the symptom to a root cause. | What you can do | SAME | prompts.py:48-73 | NO | |
| CC1-31-2 | Claude Code is composable (Unix philosophy): pipe logs in, run it in CI, chain it with other tools. | What you can do | PARTIAL | api.py:81 (OpenAI-compatible endpoint); queue.py:5 | NO | |
| CC1-31-3 | Lead-agent pattern: several agents on different parts of a task, a lead coordinates, assigns and merges. | What you can do | PARTIAL | subagents.py:112-125 | NO | |
| CC1-31-4 | Every surface uses the same engine, so instructions, settings and MCP servers work across them. | Everywhere | SAME | api.py (UI and queue use one Orchestrator) | NO | |

### Gaps (overview)
- none.

## Platforms and integrations
URL: https://code.claude.com/docs/en/platforms.md | fetched: 2026-10-29 | raw: inv/raw/CC1/platforms.txt (85 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Platforms and integrations (intro) | 1 |
| Where to run Claude Code | 1 |
| Connect your tools | 0 (integration list) |
| Work when you are away from your terminal | 0 (product comparison) |
| Related resources / Platforms / Integrations / Remote access | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-32-1 | The same engine runs on every surface; each surface is tuned for a way of working. | intro | SAME | api.py | NO | |
| CC1-32-2 | Configuration, project memory and MCP servers are shared across local surfaces on the same project. | Where to run | SAME | memory.py:31-38 (per-user memory shared by UI and queue jobs) | NO | |

### Gaps (platforms)
- none.

## Error reference
URL: https://code.claude.com/docs/en/errors.md | fetched: 2026-10-29 | raw: inv/raw/CC1/errors.txt (6254 lines) | method: curl-md
Reading note: read line by line: Find your error (index), Automatic retries, Server errors, Request errors, Tool errors, Rewind, Session saving, lower quality, Report an error, and the CLI / background / configuration entries named in the rules below. The account, billing, sign-in, Remote Control, cloud-provider credential, plugin-marketplace, IDE-wrapper and managed-settings entries were read by heading and scanned for behaviour lines (retry counts, timeouts) only; see Doubts.

### Section ledger
| Section heading | rules |
|---|---|
| Error reference (intro) / Find your error | 0 (index table mapping about 380 messages to the sections below) |
| Automatic retries | 9 |
| What you see while Claude Code retries or waits / Waiting for API response / The waiting banner comes and goes behind a gateway | 2 |
| Tune retry behavior | 2 |
| Server errors: API Error 500, Repeated 529, Request timed out, No response from API | 4 |
| The response above may be incomplete | 3 |
| Auto mode cannot determine the safety of an action / The server returned no safety verdict / Was not reviewed and did not run | 1 (classifier; no harness classifier) |
| Agent terminated early due to an API error | 1 |
| Usage limits (9 entries: session limit, 1M credits, unanswered confirm, temporary limiting, 429, monthly spend, spend limit, credit balance, could not update) | 1 (Anthropic plans; 429 throttles retried) |
| Authentication errors (about 45 entries: login, API key, apiKeyHelper, headers, org policy, Remote Control, OAuth, MCP credentials, AWS/Google/Foundry credentials, gateways) | 1 (account/auth) |
| Network and connection errors (Unable to connect, Socket closed, empty or malformed response, streaming ended with no data, Bedrock content-type, SSL, cloud host allowlist, proxy refused, sessions API, Remote Control, feedback, MCP timeout during sleep) | 2 |
| Request errors: Prompt is too long | 4 |
| Context exceeds the token limit | 1 |
| Request too large | 2 |
| Image was too large / Unable to resize image | 2 |
| Request rejected as unprocessable / PDF errors | 2 |
| Extra inputs are not permitted / Tool input schema is invalid / MCP tool name over 128 / tool_use.name over 200 | 2 |
| Model errors (selected model, unrecognized id, not found, confirm, Opus on Pro, unsupported, restricted, default, PreModelSwitch, save default, advisor ranking) | 0 (Anthropic model catalogue) |
| thinking.type.enabled / Effort with thinking off / Thinking budget exceeds output limit / Response exceeded the output token maximum | 3 |
| Tool use or thinking block mismatch / Invalid redacted_thinking / Unsupported tool content removed / role 'system' must precede an 'assistant' message / Invalid encrypted_content | 3 |
| Usage Policy refusal / cybersecurity flag / reasoning_extraction / Output blocked by content filtering | 2 |
| Command-line errors (56 entries: flag conflicts, agents config, cloud sessions, stash, json-schema, settings file 2 MiB, directory gone, temp dir, trust, import, MCP add/remove/OAuth ports, security-review, skill shell command refused, print input, unknown command, ultrareview, GitHub, resume failures, renderer, desktop, output styles, recap, feedback) | 3 |
| Plugin errors (20 entries) | 0 (plugin marketplace) |
| Tool errors | 9 |
| Background session errors (20 entries) | 1 |
| Wrapper and IDE errors (4 entries) | 0 (IDE/SDK wrapper) |
| Rewind warnings and errors | 2 |
| Session saving warnings | 1 |
| Configuration warnings (28 entries) | 3 |
| Responses seem lower quality than usual | 2 |
| Report an error | 0 (support routes) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| CC1-21-1 | Transient failures are retried up to 10 times with exponential backoff before an error is shown (`CLAUDE_CODE_MAX_RETRIES`, default 10, cap 15). | Automatic retries | PARTIAL | config.py:31 (max_retries 2); llm.py:183-207 (waits 1 s, 2 s) | CHECK | a local vLLM restart or OOM takes longer than 3 s; more retries with backoff would ride it out |
| CC1-21-2 | Retried: server errors, overloads and timeouts before any response streamed; temporary 429 throttles (not spend-limit 429s); dropped connections before any part completed. | Automatic retries | SAME | llm.py:183-207 (connection errors, 408/409/429/5xx, before the body is read) | NO | |
| CC1-21-3 | A stalled stream (headers but no data, or thinking done but no text) is aborted and re-sent at most once. | Automatic retries | MISSING | llm.py:249-322 (no idle watchdog on the stream) | CHECK | a hung vLLM stream blocks until timeout_s 600 |
| CC1-21-4 | A request rejected because input + max_tokens exceeds the context is retried with a smaller max_tokens; if nothing fits, compact instead. | Automatic retries | SAME | orchestrator.py:766-774 (max_tokens fitted to the window), 714-734 (overflow -> mask, summarize, minimal) | NO | |
| CC1-21-5 | A response that says it calls a tool but contains none: ask for the tool call again, up to two times; then "The model's tool call could not be parsed (retry also failed)". | Automatic retries | PARTIAL | llm.py:99-121 (_parse_tool_args repairs arguments); orchestrator.py:519-534 (no tool call = final answer) | CHECK | a Qwen reply that announces a call but emits none ends the run as a "final answer"; needs log evidence before a fix |
| CC1-21-6 | Not retried: TLS certificate failures (reported at once), failures after a block or tool call completed (no re-run, since tools could run twice; keep completed output and continue), failures after the response finished, policy denials. | Automatic retries | PARTIAL | llm.py:183-207 (retries only before the body is read: SAME for the no-double-run rule); orchestrator.py:710-718 (a mid-stream error ends the run) | CHECK | Claude keeps the completed part and continues from finished tool calls |
| CC1-21-7 | Spinner shows "Retrying in Ns · attempt x/y"; after 20 s without data (45 s behind a gateway) a "Waiting for API response" banner. | Retry display | PARTIAL | orchestrator.py:762-763 (llm events with latency only) | NO | UI |
| CC1-21-8 | `CLAUDE_CODE_RETRY_WATCHDOG=1` retries 429/529 indefinitely in unattended runs; 529 backoff base 500 ms, ceiling 32,000 ms; `API_TIMEOUT_MS` 600,000 for response headers; non-streaming attempts 300 s; `CLAUDE_STREAM_FIRST_BYTE_TIMEOUT_MS`. | Tune retry | PARTIAL | config.py:30 (timeout_s 600) | NO | |
| CC1-21-9 | 5xx: show status and the API's message; HTML error pages show the page title; type "try again" since the message is still in the conversation. | Server errors | PARTIAL | llm.py:46-48 (LLMError text) | NO | |
| CC1-21-10 | Request timed out: default 10 min; first-byte deadline aborts a streaming request with no headers and re-sends once. | Server errors | PARTIAL | config.py:30 | NO | |
| CC1-21-11 | Mid-response failure after a completed block: keep what completed, run the finished tool calls, add "The response above may be incomplete"; in non-interactive runs and subagents, prompt the model to continue up to three times when the cut text has no tool calls. | Incomplete response | PARTIAL | fixes.py LENGTH_NOTE + orchestrator.py:502-515 (truncation_guard: up to 3 continue rounds for finish_reason length) | CHECK | covers length cuts, not stream errors |
| CC1-21-12 | Variants name the cause: server error, connection lost, computer slept, stopped arriving, part never arrived, malformed stream. | Incomplete response | N/A | - | NO | |
| CC1-21-13 | A dropped/duplicated/damaged event before any text: re-issue, or re-send without streaming. | Incomplete response | MISSING | llm.py:249-322 | NO | |
| CC1-21-14 | A subagent whose request failed terminally returns "Agent terminated early due to an API error: <detail>"; a foreground subagent with text output returns that partial output marked incomplete. | Agent terminated early | PARTIAL | tools/base.py:87-88 ("[error] run_subagent failed: ..."); subagents.py:85-91 (PARTIAL marking for step/time stops) | NO | |
| CC1-21-15 | Auto-mode classifier failures (unavailable, unparseable, too long, no verdict x10) deny or fall back to a prompt; reads/searches/edits in the working dir skip the classifier. | Auto mode errors | N/A | - | NO | no classifier |
| CC1-21-16 | Usage-limit, spend-limit, credit, login, API-key, OAuth, Remote Control, cloud-credential errors (dozens of entries) with their fixes. | Usage / Auth | N/A | - | NO | Anthropic account and billing |
| CC1-21-17 | An apiKeyHelper or credential failure is re-run and retried up to two more times (three attempts) before the error. | Auth | N/A | - | NO | |
| CC1-21-18 | A non-streaming retry that returns HTTP 200 without an API message reports "empty or malformed response" with the content type, body kind and size so the intercepting hop is visible. | Network | PARTIAL | llm.py:226-247 | NO | |
| CC1-21-19 | A stream that ends with no usable data is retried once without streaming (warning once per session). | Network | MISSING | llm.py:249-322 | NO | |
| CC1-21-20 | "Prompt is too long" (interactive: "Context limit reached · /compact or /clear to continue"); if automatic compaction failed, the message names the underlying error. | Prompt too long | PARTIAL | orchestrator.py:717-718 (raises when recoveries are used up, without the cause chain) | NO | |
| CC1-21-21 | Compaction for this error summarises the oldest exchanges and keeps the newest; last resort: keep the newest prompt verbatim and summarise everything before it; skip when there is nothing to carry forward. | Prompt too long | SAME | context.py:347-377 (all user messages verbatim + recent tail); context.py:407-416 (minimal: task + summary + last pair) | NO | |
| CC1-21-22 | A single-exchange conversation cannot be compacted: say whether the request is mostly conversation or system prompt/tools/attachments. | Prompt too long | PARTIAL | context.py:358-359 (returns 0) | NO | |
| CC1-21-23 | `/context` warns when the conversation is past the window or past a compaction window. | Context exceeds | MISSING | - | NO | see CC1-04-29 |
| CC1-21-24 | Request body limit 32 MB before tokenisation; images/documents are stripped and the request retried when they caused it; reference large files by path instead of pasting. | Request too large | PARTIAL | context.py:171-186 (old images stubbed); config.py:180 | NO | |
| CC1-21-25 | Image limits: 8000 px on the longest edge for one image, 3000 px when more than 20 images are in context; Claude Code resizes to the 2000x2000 limit; a refused image is removed and the session continues. | Image too large | SAME | config.py (agent_image_long_side_px 2,000; agent_image_max_bytes 2 MB re-encode, 2026-11-14); tools/docs.py prepare_image; orchestrator.py _is_image_refusal + context.drop_images (2026-11-14) | NO | GAIA 872bfbb1 crash fixed; checked 3/3 live |
| CC1-21-26 | On an "unprocessable" refusal the oldest images and documents are removed and the request re-sent. | Unprocessable | SAME | orchestrator.py: an HTTP 400 blaming an image removes the images (context.drop_images) and re-sends once (2026-11-14) | NO | removes all images, not only the oldest batch |
| CC1-21-27 | PDF limits for attachment: max 100 pages, 20 MB; password-protected or invalid PDFs: extract text (pdftotext) or read page ranges; page reads need pdftoppm. | PDF errors | SAME | tools/fs.py:37,160-168 (page ranges); tools/docs.py:344 (poppler error text); ingest.py (pdftotext layout) | NO | |
| CC1-21-28 | Beta-only fields rejected by a gateway are dropped and the request re-sent once; invalid tool schemas are excluded; tool names over 128 chars are not sent; tool_use names over 200 chars are cut and fail as "No such tool". | Extra inputs / schemas | SAME | tools/base.py:72-73 (unknown tool -> error with the available list) | NO | |
| CC1-21-29 | Effort above `high` is refused with thinking off; the thinking budget must be below max_tokens. | Thinking errors | SAME | config.py:35 (budget <= max_tokens - 256) | NO | |
| CC1-21-30 | Output token maximum reached: the cut text stays; reply "continue"; ask for output in smaller pieces (one file or section per reply). | Output max | SAME | orchestrator.py:502-515 (truncation_guard); fixes.py LENGTH_NOTE | NO | |
| CC1-21-31 | History must keep tool_use / tool_result / thinking blocks consistent (orphaned results, duplicate IDs are 400 errors); recover with `/rewind`. | Block mismatch | PARTIAL | context.py:353-354,412-413,440-442 (tails never start with an orphan result); orchestrator.py:537-542 (every call gets a result) | CHECK | an interrupted run can save a call without a result (CC1-07-5) |
| CC1-21-32 | A system message the API refuses mid-conversation is re-sent as a user message. | role 'system' | SAME | llm.py:50-65 (later system notes always sent as user turns tagged [Harness note]) | NO | |
| CC1-21-33 | Refused content blocks in history (redacted thinking, encrypted search results) are left out and the request retried once. | Invalid blocks | N/A | - | NO | |
| CC1-21-34 | A Usage Policy refusal evaluates the whole conversation, so rewind past the triggering turn or start a new session; a new message in the same session re-triggers it. | Refusals | PARTIAL | api.py:287-337 (rewind available) | NO | |
| CC1-21-35 | `reasoning_extraction` refusals: do not instruct the model to write out its thinking verbatim or in a fixed format (`<thinking>` section, scratchpad, JSON `reasoning` field); ask for a short explanation or evidence instead. | Refusals | SAME | prompts.py:82-90 (no reasoning-format instruction); prompts.py:86 | NO | relevant to skill authoring |
| CC1-21-36 | Settings files over 2 MiB, or not regular files, are refused at start. | CLI errors | MISSING | config.py:336-341 (no size/type check) | NO | admin-controlled file |
| CC1-21-37 | A deleted current directory, or an unreadable one (EACCES/EPERM), stops start-up with a clear message. | CLI errors | N/A | - | NO | |
| CC1-21-38 | A failed resume refuses to continue in a partially loaded state ("Failed to resume the conversation", exit 1); an unknown session ID is reported, duplicates refused. | CLI errors | DIFFERENT | orchestrator.py:173-188 (a state file that fails to parse returns False and the chat starts empty under the same id; the next save overwrites it) | ADOPT | refuse or back up a corrupt state file instead of silently overwriting the saved chat |
| CC1-21-39 | A skill's `!command` with hidden control characters is refused and shown with `�` in place of each. | CLI errors | N/A | - | NO | no skill shell blocks |
| CC1-21-40 | Unknown tool names get an error with a case hint ("call Read instead"); the turn continues. | Tool errors | SAME | tools/base.py:72-73 | NO | no case hint |
| CC1-21-41 | A remote tool whose connection closed before an answer may have run: check before repeating; repeat automatically only tools marked safe to repeat. | Tool errors | N/A | - | NO | no remote tools |
| CC1-21-42 | A subagent whose tool list resolves to nothing is refused, with entries grouped as unrecognised / not available to subagents / no match. | Tool errors | SAME | subagents.py:33-48 (fixed lists) | NO | |
| CC1-21-43 | A null byte in a path or pattern returns an error telling Claude to remove it; the turn continues. | Tool errors | PARTIAL | tools/base.py:87-88 (generic "[error] <tool> failed: ValueError") | NO | |
| CC1-21-44 | An image file over 128 MB is refused with advice to resize; a pipe/device sending more than 128 MB stops. | Tool errors | MISSING | - | NO | |
| CC1-21-45 | A write to MEMORY.md that leaves it over 200 lines / 25 KB succeeds but returns an error asking to rewrite it under about 140 lines (frontmatter and HTML comments excluded from the count); a milder reminder near the limit. | Tool errors | DIFFERENT | memory.py:74 (consolidation result over 4,000 chars is discarded) | NO | |
| CC1-21-46 | A `pkill` pattern that matches the agent's own process is refused (tested with pgrep first); use `pkill -P $$`. | Tool errors | N/A | sandbox.py:115-135 (bwrap) | NO | the sandbox hides harness processes; check pid namespace in Doubts |
| CC1-21-47 | Symlink resolution is re-checked between the permission check and the operation; writes through a symlink are refused with the target to use. | Tool errors | N/A | sandbox.py:260-278 (host_path) | NO | |
| CC1-21-48 | Disk full / quota / inodes: the result says "The command was not started" (output file could not be created) or "Disk full: ... whatever this command printed was lost", naming the volume and the fix. | Tool errors | MISSING | tools/shell.py:99-124; tools/base.py:145-146 (spill failure noted) | CHECK | a full VM disk would surface as an opaque error; a clear message helps the model stop retrying |
| CC1-21-49 | Edit refuses non-UTF-8 files and tells Claude to use a shell command that keeps the encoding or to ask about converting. | Tool errors | SAME | tools/fs.py:338-341 | NO | |
| CC1-21-50 | Artifact publish refuses non-UTF-8 or U+FFFD content with the first position; network-share paths refused; a resend after a newer version is refused until merged. | Tool errors | PARTIAL | tools/fs.py:295-298 (U+FFFD refused on write, no position) | NO | |
| CC1-21-51 | WebFetch localhost refusal points to curl; a rate-limited domain check says not to retry in a loop or sleep, continue without the page and report it, at most one later try. | Tool errors | SAME | tools/web.py:83-85 | NO | the "do not retry in a loop" wording pattern fits web_fetch errors too |
| CC1-21-52 | A second process is not allowed to write to a conversation that is already open elsewhere. | Background sessions | MISSING | api.py:81-132 (a new chat message starts a run even if one is running for the same session_id; only rewind checks _run_tasks at api.py:303) | ADOPT | refuse (409) or queue a message for a session whose run is still active; two runs would share one Context (code reading, not reproduced) |
| CC1-21-53 | Rewind skips links, changed directories and unreadable backups and reports "Restored the code, but skipped N files". | Rewind | DIFFERENT | workspace.py:46-52 (git read-tree) | NO | |
| CC1-21-54 | "No files were restored" when backups are missing (retention sweep, failed fork copy) instead of silently succeeding. | Rewind | SAME | workspace.py:86-91 (error when no checkpoint ref) | NO | |
| CC1-21-55 | When transcript writes fail (ENOSPC, EDQUOT, EROFS, EACCES) a persistent warning says recent messages may not be saved; it clears at the next good write. | Session saving | MISSING | orchestrator.py:159-171 (save_state swallows every exception) | ADOPT | emit a warning event / log line when the state save fails |
| CC1-21-56 | Subagent descriptions over 15,000 tokens combined trigger a warning. | Configuration | N/A | - | NO | |
| CC1-21-57 | An instruction file that exists but was withheld (deny rule, outside working dirs, link loop) is reported, not silently skipped. | Configuration | MISSING | skills.py:324-326 (a skill with a missing dependency is dropped silently) | CHECK | log skills left out of the catalog |
| CC1-21-58 | A permission rule whose tool name matches no tool is flagged ("matches no tool · check for typos"); malformed rules and wildcard placement are warned. | Configuration | MISSING | config.py:238-241 | NO | see CC1-23-3 |
| CC1-21-59 | Unrecognised model IDs are logged once per model per process with a machine-readable `[claude-code:unrecognized_model]` line. | Configuration | N/A | - | NO | |
| CC1-21-60 | Lower-quality answers usually come from conversation state: check model, effort, context pressure and stale instructions. | Lower quality | SAME | config.py:120-125; context.py | NO | |
| CC1-21-61 | When a response goes wrong, rewinding and rephrasing works better than correcting in-thread, because the wrong attempt stays in context and anchors later answers. | Lower quality | PARTIAL | api.py:287-337 (rewind exists); prompts.py:58-59 | NO | user guidance |

### Gaps (errors)
- CC1-21-52 ADOPT: refuse or queue a second message while a run for the same session is active.
- CC1-21-38 ADOPT: do not overwrite a chat whose state file fails to parse.
- CC1-21-55 ADOPT: warn when the session state cannot be saved.
- CC1-21-1 / CC1-21-3 CHECK: more retries with backoff and a stream idle watchdog for local vLLM restarts.
- CC1-21-5 CHECK: announced-but-missing tool call handling. CC1-21-6 / 11 CHECK: keep completed output on mid-stream errors.
- CC1-21-48 CHECK: clear disk-full messages. CC1-21-57 CHECK: log skills left out of the catalog.

## Top gaps (ADOPT with MISSING / PARTIAL / DIFFERENT, most important first)
Bugs found by code reading (deterministic, but not yet reproduced by a test run; see Doubts):
1. **CC1-05-24** (also CC1-13-37, CC1-11-28, CC1-04-12..16): the post-compaction note (todo list, re-attached skill bodies, recent files, running jobs) goes into `pending_notes` for ONE model call (orchestrator.py:491-494; context.py:100-104) and is gone from every later request. Claude keeps re-injected content in the compacted context. Store it in history (`ctx.add_note`, unused today) or inside the summary message.
2. **CC1-12-11**: a conversation-only rewind returns 409 and skips `mark_rewind`, because `Orchestrator.rewind` returns no `ok` key (orchestrator.py:210-211) and api.py:333 counts success only on `ok`.
3. **CC1-07-12**: resume loses `files_ranged`, `files_partial` and `read_stamps` (orchestrator.py:159-188), so after a reload a partly read file counts as read whole (tools/fs.py:68) and write may replace it; edits lose the changed-on-disk check.
4. **CC1-21-52**: a new chat message starts a second run on a session whose run is still active (api.py:81-132; only rewind checks `_run_tasks`). Claude refuses a second writer on one conversation.
5. **CC1-21-38**: a state file that fails to parse starts an empty chat under the same id, and the next save overwrites the saved chat (orchestrator.py:173-188). Claude refuses to continue from a partly loaded transcript.

Documented behaviours to adopt:
6. **CC1-01-29 / CC1-05-33 / CC1-30-25**: tell the model when a file it read changed on disk (Claude's system reminder); today this is detected only when edit runs (tools/fs.py:344-372).
7. **CC1-05-9**: decide per harness note which must persist; every note is transient now (never stored in history).
8. **CC1-21-55**: warn when the session state cannot be saved (save_state swallows all errors, orchestrator.py:170-171).
9. **CC1-04-15 + CC1-06-63**: re-attach skills after compaction oldest-dropped-first (now alphabetical, orchestrator.py:813-822) and end a cut skill with a "read the rest at /work/.skills/<name>/SKILL.md" note.
10. **CC1-13-27**: strip invisible Unicode (tag characters, bidi controls, U+200B) from user messages and pasted/attached text; keep U+200C/U+200D, which Tamil and other Indic scripts need.
11. **CC1-25-5 / CC1-25-7 / CC1-25-26**: verify fan-out (wide_research) findings before use; report unverifiable claims as "not verified", separate from refuted; say when items were dropped by the cap (subagents.py:116 cuts silently).
12. **CC1-09-35**: checker subagent prompt: report only problems that affect correctness, skip style (subagents.py:27-30).
13. **CC1-09-37**: Stop-hook block cap should count consecutive blocks without a tool call between them (orchestrator.py:42,354 counts per run).
14. **CC1-05-30**: stub old images in batches so the cached prefix breaks once per batch, not on every new page view past 40 (orchestrator.py:386-388).
15. **CC1-22-8**: CompactionThrashing message should name the documented recovery (smaller ranges, subagent for the big file, new chat) (context.py:400-403).
16. **CC1-23-3**: warn on unknown or mistyped config keys at load (config.py:276-287 skips them silently).
17. **CC1-20-3**: show cached prompt tokens in the receipt (estimate already exists, orchestrator.py:683,757).
18. **CC1-06-24 / CC1-06-53**: strip HTML maintainer comments from SKILL.md/memory before injection; date each remembered fact.
19. **CC1-15-44**: add `egrep` and `fgrep` to BENIGN_EXIT1 (hooks.py:72).
20. **CC1-29-24**: page token-cost guidance for HTML deliverables (SVG over raster, no needless interactivity, summarise large data).

Owner decision needed:
- **CC1-20-40**: subagent, compaction-summary, web_fetch-extraction and view_pages VLM calls are outside the 600K per-message budget and the receipt (only orchestrator._llm_call counts, orchestrator.py:752-755). Claude counts subagent usage against the same usage.
- CC1-17-18 / CC1-17-30 / CC1-20-36: Claude uses adaptive effort, the harness uses fixed thinking budgets (owner decision; recorded only).

Main CHECK items (need a test or an owner call): CC1-15-96 (todo.py docstring cites a rule the page no longer states), CC1-15-61 (bash "view counts as read" too loose), CC1-15-92 (`allow_large`), CC1-15-28 / 15-32 (fork and background subagents), CC1-01-47 / 13-18 (mid-run queued messages), CC1-06-43 / 06-48 / 06-46 (model-written memory, 25KB index + topic files vs 2,000 chars), CC1-04-6 (thinking for compaction summaries), CC1-04-22 / 04-29 (focused compact, context breakdown), CC1-07-5 (close interrupted tool calls), CC1-21-1 / 21-3 / 21-5 / 21-6 (retries, stream watchdog, missing tool call, mid-stream partials), CC1-24-1 / 19-1 (goal evaluator, advisor-style check), CC1-16-1 (per-chat response style), CC1-09-33 (evidence in the final answer), CC1-03-14 (scratch folder), CC1-25-18 / 25-22 / 05-48 (schema results, staggered fan-out).

## Linked sources not assigned
Anthropic pages linked from the CC1 pages and not in the CC1 list (most belong to CC2, SDK, TOOLS, BUILD or are admin/client pages left out on purpose in 00-inventory.md):
- code.claude.com/docs/en: accessibility, admin-setup, agent-sdk/{cost-tracking, hosting, mcp, modifying-system-prompts, overview, permissions, python, quickstart, todo-tracking, troubleshooting, typescript}, agent-teams, agent-view, agents, amazon-bedrock, analytics, authentication, auto-mode-config, channels, channels-reference, claude-apps-gateway (+ -config, -deploy, -spend-limits), claude-code-on-the-web, claude-platform-on-aws, claude-projects, claude-security, cli-reference, cloud-environments, code-review, code-review-local, corporate-launcher, cross-session-messaging, data-usage, desktop, desktop-ios-simulator, desktop-linux, desktop-quickstart, desktop-scheduled-tasks, env-vars, feature-availability, fullscreen, gateways, github-actions, gitlab-ci-cd, google-vertex-ai, headless, hipaa-setup, hooks, hooks-guide, jetbrains, keybindings, llm-gateway (+ -connect, -protocol), managed-mcp, managed-settings, mcp, mcp-quickstart, microsoft-foundry, mobile, monitoring-usage, network-config, permission-modes, permissions, plugin-evals, plugins/{anthropic-marketplaces, cli-reference, code-intelligence, components, create, create-marketplace, host-marketplace, install, loading, manifest-reference, marketplace-reference, mods/create, mods/overview, org, overview, troubleshooting}, quickstart, remote-control, routines, sandboxing, scheduled-tasks, security, self-hosted-environments (+ -configuration, -deploy, -quickstart), server-managed-settings, settings, settings-reference, setup, skills, slack, statusline, sub-agents, terminal-config, terminal-guide, third-party-integrations, troubleshoot-install, ultrareview, voice-dictation, vs-code, web-quickstart, worktrees, zero-data-retention.
- platform.claude.com/docs/en: about-claude/glossary, about-claude/models/overview, about-claude/pricing, agents-and-tools/tool-use/advisor-tool, agents-and-tools/tool-use/web-search-tool, api/admin/analytics, api/compliance/apps/code/artifacts, api/errors, api/overview, api/rate-limits, build-with-claude/{claude-code-analytics-api, claude-in-microsoft-foundry, context-windows, effort, fast-mode, prompt-caching, prompt-engineering/prompting-claude-opus-5-5, refusals-and-fallback, vision, workspaces}, manage-claude/inference-hooks, managed-agents/overview.
- anthropic.com: legal/aup, research/end-subset-conversations, contact-sales, resources, supported-countries; claude.com blog posts (how-anthropic-teams-use-claude-code, "Steering Claude Code", "Choosing a Claude model and effort level", "Spending your effort", "Lessons from building Claude Code: prompt caching is everything", "How Claude Code works in large codebases"); support.claude.com cyber-safeguards article. The blog post "Lessons from building Claude Code: Prompt caching is everything" is clearly on topic (design of plan mode, deferred tools, compaction) and is not assigned to any cluster: worth adding.

## Doubts
- Harness copy: compared with the local `D:\arcnave-harness` (HEAD d77f921). Memory notes say the live harness is on the VM; line numbers may differ there.
- Bugs 1-5 in Top gaps come from reading the code, not from a failing run. Each is deterministic in the code path shown, but none was reproduced with a test.
- prompt-library: the prompt cards are drawn by a client component; neither the markdown nor the server HTML contains them (only the six pattern examples were read). claude-directory: the interactive file-tree explorer text is likewise not in the markdown; the file reference table was read.
- errors.md (6,254 lines): the retry, server, request, tool, rewind, session-saving, quality and the named CLI/configuration entries were read line by line. The account/billing/sign-in/Remote Control/cloud-credential, plugin-marketplace, IDE-wrapper and most managed-settings entries were read by heading and scanned for behaviour lines (retries, timeouts) only, after the helper agent for that page failed (concurrency limit, then a session usage limit). Treat that part as partly LOSSY.
- Helper forks could not be started (concurrent subagent limit), so all 32 sources were read by this agent alone; long pages were read from a blank-line-stripped copy that keeps the original line numbers.
- CC1-05-8: whether Qwen3.8's chat template renders reasoning_effort into the prompt (which would make effort switches break vLLM's prefix cache) was not checked.
- CC1-21-46: whether the bwrap sandbox uses a separate PID namespace (so `pkill -f` cannot hit the harness) was not checked in sandbox.py.
- CC1-28-16: Playwright's default handling of JS dialogs in page_probe.py was not tested.
- CC1-15-77: Claude Grep's default head_limit of 250 comes from the live tool schema, not from this page.
- config.py:86 says Qwen3.8-27B degrades beyond ~100K tokens while config.ui.yaml auto-compacts near the 1,048,576 window; the two design notes conflict (outside this cluster's rules, flagged for the owner).
