## Checkpoint
Stopped by owner at changelog line 1689 (end of version 2.1.289); lines 1690..3174 (2.1.288 down to 2.1.274) not re-read; round-1 file 12-changelog-whatsnew.md covers them by keyword filter only.

# Changelog re-read, round 2, part A (cluster LOG, 2.1.312 - 2.1.289)
Agent coverage: 1 source assigned (Claude Code changelog, lines 1-3174 = 2.1.312 to 2.1.274), read line by line with no keyword filter for lines 1-1689 (2.1.312 to 2.1.289, 28 version headings, 2,117 bullets); lines 1690-3174 (8 headings, 2.1.288-2.1.274, about 1,000 bullets) not read: stopped on the owner's order. 0 failed.

## Claude Code changelog (re-read)
URL: https://code.claude.com/docs/en/changelog.md | fetched: 2026-10-29 (by round 1) | raw: inv/raw/LOG/changelog.txt (12,313 lines; range 1-3174) | method: curl-md, read in Read calls of 170-255 lines, every bullet looked at (PARTIAL range: see Checkpoint)

How rows were made: every bullet that states agent behaviour, a limit, a default or an intended behaviour revealed by a fix was recorded with its changelog line. Where round 1 already had the rule, the row below only confirms it (its status and verdict are reused, not re-derived). New rules get IDs `LOG-02a-NNN` and their own harness check. Harness evidence is from `D:\arcnave-harness` as read on 2026-10-29 (read only). "Lnnn" = changelog line.

### Section ledger (one row per version heading)
| Version | bullets | rules recorded | skipped (category counts) |
|---|---|---|---|
| 2.1.312 | 39 | 9 | 30: UI 9, cloud/Remote Control 6, Claude Tag 4, IDE 2, admin/gateway/OTel 4, Code Review 1, billing 1, bug without stated behaviour 3 |
| 2.1.311 | 92 | 31 | 61: UI 17, IDE 7, cloud/RC/self-hosted/daemon 13, Tag 3, Code Review 2, startup perf 4, MCP CLI 3, billing/login 3, telemetry 1, perf 3, bug 5 |
| 2.1.310 | 26 | 5 | 21: cloud 6, Tag 3, Code Review 2, IDE 2, UI 3, install 1, perf 1, bug 3 |
| 2.1.309 | 79 | 28 | 51: IDE 9, cloud 4, Tag 5, Code Review 2, claude-api/dataviz skill content 7, UI 6, feedback/privacy 3, worktree 4, self-hosted 1, provider 2, mods 1, bug 7 |
| 2.1.308 | 1 | 0 | 1: "bug fixes and reliability" |
| 2.1.307 | 43 | 9 | 34: IDE 6, cloud/self-hosted 6, Code Review 1, OTel 2, MCP 4, provider 3, UI 2, login 1, bug 9 |
| 2.1.306 | 2 | 1 | 1: cloud |
| 2.1.305 | 38 | 6 | 32: IDE 2, Tag 4, Code Review 2, cloud/RC/self-hosted 6, MCP/plugin admin 3, provider 2, UI 6, billing 1, worktree 1, bug 5 |
| 2.1.304 | 76 | 20 | 56: mods 11, IDE 5, Tag 2, Code Review 2, cloud/RC 4, claude-api 2, UI 9, login/privacy/OTel 5, perf 5, provider 2, bug 9 |
| 2.1.303 | 1 | 0 | 1: generic |
| 2.1.302 | 63 | 15 | 48: Tag 13, cloud/RC 9, IDE 3, UI 5, plugin 3, OTel 1, provider 3, MCP 2, billing 1, design 2, perf 1, bug 5 |
| 2.1.301 | 51 | 9 | 42: mods 4, OTel 3, IDE 6, UI 9, self-hosted 3, provider/login 4, billing 1, claude-api 1, worktree 1, perf 2, bug 8 |
| 2.1.300 | 88 | 25 | 63: mods 7, IDE 11, Tag 5, cloud/RC 6, Code Review 2, OTel 3, worktree 4, UI 6, provider/login 6, daemon 3, bug 10 |
| 2.1.299 | 190 | 44 | 146: mods 22, MCP/plugin admin 18, cloud/RC/self-hosted 19, IDE 3, Tag 7, Code Review 1, UI 22, gateway/login 12, telemetry 2, worktree 5, perf 6, bug 29 |
| 2.1.296 | 79 | 22 | 57: gateway/admin 6, mods/plugins 9, IDE 4, cloud 4, Tag 6, Code Review 2, UI 6, pricing 1, skill content 1, MCP 3, transcript GC 3, bug 12 |
| 2.1.295 | 143 | 52 | 91: gateway 11, mods/plugins 22, IDE 4, cloud/RC 6, Tag 6, UI 16, MCP 6, login/settings 4, OTel 1, perf 2, bug 13 |
| 2.1.294 | 2 | 2 | 0 |
| 2.1.293 | 56 | 13 | 43: model/pricing 1, mods 3, Chrome 2, Tag 6, Code Review 1, ultrareview 2, UI 13, RC 3, daemon/login 2, skill sync 1, bug 9 |
| 2.1.292 | 92 | 22 | 70: mods/plugins 21, MCP 4, Tag 8, Code Review 3, cloud/RC 8, UI 10, proxy 2, cron 3, bug 11 |
| 2.1.291 | 2 | 1 | 1: cloud |
| 2.1.290 | 190 | 49 | 141: mods/plugins 21, gateway 9, IDE 7, cloud/RC/self-hosted 10, Tag 6, Code Review 2, ultrareview 8, UI 21, daemon/agents view 10, MCP 4, login/telemetry 5, skill content 4, cron 2, perf 4, bug 28 |
| 2.1.289 | 27 | 4 | 23: mods/plugins 17, UI 3, artifact viewer 1, bug 2 |
| 2.1.288 - 2.1.274 (8 headings, lines 1690-3174) | ~1,000 | not read | stopped by owner |

### Rules (new in round 2), grouped by topic
| ID | Rule (paraphrased) | Version (line) | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| **Context and compaction** | | | | | | |
| LOG-02a-001 | An API error must not be misreported as "prompt is too long" and trigger a needless compaction | 2.1.306 (L383) | CHECK | harness/orchestrator.py:680-734 (overflow path; how the error is classified not verified) | CHECK | Test: a 500 from vLLM must not start compaction |
| LOG-02a-002 | Stopping a turn while compaction runs leaves a usable conversation (no "prompt is too long" afterwards) | 2.1.302 (L572); 2.1.304 (L506) | CHECK | harness/context.py:367-374 (messages replaced only at the end) | NO | Likely SAME; cancel mid-compaction not tested |
| LOG-02a-003 | Approvals given earlier in a turn survive a compaction in that turn | 2.1.309 (L285) | SAME | harness/approvals.py:58-62 (gate state outside the context) | NO | |
| LOG-02a-004 | Switching to a smaller-window model first summarises with the previous model | 2.1.301 (L638, L658) | N/A | - | NO | One local model |
| **Interrupts** | | | | | | |
| LOG-02a-010 | An interrupt takes effect at once even while a tool has not answered (MCP read, skill download, Read on a pipe, context check) | 2.1.311 (L120); 2.1.304 (L500, L511); 2.1.295 (L1171) | PARTIAL | harness/tools/shell.py:151, 164 (command runs in asyncio.to_thread: cancel returns, but the foreground process keeps running until its timeout) | CHECK | Kill the foreground process group on cancel; test stop during a 120 s command |
| **Sessions and transcripts** | | | | | | |
| LOG-02a-020 | Transcript integrity: every reply saved, in order; taken-back messages dropped; a crash-cut last line does not lose the next entry; a compaction's summary and kept messages survive resume; last messages kept on quit | 2.1.312 (L48); 2.1.311 (L125); 2.1.300 (L740, L755, L758); 2.1.291 (L1439) | CHECK | harness/orchestrator.py:173-188, 238-240 (save_state / load_state, per round 1) | CHECK | Crash and resume-after-compaction cases not tested |
| LOG-02a-021 | Nothing runs twice after a restart: an approved call, a finished turn, a finished skill subagent, an answered message; an undelivered command is not saved and run later by itself | 2.1.311 (L152); 2.1.300 (L767); 2.1.299 (L916, L955, L970-971); 2.1.296 (L1054); 2.1.290 (L1565, L1575) | SAME | harness/orchestrator.py:255-258 (no auto-resume; the user sends a follow-up) | NO | |
| LOG-02a-022 | The prompt sent after a rewind is kept and the removed turns do not come back on resume | 2.1.295 (L1228) | CHECK | harness/orchestrator.py:190-211 (rewind cut) + save_state | CHECK | |
| **System prompt, notes and wording** | | | | | | |
| LOG-02a-030 | The environment block names the shell commands really run in | 2.1.311 (L131) | SAME | harness/prompts.py:40; harness/tools/shell.py:38-41 | NO | |
| LOG-02a-031 | A note meant for the model never shows as typed by the user, and a message meant for the model is not shown to the user | 2.1.300 (L745); 2.1.290 (L1611) | SAME | harness/llm.py:60-65 (notes tagged [Harness note]); harness/prompts.py:44-45 | NO | UI display side not checked |
| LOG-02a-032 | Files are named by their full absolute path, not a bare name or relative path | 2.1.300 (L749) | PARTIAL | harness/prompts.py:88-89 ("Files: name1, name2", names only) | CHECK | Only matters if the UI cannot resolve bare names under /work |
| LOG-02a-033 | Advice names only what exists here: no options missing from this surface, no terminal commands for a session without one, no removed tool (SendMessage), a subagent's own tool list not reported as a session-wide disable | 2.1.302 (L580); 2.1.296 (L1061); 2.1.295 (L1139); 2.1.293 (L1292-1293) | PARTIAL | harness/subagents.py:89-91 (PARTIAL result always suggests run_subagent(resume=...)) | CHECK | Check the hint is dropped when the effort level allows 0 subagents (config.py:120-125) |
| LOG-02a-034 | Check the live docs before saying a feature is unsupported | 2.1.309 (L243) | PARTIAL | harness/prompts.py:62-68 (grounding covers the user's documents only) | NO | Web is per-message (owner) |
| LOG-02a-035 | The note for an attached PDF is worded so the model reads it before answering | 2.1.300 (L722) | SAME | harness/prompts.py:63-64 | NO | |
| LOG-02a-036 | Lists announced to the model (agents, servers) have a fixed order | 2.1.293 (L1269) | SAME | harness/skills.py:73 (sorted) | NO | Keeps the prefix cache stable |
| LOG-02a-037 | Do not write role names or placeholders as @mentions in PRs, issues and comments | 2.1.309 (L288) | N/A | - | NO | No GitHub posting tool |
| LOG-02a-038 | /code-review: effort level first, max only when asked; text mentioning an image path stays text | 2.1.311 (L88, L147) | N/A | - | NO | Skill content / UI input |
| **Messages, attachments, queue** | | | | | | |
| LOG-02a-040 | The agent is told when an attachment could not be saved (disk full) or was left out (past the first 20) | 2.1.311 (L136) | CHECK | harness/workspace.py:105-141 (files_note; failure path not read) | CHECK | |
| LOG-02a-041 | Attached files arrive as paths to read with the file tools; a large text file (>256 KB) is not dropped: size given, read in portions | 2.1.299 (L793); 2.1.292 (L1386) | SAME | harness/prompts.py:38-39 (/work/docs/<id>/ with pages/NNN.md); harness/workspace.py:105-141 | NO | |
| LOG-02a-042 | A message sent while the agent works keeps its document blocks; queued prompts merged into one turn are separated by a line break | 2.1.299 (L890, L936) | PARTIAL | harness/llm.py:72-86 (merge with a blank line: SAME); harness/queue.py (attachments of queued messages not checked) | CHECK | |
| LOG-02a-043 | Before posting to a channel the user did not name, check its posting rules; read a newer message in the thread before replying | 2.1.311 (L111); 2.1.309 (L308) | N/A | harness/approvals.py:29, 37 (send always asks) | NO | No messaging tool |
| **Tools in general** | | | | | | |
| LOG-02a-050 | After a dropped connection only read-only or idempotent tool calls are retried | 2.1.307 (L355); 2.1.299 (L947) | SAME | harness/llm.py:192-218 (only the model request retries; tools never) | NO | |
| LOG-02a-051 | Errors say what happened and what works: a 403 shows its reason and is not "retry", a refused input names the working route, a missing program is named | 2.1.307 (L345); 2.1.299 (L888); 2.1.295 (L1142); 2.1.290 (L1626) | PARTIAL | harness/tools/web.py:369-370 (status only, no reason); bash "command not found" via sandbox (SAME) | NO | |
| LOG-02a-052 | Tool descriptions never promise a notification that is not delivered; background results name their output file | 2.1.295 (L1202) | SAME | harness/tools/shell.py:43-45, 145, 155-158 | NO | |
| LOG-02a-053 | A call queued behind a subagent does not start before it finishes | 2.1.295 (L1159) | SAME | harness/subagents.py:73-76 (awaited); harness/orchestrator.py:547-642 (in order) | NO | |
| LOG-02a-054 | Success is reported only when it happened: a write that did not arrive or a setting not saved says so | 2.1.300 (L763); 2.1.299 (L883) | SAME | harness/tools/base.py:87-88 (exceptions become errors) | NO | |
| LOG-02a-055 | Tool-specific limits: Advisor tool off until a model is picked; tool names max 128 chars; browser_batch 90 s; MCP allow rules exact; ws MCP 16 MiB; MCP redirects not followed; Monitor follows permission rules | 2.1.300 (L693); 2.1.299 (L816-817, L822-823); 2.1.295 (L1126); 2.1.292 (L1378); 2.1.290 (L1504, L1587) | N/A | - | NO | No MCP, Advisor, Monitor or browser-extension tools |
| **Bash and background work** | | | | | | |
| LOG-02a-060 | A command that hits its timeout returns the output so far and says it is still running in the background | 2.1.311 (L104) | PARTIAL | harness/tools/shell.py:155-158 (says moved to background and names the file; no output shown) | ADOPT | Append the tail of jobN.out to the message |
| LOG-02a-061 | Long foreground sleeps are blocked (use background + notification) | 2.1.310 (L182) | DIFFERENT | harness/tools/shell.py:150, 163 (a `sleep` runs up to 600 s, then stops) | CHECK | Check trajectories for long sleeps before blocking |
| LOG-02a-062 | Stop notices are truthful: a stop by an app is not called a user stop, the agent is told when the user stops a tool, resume notices give only possible causes | 2.1.307 (L366); 2.1.295 (L1180, L1181) | SAME | harness/fixes.py:316, 320-326 | NO | Jobs stop only by kill or run end |
| LOG-02a-063 | A stopped background command's output file ends with a `[killed]` line | 2.1.301 (L677) | PARTIAL | harness/fixes.py:316 (poll says "(killed)"; the file has no marker) | NO | |
| LOG-02a-064 | Background agents: no new main turn per wake while waiting on their own shells; notices say "waiting on own work", "message too late", "usage limit"; the report arrives once | 2.1.311 (L129); 2.1.299 (L854, L966) | N/A | harness/subagents.py:73-76 (synchronous) | NO | |
| LOG-02a-065 | Git commands the harness runs for itself give English errors | 2.1.309 (L239) | CHECK | harness/sandbox.py:179 (LANG=C.UTF-8 in the sandbox); harness/workspace.py git env not read | NO | |
| LOG-02a-066 | Output previews are never cut through a multi-byte character | 2.1.309 (L265) | SAME | harness/tools/shell.py:83-94 (bytes decoded with errors="replace") | NO | |
| **Read and Edit** | | | | | | |
| LOG-02a-070 | Read decodes UTF-16LE with BOM; Write keeps BOMs and refuses to silently convert Windows-1252 / Shift-JIS / GBK / UTF-16BE files to UTF-8; Edit refuses non-UTF-8 files | 2.1.299 (L969); 2.1.296 (L1056) | PARTIAL | harness/tools/fs.py:233 (utf-8 with replace: UTF-16 garbles); fs.py:338-341 (edit refuses non-UTF-8: SAME); fs.py:294-298 (write refuses U+FFFD only) | ADOPT | Excel "Unicode text" exports are UTF-16LE with BOM; detect BOM on read |
| LOG-02a-071 | Read tracking notices content changes even when mtime did not move | 2.1.295 (L1221) | SAME | harness/tools/fs.py:72-78, 344-345 (sha1) | NO | |
| **Web fetch** | | | | | | |
| LOG-02a-080 | A stalled response fails after 300 s | 2.1.311 (L137) | SAME | harness/tools/web.py:357-361 | NO | |
| LOG-02a-081 | A host that does not resolve is explained (possibly outside the allowed network) | 2.1.312 (L39) | PARTIAL | harness/tools/web.py:97 ("cannot resolve") | NO | Web off is already explained (web.py:45) |
| LOG-02a-082 | A 4xx or robots.txt refusal is a normal result, not a tool error | 2.1.307 (L367) | DIFFERENT | harness/tools/web.py:369-370 ([error], no body) | CHECK | |
| LOG-02a-083 | A page that failed moments ago is reported as failed instead of fetched again | 2.1.300 (L720) | MISSING | harness/tools/web.py:351, 377 (only successes cached) | NO | |
| **Images** | | | | | | |
| LOG-02a-090 | One refused oversized image must not make later turns drop new images; images added mid-turn are resized like the rest | 2.1.299 (L909, L911) | CHECK | harness/tools/docs.py:32, 144-171 (all images fitted) | CHECK | Refusal handling in context.py not read |
| LOG-02a-091 | Resized images come with a coordinate hint | 2.1.299 (L912) | DIFFERENT | harness/tools/docs.py:144-147 (regions are fractions of the page) | NO | |
| **Hooks** (no hook users today) | | | | | | |
| LOG-02a-100 | `onFailure: "block"`: a hook that cannot start, times out or exits oddly blocks the action | 2.1.295 (L1094) | PARTIAL | harness/hooks.py:398-402, 440-441 (logged, run continues) | NO | |
| LOG-02a-101 | A hook that denies after the tool ran: the model is told the tool ran and its result was withheld | 2.1.295 (L1120); 2.1.290 (L1468) | DIFFERENT | harness/orchestrator.py:336-348 (result kept, reason added) | NO | |
| LOG-02a-102 | A deny reason is kept when another hook on the same call times out | 2.1.304 (L513) | SAME | harness/hooks.py:415-441 | NO | |
| LOG-02a-103 | Hooks see the repaired arguments the tool will run with | 2.1.292 (L1420) | PARTIAL | harness/orchestrator.py:325 (raw tc.arguments; base.py:75-80 drops stray keys later) | NO | |
| LOG-02a-104 | A hook allow never skips a user dialog (question, plan approval) or lets plan mode write; multi-line JSON output is parsed | 2.1.299 (L965); 2.1.295 (L1211); 2.1.292 (L1414) | SAME | harness/hooks.py:418-438 (hooks can only block; json.loads of the whole stdout) | NO | |
| LOG-02a-105 | Limits: hook return values nest max 28,000 levels; 1,024 hooks / 16,384 matcher chars per skill source; PostToolUse `updatedMCPToolOutput` | 2.1.299 (L814); 2.1.304 (L463); 2.1.296 (L1032) | N/A | - | NO | |
| **Permissions and safety** | | | | | | |
| LOG-02a-110 | Where nobody can answer, a dangerous rm is denied at once with a rewrite hint, so the run continues | 2.1.309 (L232) | PARTIAL | harness/approvals.py:96-98 (deny_all denies; no hint) | NO | |
| LOG-02a-111 | Repository settings cannot widen powers (turn on browser tools, set attachment switches) | 2.1.290 (L1466, L1483) | SAME | harness/config.py (settings from harness files, never from /work) | NO | |
| LOG-02a-112 | An approval answer is bound to its own prompt; a repeated reply id is ignored | 2.1.290 (L1571) | SAME | harness/approvals.py:99-111, 138-143 | NO | |
| LOG-02a-113 | Secrets: redacted in shared transcripts and debug logs; a credential is not copied into a displayed description; advice never says `git add .`; files scanned for keys before sharing; public/private asked before creating a repo | 2.1.296 (L1040); 2.1.299 (L834, L848, L868); 2.1.300 (L721) | MISSING | harness/gates.py:26 (credential pattern exists, used only by api.py:373 scan endpoint); trajectory logs not redacted (not verified) | CHECK | Bank statements carry account numbers; check what goes to trajectory files |
| LOG-02a-114 | Least privilege: web tools off unless the task needs them | 2.1.290 (L1486) | DIFFERENT | config.ui.yaml:18-21 (full network in the UI) | OWNER | Owner Web toggle |
| LOG-02a-115 | Resources are archived or deleted only when the user asks | 2.1.300 (L709) | SAME | harness/prompts.py:75-80 | NO | |
| LOG-02a-116 | `-p` / SDK with no mode start in `default` mode on third-party providers | 2.1.302 (L550) | N/A | harness/approvals.py:59-60 | NO | |
| **Sandbox** | | | | | | |
| LOG-02a-120 | Shell startup files run inside the sandbox, never outside it | 2.1.309 (L250) | SAME | harness/sandbox.py:118-120 (--clearenv, all of bash inside bwrap) | NO | |
| LOG-02a-121 | Path rules apply at the real location through symlinks, and a link swapped mid-read cannot reach a file outside what was approved | 2.1.309 (L251, L260); 2.1.299 (L949-951); 2.1.292 (L1372); 2.1.290 (L1526, L1547, L1551, L1556); 2.1.289 (L1668) | SAME | harness/sandbox.py:260-272 (host_path resolves and checks the prefix) | NO | See Doubts: prefix check without a separator; swap after the check not covered |
| LOG-02a-122 | Sandbox write limits stay in force for background commands that outlive the session | 2.1.309 (L289) | SAME | harness/tools/shell.py:12-13; harness/orchestrator.py:249-250 | NO | |
| LOG-02a-123 | Nested user namespaces are off by default (`sandbox.allowNestedUserNamespaces`), since they get around file protections | 2.1.305 (L391) | PARTIAL | harness/sandbox.py:118 (`--unshare-user`, no `--disable-userns`) | CHECK | Add `--disable-userns` (bwrap >= 0.8) after a test |
| LOG-02a-124 | Sandboxed commands cannot write code the harness later runs outside the sandbox | 2.1.299 (L870) | CHECK | harness/prompts.py:40-42 (check_page opens /work pages in Chromium outside the sandbox) | CHECK | Check what that Chromium may reach |
| LOG-02a-125 | The harness's own staged files are unreadable from the sandbox | 2.1.292 (L1370) | SAME | harness/sandbox.py:118-130 (only /work and ro_binds) | NO | |
| **Skills** | | | | | | |
| LOG-02a-130 | One broken skill or command must not stop the others loading; a transient read error must not remove skills | 2.1.312 (L49); 2.1.309 (L283) | MISSING | harness/skills.py:72-80 (read_text / parse not guarded: one bad SKILL.md raises in reload()) | ADOPT | try/except per skill, log and skip |
| LOG-02a-131 | Names with hidden, direction-changing or blank-like characters, `<` or `>` are not offered; names over 256 characters ignored | 2.1.299 (L818); 2.1.292 (L1347) | MISSING | harness/skills.py:78 | NO | Skills are owner-written |
| LOG-02a-132 | A forked skill invoked by a subagent returns to that subagent | 2.1.295 (L1178) | SAME | harness/tools/skill.py:27-50 (loads into the caller's context) | NO | |
| LOG-02a-133 | Argument names capped at 64 x 64 chars; `!` shell lines with raw control characters refused | 2.1.301 (L651); 2.1.290 (L1470) | N/A | - | NO | No skill arguments or `!` lines |
| **Subagents** | | | | | | |
| LOG-02a-140 | A note that the task text carries no user authority must not make an agent skip its assigned step | 2.1.301 (L649) | CHECK | harness/subagents.py:62-66 | CHECK | Check whether any such note is given to subagents |
| LOG-02a-141 | The parent names the model a subagent actually used after a fallback | 2.1.305 (L421) | N/A | - | NO | One model |
| **Artifacts** (claude.ai / Cowork; the harness writes HTML pages) | | | | | | |
| LOG-02a-150 | Pages pin libraries to exact versions at least two weeks old | 2.1.293 (L1281) | MISSING | harness/prompts.py (no rule); skills/ (no CDN guidance) | CHECK | Pages should also work offline |
| LOG-02a-151 | Explainers and visual/interactive work become pages, documents are for writing people keep editing; small change + republish in one call; merge onto a newer version; under an Edit hook edit then republish; multi-view links route on `#name` | 2.1.311 (L103, L106); 2.1.304 (L474); 2.1.302 (L581); 2.1.301 (L650, L723) | N/A | - | NO | No publish tool |
| LOG-02a-152 | Unattended runs publish private artifacts without asking (access-requesting ones still ask); watch up to 25, list up to 200 | 2.1.292 (L1346, L1360); 2.1.299 (L853) | N/A | - | NO | |
| **Scheduled tasks, workflows, teams** | | | | | | |
| LOG-02a-160 | Routines and loops: a run with nothing to report need not post; a run failed partway is not re-run from the start; wakeups max 1 h and not just after cache expiry; next run time reported exactly; no DST double fire; survive compaction, hand-off, rewind; Claude told when a wakeup was missed | 2.1.311 (L113); 2.1.304 (L516); 2.1.302 (L602); 2.1.299 (L878, L917, L945); 2.1.295 (L1182, L1223); 2.1.290 (L1522-1523, L1627) | N/A | - | NO | No scheduler |
| LOG-02a-161 | Workflows resume from their journal (no re-run of finished agents) and through the Workflow tool's approval; one model for all workflow agents | 2.1.305 (L424); 2.1.300 (L710); 2.1.296 (L1001) | N/A | - | NO | |
| LOG-02a-162 | Teammates inherit the leader's tool deny / `--tools` rules; the team task list survives resume | 2.1.309 (L270); 2.1.311 (L146) | N/A | harness/subagents.py:65 (subagents share the gate) | NO | |
| **Evals** | | | | | | |
| LOG-02a-170 | A run that ends on an API error scores 0 without grading and fails the suite | 2.1.299 (L938) | DIFFERENT | bench/harbor_runner.py:126-134 (a run ending on an LLM error is still graded); 181-182 (only exceptions score 0) | CHECK | At least flag infra errors so they are not read as model failures |
| **Model and API** | | | | | | |
| LOG-02a-180 | A server that rejects mid-conversation system messages gets them resent another way | 2.1.310 (L203) | SAME | harness/llm.py:50-65 | NO | |
| LOG-02a-181 | Automatic model switch after a flagged message; json output escapes control characters | 2.1.312 (L27); 2.1.311 (L85) | N/A | - | NO | |

### Round-1 rules confirmed in this range (status and verdict reused from 12-changelog-whatsnew.md)
| Round-1 ID | Lines here that state it |
|---|---|
| LOG-01-002 | L357 |
| LOG-01-003 | L105 |
| LOG-01-004 | L121, L205 |
| LOG-01-006 | L422 |
| LOG-01-007 | L462, L850 |
| LOG-01-008 | L1400 |
| LOG-01-009 | L1287 |
| LOG-01-011 | L124 |
| LOG-01-016 | L544, L794-795 |
| LOG-01-017 | L31, L89, L150, L520, L1000 |
| LOG-01-021 | L151 |
| LOG-01-024 | L1154 |
| LOG-01-028 | L968 |
| LOG-01-029 | L261 |
| LOG-01-041 | L649 (refined by LOG-02a-140) |
| LOG-01-045 / LOG-01-048 | L343, L551-552 |
| LOG-01-051 | L1115 |
| LOG-01-053 | L507, L967, L1193, L1361 |
| LOG-01-054 | L1380 |
| LOG-01-055 | L491, L863 (spawning cannot extend a capped run) |
| LOG-01-056 | L126 |
| LOG-01-058 | L563 |
| LOG-01-059 | L364 |
| LOG-01-060 / LOG-01-245 | L128, L509 |
| LOG-01-062 | L30, L555 |
| LOG-01-100 | L130 |
| LOG-01-101 | L1155 |
| LOG-01-104 | L241, L419 |
| LOG-01-106 | L705 (force-kill 1.5 s after the stop request; harness waits 3 s, fixes.py:337-342) |
| LOG-01-108 | L489, L873, L1074, L1374 |
| LOG-01-109 | L254-255, L290, L1055, L1071, L1177, L1467, L1472, L1555, L1579, L1581, L1607 |
| LOG-01-110 | L1677-1678 |
| LOG-01-111 | L233 |
| LOG-01-117 | L1170, L1614 |
| LOG-01-118 | L163, L230, L272 |
| LOG-01-120 | L759 |
| LOG-01-124 | L579 |
| LOG-01-130 | L648, L1384 |
| LOG-01-131 | L1140 |
| LOG-01-140 / LOG-01-501 | L244, L657, L1038 |
| LOG-01-200 | L1004 |
| LOG-01-201 | L662, L1500 |
| LOG-01-202 | L574 |
| LOG-01-203 | L1212, L1385 |
| LOG-01-204 | L1194, L1312 |
| LOG-01-205 | L46 |
| LOG-01-206 | L1357 |
| LOG-01-211 | L514 |
| LOG-01-212 | L1516 |
| LOG-01-226 | L1280, L1497 |
| LOG-01-230 | L1519 |
| LOG-01-237 | L332, L1482 (budget now refills 100/hour, `CLAUDE_CODE_WEB_SEARCH_REFILLS_PER_HOUR`) |
| LOG-01-240 | L1521 |
| LOG-01-301 | L208, L281, L746, L815, L977, L1043, L1172 |
| LOG-01-302 | L714, L1619 |
| LOG-01-303 | L965, L1666 |
| LOG-01-305 | L1473 |
| LOG-01-306 | L1039, L1356 |
| LOG-01-307 | L1617 |
| LOG-01-308 | L1031 |
| LOG-01-310 | L729, L831-832 |
| LOG-01-314 | L1203 |
| LOG-01-316 | L1251-1252 |
| LOG-01-320 | L727, L1266 |
| LOG-01-323 | L252, L256, L865, L1628 |
| LOG-01-324 | L423 |
| LOG-01-329 | L135 |
| LOG-01-401 | L849, L1594 |
| LOG-01-404 | L1294 |
| LOG-01-405 | L464, L1205, L1376 |
| LOG-01-407 | L510, L665 |
| LOG-01-408 | L47, L276-277 |
| LOG-01-412 | L1312, L1604 |
| LOG-01-420 | L554, L576 |
| LOG-01-422 | L26 |
| LOG-01-423 | L711 |
| LOG-01-431 | L1517 |
| LOG-01-432 | L1518 |
| LOG-01-433 | L1333 |
| LOG-01-434 | L82-83 |
| LOG-01-436 | L820 |
| LOG-01-440 | L165, L1002, L1334, L1493 |
| LOG-01-441 | L153, L896 |
| LOG-01-500 | L342 |
| LOG-01-503 | L754, L826, L1012, L1114 |
| LOG-01-504 | L756, L764 |
| LOG-01-603 | L1174 |
| LOG-01-604 | L891, L1362 |
| LOG-01-605 | L1143 |

## Top gaps (ADOPT with MISSING / PARTIAL first, then the main CHECK items)
1. LOG-02a-070: Read garbles UTF-16LE files with a BOM (Excel "Unicode text" exports), and Write can silently convert a legacy-encoded file to UTF-8. ADOPT: detect the BOM on read.
2. LOG-02a-130: one unreadable or badly encoded SKILL.md stops every skill loading. ADOPT: guard each skill in reload().
3. LOG-02a-060: a command moved to the background at its timeout gives no output so far. ADOPT: add the tail of the job file.
4. LOG-02a-010 (CHECK): stop/interrupt does not stop a running foreground command, which keeps going until its timeout.
5. LOG-02a-113 (CHECK): no secret redaction in logs and trajectories, even though bank statements are a main use.
6. LOG-02a-123 (CHECK): bwrap allows nested user namespaces; Claude Code turns them off by default.
7. LOG-02a-124 (CHECK): check_page runs /work pages in Chromium outside the sandbox.
8. LOG-02a-170 (CHECK): bench runs that end on an LLM/infra error are graded like normal runs.
9. LOG-02a-020 / 022 (CHECK): transcript integrity after a crash, after compaction and after a rewind is untested.
10. LOG-02a-033 (CHECK): the PARTIAL-result hint suggests run_subagent even where subagents may not be allowed.
11. LOG-02a-061 / 082 / 150 (CHECK): long sleeps allowed; 4xx web pages as errors; no library-pinning rule for HTML pages.

## Linked sources not assigned
- None new. The page links only to the GitHub CHANGELOG.md source and llms.txt (both listed by round 1).

## Doubts
- Lines 1690-3174 (2.1.288 to 2.1.274) were not re-read on the owner's order; for them only round 1's keyword-filtered rows exist.
- Skip counts per category are by eye per version, not scripted. The bullet totals are from a script.
- harness/sandbox.py:260-272 checks the resolved path with `startswith(root)` and no path separator, so a sibling folder such as `<root>2` would pass. Only the /spill branch was read in full. The check also does not cover a link swapped between the check and the open.
- Not verified in code: classification of overflow errors (LOG-02a-001), cancel during compaction (002), attachment failure notes (040), attachments of queued messages (042), image refusal handling (090), git env in workspace.py (065), and what is written to trajectory logs (113).
