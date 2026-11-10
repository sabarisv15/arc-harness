# Agent SDK (code.claude.com/docs/en/agent-sdk)
Agent coverage: 32 sources assigned, 32 read in full, 0 lossy, 0 failed.

## Checkpoint
- Status: complete. All 32 sources (01-32) are catalogued below in source order; nothing is in progress or not started.
- Work method: the lead read sources 01-08; five workers read 09-14 + 24 + 27, 15-21, 22-23 + 25-26 + 28-29, 30, and 31-32. Every raw file came from curl (raw markdown), saved under scratchpad inv/raw/SDK/.

## Totals
- Rules: 1744. Per source: 01 9, 02 16, 03 13, 04 18, 05 28, 06 2, 07 88, 08 37, 09 35, 10 36, 11 17, 12 43, 13 18, 14 24, 15 62, 16 70, 17 32, 18 91, 19 82, 20 70, 21 37, 22 62, 23 71, 24 28, 25 41, 26 26, 27 18, 28 54, 29 48, 30 326, 31 19, 32 223.
- Harness status: SAME 530, N/A 527, PARTIAL 394, MISSING 185, DIFFERENT 108 (rows marked e.g. "SAME (equivalent)" are counted as SAME).
- Verdict: NO 1437, CHECK 191, ADOPT 91, OWNER 25.
- Source numbers: 01 overview, 02 quickstart, 03 migration-guide, 04 troubleshooting, 05 configuration, 06 examples, 07 agent-loop, 08 claude-code-features, 09 sessions, 10 session-storage, 11 streaming-vs-single-mode, 12 user-input, 13 streaming-output, 14 structured-outputs, 15 custom-tools, 16 mcp, 17 tool-search, 18 subagents, 19 modifying-system-prompts, 20 skills, 21 plugins, 22 permissions, 23 hooks, 24 file-checkpointing, 25 cost-tracking, 26 observability, 27 todo-tracking, 28 hosting, 29 secure-deployment, 30 typescript, 31 typescript-v2-preview, 32 python.
- Evidence paths are relative to `D:\arcnave-harness\harness\` unless they name another folder.

## 01 Agent SDK overview
URL: https://code.claude.com/docs/en/agent-sdk/overview.md | fetched: 2026-10-29 | raw: inv/raw/SDK/overview.txt (92 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 1 |
| Compare the Agent SDK to other Claude tools | 3 |
| Capabilities | 2 |
| Get started | 1 |
| Changelog | 0 (links to GitHub changelogs only) |
| Report bugs | 0 (issue tracker links only) |
| Branding guidelines | 2 |
| License and terms | 0 (legal terms, no agent behaviour) |
| Next steps | 0 (link list) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-01-01 | An agent is an app that plans its own steps and calls tools (read files, run commands, edit); the SDK gives the same tools, loop and context management as Claude Code. | intro | SAME | orchestrator.py:7-11 (loop doc), 448-663 | NO | Harness is its own loop of the same shape. |
| SDK-01-02 | Agent SDK = embed the agent in your own process; CLI = interactive; Client SDK = you write the tool loop; Managed Agents = Anthropic hosts the loop and sandbox. | Compare | N/A | - | NO | Product positioning; harness corresponds to the "Agent SDK in your own process" row (api.py serves it). |
| SDK-01-03 | Other languages drive the same loop by running the CLI as a subprocess with `-p` and `--output-format json`. | Compare | PARTIAL | api.py:81-166 (OpenAI-compatible HTTP), eval/tb runners call the Orchestrator | NO | Harness exposes HTTP instead of a CLI JSON mode; equivalent purpose. |
| SDK-01-04 | Managed Agents can run sessions in a self-hosted sandbox on your infrastructure. | Compare | N/A | - | NO | Cloud product. |
| SDK-01-05 | Capabilities available: built-in tools, hooks, subagents, MCP, permissions, sessions (resume/fork), skills/commands/memory from `.claude/` and `~/.claude/`, plugins by local path. | Capabilities | PARTIAL | tools/*.py; hooks.py:347; subagents.py; approvals.py; orchestrator.py:159-211 (state, rewind); skills.py; memory.py | CHECK | No MCP, no fork, no plugins, no project `.claude/` loading; see SDK-08 and part3/part6 rows. |
| SDK-01-06 | Skills, commands and memory load automatically from the project's `.claude/` and from `~/.claude/` like Claude Code. | Capabilities | PARTIAL | config.py:133 (one skills_dir), memory.py (per-user memory) | CHECK | No per-project dir and no user-level commands. |
| SDK-01-07 | Third-party products may not offer claude.ai login or its rate limits unless approved; use API-key auth. | Get started | N/A | - | NO | Anthropic account policy; harness uses a local vLLM key (config.py:29). |
| SDK-01-08 | Branding: "Claude Agent" / "Claude" / "X Powered by Claude" allowed; "Claude Code" naming or look-alike art not permitted; keep your own branding. | Branding | SAME | prompts.py:32-35 (identity "Arcnave") | NO | Harness has its own name and runs Qwen. |
| SDK-01-09 | The product should not appear to be Claude Code or any Anthropic product. | Branding | SAME | prompts.py:33 | NO | |

## 02 Quickstart
URL: https://code.claude.com/docs/en/agent-sdk/quickstart.md | fetched: 2026-10-29 | raw: inv/raw/SDK/quickstart.txt (356 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 0 (task outline) |
| Prerequisites | 1 |
| Setup | 5 |
| Create a buggy file | 0 (sample code only) |
| Build an agent that finds and fixes bugs | 4 |
| Run your agent | 2 |
| Try other prompts | 0 (prompt examples) |
| Customize your agent | 2 |
| Key concepts | 2 |
| Next steps | 0 (link list) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-02-01 | Requires Node.js 18.14+ or Python 3.10+ and an Anthropic account. | Prerequisites | N/A | - | NO | Install requirements. |
| SDK-02-02 | The SDK can run from any folder and by default reaches files in that directory and its subdirectories. | Setup | SAME | sandbox.py (bwrap binds the workspace as /work); orchestrator.py:108 | NO | |
| SDK-02-03 | Some installs lack the bundled binary (Python sdist e.g. ARM64 Windows; npm `--omit=optional`); then install Claude Code natively or set `pathToClaudeCodeExecutable`. | Setup | N/A | - | NO | Packaging. |
| SDK-02-04 | The API key is read from the process environment (`ANTHROPIC_API_KEY`); `.env` files are not loaded automatically. | Setup | SAME | config.py:290-312 (ARCNAVE_* env only, no .env loader) | NO | |
| SDK-02-05 | Third-party providers: `CLAUDE_CODE_USE_BEDROCK=1`, `CLAUDE_CODE_USE_ANTHROPIC_AWS=1` + `ANTHROPIC_AWS_WORKSPACE_ID`, `CLAUDE_CODE_USE_VERTEX=1`, `CLAUDE_CODE_USE_FOUNDRY=1`. | Setup | N/A | - | NO | Cloud providers; harness points at one vLLM base_url (config.py:27). |
| SDK-02-06 | No claude.ai login or rate limits in third-party products without approval. | Setup | N/A | - | NO | Account policy. |
| SDK-02-07 | `query` returns an async iterator of messages; `prompt` is the task; `options` configure tools and permissions. | Build an agent | SAME | orchestrator.py:214 (`run(task)`), events.py (bus stream) | NO | |
| SDK-02-08 | The SDK handles orchestration, tool execution, context management and retries; the loop ends when Claude finishes or hits an error. | Build an agent | SAME | orchestrator.py:448-663; llm.py:184-190 (retries) | NO | Retries 2 vs Claude 10 (part6 SDK-32-90). |
| SDK-02-09 | Filter the stream for human-readable output; raw messages (init, internal state) are for debugging. | Build an agent | SAME | api.py:136-150 (only selected events forwarded); trajectory.py (full record) | NO | |
| SDK-02-10 | Background jobs / CI can collect messages at once instead of streaming. | Build an agent | SAME | api.py:162-166 (non-stream path) | NO | |
| SDK-02-11 | A successful run prints reasoning and each tool call, ending with `Done: success`. | Run your agent | PARTIAL | api.py:140-152 | NO | No success/subtype marker (SDK-07-18). |
| SDK-02-12 | Auth errors (`Not logged in`, `Invalid API key`) mean the key is not in the running shell's environment. | Run your agent | N/A | - | NO | Claude auth; harness key is fixed "EMPTY" (config.py:29). |
| SDK-02-13 | Capabilities are added by extending `allowedTools` (e.g. WebSearch, Bash) and a custom `system_prompt`. | Customize your agent | PARTIAL | orchestrator.py:99-100 (`tool_allowlist`, `system_prompt`) | NO | WebSearch dropped by owner. |
| SDK-02-14 | Each snippet sets fields on one options object. | Customize your agent | SAME | config.py:244-264 | NO | |
| SDK-02-15 | Tool sets map to capability levels: Read/Glob/Grep = read-only; + Edit = modify; + Bash = full automation. | Key concepts | SAME | subagents.py:35-49 (per-kind tool lists incl. a read-only checker) | NO | |
| SDK-02-16 | Permission mode is evaluated with allow/deny rules in a fixed order. | Key concepts | PARTIAL | orchestrator.py:566-592 | NO | See SDK-22-02 in part4. |

## 03 Migrate to Claude Agent SDK
URL: https://code.claude.com/docs/en/agent-sdk/migration-guide.md | fetched: 2026-10-29 | raw: inv/raw/SDK/migration-guide.txt (197 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Overview | 1 |
| What's Changed | 1 |
| Migration Steps | 0 (container heading) |
| Migrate a TypeScript or JavaScript project | 1 |
| Migrate a Python project | 1 |
| Breaking changes | 1 |
| Python: ClaudeCodeOptions renamed to ClaudeAgentOptions | 1 |
| System prompt no longer default | 3 |
| Settings sources default | 4 |
| Next Steps | 0 (link list) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-03-01 | Claude Code SDK was renamed Claude Agent SDK to reflect use beyond coding. | Overview | N/A | - | NO | Naming. |
| SDK-03-02 | Packages: `@anthropic-ai/claude-code` -> `@anthropic-ai/claude-agent-sdk`; `claude-code-sdk` -> `claude-agent-sdk`. | What's Changed | N/A | - | NO | Package names. |
| SDK-03-03 | TS migration: uninstall old, install new, change imports, bump range e.g. `^0.0.42` -> `^0.3.0`. | Migrate TS | N/A | - | NO | |
| SDK-03-04 | Python migration: `pip uninstall -y claude-code-sdk` (a "Skipping" warning is expected), install `claude-agent-sdk`, change `claude_code_sdk` imports. | Migrate Python | N/A | - | NO | |
| SDK-03-05 | v0.1.0 breaking changes exist "to improve isolation and explicit configuration". | Breaking changes | N/A | - | NO | |
| SDK-03-06 | `ClaudeCodeOptions` renamed `ClaudeAgentOptions`. | Python rename | N/A | - | NO | |
| SDK-03-07 | The SDK no longer uses Claude Code's system prompt by default; the default is a minimal system prompt. | System prompt | DIFFERENT | orchestrator.py:116 (`system_prompt or prompts.SYSTEM`) | NO | Harness always defaults to its full SYSTEM; callers can pass their own. |
| SDK-03-08 | To get Claude Code's prompt pass `systemPrompt: {type: "preset", preset: "claude_code"}`. | System prompt | N/A | - | NO | Preset is Claude-specific; harness equivalent is prompts.SYSTEM. |
| SDK-03-09 | A plain string `systemPrompt` replaces the prompt entirely. | System prompt | SAME | orchestrator.py:100,116 | NO | `system_prompt` arg replaces SYSTEM. |
| SDK-03-10 | Omitting `settingSources` loads user, project and local settings (settings.json files, CLAUDE.md, custom commands), matching the CLI. | Settings sources | PARTIAL | config.py:336-346 (one YAML + env) | CHECK | No user/project/local layering, no CLAUDE.md; see SDK-08. |
| SDK-03-11 | Pass `settingSources: []` to run isolated from filesystem settings. | Settings sources | SAME | config.py:338 (no ARCNAVE_CONFIG = defaults only) | NO | |
| SDK-03-12 | Isolation matters for CI/CD, deployed apps, tests and multi-tenant systems so local customisations do not leak in. | Settings sources | PARTIAL | api.py:96-101 (per-user Workspace and Memory) | CHECK | Per-user memory isolated, but one process-wide config and skills dir for all users. |
| SDK-03-13 | Python SDK <= 0.1.59 treated `[]` as omitted; some inputs are read even with `[]`. | Settings sources | N/A | - | NO | SDK version detail. |

## 04 Troubleshoot the Agent SDK
URL: https://code.claude.com/docs/en/agent-sdk/troubleshooting.md | fetched: 2026-10-29 | raw: inv/raw/SDK/troubleshooting.txt (152 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| (intro + symptom routing table) | 2 |
| CLI startup | 0 (container heading) |
| CLINotFoundError: Claude Code not found | 2 |
| CLIConnectionError: Refusing to execute batch script | 2 |
| CLIConnectionError: Failed to start Claude Code | 2 |
| CLIConnectionError: Not connected | 1 |
| CLI process exit | 1 |
| ProcessError: Command failed with exit code | 2 |
| Claude Code process exited with code N | 1 |
| Claude Code returned an error result | 1 |
| Structured outputs | 0 (container heading) |
| structured_output is None but the result says success | 3 |
| Report a new issue | 1 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-04-01 | Troubleshooting entries are keyed to the exact error text, each with cause and fix. | intro | PARTIAL | sandbox.py (SandboxUnavailable message), api.py:107-108 (503 with reason) | NO | Doc practice; harness error strings name the cause in places. |
| SDK-04-02 | Feature symptoms (skills, MCP, plugins, subagents, checkpoints, hooks, deployment, auth/429) have their own troubleshooting sections. | intro | N/A | - | NO | Routing table; those pages are covered in parts 2-4. |
| SDK-04-03 | If `cli_path` is unset the SDK searches PATH and common locations; processes launched by an IDE or service manager often have a different PATH. | CLINotFoundError | PARTIAL | fixes.py PROBE_CMD / env_probe (config.py:198: PATH with sbin dirs) | NO | Harness fixes PATH inside the sandbox for the agent; service PATH for the harness itself is set by systemd/serve.sh. |
| SDK-04-04 | TS looks in the bundled platform package then `pathToClaudeCodeExecutable`; missing binary usually means skipped optional deps. | CLINotFoundError | N/A | - | NO | Packaging. |
| SDK-04-05 | Python refuses `.bat`/`.cmd` CLI paths on Windows because cmd.exe re-parses arguments and allows command injection; no reliable escaping exists. | Batch script | N/A | - | NO | Windows only; harness runs on Linux. The principle (never pass untrusted args through a re-parsing shell) applies to hooks.py:381-383, where hook commands use `shell=True` but take only config text, with event data on stdin. SAME in spirit. |
| SDK-04-06 | The SDK prefers the bundled CLI, then a native exe, before a batch shim; `cli_path` disables discovery. | Batch script | N/A | - | NO | |
| SDK-04-07 | A launch failure usually means the path is not an executable (text file, directory, no execute bit). | Failed to start | N/A | - | NO | |
| SDK-04-08 | In containers, reinstall the SDK during the image build so the bundled binary matches the image's architecture and libc. | Failed to start | PARTIAL | Dockerfile; install.sh | NO | Same advice applies to the harness image's native deps (bwrap, LibreOffice); not checked further. |
| SDK-04-09 | Calling a client method before connect / after disconnect raises "Not connected"; use `async with`. | Not connected | N/A | - | NO | SDK API. |
| SDK-04-10 | Which exit error you see depends on SDK language and whether an error result was reported before exit. | CLI process exit | N/A | - | NO | |
| SDK-04-11 | Python `ProcessError` text has fixed placeholder stderr; pass a `stderr` callback to capture real CLI stderr. | ProcessError | SAME | sandbox.py (stdout/stderr captured per command); hooks.py:385 (hook stderr kept) | NO | Harness keeps stderr for tools and hooks. |
| SDK-04-12 | A bare ProcessError = exit with no error result; `ResultError` (subclass) = error result reported; catch ResultError first. | ProcessError | PARTIAL | orchestrator.py:241-248 (error final/receipt, then raise) | NO | Harness has one path; no typed error classes. |
| SDK-04-13 | TS surfaces a nonzero exit as a plain Error with the stderr tail; signal kills say `terminated by signal <name>`. | Exited with code N | N/A | - | NO | |
| SDK-04-14 | "Claude Code returned an error result: ..." carries the CLI's own report; start debugging from that text. | Error result | SAME | orchestrator.py:243-246 (receipt "Run stopped by an error: <err>") | NO | |
| SDK-04-15 | `subtype: success` with `structured_output` None means no validated output; treat it as failure and check both. | structured_output None | N/A | - | NO | No structured output in the harness (part2 SDK-14 rows). |
| SDK-04-16 | Causes: a refusal (check `stop_reason == "refusal"`) or a schema no output can satisfy (contradictory constraints). | structured_output None | MISSING | no refusal detection (grep) | CHECK | Same as SDK-07-83. |
| SDK-04-17 | To debug a schema, simplify until outputs validate, then reintroduce constraints one at a time. | structured_output None | N/A | - | NO | |
| SDK-04-18 | Bug reports should include the full error text and SDK version. | Report a new issue | PARTIAL | trajectory.py (full trajectory per session) | NO | Harness has no version string in receipts. |

## 05 Configure your agent
URL: https://code.claude.com/docs/en/agent-sdk/configuration.md | fetched: 2026-10-29 | raw: inv/raw/SDK/configuration.txt (289 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 1 |
| Pass options to a session | 3 |
| Load settings files | 3 |
| Choose a model | 4 |
| Set environment variables | 3 |
| Set the working directory | 3 |
| Limit turns and spend | 4 |
| Change configuration mid-session | 5 |
| Configure specific features | 1 |
| Next steps | 1 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-05-01 | A session reads config from settings files, environment variables and the options object. | intro | SAME | config.py:1-8, 336-346 (YAML, env, defaults) | NO | |
| SDK-05-02 | Every option is optional; no options = SDK defaults. | Pass options | SAME | config.py:25-264 dataclass defaults | NO | |
| SDK-05-03 | `cwd` sets the working directory; `allowedTools` pre-approves; `maxTurns` caps turns; `model` picks the model. | Pass options | SAME | orchestrator.py:97-102 (workdir, tool_allowlist, model), hooks.py:108-111 (step caps) | NO | |
| SDK-05-04 | Unlisted tools stay available; the permission mode decides whether a call runs. | Pass options | DIFFERENT | orchestrator.py:281-285 (tools outside the allowlist are not offered at all) | NO | Allowlist acts as `tools` (availability), not as pre-approval. |
| SDK-05-05 | `settingSources` picks user/project/local sources (settings and CLAUDE.md files). | Load settings files | PARTIAL | config.py:338 (one file from ARCNAVE_CONFIG) | CHECK | No layered sources; see SDK-08. |
| SDK-05-06 | `settings` (path, JSON string, TS object) overrides user/project/local; only managed policy ranks higher. | Load settings files | SAME | config.py:336-346 (YAML then env overrides) | NO | Two layers: file, then ARCNAVE_* env. |
| SDK-05-07 | Pass `[]` to disable filesystem settings. | Load settings files | SAME | config.py:338 | NO | |
| SDK-05-08 | Without `model` (or settings/env) a session uses Claude Code's default model; aliases or full names accepted. | Choose a model | SAME | config.py:28 (`qwen3.8-27b`), :294 ARCNAVE_LLM_MODEL | NO | |
| SDK-05-09 | `fallbackModel` switches to a backup when the primary is overloaded/unavailable; the primary is retried at the start of each user turn. | Choose a model | MISSING | llm.py:184-212 (retries the same base_url only) | NO | One local model by design; a fallback would need a second server. Not proven useful here. |
| SDK-05-10 | Fallback accepts a comma-separated chain; in TS a fallback equal to `model` throws at startup. | Choose a model | N/A | - | NO | Depends on SDK-05-09. |
| SDK-05-11 | `temperature`, `top_p`, `max_tokens` are not options; use effort or a spend cap instead. | Choose a model | DIFFERENT | config.py:37-41 (temperature 0.6, top_p 0.95, top_k 20), 120-125 (max_tokens per effort) | NO | Qwen sampling settings are required for vLLM; deliberate. |
| SDK-05-12 | `env` sets the subprocess environment: TS replaces it, Python merges over the inherited one; unset = inherit. | Set environment variables | PARTIAL | sandbox.py (sandbox env built by the harness), config.py:290-334 | NO | Harness controls the sandbox env itself; no per-session env option. |
| SDK-05-13 | In TS, spread `process.env` to keep PATH, HOME and the API key. | Set environment variables | N/A | - | NO | |
| SDK-05-14 | Env vars also configure Claude Code itself, including API timeouts and stall detection. | Set environment variables | SAME | config.py:30 (timeout_s 600), :290-334 | NO | Stall detection is the owner's reasoning_stall (orchestrator.py:692-751). |
| SDK-05-15 | Unset `cwd` = the process's working directory; there is no `cwd` setter; start another session to change it. | Set the working directory | SAME | orchestrator.py:108 (workdir fixed at construction) | NO | |
| SDK-05-16 | `cwd` decides which project settings and hooks load, where skills are found, and which project a stored session belongs to. | Set the working directory | DIFFERENT | config.py:133 (skills_dir global), :255-258 (hooks global), :132 (trajectories global) | NO | Harness config is per process, not per workspace. |
| SDK-05-17 | `additionalDirectories`/`add_dirs` grant file access outside cwd (access only, not configuration). | Set the working directory | MISSING | sandbox.py (only /work writable plus ro_binds, config.py:55-56) | NO | Not needed: uploads are linked into /work (api.py:121-125). |
| SDK-05-18 | Both caps are off when unset; hitting one ends with a subtype naming the cap. | Limit turns and spend | PARTIAL | hooks.py:108-111, 150; orchestrator.py:533 | ADOPT | Status not exposed (SDK-07-36). |
| SDK-05-19 | Single-shot query yields the cap result then raises; streaming input stays alive, max-turns resets per queued message, budget accumulates across messages until `/clear`. | Limit turns and spend | DIFFERENT | orchestrator.py:255-273 | OWNER | Per-message budget (owner). |
| SDK-05-20 | `maxTurns: 0` = no limit, same as unset. | Limit turns and spend | SAME | hooks.py:108-111 (0 = no cap) | NO | |
| SDK-05-21 | `maxBudgetUsd: 0` is rejected at startup as invalid. | Limit turns and spend | DIFFERENT | config.py:94-97 (max_total_tokens 0 = no cap) | NO | Harness treats 0 as off; harmless. |
| SDK-05-22 | With streaming input you can switch model and permission mode mid-session (TS: methods on the query object; Python: on ClaudeSDKClient). | Change config mid-session | MISSING | api.py:90-103 (effort and model fixed when the Orchestrator is created) | ADOPT | A different `effort` sent on a later message of the same chat is silently ignored, because `effort` is read only when `_sessions` has no entry (api.py:97-103). Verify the UI sends effort per message, then apply it in follow_up. |
| SDK-05-23 | `setModel()` with no argument returns to the default model; switching to a model auto mode does not support drops the session to `default`. | Change config mid-session | N/A | - | NO | One model. |
| SDK-05-24 | `setPermissionMode()` switches the permission mode. | Change config mid-session | MISSING | approvals.py:146 (one process-wide gate; mode fixed at start by ARCNAVE_AUTO_APPROVE) | CHECK | Per-session mode switching would need a per-session gate. |
| SDK-05-25 | TS `applyFlagSettings()` applies settings keys (e.g. `effortLevel`) at runtime; `updateSettings()` writes one allowlisted key ("localSettings" e.g. outputStyle, takes effect next request; "userSettings" only `effortLevel`, saved as default, current session unchanged). | Change config mid-session | MISSING | - | NO | Covered by SDK-05-22 for effort. |
| SDK-05-26 | Each model has its own prompt cache; after a switch the next request recomputes the whole conversation uncached. | Change config mid-session | SAME | llm.py (one model); orchestrator.py:683 (anchor-based cache estimate) | NO | Same effect would apply if effort/model switching is added: changing `reasoning_effort` does not change the prefix, so the vLLM cache still hits. |
| SDK-05-27 | Feature options map: permissionMode, allowedTools, canUseTool, systemPrompt, settingSources, mcpServers, agents, hooks, skills, plugins, outputFormat, resume, forkSession, sessionStore, enableFileCheckpointing, effort, sandbox. | Configure specific features | PARTIAL | config.py:244-264; orchestrator.py:97-102 | NO | Per-option status in parts 2-6. |
| SDK-05-28 | Multi-tenant isolation uses `settingSources`, `env` and `cwd` per tenant. | Next steps | PARTIAL | api.py:96-101 (per-user Workspace and Memory) | CHECK | See part4 SDK-28/29 multi-tenant rows. |

## 06 Examples
URL: https://code.claude.com/docs/en/agent-sdk/examples.md | fetched: 2026-10-29 | raw: inv/raw/SDK/examples.txt (31 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 0 (routing page) |
| Run a minimal agent first | 1 |
| Explore a demo application | 0 (repo link) |
| Fork a complete project | 0 (commerce reference link) |
| Work through a Python recipe | 1 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-06-01 | Start with a minimal agent (quickstart or hello-world) before a full application. | Run a minimal agent | N/A | - | NO | Onboarding advice. |
| SDK-06-02 | Cookbook Agent SDK recipes build in sequence from a one-liner research agent to multi-agent systems. | Python recipe | N/A | - | NO | Pointer; cookbooks are cluster GH2. |

## 07 How the agent loop works
URL: https://code.claude.com/docs/en/agent-sdk/agent-loop.md | fetched: 2026-10-29 | raw: inv/raw/SDK/agent-loop.txt (475 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 2 |
| The loop at a glance | 6 |
| Turns and messages | 5 |
| Message types | 7 |
| Handle messages | 3 |
| Tool execution | 1 |
| Built-in tools | 2 |
| Tool permissions | 5 |
| Parallel tool execution | 2 |
| Control how the loop runs | 1 |
| Turns and budget | 4 |
| Budget headroom | 2 |
| Effort level | 4 |
| Permission mode | 7 |
| Model | 1 |
| The context window | 2 |
| What consumes context | 7 |
| Automatic compaction | 6 |
| Keep context efficient | 4 |
| Sessions and continuity | 3 |
| Handle the result | 9 |
| Hooks | 3 |
| Put it all together | 2 |
| Next steps | 0 (link list) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-07-01 | The SDK runs the same loop as Claude Code: evaluate the prompt, call tools, receive results, repeat until done. | intro | SAME | orchestrator.py:7-11, 457-644 | NO | |
| SDK-07-02 | Both SDKs bundle a native Claude Code binary. | intro | N/A | - | NO | Packaging. |
| SDK-07-03 | Step 1: Claude gets prompt + system prompt + tool definitions + history; the SDK first yields a `system/init` message with session metadata. | Loop at a glance | PARTIAL | orchestrator.py:152-153 (`session_start` event); api.py:133 (subscribes with replay=False after the Orchestrator is built) | ADOPT | The init-like event fires before the stream subscribes, so the chat client never gets session metadata (session id, tools, effort). |
| SDK-07-04 | Step 2: the model answers with text, tool calls or both; one AssistantMessage per content block, sharing a message id. | Loop at a glance | SAME | orchestrator.py:519-542 | NO | Harness keeps one assistant message with content + tool_calls. |
| SDK-07-05 | Step 3: the SDK runs each requested tool; results feed the next decision; hooks can intercept, modify or block calls before they run. | Loop at a glance | PARTIAL | orchestrator.py:575-579 (PreToolUse block), hooks.py:428-437 | CHECK | Block yes; modify (`updatedInput`) not supported (part4 SDK-23 rows). |
| SDK-07-06 | Step 4: repeat until a response has no tool calls. | Loop at a glance | SAME | orchestrator.py:519-534 | NO | |
| SDK-07-07 | Step 5: final AssistantMessage (no tool calls), then a ResultMessage with final text, usage, cost and session id. | Loop at a glance | PARTIAL | orchestrator.py:652-663 (final + receipt + RunResult); api.py:164 (session_id only on non-stream) | ADOPT | Streaming replies never carry session id or usage in a machine-readable result. |
| SDK-07-08 | A quick question takes 2-3 turns; a complex task chains dozens of tool calls. | Loop at a glance | SAME | config.ui.yaml (budget.max_steps 80; effort caps 40/40/60/80) | NO | Informational. |
| SDK-07-09 | A turn = one model output plus, if it has tool calls, their execution; it runs without yielding control to your code. | Turns and messages | SAME | orchestrator.py:457-644 | NO | |
| SDK-07-10 | Turns continue until output has no tool calls; then the loop ends and the result is delivered. | Turns and messages | SAME | orchestrator.py:519-534 | NO | |
| SDK-07-11 | `max_turns`/`maxTurns` counts each tool-call turn plus one for the final text-only reply; without that extra turn the run ends `error_max_turns` with no final response. | Turns and messages | DIFFERENT | hooks.py:140-177 (steps counted per LLM call; over the cap -> `budget_stop`, tools removed), prompts.py:133 BUDGET_STOP_NOTE | NO | Harness deliberately gives one tools-off last turn so the user gets an answer (A/B 2026-10-28, prompts.py:131-132). |
| SDK-07-12 | `max_budget_usd`/`maxBudgetUsd` caps the loop by spend. | Turns and messages | DIFFERENT | config.py:67 max_total_tokens 600_000; hooks.py:150, 336-343 | OWNER | Tokens instead of USD; 600K per message is an owner decision. |
| SDK-07-13 | Without limits the loop runs until Claude finishes; fine for scoped tasks, long on open-ended prompts; a budget is a good production default. | Turns and messages | SAME | config.py:94-97; config.ui.yaml budget block | NO | UI keeps a token budget and step ceilings, no wall cap. |
| SDK-07-14 | `SystemMessage` subtypes: `init`, `compact_boundary` (after compaction), `informational` (status banners), `worker_shutting_down`; SessionStart/Setup hook messages arrive before `init`. | Message types | PARTIAL | orchestrator.py:152 (`session_start`), 485 (`compaction`); events.py:18 | CHECK | Events exist on the bus, but the chat stream forwards only content/tool/hook/plan/approval/receipt (api.py:136-150). |
| SDK-07-15 | AssistantMessage carries one content block each; blocks from one response share a message id. | Message types | DIFFERENT | orchestrator.py:540-542 | NO | OpenAI chat format, one message per response; wire format only. |
| SDK-07-16 | UserMessage is emitted after each tool run with the tool result, and for user inputs streamed mid-loop. | Message types | PARTIAL | api.py:142-143 (`tool_end` as reasoning_content) | CHECK | Tool results shown (300 chars); mid-loop user input does not exist (part5 SDK-30-146). |
| SDK-07-17 | StreamEvent (raw deltas) only when partial messages are enabled. | Message types | DIFFERENT | api.py:136-137 (content deltas whenever `stream` is set) | NO | The request `stream` flag plays the role of includePartialMessages. |
| SDK-07-18 | ResultMessage ends the loop with final text, usage, cost and session id; check `subtype` for success vs limit. | Message types | PARTIAL | orchestrator.py:80-93 (RunResult.stopped_by), 652-663 | ADOPT | `stopped_by` exists internally but the API never returns it (api.py:157,164,187: always `finish_reason: "stop"`). |
| SDK-07-19 | Trailing system events (e.g. `prompt_suggestion`) can follow the result, so iterate the stream to completion rather than breaking on the result. | Message types | PARTIAL | api.py:148-152 (breaks on `receipt`, then awaits the task) | NO | Nothing is emitted after the receipt today. |
| SDK-07-20 | Both SDKs also yield observability events (rate limit, task notifications) not needed to drive the loop. | Message types | PARTIAL | orchestrator.py:762-763 (`llm` event) | NO | |
| SDK-07-21 | Final-results-only consumers read ResultMessage for output, cost and success/limit. | Handle messages | PARTIAL | api.py:162-165 | ADOPT | Same gap as SDK-07-18. |
| SDK-07-22 | Progress consumers read AssistantMessage to see each turn's tool calls. | Handle messages | SAME | api.py:140-143 | NO | |
| SDK-07-23 | Python checks types with isinstance; TS checks `type`; TS content sits at `message.message.content`. | Handle messages | N/A | - | NO | SDK API shape. |
| SDK-07-24 | Without tools Claude can only reply with text; tools let it act. | Tool execution | SAME | api.py:100 (AGENT_TOOLS) | NO | |
| SDK-07-25 | Built-in tools: Read, Edit, Write, Glob, Grep, Bash, WebSearch, WebFetch, ToolSearch, Agent, Skill, AskUserQuestion, TaskCreate, TaskUpdate. | Built-in tools | PARTIAL | fs.py:205,285,316,392,496; shell.py:127; web.py:383; skill.py:27; user.py:72; todo.py:21; subagents.py:128 | NO | WebSearch dropped by owner; no ToolSearch (13 tools, not needed). |
| SDK-07-26 | On models without task tools, TaskCreate/TaskUpdate are given only on opt-in. | Built-in tools | DIFFERENT | tools/todo.py:21 (always registered) | CHECK | See part2 SDK-27-01/04. |
| SDK-07-27 | `allowedTools` auto-approves listed tools (network-path reads still prompt); unlisted tools stay available and fall through to mode and `canUseTool`. | Tool permissions | DIFFERENT | approvals.py:66-88 (only bash commands are classified); orchestrator.py:581 | CHECK | No per-tool allow list; every non-bash tool is implicitly allowed. |
| SDK-07-28 | `disallowedTools` blocks listed tools regardless of other settings. | Tool permissions | PARTIAL | orchestrator.py:111, 281-285 (`tool_allowlist`); api.py:100 | NO | Equivalent by leaving the tool out of the allowlist. |
| SDK-07-29 | `permissionMode` is evaluated together with allow/deny rules in a fixed order. | Tool permissions | PARTIAL | orchestrator.py:566-592 (before_tool -> PreToolUse hook -> approval gate) | CHECK | Order detail in part4 SDK-22-02. |
| SDK-07-30 | Rules can scope a tool, e.g. `Bash(npm *)`. | Tool permissions | MISSING | approvals.py:19-30 (fixed regex categories) | CHECK | No user-configurable command rules. |
| SDK-07-31 | A denied tool returns a rejection message as the tool result; Claude then tries another way or reports it could not proceed. | Tool permissions | SAME | orchestrator.py:588-592; prompts.py:78-79 | NO | |
| SDK-07-32 | Read-only tools (Read, Glob, Grep, read-only MCP) may run concurrently; state-changing tools (Edit, Write, Bash) run in sequence. | Parallel tool execution | SAME | orchestrator.py:302-318, 593-602; config.ui.yaml parallel_read_only: true | NO | Bench configs keep 1 call per step (config.py:73). |
| SDK-07-33 | Custom tools default to sequential; `readOnlyHint` enables parallel runs. | Parallel tool execution | SAME | tools/base.py:33 (`read_only: bool = False`) | NO | |
| SDK-07-34 | Turns, cost, reasoning depth and approvals are options on `ClaudeAgentOptions`/`Options`. | Control the loop | SAME | config.py:61-125, 244-264 | NO | |
| SDK-07-35 | Defaults: no max turns, no max budget. | Turns and budget | DIFFERENT | config.py:63 max_steps 40, :67 600_000; config.ui.yaml (max_steps 80, max_wall_s 0, 600000) | OWNER | Token cap is owner; step ceilings are kept alongside it. |
| SDK-07-36 | Hitting a limit returns `error_max_turns` or `error_max_budget_usd`. | Turns and budget | PARTIAL | hooks.py:157,174 (`budget_stop`); orchestrator.py:533 | ADOPT | Status internal only, and it does not say which cap fired except in trajectory meta. |
| SDK-07-37 | The budget cap covers subagents; at the cap, spawning fails with "Budget limit reached" and running background subagents stop (CC v2.1.217+). | Turns and budget | MISSING | subagents.py:62-67 (child Orchestrator, own HookState); hooks.py:336-343 | OWNER | Owner must say whether 600K includes subagents (same finding in parts 3-6). |
| SDK-07-38 | With streaming input, a message queued when max-turns ends a turn stays queued and starts a new turn with a fresh turn count; budget keeps accumulating across messages; `/clear` resets it. | Turns and budget | DIFFERENT | orchestrator.py:255-273 (`_new_message_budget` resets steps/tokens/time per message) | OWNER | Per-message budget is the owner rule; no queue (part5 SDK-30-146). |
| SDK-07-39 | Spend is compared after each response; the crossing response completes and counts; overshoot up to one response plus running subagents; leave headroom. | Budget headroom | SAME | hooks.py:140-177 (checked in before_step after add_usage, orchestrator.py:755) | NO | Overshoot = one response + the tools-off final turn. |
| SDK-07-40 | A response's cost comes from the usage the API returns. | Budget headroom | SAME | orchestrator.py:752-755 (vLLM usage) | NO | Aborted streams count 0 (part4 SDK-25-31). |
| SDK-07-41 | `effort` low/medium/high/xhigh/max trades reasoning depth for tokens; not all models support it. | Effort level | DIFFERENT | config.py:120-125 (light/standard/high/ultra -> low/medium/xhigh + thinking budgets) | OWNER | Thinking budgets 6K/12K/24K are owner decisions. |
| SDK-07-42 | If `effort` is unset, Claude Code resolves it itself. | Effort level | SAME | api.py:91 (default "standard"); config.py:34 | NO | |
| SDK-07-43 | Effort and extended thinking are independent settings. | Effort level | SAME | llm.py:141-168 (reasoning_effort, enable_thinking and thinking_token_budget set separately) | NO | |
| SDK-07-44 | Use low effort for simple scoped work; set it per session or per subagent via `AgentDefinition.effort`. | Effort level | PARTIAL | orchestrator.py:673-677 (low on later tool steps unless fixes.medium_effort, which config.ui.yaml turns on); subagents.py:142 (enum light/standard) | CHECK | Subagents cannot get high/ultra (part3 SDK-18-33). |
| SDK-07-45 | Mode `default`: calls needing approval and not covered by allow rules go to `canUseTool`; no callback means deny. | Permission mode | SAME | approvals.py:90-111 (interactive; timeout -> deny), 96-98 | NO | |
| SDK-07-46 | Mode `acceptEdits`: auto-approves edits and common filesystem commands (mkdir, touch, mv, cp...); other Bash follows default rules. | Permission mode | SAME | prompts.py:76-78; approvals.py:66-88 (writes/edits in /work never need approval) | NO | Harness behaves like acceptEdits inside /work by design. |
| SDK-07-47 | Mode `plan`: explore and plan without editing; edits never auto-approved. | Permission mode | MISSING | approvals.py:3-6 (interactive / auto_allow / deny_all) | CHECK | plan_preview (orchestrator.py:438-445) is one plan call, not a mode (part5 SDK-30-124). |
| SDK-07-48 | Mode `dontAsk`: never prompts; pre-approved and no-approval calls run; anything that would prompt is denied. | Permission mode | SAME | approvals.py:96-98 (`deny_all`); config.yaml always_ask: [] | NO | |
| SDK-07-49 | Mode `auto`: a model classifier reviews shell commands and network requests, allowing or blocking each. | Permission mode | PARTIAL | approvals.py:60, 93-95 (`auto_allow` approves all but always_ask); config.py:236 decider_url (not used by approvals) | CHECK | No classifier; auto_allow is closer to bypass. |
| SDK-07-50 | Mode `bypassPermissions`: no prompts; a few calls still reach `canUseTool`; TS needs `allowDangerouslySkipPermissions`; refused when running as root on Unix; isolated environments only. | Permission mode | PARTIAL | approvals.py:93-95 (always_ask kept) | ADOPT | No root refusal; part4 SDK-29-27 found the systemd unit runs as uid 0. |
| SDK-07-51 | Interactive apps: `default` + callback; dev autonomy: `acceptEdits`; bypass only for CI/containers. | Permission mode | SAME | approvals.py:60 (interactive unless ARCNAVE_AUTO_APPROVE=1) | NO | |
| SDK-07-52 | `model` chooses the session model. | Model | SAME | orchestrator.py:102,107; config.py:28 | NO | |
| SDK-07-53 | The context window does not reset between turns; everything accumulates. | The context window | SAME | context.py:77-150 | NO | |
| SDK-07-54 | Stable content (system prompt, tools, CLAUDE.md) is prompt-cached automatically. | The context window | SAME | prompts.py:3-6 (static SYSTEM for vLLM prefix cache); orchestrator.py:121 | NO | Memory in the system block varies per user (part6 SDK-32-96). |
| SDK-07-55 | The system prompt loads on every request at a small fixed cost. | What consumes context | SAME | context.py:91-104 | NO | |
| SDK-07-56 | CLAUDE.md files load at session start via settingSources and are sent in full on every request. | What consumes context | MISSING | no CLAUDE.md/AGENTS.md reader in harness/*.py (grep); context.py:77 (system, skills index, memory only) | CHECK | Matters for Terminal-Bench repos (part3 SDK-19-17). |
| SDK-07-57 | Core tool schemas load every request; MCP and other built-in tools are deferred by tool search by default. | What consumes context | DIFFERENT | orchestrator.py:499 (all schemas every call) | NO | 13 tools, below tool-search thresholds (part3 SDK-17). |
| SDK-07-58 | Conversation history grows each turn. | What consumes context | SAME | context.py:134-150 | NO | |
| SDK-07-59 | Skill descriptions load at start; full content only when invoked. | What consumes context | SAME | prompts.py:160-166; tools/skill.py:27 | NO | |
| SDK-07-60 | Large tool outputs use much context; long sessions build up. | What consumes context | SAME | config.py:90-93 (read 8K, UI 25K; tool output 8K cap with spill) | NO | |
| SDK-07-61 | Per-feature context costs are documented in features-overview. | What consumes context | N/A | - | NO | Pointer (CC1 cluster). |
| SDK-07-62 | Near the limit the SDK compacts automatically, summarising older history and keeping recent exchanges and key decisions. | Automatic compaction | SAME | context.py:379-405 (`_enforce_auto`, window - 33K); config.ui.yaml auto_compact: true | NO | Bench configs use the older mask/summarise thresholds. |
| SDK-07-63 | Compaction emits `system/compact_boundary`. | Automatic compaction | PARTIAL | orchestrator.py:484-486 (`compaction` event + trajectory) | ADOPT | Not forwarded on the chat stream (api.py:136-150): the user sees a silent pause (also part5 SDK-30-291). |
| SDK-07-64 | Early instructions may be lost; persistent rules belong in CLAUDE.md, which is re-injected each request. | Automatic compaction | PARTIAL | context.py:347-372 (every user message kept verbatim); orchestrator.py:808-828 (todos, skills, files, jobs re-attached) | NO | User messages verbatim covers task instructions; no project rule file (SDK-07-56). |
| SDK-07-65 | The compactor reads CLAUDE.md, so a free-form section there can say what to preserve. | Automatic compaction | MISSING | prompts.py:106-114 (fixed SUMMARIZER_AUTO_SYSTEM) | CHECK | Depends on SDK-07-56. |
| SDK-07-66 | `PreCompact` hook (trigger `manual`/`auto`) runs before compaction, e.g. to archive the transcript. | Automatic compaction | MISSING | hooks.py:347-353 (PreToolUse/PostToolUse/Stop/SubagentStop only) | NO | Trajectory already records everything (trajectory.py), so archiving is covered. |
| SDK-07-67 | Send `/compact` as a prompt to compact on demand. | Automatic compaction | MISSING | api.py:81-166 (no command dispatch) | CHECK | A manual compact control for the UI. |
| SDK-07-68 | Use subagents for subtasks: only the final response returns to the parent. | Keep context efficient | SAME | subagents.py:79-91 | NO | |
| SDK-07-69 | Scope subagent tools to the minimum set. | Keep context efficient | SAME | subagents.py:35-49 | NO | |
| SDK-07-70 | Watch MCP schema cost when tool search is off. | Keep context efficient | N/A | - | NO | No MCP client. |
| SDK-07-71 | Use lower effort for routine read/list tasks. | Keep context efficient | SAME | orchestrator.py:673-675 | NO | Overridden in the UI by fixes.medium_effort. |
| SDK-07-72 | Capture `session_id` from the ResultMessage (or init) to resume later. | Sessions and continuity | PARTIAL | api.py:89 (client may send session_id), 164 (returned only on non-stream) | ADOPT | Same as part2 SDK-09-17 / part6 SDK-31-14. |
| SDK-07-73 | Resume restores full previous context; fork branches without changing the original. | Sessions and continuity | PARTIAL | orchestrator.py:173-188 (load_state); api.py:104-105 | CHECK | No fork (part2 SDK-09-09). |
| SDK-07-74 | For stateless hosts a `sessionStore` adapter mirrors transcripts to your backend; local disk is written first. | Sessions and continuity | PARTIAL | orchestrator.py:156-171 (local state JSON) | NO | Single host; part2 SDK-10. |
| SDK-07-75 | Result subtypes: `success`, `error_max_turns`, `error_max_budget_usd`, `error_during_execution` (e.g. cancelled request), `error_max_structured_output_retries`. | Handle the result | PARTIAL | orchestrator.py:87 (`stopped_by`: final / budget_stop / loop_stop / verify_cap / error), 238-248 | ADOPT | A Stop (cancel) produces no final/receipt at all (orchestrator.py:238-240; part6 SDK-32-44). |
| SDK-07-76 | The `result` text exists only on `success`. | Handle the result | DIFFERENT | orchestrator.py:532-534 (a budget stop still yields an answer) | NO | Deliberate (SDK-07-11). |
| SDK-07-77 | Every subtype carries total cost, usage, num_turns and session id, so you can track and resume after errors. | Handle the result | PARTIAL | orchestrator.py:241-248 (error emits final + receipt text, then raises); api.py:151 (`await run_task` re-raises: stream ends with no stop chunk or [DONE]) | ADOPT | Error and cancel lose usage and session id for the client. |
| SDK-07-78 | After a crash the result is `error_during_execution` with possibly zero cost and `stop_reason` null, and the process exits. | Handle the result | PARTIAL | orchestrator.py:241-248 | NO | Harness process stays up; the error receipt has no token numbers. |
| SDK-07-79 | Python cost/usage fields are optional; check for None. | Handle the result | N/A | - | NO | SDK typing. |
| SDK-07-80 | `usage` covers only the main loop; `modelUsage` gives whole-tree accounting. | Handle the result | PARTIAL | orchestrator.py:149, 752-754 (main loop only) | ADOPT | No whole-tree total (part4 SDK-25-17). |
| SDK-07-81 | A single-shot query raises after the error result (process exits nonzero); a streaming session stays alive after an error result, except after a crash. | Handle the result | SAME | orchestrator.py:248 (raise); api.py:58,106 (session stays in `_sessions`) | NO | |
| SDK-07-82 | `stop_reason` says why the model stopped on its final turn (`end_turn`, `max_tokens`, `refusal`); loop error results carry the last response's value; crash results carry null. | Handle the result | PARTIAL | llm.py:36, 236, 311-312 (finish_reason captured); orchestrator.py:503-515 (length handled), 759 (trajectory only) | ADOPT | Not surfaced to the client. |
| SDK-07-83 | Detect refusals with `stop_reason == "refusal"`. | Handle the result | MISSING | no "refusal" in harness/*.py (grep) | CHECK | vLLM/Qwen has no refusal stop reason; would need a heuristic (part6 SDK-32-140). |
| SDK-07-84 | Common hooks: PreToolUse, PostToolUse, UserPromptSubmit, Stop, SubagentStart/SubagentStop, PreCompact. | Hooks | PARTIAL | hooks.py:347-353 (PreToolUse, PostToolUse, Stop, SubagentStop) | CHECK | Missing UserPromptSubmit, SubagentStart, PreCompact (part4 SDK-23). |
| SDK-07-85 | Hooks run in the app process and consume no context; a PreToolUse rejection prevents the call and Claude gets the rejection. | Hooks | SAME | hooks.py:356-357 (host subprocess); orchestrator.py:575-579; prompts.py:145 | NO | |
| SDK-07-86 | TypeScript supports more hook events than Python. | Hooks | N/A | - | NO | SDK parity note. |
| SDK-07-87 | Example production setup: auto-approved tools, project settings, `max_turns=30`, `effort="high"`, save session id, branch on subtype, print cost. | Put it all together | PARTIAL | bench/config_bench.yaml:12-15 (max_steps 80, wall 900) | NO | Benchmarks set caps; subtype branching missing (SDK-07-75). |
| SDK-07-88 | On `error_max_turns`, resume the session with a higher limit. | Put it all together | SAME | api.py:104-106; orchestrator.py:255-258 (next message continues with a fresh budget) | NO | |

## 08 Use Claude Code features in the SDK
URL: https://code.claude.com/docs/en/agent-sdk/claude-code-features.md | fetched: 2026-10-29 | raw: inv/raw/SDK/claude-code-features.txt (302 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 3 |
| Control filesystem settings with settingSources | 6 |
| What settingSources does not control | 6 |
| Project instructions (CLAUDE.md and rules) | 2 |
| CLAUDE.md load locations | 4 |
| Skills | 5 |
| Hooks | 4 |
| When to use which hook type | 3 |
| Choose the right feature | 4 |
| Related resources | 0 (link list) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-08-01 | SDK agents get the same filesystem features as Claude Code: CLAUDE.md and rules, skills, hooks. | intro | PARTIAL | skills.py:65 (one skills dir); config.py:255-258 (hooks in config); no instruction file | CHECK | |
| SDK-08-02 | Omitting `settingSources` reads user, project and local settings, CLAUDE.md, and `.claude/` skills, agents, commands; `[]` limits the agent to programmatic config. | intro | PARTIAL | config.py:336-346 | CHECK | |
| SDK-08-03 | Managed policy and `~/.claude.json` are read regardless of settingSources. | intro | N/A | - | NO | Enterprise policy. |
| SDK-08-04 | `"project"` loads `<cwd>/.claude/settings.json` and hooks, CLAUDE.md and `.claude/rules/*.md` from cwd and every parent, and skills/commands/subagents from cwd up to the repo root plus `add_dirs` folders. | settingSources | MISSING | no project discovery in harness/*.py (grep CLAUDE.md/AGENTS.md: none) | CHECK | For TB tasks a repo-level instruction file (AGENTS.md / CLAUDE.md) would be picked up by Claude; the harness ignores it (part3 SDK-19-17). |
| SDK-08-05 | `"user"` loads `~/.claude/settings.json`, CLAUDE.md, rules, skills, commands, agents. | settingSources | PARTIAL | memory.py:1-9, 40 (per-user MEMORY.md injected) | NO | Per-user memory is the user layer; no user skills or settings. |
| SDK-08-06 | `"local"` loads CLAUDE.local.md and `.claude/settings.local.json`. | settingSources | N/A | - | NO | No local layer needed in a server. |
| SDK-08-07 | Omitted = `["user", "project", "local"]`. | settingSources | N/A | - | NO | Default list. |
| SDK-08-08 | `cwd` decides where project inputs are found. | settingSources | DIFFERENT | config.py:133 | NO | Same as SDK-05-16. |
| SDK-08-09 | Project `settings.json` and hooks load only from `<cwd>/.claude/`, with no parent fallback. | settingSources | N/A | - | NO | No project settings. |
| SDK-08-10 | Managed policy settings (MDM, registry, file, server-managed) load from the host regardless. | does not control | N/A | - | NO | Enterprise admin. |
| SDK-08-11 | `~/.claude.json` is always read; relocate with `CLAUDE_CONFIG_DIR`. | does not control | N/A | - | NO | |
| SDK-08-12 | Auto memory at `~/.claude/projects/<project>/memory/` loads into the system prompt at start; the agent writes memories with ordinary Write/Edit, so those tools must be on; disable with `autoMemoryEnabled: false` or `CLAUDE_CODE_DISABLE_AUTO_MEMORY=1`. | does not control | DIFFERENT | memory.py:40 (injected), 44-58 (written by the harness after each session and by POST /memory), api.py:153 | NO | Harness writes memory itself (note_session, consolidate) and tags user claims; the agent has no memory write path. Deliberate (memory.py:7-8, sycophancy rule). |
| SDK-08-13 | claude.ai MCP connectors load with a claude.ai login; `mcpServers: {}` does not suppress them; use `strictMcpConfig` etc. | does not control | N/A | - | NO | No MCP. |
| SDK-08-14 | `sandbox.credentials` deny entries and file mask entries in user settings still restrict sandboxed commands even when user settings are excluded. | does not control | PARTIAL | config.py:55-56 (ro_binds list; no secrets bound); sandbox.py | CHECK | Part4 SDK-29-10 found `/opt` bound read-only, exposing data; a credentials deny/mask list is the matching control. |
| SDK-08-15 | Do not rely on default options for multi-tenant isolation; give each tenant its own filesystem plus `settingSources: []` and auto memory off. | does not control | PARTIAL | api.py:96-97 (Workspace per user, Memory per user); config.py:130-137 (shared data dir) | CHECK | Per-user dirs exist; sandbox isolation gaps in part4 SDK-29. |
| SDK-08-16 | CLAUDE.md and `.claude/rules/*.md` give persistent project context (conventions, build commands, architecture) loaded at session start, so prompts need not repeat them. | Project instructions | MISSING | - | CHECK | Same as SDK-08-04. |
| SDK-08-17 | You can inject context with `systemPrompt` instead; use CLAUDE.md to share context between CLI and SDK. | Project instructions | SAME | orchestrator.py:100,116 | NO | |
| SDK-08-18 | Load locations: project root (`CLAUDE.md` or `.claude/CLAUDE.md`), project rules, parent dirs (at start), child dirs (on demand), local, user, user rules. | CLAUDE.md load locations | MISSING | - | CHECK | Child-directory on-demand loading would matter for large TB repos. |
| SDK-08-19 | All levels are additive; both project and user files are seen. | CLAUDE.md load locations | N/A | - | NO | Depends on SDK-08-04. |
| SDK-08-20 | No hard precedence between levels; write non-conflicting rules or state precedence in the more specific file. | CLAUDE.md load locations | PARTIAL | prompts.py:169-172 (memory block says user claims are unverified) | NO | Guideline for rule files. |
| SDK-08-21 | See the memory guide for structuring CLAUDE.md. | CLAUDE.md load locations | N/A | - | NO | Pointer (CC1). |
| SDK-08-22 | Skills are markdown files with knowledge and workflows; unlike CLAUDE.md they load on demand: descriptions at start, full content when relevant. | Skills | SAME | prompts.py:160-166; tools/skill.py:27 | NO | |
| SDK-08-23 | Skills are discovered through settingSources; with `skills` omitted, user and project skills are on and the Skill tool is available. | Skills | PARTIAL | skills.py:65 (one dir, all skills on) | NO | Per-workspace skills not supported. |
| SDK-08-24 | `skills` = `"all"`, a list of names, or `[]`; setting it adds the Skill tool to allowedTools; with an explicit `tools` list include "Skill". | Skills | PARTIAL | orchestrator.py:112 (`skills` registry argument); subagents.py:63 | NO | No per-session skill filter in the API. |
| SDK-08-25 | Skills must be filesystem artifacts (`.claude/skills/<name>/SKILL.md`); no programmatic registration API. | Skills | SAME | skills.py:65-98 (SKILL.md folders under skills_dir) | NO | |
| SDK-08-26 | See Agent Skills in the SDK for details. | Skills | N/A | - | NO | Pointer (part3 SDK-20). |
| SDK-08-27 | Two hook kinds run side by side: filesystem shell-command hooks from settings.json, and programmatic callbacks in the app process. | Hooks | PARTIAL | hooks.py:347-443 (command hooks from config); hooks.py:136-343 (built-in Python hooks: budget, stuck, loop) | NO | Harness's own policy hooks are code, not user callbacks. |
| SDK-08-28 | A callback returning `{}` allows the call. | Hooks | SAME | hooks.py:412-430 (exit 0 with no decision = continue) | NO | |
| SDK-08-29 | To block, return `hookSpecificOutput.permissionDecision: "deny"` with `permissionDecisionReason`; the reason goes to Claude as the tool result. | Hooks | SAME | hooks.py:427-430; orchestrator.py:329-333; prompts.py:145 | NO | |
| SDK-08-30 | Python callbacks receive (input_data, tool_use_id, context); input has tool_name, tool_input, hook_event_name. | Hooks | PARTIAL | hooks.py:404-410 (session_id, transcript_path, cwd, hook_event_name, tool_name, tool_input) | CHECK | No tool_use_id (part4 SDK-23). |
| SDK-08-31 | Filesystem hook types: `command`, `http`, `mcp_tool`, `prompt` (LLM evaluates), `agent` (verifier agent); they fire in the main agent and its subagents. | When to use which | PARTIAL | hooks.py:373 (`command` only); subagents.py:62 (child Orchestrator builds CommandHooks, orchestrator.py:142) | CHECK | Only `command`; fires in subagents (SubagentStop, orchestrator.py:353). |
| SDK-08-32 | Programmatic hooks also fire inside subagents; input carries `agent_id` and `agent_type`. | When to use which | PARTIAL | orchestrator.py:353 (event switches to SubagentStop by depth) | CHECK | No agent_id/agent_type fields in hook input. |
| SDK-08-33 | TS supports more hook events than Python (SessionStart, SessionEnd, TeammateIdle, TaskCompleted). | When to use which | N/A | - | NO | SDK parity. |
| SDK-08-34 | Goal map: conventions = CLAUDE.md; reference material = skills; reusable workflow = user-invocable skills; isolated subtask = subagents (`agents` + `allowedTools: ["Agent"]`); deterministic tool policy = hooks; external service = MCP. | Choose the right feature | PARTIAL | skills.py, subagents.py, hooks.py | NO | No CLAUDE.md layer, no user-invocable skills, no MCP. |
| SDK-08-35 | Agent teams (shared task lists, inter-agent messaging) are a CLI feature, not an SDK option. | Choose the right feature | N/A | - | NO | |
| SDK-08-36 | Every enabled feature adds to the context window. | Choose the right feature | SAME | context.py:91-104 (system + skills index + memory every request) | NO | |
| SDK-08-37 | Per-feature context costs are in features-overview. | Choose the right feature | N/A | - | NO | Pointer (CC1). |

## 09 Work with sessions
URL: https://code.claude.com/docs/en/agent-sdk/sessions.md | fetched: 2026-10-29 | raw: inv/raw/SDK/sessions.txt (413 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| Work with sessions (intro, NOTE) | 3 |
| Choose an approach (table) | 6 |
| Continue, resume, and fork | 3 |
| Automatic session management (intro) | 0 (lead-in for the two sub-sections) |
| Python: `ClaudeSDKClient` | 2 |
| TypeScript: `continue: true` (incl. V2 NOTE) | 2 |
| Use session options with `query()` (heading only) | 0 |
| Capture the session ID | 2 |
| Resume by ID (incl. storage TIP) | 10 |
| Fork to explore alternatives | 2 |
| Resume across hosts | 5 |
| Related resources | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-09-01 | A session is the whole accumulated history (prompt, every tool call, every tool result, every response) and is written to disk automatically. | intro | SAME | harness/orchestrator.py:156-171 (state.json with messages), harness/trajectory.py:14-27 (every event, one JSONL line) | NO | Two files per session: post-compaction state + raw trajectory. |
| SDK-09-02 | Returning to a session restores full context: files already read, analysis done, decisions made. | intro | SAME | harness/orchestrator.py:173-188 (messages, had_answer, skills_loaded, files_touched, files_read, todos, recent_files) | NO | Images come back as text stubs by design (orchestrator.py:161-162). |
| SDK-09-03 | Sessions persist the conversation, not the filesystem; file snapshots/revert are a separate feature (file checkpointing). | intro NOTE | SAME | harness/api.py:109 (`ws.checkpoint` before each user message), harness/workspace.py:71-77 | NO | Harness does both layers, separately. |
| SDK-09-04 | Inside one query() the agent takes as many turns as it needs; permission prompts and AskUserQuestion are answered in-loop and do not end the call. | Choose an approach | SAME | harness/orchestrator.py:581-592 (approval awaited mid-step), harness/approvals.py:90-136 (futures), harness/tools/user.py:55-69 | NO | |
| SDK-09-05 | One-shot task: one query() call, nothing extra. | Choose an approach | SAME | harness/api.py:398-408 (`_h_agent_task`: fresh session, one run, close) | NO | |
| SDK-09-06 | Multi-turn chat in one process: a client object (Py `ClaudeSDKClient`) or `continue: true` (TS) tracks the session; no ID handling. | Choose an approach / Python client | SAME | harness/api.py:59, 96-106 (`_sessions` dict), 131 and 160 (`run` first, then `follow_up`); harness/orchestrator.py:255-258 | NO | Mapped: the client must send `session_id` (body) or `x-session` (header). |
| SDK-09-07 | `continue_conversation=True` / `continue: true` resumes the most recent session in the directory with no ID. | Choose an approach | DIFFERENT | harness/api.py:89 (no ID means a new random session) | NO | Multi-user HTTP API: the client always names the session; the SDK itself says resume-by-ID is the right tool for multi-user apps (SDK-09-12). |
| SDK-09-08 | Resume a specific (not latest) past session by capturing its ID and passing it to `resume`. | Choose an approach / Resume by ID | SAME | harness/api.py:89, 96-106 (`load_state` when not in memory, emits `session_resumed`) | NO | |
| SDK-09-09 | Fork: a new session that starts with a copy of the original history and gets its own ID; the original ID and history stay unchanged; both can be resumed independently. | Choose an approach / Continue, resume, and fork / Fork | MISSING | harness/api.py:438-458 (routes: no fork); harness/orchestrator.py:190-211 (only a destructive `rewind` cut) | CHECK | A chat "edit an earlier message" or "try another way" today loses the original thread. If built, rewrite every session id in the copy (SDK-10-32). |
| SDK-09-10 | Stateless run with nothing on disk: `persistSession: false` (TS, memory only) or `CLAUDE_CODE_SKIP_PROMPT_HISTORY` in `env` (Py). | Choose an approach | MISSING | harness/trajectory.py:23-27 and harness/orchestrator.py:252 always write | NO | Benchmarks want the trajectories; no current use for a no-disk mode. |
| SDK-09-11 | Continue, resume and fork are option fields on query() (`ClaudeAgentOptions` / `Options`). | Continue, resume, and fork | SAME | harness/api.py:89-90, 111, 121 (session_id, effort, web, attachments are per-request fields) | NO | Mapped to request-body fields. |
| SDK-09-12 | Continue = latest session, nothing tracked, fits one conversation at a time; resume = you track the ID, required for many sessions (e.g. one per user). | Continue, resume, and fork | SAME | harness/api.py:89 | NO | Harness uses the resume model only. |
| SDK-09-13 | Py client: each `client.query()` continues the same session; `receive_response()` iterates the messages of the current query; use as async context manager or `connect()`/`disconnect()`. | Python: ClaudeSDKClient | SAME | harness/api.py:129-159 (stream per message), 192-199 (`/events/{sid}` SSE), harness/events.py:31-47 | NO | Mapped to HTTP + SSE. |
| SDK-09-14 | Each query ends with a result message carrying `subtype` (e.g. success) and `total_cost_usd` (may be None). | Python: ClaudeSDKClient | SAME | harness/orchestrator.py:80-93 (`RunResult.stopped_by`), 652-663 (receipt with tokens, steps, wall time) | NO | USD cost is N/A for a local model; tokens are reported instead. |
| SDK-09-15 | A single-shot query() raises after yielding an error result; the caller catches it and later queries still run. | TypeScript: continue | SAME | harness/orchestrator.py:241-248 (final + receipt emitted, state saved, then re-raised); tests/test_harness.py:625 | NO | |
| SDK-09-16 | The experimental V2 session API (`createSession`, send/stream) was removed in TS SDK 0.3.142; use query() plus session options. | TypeScript NOTE | N/A | - | NO | SDK version history. |
| SDK-09-17 | The session ID is on every result message, success or error; in TS also directly on the init SystemMessage (Py: inside `SystemMessage.data`), so it is known early. | Capture the session ID | PARTIAL | harness/api.py:164 (non-stream reply carries `arcnave.session_id`); api.py:129-159 (stream chunks never carry it); api.py:89 (a server-made ID is never told to a streaming client); api.py:160 (an exception gives HTTP 500 with no ID) | ADOPT | Send the session id in a response header and in the first SSE chunk, and in error replies. Small change. |
| SDK-09-18 | Connection or process failures yield no result message, so no session ID is captured. | Capture the session ID | SAME | harness/api.py:107-108 (sandbox failure: 503, no session) | NO | |
| SDK-09-19 | Resume use 1: follow up on a finished task so the agent acts on its analysis without re-reading files. | Resume by ID | SAME | harness/orchestrator.py:181-185 (files_read, recent_files restored) | NO | |
| SDK-09-20 | Resume use 2: a run that ended with `error_max_turns` or `error_max_budget_usd` is resumed with a higher limit (catch the raised error first). | Resume by ID | SAME | harness/orchestrator.py:260-273 (each new message gets fresh steps/time/tokens); harness/subagents.py:85-91 (stopped subagent returns PARTIAL plus a resume handle) | NO | |
| SDK-09-21 | Resume use 3: capture the ID before a process shutdown and restore the conversation after restart. | Resume by ID | PARTIAL | harness/api.py:104-105 (state reloaded after restart); harness/orchestrator.py:162-168 (saved keys omit `subagent_handles`, `subagents_used`, `bg`); harness/subagents.py:97-100 (unknown handle error) | ADOPT | After a restart a stopped subagent cannot be resumed and the subagent budget resets; persist those two keys. |
| SDK-09-22 | Check that a resume worked: the reply builds on the earlier analysis instead of starting fresh. | Resume by ID | SAME | harness/api.py:105 (`session_resumed` event with message count); tests/test_claude_core.py:514-530 (fresh orchestrator loads saved state) | NO | |
| SDK-09-23 | Claude Code stores sessions at `~/.claude/projects/<encoded-cwd>/*.jsonl`; with `CLAUDE_CONFIG_DIR` set, under `$CLAUDE_CONFIG_DIR/projects/`. | Resume by ID TIP | SAME | harness/config.py:132 (`data/trajectories`), 326-333 (`ARCNAVE_DATA_DIR` moves it) | NO | Own layout: `<sid>.jsonl` + `<sid>.state.json`. |
| SDK-09-24 | The directory name encodes the cwd by replacing every non-alphanumeric character with `-`; names over 200 characters are truncated and a hash appended. | Resume by ID TIP | PARTIAL | harness/workspace.py:140-141 (user/workspace names sanitised, 64 chars); harness/trajectory.py:19, harness/orchestrator.py:157, harness/api.py:351 (session id from the request is used raw in a file path) | ADOPT | A `session_id` such as `../../x` reaches outside the trajectories folder. Validate ids (e.g. `[A-Za-z0-9_-]{1,64}`), as `_manifest` already does for hashes (api.py:234). |
| SDK-09-25 | `CLAUDE_CODE_PROJECT_DIR_NAME` beside `CLAUDE_CONFIG_DIR` names the project folder (TS SDK ≥ 0.3.234, Py ≥ 0.2.140). | Resume by ID TIP | N/A | - | NO | Claude Code directory naming. |
| SDK-09-26 | Resume works from any working directory: the lookup searches beyond the current project folder (since v2.1.223; older CLIs only the project dir and its git worktrees). | Resume by ID TIP | PARTIAL | harness/orchestrator.py:156-157 (lookup by id only, global); harness/api.py:72-73, 96-106 (no check that the session belongs to the calling `x-user`) | CHECK | Claude's lookup is per machine user; ours is shared by every API user, so any caller who knows an id loads another user's chat and runs in that chat's workspace. |
| SDK-09-27 | Same machine only: the session file must exist on the current machine. | Resume by ID TIP | SAME | harness/orchestrator.py:173-176 | NO | |
| SDK-09-28 | Across machines or serverless, mirror transcripts to shared storage with a `SessionStore` adapter. | Resume by ID | N/A | - | NO | One VM, offline. See SDK-10. |
| SDK-09-29 | A fork branches history, not files: a forked agent's file edits are real and visible to every session in that directory; use file checkpointing to branch and revert files. | Fork NOTE | SAME | harness/subagents.py:61 (subagents share /work), harness/workspace.py:71-97 (git checkpoints) | NO | Holds for subagents today and for any future fork. |
| SDK-09-30 | Fork is `resume` + `fork_session=True` / `forkSession: true`; the fork's new ID comes on the result message (Py) or the init system message (TS) and differs from the original. | Fork | MISSING | (as SDK-09-09) | CHECK | Same item as SDK-09-09. |
| SDK-09-31 | Across hosts with a store: the store key comes from the working directory, so resume from a cwd matching the original run. | Resume across hosts | N/A | - | NO | No store. |
| SDK-09-32 | Across hosts without a store: copy `~/.claude/projects/<encoded-cwd>/<session-id>.jsonl` into any folder under `~/.claude/projects/` on the new host before resuming. | Resume across hosts | SAME | harness/orchestrator.py:156-188 (copying `<sid>.state.json` into `trajectories_dir` is enough) | NO | |
| SDK-09-33 | Often more robust: do not rely on resume; keep the results you need (analysis, decisions, diffs) as application state and pass them into a fresh session's prompt. | Resume across hosts | SAME | harness/memory.py:44-47 (session note per message), harness/workspace.py:106-137 and harness/orchestrator.py:225-227 (workspace file list under every user message), harness/api.py:155 (git commit per message) | NO | |
| SDK-09-34 | `listSessions()`/`getSessionMessages()` (Py `list_sessions()`/`get_session_messages()`) enumerate sessions and read their messages, for pickers, cleanup and viewers. | Resume across hosts | PARTIAL | harness/api.py:275-284 (`GET /sessions`, newest 100, summaries), 349-354 (`GET /sessions/{id}`, raw trajectory records) | NO | No paging and no "messages as the agent sees them" view (see SDK-10-31). |
| SDK-09-35 | `get_session_info()`, `rename_session()`, `tag_session()` (TS camelCase) look up a session and give it a human title or tags. | Resume across hosts | MISSING | harness/api.py:438-458 | NO | The chat client owns conversation titles today. |

## 10 Persist sessions to external storage
URL: https://code.claude.com/docs/en/agent-sdk/session-storage.md | fetched: 2026-10-29 | raw: inv/raw/SDK/session-storage.txt (342 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| Persist sessions to external storage (intro) | 3 |
| The `SessionStore` interface (incl. method table) | 12 |
| Quick start | 1 |
| Write your own adapter | 1 |
| Reference implementations | 1 |
| Validate your adapter | 1 |
| Behavior notes (heading only) | 0 |
| Dual-write architecture | 5 |
| Resume from the store | 3 |
| Mirror writes are best-effort | 3 |
| `getSessionMessages` returns the post-compaction chain | 1 |
| `forkSession` is not a byte copy | 1 |
| Subagent transcripts | 1 |
| Retention | 2 |
| Supported on | 1 |
| Related resources | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-10-01 | By default transcripts are JSONL files under `~/.claude/projects/` on local disk. | intro | SAME | harness/trajectory.py:14-27 | NO | |
| SDK-10-02 | A `SessionStore` adapter mirrors transcripts to your own backend (object store, KV, database) so another host with a matching cwd can resume. | intro | MISSING | - | NO | Single offline VM. |
| SDK-10-03 | Reasons for a store: multi-host deployments, durability of ephemeral containers, compliance/audit (own retention, encryption, access control). | intro | PARTIAL | harness/config.py:130-137 (all state under `data_dir` on the VM disk) | NO | Durability is local disk only; retention is the real gap (SDK-10-34). |
| SDK-10-04 | Interface: required `append(key, entries)` and `load(key)`; optional `listSessions`, `listSessionSummaries`, `delete`, `listSubkeys` (Py: omit or raise NotImplementedError). | SessionStore interface | N/A | - | NO | SDK adapter API. |
| SDK-10-05 | `SessionKey` = `projectKey` (filesystem-safe cwd encoding) + `sessionId` (UUID) + optional `subpath` for a subagent transcript or sidecar file. | SessionStore interface | SAME | harness/subagents.py:59-60 (subagent id `<parent>-sub<kind><n>`), each with its own trajectory and state file | NO | Mapped: id suffix instead of subpath. |
| SDK-10-06 | Because the key encodes the cwd, resume/continue from the store from the same working directory; `CLAUDE_CODE_PROJECT_DIR_NAME` in a query's `env` keys by that name; standalone helpers read the process env, so set it there too (SDK ≥ 0.3.234). | SessionStore interface | N/A | - | NO | |
| SDK-10-07 | Treat `subpath` as an opaque suffix following the disk layout (e.g. `subagents/agent-<id>`); no subpath = main transcript. | SessionStore interface | N/A | - | NO | |
| SDK-10-08 | `append` is called after each batch is written locally; entries are JSON-safe objects, one per JSONL line. | method table | PARTIAL | harness/trajectory.py:23-27 (raw log: one line per event, written as it happens); harness/orchestrator.py:239, 247, 252 (the resumable state is saved only at run end, cancel or error) | ADOPT | A crash or restart in the middle of a long run loses that message's whole work from the resumable context (the log has it, the state does not). Save state after each step. |
| SDK-10-09 | `load` is called before spawn when `resume` is set or `continue` picks the newest store session; return null for an unknown session. | method table | SAME | harness/orchestrator.py:173-176 (`load_state` returns False when absent) | NO | |
| SDK-10-10 | Without `listSessions`, `continue: true` throws and `listSessions({sessionStore})` throws unless `listSessionSummaries` exists. | method table | N/A | - | NO | |
| SDK-10-11 | `listSessionSummaries` reads all session metadata in one call; maintain the summaries inside `append`; otherwise listing falls back to `listSessions` plus one `load` per session. | method table | PARTIAL | harness/api.py:275-284 with harness/trajectory.py:54-84 (each `GET /sessions` re-reads up to 100 whole trajectory files) | CHECK | Cost grows with log size; a small summary sidecar written at run end would match the pattern. |
| SDK-10-12 | `delete` of the main key must cascade to all subkeys and remove the summary entry; without `delete`, deletion is a no-op (fits append-only backends). | method table | MISSING | harness/api.py:438-458 (no session delete); subagent files are not linked to the parent | CHECK | Pair with retention (SDK-10-34). |
| SDK-10-13 | `listSubkeys` is used during resume to restore subagent transcripts; without it only the main transcript comes back. | method table / Subagent transcripts | PARTIAL | harness/subagents.py:78 (handles kept in `ctx.extra` only); harness/orchestrator.py:162-168 (not saved); harness/subagents.py:97-100 (unknown handle after restart) | ADOPT | Same fix as SDK-09-21: save `subagent_handles` in the state file. |
| SDK-10-14 | Summary `mtime` is the sidecar's storage write time and must share a clock with `listSessions` mtimes; `data` is opaque SDK state, stored verbatim. | SessionStore interface | N/A | - | NO | |
| SDK-10-15 | Build summaries with `foldSessionSummary`/`fold_session_summary` per batch inside `append`; skip subpath batches; stamp `mtime` at persist time; concurrent appends race, so serialize read-fold-write per session (transaction, compare-and-swap or lock). | SessionStore interface | PARTIAL | harness/api.py:96-106, 131, 160 (a second message to a busy session starts a second run on the same Orchestrator; only rewind refuses with 409, api.py:303-305); harness/orchestrator.py:162 (state written in place, not atomically) | ADOPT | Per-session serialisation: refuse (409) or queue a message while a run is in progress; write state to a temp file and `os.replace`. |
| SDK-10-16 | `InMemorySessionStore` ships for development and tests; a second query with the same store plus `resume` loads from the store. | Quick start | N/A | - | NO | |
| SDK-10-17 | Entries are opaque: persist in order, return them in the same order; `load` must return deep-equal entries (byte-equal not needed; key reordering is fine). | Write your own adapter | SAME | harness/orchestrator.py:162-169, 178-185 (JSON round trip) | NO | Image parts are deliberately stored as stubs (orchestrator.py:161). |
| SDK-10-18 | Reference adapters (S3: one part file per append; Redis: list per transcript + sorted index; Postgres: one row per entry ordered by insert key) live in the SDK repos, are not packages, and take a pre-configured client. | Reference implementations | N/A | - | NO | |
| SDK-10-19 | Validate an adapter with the shipped conformance suite (TS `shared/conformance.ts`; Py `claude_agent_sdk.testing.run_session_store_conformance`, needs pytest); the factory must give each contract fresh, isolated storage; optional-method tests skip. | Validate your adapter | PARTIAL | tests/test_claude_core.py:514-530 (state reload after rewind), tests/test_harness.py:625-640 (state saved on error) | NO | No round-trip test that every saved key (todos, files_read, skills_loaded, recent_files) survives a restart. |
| SDK-10-20 | Dual write: the subprocess always writes locally first, then the SDK forwards the same batch to `append`; the store mirrors, it does not replace. | Dual-write architecture | N/A | - | NO | |
| SDK-10-21 | Fresh session (or store empty): the local transcript outlives the run; a run resumed from the store deletes its local copy at the end, leaving the store as the only copy. | Dual-write architecture | N/A | - | NO | |
| SDK-10-22 | To leave no local transcript for a fresh session, point `CLAUDE_CONFIG_DIR` at a temp dir in `options.env`; in TS spread `process.env` because `env` replaces the subprocess environment. | Dual-write architecture | N/A | - | NO | |
| SDK-10-23 | If sign-in lives in the config dir (OAuth files, `apiKeyHelper` in user settings), copy those files into the temp dir or set `ANTHROPIC_API_KEY`, else the run fails with `Not logged in`. | Dual-write architecture | N/A | - | NO | Claude auth. |
| SDK-10-24 | The SDK throws at startup if a store is combined with `persistSession: false` (TS) or with file checkpointing (`enableFileCheckpointing` / `enable_file_checkpointing`), because checkpoint backups go only to local disk. | Dual-write architecture | N/A | - | NO | Records that file backups are never mirrored. |
| SDK-10-25 | With a store, `resume` asks the store for that ID and `continue` for the newest; the transcript is written into a temporary config dir used via `CLAUDE_CONFIG_DIR` and deleted at run end. | Resume from the store | N/A | - | NO | |
| SDK-10-26 | The temp dir is seeded from the real config: TS copies credentials, `.claude.json` and user `settings.json` minus `enabledPlugins`, `extraKnownMarketplaces`, its `additionalMarketplaces` alias and any `CLAUDE_CONFIG_DIR` in its `env` (alias stripped since 0.3.232; settings copied since 0.3.222); Py copies credentials and `.claude.json` only, so a user-settings `apiKeyHelper` fails, while managed/project settings still work. | Resume from the store | N/A | - | NO | |
| SDK-10-27 | Store has nothing: `resume` passes the ID through to the local transcript; TS `continue` starts a fresh session; Py `continue_conversation` continues the newest local session. | Resume from the store | SAME | harness/api.py:98-106 (unknown id: fresh session under that id) | NO | Matches TS behaviour; the client is not told it got a fresh session. |
| SDK-10-28 | A rejected `append` is retried up to 2 more times (3 in total) with short backoff; a timed-out call is not retried; after that the SDK logs, emits `{type: "system", subtype: "mirror_error"}`, drops the batch and continues. | Mirror writes are best-effort | PARTIAL | harness/orchestrator.py:170-171 (`save_state` swallows every error silently); harness/trajectory.py:25-27 (a write error propagates and stops the run) | ADOPT | Emit a `state_save_error` event instead of silence; never let a log write end a run. |
| SDK-10-29 | Retries can re-deliver entries, so dedupe by `entry.uuid` in `append`. | Mirror writes are best-effort | N/A | harness/trajectory.py:24 (records have no uuid; no retries) | NO | |
| SDK-10-30 | A store outage never interrupts the agent (local write first); watch `mirror_error` to detect loss; on a store-resumed run a dropped batch has no surviving copy. | Mirror writes are best-effort | N/A | - | NO | See SDK-10-28 for the harness analogue. |
| SDK-10-31 | `getSessionMessages` returns the post-compaction chain the agent would see on resume (e.g. 503 raw entries become 18 messages); for full raw history call `store.load(key)`. | getSessionMessages | PARTIAL | harness/orchestrator.py:156-169 (state = post-compaction chain), harness/api.py:349-354 (`GET /sessions/{id}` returns only the raw trajectory) | NO | Both copies exist; only the raw one is served. |
| SDK-10-32 | `forkSession` is not a byte copy: it rewrites every `sessionId` field and remaps message UUIDs, then appends under a new key; an adapter-level copy would keep the old ID. | forkSession | N/A | - | NO | Design note for SDK-09-09 if a fork is built. |
| SDK-10-33 | Subagent transcripts are mirrored under `subpath: "subagents/agent-<id>"`; `listSubagents` needs `listSubkeys`; `getSubagentMessages` falls back to the direct subpath. | Subagent transcripts | PARTIAL | harness/api.py:277 (subagent trajectories are listed mixed in with top-level chats) | NO | |
| SDK-10-34 | The SDK never deletes from a store; retention is the adapter's job (backend expiry, lifecycle rules or scheduled cleanup) per your compliance needs. | Retention | MISSING | harness/trajectory.py, harness/orchestrator.py:156-171, harness/memory.py:44-47, harness/workspace.py, harness/api.py:224-230 (nothing is ever deleted: trajectories, state, session notes, workspaces, uploads) | CHECK | Bank statements and their extracted text stay on disk forever. A scheduled clean-up job fits harness/queue.py. |
| SDK-10-35 | Local transcripts are swept separately by the `cleanupPeriodDays` setting; a store-resumed run leaves no local copy, so the store's retention is the only one. | Retention | MISSING | (as SDK-10-34) | CHECK | Claude Code has an age-based sweep; the harness has none. |
| SDK-10-36 | Functions that accept `sessionStore` (TS): query, startup, listSessions, getSessionInfo, getSessionMessages, renameSession, tagSession, deleteSession, forkSession, listSubagents, getSubagentMessages; Py: `session_store` option plus `*_from_store` / `*_via_store` functions; `startup()` has no Py equivalent; plain Py functions read local files. | Supported on | N/A | - | NO | API reference. |

## 11 Streaming Input (streaming vs single mode)
URL: https://code.claude.com/docs/en/agent-sdk/streaming-vs-single-mode.md | fetched: 2026-10-29 | raw: inv/raw/SDK/streaming-vs-single-mode.txt (266 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| Overview | 1 |
| Streaming Input Mode (Recommended) | 2 |
| Benefits | 5 |
| Implementation Example (streaming, incl. NOTE) | 5 |
| Single Message Input | 0 (one-line lead-in) |
| When to Use Single Message Input | 1 |
| Limitations | 2 |
| Implementation Example (single) | 1 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-11-01 | Two input modes: streaming input (persistent interactive session) and single message input (one-shot queries that use session state and resume). | Overview | SAME | harness/api.py:129-159 (chat stream, session kept), harness/api.py:398-408 (one-shot job) | NO | |
| SDK-11-02 | Streaming input is the preferred mode: full access to agent capabilities and rich interactive use. | Streaming Input Mode | SAME | harness/api.py:59 (long-lived orchestrators per session) | NO | |
| SDK-11-03 | In streaming mode the agent is a long-lived process that takes user input, handles interruptions, surfaces permission requests and manages the session. | Streaming Input Mode | SAME | harness/api.py:340-346 (stop), 145-146 (approval request shown in the stream), 202-211 (`POST /approve`) | NO | |
| SDK-11-04 | Benefit: images can be attached directly to messages for visual analysis. | Benefits | PARTIAL | harness/api.py:168-171 (`_content_text` keeps only text parts: an inline `image_url` part from an OpenAI client is silently dropped); harness/api.py:121-127 + harness/ingest.py:254-255 (images work only when uploaded through `/ingest` and passed as attachment hashes) | CHECK | At least tell the model "an image was attached but not received", or route inline images through ingest. |
| SDK-11-05 | Benefit: queued messages: several messages can be sent and are processed one after another, with the ability to interrupt. | Benefits | MISSING | harness/api.py:129-160 (a message sent during a run starts a second concurrent run on the same Orchestrator; nothing queues it) | ADOPT | Queue per session (or 409) so messages run in order; also fixes SDK-10-15. |
| SDK-11-06 | Benefit: full access to all tools and custom MCP servers for the whole session. | Benefits | PARTIAL | harness/tools/__init__.py:10-12 (all agent tools offered); no MCP client in harness/*.py | NO | MCP is out of scope here; see the MCP cluster. |
| SDK-11-07 | Benefit: real-time feedback: responses are seen as they are generated, not only the final result. | Benefits | SAME | harness/api.py:133-150 (content, tool start/end, plan, approvals streamed); harness/orchestrator.py:707-709 | NO | |
| SDK-11-08 | Benefit: context persists naturally across turns. | Benefits | SAME | harness/orchestrator.py:255-258 | NO | |
| SDK-11-09 | A user message is `{type: "user", message: {role: "user", content: str or blocks}, parent_tool_use_id: null}`; content may mix text and base64 image blocks (`media_type`, `data`). | Implementation Example | N/A | harness/api.py:86-88 (OpenAI message format instead) | NO | Wire format. |
| SDK-11-10 | Example settings: `maxTurns: 10` / `max_turns=10` with `allowedTools: ["Read", "Grep"]`. | Implementation Example | N/A | - | NO | Example values, not defaults. |
| SDK-11-11 | Py `receive_response()` ends at the first result message; read each reply with one `query()`/`receive_response()` pair per message (TS prints each reply as it completes). | Implementation Example | SAME | harness/api.py:147-151 (stream ends at the run's receipt) | NO | One response stream per user message. |
| SDK-11-12 | An image block with no `source` object is not an error: Claude Code sends a text note such as "[Image could not be processed: ...]" in its place and the session continues. | Implementation Example | PARTIAL | harness/orchestrator.py:300 (tool images without data are dropped silently, no note) | CHECK | Same pattern as SDK-11-04: say in text that an image was lost. |
| SDK-11-13 | If the message generator throws, TS ends with "Claude Code process aborted by user" (often after a long minified line), and Python logs at debug level and stalls silently; check the generator first. | Implementation Example NOTE | N/A | - | NO | SDK debugging tip. |
| SDK-11-14 | Use single message input for one-shot answers, no image attachments or mid-session control, and stateless environments such as a lambda. | When to Use | SAME | harness/api.py:398-408 (scheduled job: one run, then `close`) | NO | |
| SDK-11-15 | Single message input does not support direct image attachments, dynamic queueing, real-time interruption, or natural multi-turn conversation. | Limitations | N/A | - | NO | Describes the SDK mode. |
| SDK-11-16 | On an error result (e.g. `error_max_turns`) a single-message query() raises after yielding the final result, with the failure text; wrap the loop in try to continue. | Limitations / Example | SAME | harness/orchestrator.py:241-248 | NO | Same as SDK-09-15. |
| SDK-11-17 | A follow-up single-message query continues the conversation with `continue: true` / `continue_conversation=True` (example `maxTurns: 5`). | Implementation Example (single) | DIFFERENT | harness/api.py:89 | NO | Resume by id only (SDK-09-07). |

## 12 Handle approvals and user input
URL: https://code.claude.com/docs/en/agent-sdk/user-input.md | fetched: 2026-10-29 | raw: inv/raw/SDK/user-input.txt (829 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| Handle approvals and user input (intro) | 5 |
| Detect when Claude needs input (incl. WARNING) | 7 |
| Handle tool approval requests (args and input tables, y/n example) | 5 |
| Respond to tool requests (Approve, Approve with changes, Approve and remember, Reject, Suggest alternative, Redirect entirely) | 8 |
| Handle clarifying questions (TIP, steps 1-5) | 5 |
| Question format | 4 |
| Option previews (TypeScript) | 1 |
| Response format | 1 |
| Support free-text input | 1 |
| Complete example | 2 |
| Limitations | 2 |
| Other ways to get user input (intro) | 0 (lead-in) |
| Streaming input | 1 |
| Custom tools | 1 |
| Related resources | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-12-01 | Claude asks the user in two cases: permission to use a tool, and clarifying questions (AskUserQuestion); both go through one `canUseTool` callback that pauses execution until it returns. | intro | SAME | harness/approvals.py:66-88 (auto-gate), 90-111 (`confirm`), 113-136 (`ask`); harness/tools/user.py:72-150 (`ask_user`, `confirm_action`); harness/api.py:202-211 (one `/approve` endpoint) | NO | |
| SDK-12-02 | This pause differs from a normal turn end, where Claude finishes and waits for the next message. | intro | SAME | harness/orchestrator.py:581-592 (awaited inside the step) | NO | |
| SDK-12-03 | For questions Claude writes the questions and options; the app only shows them and returns the picks; the app cannot add its own questions to this flow (ask separately in app logic). | intro | SAME | harness/tools/user.py:92-135 | NO | |
| SDK-12-04 | The callback may stay pending indefinitely; execution stays paused until it returns. | intro | DIFFERENT | harness/approvals.py:59 (`timeout_s=600`), 104-106 (timeout = denied), 129-132 (timeout = no answer); harness/tools/user.py:21 (`NO_ANSWER`: proceed with an assumption) | CHECK | A 10-minute limit suits headless runs; in the chat UI a user who steps away comes back to a denied action or an assumed answer. Make the timeout a setting (longer or none for the UI). |
| SDK-12-05 | If the user may take longer than the process can live, a `PreToolUse` hook returns `defer` instead of waiting, so the process can exit and resume later from the persisted session. | intro | MISSING | harness/approvals.py:62 (pending questions live only in memory); harness/orchestrator.py:239-252 (state saved only at run end) | CHECK | A restart while a question is open loses the question and the run. Needs SDK-10-08 first. |
| SDK-12-06 | Pass `canUseTool` (`can_use_tool`) in the options; it receives the tool name and input. | Detect | SAME | harness/approvals.py:66 (`needs_approval(tool_name, args)`), harness/orchestrator.py:581 | NO | |
| SDK-12-07 | Case 1: the callback fires for a tool not auto-approved by a permission rule or mode (check `tool_name`, e.g. "Bash", "Write"). | Detect | SAME | harness/approvals.py:66-88 (only bash commands in the `require_approval_for` categories ask); harness/prompts.py:75-79 (writes in /work are reversible, no ask) | NO | Mapped to category rules. |
| SDK-12-08 | Case 2: Claude calls AskUserQuestion; with a custom `tools` array AskUserQuestion must be listed or Claude cannot ask (default: available). | Detect / Handle clarifying questions step 1 | SAME | harness/tools/__init__.py:10 (`ask_user` in `AGENT_TOOLS`); harness/orchestrator.py:281-285 (allowlist) | NO | |
| SDK-12-09 | The callback never fires for auto-approved tools: any earlier approval (allow rule, `acceptEdits`, `bypassPermissions`) resolves the call first; a tool listed bare in `allowed_tools` reaches the callback only if the flow routes back to a prompt (ask rule, `plan` mode). | Detect WARNING | SAME | harness/approvals.py:93-95 (`auto_allow` approves without asking) | NO | |
| SDK-12-10 | For logic that must apply to every tool call, use a `PreToolUse` hook: it runs before the rest of the permission flow and can allow, deny or modify the request. | Detect WARNING | PARTIAL | harness/orchestrator.py:575-579 (PreToolUse runs before the approval gate at 581); harness/hooks.py:358-361, 432-436 (block/deny and additionalContext only) | CHECK | A hook cannot rewrite the tool input (`updatedInput`) or pre-allow; see the hooks cluster. |
| SDK-12-11 | An allow rule does not pre-approve the actions that no mode auto-approves. | Detect WARNING | SAME | harness/approvals.py:26-42, 45-48, 93-95 (`always_ask` asked even in `auto_allow`); harness/config.py:240 | NO | |
| SDK-12-12 | Use the `PermissionRequest` hook to send outside notifications (Slack, email, push) while Claude waits for approval. | Detect | PARTIAL | harness/approvals.py:102, 127-128 (`approval_request` event on the bus only); harness/hooks.py:20 (command hooks: PreToolUse, PostToolUse, Stop only) | NO | |
| SDK-12-13 | In some configurations (e.g. `dontAsk` mode) Claude Code does not call the callback; the permissions page says what happens to the call. | Handle tool approval requests | SAME | harness/approvals.py:96-98 (`deny_all` denies without asking) | NO | |
| SDK-12-14 | Callback arguments: `toolName`, `input` (tool-specific parameters), `options`/`context` with optional `suggestions` (`PermissionUpdate` entries) and a cancel signal (TS `AbortSignal`; Py field reserved). | Handle tool approval requests | PARTIAL | harness/orchestrator.py:584 (`confirm(session_id, why, args JSON cut to 500 chars)`); harness/api.py:340-346 (cancel reaches the waiting future through task cancel) | NO | No suggestions (see SDK-12-21). |
| SDK-12-15 | Show the tool input to the user so they can decide; common fields: Bash `command`, `description`, `timeout`; Write `file_path`, `content`; Edit `file_path`, `old_string`, `new_string`; Read `file_path`, `offset`, `limit`. | Handle tool approval requests | PARTIAL | harness/approvals.py:72, 80-87 (action = category + first 120 chars of the command); harness/tools/shell.py:28-37 (bash has no `description` field, so the user sees only the raw command) | CHECK | Claude's Bash carries a plain-words `description` the prompt can show; tools cluster decides. |
| SDK-12-16 | The y/n example treats any input other than `y` as a denial. | Handle tool approval requests | SAME | harness/approvals.py:51-55 (`_approved`: only True or an explicit yes word); tests/test_harness.py:660 | NO | |
| SDK-12-17 | A richer UI can let the user modify the request, give feedback or redirect Claude. | Handle tool approval requests | PARTIAL | harness/api.py:202-211 (`/approve` takes only `approved` or `answer`); ui/index.html:79-82 (Allow / Deny buttons) | NO | Detail in SDK-12-19/-20/-21. |
| SDK-12-18 | Two response types: Allow (`PermissionResultAllow(updated_input=...)` / `{behavior: "allow", updatedInput}`) and Deny (`PermissionResultDeny(message=...)` / `{behavior: "deny", message}`); Allow runs the original input unless a modified one is returned (before v2.1.207 an Allow without `updatedInput` was rejected). | Respond to tool requests | PARTIAL | harness/approvals.py:90-111 (returns a bool only); harness/orchestrator.py:612 (always runs the original arguments) | NO | |
| SDK-12-19 | Deny with a message explaining why; Claude sees it and may adjust its approach. "Suggest alternative" = deny with guidance (e.g. compress instead of delete). | Respond / Reject / Suggest alternative | PARTIAL | harness/orchestrator.py:589 (fixed text "[denied by user] ..."); harness/tools/user.py:150 (fixed text); harness/api.py:202-211 (no reason field) | ADOPT | Accept an optional `message` in `/approve` and append it to the denial result. Small change, big help to the model. |
| SDK-12-20 | Approve with changes: modify the input before it runs (sanitise paths, add limits, scope access); Claude sees the result but is not told of the change. | Approve with changes | MISSING | harness/orchestrator.py:612 | NO | No current UI need; the sandbox already scopes paths. |
| SDK-12-21 | Approve and remember: echo one of the ready-made `suggestions` back in `updatedPermissions`; a `localSettings` suggestion writes the rule to `.claude/settings.local.json` so later sessions skip the prompt. | Approve and remember | MISSING | harness/approvals.py:66-111 (every matching command asks each time; no allow-list memory) | CHECK | An "always allow for this chat" choice would cut repeated prompts (e.g. many `rm` of temp files). |
| SDK-12-22 | TS: skip the always-allow choice when the request carries `suppressAlwaysAllowRule: true` (SDK ≥ 0.3.268; Py context lacks it); the Py example needs `claude-agent-sdk` ≥ 0.1.80. | Approve and remember | N/A | - | NO | Version detail. |
| SDK-12-23 | Approve: pass the input through unchanged and the tool runs exactly as requested. | Approve | SAME | harness/orchestrator.py:581-612 | NO | |
| SDK-12-24 | Reject: block and say why; Claude may try a different approach. | Reject | SAME | harness/orchestrator.py:586-592; harness/prompts.py:78-79 (do not seek another way to do the same denied thing) | NO | Harness adds Claude Code auto-mode guidance against workarounds. |
| SDK-12-25 | Redirect entirely: send a new instruction through streaming input; it bypasses the pending tool request. | Redirect entirely | PARTIAL | harness/api.py:340-346 (Stop, then send a new message) | CHECK | No way to inject a new instruction into a running run; see SDK-11-05. |
| SDK-12-26 | Claude calls AskUserQuestion when a task has several valid approaches; the input is multiple-choice. | Handle clarifying questions | SAME | harness/tools/user.py:72-78 (use only when the choice changes the result) | NO | |
| SDK-12-27 | Clarifying questions are common in `plan` mode, where Claude explores and gathers requirements before proposing a plan. | Handle clarifying questions TIP | PARTIAL | harness/orchestrator.py:234-235, 438-445 (`plan_preview`, off in config.ui.yaml:40-45) | NO | Plan mode belongs to the permissions cluster. |
| SDK-12-28 | Route by tool name: if `toolName == "AskUserQuestion"` collect answers, else handle as approval. | step 2 | SAME | harness/approvals.py:102 vs 127-128 (`kind: confirm` vs `kind: question`); ui/index.html:80-81 | NO | |
| SDK-12-29 | Input: a `questions` array; each has `question`, `header`, `options`, `multiSelect`. | step 3 / Question format | SAME | harness/tools/user.py:79-91 | NO | |
| SDK-12-30 | Each option has `label` and `description`. | Question format | PARTIAL | harness/tools/user.py:25-35 (code accepts `{label, description}`), 81 and 88 (schema advertises options as plain strings, so the model never sends descriptions) | ADOPT | Change the schema items to `{label, description}`; the code already handles it. |
| SDK-12-31 | `header` is a short label, max 12 characters. | Question format | SAME | harness/tools/user.py:20, 59 | NO | |
| SDK-12-32 | `options` holds 2-4 choices; `multiSelect: true` allows several picks. | Question format | PARTIAL | harness/tools/user.py:38-40 (2-4 enforced), 57-58 (multi_select passed on); ui/index.html:80 (bundled UI sends one option per click, ignores multi_select) | NO | The live chat UI follows docs/16; the bundled UI is a dev panel. |
| SDK-12-33 | Collect answers in your own UI (terminal, web form, mobile dialog). | step 4 | SAME | harness/approvals.py:127-128 (event), ui/index.html:79-89 | NO | |
| SDK-12-34 | Return `answers` keyed by question text with the chosen `label` as value; multi-select = array of labels or ", "-joined; free text = the user's text; always pass the original `questions` back. | step 5 / Response format | SAME | harness/tools/user.py:44-47, 114-135 (answer text, lists joined with "; ", per-question lines) | NO | Mapped to a text tool result. |
| SDK-12-35 | TS option previews: `toolConfig.askUserQuestion.previewFormat` unset (no `preview`), `"markdown"` (ASCII art, fenced code) or `"html"` (styled `<div>`; `<script>`, `<style>`, `<!DOCTYPE>` rejected); one format for the session; Claude adds previews only where a visual comparison helps; check for undefined. | Option previews | MISSING | harness/tools/user.py:79-91 | NO | Nice-to-have for layout choices; not needed now. |
| SDK-12-36 | Optional `response` = a free reply the user typed instead of answering (dismissed card); Claude then gets "The user responded: ..." instead of the answer list. Set it only for that case. | Response format | PARTIAL | harness/tools/user.py:50-52, 117-121 (any typed text is accepted and marked "own words") | NO | |
| SDK-12-37 | Free text: show an extra "Other" choice after Claude's options; use the typed text as the answer, not the word "Other". | Support free-text input | SAME | harness/tools/user.py:22, 34-35 (model-written "Other" dropped; implicit), 120-121; ui/index.html:80 (text box) | NO | |
| SDK-12-38 | Questions let Claude match the user's preferences instead of guessing; the example accepts option numbers (comma-separated for multi) or free text and maps numbers to labels. | Complete example | SAME | harness/tools/user.py:72-78 | NO | |
| SDK-12-39 | Python needs a dummy `PreToolUse` hook (returns `continue_: True`) plus a streaming prompt to keep the stream open for `can_use_tool`. | Complete example / approval example | N/A | - | NO | Python SDK workaround. |
| SDK-12-40 | AskUserQuestion is not available in subagents spawned through the Agent tool. | Limitations | SAME | harness/subagents.py:33-37 (subagent tool lists have no `ask_user`) | NO | Bash approvals inside a subagent still reach the user (subagents.py:65). |
| SDK-12-41 | Each AskUserQuestion call has 1-4 questions with 2-4 options each. | Limitations | SAME | harness/tools/user.py:19, 38-40, 106-107 | NO | |
| SDK-12-42 | Streaming input: interrupt mid-task, add context without being asked, send follow-ups during long operations; ideal for chat UIs. | Streaming input | PARTIAL | harness/api.py:340-346 (stop only) | CHECK | Same gap as SDK-11-05 / SDK-12-25. |
| SDK-12-43 | Custom tools for structured input (forms, wizards), external approval systems and domain-specific interactions; more control, more work. | Custom tools | SAME | harness/tools/user.py:138-150 (`confirm_action` is such a tool) | NO | |

## 13 Stream responses in real-time
URL: https://code.claude.com/docs/en/agent-sdk/streaming-output.md | fetched: 2026-10-29 | raw: inv/raw/SDK/streaming-output.txt (332 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| Stream responses in real-time (intro, TIP) | 2 |
| Enable streaming output | 2 |
| StreamEvent reference (incl. event table) | 4 |
| Message flow | 3 |
| Handle a stream that's cut off | 4 |
| Stream tool calls | 1 |
| Build a streaming UI | 1 |
| Known limitations | 1 |
| Next steps | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-13-01 | By default the SDK yields one complete `AssistantMessage` per non-empty content block (text or tool call) after the block is done; partial streaming gives incremental updates. | intro | SAME | harness/llm.py:249-321 (token stream always on), harness/orchestrator.py:692-713, harness/api.py:135-140 | NO | Harness always streams text; tool calls appear when they start running. |
| SDK-13-02 | Output streaming (tokens) is separate from input modes; the CLI can also stream (headless). | intro TIP | N/A | - | NO | Cross-reference. |
| SDK-13-03 | Enable with `include_partial_messages` / `includePartialMessages: true`; you then also get `StreamEvent` messages with raw API events beside `AssistantMessage` and `ResultMessage`. | Enable streaming output | SAME | harness/api.py:85, 129 (`stream: true` per request) | NO | Mapped to OpenAI `stream`. |
| SDK-13-04 | Client code: check the message type for `StreamEvent`, read its `event.type`, take text from `content_block_delta` events whose `delta.type` is `text_delta`. | Enable streaming output | SAME | harness/api.py:135-136 (`content` events become `delta.content`), 137-148 (tool steps as `reasoning_content`) | NO | Mapped. |
| SDK-13-05 | The wrapper type is Py `StreamEvent` (from `claude_agent_sdk.types`) / TS `SDKPartialAssistantMessage` with `type: 'stream_event'`; it carries raw events, not accumulated text, so the client accumulates deltas. | StreamEvent reference | SAME | harness/api.py:179-182 (raw delta chunks) | NO | |
| SDK-13-06 | `parent_tool_use_id` is always null on stream events: token deltas are sent for the main session only, not for subagents; attribute subagent output with complete messages, which carry `parent_tool_use_id`. | StreamEvent reference | PARTIAL | harness/subagents.py:63-67 (`stream_content=False`, own session id `<parent>-sub...`); harness/api.py:133 (the chat stream subscribes to the parent id only) | CHECK | Parent stream shows only `run_subagent` start/end; the subagent's own tool steps are visible only on `/events/<sub-id>`. A parent-tagged step event would let the UI show subagent progress. |
| SDK-13-07 | Claude Code sets `user_message_uuid` on a turn's first non-ping stream event and again when the message being answered changes (TS only). | StreamEvent reference | PARTIAL | harness/api.py:335 and harness/workspace.py:62-77 (user messages are numbered per session, no id in the stream) | NO | |
| SDK-13-08 | Raw event types: `message_start`, `content_block_start` (text or tool use), `content_block_delta`, `content_block_stop`, `message_delta` (stop reason, usage), `message_stop`. | StreamEvent reference | N/A | harness/api.py:157-158 (OpenAI equivalent: final chunk with `finish_reason: stop`, then `[DONE]`) | NO | Wire format. |
| SDK-13-09 | One `AssistantMessage` per completed non-empty block, each with only its block; blocks of one response share the message id (`message.message.id` TS / `message.message_id` Py); with partials on, the AssistantMessage arrives before that block's `content_block_stop`. | Message flow | N/A | - | NO | SDK message model. |
| SDK-13-10 | Order: message_start, block start, deltas, AssistantMessage, block stop (per block), message_delta, message_stop, tool runs, next turn's events, then ResultMessage last. | Message flow | SAME | harness/api.py:133-158 (content and tool steps in order; receipt, then stop chunk and `[DONE]` last) | NO | |
| SDK-13-11 | Without partials you get every type but StreamEvent: `SystemMessage` (init), `AssistantMessage`, `ResultMessage`, and a compact-boundary message when history was compacted (TS `SDKCompactBoundaryMessage`, Py `SystemMessage` subtype `compact_boundary`). | Message flow | PARTIAL | harness/orchestrator.py:152-153 (`session_start`), 484-486 (`compaction` event), 659-660 (`final`, `receipt`); harness/api.py:133-150 (the chat stream drops `compaction`, `session_start`, `rewind`) | NO | Visible on `/events/{sid}`; not in the chat stream. |
| SDK-13-12 | A stream cut mid-message still ends with that message's `message_stop` before the turn ends; causes: interrupted turn, dropped connection, fallback to non-streaming. | Handle a stream that's cut off | PARTIAL | harness/api.py:150-158 (after the receipt `await run_task` re-raises on error, so the client gets no stop chunk and no `[DONE]`); harness/orchestrator.py:241-248; harness/orchestrator.py:238-240 (on Stop the run saves state and re-raises without emitting `final` or `receipt`, so the `gen()` loop at api.py:133 keeps waiting on the bus and the chat stream never ends server-side) | ADOPT | Catch the run error and the cancel in `gen()`, send the error or "stopped" text, then the stop chunk and `[DONE]`, so the UI never stays "in progress". Not tested live; read from the code. |
| SDK-13-13 | `content_block_stop` arrives for the open block unless it is a tool call; if `message_stop` comes while a tool call's block is still open, treat that call's input as incomplete. | Handle a stream that's cut off | PARTIAL | harness/llm.py:266-268 (an empty read ends the stream like a normal end), 311-312 and 315-318 (tool calls parsed even with no `finish_reason`), 99-120 (cut JSON becomes `{"_raw": ...}`); harness/orchestrator.py:503-515 (only `finish_reason == "length"` is treated as a cut) | ADOPT | A dropped connection is taken as a finished reply: half text is shown as the final answer, or a tool runs with broken arguments. Treat a missing `finish_reason` as a cut (retry, or the F guard). |
| SDK-13-14 | `message_delta` arrives on an interrupt but can be missing after a dropped connection or non-streaming fallback; do not wait for it on a cut message. | Handle a stream that's cut off | SAME | harness/llm.py:285-290 (usage read when present, default 0) | NO | |
| SDK-13-15 | Before Claude Code v2.1.290 a cut stream could end without `message_stop` and leave a reply shown as in progress; TS SDK ≥ 0.3.290 and Py ≥ 0.2.164 bundle the fix; update if a reply stays in progress. | Handle a stream that's cut off | N/A | - | NO | Version note; the harness analogue is SDK-13-12. |
| SDK-13-16 | Tool calls stream too: `content_block_start` (tool begins, name), `content_block_delta` with `input_json_delta` (`partial_json` chunks to accumulate), `content_block_stop` (call complete). | Stream tool calls | PARTIAL | harness/llm.py:301-310 (argument chunks are buffered, not forwarded), 315-318 (`tool_call` events only after the stream); harness/orchestrator.py:296 (`tool_start` when it runs) | NO | A long `write` shows nothing until the model finishes writing it; low priority. |
| SDK-13-17 | A streaming UI shows a status like `[Using Read...]` while a tool runs, streams text otherwise, and marks the tool done; fits chat UIs with multi-step progress. | Build a streaming UI | SAME | harness/api.py:137-140 ("⚙ name(args)" then "↳ result" lines) | NO | |
| SDK-13-18 | With partials on, structured output streams as unvalidated `input_json_delta` chunks of a tool call; only the validated result reaches `ResultMessage.structured_output`. | Known limitations | N/A | - | NO | No structured output in the harness (see source 14). |

## 14 Get structured output from agents
URL: https://code.claude.com/docs/en/agent-sdk/structured-outputs.md | fetched: 2026-10-29 | raw: inv/raw/SDK/structured-outputs.txt (486 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| Get structured output from agents (intro) | 3 |
| Why structured outputs? | 1 |
| Quick start | 2 |
| Type-safe schemas with Zod and Pydantic | 2 |
| Output format configuration | 4 |
| Example: TODO tracking agent | 2 |
| Recognize the StructuredOutput tool call | 4 |
| Error handling (incl. subtype table, tips) | 6 |
| Related resources | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-14-01 | Structured outputs: you define the exact data shape (JSON Schema); the agent may use any tools first and still returns validated JSON matching the schema at the end. | intro | MISSING | harness/api.py:81-90 (request fields read: model, messages, stream, session_id, effort, web, attachments; `response_format` is ignored); harness/llm.py:133-179 (no `response_format` / guided decoding sent) | CHECK | The endpoint is "OpenAI-compatible" yet drops `response_format`; API callers (bench adapters, LibreChat agents) get free text. |
| SDK-14-02 | The SDK validates the output against the schema and re-prompts on mismatch; if no attempt validates within the retry limit, the result is an error, not data. | intro | MISSING | harness/orchestrator.py:519-534 (final = whatever text the model gave) | CHECK | Pattern to copy: validate, feed the error back as a tool error, cap retries, then fail. |
| SDK-14-03 | For full type safety define the schema with Zod (TS) or Pydantic (Py) and parse the result into typed objects. | intro | N/A | - | NO | Client-side library choice. |
| SDK-14-04 | Free text suits chat but not program use; structured output gives typed data for app logic, databases and UI (recipe example: no parsing of "15 minutes"). | Why structured outputs? | N/A | - | NO | Motivation. |
| SDK-14-05 | Pass the schema as `outputFormat` / `output_format` = `{type: "json_schema", schema}`; the final result message then has a `structured_output` field with the validated data. | Quick start | MISSING | harness/orchestrator.py:80-93 (`RunResult` has no structured field); harness/api.py:163-165 | CHECK | |
| SDK-14-06 | A single-shot query() throws after yielding an error result such as `error_max_structured_output_retries`; catch it. | Quick start | N/A | - | NO | Same pattern as SDK-09-15. |
| SDK-14-07 | Schemas are validated as JSON Schema draft-07; schemas declaring a newer draft are rejected; Zod defaults to 2020-12, so convert with `target: "draft-7"`. | Type-safe schemas | N/A | - | NO | Record for a future implementation. |
| SDK-14-08 | Pydantic: build the schema with `.model_json_schema()` and parse with `model_validate`; Zod: `z.toJSONSchema(...)` and `safeParse`. | Type-safe schemas | N/A | - | NO | |
| SDK-14-09 | `outputFormat` has `type: "json_schema"` and `schema` (a JSON Schema object). | Output format configuration | MISSING | (as SDK-14-05) | CHECK | |
| SDK-14-10 | Supported: all basic types (object, array, string, number, boolean, null), `enum`, `const`, `required`, nested objects, `$ref` definitions; limits are listed on the API structured-outputs page. | Output format configuration | N/A | - | NO | vLLM guided decoding has its own support list. |
| SDK-14-11 | An invalid JSON Schema fails the run at startup with an error naming the problem (before v2.1.205 it was silently ignored and plain text came back). | Output format configuration | N/A | - | NO | Lesson for a future implementation: fail loudly on a bad schema. |
| SDK-14-12 | The `format` keyword (e.g. `"format": "email"`) is accepted as an annotation and not enforced (before v2.1.205 any `format` made the schema invalid). | Output format configuration | N/A | - | NO | |
| SDK-14-13 | Structured output works with multi-step tool use: the agent chooses tools itself (Grep, then Bash for git blame) and combines results into one structured reply. | Example: TODO tracking | N/A | - | NO | Depends on SDK-14-01. |
| SDK-14-14 | Make fields optional when the data may be unavailable (author, date); the agent fills what it finds and omits the rest. | Example: TODO tracking | N/A | - | NO | Schema design tip (see SDK-14-24). |
| SDK-14-15 | With `outputFormat` set, Claude Code adds a tool named `StructuredOutput` (listed in the init message's `tools`); the agent calls it to return its answer: a `tool_use` whose input is the object, then a `tool_result` "Structured output provided successfully". | Recognize the StructuredOutput tool call | MISSING | harness/tools/__init__.py:10-12 | CHECK | Implementation route: a final-answer tool with the caller's schema as its input schema. |
| SDK-14-16 | On a schema mismatch the `tool_result` has `is_error: true` and the agent calls `StructuredOutput` again, so one query can hold several calls. | Recognize the StructuredOutput tool call | MISSING | - | CHECK | |
| SDK-14-17 | Read validated data from `structured_output` on the result message, not from a `tool_use` block. | Recognize the StructuredOutput tool call | N/A | - | NO | Client rule. |
| SDK-14-18 | UIs and logs should hide `StructuredOutput` calls (a mechanism, not a step the agent chose); match tool results to them by `tool_use_id`. | Recognize the StructuredOutput tool call | N/A | - | NO | Applies once SDK-14-15 exists. |
| SDK-14-19 | Failure causes: schema too complex, ambiguous task, retry limit hit while fixing validation errors; also a model fallback can retract a finished output mid-stream with no retry replacing it; check the `errors` list on the error result to tell causes apart. | Error handling | N/A | - | NO | |
| SDK-14-20 | Subtypes: `success` (generated and validated) and `error_max_structured_output_retries` (no valid output after several attempts, or a retraction with no successful retry). | Error handling | N/A | harness/orchestrator.py:87 (`stopped_by` values) | NO | |
| SDK-14-21 | A result with subtype `success` but no `structured_output` (run ended without producing one) must also be treated as a failure; succeed only when both hold. | Error handling | N/A | - | NO | Client rule for a future feature. |
| SDK-14-22 | Tip: keep schemas focused; deep nesting with many required fields is harder to satisfy; start simple. | Error handling tips | N/A | - | NO | |
| SDK-14-23 | Tip: match the schema to the task: make fields optional when the task may lack the information. | Error handling tips | N/A | - | NO | |
| SDK-14-24 | Tip: use clear prompts; ambiguity makes the expected output unclear. | Error handling tips | N/A | - | NO | |

## 15 Give Claude custom tools
URL: https://code.claude.com/docs/en/agent-sdk/custom-tools.md | fetched: 2026-10-29 | raw: inv/raw/SDK/custom-tools.txt (920 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| Give Claude custom tools (intro) | 1 |
| Quick reference | 0 (summary table of the sections below; each row is counted in its section) |
| Create a custom tool | 6 |
| Weather tool example | 2 |
| Make a parameter optional | 2 |
| Call a custom tool | 4 |
| Add more tools | 4 |
| Add tool annotations | 6 |
| Control tool access | 0 (intro pointer to the two subsections) |
| Configure allowed tools | 6 |
| Require approval for specific tools | 6 |
| Handle errors | 6 |
| Return images and resources | 3 |
| Images | 3 |
| Resources | 4 |
| Return structured data | 3 |
| Example: unit converter | 4 |
| Next steps | 2 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-15-01 | Custom tools are your own functions Claude can call; the SDK exposes them through an in-process MCP server. | intro | SAME | harness/tools/base.py:159-166 (in-process `default_registry` + `@tool` decorator) | NO | Native registry instead of MCP; same effect. |
| SDK-15-02 | A tool has four parts: unique name, description, input schema, async handler. | Create | SAME | harness/tools/base.py:27-31 (`Tool(name, description, parameters, run)`) | NO | |
| SDK-15-03 | Claude reads the description to decide when to call the tool, so the description must say what it does. | Create | SAME | harness/subagents.py:129-138; harness/tools/skill.py:11-14 (when-to-use + when-not wording) | NO | |
| SDK-15-04 | Give each field its own description (`.describe()` / `Annotated[...]`) that Claude sees. | Create | SAME | harness/subagents.py:140,143; harness/tools/skill.py:15 | NO | |
| SDK-15-05 | A full JSON Schema dict is accepted when enums, ranges, optional or nested fields are needed. | Create | SAME | harness/subagents.py:139-144 (JSON Schema with enum, default) | NO | |
| SDK-15-06 | Handler returns `content` (required array of text/image/audio/resource/resource_link blocks), optional `structuredContent`, optional `isError`. | Create | PARTIAL | harness/tools/base.py:31,84 (handler returns a string); images via `ctx.extra["attach_images"]` harness/tools/docs.py:135-140, harness/orchestrator.py:43,299 | NO | Text + images only; no audio/resource blocks, no separate error flag (see SDK-15-30). |
| SDK-15-07 | The SDK MCP server runs in-process in your application, not as a separate process. | Create | SAME | harness/tools/base.py:70-88 | NO | |
| SDK-15-08 | Tool names are short snake_case identifiers (`get_temperature`). | Weather example | SAME | harness/tools/__init__.py:10-12 (`load_skill`, `todo_write`, `run_subagent` ...) | NO | |
| SDK-15-09 | What the handler returns in `content` is exactly what Claude sees as the tool result. | Weather example | SAME | harness/tools/base.py:84; harness/orchestrator.py:298 | NO | Plus the shared output cap, base.py:125-156. |
| SDK-15-10 | Optional parameter: leave it out of `required` (or `.optional()`) and apply the default in the handler. | Optional | SAME | harness/subagents.py:94-95 (handler defaults), :141-144 (`required: ["kind","task"]`) | NO | |
| SDK-15-11 | Python dict schema makes every key required; use JSON Schema or TypedDict for optional keys. | Optional | N/A | - | NO | Python SDK API detail; harness writes JSON Schema directly. |
| SDK-15-12 | Register the server via `mcpServers`; the tool's full name is `mcp__{server_name}__{tool_name}` where server_name is the `mcpServers` key. | Call | N/A | `grep -ri mcp harness` finds nothing | NO | Harness has no MCP client; tool names are flat. See SDK-16 for whether MCP is wanted. |
| SDK-15-13 | Characters such as `.` or spaces in the server key become `_` in the tool name. | Call | N/A | - | NO | No MCP. |
| SDK-15-14 | List a tool in `allowedTools` so it runs without a permission prompt. | Call | PARTIAL | harness/approvals.py:66-71 (approval decided by command category, not by a per-tool allow list); harness/config.py:238-240 | NO | Harness asks per action category (delete/send/network), not per tool name; fits a chat UI. |
| SDK-15-15 | The `result` message with subtype `success` is the final message after all tool calls. | Call | SAME | harness/orchestrator.py:251-253 (final + receipt); events `final` in harness/orchestrator.py:245 | NO | |
| SDK-15-16 | A server holds many tools; `mcp__server__*` wildcard allows all of a server's tools. | Add more tools | N/A | - | NO | No MCP. |
| SDK-15-17 | Tool search is on by default and defers SDK MCP tools: Claude sees names in a compact list and loads schemas on demand. | Add more tools | MISSING | harness/tools/base.py:59-61, harness/orchestrator.py:499 (every offered schema sent every call) | NO | 15 tools (harness/tools/__init__.py:10-12); see SDK-17 thresholds. |
| SDK-15-18 | With tool search off, every tool schema costs context on every turn. | Add more tools | SAME | harness/orchestrator.py:499 | NO | Accepted cost at 15 tools. |
| SDK-15-19 | `alwaysLoad: true` keeps a tool's full schema in the initial prompt even with tool search on. | Add more tools | N/A | - | NO | No deferral exists. |
| SDK-15-20 | `readOnlyHint` (default false): the tool does not modify its environment; it controls whether the tool may run in parallel with other read-only tools. | Annotations | SAME | harness/tools/base.py:33 (`read_only: bool = False`); harness/orchestrator.py:287-289,544,594-597; config.ui.yaml:29 | NO | |
| SDK-15-21 | `destructiveHint` (default true): the tool may make destructive updates. | Annotations | PARTIAL | harness/tools/base.py:32 (`requires_approval` flag exists but no tool sets it: grep `requires_approval=True` finds none); destructive actions are caught per bash command, harness/approvals.py:66-71 | NO | Category-based gate covers it. |
| SDK-15-22 | `idempotentHint` (default false) and `openWorldHint` (default true) are informational only. | Annotations | MISSING | - | NO | Informational; no behaviour attached. |
| SDK-15-23 | Annotations are metadata, not enforcement; keep each one accurate to what the handler does. | Annotations | SAME | read_only set only on read/grep/glob/view_pages/load_skill/todo_write/check_page/web_fetch: harness/tools/fs.py:205,411,500; docs.py:448; skill.py:27; todo.py:30; browser.py:35; web.py:396 | NO | All of these leave /work unchanged. |
| SDK-15-24 | Passing annotations: 5th argument of `tool()` (TS) or `annotations=` keyword (Python); all hints are Booleans. | Annotations | N/A | - | NO | SDK API shape. |
| SDK-15-25 | Read-only tools marked so Claude can batch them with other read-only calls. | Annotations | SAME | harness/prompts.py:15-18 (PARALLEL_TOOLS_RULE tells the model) | NO | |
| SDK-15-26 | Two layers: availability (tool in context or not) and permission (call approved or not). `tools` and bare-name disallow change availability; `allowedTools` and scoped disallow change permission. | Configure allowed tools | SAME | availability: harness/tools/base.py:35,59-61, harness/orchestrator.py:281-285; permission: harness/approvals.py:59-96 | NO | |
| SDK-15-27 | `tools: [...]` keeps only the listed built-ins; `tools: []` removes all built-ins (MCP tools unaffected). | Configure allowed tools | SAME | harness/orchestrator.py:111,499 (`tool_allowlist`); harness/subagents.py:63 (`default_registry.subset(...)`) | NO | |
| SDK-15-28 | Tools not in `allowedTools` stay available and go through the permission flow. | Configure allowed tools | SAME | harness/approvals.py:66-96 | NO | |
| SDK-15-29 | A bare name in `disallowedTools` removes the tool from context; a scoped rule (`Bash(rm *)`) keeps it visible and denies only matching calls. | Configure allowed tools | SAME | harness/approvals.py:33-71 (scoped by command category); removal via allowlist harness/subagents.py:36-37 | NO | |
| SDK-15-30 | To remove a tool entirely, omit it or bare-name disallow it: a visible-but-denied tool makes Claude waste a turn trying it. | Configure allowed tools | PARTIAL | harness/tools/web.py:45-46,53-54 (`web_fetch` is offered whenever `web.fetch_enabled`, then refuses with WEB_OFF when the message has Web off); subagents add it only when Web is on: harness/subagents.py:38,44-48 | CHECK | Main agent sees web_fetch with Web off (kept for a static prefix-cache tool list?). Measure wasted calls before changing; prefix-cache cost vs wasted turn. |
| SDK-15-31 | Naming a task-tracking tool in `allowedTools` also opts the session into task tracking. | Configure allowed tools | N/A | - | NO | Claude Code opt-in detail; harness todo_write is always offered (harness/tools/__init__.py:10). |
| SDK-15-32 | `permission_policy: always_ask` makes `allowedTools` stop approving the tool, so calls reach `canUseTool`. | Require approval | SAME | harness/config.py:240 (`gates.always_ask`), harness/approvals.py:90-96 (asked even in auto_allow) | NO | |
| SDK-15-33 | `always_deny` denies every call to the tool (a plugin mod can still approve it). | Require approval | PARTIAL | harness/approvals.py:96 (`deny_all` mode is global, not per tool) | NO | Per-tool removal is done by the allowlist instead. |
| SDK-15-34 | `permission_policy` is TypeScript-only, needs Agent SDK v0.3.301+, and goes in a `tools` array on the config object `createSdkMcpServer()` returns. | Require approval | N/A | - | NO | SDK API detail. |
| SDK-15-35 | In `auto` or `plan` mode set `destructiveHint: true` explicitly so always_ask calls still reach the callback; otherwise the auto-mode classifier may approve some. | Require approval | N/A | - | NO | No auto-mode classifier; harness/approvals.py:93 always routes always_ask to the user. |
| SDK-15-36 | An unset `destructiveHint` counts as false for always_ask calls (not the usual default true). | Require approval | N/A | - | NO | Same reason. |
| SDK-15-37 | Example: the callback logs the approval request and returns allow with the (possibly updated) input. | Require approval | PARTIAL | harness/approvals.py:90-111 (yes/no only; no updated input) | NO | |
| SDK-15-38 | A handler error never stops the agent loop; the SDK MCP server catches uncaught exceptions and returns them as error results. | Handle errors | SAME | harness/tools/base.py:85-88 ("tools never crash the loop") | NO | |
| SDK-15-39 | An uncaught exception reaches Claude as the raw exception message. | Handle errors | SAME | harness/tools/base.py:88 (`[error] {name} failed: {Type}: {e}`) | NO | Adds tool name and type. |
| SDK-15-40 | Catch errors and return `isError: true` with a composed message that adds context: which request failed, what to try instead. | Handle errors | SAME | harness/tools/base.py:73 (lists available tools), :107 (lists the folder); harness/subagents.py:100,103,107; harness/tools/web.py:45,370 | NO | Error flag is the `[error]` prefix (read by harness/hooks.py:255,269,296). |
| SDK-15-41 | After an error result Claude can retry, try another tool, or explain the failure. | Handle errors | SAME | harness/prompts.py:58-59,125 (ERROR_NOTE), harness/hooks.py:296 | NO | |
| SDK-15-42 | Return a non-200 HTTP status as an error result rather than as data. | Handle errors | SAME | harness/tools/web.py:369-370 | NO | |
| SDK-15-43 | Mark failures as errors so they are not read as odd-looking data. | Handle errors | PARTIAL | `[error]` text prefix only: harness/tools/base.py:73,86,88 | NO | OpenAI-format tool messages have no is_error field on vLLM; the prefix is the equivalent. |
| SDK-15-44 | Tool result `content` can mix text, image, audio, resource and resource_link blocks. | Return images and resources | PARTIAL | harness/orchestrator.py:299 (text + images) | NO | |
| SDK-15-45 | Audio blocks: TS saves them to disk and Claude gets the path; Python drops them with a warning. | Return images and resources | N/A | - | NO | No audio tools. |
| SDK-15-46 | A resource_link block reaches Claude as text with the link's name, URI and description. | Return images and resources | N/A | - | NO | No resource links. |
| SDK-15-47 | Image block: base64 bytes inline, no URL field; fetch and encode an image that lives at a URL. | Images | SAME | harness/tools/docs.py:73-76,135-140 | NO | |
| SDK-15-48 | PNG, JPEG, GIF and WebP reach Claude as vision input; any other image type is saved to disk and Claude gets its path. | Images | DIFFERENT | harness/tools/docs.py:149-175 (non-PNG/JPEG converted to JPEG before attaching) | NO | Conversion keeps it visible to the VLM; fine. |
| SDK-15-49 | `data` is raw base64 with no `data:image/...;base64,` prefix; `mimeType` is required. | Images | DIFFERENT | harness/tools/docs.py:76 (data URL), :89-95 (mime detected) | NO | OpenAI/vLLM image_url format needs the data URL. |
| SDK-15-50 | Resource block: `resource.uri` (any scheme) identifies content carried in `text` or `blob` (not both); `mimeType` optional. | Resources | MISSING | - | NO | No consumer for embedded resources. |
| SDK-15-51 | Use resource blocks for generated files or external records. | Resources | DIFFERENT | harness/tools/base.py:137-146 (large output saved under /spill and referenced by path) | NO | Files in /work + paths play this role. |
| SDK-15-52 | The SDK never reads the resource URI; it is a label. | Resources | N/A | - | NO | |
| SDK-15-53 | Python SDK drops binary (`blob`) resources with a warning. | Resources | N/A | - | NO | |
| SDK-15-54 | `structuredContent` is an optional JSON object returned beside `content` for exact machine-readable fields. | Structured data | MISSING | - | NO | Tools return text; JSON in text where needed. |
| SDK-15-55 | When `structuredContent` is set, Claude gets the JSON plus image/resource blocks, and text blocks are not forwarded. | Structured data | N/A | - | NO | |
| SDK-15-56 | Python `@tool` forwards only `content` and `is_error`; use a standalone MCP server for structuredContent in Python. | Structured data | N/A | - | NO | |
| SDK-15-57 | Constrain a parameter to fixed values with an enum schema. | Unit converter | SAME | harness/subagents.py:139,142; harness/tools/skill.py:22 (load_skill name is an enum of real skills) | NO | |
| SDK-15-58 | Unsupported input: return isError so Claude tells the user what went wrong instead of treating it as a result. | Unit converter | SAME | harness/tools/skill.py:33 (unknown skill lists available); harness/tools/web.py:78,407 | NO | |
| SDK-15-59 | A single-shot `query()` raises after yielding an error result; catch it and continue with the next prompt. | Unit converter | SAME | harness/orchestrator.py:241-248 (error still ends with final + receipt + saved state); eval/runner.py:101 | NO | |
| SDK-15-60 | Inspect assistant `tool_use` blocks to see whether Claude used the tool or answered from knowledge. | Unit converter | SAME | harness/orchestrator.py:296 (`tool_start` events), trajectory records | NO | |
| SDK-15-61 | One server may mix many kinds of tools (database, API gateway, image renderer). | Next steps | SAME | harness/tools/__init__.py:8-12 | NO | |
| SDK-15-62 | When a server grows to dozens of tools, use tool search to defer them. | Next steps | N/A | harness/tools/__init__.py:10-12 (15 tools) | NO | Re-check if MCP or many skills-as-tools arrive. |

## 16 Connect to external tools with MCP
URL: https://code.claude.com/docs/en/agent-sdk/mcp.md | fetched: 2026-10-29 | raw: inv/raw/SDK/mcp.txt (906 lines) | method: curl-md

Harness baseline for this source: there is no MCP client anywhere in the harness (`grep -ri mcp harness/` returns nothing). Tools are native Python functions in one in-process registry (harness/tools/base.py:159-166, harness/tools/__init__.py:8-12). Rules that only describe how the SDK talks to MCP servers are N/A while that stays so; SDK-16-01 carries the one adoption question.

### Section ledger
| Section heading | rules |
|---|---|
| Connect to external tools with MCP (intro + note) | 3 |
| Quickstart | 1 |
| Add an MCP server | 1 |
| Add a server in code | 1 |
| Add a server from a config file | 2 |
| Connection timing | 6 |
| Named servers | 2 |
| Set the first-turn wait yourself | 4 |
| Make startup wait for servers | 3 |
| Allow MCP tools | 1 |
| Tool naming convention | 3 |
| Auto-approve with allowedTools | 3 |
| Discover available tools | 3 |
| Transport types | 1 |
| stdio servers | 1 |
| HTTP/SSE servers | 2 |
| SDK MCP servers | 2 |
| MCP tool search | 2 |
| Authentication | 1 |
| Pass credentials via environment variables | 2 |
| HTTP headers for remote servers | 1 |
| OAuth2 authentication | 4 |
| Examples | 0 (heading only) |
| List issues from a repository | 2 |
| Query a database | 2 |
| Error handling | 6 |
| Troubleshooting | 0 (heading only) |
| Server shows "failed" status | 2 |
| Tools not being called | 1 |
| A tool is missing from an SDK MCP server | 2 |
| Connection timeouts | 3 |
| Tool output exceeds maximum allowed tokens | 3 |
| Related resources | 0 (links) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-16-01 | MCP is the open standard for connecting the agent to external tools/data without writing custom tool code. | intro | MISSING | no MCP code in harness/ | CHECK | Only worth it if the owner wants third-party tool servers; offline chat + benchmarks run on native tools. Size: client, naming, permission rules, timeouts. |
| SDK-16-02 | MCP servers can be local processes (stdio), HTTP/SSE endpoints, or in-process SDK servers. | intro | N/A | - | NO | Depends on SDK-16-01. |
| SDK-16-03 | CLI-wide MCP installs use Claude Code scopes; this page covers per-query SDK config. | intro note | N/A | - | NO | Claude Code CLI config. |
| SDK-16-04 | Wildcard `mcp__<server>__*` in allowedTools permits all tools of one server. | Quickstart | N/A | - | NO | No MCP. |
| SDK-16-05 | Servers are configured in code (`mcpServers`) or in `.mcp.json` loaded through settingSources. | Add an MCP server | N/A | - | NO | |
| SDK-16-06 | A stdio server in code is `command` + `args`. | Add in code | N/A | - | NO | |
| SDK-16-07 | `.mcp.json` at the project root loads when the `project` setting source is on (on for default `query()` options). | Config file | N/A | - | NO | |
| SDK-16-08 | If you set settingSources explicitly, include `"project"` or `.mcp.json` is not loaded. | Config file | N/A | - | NO | |
| SDK-16-09 | Servers start connecting at session start; the init message is sent when the first-turn wait ends. | Connection timing | N/A | - | NO | |
| SDK-16-10 | With `permissionPromptToolName` set, the first turn always waits for that tool's server up to `MCP_TIMEOUT`. | Connection timing | N/A | - | NO | |
| SDK-16-11 | stdio server, or HTTP/SSE without a cached tool list, delays the first turn until it connects, up to `MCP_TIMEOUT` (30 s default); at the deadline the connection fails. | Connection timing | N/A | - | NO | |
| SDK-16-12 | A remote server with a cached tool list (MCP discovery cache on) does not delay the first turn; it connects on its first tool call with its own timeout. | Connection timing | N/A | - | NO | |
| SDK-16-13 | An in-process SDK server delays the first turn until it connects and lists tools, up to `MCP_TIMEOUT` per connect attempt. | Connection timing | N/A | - | NO | |
| SDK-16-14 | Pending settings-file/plugin servers: first turn waits up to MCP_TIMEOUT if options.mcpServers has a stdio/HTTP/SSE server; else up to 2 s for all via a gateway with ENABLE_TOOL_SEARCH unset; else with tool search on (default) 2 s only for alwaysLoad or named servers, the rest connect in background; else (tool search off, including ToolSearch disallowed) 2 s for all. | Connection timing | N/A | - | NO | |
| SDK-16-15 | A server is "named" when any of its tools appears in allowedTools or a `permissions.allow` rule, or an `mcp_tool` hook on a listed event calls it. | Named servers | N/A | - | NO | |
| SDK-16-16 | Before v2.1.284 naming a server did not change the first-turn wait. | Named servers | N/A | - | NO | |
| SDK-16-17 | `CLAUDE_CODE_MCP_STARTUP_WAIT_MS` (e.g. "5000") sets the first-turn wait for pending settings/plugin servers whether or not tool search is on, and replaces MCP_TIMEOUT for options.mcpServers stdio/HTTP/SSE servers. | First-turn wait | N/A | - | NO | |
| SDK-16-18 | Waits that apply whatever the value (even 0): permissionPromptToolName server (MCP_TIMEOUT), SDK server (MCP_TIMEOUT per attempt), still-connecting named server (at least 2 s; a value below 2000 does not shorten it). | First-turn wait | N/A | - | NO | |
| SDK-16-19 | Value `0` skips the wait for every other server; servers still pending keep connecting in the background. | First-turn wait | N/A | - | NO | |
| SDK-16-20 | `CLAUDE_CODE_MCP_STARTUP_WAIT_MS` needs Claude Code v2.1.274+. | First-turn wait | N/A | - | NO | |
| SDK-16-21 | `MCP_CONNECTION_NONBLOCKING=0`: startup waits for the whole connection batch, up to 5 s by default (`MCP_CONNECT_TIMEOUT_MS` changes the cap); pending ones continue in background. | Startup wait | N/A | - | NO | |
| SDK-16-22 | `alwaysLoad: true` on a server: startup waits up to the same cap so the first turn has its tools at full schema, exempt from tool-search deferral; a cached remote server supplies them without connecting. | Startup wait | N/A | - | NO | |
| SDK-16-23 | The init message reports each server's status as of the moment it is sent. | Startup wait | N/A | - | NO | |
| SDK-16-24 | MCP tools need explicit permission; without it Claude sees them but cannot call them. | Allow MCP tools | N/A | - | NO | |
| SDK-16-25 | MCP tool full name is `mcp__<server-name>__<tool-name>`; server-name is the registration key. | Naming | N/A | - | NO | |
| SDK-16-26 | `.` and spaces in the server name become `_` (`my.server` gives `mcp__my_server__list_issues`). | Naming | N/A | - | NO | |
| SDK-16-27 | Use full names in allowedTools and MCP permission rules; plugin-provided servers use a plugin-scoped name starting `plugin_`. | Naming | N/A | - | NO | |
| SDK-16-28 | allowedTools can list a whole server (`mcp__github__*`) or single tools (`mcp__db__query`). | Auto-approve | N/A | - | NO | |
| SDK-16-29 | Prefer allowedTools over permission modes for MCP: `acceptEdits` does not approve MCP tools (only edits and filesystem Bash); `bypassPermissions` approves them but turns off most other safety prompts. | Auto-approve | PARTIAL | harness/approvals.py:5,59-60 (`auto_allow` is dev/eval only), :90-96 | NO | Same narrowest-grant principle in the harness's own modes. |
| SDK-16-30 | A wildcard in allowedTools grants exactly one server and nothing more. | Auto-approve | N/A | - | NO | |
| SDK-16-31 | Discover a server's tools in the `tools` array of the `system`/`init` message (MCP names start `mcp__`). | Discover | PARTIAL | harness/orchestrator.py:152-153 (`session_start` event carries effort/workdir/sandbox, not the tool list) | NO | UI does not need it. |
| SDK-16-32 | The init `tools` array lists tools of servers connected within the first-turn wait plus cached ones; others are absent. | Discover | N/A | - | NO | |
| SDK-16-33 | You can also ask Claude to list a server's tools. | Discover | N/A | - | NO | |
| SDK-16-34 | Pick the transport from the server docs: a command means stdio, a URL means HTTP/SSE, your own code means an SDK server. | Transport types | N/A | - | NO | |
| SDK-16-35 | stdio = local process over stdin/stdout, for servers on the same machine. | stdio | N/A | - | NO | |
| SDK-16-36 | HTTP/SSE for cloud/remote servers: pass `url` (+ `headers`); `type: "sse"` for SSE. | HTTP/SSE | N/A | - | NO | |
| SDK-16-37 | Streamable HTTP uses `type: "http"`; JSON configs accept `"streamable-http"` as an alias, but code must use `"http"`. | HTTP/SSE | N/A | - | NO | |
| SDK-16-38 | SDK MCP servers define tools in application code (see custom tools). | SDK MCP servers | SAME | harness/tools/base.py:159-166 | NO | Native equivalent. |
| SDK-16-39 | An SDK server registered by an `initialize` control request starts connecting as soon as it is processed. | SDK MCP servers | N/A | - | NO | |
| SDK-16-40 | Many MCP tools can fill much of the context; tool search withholds definitions and loads only the ones needed each turn. | MCP tool search | MISSING | harness/orchestrator.py:499 | NO | 15 tools; see SDK-17. |
| SDK-16-41 | Tool search is enabled by default. | MCP tool search | MISSING | - | NO | See SDK-17. |
| SDK-16-42 | Most servers need auth; pass credentials through env vars in server config, never in prompts. | Authentication | SAME (principle) | harness/config.py:290-312 (secrets such as ARCNAVE_API_TOKEN from env); harness/tools/web.py:83 (web_fetch refuses credentials in URLs) | NO | Secrets stay out of the model context. |
| SDK-16-43 | Use the server `env` field for keys/tokens of a stdio server. | Env credentials | N/A | - | NO | |
| SDK-16-44 | `${VAR}` in `.mcp.json` expands env vars at runtime. | Env credentials | N/A | - | NO | |
| SDK-16-45 | HTTP/SSE servers take auth headers in config (`Authorization: Bearer ${API_TOKEN}`). | HTTP headers | N/A | - | NO | |
| SDK-16-46 | The SDK never opens a browser or runs an interactive OAuth flow. | OAuth2 | N/A | - | NO | |
| SDK-16-47 | Auth challenge with no token: status `needs-auth` (no usable sign-in; pass a header token or sign in interactively first) or `failed` with error starting "Couldn't read the stored credentials" / "A request to MCP server" (credential store unreadable). Before v2.1.307 a locked Mac keychain gave needs-auth. | OAuth2 | N/A | - | NO | |
| SDK-16-48 | Either way the run continues without that server's tools; init may still show `pending`; poll `mcpServerStatus()` / `get_mcp_status()` to confirm. | OAuth2 | SAME (principle) | harness/tools/base.py:35,59-61 (`available()` hides a tool whose backend is missing, e.g. check_page with no browser python, harness/tools/browser.py:35) | NO | Run continues without the unusable tool. |
| SDK-16-49 | Run OAuth in your own app and pass the access token in `headers`. | OAuth2 | N/A | - | NO | |
| SDK-16-50 | Log the init `mcp_servers` statuses and `tool_use` blocks named `mcp__...` to verify connection and calls. | List issues | PARTIAL | harness/orchestrator.py:296 (`tool_start` events), harness/trajectory.py | NO | |
| SDK-16-51 | If a server is `failed`/`needs-auth`, do not trust the result: Claude may have fallen back to built-in tools. | List issues | N/A | - | NO | |
| SDK-16-52 | A tool that runs whatever the agent emits (e.g. `execute_sql`) must be restricted at the server (DBHub `readonly = true` rejects INSERT/UPDATE/DELETE/DDL) so a write is impossible even if emitted. | Query a database | SAME (principle) | harness/subagents.py:27-37 (checker gets only read tools); harness/config.py:46-52 (bwrap sandbox, limits); harness/sandbox.py | NO | Enforced outside the model, not by prompt. |
| SDK-16-53 | Keep connection strings out of config files: resolve `${DATABASE_URL}` from the environment. | Query a database | SAME (principle) | harness/config.py:290-312 | NO | |
| SDK-16-54 | MCP connections can fail: not installed, bad credentials, unreachable. | Error handling | N/A | - | NO | |
| SDK-16-55 | `system`/`init` at the start of each query reports each server's status: `pending`, `connected`, `failed`, `needs-auth`, `disabled`. | Error handling | N/A | - | NO | |
| SDK-16-56 | `pending` alone is not a failure: not connected yet, served from cache, or deadline expired (pending or failed by timing). | Error handling | N/A | - | NO | |
| SDK-16-57 | Detect unusable servers by `failed` or `needs-auth`; check result subtype `error_during_execution`. | Error handling | N/A | - | NO | |
| SDK-16-58 | MCP connect failures do not throw; a failure to start or reach the Claude Code process yields no result message. | Error handling | N/A | - | NO | |
| SDK-16-59 | A remote server dropping mid-session goes back to `pending` while reconnecting; after 5 failed reconnects it is `failed` (or `needs-auth`); failed HTTP/SSE keeps retrying in background; manual retry via `reconnectMcpServer()` / `reconnect_mcp_server()`. | Error handling | N/A | - | NO | |
| SDK-16-60 | For a `failed` server read the init message; refresh statuses later with `mcpServerStatus()` / `get_mcp_status()`. | Server failed | N/A | - | NO | |
| SDK-16-61 | Common causes: missing env vars, server not installed (npx package, Node on PATH), bad connection string, network/firewall. | Server failed | N/A | - | NO | |
| SDK-16-62 | Claude sees tools but does not use them: check the allowedTools permission. | Tools not called | N/A | - | NO | |
| SDK-16-63 | TS SDK server leaves out a tool whose schema cannot convert to JSON Schema and emits process warning `CLAUDE_SDK_MCP_TOOL_SCHEMA_UNCONVERTIBLE`. | Tool missing | N/A | - | NO | |
| SDK-16-64 | Before TS SDK v0.3.286 one bad schema silently failed the whole server's listing. | Tool missing | SAME (principle) | harness/tools/base.py:37-42,59-61 (schemas built per tool) | NO | |
| SDK-16-65 | MCP connections time out after 30 s by default; raise with `MCP_TIMEOUT` (ms); slow servers: lighter server, pre-warm, read server logs. | Connection timeouts | N/A | - | NO | |
| SDK-16-66 | `MCP_TOOL_TIMEOUT` limits how long a running tool call may take. | Connection timeouts | SAME | harness/config.py:49 (sandbox.timeout_s 120); harness/tools/shell.py:30,42 (bash timeout, max 600 s, then moved to background); harness/config.py:227 (web 300 s); harness/config.py:192 (browser 90 s) | NO | Each tool has its own deadline. |
| SDK-16-67 | TS: `timeout` on `createSdkMcpServer()` sets the tool-call limit for one SDK server. | Connection timeouts | N/A | - | NO | |
| SDK-16-68 | As in Claude Code: a successful non-image tool result over 25,000 tokens is saved to a file and replaced by an error message naming the path, so the agent reads it in portions. | Output limit | PARTIAL | harness/tools/base.py:125-156 (over the cap, full text to /spill/<session>/<n>-<tool>.txt, model gets head + tail + path); cap 8,000 tokens harness/config.py:93; read/view_pages 25,000 in config.ui.yaml:30 | NO | Lower cap and head+tail kept: deliberate for the 27B model's context. |
| SDK-16-69 | `MAX_MCP_OUTPUT_TOKENS` changes the token limit. | Output limit | SAME | harness/config.py:93 (`budget.tool_output_max_tokens`) | NO | |
| SDK-16-70 | Unless the tool declares `anthropic/maxResultSizeChars`, a successful text result over 50,000 characters is saved to a file whatever the token limit. | Output limit | PARTIAL | harness/tools/base.py:131-136 (token cap only, no separate char cap) | NO | Token estimate covers it. |

## 17 Scale to many tools with tool search
URL: https://code.claude.com/docs/en/agent-sdk/tool-search.md | fetched: 2026-10-29 | raw: inv/raw/SDK/tool-search.txt (170 lines) | method: curl-md

Harness baseline: 15 tools are registered (harness/tools/__init__.py:10-12), and every offered schema is sent on every model call (harness/tools/base.py:59-61, harness/orchestrator.py:499). There is no deferral and no search tool. Skills already use the same idea one level up: a name+description catalog in the system prompt and the full body on demand (harness/prompts.py:160-166, harness/tools/skill.py:1-4).

### Section ledger
| Section heading | rules |
|---|---|
| Scale to many tools with tool search (intro) | 3 |
| How tool search works | 5 |
| (note) Microsoft Foundry on Azure | 1 |
| Configure tool search | 3 |
| (note) gateway | 1 |
| ENABLE_TOOL_SEARCH values table | 5 |
| (paragraph) CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS / HIPAA | 2 |
| (paragraph) what counts toward the threshold | 3 |
| (paragraph + example) setting the env option | 3 |
| Optimize tool discovery | 3 |
| Limits | 3 |
| Related documentation | 0 (links) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-17-01 | Tool search lets the agent work with hundreds or thousands of tools by searching a catalog and loading only what it needs instead of loading every definition upfront. | intro | MISSING | harness/orchestrator.py:499 | NO | 15 tools; not needed at this size (SDK-17-05). |
| SDK-17-02 | Context cost: 50 tools can use 10-20K tokens of definitions. | intro | SAME (aware) | harness/tools/__init__.py:10-12 (15 tools) | NO | Re-measure if the tool list grows. |
| SDK-17-03 | Tool-selection accuracy degrades with more than 30-50 tools loaded at once. | intro | SAME | 15 tools offered (harness/tools/__init__.py:10-12); subagents get smaller subsets (harness/subagents.py:33-37) | NO | Keep the core set small (also the Perplexity "small core tool set" note in harness/tools/__init__.py:1). |
| SDK-17-04 | Active tool search withholds definitions; the agent gets a summary of available tools and searches when it needs a capability not yet loaded. | How it works | DIFFERENT | skills use this pattern: harness/prompts.py:160-166 (catalog), harness/tools/skill.py:27-50 (load on demand) | NO | Same progressive-disclosure idea applied to skills rather than tools. |
| SDK-17-05 | Up to 5 most relevant tools load per search by default and stay available on later turns until the SDK compacts the messages where they were discovered; after that the agent searches again. | How it works | N/A | - | NO | No deferral. Analogue: loaded skill bodies are protected from masking, harness/context.py:26,196,230. |
| SDK-17-06 | Each search costs one extra round-trip; for large sets this is repaid by smaller context every turn. | How it works | N/A | - | NO | |
| SDK-17-07 | With fewer than about 10 tools whose definitions fit comfortably, loading all upfront is usually faster. | How it works | SAME | harness/orchestrator.py:499 | NO | 15 tools is near this line; upfront is the right call. |
| SDK-17-08 | Underlying mechanism is the API tool search tool. | How it works | N/A | - | NO | Claude API feature. |
| SDK-17-09 | Microsoft Foundry on Azure rejects tool search server-side; the SDK detects that and loads definitions upfront; ENABLE_TOOL_SEARCH cannot override. | note | N/A | - | NO | Provider-specific. |
| SDK-17-10 | Tool search is on by default; models on the SDK's unsupported list load definitions upfront, with no override. | Configure | N/A | - | NO | |
| SDK-17-11 | Google Cloud Agent Platform: on by default for Claude Opus 4.5, Sonnet 4.5, Haiku 4.5 and later; earlier models load upfront (serving stack rejects the beta header), no override. | Configure | N/A | - | NO | |
| SDK-17-12 | Before Claude Code v2.1.221 tool search was off for all Agent Platform models unless ENABLE_TOOL_SEARCH was set. | Configure | N/A | - | NO | |
| SDK-17-13 | Tool search is on by default behind an `ANTHROPIC_BASE_URL` gateway; before v2.1.304 it was off there unless ENABLE_TOOL_SEARCH was `true`, `auto` or `auto:N`. | note | N/A | - | NO | |
| SDK-17-14 | `ENABLE_TOOL_SEARCH` unset: on, definitions deferred; falls back to upfront on models earlier than Opus 4 / Sonnet 4, earlier Agent Platform models, and Foundry on Azure. | ENABLE_TOOL_SEARCH | N/A | - | NO | |
| SDK-17-15 | `true`: on, with the same fallbacks. | ENABLE_TOOL_SEARCH | N/A | - | NO | |
| SDK-17-16 | `auto`: off (upfront) until deferrable definitions reach 10% of the model's context window, then on, and it can stay on in that conversation even if they later drop below 10%. | ENABLE_TOOL_SEARCH | N/A | - | CHECK | The one threshold worth copying if tools ever grow (e.g. MCP, SDK-16-01): defer only above 10% of window. |
| SDK-17-17 | `auto:N`: same with a custom percentage (`auto:5` = 5%); lower activates sooner. | ENABLE_TOOL_SEARCH | N/A | - | NO | |
| SDK-17-18 | `false`: off; all definitions load on every turn. | ENABLE_TOOL_SEARCH | SAME | harness/orchestrator.py:499 | NO | Harness behaves as `false`. |
| SDK-17-19 | `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS` keeps tool search off and ENABLE_TOOL_SEARCH cannot override it; from v2.1.227 managed settings can keep it on under this variable. | DISABLE_EXPERIMENTAL_BETAS | N/A | - | NO | |
| SDK-17-20 | In a session with the HIPAA configuration tool search is off and nothing turns it back on. | DISABLE_EXPERIMENTAL_BETAS | N/A | - | NO | |
| SDK-17-21 | Tool search applies to all registered tools, remote MCP and custom SDK MCP alike. | Threshold | N/A | - | NO | |
| SDK-17-22 | `auto` counts every deferrable definition toward one combined threshold: each non-`alwaysLoad` MCP tool from any server plus built-in tools that load on demand. | Threshold | N/A | - | NO | |
| SDK-17-23 | Core built-ins such as Bash, Read and Edit always load upfront and do not count; a plugin mod can defer a tool or load it upfront. | Threshold | SAME (principle) | harness/tools/__init__.py:10 (bash, read, write, edit, grep, glob always offered) | NO | |
| SDK-17-24 | Set ENABLE_TOOL_SEARCH via the `env` option of `query()`. | env option | N/A | - | NO | |
| SDK-17-25 | TS `env` replaces the subprocess environment (spread `...process.env`); Python `env` merges on top of the inherited one. | env option | N/A | - | NO | SDK API detail. |
| SDK-17-26 | A single-shot `query()` raises after an error result; wrap in try and check the result `subtype` (e.g. `error_during_execution`) to see why. | env option | SAME | harness/orchestrator.py:241-248 (error recorded as `stopped_by="error"` with message, final + receipt still emitted) | NO | |
| SDK-17-27 | Search matches against tool names and descriptions: descriptive names (`search_slack_messages`) surface for more requests than terse ones (`query_slack`). | Optimize discovery | SAME | harness/tools/__init__.py:10-12 (`view_pages`, `load_skill`, `todo_write`, `run_subagent`, `wide_research`, `check_page`, `web_fetch`) | NO | Helps selection even without search. |
| SDK-17-28 | Descriptions with specific keywords match more queries than generic ones. | Optimize discovery | SAME | harness/tools/skill.py:11-14; harness/subagents.py:129-138,145-149 | NO | |
| SDK-17-29 | Add a system-prompt section listing the tool categories available to search, via the `claude_code` preset with `append` (adds to the preset, does not replace it). | Optimize discovery | SAME (analogue) | harness/prompts.py:160-166 (skills catalog appended to the system prompt, harness/context.py:91-95) | NO | |
| SDK-17-30 | Catalog limit: 10,000 tools. | Limits | N/A | - | NO | |
| SDK-17-31 | Each search returns up to 5 most relevant tools by default. | Limits | N/A | - | NO | |
| SDK-17-32 | Model support: Opus 4, Sonnet 4, Haiku 4.5 and later (Opus 4.5 / Sonnet 4.5 / Haiku 4.5+ on Agent Platform); earlier models load upfront. | Limits | N/A | - | NO | Claude model list. |

## 18 Subagents in the SDK
URL: https://code.claude.com/docs/en/agent-sdk/subagents.md | fetched: 2026-10-29 | raw: inv/raw/SDK/subagents.txt (750 lines) | method: curl-md

Harness baseline: subagents are the tools `run_subagent` and `wide_research` (harness/subagents.py:128-156). Each run builds a fresh `Orchestrator` with its own system prompt from `SUBAGENT_PROMPTS` (harness/subagents.py:21-31), a tool subset per kind (:33-48), the same LLM, skills registry, approvals gate and sandbox (:62-66), in the shared /work folder. Depth is capped at one layer (:53-55), the count per message comes from the effort profile (:104-108, harness/config.py:120-125).

### Section ledger
| Section heading | rules |
|---|---|
| Subagents in the SDK (intro) | 1 |
| Overview | 3 |
| Benefits of using subagents | 4 |
| Create subagents / Programmatic definition (recommended) | 2 |
| AgentDefinition configuration | 13 |
| Choose whether Claude waits for subagents | 3 |
| Filesystem-based definition (alternative) | 3 |
| What subagents inherit | 10 |
| (note) parent summarises; output scanning | 6 |
| (paragraph) API errors in subagents | 1 |
| Invoke subagents / Automatic invocation | 2 |
| Explicit invocation | 1 |
| Forked subagents | 2 |
| Dynamic agent configuration | 2 |
| Detect subagent invocation | 4 |
| Resume subagents | 8 |
| Tool restrictions | 3 |
| Common tool combinations | 1 |
| Cap subagent depth, concurrency, and spend | 8 |
| Run Opus 5 with subagents | 4 |
| Scale up with dynamic workflows | 2 |
| Troubleshooting / Claude not delegating to subagents | 2 |
| Filesystem-based agents not loading | 6 |
| Related documentation | 0 (links) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-18-01 | Subagents are separate agent instances the main agent spawns for focused subtasks: to isolate context, run analyses in parallel, and apply specialised instructions without growing the main prompt. | intro | SAME | harness/subagents.py:1-9,51-66 | NO | |
| SDK-18-02 | Three ways to create subagents: programmatic `agents` option, markdown files in `.claude/agents/`, and the built-in `general-purpose` agent. | Overview | PARTIAL | kinds are hard-coded: harness/subagents.py:21-37; `general` kind exists :25 | NO | No file-defined agents (SDK-18-25). |
| SDK-18-03 | The programmatic approach is the recommended one for SDK apps. | Overview | SAME | harness/subagents.py:21-37 | NO | |
| SDK-18-04 | Claude can invoke `general-purpose` at any time via the Agent tool with nothing defined. | Overview | SAME | harness/subagents.py:25,36-37 (`general` uses the main SYSTEM prompt and SUB_TOOLS) | NO | |
| SDK-18-05 | Claude invokes subagents through the `Agent` tool. | Programmatic | SAME | harness/subagents.py:129 (`run_subagent`) | NO | |
| SDK-18-06 | Context isolation: each subagent has its own conversation, fresh unless it is a fork; intermediate tool calls stay inside; only its final message returns; the parent gets a concise summary, not every file read. | Benefits | SAME | harness/subagents.py:62-66 (new Orchestrator), :72 (asks for a 3-line summary), :83 (`r.final[:1500]` returned) | NO | |
| SDK-18-07 | Parallelisation: several subagents run concurrently, so independent subtasks take the time of the slowest. | Benefits | PARTIAL | wide_research runs in parallel: harness/subagents.py:118-124 (semaphore min(4, allowed)); run_subagent is not read-only, so two calls in one turn run in sequence: harness/subagents.py:144 (no read_only), harness/orchestrator.py:594 | CHECK | Parallel only for same-question research fan-out; independent run_subagent calls (e.g. two checkers) serialise. Test before enabling: shared /work writes. |
| SDK-18-08 | Specialised instructions: each subagent can carry its own tailored system prompt. | Benefits | SAME | harness/subagents.py:21-31,64 | NO | |
| SDK-18-09 | Tool restrictions: a subagent can be limited to specific tools (e.g. reviewer with Read and Grep only) so it can analyse but never modify. | Benefits | SAME | harness/subagents.py:26-34,36-37 (checker: read, grep, glob, view_pages, load_skill) | NO | |
| SDK-18-10 | To confirm delegation happened (rather than a direct answer), detect the invocation. | Programmatic | PARTIAL | harness/orchestrator.py:296 (`tool_start` with name run_subagent); subagent runs under its own session id harness/subagents.py:60 | NO | |
| SDK-18-11 | `description` (required): plain-language statement of when to use the agent. | AgentDefinition | PARTIAL | one combined description: harness/subagents.py:129-138 lists kinds with a few words each | NO | Fine at 5 kinds. |
| SDK-18-12 | `prompt` (required): the agent's system prompt (role and behaviour). | AgentDefinition | SAME | harness/subagents.py:21-31,64 | NO | research/coding/asset prompts are one line each and say nothing about /work/docs layout, page files or citing; general gets the full SYSTEM. |
| SDK-18-13 | `tools` (optional): allowed tool names; omitted means every tool available to subagents. | AgentDefinition | SAME | harness/subagents.py:33,36-37,44-48 | NO | |
| SDK-18-14 | `disallowedTools` (optional): names to remove; MCP patterns `mcp__server`, `mcp__server__*`, `mcp__*`. | AgentDefinition | DIFFERENT | allowlist only: harness/subagents.py:36-37 | NO | Allowlist is enough. |
| SDK-18-15 | `model` (optional): alias (`fable`, `opus`, `sonnet`, `haiku`, `inherit`) or full ID; `inherit` uses the main model; omitted follows the subagent model order. | AgentDefinition | DIFFERENT | harness/subagents.py:62 (`llm=ctx.llm`, same served model) | NO | One local model is served. |
| SDK-18-16 | `skills` (optional): skill names preloaded into the agent's context at startup, at most the first 32 distinct; unlisted skills stay invocable through the Skill tool. | AgentDefinition | PARTIAL | subagent gets the skills catalog and load_skill (harness/orchestrator.py:115, harness/subagents.py:33-34) but no preload; asset prompt says "using the relevant skill" harness/subagents.py:24 | CHECK | Preloading the matching skill for `asset` would save a turn; small change. |
| SDK-18-17 | `memory` (optional): `user`, `project` or `local` memory source for the agent. | AgentDefinition | DIFFERENT | harness/subagents.py:62-66 (no `memory_text` passed, so subagents get no user memory); harness/subagents.py:2-3 ("no memory tools") | NO | Deliberate; see SDK-18-38. |
| SDK-18-18 | `mcpServers` (optional): servers available to the agent by name or inline config. | AgentDefinition | N/A | - | NO | No MCP. |
| SDK-18-19 | `initialPrompt` (optional): auto-submitted first user turn when the agent is the main thread; ignored as a subagent. | AgentDefinition | N/A | - | NO | Main-thread agents are not a harness concept. |
| SDK-18-20 | `maxTurns` (optional): turn cap; at the cap the output comes back marked partial and can be resumed (partial marking needs v2.1.246+). | AgentDefinition | SAME | harness/subagents.py:85-91 (PARTIAL + resume handle); cap = effort max_steps harness/config.py:115,121-125 | NO | |
| SDK-18-21 | `autoCompactWindow` (optional, TS v0.3.296+): lower the subagent's auto-compact window to 100000-1000000 tokens. | AgentDefinition | PARTIAL | subagents use the global compaction settings: harness/config.py:101-105 (auto_compact, window, reserve) | NO | No per-kind window; not needed. |
| SDK-18-22 | `background` (optional): run the agent as a non-blocking background task. | AgentDefinition | MISSING | harness/subagents.py:73-77 (always awaited) | CHECK | See SDK-18-24. |
| SDK-18-23 | `omitClaudeMd` (TS v0.3.271+): leave user/project/local CLAUDE.md out of the agent's initial context (managed policy still loads); ignored as main thread. `effort` sets the agent's reasoning effort; `permissionMode` its permission mode under the inheritance rules. Python spells multi-word fields camelCase (`disallowedTools`, `mcpServers`). | AgentDefinition | PARTIAL | effort: harness/subagents.py:95,142 (`light`/`standard` only); permission: shared gate harness/subagents.py:65; no instruction file to omit (SDK-19-30) | NO | Grouped API fields. |
| SDK-18-24 | By default a spawned subagent runs in the background: the Agent result is `status: "async_launched"` and the report arrives in a later turn. | Waits | MISSING | harness/subagents.py:73-77 (blocking) | CHECK | For a local single-GPU vLLM, blocking is the simpler choice; background would need a later-turn delivery path. |
| SDK-18-25 | Claude waits (blocking, `status: "completed"`) when its next action needs the report. | Waits | SAME | harness/subagents.py:73-91 | NO | Harness always waits. |
| SDK-18-26 | You can force the choice: ask in the prompt ("run ... and wait"), or set `background: true` in the definition. | Waits | N/A | - | NO | Follows SDK-18-24. |
| SDK-18-27 | Subagents can also be markdown files in `.claude/agents/`. | Filesystem | MISSING | harness/subagents.py:21-31 (dict in code) | NO | A file loader is optional; kinds rarely change. |
| SDK-18-28 | Programmatic agents override filesystem agents with the same name. | Filesystem | N/A | - | NO | |
| SDK-18-29 | Agent call without `subagent_type` gets `general-purpose`; `CLAUDE_AGENT_SDK_DISABLE_BUILTIN_AGENTS=1` removes it, and such a call fails with "subagent_type is required". | Filesystem note | DIFFERENT | harness/subagents.py:144 (`kind` required) | NO | Required kind is the stricter form. |
| SDK-18-30 | A non-fork subagent starts with a fresh context (no parent conversation) but not an empty one. | Inherit | SAME | harness/subagents.py:62-66; harness/context.py:91-97 (system + skills index) | NO | |
| SDK-18-31 | The only parent-to-subagent channel is the Agent tool's prompt string: put file paths, error messages and decisions in it. | Inherit | SAME | harness/subagents.py:76 (`o.run(task + tail)`), :102-103 (empty task refused), :136-137,140 (description: "The task text is all it knows: include file paths and what done looks like") | NO | |
| SDK-18-32 | A subagent with SendMessage starts with the list of other named agents running; forks do not get it. | Inherit | N/A | - | NO | No inter-agent messaging. |
| SDK-18-33 | A subagent inherits the main session's extended thinking configuration. | Inherit | PARTIAL | subagent effort is chosen by the model, default `standard`, enum `light`/`standard` (harness/subagents.py:95,142); parent effort is in `ctx.extra["effort_name"]` (harness/subagents.py:104) but not passed on | CHECK | A Deep/ultra parent (24K thinking) gets 6K-thinking subagents. Owner budgets 6K/12K/24K stay; question is only which one a subagent uses. |
| SDK-18-34 | Receives: its own system prompt plus the Agent tool's prompt. | Inherit | SAME | harness/subagents.py:64,76 | NO | |
| SDK-18-35 | Receives: project CLAUDE.md via settingSources (unless `omitClaudeMd`). | Inherit | DIFFERENT | harness/subagents.py:62-66 (no memory_text); the harness has no project-instructions file (SDK-19-30) | CHECK | If user memory is the CLAUDE.md analogue, subagents lose user preferences (language, formats). Decide per kind. |
| SDK-18-36 | Receives: tool definitions inherited from the parent or the `tools` subset (filtered for background runs). | Inherit | SAME | harness/subagents.py:44-48,63 | NO | Web tools only while Web is on: :38,46-47. |
| SDK-18-37 | Does not receive: the parent's conversation history or tool results. | Inherit | SAME | harness/subagents.py:62-66 | NO | |
| SDK-18-38 | Does not receive: preloaded skill content unless listed in `skills`. | Inherit | SAME | new ctx.extra, so `skills_loaded` starts empty: harness/tools/skill.py:34 | NO | |
| SDK-18-39 | Does not receive: the parent's system prompt. | Inherit | PARTIAL | true for research/coding/asset/checker; `general` reuses the main SYSTEM: harness/subagents.py:25 | NO | Harmless; general is the general-purpose analogue. |
| SDK-18-40 | The parent may summarise the subagent's report; to keep it verbatim for the user, say so in the main prompt. | Note | PARTIAL | harness/subagents.py:83 (report truncated to 1,500 chars in the tool result; full text in output_file) | NO | Output file is the verbatim channel. |
| SDK-18-41 | From v2.1.210 the subagent's final message is scanned for instruction-shaped patterns before the parent reads it. | Note | MISSING | harness/subagents.py:79-91 (report passed as-is); scan_injection is applied only in read/grep/web_fetch: harness/tools/fs.py:279,487, harness/tools/web.py:418 | ADOPT | Proven Claude Code behaviour. |
| SDK-18-42 | Control-tag imitation: a harness-only tag (e.g. `<system-reminder>`) is neutralised in place by a backslash after the `<`; nothing deleted. | Note | MISSING | harness/prompts.py:44-45 (SYSTEM tells the model that bracketed blocks like `[Harness note]`, `[Attached]`, `[Web is on/off ...]` come from the app and to follow them); harness/gates.py:31-40 (no pattern for these brackets) | ADOPT | Real gap: a subagent report, page, PDF text or web page containing `[Harness note] ...` would read as an app instruction. Neutralise these tags in every tool result and subagent report. |
| SDK-18-43 | Permission-configuration mentions (`.claude/settings.json`, `bypassPermissions`, `--dangerously-skip-permissions`) are kept as written. | Note | N/A | - | NO | Harness equivalent would be config.yaml / ARCNAVE_AUTO_APPROVE; flagging only (SDK-18-45). |
| SDK-18-44 | Turn markers: a line starting `Human:` or `Assistant:` gets a backslash before the colon, so it cannot fake a turn boundary. | Note | MISSING | harness/gates.py:31-40 | ADOPT | Same change as SDK-18-42. |
| SDK-18-45 | Control-tag or permission-config matches get a `[harness: ...]` marker line naming the patterns; turn-marker matches do not; the scan never removes or rewords text. | Note | PARTIAL | harness/gates.py:94-97 (prepends a WARNING line, keeps the text) | ADOPT | Reuse this warning line format for SDK-18-42/44. |
| SDK-18-46 | An API error that ends a subagent early (e.g. rate limit) is never delivered as its result. | API errors | SAME | an exception in `o.run` propagates (harness/orchestrator.py:241-248) and is turned into `[error] run_subagent failed: ...` by harness/tools/base.py:87-88 | NO | |
| SDK-18-47 | Claude decides automatically when to delegate from the task and each subagent's `description`. | Automatic | SAME | harness/subagents.py:129-138 | NO | |
| SDK-18-48 | Write clear, specific descriptions so Claude matches tasks to the right subagent. | Automatic | SAME | harness/subagents.py:129-138 (when to use, when not, kinds, cost) | NO | |
| SDK-18-49 | Mentioning the agent by name in the prompt guarantees that agent is used, bypassing matching. | Explicit | N/A | - | NO | Model behaviour on user wording. |
| SDK-18-50 | A fork copies the conversation so far instead of starting fresh; from v2.1.302 Claude can start one with `subagent_type: "fork"` with nothing configured. | Forked | MISSING | - | NO | Fresh-context subagents only; forks would double a large context on one GPU. |
| SDK-18-51 | Block forks with an `Agent(fork)` deny rule; other subagents still run. | Forked | N/A | - | NO | |
| SDK-18-52 | Agent definitions can be built at query time from runtime conditions (e.g. strictness level). | Dynamic | N/A | - | NO | |
| SDK-18-53 | Use a more capable model for high-stakes subagents. | Dynamic | DIFFERENT | one model: harness/subagents.py:62 | NO | Effort is the only lever. |
| SDK-18-54 | Detect a subagent call by `tool_use` blocks named `"Agent"`. | Detect | SAME | harness/orchestrator.py:296 (`tool_start` name=run_subagent) | NO | |
| SDK-18-55 | Messages produced inside a subagent carry `parent_tool_use_id`; in TS also `agent_id` (= its task_id, stable across resume, TS v0.3.292+). | Detect | PARTIAL | subagent events use the subagent's own session id `<parent>-sub<kind><n>` (harness/subagents.py:60), no parent tool-call id; content not streamed (:66 `stream_content=False`) | NO | Parent link is only by id prefix. |
| SDK-18-56 | The tool is `"Agent"` in tool_use blocks but `"Task"` in the init tools list (and in tool_use before v2.1.63): match both. | Detect | N/A | - | NO | |
| SDK-18-57 | Python reads `message.content`; TS reads `message.message.content`. | Detect | N/A | - | NO | |
| SDK-18-58 | A resumed subagent keeps its full history: tool calls, results and reasoning. | Resume | SAME | harness/subagents.py:56-57,73-74 (`load_state` then `follow_up`); harness/orchestrator.py:159-188 | NO | |
| SDK-18-59 | At the `maxTurns` limit the Agent result is marked partial so Claude knows the run is unfinished. | Resume | SAME | harness/subagents.py:87-91 | NO | |
| SDK-18-60 | A completed subagent's result contains `agentId: <id>`, so it can be resumed for follow-ups. | Resume | PARTIAL | handle saved for every run (harness/subagents.py:78) but shown to the model only on PARTIAL (:85-91); a finished run's text has no handle (:86) | ADOPT | One-line change: add the handle to the finished line so follow-up questions reuse the subagent's context. |
| SDK-18-61 | Built-in `Explore` and `Plan` are one-shot and return no agentId; use a custom or general-purpose agent to resume. | Resume | DIFFERENT | every kind is resumable, checker included: harness/subagents.py:94-101 | NO | |
| SDK-18-62 | To resume: capture `session_id`, parse `agentId`, pass `resume: sessionId` and name the agent ID in the prompt; each `query()` is a new session, so resume the same session. | Resume | PARTIAL | handles live in `ctx.extra["subagent_handles"]` (harness/subagents.py:78,97), which `save_state` does not write (harness/orchestrator.py:159-169), so after the chat is reloaded from state the handle is "unknown" (:98-100) even though the subagent's own state file exists | ADOPT | Persist `subagent_handles` with the parent state (same pattern as `todos`). |
| SDK-18-63 | Pass the same agent definition in both queries when resuming a custom agent. | Resume | SAME | harness/subagents.py:78,101 (handle keeps kind, output_file, effort) | NO | |
| SDK-18-64 | Subagent transcripts are separate files that persist independently of the main conversation (cleanup via `cleanupPeriodDays`). | Resume | PARTIAL | harness/orchestrator.py:156-157 (`<trajectories_dir>/<sid>.state.json` per subagent) | NO | No cleanup period. |
| SDK-18-65 | A single-shot query raises after an error result, by which time session_id / agentId are already captured. | Resume | N/A | - | NO | SDK API. |
| SDK-18-66 | Omit `tools` and the subagent gets every tool available to subagents; list tools and it gets only those. | Tool restrictions | SAME | harness/subagents.py:36-37,44-48 | NO | |
| SDK-18-67 | A tool left out is not in the subagent's session at all: no prompt, no error, Claude works without it. | Tool restrictions | SAME | harness/subagents.py:63 (`default_registry.subset`) | NO | |
| SDK-18-68 | A read-only analysis agent gets no Edit, Write or Bash. | Tool restrictions | SAME | harness/subagents.py:34,37 | NO | |
| SDK-18-69 | Typical sets: read-only (Read, Grep, Glob); test execution (Bash, Read, Grep); code modification (Read, Edit, Write, Grep, Glob, no execution); full access (omit tools). | Combinations | PARTIAL | read-only = checker, full = research/coding/asset/general (harness/subagents.py:36-37); no "run but not write" or "write but not run" kind | NO | Not needed now. |
| SDK-18-70 | These limits need TS SDK v0.3.219 / Python v0.2.127 (Claude Code v2.1.219+); earlier releases lack or differ. | Caps note | N/A | - | NO | |
| SDK-18-71 | Claude decides on its own when and how many subagents to spawn; each makes its own API requests counted in `total_cost_usd`, and nesting can grow a tree. | Caps | SAME (aware) | harness/subagents.py:104-108 | NO | |
| SDK-18-72 | Depth: `CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH`, default 3 layers below the main agent; `1` stops subagents spawning their own; the bottom layer does its work itself. | Caps | SAME | harness/subagents.py:53-55 (depth 1: "subagents cannot spawn subagents"); SUB_TOOLS has no run_subagent :33 | NO | Harness = the `1` setting. |
| SDK-18-73 | Concurrency: `CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS`, default 20; above it the spawn is refused with "Concurrent subagent limit reached" until the count drops (ultracode sessions never refused). | Caps | SAME | harness/subagents.py:118 (at most min(4, allowed) at once) | NO | Lower cap fits one GPU. |
| SDK-18-74 | Spend: `maxBudgetUsd` / `max_budget_usd`, default no limit; counts the call's own spend including subagent requests. | Caps | PARTIAL | each subagent gets its own HookState and its own token budget (harness/orchestrator.py:128; harness/subagents.py:62-66); its tokens are not added to the parent's `hstate.tokens` (harness/hooks.py:334,342) | CHECK | With ultra (8 subagents) one message can spend well past 600K. Owner decision is "600K per message": confirm whether that includes subagents, then add the subagent usage to the parent counter. |
| SDK-18-75 | At the spend cap: refuse new subagents ("Budget limit reached"), stop running background subagents, end the query with `error_max_budget_usd`. | Caps | PARTIAL | count cap refuses: harness/subagents.py:106-107 ("subagent budget exhausted"); no token-based refusal | CHECK | Tied to SDK-18-74. |
| SDK-18-76 | Set depth/concurrency via `env` (TS replaces the env, spread process.env; Python merges) and spend as a query option. | Caps | N/A | - | NO | |
| SDK-18-77 | Outcomes: under the cap `success` + cost; at the cap `error_max_budget_usd`; at the concurrency limit a tool_result "Concurrent subagent limit reached" that Claude also receives. | Caps | SAME (principle) | harness/subagents.py:105-107,114-115 (limit messages returned to the model as tool results) | NO | |
| SDK-18-78 | Opus 5 delegates more readily, so depth/concurrency/spend limits matter most with it. | Opus 5 | N/A | - | NO | Claude-model specific. |
| SDK-18-79 | With the `claude_code` preset on Opus 5, Claude Code adds a system-prompt line: do not call the Agent tool unless asked; the tool stays available. | Opus 5 | SAME (principle) | harness/subagents.py:132-134 ("Do not use it for simple or sequential steps ... it costs many model calls") | NO | |
| SDK-18-80 | With a custom prompt or none, that line is absent: add the prompting guide's delegation instruction yourself. | Opus 5 | SAME | harness/subagents.py:129-138 | NO | |
| SDK-18-81 | Instructions only steer; also set the limits, which Claude Code enforces whatever Claude decides. | Opus 5 | SAME | harness/subagents.py:53-55,104-108,116-118 (enforced in code) | NO | |
| SDK-18-82 | For dozens to hundreds of agents use the `Workflow` tool, which runs the orchestration as a script outside the conversation context. | Workflows | MISSING | - | NO | wide_research is the small fan-out form (harness/subagents.py:112-125). |
| SDK-18-83 | `Workflow` needs TS SDK v0.3.149+; add it to allowedTools to auto-approve runs. | Workflows | N/A | - | NO | |
| SDK-18-84 | Claude not delegating: name the subagent in the prompt. | Not delegating | N/A | - | NO | User-side advice. |
| SDK-18-85 | Claude not delegating: write a description that says exactly when to use the subagent. | Not delegating | SAME | harness/subagents.py:129-138 | NO | |
| SDK-18-86 | `~/.claude/agents/` and `.claude/agents/` are watched; new or edited files load within seconds, no restart. | FS agents not loading | N/A | - | NO | No file agents. |
| SDK-18-87 | A brand-new `agents` directory is not watched until restart (most common cause). | FS agents not loading | N/A | - | NO | |
| SDK-18-88 | Invalid frontmatter or a duplicate `name` stops a definition loading. | FS agents not loading | N/A | - | NO | Same check applies to skills: harness/skills.py:73-86 (duplicate names overwrite silently). |
| SDK-18-89 | `--disable-slash-commands` sessions do not watch these directories. | FS agents not loading | N/A | - | NO | |
| SDK-18-90 | `.claude/agents/` under add_dirs / additionalDirectories / `--add-dir` is loaded but not watched (restart needed). | FS agents not loading | N/A | - | NO | |
| SDK-18-91 | `agents` passed to `query()` override a filesystem agent of the same name. | FS agents not loading | N/A | - | NO | |

## 19 Modifying system prompts
URL: https://code.claude.com/docs/en/agent-sdk/modifying-system-prompts.md | fetched: 2026-10-29 | raw: inv/raw/SDK/modifying-system-prompts.txt (579 lines) | method: curl-md

Harness baseline: the harness uses the "custom prompt" route. `prompts.SYSTEM` (harness/prompts.py:32-96) is a static, Arcnave-identity prompt in XML sections; per-session swaps change only fixed lines (harness/orchestrator.py:115-126); the skills catalog is appended to it and user memory goes in a second system message (harness/context.py:91-97); per-turn state arrives as bracketed notes (harness/prompts.py:3-6,44-45). There is no project-instructions file and no output-style mechanism.

### Section ledger
| Section heading | rules |
|---|---|
| Modifying system prompts (intro) | 2 |
| How system prompts work | 3 |
| Decide on a starting point | 9 |
| Customize agent behavior | 2 |
| CLAUDE.md files for project-level instructions | 5 |
| Load CLAUDE.md with the SDK | 4 |
| Output styles for persistent configurations | 1 |
| Create an output style | 4 |
| Activate an output style | 4 |
| Append to the `claude_code` preset | 1 |
| Improve prompt caching across users and machines | 6 |
| Custom system prompts | 2 |
| Cache the static part of a custom prompt | 7 |
| Change the prompt of an existing session | 1 |
| Update Claude's instructions mid-session | 2 |
| Turn recording off while you iterate on wording | 4 |
| Context Claude Code adds outside the system prompt | 1 |
| Reminders Claude Code adds to the conversation | 10 |
| Turn off the context your agent replaces | 8 |
| See what Claude received | 3 |
| Compare the four approaches | 2 |
| Combine approaches / Combine an output style with session-specific additions | 1 |
| See also | 0 (links) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-19-01 | The system prompt defines behaviour, capabilities and response style. | intro | SAME | harness/prompts.py:32-96 | NO | |
| SDK-19-02 | Start from the `claude_code` preset for CLI/IDE coding tools a human watches and steers; write your own prompt for a different surface, identity or permission model. | intro | SAME | harness/prompts.py:32-35 (own identity "Arcnave", chat + documents surface) | NO | Correct route for this harness. |
| SDK-19-03 | Minimal default (no systemPrompt): covers tool calling only and omits the preset's security and safety instructions; differs from `claude -p`, which uses the Claude Code prompt; set the preset to match the CLI. | How it works | N/A | - | NO | SDK default. |
| SDK-19-04 | `claude_code` preset = the CLI's prompt with tool-usage plus security/safety instructions; `{type: "preset", preset: "claude_code"}` with optional `append` at the end. | How it works | N/A | - | NO | Claude Code's own prompt is not served to Qwen. |
| SDK-19-05 | A custom string sends only what you provide. | How it works | SAME | harness/orchestrator.py:116 (`system_prompt or prompts.SYSTEM`) | NO | |
| SDK-19-06 | The deciding factor is how closely the agent resembles Claude Code (coding agent in a repo, human watching streamed output and steering). | Decide | SAME | harness/prompts.py:32-35 | NO | Harness serves both: chat UI (custom) and TB coding (closer to Claude Code). See SDK-19-14. |
| SDK-19-07 | Coding tool with Claude Code defaults: preset; plus product rules (standards, output format, domain): preset + `append`, the lowest-risk option because nothing is removed. | Decide | N/A | - | NO | |
| SDK-19-08 | Different surface/identity/permission model or non-coding agent: custom prompt; you then own replacing the tool guidance and safety instructions it still needs. | Decide | SAME | safety: harness/prompts.py:75-80; tool procedure in tool descriptions: harness/prompts.py:6, harness/tools/shell.py:42, harness/tools/fs.py:205-316 | NO | |
| SDK-19-09 | A thin tool loop with no persona can omit systemPrompt and put all behaviour in the user prompt. | Decide | N/A | - | NO | |
| SDK-19-10 | Different surface: output not read in a terminal by its requester (chat UIs, structured-output consumers, non-coding automation) needs a prompt matched to how output is rendered; unattended coding automation (CI lint/review) still fits the preset. | Decide | SAME | harness/prompts.py:82-90 (`<final_answer>`: chat, user's language, LaTeX, "Files:" line) | NO | |
| SDK-19-11 | Different identity: a domain agent needs its own name, scope and persona, not "Claude Code". | Decide | SAME | harness/prompts.py:32-35 | NO | |
| SDK-19-12 | Different permission model: autonomous or narrow-resource agents; Claude Code's prompt assumes a human in the loop with a full toolset. | Decide | SAME | harness/prompts.py:75-80 (reversibility rule + confirm_action); benchmark configs: config.yaml:32 (`always_ask: []`, headless) | NO | |
| SDK-19-13 | Non-coding tasks: most of Claude Code's prompt is coding guidance that competes with what research/content/ops agents need. | Decide | SAME | harness/prompts.py:48-73 (document/analysis method, grounding) | NO | |
| SDK-19-14 | Choose the prompt per surface. | Decide | PARTIAL | one SYSTEM for chat and benchmarks: bench/phase2/tb/tb_run.py:50, eval/runner.py:101 construct Orchestrator without a system_prompt, so TB coding tasks run the document/chat prompt | CHECK | TB is the "coding agent in a repo" case; measure a coding-oriented prompt variant on TB before adopting. |
| SDK-19-15 | append and a custom string change the system prompt; an output style changes the per-response instructions; CLAUDE.md is injected into the conversation as project context alongside any system prompt. | Customize | PARTIAL | memory goes in as a separate system message: harness/context.py:96-97 | NO | |
| SDK-19-16 | Skills, hooks and permissions also shape behaviour outside the system prompt. | Customize | SAME | harness/skills.py, harness/hooks.py, harness/approvals.py | NO | |
| SDK-19-17 | CLAUDE.md gives persistent project context and instructions; the SDK injects it into the conversation and leaves the system prompt untouched, so it works with any prompt. | CLAUDE.md | MISSING | no project/workspace instruction file is read: `grep -rn "AGENTS.md\|CLAUDE.md" harness/` finds nothing; only per-user memory (harness/memory.py:1-9, harness/api.py:95-101) | CHECK | TB repos and user projects may ship CLAUDE.md/AGENTS.md; reading one from /work at session start is the Claude Code behaviour. Test on TB. |
| SDK-19-18 | `'project'` source loads `CLAUDE.md` or `.claude/CLAUDE.md` from the working directory. | CLAUDE.md | MISSING | - | CHECK | Same as SDK-19-17. |
| SDK-19-19 | `'user'` source loads `~/.claude/CLAUDE.md`. | CLAUDE.md | SAME (analogue) | harness/memory.py:3,40-42 (per-user MEMORY.md, first 2000 chars injected), harness/api.py:95,101 | NO | |
| SDK-19-20 | Default `query()` enables both sources; with explicit `settingSources`, include the ones you need. | CLAUDE.md | N/A | - | NO | |
| SDK-19-21 | CLAUDE.md loading is controlled by setting sources, not by the preset. | CLAUDE.md | SAME (principle) | memory is passed by the caller (`memory_text`), independent of the prompt: harness/orchestrator.py:100,126 | NO | |
| SDK-19-22 | Set `settingSources: ["project"]` to load a project CLAUDE.md with the preset. | Load CLAUDE.md | N/A | - | NO | |
| SDK-19-23 | The stream carries: system init, assistant messages, user messages with tool results, final result with the outcome. | Load CLAUDE.md | SAME | harness/orchestrator.py:152 (session_start), :296 (tool_start), :245,658 (final), receipt | NO | |
| SDK-19-24 | CLAUDE.md persists across all sessions in a project, is shared through git, and is discovered with no code change. | Load CLAUDE.md | PARTIAL | memory folder is "Git-tracked" per user: harness/memory.py:1 | NO | Per user, not per project. |
| SDK-19-25 | An empty `settingSources` array loads no CLAUDE.md. | Load CLAUDE.md | SAME (analogue) | bench and eval callers pass no memory_text: bench/phase2/tb/tb_run.py:50, eval/runner.py:101 | NO | Benchmarks run memory-free. |
| SDK-19-26 | Output styles are saved instruction sets (markdown files) that change role, tone and output format, reusable across sessions and projects. | Output styles | MISSING | answer format fixed in SYSTEM: harness/prompts.py:82-90 | NO | One product surface; not needed. |
| SDK-19-27 | A style is markdown with frontmatter then the prompt; user-level in `~/.claude/output-styles/`, project-level in `.claude/output-styles/`. | Create style | N/A | - | NO | |
| SDK-19-28 | A custom style drops the preset's software-engineering instructions; `keep-coding-instructions: true` keeps them and layers yours on top. | Create style | N/A | - | NO | |
| SDK-19-29 | `keep-coding-instructions` only matters on the full prompt; set `CLAUDE_CODE_SIMPLE_SYSTEM_PROMPT=0` to force the full prompt on any model. | Create style | N/A | - | NO | |
| SDK-19-30 | Keep coding instructions when the agent still does software work; drop them when replacing the role entirely. | Create style | PARTIAL | harness/prompts.py:48-60 (one method section for all work) | NO | Links to SDK-19-14. |
| SDK-19-31 | Activate a style: CLI `/output-style <style>` (v2.1.269+) or `/config`. | Activate style | N/A | - | NO | |
| SDK-19-32 | Or set `outputStyle` in `.claude/settings.local.json`. | Activate style | N/A | - | NO | |
| SDK-19-33 | TS: `outputStyle` goes inside the inline `settings` object (not a top-level option); Python: `settings` takes a JSON string or a settings-file path. | Activate style | N/A | - | NO | |
| SDK-19-34 | Output styles load only when settingSources includes `user` or `project`. | Activate style | N/A | - | NO | |
| SDK-19-35 | `append` adds your instructions while keeping all built-in behaviour. | Append | SAME (analogue) | harness/context.py:91-95 (skills index appended after the static SYSTEM) | NO | |
| SDK-19-36 | Two sessions with the same preset + append still miss each other's cache when their auto-memory locations differ, because the preset embeds that absolute path before your append. | Caching | SAME (avoided) | harness/prompts.py:3-6 (SYSTEM static); memory in its own later message: harness/context.py:96-97 | NO | |
| SDK-19-37 | CLAUDE.md content and environment details (working directory, platform, shell, OS) do not affect the system-prompt cache because they are delivered in the conversation. | Caching | SAME | per-message state as notes: harness/orchestrator.py:225-227 (workspace files under the user message), harness/prompts.py:44-45 | NO | |
| SDK-19-38 | `excludeDynamicSections: true` moves per-user context into the first user message so identical configs share one cache entry across users and machines. | Caching | SAME (principle) | harness/prompts.py:3-6 | NO | |
| SDK-19-39 | `excludeDynamicSections` needs TS SDK v0.2.98+ / Python v0.1.58+, works only on the preset object form, and is ignored with a custom prompt. | Caching | N/A | - | NO | |
| SDK-19-40 | Tradeoff: the moved text (at least the auto-memory location, often the whole auto-memory section) arrives in a user message, where instructions carry slightly less weight, so memory guidance may be followed less consistently. | Caching | SAME (aware) | memory and notes use the `system` role, not `user`: harness/context.py:96-97,103,150 | NO | |
| SDK-19-41 | CLI equivalent: `--exclude-dynamic-system-prompt-sections`. | Caching | N/A | - | NO | |
| SDK-19-42 | A custom string replaces the default entirely. | Custom | SAME | harness/orchestrator.py:116 | NO | |
| SDK-19-43 | Python: load a large custom prompt with `{"type": "file", "path": ...}`; a string goes as one CLI argument and can hit the OS limit (`Argument list too long` on Linux). | Custom | N/A | - | NO | |
| SDK-19-44 | TS: pass the custom prompt as an array with `SYSTEM_PROMPT_DYNAMIC_BOUNDARY` between the static part and per-request context, so a per-request change does not break the cache for the static part. | Cache static part | SAME (principle) | static SYSTEM + skills index first, memory second, per-turn notes later: harness/context.py:91-103; harness/prompts.py:3-6 | NO | vLLM prefix caching hits on the shared prefix. |
| SDK-19-45 | The split happens only on the Claude API direct or Claude Platform on AWS; Bedrock, Agent Platform, Foundry, gateways, or `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS=1` send one block. | Cache static part | N/A | - | NO | |
| SDK-19-46 | Strings before the marker become one text block and those after a second block, each with its own cache breakpoint. | Cache static part | N/A | - | NO | vLLM uses automatic prefix caching, no breakpoints. |
| SDK-19-47 | Cache fields `cache_creation_input_tokens` / `cache_read_input_tokens` are on each result message. | Cache static part | PARTIAL | cached prefix weighted in the budget: harness/config.py:69-70 (`cached_prompt_weight` 0.1) | NO | |
| SDK-19-48 | Marker joining: strings on each side joined with a blank line, marker removed; only the first marker splits, extras are removed; no marker = one block. | Cache static part | N/A | - | NO | |
| SDK-19-49 | CLI `--system-prompt(-file)`: a line containing only `__SYSTEM_PROMPT_DYNAMIC_BOUNDARY__` splits at the first such line (v2.1.275+). | Cache static part | N/A | - | NO | |
| SDK-19-50 | In the SDK prefer the array form over a marker line. | Cache static part | N/A | - | NO | |
| SDK-19-51 | A different append/custom prompt on a resumed session is not seen next turn: the prompt is recorded on the first request and reused until compaction (or a new session). | Existing session | DIFFERENT | system prompt is rebuilt from code when the Orchestrator is constructed (harness/orchestrator.py:115-126); `load_state` restores only messages (:173-188) | NO | A prompt change reaches a reloaded chat; prefix cache rebuilds once. |
| SDK-19-52 | To change instructions mid-session, send them in the next user message instead of editing the system prompt. | Mid-session | SAME | harness/orchestrator.py:225-227; harness/prompts.py:44-45 (`[Web is on/off ...]` notes per message) | NO | |
| SDK-19-53 | Or return `additionalContext` from a `UserPromptSubmit`/`PostToolUse` hook, phrased as a fact ("The workspace is now read-only"); the SDK inserts it where the hook fired. | Mid-session | SAME | harness/prompts.py:146 (`HOOK_NOTE`), harness/orchestrator.py:336-348 | NO | |
| SDK-19-54 | `snapshot: false` rebuilds the prompt every request while iterating on wording (TS v0.3.257+ / Python v0.2.153+). | Recording | N/A | - | NO | |
| SDK-19-55 | Keep recording on in production: off means a changed prompt reaches the resumed session but misses the prompt cache, and where preserved thinking is enforced earlier thinking is lost. | Recording | SAME (principle) | harness/prompts.py:3-6 | NO | |
| SDK-19-56 | `--bare` / `CLAUDE_CODE_SIMPLE=1` (outside cloud sessions) keeps recording off unless `snapshot: true`. | Recording | N/A | - | NO | |
| SDK-19-57 | Default recording of append/custom prompts needs Claude Code v2.1.265 (TS SDK v0.3.265, Python v0.2.153); before v2.1.268 sessions without feature-flag fetch (Bedrock, Agent Platform, Foundry) rebuilt every request. | Recording | N/A | - | NO | |
| SDK-19-58 | System reminders are messages Claude Code adds to the conversation (CLAUDE.md content, file-changed notes ...); they reach Claude with the preset or a custom string. | Outside the prompt | SAME | harness/prompts.py:44-45,116-146 (bracketed `[Harness note]` family); harness/context.py:103,150 | NO | |
| SDK-19-59 | Reminder: project instructions (CLAUDE.md loaded by settingSources). | Reminders | MISSING | see SDK-19-17 | CHECK | |
| SDK-19-60 | Reminder: active output-style instructions in the main conversation. | Reminders | N/A | - | NO | |
| SDK-19-61 | Reminder: commit/PR attribution (`Co-Authored-By` trailer, PR footer) from the `attribution` setting. | Reminders | N/A | - | NO | Harness makes no commits for users (per-message workspace git is internal, harness/approvals.py:20). |
| SDK-19-62 | Reminder: hook `additionalContext`. | Reminders | SAME | harness/prompts.py:146 | NO | |
| SDK-19-63 | Reminder: available skills (names and descriptions). | Reminders | DIFFERENT | catalog is in the system prompt, not a reminder: harness/context.py:93-94, harness/prompts.py:160-166 | NO | Static per deployment, so the cache is unaffected. |
| SDK-19-64 | Reminder: available subagents (names and descriptions). | Reminders | DIFFERENT | kinds listed in the run_subagent description: harness/subagents.py:134-136 | NO | |
| SDK-19-65 | Reminder: task-list nudge when the task list has not been touched for several turns (sessions with task tools). | Reminders | MISSING | todo_write exists (harness/tools/todo.py:21-30); no nudge found (`grep -i nudge harness/` empty); todos survive compaction (harness/prompts.py:138, harness/orchestrator.py:808) | CHECK | Proven Claude Code reminder; measure on long tasks before adding. |
| SDK-19-66 | Reminder: a file Claude read earlier changed on disk. | Reminders | PARTIAL | change is detected only when editing: harness/tools/fs.py:12,72-78,345 (stamp hash compare); no proactive note | CHECK | Useful when a script rewrites a file the model read earlier. |
| SDK-19-67 | CLAUDE.md is introduced with a line saying its instructions override default behaviour. | Reminders | DIFFERENT | harness/prompts.py:169-172 (memory framed as facts; "user claim" lines unverified) | NO | Deliberate (sycophancy finding, harness/memory.py:7-8). |
| SDK-19-68 | With a custom string, add a sentence saying what a system reminder is (app context, not the user); without it nothing tells Claude where CLAUDE.md content and hook output come from. | Reminders | SAME | harness/prompts.py:44-45 | NO | But see SDK-18-42: the rule must be paired with neutralising look-alike tags in untrusted text. |
| SDK-19-69 | Turn off built-in context your agent replaces, or Claude gets two conflicting instructions (example: own commit format vs the default Co-Authored-By trailer). | Turn off | SAME (principle) | harness/orchestrator.py:118-125 (lines swapped, not stacked: ONE_TOOL_RULE vs PARALLEL_TOOLS_RULE, WEB_LINE vs WEB_TOOLS_LINE) | NO | |
| SDK-19-70 | Pass settings keys via `settings` and env vars via `env` (TS `env` replaces the environment). | Turn off | N/A | - | NO | |
| SDK-19-71 | `includeGitInstructions: false` or `CLAUDE_CODE_DISABLE_GIT_INSTRUCTIONS=1` removes commit/PR instructions and the git status snapshot. | Turn off | N/A | - | NO | |
| SDK-19-72 | `attribution.commit` / `attribution.pr` set to own text or empty strings. | Turn off | N/A | - | NO | |
| SDK-19-73 | Leave `user`/`project` out of settingSources to drop that source and its CLAUDE.md; `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1` drops every CLAUDE.md. | Turn off | N/A | - | NO | |
| SDK-19-74 | `CLAUDE_CODE_DISABLE_ATTACHMENTS=1` drops task nudges, file-changed notes and the skill list, and sends `@` mentions as plain text; subagent list and background-task notices still arrive. | Turn off | N/A | - | NO | |
| SDK-19-75 | Git commit/PR instructions live in the Bash tool description, so they reach Claude even with a custom prompt; with the minimal default, a custom prompt or a custom main-thread agent there is no git status snapshot. | Turn off | N/A | - | NO | |
| SDK-19-76 | `CLAUDE_CODE_DISABLE_FILE_MENTIONS=1` (v2.1.299+) stops only `@` expansion: Claude gets the paths and a note to read them, and PreToolUse hooks see each read. | Turn off | N/A | - | NO | Harness sends exact paths, not contents: harness/orchestrator.py:225-227. |
| SDK-19-77 | The SDK message stream does not include system reminders, so what your code receives is not what Claude saw. | See what Claude received | SAME (aware) | harness/orchestrator.py:162 (state file holds the full message list) | NO | |
| SDK-19-78 | To see it, log raw request bodies (`OTEL_LOG_RAW_API_BODIES=file:<dir>`) or use a logging gateway. | See what Claude received | PARTIAL | trajectory logs events, tool results cut to 4,000 chars and hook notes to 300 (harness/orchestrator.py:619,872); full messages only in `<sid>.state.json` (harness/orchestrator.py:159-169), not per request | NO | Enough for debugging so far. |
| SDK-19-79 | In a logged request, reminders sit inside a user message in `<system-reminder>` tags, or as a separate `system` message on some models. | See what Claude received | SAME (analogue) | harness/context.py:103,150 (notes as `system` messages) | NO | |
| SDK-19-80 | Compare: CLAUDE.md (per-project file, keeps tools and safety, additions only); output styles (files, across projects, can drop coding instructions); preset + append (session, in code, additions only); custom prompt (session, in code, loses default tools guidance and safety unless included, full control). | Compare | N/A | - | NO | Summary table. |
| SDK-19-81 | CLAUDE.md never changes the system prompt itself; it is injected into the conversation. | Compare | SAME (analogue) | harness/context.py:96-97 | NO | |
| SDK-19-82 | Approaches compose: an output style or CLAUDE.md sets long-lived behaviour and `append` layers session-specific focus on top without touching saved config. | Combine | PARTIAL | static SYSTEM + per-session line swaps + per-user memory: harness/orchestrator.py:115-126 | NO | |

## 20 Extend agents with skills
URL: https://code.claude.com/docs/en/agent-sdk/skills.md | fetched: 2026-10-29 | raw: inv/raw/SDK/skills.txt (519 lines) | method: curl-md

Harness baseline: 9 skills under skills/<name>/SKILL.md (chart, docx-writer, neet-solver, pdf-report, pdf-tools, pptx-deck, research, tamil-terms, xlsx-analysis). `SkillRegistry` reads frontmatter once (harness/skills.py:63-90, built at API start harness/api.py:69); the catalog goes in the system prompt (harness/prompts.py:160-166, harness/context.py:93-94); `load_skill` returns the body in `<skill_content>` with the folder and resource list, and copies scripts into /work/.skills/<name>/ (harness/tools/skill.py:27-59). There is no user-typed `/name` dispatch and no command surface.

### Section ledger
| Section heading | rules |
|---|---|
| Extend agents with skills (intro) | 2 |
| How skills work with the Agent SDK | 7 |
| (note) discovery locations | 3 |
| Use skills with the Agent SDK | 2 |
| Set up skills in a session | 3 |
| Confirm skills loaded | 3 |
| Allow only specific skills | 6 |
| Commands in Agent SDK sessions | 5 |
| Discover available commands | 3 |
| Dispatch commands by name | 5 |
| Compact history with `/compact` | 4 |
| Reset context with `/clear` | 3 |
| Create skills | 2 |
| Choose a discovery level | 3 |
| Create and dispatch your first skill | 3 |
| Pre-approve tools for skills | 4 |
| Troubleshooting / Skills not found | 3 |
| Skill not being used | 2 |
| Invalid skill name error | 3 |
| Additional troubleshooting | 0 (link) |
| Next steps | 4 |
| Related resources | 0 (links) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-20-01 | Skills are `SKILL.md` packages (instructions, description, optional resources) that Claude invokes when relevant. | intro | SAME | harness/skills.py:1-9; skills/*/SKILL.md | NO | |
| SDK-20-02 | Benefits, architecture and authoring rules are in the platform Agent Skills overview. | intro | N/A | - | NO | Linked source (see list). |
| SDK-20-03 | Each skill is a filesystem artifact: `SKILL.md` in its own directory (`.claude/skills/<name>/SKILL.md`). | How skills work | SAME | harness/skills.py:3-5,73-76 | NO | Root is `paths.skills_dir`, harness/config.py:133. |
| SDK-20-04 | Skills load from the filesystem locations governed by settingSources. | How skills work | SAME (analogue) | harness/config.py:133,300 (`skills_dir`, env ARCNAVE_SKILLS_DIR) | NO | One root, no user/project split. |
| SDK-20-05 | Metadata is discovered at startup; the full content loads only when Claude invokes the skill. | How skills work | SAME | harness/skills.py:69-90 (frontmatter at start), harness/tools/skill.py:27-50 (body on demand); harness/api.py:69 | NO | |
| SDK-20-06 | Model-invoked: Claude chooses when to use a skill from context. | How skills work | SAME | harness/prompts.py:56-57 ("If a listed skill matches the task, call load_skill once before you start"); harness/tools/skill.py:11-14 | NO | |
| SDK-20-07 | User-invoked: sending `/<name>` in a prompt dispatches the skill directly. | How skills work | MISSING | no slash handling: `grep -n "startswith(\"/\")\|slash" harness/api.py` empty | CHECK | A UI "use skill X" control (or `/name` parsing) would force the right skill; Qwen sometimes skips load_skill. Small change in api.py; test on UI. |
| SDK-20-08 | Scoped via the `skills` option: discovered skills are on by default; pass names, `"all"` or `[]`. | How skills work | PARTIAL | all discovered skills are always on: harness/api.py:69,100; hidden only when a dependency is missing harness/skills.py:87-89 | NO | No per-session allowlist; not needed for one product. |
| SDK-20-09 | Skills are created only as files; the SDK has no programmatic registration API (unlike `agents`). | How skills work | SAME | harness/skills.py:69-90 | NO | |
| SDK-20-10 | Default sources: `~/.claude/skills/`, `<cwd>/.claude/skills/`, and `.claude/skills/` in any parent of cwd up to the repo root. | Discovery note | DIFFERENT | one fixed root: harness/config.py:133 | NO | Workspace (/work) skills are not discovered; fine for a fixed product. |
| SDK-20-11 | The project source also covers `<dir>/.claude/skills/` for each `additionalDirectories` / `add_dirs` entry (passed as `--add-dir`). | Discovery note | N/A | - | NO | |
| SDK-20-12 | With explicit settingSources include `project` (project and added-dir skills) and `user` (personal skills), or load skills from a path with the `plugins` option. | Discovery note | N/A | - | NO | |
| SDK-20-13 | Omitting `skills`: discovered skills enabled and the Skill tool available, matching the CLI. | Use skills | SAME | harness/tools/__init__.py:10 (`load_skill` in AGENT_TOOLS) | NO | |
| SDK-20-14 | `skills: ["pdf", "docx"]` allows only those two. | Use skills | N/A | - | NO | See SDK-20-08. |
| SDK-20-15 | Setting `skills` adds the Skill tool to allowedTools automatically. | Setup | N/A | - | NO | No per-tool permission. |
| SDK-20-16 | With an explicit `tools` list, include `"Skill"` or Claude cannot invoke skills. | Setup | SAME | harness/subagents.py:33-34 (load_skill in every subagent tool list) | NO | |
| SDK-20-17 | Once configured, Claude discovers skills and invokes them when relevant; pre-approve the tools skills commonly need (Read, Write, Bash). | Setup | SAME | skills run with the session tools (bash, read, write): harness/tools/skill.py:57-58 ("run scripts with bash") | NO | |
| SDK-20-18 | The `system`/`init` message has a `skills` array to confirm skills loaded before work starts. | Confirm loaded | PARTIAL | `/health`-style info lists skill names: harness/api.py:389; not in the per-session start event (harness/orchestrator.py:152-153) | NO | |
| SDK-20-19 | The array has user-invocable skills with a `description` or `when_to_use` field, plus bundled Claude Code skills. | Confirm loaded | N/A | - | NO | |
| SDK-20-20 | `user-invocable: false` skills load and stay available to Claude but are not in the array; the array is the same whatever the `skills` list. | Confirm loaded | N/A | - | NO | |
| SDK-20-21 | Allowlist names: own skill = its directory name. | Allow specific | DIFFERENT | name = frontmatter `name` or the directory name: harness/skills.py:78 | NO | All 9 skills use the directory name as `name` (skills/*/SKILL.md line 2). |
| SDK-20-22 | Plugin skills are listed as `plugin:skill`. | Allow specific | N/A | - | NO | No plugins. |
| SDK-20-23 | A skill in an added directory whose name clashes gets a prefixed name (e.g. `verify` and `web:verify`), v2.1.309+. | Allow specific | N/A | - | NO | |
| SDK-20-24 | The list takes exact names only; a bad entry makes `query()` reject the list before the session starts. | Allow specific | SAME (analogue) | load_skill `name` is an enum of the real skills: harness/tools/skill.py:19-24 | NO | |
| SDK-20-25 | Unlisted skills are invisible to the model and rejected by the Skill tool, but their files stay readable via Read/Bash; restricting the list does not restrict dispatch by name. | Allow specific | PARTIAL | unknown name returns an error with the available list: harness/tools/skill.py:31-33 | NO | |
| SDK-20-26 | Use `skills: "all"`, not a wildcard, for every skill. | Allow specific | N/A | - | NO | |
| SDK-20-27 | A command is anything run by sending `/<name>`. | Commands | MISSING | - | NO | Chat UI has buttons instead (rewind, stop). |
| SDK-20-28 | Built-in commands run code in the Claude Code process (e.g. `/compact`). | Commands | PARTIAL | rewind exists as code: harness/orchestrator.py:190-211; no manual compact | NO | |
| SDK-20-29 | Bundled skills ship with Claude Code (e.g. `/code-review`); your own user-invocable skills join the command surface automatically. | Commands | N/A | - | NO | |
| SDK-20-30 | Custom command files (`.claude/commands/*.md`, filename = command) are the older form; skills are the recommended successor. | Commands | N/A | - | NO | |
| SDK-20-31 | By default both you and Claude can invoke any skill; frontmatter can restrict either path. | Commands | PARTIAL | model path only: harness/tools/skill.py:27 | NO | See SDK-20-07. |
| SDK-20-32 | Commands that work without an interactive terminal can be dispatched through the SDK; `system/init.slash_commands` lists them. | Discover commands | N/A | - | NO | |
| SDK-20-33 | Terminal-only commands (`/theme`, `/terminal-setup`) are not listed. | Discover commands | N/A | - | NO | |
| SDK-20-34 | The list mixes built-ins, bundled skills, user-invocable skills and command files; `user-invocable: false` skills are absent; MCP prompts can appear as commands. | Discover commands | N/A | - | NO | |
| SDK-20-35 | Send a command by including it in the prompt string; dispatch does not depend on the `skills` option. | Dispatch | MISSING | - | CHECK | Same as SDK-20-07. |
| SDK-20-36 | History commands such as `/compact` need prior messages. | Dispatch | N/A | - | NO | |
| SDK-20-37 | An unmatched `/<name>` does not fail: it goes to Claude as an ordinary message with a note that the command did not run (before v2.1.274 it returned `Unknown command: /<name>` without a model turn). | Dispatch | SAME (by default) | any text goes to the model: harness/orchestrator.py:226 | NO | |
| SDK-20-38 | A built-in that is unavailable in the session (`/theme`) returns "`/theme` isn't available in this environment." with no model turn. | Dispatch | N/A | - | NO | |
| SDK-20-39 | A command can hit `maxTurns` and end with an error result: wrap in try/except or raise `maxTurns`. | Dispatch | SAME (principle) | harness/orchestrator.py:241-248 (errors still end with final + receipt) | NO | |
| SDK-20-40 | `/compact` summarises older messages while keeping important context, and needs enough history. | /compact | PARTIAL | automatic compaction only: harness/context.py:283-287,367-374; harness/config.py:101-105 | NO | No user-triggered compaction; owner UI has none. |
| SDK-20-41 | A `compact_boundary` system message reports `compact_metadata.pre_tokens` and `trigger` (`manual`). | /compact | SAME (analogue) | harness/orchestrator.py:486 (`compaction` trajectory record with info) | NO | |
| SDK-20-42 | `compact_boundary` only arrives when compaction ran; with nothing to summarise the run ends `success` with the reason (e.g. "Not enough messages to compact."). | /compact | N/A | - | NO | |
| SDK-20-43 | A fresh one-shot `query()` has empty context; use `/compact` in streaming mode or a resumed session. | /compact | N/A | - | NO | |
| SDK-20-44 | `/clear` resets to an empty context; the old conversation stays on disk and can be resumed by session ID. | /clear | PARTIAL | new chat = new session; old state kept in `<sid>.state.json` (harness/orchestrator.py:156-188); rewind cuts to an earlier turn (:190-211) | NO | |
| SDK-20-45 | `/clear` matters in streaming input mode (many prompts on one connection). | /clear | N/A | - | NO | |
| SDK-20-46 | For one-shot `query()` `/clear` has no effect: start a new query. | /clear | N/A | - | NO | |
| SDK-20-47 | A skill is a directory with `SKILL.md`: YAML frontmatter plus Markdown content. | Create skills | SAME | harness/skills.py:20,38-56 (frontmatter parser: flat keys + one nested `metadata` level, no YAML library) | NO | Multi-line YAML values (`description: >`) would not parse; all 9 skills use one line. |
| SDK-20-48 | The `description` field decides when Claude invokes the skill. | Create skills | SAME | skills/*/SKILL.md line 3 (what it does + "Use when" + "Do not use"); harness/prompts.py:163-165 | NO | |
| SDK-20-49 | Project skills `.claude/skills/` (this project only); personal skills `~/.claude/skills/` (all projects). | Discovery level | DIFFERENT | one root: harness/config.py:133 | NO | |
| SDK-20-50 | `.claude/commands/deploy.md` creates `/deploy` and behaves like `.claude/skills/deploy/SKILL.md`; the SDK loads commands from the same two scopes. | Discovery level | N/A | - | NO | |
| SDK-20-51 | When a command file and a skill share a name, a resolution rule decides which runs. | Discovery level | PARTIAL | duplicate names overwrite silently (later directory wins): harness/skills.py:73-86 | NO | Add a warning only if skills come from users. |
| SDK-20-52 | Once the file exists the skill is available; Claude uses it when a request matches its description. | First skill | SAME | harness/skills.py:69-90 (on registry build) | NO | New skills need an API restart (harness/api.py:69); `reload()` exists harness/skills.py:69. |
| SDK-20-53 | The skill name appears in `slash_commands`. | First skill | N/A | - | NO | |
| SDK-20-54 | A `.claude/commands/` file named after a bundled skill (`code-review`, `verify`) shadows it, and the name is listed once. | First skill | N/A | - | NO | |
| SDK-20-55 | Pre-approve tools for a skill with its `allowed-tools` frontmatter or with allowedTools; `allowManagedPermissionRulesOnly` ignores both; claude.ai-synced skills follow their own rules. | Pre-approve | N/A | - | NO | Harness approval is per action category, harness/approvals.py:66-71. |
| SDK-20-56 | Skills run with the session's tools. | Pre-approve | SAME | harness/tools/skill.py:57-58; harness/skills.py:101-110 (scripts copied into /work/.skills/<name>) | NO | |
| SDK-20-57 | In the stream a skill invocation is a Skill tool use followed by the tool calls it drives. | Pre-approve | SAME | harness/tools/skill.py:27 (`load_skill` is a tool call) | NO | |
| SDK-20-58 | allowedTools pre-approves the named tools; it does not restrict the others. | Pre-approve | N/A | - | NO | |
| SDK-20-59 | Skills not found: explicit settingSources without `user`/`project` loads no skills. | Skills not found | SAME (analogue) | missing root means no skills, silently: harness/skills.py:71-72 | NO | |
| SDK-20-60 | Skills not found: cwd must be at or below the directory with `.claude/skills/` in the same repository. | Skills not found | N/A | - | NO | |
| SDK-20-61 | Verify with `ls .claude/skills/*/SKILL.md` and `ls ~/.claude/skills/*/SKILL.md`. | Skills not found | N/A | - | NO | |
| SDK-20-62 | Skill not used: an unlisted skill makes the Skill tool return "Skill <name> is not in this session's skills allowlist"; add it or dispatch `/name`. | Skill not used | SAME (analogue) | harness/tools/skill.py:31-33 | NO | |
| SDK-20-63 | Skill not used: make the description specific with relevant keywords (best-practices guide). | Skill not used | SAME | skills/*/SKILL.md descriptions (keywords: Word, .docx, slides, CSV, NEET, Tamil ...) | NO | |
| SDK-20-64 | Rejected names: empty, containing parentheses/commas/control characters, padded with whitespace, or wildcard (`*`, `:*` suffix). | Invalid name | N/A | - | NO | |
| SDK-20-65 | TS throws `Error` (e.g. `Invalid skill name "docs:*": wildcard-suffix names are not allowed ...`; empty: "Skill names must be non-empty strings."); check added in TS SDK 0.3.221. | Invalid name | N/A | - | NO | |
| SDK-20-66 | Python raises `ValueError` with the same text; check added in Python SDK 0.2.129. | Invalid name | N/A | - | NO | |
| SDK-20-67 | The Claude Code skills guide (frontmatter reference) applies to SDK sessions. | Next steps | PARTIAL | harness reads name, description, compatibility, metadata.arcnave-depends only: harness/skills.py:77-86 | NO | Detailed frontmatter rules belong to the Claude Code skills source. |
| SDK-20-68 | Skills take arguments: `$ARGUMENTS`, `$0`, `$1`, named arguments and `${CLAUDE_*}` variables. | Next steps | MISSING | harness/tools/skill.py:15-16 (only `name`) | NO | Linked source; no need seen. |
| SDK-20-69 | `` !`command` `` lines run before Claude sees the skill content (dynamic context). | Next steps | MISSING | - | NO | Linked source. |
| SDK-20-70 | Skill locations, plugin namespacing and same-name precedence are in the skills guide. | Next steps | N/A | - | NO | Linked source. |

## 21 Plugins in the SDK
URL: https://code.claude.com/docs/en/agent-sdk/plugins.md | fetched: 2026-10-29 | raw: inv/raw/SDK/plugins.txt (345 lines) | method: curl-md

Harness baseline: no plugin mechanism. The four things a plugin bundles exist separately: skills (one root, harness/config.py:133), subagent kinds (code, harness/subagents.py:21-37), command hooks (`settings.hooks`, harness/config.py:255-258, harness/hooks.py), and no MCP (SDK-16-01).

### Section ledger
| Section heading | rules |
|---|---|
| Plugins in the SDK (intro) | 5 |
| Loading plugins | 4 |
| Path specifications | 3 |
| Add plugins to a running session | 3 |
| Verifying plugin installation | 3 |
| Use plugin skills | 3 |
| Complete example | 1 |
| Plugin structure reference | 4 |
| Multiple plugin sources | 3 |
| Troubleshooting / Plugin not loading | 5 |
| Skills not appearing | 3 |
| See also | 0 (links) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-21-01 | Plugins package custom functionality shareable across projects; the SDK loads them from local directories. | intro | MISSING | - | NO | One product, one deployment; components are configured directly. |
| SDK-21-02 | A plugin can hold skills (model-invoked, or `/plugin-name:skill-name`). | intro | DIFFERENT | skills in one root: harness/config.py:133, harness/skills.py:63-90 | NO | |
| SDK-21-03 | A plugin can hold agents (specialised subagents). | intro | DIFFERENT | harness/subagents.py:21-37 | NO | |
| SDK-21-04 | A plugin can hold hooks (event handlers for tool use and other events). | intro | DIFFERENT | harness/config.py:255-258 (`settings.hooks`: PreToolUse / PostToolUse / Stop, Claude Code protocol), harness/orchestrator.py:320-365 | NO | |
| SDK-21-05 | A plugin can hold MCP servers. | intro | N/A | - | NO | No MCP. |
| SDK-21-06 | Load plugins by local path in options; `type` must be `"local"` (the only accepted value). | Loading | N/A | - | NO | |
| SDK-21-07 | Several plugins from different locations can load together. | Loading | N/A | - | NO | |
| SDK-21-08 | Marketplace or remote plugins must be downloaded first and given as a local directory. | Loading | N/A | - | NO | Consistent with offline-first: nothing fetched at runtime. |
| SDK-21-09 | The required directory layout is in the structure reference. | Loading | N/A | - | NO | |
| SDK-21-10 | Relative paths resolve against the `cwd` option. | Paths | N/A | - | NO | |
| SDK-21-11 | Absolute paths are accepted. | Paths | N/A | - | NO | |
| SDK-21-12 | The path must be the plugin root: the parent of `skills/`, `agents/`, `hooks/`, `commands/` or `.claude-plugin/`. | Paths | N/A | - | NO | |
| SDK-21-13 | TS: `reloadPlugins()` on the Query with `addPlugins` adds plugins to a running session (TS SDK v0.3.301+). | Running session | PARTIAL | `SkillRegistry.reload()` exists: harness/skills.py:69-90, but the API builds the registry once (harness/api.py:69) | NO | |
| SDK-21-14 | Each `addPlugins` entry is `{type: "local", path}` with an absolute path. | Running session | N/A | - | NO | |
| SDK-21-15 | Confirm by the returned `plugins` list; a missing path or a rejection has documented causes. | Running session | N/A | - | NO | |
| SDK-21-16 | Loaded plugins appear in the system init message (`plugins`: name + path). | Verify | N/A | - | NO | |
| SDK-21-17 | Plugin skills appear in init `skills` with the plugin-name prefix (`my-plugin:greet`). | Verify | N/A | - | NO | |
| SDK-21-18 | Plugin commands use the same prefix and skills also appear in `slash_commands`. | Verify | N/A | - | NO | |
| SDK-21-19 | Plugin skills are namespaced with the plugin name to avoid conflicts. | Use plugin skills | PARTIAL | no namespacing; duplicate skill names overwrite silently: harness/skills.py:78,86 | NO | Only matters with outside skill sources. |
| SDK-21-20 | Invoke one directly with `/plugin-name:skill-name`. | Use plugin skills | MISSING | - | NO | See SDK-20-07. |
| SDK-21-21 | CLI-installed plugins (`/plugin install x@marketplace`) can be used by passing their install path (see `~/.claude/plugins/`). | Use plugin skills | N/A | - | NO | |
| SDK-21-22 | Complete example: load a plugin, log init plugins/skills/slash_commands, cap the run with `maxTurns`. | Complete example | N/A | - | NO | |
| SDK-21-23 | A plugin usually has `.claude-plugin/plugin.json`; the manifest is optional and components are auto-discovered from the layout. | Structure | N/A | - | NO | |
| SDK-21-24 | Layout: `skills/<name>/SKILL.md`, `commands/*.md`, `agents/*.md`, `hooks/hooks.json`, `.mcp.json`. | Structure | PARTIAL | skills/<name>/SKILL.md matches: harness/skills.py:3-5 | NO | |
| SDK-21-25 | `commands/` holds skills as flat Markdown; use `skills/` for new plugins (both supported). | Structure | N/A | - | NO | |
| SDK-21-26 | Plugins may come from several locations at once (e.g. local plus a home-directory folder). | Structure | N/A | - | NO | |
| SDK-21-27 | Combine plugins from different locations in one `plugins` list. | Multiple sources | N/A | - | NO | |
| SDK-21-28 | The SDK does not expand `~` in plugin paths. | Multiple sources | N/A | - | NO | |
| SDK-21-29 | A nonexistent plugin path is skipped and the session continues, so check the init `plugins` list to confirm each loaded. | Multiple sources | SAME (analogue) | missing skills root yields no skills, silently: harness/skills.py:71-72 | NO | A startup log line for "0 skills loaded" would make that visible; minor. |
| SDK-21-30 | Plugin missing from init: read `plugin_errors` for the reason. | Plugin not loading | N/A | - | NO | |
| SDK-21-31 | Check the path points to the plugin root. | Plugin not loading | N/A | - | NO | |
| SDK-21-32 | Validate `plugin.json` JSON syntax. | Plugin not loading | N/A | - | NO | |
| SDK-21-33 | Check the plugin directory is readable. | Plugin not loading | N/A | - | NO | |
| SDK-21-34 | Confirm the directory exists (nonexistent paths are skipped). | Plugin not loading | N/A | - | NO | |
| SDK-21-35 | Skills not appearing: invoke with the namespace. | Skills not appearing | N/A | - | NO | |
| SDK-21-36 | Check the init `skills` list for the namespaced name. | Skills not appearing | N/A | - | NO | |
| SDK-21-37 | Each skill needs `SKILL.md` in its own subdirectory under `skills/`. | Skills not appearing | SAME | harness/skills.py:73-76 (a directory without SKILL.md is skipped) | NO | |

## 22 Configure permissions
URL: https://code.claude.com/docs/en/agent-sdk/permissions.md | fetched: 2026-10-29 | raw: inv/raw/SDK/permissions.txt (343 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| Configure permissions (intro) | 1 |
| How permissions are evaluated (steps 1-6, note on mods, shadowing warning) | 21 |
| Allow and deny rules (table, globs, Read/Edit path rules, warnings, dontAsk pairing, settings.json) | 13 |
| Permission modes (intro, default-mode start) | 2 |
| Available modes (table + subagent inheritance warning) | 7 |
| Set permission mode: At query time / During streaming | 2 |
| Mode details (heading only) | 0 (container heading) |
| Accept edits mode (`acceptEdits`) | 3 |
| Don't ask mode (`dontAsk`) | 3 |
| Bypass permissions mode (`bypassPermissions`) | 4 |
| Plan mode (`plan`) | 4 |
| Auto mode (`auto`) | 2 |
| Related resources | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-22-01 | Permission control has three parts: modes, declarative allow/deny rules, and a runtime `canUseTool` callback for whatever the first two leave open. | intro | PARTIAL | modes: harness/approvals.py:3-7,58-60; callback = UI `approval_request` + POST /approve: approvals.py:99-111, harness/api.py:202; no declarative rules | CHECK | Rules are hard-coded categories, not configurable rule lists. |
| SDK-22-02 | Fixed evaluation order for every tool request: 1 hooks, 2 deny rules, 3 ask rules, 4 permission mode, 5 allow rules, 6 `canUseTool`. | How evaluated | PARTIAL | harness/orchestrator.py:566 (verify cap), :575 (PreToolUse hooks), :581-592 (approval gate = ask + mode + callback in one step) | ADOPT | Hooks-first is the same; there are no separate deny / allow rule steps. Writing the order down in approvals.py would make later rule additions land in the right place. |
| SDK-22-03 | A hook can deny a call outright; a hook `allow` does NOT skip the deny and ask rules after it. | How evaluated, step 1 | SAME | harness/hooks.py:432 (only block/deny is read); orchestrator.py:575-592 (approval still runs after a passing hook) | NO | Harness ignores hook `allow` entirely, so it cannot skip later checks. |
| SDK-22-04 | A PreToolUse `allow` cannot approve `rm`/`rmdir` of a recognised critical path (e.g. `rm -rf ~`). | step 1 | PARTIAL | approvals.py:19,84-85 (any rm asks when `delete` is in require_approval_for); approvals.py:93-95 auto_allow approves it; sandbox.py:179 sets HOME=/work so `rm -rf ~` wipes the workspace | ADOPT | Add a critical-path class (`/work`, `~`, `/work/.git`, `/`) to `always_ask` so auto_allow cannot pass it. |
| SDK-22-05 | A deny rule (from `disallowed_tools` or settings) denies the call without calling `canUseTool`, even in `bypassPermissions` and even after a hook `allow`. | step 2 | MISSING | no deny-rule list; only tool hiding via tool_allowlist (orchestrator.py:111,499) | ADOPT | Needed for e.g. "never `git push`" or "never edit /work/docs/**" that holds in auto_allow too. |
| SDK-22-06 | TS custom tool with `permission_policy: always_deny` is denied at the deny step. | step 2 | N/A | - | NO | TS SDK custom-tool option; harness tools are in-process Python (tools/base.py). |
| SDK-22-07 | An `ask` rule match sends the call to `canUseTool`, even in `bypassPermissions`. | step 3 | SAME | approvals.py:24-48 `always_ask` (delete_upload, send) asked even in auto_allow: approvals.py:93; config.py:240 | NO | Fixed categories only (SDK-22-01). |
| SDK-22-08 | Tools that need user interaction (`AskUserQuestion`, MCP tools flagged `requiresUserInteraction`) always go to the callback even if an allow rule matches; in `dontAsk` they are denied. | step 3 | SAME | ask_user -> approvals.py:113-118 (returns None unless interactive); tools/user.py:124-134 (no answer -> "(no answer)") | NO | MCP half N/A (no MCP client). |
| SDK-22-09 | Org-managed connector tools set to `ask` always reach the callback with reason "Your organization requires approval for this tool"; denied in dontAsk. | step 3 | N/A | - | NO | claude.ai connector admin; no connectors in the harness. |
| SDK-22-10 | TS `always_ask` custom tools: no allow rule (not even allowedTools) approves them; dontAsk denies; auto/plan/bypass can approve before the callback in listed cases. | step 3 | N/A | - | NO | TS SDK custom-tool policy. Closest harness concept is `always_ask` (SDK-22-07). |
| SDK-22-11 | `bypassPermissions` approves everything reaching step 4 except critical-path removals and Bash flagged "Dangerous rm operation not ruled out", which fall through. | step 4 | PARTIAL | auto_allow approves all but always_ask: approvals.py:93-95 | ADOPT | Same gap as SDK-22-04: no dangerous-rm carve-out in auto_allow. |
| SDK-22-12 | `acceptEdits` auto-approves the listed file operations at step 4. | step 4 | DIFFERENT | prompts.py:76-78 and approvals.py:66-88: write/edit in /work never ask, in every mode | NO | Harness design: /work is sandboxed and git-checkpointed per message (api.py:109, workspace.py:71-77), so edits are always reversible. |
| SDK-22-13 | In `plan` mode file-edit tools always go to `canUseTool`, whatever the allow rules say. | step 4 | MISSING | no plan mode; `plan_preview` (orchestrator.py:234,438-445) is a separate planning call, not a permission mode | CHECK | See SDK-22-41. |
| SDK-22-14 | In other modes an unresolved call falls through to the next step. | step 4 | SAME | approvals.py:99-111 (interactive path) | NO | |
| SDK-22-15 | An allow rule approves the call; calls a tool approves itself (reads inside working dirs, read-only Bash) also resolve here with no rule. | step 5 | SAME | read-only tools never ask: approvals.py:66-88 (only bash classified); tools/base.py:33 `read_only`; fs.py:205 | NO | |
| SDK-22-16 | Critical-path removals are not approved by any allow rule; "Dangerous rm" commands are not approved by `Bash` / `Bash(*)`; what happens next depends on mode (SDK auto mode denies without calling the callback). | step 5 | PARTIAL | see SDK-22-04 | ADOPT | |
| SDK-22-17 | An allow rule never approves a read from a network path. | step 5 | SAME | sandbox.py:270-277 (paths outside /work and /spill refused); tools/web.py:85 (localhost/private addresses refused) | NO | Different mechanism, same effect. |
| SDK-22-18 | Step 6: anything unresolved goes to `canUseTool`; in dontAsk this step is skipped and the call denied (an installed mod can still approve some). | step 6 | SAME | approvals.py:96-98 (deny_all), :99-111 (interactive) | NO | Mods N/A. |
| SDK-22-19 | TS `permissionPrompts: 'none'`: callback not called; a PermissionRequest hook may still decide, else deny (v2.1.259+). | step 6 | N/A | - | NO | TS-only option. |
| SDK-22-20 | Unanswered approval must not hang forever; in the SDK default mode an unapproved call is denied. | step 6 / default mode | SAME | approvals.py:104-106 (600 s timeout -> denied); approvals.py:59 | NO | |
| SDK-22-21 | TS SDK warns once (`CLAUDE_SDK_CAN_USE_TOOL_SHADOWED`) when bypassPermissions or bare-name `allowedTools` entries make the callback unreachable; scoped entries, acceptEdits and settings-file rules do not trigger it; the warning blocks nothing. | How evaluated | MISSING | no start-up warning when ARCNAVE_AUTO_APPROVE=1 silences approvals (approvals.py:60) | CHECK | Cheap: log one line at start when auto_allow is on so a UI deployment never runs it unnoticed. |
| SDK-22-22 | To check calls that are auto-approved, put the check in a PreToolUse hook, not in the callback. | How evaluated | SAME | orchestrator.py:575 (every call), :309 (parallel read-only group too) | NO | |
| SDK-22-23 | `allowed_tools` / `disallowed_tools` add entries to the allow / deny lists; naming a task-tracking tool in allowed_tools opts the session in; unlisted tools stay available and fall through to the mode. | Allow and deny rules | PARTIAL | tool_allowlist hides tools (orchestrator.py:111,499; api.py:100 AGENT_TOOLS) | NO | Harness allowlist = which tools exist, not which are pre-approved. |
| SDK-22-24 | `disallowed_tools=["Bash"]` removes the tool definition from the request; Claude cannot see or try it. | Allow and deny rules | SAME | orchestrator.py:499 `self.tools.schemas(self.tool_allow)`; subagents.py:63 subset | NO | |
| SDK-22-25 | A scoped deny `Bash(rm *)` keeps Bash but denies matching calls in every mode, including bypass; `/bin/rm` does not match "as written". | Allow and deny rules | MISSING | approvals.py:19 regex asks (not denies) and can be auto-approved | ADOPT | Same item as SDK-22-05; note the "as written" limit: pattern rules are bypassable, so keep the sandbox as the real boundary. |
| SDK-22-26 | `disallowed_tools=["*"]` removes every tool; deny rules accept tool-name globs (`*`, `mcp__*`). | Allow and deny rules | SAME | tool_allowlist `[]` = no tools (orchestrator.py:234 checks `!= []`; tools/base.py schemas) | NO | |
| SDK-22-27 | Allow-rule globs only after a literal `mcp__<server>__` prefix; `["*"]` or `["mcp__*"]` in allow is ignored. | Allow and deny rules | N/A | - | NO | No MCP tools in the harness. |
| SDK-22-28 | `Edit(path)` rules cover every built-in file-writing tool (Write, NotebookEdit); a `Write(path)` rule is never matched. | Allow and deny rules | MISSING | no path rules | CHECK | Only matters if path rules are added (SDK-22-29). |
| SDK-22-29 | Path anchors: `//path` = absolute filesystem path; `/path` = relative to the rule's source (for SDK options, the session cwd). | Allow and deny rules | MISSING | - | CHECK | If added, protect `/work/docs/**` (uploaded originals) and `/work/.git/**` from write/edit. |
| SDK-22-30 | Auto-approved calls (acceptEdits, bypass, allow rule) never reach `canUseTool`, so checks placed there are silently skipped. | Allow and deny rules, warning | SAME | orchestrator.py:581-592 only asks for classified calls; hooks run first (:575) | NO | |
| SDK-22-31 | Calls no allow rule approves: AskUserQuestion / interaction-required tools, `always_ask` custom tools, recognised critical-path rm/rmdir (decisionReason starts "Dangerous rm"); a bare-name entry approves all other calls of that tool; a scoped entry only matching calls. | warning | PARTIAL | ask_user always interactive (approvals.py:117); always_ask (approvals.py:24-48); no critical-path class | ADOPT | Critical-path part = SDK-22-04. |
| SDK-22-32 | For a locked-down headless agent pair `allowedTools` with `permissionMode: "dontAsk"`: listed tools run, everything that would prompt is denied. | Allow and deny rules | DIFFERENT | benches use auto_allow: bench/harbor_runner.py:165, eval/runner.py:276; config.yaml:32 empties always_ask | NO | Owner's benchmarks run in throwaway containers/workspaces; TB needs rm/network, so bypass-like is the deliberate choice. `deny_all` exists (approvals.py:96-98) for other headless uses. |
| SDK-22-33 | Calls that need no approval in default mode run whether listed or not (read-only Bash, Agent, reads in working dirs); to hide a tool fully, deny its bare name. | Allow and deny rules | SAME | approvals.py:66-88; subagent tools need no approval (subagents.py:94-109) | NO | |
| SDK-22-34 | `allowed_tools` does not constrain bypassPermissions: every unlisted tool is approved by the mode; use `disallowed_tools` to block specific tools under bypass. | warning | SAME | auto_allow approves every classified bash call (approvals.py:93-95); hiding through tool_allowlist | NO | |
| SDK-22-35 | Declarative allow/deny/ask rules in `.claude/settings.json` apply when the `project` setting source is on (default); an explicit `setting_sources` must include "project". | Allow and deny rules | N/A | settings come from config.yaml / config.ui.yaml (config.py:336-346) | NO | Claude Code settings-file layering; harness has one config file per deployment. |
| SDK-22-36 | Mode can be set at query start or changed during a streaming session. | Permission modes | PARTIAL | mode fixed per process from env (approvals.py:60) | CHECK | See SDK-22-46. |
| SDK-22-37 | From v2.1.302 a session starts in `default` unless a mode is set or `permissions.defaultMode` gives one; default denies any unapproved call that needs approval. | Permission modes | SAME | approvals.py:60 default `interactive`; timeout deny :104-106 | NO | |
| SDK-22-38 | Modes: `default` (no mode auto-approvals), `dontAsk` (deny instead of prompt), `acceptEdits` (auto-accept file edits and fs commands), `bypassPermissions` (no prompts except non-auto-approvable actions), `plan` (no source edits), `auto` (model classifier). | Available modes | PARTIAL | approvals.py:3-7: interactive ~ default, deny_all ~ dontAsk, auto_allow ~ bypassPermissions; no plan, no auto, no acceptEdits (edits never ask anyway) | CHECK | |
| SDK-22-39 | In dontAsk some calls are denied even with an allow rule (network-path reads etc.). | Available modes | SAME | deny_all denies every confirm (approvals.py:96-98) | NO | |
| SDK-22-40 | `bypassPermissions` still respects "actions no mode auto-approves" and (outside cloud sessions) `always_ask` custom tools. | Available modes | SAME | approvals.py:93 | NO | |
| SDK-22-41 | Plan mode: explore and plan without editing source files; edits prompt through the callback. | Available modes / Plan mode | MISSING | - (plan_preview is a pre-step only, off in UI: config.ui.yaml:40-45) | CHECK | Possible UI "plan first" toggle; not proven needed for chat/doc work. |
| SDK-22-42 | Subagent inheritance: a main session in plan mode keeps subagents in plan mode even if their definition says acceptEdits; plan holds so delegation cannot skip plan review. | Available modes, warning | SAME | subagents share the parent's gate: subagents.py:65 `approvals=ctx.approvals`; same settings hooks (orchestrator.py:142) | NO | Inherits whatever mode the process has. |
| SDK-22-43 | Subagent inherits plan/acceptEdits/auto/bypass from the parent; under default/dontAsk it runs in its own set mode, but a `bypassPermissions` value in a subagent definition is never applied (v2.1.267+), and `auto` only if available. | warning | SAME | subagents.py:62-66 (no per-kind mode; gate shared) | NO | A subagent can never be looser than the parent. |
| SDK-22-44 | Subagents may have other prompts and less constrained behaviour; inheriting bypass gives them full autonomous access; non-auto-approvable actions still apply. | warning | SAME | always_ask still applies through the shared gate (approvals.py:93) | NO | |
| SDK-22-45 | Set the mode at query time via `permission_mode` / `permissionMode`. | At query time | PARTIAL | ApprovalGate(mode=...) constructor (approvals.py:59) but api.py uses the global gate (api.py:40,102) | NO | One process-wide mode is acceptable for one owner. |
| SDK-22-46 | `set_permission_mode()` mid-session takes effect immediately for all later tool requests; pattern: start restrictive, loosen (e.g. to acceptEdits) after reviewing the approach. | During streaming | MISSING | no per-session mode switch in api.py routes (api.py:438-457) | CHECK | Would let the UI offer "auto-approve for this chat" instead of the env flag. |
| SDK-22-47 | acceptEdits auto-approves Edit/Write and `mkdir`, `touch`, `rm`, `rmdir`, `mv`, `cp`, `sed`; other Bash keeps normal permissions. | Accept edits | DIFFERENT | rm/rmdir always classified `delete` (approvals.py:19,84-85); mkdir/mv/cp/sed never ask | NO | Harness asks for deletes in every non-auto mode; stricter on rm, looser on the rest (reversible via git). |
| SDK-22-48 | acceptEdits applies only inside the working dir or `additionalDirectories`. | Accept edits | SAME | sandbox.py:270-277; bwrap binds only /work writable (sandbox.py:118-120) | NO | |
| SDK-22-49 | acceptEdits does not auto-approve: paths outside scope, writes to protected paths, critical-path rm/rmdir, `touch` with options/globs/`timeout 5`/`LANG=C` prefixes. | Accept edits | PARTIAL | outside scope refused (sandbox.py:273); no protected paths: /work/.git lives inside the writable workspace (workspace.py:27-33) and fs write/edit do not block it (tools/fs.py:40-41) | ADOPT | Protect `/work/.git` (the rewind checkpoints) from write/edit/rm in every mode. |
| SDK-22-50 | dontAsk converts every prompt into a denial without calling the callback; pre-approved tools (allowed_tools, allow rules, hooks) and no-approval calls run. | Don't ask | SAME | approvals.py:96-98 | NO | |
| SDK-22-51 | dontAsk denies even with an allow rule (or hook allow): org-ask connectors, interaction tools, always_ask tools, network-path reads, critical-path removals; the detection can miss some commands. | Don't ask | SAME | deny_all denies every confirm and ask (approvals.py:96-98,117) | NO | |
| SDK-22-52 | Use dontAsk for a fixed, explicit tool surface in a headless agent; a hard deny beats relying on the callback being absent. | Don't ask | PARTIAL | deny_all exists but nothing selects it; headless runs use auto_allow (bench/harbor_runner.py:165) | NO | Owner's benchmark choice (SDK-22-32). |
| SDK-22-53 | bypass auto-approves everything except non-auto-approvable actions; hooks still run and can block. | Bypass | SAME | hooks before gate (orchestrator.py:575-581) | NO | |
| SDK-22-54 | On Linux/macOS Claude Code refuses to start bypass as root or under sudo outside a recognised sandbox; the query fails before the first turn. | Bypass | PARTIAL | tools refuse to run without a working sandbox (sandbox.py:77-80,280-285 fail-closed); but the harness service runs as root with no `User=` (systemd/arcnave-harness.service:4-10) and auto_allow does not check the uid | ADOPT | Add `User=` to the harness unit (vLLM unit already has `User=%i`, systemd/arcnave-vllm.service:5) and refuse auto_allow as root unless backend is bwrap. |
| SDK-22-55 | Bypass: full system access; only in controlled environments; deny rules, explicit ask rules and hooks evaluated before the mode still block; org-ask, interaction tools, critical-path rm still reach the callback; cross-session messaging safeguards still apply. | Bypass, warning | PARTIAL | hooks + always_ask hold (orchestrator.py:575; approvals.py:93); no deny rules, no critical-path class | ADOPT | Covered by SDK-22-04/05. Cross-session messaging N/A. |
| SDK-22-56 | Plan mode: edits are never auto-approved, even with an allow rule or a hook `allow`. | Plan mode | MISSING | - | CHECK | |
| SDK-22-57 | While auto mode is available, commands run during planning go to the classifier instead of the callback; the classifier can approve read-only calls like an un-allowed WebFetch. | Plan mode | N/A | - | NO | Depends on Anthropic's auto-mode classifier. |
| SDK-22-58 | TS: `allowDangerouslySkipPermissions: true` with plan mode still sends edits to the callback; to switch plan -> bypass later, the flag must be set from the start. | Plan mode, note | N/A | - | NO | TS SDK option. Underlying idea (bypass must be enabled at launch, not escalated mid-session) matches the env-only auto_allow (approvals.py:60). |
| SDK-22-59 | Claude may use AskUserQuestion during planning to clarify requirements. | Plan mode | SAME | ask_user tool (tools/user.py; AGENT_TOOLS tools/__init__.py:10) | NO | |
| SDK-22-60 | Auto mode: a classifier model reviews shell commands and network requests before they run and allows or blocks each. | Auto mode | MISSING | regex classifier (approvals.py:19-22) + network allowlist proxy (netproxy.py:84-89); denial counters copied from auto mode (orchestrator.py:790-806) | CHECK | A Qwen-based classifier is not proven; keep regex + sandbox. |
| SDK-22-61 | Switching to a model that auto mode does not support drops the session to `default` with a `system`/`status` message; returning needs a supported model plus an explicit `set_permission_mode("auto")`; while unsupported, that call fails with a fixed error (v2.1.299+). | Auto mode | N/A | - | NO | Single served model. |
| SDK-22-62 | General rule: the permission system is defence in depth on top of, not instead of, the evaluation order; pattern rules can miss commands ("can miss some commands"). | Bypass / Don't ask | SAME | sandbox is the real boundary: sandbox.py:115-134 (bwrap, read-only system, private /work) | NO | |

## 23 Intercept and control agent behavior with hooks
URL: https://code.claude.com/docs/en/agent-sdk/hooks.md | fetched: 2026-10-29 | raw: inv/raw/SDK/hooks.txt (858 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| Intercept and control agent behavior with hooks (intro, 5 uses) | 1 |
| How hooks work (steps 1-5, .env example, Windows path note, Write/Edit-vs-Bash warning) | 6 |
| Available hooks (event table) | 12 |
| Configure hooks | 2 |
| Matchers (option table) | 4 |
| Callback functions: Inputs | 4 |
| Callback functions: Outputs (+ decision-priority note) | 7 |
| Asynchronous output | 1 |
| Examples (heading) | 0 (container heading; examples below) |
| Modify tool input | 3 |
| Add context and block a tool | 2 |
| Auto-approve specific tools | 1 |
| Register multiple hooks | 2 |
| Filter with multi-tool matchers | 0 (matcher semantics folded into SDK-23-23) |
| Track subagent activity | 1 |
| Make HTTP requests from hooks | 1 (+ verification in SDK-23-50) |
| Forward notifications to Slack | 3 |
| Fix common issues (heading) | 0 (container heading) |
| Hook not firing | 3 |
| Matcher not filtering as expected | 1 |
| Hook timeout | 11 |
| Tool blocked unexpectedly | 1 |
| Modified input not applied | 0 (folded into SDK-23-34/35) |
| Session hooks not available in Python | 1 |
| Subagent permission prompts multiplying | 1 |
| Recursive hook loops with subagents | 1 |
| systemMessage not appearing in output | 2 |
| Related resources | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-23-01 | Hooks are callbacks on agent events used to block dangerous operations, log/audit tool calls, transform inputs/outputs (sanitise, inject credentials, redirect paths), require human approval, and track the session lifecycle. | intro | PARTIAL | command hooks: hooks.py:355-443; built-in Python hooks: hooks.py:134-343 | NO | Summary row; detail below. |
| SDK-23-02 | Flow: an event fires, the SDK collects hooks registered for that event (options.hooks plus shell hooks from enabled setting sources), matchers filter, callbacks run, each returns a decision. | How hooks work | SAME | config.py:255-258 (`settings().hooks`); hooks.py:383-391 (collect + match), :404-443 (run, decide) | NO | One source (config file) instead of options + settings files. |
| SDK-23-03 | A hook with no matcher runs for every event of its type. | How hooks work | SAME | hooks.py:376 (`""`/`"*"`/None match all) | NO | |
| SDK-23-04 | The callback gets the tool name, its arguments, the session id and event details, and returns allow / block / modify input / inject context. | How hooks work | PARTIAL | payload hooks.py:409-414 (session_id, transcript_path, cwd, hook_event_name, tool_name + fields); only block + context are read back (hooks.py:430-438) | ADOPT | Missing: modify input (SDK-23-31/34). |
| SDK-23-05 | Deny pattern: PreToolUse with a `Write\|Edit` matcher inspects `file_path` and returns `permissionDecision: "deny"` plus `permissionDecisionReason`; returning `{}` allows. | How hooks work (example) | SAME | hooks.py:431-435; tests/test_claude_core.py:404-441 | NO | |
| SDK-23-06 | A path check written for `/` separators misses Windows backslash paths (`C:\project\.env`): path-based hooks must normalise paths. | How hooks work | N/A | harness tools take sandbox paths `/work/...` only (sandbox.py:260-277) | NO | Linux-only paths. |
| SDK-23-07 | A `Write\|Edit` matcher does not see a Bash command that writes the same file; block Bash writes with the sandbox configuration, not the hook. | How hooks work, warning | SAME | bwrap: read-only system, writable /work only (sandbox.py:115-134) | NO | Same lesson: hooks are not the security boundary. |
| SDK-23-08 | Events in both SDKs: PreToolUse (can block or modify), PostToolUse, PostToolUseFailure, UserPromptSubmit, Stop, SubagentStart, SubagentStop, PreCompact, PermissionRequest, Notification. | Available hooks | PARTIAL | command events: PreToolUse, PostToolUse, Stop, SubagentStop only (hooks.py:357; orchestrator.py:320-364) | ADOPT | Next most useful: PostToolUseFailure, UserPromptSubmit, PreCompact; call sites exist (orchestrator.py:218, 483-492, 631). |
| SDK-23-09 | PostToolUseFailure fires on tool execution failure (handle or log errors). | Available hooks | MISSING | built-in ErrorHook only (hooks.py:266-283); errors are `[error]` strings (tools/base.py:85-88) | ADOPT | Fire when the result starts with `[error]` or bash exit != 0 and not benign (hooks.py:290-299). |
| SDK-23-10 | UserPromptSubmit fires for every prompt, including turns Claude Code starts itself; used to inject context. | Available hooks | MISSING | built-in pushback check only (hooks.py:212-218; orchestrator.py:218) | CHECK | |
| SDK-23-11 | PreCompact fires on a compaction request (e.g. archive the full transcript first); PostCompact (TS) fires after, with the summary. | Available hooks | PARTIAL | the full trajectory is always on disk (trajectory.py:23-27) and compaction is recorded (orchestrator.py:484-486); no hook point | NO | Archiving need is already met. |
| SDK-23-12 | SubagentStart / SubagentStop track subagent spawn and completion. | Available hooks | PARTIAL | SubagentStop yes (orchestrator.py:353); no SubagentStart | NO | |
| SDK-23-13 | PermissionRequest fires when a call needs a permission decision (custom permission handling). | Available hooks | MISSING | approval goes straight to the gate (orchestrator.py:581-584) | CHECK | Would let a script approve or deny instead of the UI. |
| SDK-23-14 | Notification forwards agent status messages (Slack, PagerDuty). | Available hooks | DIFFERENT | every action is a bus event streamed over SSE (events.py:12-29; api.py:192) | NO | UI-first design; external forwarding not needed. |
| SDK-23-15 | TS-only events: PostToolBatch, UserPromptExpansion, MessageDisplay, StopFailure, PostCompact, PreModelSwitch, PostModelSwitch, PermissionDenied, SessionStart, SessionEnd, Setup, TeammateIdle, TaskCreated, TaskCompleted, Elicitation, ElicitationResult, ConfigChange, InstructionsLoaded, WorktreeCreate, WorktreeRemove, CwdChanged, FileChanged, DirectoryAdded. | Available hooks | MISSING | - | NO | Most depend on Claude Code features the harness lacks (worktrees, teams, model switch, MCP elicitation). |
| SDK-23-16 | StopFailure: the turn ends with an API error instead of a normal stop (log or alert). | Available hooks | PARTIAL | orchestrator.py:241-248 records `stopped_by="error"` and emits a receipt | NO | No hook, but recorded. |
| SDK-23-17 | TaskCompleted can require passing tests before a task closes. | Available hooks | PARTIAL | Stop hook can block finishing (orchestrator.py:350-364, cap 8 at :42); completion gate behind a flag (orchestrator.py:414-431) | NO | Stop hook covers the same need. |
| SDK-23-18 | PermissionDenied (TS) fires when auto mode denies a call; `retry: true` is ignored for no-verdict denials. | Available hooks | N/A | - | NO | Auto-mode classifier only. |
| SDK-23-19 | SessionStart / SessionEnd for setup and cleanup (TS callbacks; in Python only via settings shell hooks). | Available hooks / Session hooks | PARTIAL | bus events `session_start` / `session_end` (orchestrator.py:152,876); job cleanup at run end (orchestrator.py:407-412) | NO | |
| SDK-23-20 | Hooks are passed as a map: event name -> array of matchers, each with an optional filter and its callbacks. | Configure hooks | SAME | config.py:255-258; hooks.py:385-390 | NO | |
| SDK-23-21 | Keys are hook event names (`PreToolUse`, `PostToolUse`, `Stop`). | Configure hooks | SAME | hooks.py:371 `self.config.get(event)` | NO | |
| SDK-23-22 | The matcher is tested against the event's filter field: the tool name for tool events, the notification type for Notification, and so on. | Matchers | SAME | hooks.py:374-381 (tool name); Stop/SubagentStop pass None (orchestrator.py:356) | NO | |
| SDK-23-23 | Matcher semantics follow settings-file matchers (exact-string path or regex): `Write\|Edit\|NotebookEdit` is an exact list; `^mcp__` is a regex that matches any name starting with `mcp__`, so regex matching is unanchored. | Matchers / Filter with multi-tool matchers | DIFFERENT | hooks.py:379 uses `re.fullmatch`, so a prefix regex such as `^mcp__` or `web` never matches a longer name | ADOPT | Exact-list when the matcher is only letters/digits/_/\|, else `re.search`. Small change. |
| SDK-23-24 | Matcher option `timeout` in seconds; omitted = the event's default timeout; SDK callbacks follow the `command` hook defaults. | Matchers | PARTIAL | per-hook `timeout` read (hooks.py:417) but the default is 60 s | ADOPT | See SDK-23-55. |
| SDK-23-25 | Target specific tools with a matcher whenever possible; no matcher = runs for every occurrence. | Matchers | SAME | hooks.py:376-381 | NO | Guidance; supported. |
| SDK-23-26 | Every hook input shares `session_id`, `cwd`, `hook_event_name`. | Inputs | SAME | hooks.py:409-410 | NO | Also sends `transcript_path`. |
| SDK-23-27 | `agent_id` / `agent_type` are populated when the hook fires inside a subagent. | Inputs | MISSING | subagent session id differs (subagents.py:60) but no agent_id / agent_type field | ADOPT | Cheap: pass depth/kind into the payload (orchestrator.py:353 already knows depth). |
| SDK-23-28 | A tool-use id correlates the PreToolUse and PostToolUse events of one call. | Inputs | MISSING | orchestrator.py:325,340 do not pass `tc.id` | ADOPT | One-line change: `tool_use_id=tc.id`. |
| SDK-23-29 | TS context carries an AbortSignal for cancellation; Python reserves the argument. | Inputs | N/A | command hooks end by subprocess timeout (hooks.py:396-400) | NO | |
| SDK-23-30 | Top-level output fields valid on every event: `systemMessage` (shown to the user) and `continue` (false stops the agent); some events discard or relocate them. | Outputs | MISSING | hooks.py:430-438 reads only decision/reason/additionalContext | ADOPT | `continue: false` gives hooks a clean stop; `systemMessage` becomes a UI event. |
| SDK-23-31 | PreToolUse `hookSpecificOutput`: `permissionDecision` = allow / deny / ask / defer, plus `permissionDecisionReason` and `updatedInput`. | Outputs | PARTIAL | only `deny` honoured (hooks.py:432) | ADOPT | `ask` -> approval gate; `updatedInput` -> rewritten args. `allow` must not skip later checks (SDK-22-03). |
| SDK-23-32 | `defer` ends the turn with a result whose `stop_reason` is `tool_deferred`, so the call can be resumed later. | Outputs | MISSING | - | NO | Needs a resumable-tool flow the harness lacks. |
| SDK-23-33 | PostToolUse: `additionalContext` appends to the tool result; `updatedToolOutput` replaces the output before Claude sees it (any tool, both SDKs); older `updatedMCPToolOutput` is MCP-only. | Outputs | PARTIAL | additionalContext becomes a harness note (orchestrator.py:347-348; hooks.py:436-438); no output replacement | ADOPT | Replacement enables redaction hooks (e.g. PII) on tool results. |
| SDK-23-34 | `updatedInput` with `allow` auto-approves the rewritten input, with `ask` shows it to the user, with no decision still applies through normal evaluation, and with `defer` is ignored. | Modify tool input / Modified input not applied | MISSING | - | ADOPT | Implement with SDK-23-31. |
| SDK-23-35 | Return a new object rather than mutating `tool_input`; `updatedInput` must sit inside `hookSpecificOutput`, which should name `hookEventName`. | Modify tool input / Modified input not applied | MISSING | - | ADOPT | Contract detail for SDK-23-31. |
| SDK-23-36 | TS PostToolUse may return `classifierContext`, a short note for the auto-mode classifier (TS SDK v0.3.236+). | Outputs | N/A | - | NO | Auto-mode classifier only. |
| SDK-23-37 | Return `{}` to allow without changes; SDK callbacks use the same JSON output format as shell command hooks. | Outputs | SAME | hooks.py:423-438 (exit 0 with no JSON = continue) | NO | |
| SDK-23-38 | When several PreToolUse hooks disagree, priority is deny > defer > ask > allow. | Outputs, note | SAME | hooks.py:420-435 (any block wins) | NO | Keep this order when ask/allow are added. |
| SDK-23-39 | Async output (`async: true`, optional `asyncTimeout` in ms) lets the agent continue without waiting; async hooks cannot block, modify or inject context, so use them only for side effects. | Asynchronous output | MISSING | every command hook is awaited (hooks.py:416-418) | CHECK | Useful only for slow logging hooks. |
| SDK-23-40 | Verify a redirect hook by checking that the tool result names the rewritten path (macOS forbids a root-level `/sandbox`). | Modify tool input | N/A | - | NO | Verification step for an unimplemented feature. |
| SDK-23-41 | Block pattern: `deny` stops the call, `permissionDecisionReason` tells the model, `systemMessage` tells the user. | Add context and block | PARTIAL | reason reaches the model (prompts.py:145; orchestrator.py:333); nothing user-facing | ADOPT | Part of SDK-23-30. |
| SDK-23-42 | Verify a block by checking that the tool result contains the reason and no file was created. | Add context and block | SAME | tests/test_claude_core.py:404-423 | NO | |
| SDK-23-43 | A PreToolUse `allow` can auto-approve read-only tools (Read, Glob, Grep), still not reads from network paths. | Auto-approve specific tools | DIFFERENT | read-only tools never need approval (approvals.py:66-88) | NO | |
| SDK-23-44 | Matching hooks for one event run in parallel; the most restrictive permission result applies; completion order is non-deterministic, so each hook must work independently. | Register multiple hooks | DIFFERENT | hooks run one after another (hooks.py:416-418) | NO | Sequential is safe; it only adds timeouts together. |
| SDK-23-45 | Several entries with omitted matchers act as independent global checks (authorisation, validation, audit). | Register multiple hooks | SAME | hooks.py:385-390 | NO | |
| SDK-23-46 | SubagentStop input carries `agent_id`, `agent_transcript_path`, `stop_hook_active`. | Track subagent activity | PARTIAL | `stop_hook_active` and the subagent's own `transcript_path` are passed (orchestrator.py:356; hooks.py:409); no agent_id | ADOPT | With SDK-23-27. |
| SDK-23-47 | Hooks may do async work such as HTTP; catch errors inside the hook rather than letting them propagate; run blocking calls off the event loop. | Make HTTP requests | SAME | hooks.py:394-402 (errors caught), :418 `asyncio.to_thread` | NO | |
| SDK-23-48 | Notification types in SDK sessions: `permission_prompt` once a request has waited about 6 s on the callback (TS SDK v0.3.233+, Python v0.2.139+); `elicitation_complete`, `elicitation_response`; `plugin_notification` from a mod. Others (`idle_prompt`, `auth_success`, `elicitation_dialog`) come only from interactive UI. | Forward notifications | PARTIAL | approval_request is emitted at once (approvals.py:102) | NO | No 6 s nudge; the UI shows the request immediately. |
| SDK-23-49 | Each notification has `message` and optionally `title`; Notification hooks do not change agent behaviour. | Forward notifications | N/A | - | NO | No Notification hook. |
| SDK-23-50 | Verify a webhook or notification hook by watching the endpoint after a tool runs. | HTTP / Slack examples | N/A | - | NO | Verification step only. |
| SDK-23-51 | Hook not firing: event names are case-sensitive; the matcher must match the tool name exactly; the hook must sit under the right event key. | Hook not firing | SAME | hooks.py:371,379 | NO | |
| SDK-23-52 | `Stop` ignores matchers; Notification and SubagentStop match other fields. | Hook not firing | SAME | orchestrator.py:356 passes no tool name; hooks.py:376 | NO | |
| SDK-23-53 | Hooks may not fire when the run hits `max_turns`, because the session ends first. | Hook not firing | SAME | Stop hook skipped on a forced final (orchestrator.py:527) | NO | Same behaviour on budget stops. |
| SDK-23-54 | Matchers match tool names only; filter by path inside the hook via `tool_input.file_path`. | Matcher not filtering | SAME | tool_input passed (orchestrator.py:325) | NO | |
| SDK-23-55 | Default hook timeout: 600 s for most events; 30 s for UserPromptSubmit, PreModelSwitch, PostModelSwitch; 10 s for MessageDisplay; SessionEnd runs under a 1.5 s shutdown budget. | Hook timeout | DIFFERENT | default 60 s (hooks.py:417; config.py:256) | ADOPT | Use 600 s for tool and stop events. |
| SDK-23-56 | A timed-out callback is cancelled, its output discarded, and the session continues instead of hanging. | Hook timeout | SAME | hooks.py:399-400 (TimeoutExpired -> exit -1, logged) | NO | |
| SDK-23-57 | PreToolUse timeout BLOCKS the tool call; if no other hook denied, the tool result says the hook did not respond before its timeout, and the turn continues (since v2.1.210; before, it counted as a user rejection that stalled unattended runs). | Hook timeout | DIFFERENT | timeout -> exit -1 -> "logged, the run continues" and the tool RUNS (hooks.py:399-400,439-440) | ADOPT | Fail-open today: a slow security hook is silently skipped. Block with a "hook timed out" result instead. |
| SDK-23-58 | If another hook already denied, its reason still reaches Claude, and the timeout text may follow. | Hook timeout | SAME | reasons joined (hooks.py:415,442) | NO | |
| SDK-23-59 | PostToolUse / PostToolUseFailure timeout: the tool result is kept and the turn continues. | Hook timeout | SAME | orchestrator.py:336-348 (a timeout never blocks) | NO | |
| SDK-23-60 | UserPromptSubmit / UserPromptExpansion timeout blocks the prompt with a message naming the hook and the timeout; the session continues (before v2.1.208 the query ended with `error_during_execution`). | Hook timeout | N/A | - | NO | No UserPromptSubmit hook (SDK-23-10). |
| SDK-23-61 | Stop / SubagentStop timeout counts as no decision: the agent stops as if allowed, and other hooks' decisions still apply (v2.1.273+). | Hook timeout | SAME | exit -1 never blocks (hooks.py:439-440); other blocks still count (:420-435) | NO | |
| SDK-23-62 | SessionStart timeout = no output; PreModelSwitch timeout blocks the switch; other events (Notification, PreCompact, PostModelSwitch) log the failure and continue. | Hook timeout | N/A | - | NO | Events not implemented. |
| SDK-23-63 | The first Stop/SessionStart timeout in the main session adds one informational message that the driving app did not respond; later timeouts do not repeat it. | Hook timeout | PARTIAL | every hook run is in the trajectory (orchestrator.py:366-368) but nothing reaches the UI | CHECK | |
| SDK-23-64 | Interrupting the query while a callback is pending cancels the pending tool call (since v2.1.208). | Hook timeout | PARTIAL | POST /sessions/{id}/cancel cancels the task (api.py:340-345), so the tool never runs; the hook subprocess keeps running until its timeout (hooks.py:418 `to_thread`) | NO | Effect matches; the orphan is bounded by the timeout. |
| SDK-23-65 | A callback that needs more time: raise its matcher's `timeout` and handle cancellation gracefully. | Hook timeout | SAME | per-hook timeout (hooks.py:417) | NO | |
| SDK-23-66 | Tool blocked unexpectedly: look for `deny` returns, log `permissionDecisionReason`, check for an over-broad (empty) matcher. | Tool blocked unexpectedly | SAME | every run logged with exit code and stderr (hooks.py:419,440; orchestrator.py:366-368) | NO | |
| SDK-23-67 | Python SDK lacks SessionStart/SessionEnd callbacks: use settings shell hooks (include the `project` source) or the first received message as the trigger. | Session hooks not available in Python | N/A | - | NO | SDK packaging detail. |
| SDK-23-68 | Several subagents may each ask for permission; avoid repeated prompts with PreToolUse auto-approve hooks or permission rules, which subagents inherit from the parent. | Subagent permission prompts | PARTIAL | subagents share the gate (subagents.py:65) and hooks (orchestrator.py:142); no "approve once for this session" memory | CHECK | Parallel wide_research subagents (subagents.py:112-125) can each raise the same prompt. |
| SDK-23-69 | A UserPromptSubmit hook that spawns subagents can loop forever; track subagent state or scope the hook to the top-level session. | Recursive hook loops | SAME | subagents cannot spawn subagents (subagents.py:53-55); Stop-block cap 8 (orchestrator.py:42,354) | NO | |
| SDK-23-70 | `systemMessage` is for the user, not the model; to give the model context return `additionalContext`. | systemMessage not appearing | PARTIAL | additionalContext SAME (hooks.py:436-438); no systemMessage | ADOPT | With SDK-23-30. |
| SDK-23-71 | Hook output surfaces in the stream only for some events (only SessionStart/Setup before v2.1.227; otherwise via `includeHookEvents`); to surface hook decisions reliably, log them separately or use a dedicated channel. | systemMessage not appearing | SAME | `hook_command` trajectory records (orchestrator.py:366-368); `hook` bus events to the UI (orchestrator.py:871-873) | NO | |

## 24 Rewind file changes with checkpointing
URL: https://code.claude.com/docs/en/agent-sdk/file-checkpointing.md | fetched: 2026-10-29 | raw: inv/raw/SDK/file-checkpointing.txt (667 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| Rewind file changes with checkpointing (intro, WARNING) | 3 |
| How checkpointing works (incl. NOTE) | 5 |
| Implement checkpointing (steps 1-3, CLI) | 7 |
| Common patterns (lead-in) | 0 |
| Checkpoint before risky operations | 1 |
| Multiple restore points | 1 |
| Try it out (steps 1-3, TIP) | 1 |
| Limitations (table) | 5 |
| Troubleshooting (heading) | 0 |
| Checkpointing options not recognized | 1 |
| User messages don't have UUIDs | 1 |
| "No file checkpoint found for this message" error | 1 |
| "File rewinding is not enabled" error | 1 |
| "ProcessTransport is not ready for writing" error | 1 |
| Next steps | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-24-01 | File checkpointing tracks changes made through the Write, Edit and NotebookEdit tools in a session and can rewind files to any earlier state. | intro | SAME | harness/api.py:109 (`ws.checkpoint` before each user message), harness/workspace.py:71-77 (git commit, empty if nothing changed), 86-91 (`rewind_files`) | NO | Harness snapshots the whole /work tree with git, not per tool. |
| SDK-24-02 | `rewindFiles()` does not undo `sed -i` or other Bash changes unless Write/Edit had touched that file in the main conversation. | intro WARNING | DIFFERENT | harness/workspace.py:52-53, 71-77 (git also covers files changed by bash and scripts) | NO | Harness is broader on purpose (docs/18). |
| SDK-24-03 | Subagent edits are not tracked; edits from a skill with `context: fork` running in the foreground are. | intro WARNING | DIFFERENT | harness/subagents.py:61 (subagents write the same /work, so the git checkpoint covers them) | NO | Broader on purpose. |
| SDK-24-04 | When enabled, the SDK backs a file up before Write/Edit/NotebookEdit modifies it; user messages in the stream carry a checkpoint UUID used as the restore point. | How checkpointing works | SAME | harness/workspace.py:62-84 (checkpoint = commit "checkpoint <sid> turn <N>"; restore point = user message number), harness/api.py:297-302 | NO | Mapped: turn number instead of UUID. |
| SDK-24-05 | Rewinding files does not rewind the conversation; history and context stay intact after `rewindFiles()` / `rewind_files()`. | How checkpointing works NOTE | SAME | harness/api.py:309-332 (`files` and `conversation` are separate flags; either can be done alone) | NO | |
| SDK-24-06 | A rewind deletes the files Claude created and restores the files it modified to their content at that checkpoint. | How checkpointing works | PARTIAL | harness/workspace.py:46-50 (`git read-tree -u --reset <ref>` puts the WHOLE workspace back: new files removed, changed files restored), 22-24 (one workspace per user and name, shared by all that user's chats) | CHECK | Rewinding chat A to its message N also undoes everything chat B did in the same workspace since then. Claude restores only what that session touched. Restrict the restore to paths changed by this session's turns, or give each chat its own workspace. |
| SDK-24-07 | A tracked path that is a symlink, hard link or other non-regular file is skipped, as is a file whose parent directory no longer resolves to its checkpoint-time location or whose backup cannot be read safely (v2.1.216+; before, rewinds wrote and deleted through links). | How checkpointing works | PARTIAL | harness/workspace.py:46-50 (git restores link entries as links) | CHECK | Not verified how `read-tree -u` behaves with a symlink planted by the agent that points outside /work; see Doubts. |
| SDK-24-08 | `RewindFilesResult` counts every skipped path in `skippedLinks`. | How checkpointing works | PARTIAL | harness/workspace.py:86-91 (returns ok, ref and git output; no list of restored, deleted or skipped files) | NO | A file list would let the UI say what changed. |
| SDK-24-09 | Use: enable it in options, capture checkpoint UUIDs from the stream, call `rewindFiles()` / `rewind_files()` to restore. | Implement checkpointing | SAME | harness/api.py:287-337 (`POST /sessions/{id}/rewind`) | NO | Always on in the chat API; no option. |
| SDK-24-10 | Options: `enable_file_checkpointing=True` / `enableFileCheckpointing: true`, plus `extra_args={"replay-user-messages": None}` / `extraArgs: {'replay-user-messages': null}` to get user-message UUIDs in the stream; the examples also use `permissionMode: "acceptEdits"`. | step 1 | N/A | - | NO | SDK option names. |
| SDK-24-11 | Each user message in the stream has a UUID that is a checkpoint; rewinding to the first one restores the tracked files to their original state. | step 2 | SAME | harness/workspace.py:62-69 (`next_turn`), harness/api.py:298-302 (`user_turn` 1 = before the first message) | NO | |
| SDK-24-12 | The session ID is only needed to rewind after the stream completes; rewinding during the stream needs only the checkpoint UUID. | step 2 | DIFFERENT | harness/api.py:303-305 (rewind refused with 409 while a run is in progress) | NO | Stop first, then rewind: safer with a shared sandbox. |
| SDK-24-13 | To rewind after the stream: resume the session with an empty prompt, call rewind with the UUID from inside the response loop, and enable checkpointing on the resumed session too. | step 3 | SAME | harness/api.py:312-319 (loads the saved session when it is not in memory) | NO | No dummy prompt needed. |
| SDK-24-14 | From the CLI: `CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING=true claude -p --resume <session-id> --rewind-files <checkpoint-uuid>`; the SDK sets the variable itself, bare `claude -p` does not. | step 3 | N/A | - | NO | |
| SDK-24-15 | `--rewind-files` is hidden from `claude --help` but works; on success it prints "Files rewound to state at message <uuid>" and exits without sending a prompt. | step 3 | N/A | - | NO | |
| SDK-24-16 | Verification: open the file before running, watch it change as the agent edits, then confirm it returns to the original after choosing rewind ("y/n" prompt). | Try it out | PARTIAL | tests/test_claude_tools.py:444, 467 (checkpoint, restore and rewind endpoint tested); harness/api.py:333-335 + harness/workspace.py:93-97 (turn numbering continues from the rewound point) | NO | Tested in unit tests; no test that a second chat's files survive a rewind (SDK-24-06). |
| SDK-24-17 | Pattern "checkpoint before risky operations": keep only the latest checkpoint, updated before each agent turn; on an error or failed validation rewind to it at once and stop the loop. | Checkpoint before risky operations | MISSING | harness/orchestrator.py:241-248 (an error ends the run; files stay as they are) | NO | Rewind stays a user decision; no automatic revert. |
| SDK-24-18 | Pattern "multiple restore points": store every checkpoint with metadata (description, timestamp) and rewind to any of them, e.g. keep a refactor and undo later tests. | Multiple restore points | PARTIAL | harness/workspace.py:76 (each checkpoint commit has its turn number and session id); harness/api.py:438-458 (no endpoint lists the checkpoints) | NO | The client must count user messages itself. |
| SDK-24-19 | Limitation: Bash command changes are not undone, except in files the main conversation already edited with Write/Edit. | Limitations | DIFFERENT | (as SDK-24-02) | NO | |
| SDK-24-20 | Limitation: subagent edits are not tracked (except a foreground `context: fork` skill); a rewind reverts them only in files the main conversation edited; use git for the rest. | Limitations | DIFFERENT | (as SDK-24-03) | NO | The harness already does the "use git" advice. |
| SDK-24-21 | Limitation: checkpoints are tied to the session that created them. | Limitations | PARTIAL | harness/workspace.py:62-84 (commits are labelled per session, but the restore acts on the shared workspace) | CHECK | Same issue as SDK-24-06. |
| SDK-24-22 | Limitation: file content only; creating, moving or deleting directories is not undone. | Limitations | SAME | harness/workspace.py:46-50 (git tracks files, not empty directories) | NO | Files under `.gitignore` (`.skills/`, `.cache/`, `__pycache__/`, `*.pyc`; workspace.py:31) are not restored either. |
| SDK-24-23 | Limitation: only local files; remote or network files are not tracked. | Limitations | SAME | harness/workspace.py:22-33 (only /work is a repo); harness/prompts.py:75-79 (outside actions need `confirm_action`) | NO | |
| SDK-24-24 | Troubleshooting: if `enableFileCheckpointing` or `rewindFiles()` is missing, upgrade (`pip install --upgrade claude-agent-sdk`, `npm install @anthropic-ai/claude-agent-sdk@latest`). | Options not recognized | N/A | - | NO | |
| SDK-24-25 | Troubleshooting: user messages without `uuid` mean `replay-user-messages` is not set. | User messages don't have UUIDs | N/A | - | NO | |
| SDK-24-26 | Troubleshooting "No file checkpoint found for this message": checkpointing was off on the original session or the session was not completed; capture the first UUID, finish the session, resume with an empty prompt, rewind once. | No file checkpoint found | SAME | harness/workspace.py:86-89 ("no checkpoint before user message N of session ..."), harness/api.py:333-337 (409 when nothing was rewound) | NO | |
| SDK-24-27 | Troubleshooting "File rewinding is not enabled": a non-interactive rewind ran without checkpointing (bare `claude -p --rewind-files`, or a resumed SDK session without the option); set the env var for the CLI, or the option on the resumed session. | File rewinding is not enabled | N/A | - | NO | |
| SDK-24-28 | Troubleshooting "ProcessTransport is not ready for writing": rewind was called after the response loop ended and the CLI connection closed; resume with an empty prompt and rewind on the new query. | ProcessTransport not ready | N/A | - | NO | |

## 25 Track cost and usage
URL: https://code.claude.com/docs/en/agent-sdk/cost-tracking.md | fetched: 2026-10-29 | raw: inv/raw/SDK/cost-tracking.txt (397 lines) | method: curl-md

Harness mapping used throughout: no USD, so "cost" = vLLM `usage` token counts (llm.py:237-241 non-stream, :255 `stream_options.include_usage`, :285-290 stream), summed per orchestrator in `_usage` (orchestrator.py:149,752-754), weighted into the budget (hooks.py:336-343), and printed in the receipt (orchestrator.py:652-657; prompts.py:150-157) and the trajectory `llm` records (orchestrator.py:756-761; trajectory.py:65-69).
### Section ledger
| Section heading | rules |
|---|---|
| Track cost and usage (intro + "estimates, not billing" warning) | 4 |
| Understand token usage (SDK field naming, scopes, steps 1-2) | 6 |
| Track costs in streaming input mode | 5 |
| Get the total cost of a query (incl. subagent table, background wait) | 5 |
| Track per-step and per-model usage (heading) | 0 (container heading) |
| Track per-step usage | 2 |
| Break down usage per model | 2 |
| Accumulate costs across multiple calls | 3 |
| Handle errors, caching, and output token counts (heading) | 1 |
| Read output tokens from the result message | 2 |
| Track costs on failed conversations | 3 |
| Recover totals after a session crash | 2 |
| Track cache tokens | 2 |
| Extend the prompt cache TTL to one hour | 4 |
| Related documentation | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-25-01 | The SDK reports token usage for every interaction; track it carefully with parallel tool uses and multi-step conversations. | intro | SAME | per-call usage in trajectory (orchestrator.py:756-761) | NO | |
| SDK-25-02 | `total_cost_usd` / `costUSD` are client-side estimates from a bundled price table (or a `modelPricing` table) and drift when pricing changes, the model is unknown, or billing rules apply that the client cannot model. | intro, warning | N/A | - | NO | No price table; local GPU. Harness equivalent (server-counted tokens) is authoritative. |
| SDK-25-03 | Data-residency pricing is modelled: `inference_geo: "us"` multiplies that response's token list price by 1.1; per-request fees (web search) are not multiplied (TS SDK v0.3.239+, Python v0.2.144+). | intro, warning | N/A | - | NO | Claude API billing. |
| SDK-25-04 | Use the estimates for development insight and rough budgeting only; for billing use the Usage and Cost API or Console; never bill users or trigger financial decisions from them. | intro, warning | N/A | - | NO | Claude API billing. Harness tokens drive only the run budget. |
| SDK-25-05 | TS: per-step usage on each assistant message (`message.message.id`, `.usage`), per-model `modelUsage` and a cumulative total on the result; Python: `message.usage`, `message.message_id`, `model_usage`, `total_cost_usd`. Same cost model and granularity. | Understand token usage | PARTIAL | per step: trajectory `llm` (orchestrator.py:756-761); per run: RunResult + receipt (orchestrator.py:652-663); single model, so no per-model map | NO | |
| SDK-25-06 | Scopes: a `query()` call (many steps, one `result` at the end; in streaming input mode one result per user turn), a step (one request/response), a session (calls linked by id via `resume`; a resumed call's result reports the whole session's spend). | Understand token usage | PARTIAL | steps per message (hooks.py:145 `s.steps += 1`, reset per message at orchestrator.py:265) but tokens per session (`_usage` never reset, orchestrator.py:149) and wall time since session start (orchestrator.py:647 uses `self.t0`) | ADOPT | The receipt mixes scopes: steps per message, tokens and wall time per session. State each scope, or print both "this message" and "this chat". |
| SDK-25-07 | When Claude calls several tools in one turn, all assistant messages of that turn share one id and identical usage; deduplicate by id. | Understand token usage, step 1 | SAME | one vLLM response = one LLMResult = one usage add (orchestrator.py:752-755); tool calls of a response are split later without re-adding usage (orchestrator.py:539-542) | NO | The duplication cannot happen by construction. |
| SDK-25-08 | The result message carries `total_cost_usd` and cumulative `usage`; if you only need the total, read that single value. | Understand token usage, step 2 | SAME | receipt + RunResult totals (orchestrator.py:652-663); OpenAI `usage` in the API reply (api.py:163,185-188) | NO | |
| SDK-25-09 | Independent `query()` calls each report only their own cost; a resumed call also counts the session's earlier spend. | Understand token usage | PARTIAL | session totals live in memory only; `save_state` does not store `_usage` (orchestrator.py:159-169), so after a restart a resumed chat counts from zero (old SDK behaviour before v2.1.277) | CHECK | Persist `_usage` in the state file if chat totals matter. |
| SDK-25-10 | Pointer: in streaming input mode each turn has its own result (see next section). | Understand token usage | SAME | one receipt per user message (orchestrator.py:652-660) | NO | |
| SDK-25-11 | Streaming input mode: result `usage` covers only that turn and only the main loop, not its subagents. | Streaming input mode | SAME | parent `_usage` excludes subagent tokens (subagents.py:62-77 never adds `r.prompt_tokens`) | NO | Matches `usage`; the whole-tree figure is missing (SDK-25-17). |
| SDK-25-12 | `total_cost_usd` and `modelUsage` carry the running total for the whole call so far plus spend restored from a resumed session. | Streaming input mode | PARTIAL | running total in `_usage` (orchestrator.py:752-754), not restored after restart (SDK-25-09) | NO | |
| SDK-25-13 | With no `/clear`, `/reset` or `/new`, read the latest result for call totals rather than summing results. | Streaming input mode | SAME | receipt values are cumulative (orchestrator.py:655) | NO | Consumers must not sum receipts; worth a comment in the UI code. |
| SDK-25-14 | Running totals restart at each `/clear`/`/reset`/`/new` (the `/clear` turn's result has a new `session_id`); total a call by adding the last result before each reset to the final result; TS emits `SDKConversationResetMessage`, Python `ConversationResetMessage` (dropped before Python v0.2.137). | Streaming input mode | N/A | no in-chat reset command; rewind cuts messages but keeps `_usage` (orchestrator.py:190-211) | NO | |
| SDK-25-15 | `maxBudgetUsd` / `max_budget_usd` counts only the call's own spend: totals restored from a resumed session do not count, and `/clear` restarts it. | Streaming input mode | SAME | budget tokens reset per message (orchestrator.py:265 `h.tokens = 0`) | NO | Owner decision: 600K per message (config.py:67). |
| SDK-25-16 | The result's `total_cost_usd` covers all steps of the call; in Python it is optional (check for None); success and error results both carry it, though a crash result may be zeroed. | Get the total cost | PARTIAL | error path emits a receipt without token figures (orchestrator.py:241-248: "Run stopped by an error") | ADOPT | Put the token totals in the error receipt too. |
| SDK-25-17 | Subagent accounting: `usage` excludes subagents; `total_cost_usd` and `modelUsage` include them; use `modelUsage` for whole-tree accounting because `usage` undercounts once nesting occurs. | Get the total cost (table) | MISSING | subagent RunResult tokens are dropped (subagents.py:76-91); compaction summaries (context.py:283,367), view_pages VLM calls (tools/docs.py:403) and web_fetch extraction (tools/web.py:430) bypass `_llm_call`, so they are in no total | ADOPT | Report a whole-tree total in the receipt and trajectory. Whether it should also count toward the 600K budget is an OWNER question. |
| SDK-25-18 | In single-message mode, if background subagents are still running at the end, Claude Code waits for them (up to a cap) and the result totals include that wait. | Get the total cost | DIFFERENT | background jobs are killed at run end (orchestrator.py:407-412,646) | NO | Harness kills jobs (0 orphans) instead of waiting. |
| SDK-25-19 | A single-shot query throws after yielding an error result; connection or process failures yield no result at all, so code must handle both. | Get the total cost (examples) | SAME | exceptions still emit final + receipt and save state (orchestrator.py:241-248) | NO | |
| SDK-25-20 | Bound how much subagents add with depth, concurrency and spend limits. | Get the total cost | PARTIAL | depth 2 (subagents.py:53-55), count per effort (subagents.py:104-108; config.py:120-125), concurrency min(4, allowed) (subagents.py:118); each subagent has its own budget (new HookState via orchestrator.py:128) but no shared spend cap | CHECK | A tree-wide token cap would need an owner decision. |
| SDK-25-21 | Per-step usage: skip already-counted ids (parallel tool calls); skip subagent messages (`parent_tool_use_id`) for main-loop totals. | Track per-step usage | SAME | SDK-25-07; subagent records go to their own trajectory file (subagents.py:60-66) | NO | |
| SDK-25-22 | Deduplicated per-step input and cache tokens are accurate, but per-step `output_tokens` is a placeholder; read output tokens from the result. | Track per-step usage, warning | SAME | vLLM's final usage chunk carries real completion tokens per request (llm.py:285-290) | NO | No placeholder problem on vLLM. |
| SDK-25-23 | `modelUsage` maps model name to tokens and cost, useful when several models run (e.g. Haiku subagents, Opus main). | Break down usage per model | PARTIAL | one served model for the agent (config.py:28); VLM and parser calls may use other models (ingest parser_model, config.py:161) and are not broken out | NO | |
| SDK-25-24 | Each `modelUsage` entry has `costBasis`: `list`, `managed` (modelPricing) or `unknown` (Claude Code v2.1.246+). | Break down usage per model | N/A | - | NO | Pricing tables. |
| SDK-25-25 | Independent calls (no `resume`/`continue`): add the totals yourself. | Accumulate costs | SAME | trajectory summary sums per session (trajectory.py:54-84) | NO | |
| SDK-25-26 | Resumed calls: totals are saved to the transcript on normal exit and restored on resume or fork; read the latest result; summing double-counts (since v2.1.277; earlier totals restarted at zero). | Accumulate costs | PARTIAL | trajectory is the durable record (trajectory.py:23-27) but `_usage` is not restored (orchestrator.py:173-188) | CHECK | Same as SDK-25-09. |
| SDK-25-27 | Combined figures are still client-side estimates. | Accumulate costs | N/A | - | NO | |
| SDK-25-28 | Accurate tracking must handle the placeholder output count, tokens spent by failed conversations, and cache token pricing. | Handle errors, caching... | PARTIAL | see SDK-25-22, -31, -35 | NO | Heading summary. |
| SDK-25-29 | Assistant-message `output_tokens` is the count at `message_start` (before generation), repeated on every assistant message of that response; the real count arrives at the end and is added to the result. | Read output tokens | N/A | vLLM usage chunk comes at stream end (llm.py:285-290) | NO | API-specific. |
| SDK-25-30 | To watch output tokens grow while streaming, enable partial messages and read `usage` from each `message_delta` event. | Read output tokens | MISSING | vLLM sends usage only in the last chunk unless `continuous_usage_stats` is set; harness does not set it (llm.py:255) | NO | Not needed; the UI streams text. |
| SDK-25-31 | A conversation that fails midway still consumed tokens; read cost data from every result, success or error subtype. | Track costs on failed conversations | PARTIAL | an aborted stream (reasoning_stall cut, should_stop) ends before vLLM's usage chunk, so its prompt and thinking tokens are counted as 0 (llm.py:263-265,285-290), and the retry result then replaces it (orchestrator.py:748-751) | ADOPT | Count the aborted request: at least its prompt (from the anchor estimate) and the streamed reasoning length; otherwise the 600K budget undercounts exactly the runaway cases. |
| SDK-25-32 | On `error_during_execution` after a crash every cost field may be zero; on `error_max_budget_usd`, `usage` omits the response that crossed the budget while `total_cost_usd`/`modelUsage` include it. | Track costs on failed conversations | PARTIAL | budget stop happens before the next call (hooks.py:173-176), so the crossing response is counted (hooks.py:342) | NO | |
| SDK-25-33 | Prefer `total_cost_usd` / `modelUsage` over `usage` where you can choose. | Track costs on failed conversations | N/A | - | NO | Field choice in the SDK. |
| SDK-25-34 | After a crash, recover totals from the previous turn's result; else sum per-step assistant usage (each response once) for main-loop input and cache tokens; subagent, output and USD totals are not recoverable that way. | Recover totals after a crash | SAME | every call's usage is written to the trajectory as it happens (orchestrator.py:756-761), and `summarize_session` re-sums it (trajectory.py:54-84) | NO | Durable per-step log covers the crash case. |
| SDK-25-35 | Crash recovery order: (1) last result before the crash unless single-shot, first-turn crash, or the turn before was `/clear`; (2) otherwise sum the assistant usage that arrived after the last result. | Recover totals after a crash | N/A | - | NO | SDK message-stream detail. |
| SDK-25-36 | The SDK uses prompt caching automatically; nothing to configure. | Track cache tokens | SAME | vLLM `--enable-prefix-caching` (serve.sh:21; docker-compose.yml:5) | NO | |
| SDK-25-37 | Usage has `cache_creation_input_tokens` (dearer) and `cache_read_input_tokens` (cheaper); track them apart from `input_tokens` to see caching savings. | Track cache tokens | PARTIAL | cached prefix is estimated from the harness anchor (orchestrator.py:683; context.py:117-121) and logged as `cached_est` (orchestrator.py:757); the server's own cached count (`usage.prompt_tokens_details.cached_tokens`) is not read (llm.py:237-241,285-290) | CHECK | vLLM can report cached tokens (server flag needed); would replace the estimate in the budget weight (hooks.py:336-343). Needs a check on the served vLLM build. |
| SDK-25-38 | Main-conversation requests and their inline helpers share one TTL bucket; requests outside it (subagents) have a separate TTL control. | Extend the prompt cache TTL | N/A | vLLM prefix cache has no TTL; eviction is by KV-cache pressure | NO | |
| SDK-25-39 | API-key / Bedrock / Vertex-style auth uses a 5-minute cache TTL by default; many short sessions with gaps over 5 minutes pay full input price each time. | Extend the prompt cache TTL | N/A | - | NO | Claude API caching. Harness lesson already applied: keep the system prompt static per session so the prefix cache hits (orchestrator.py:121). |
| SDK-25-40 | `ENABLE_PROMPT_CACHING_1H` requests a 1-hour TTL on writes (shell, container env, or `options.env`); 1-hour writes cost more; subscriptions get 1 h on own turns within included usage and drop to 5 min on usage credits. | Extend the prompt cache TTL | N/A | - | NO | Claude API billing. |
| SDK-25-41 | Per-bucket TTL controls (`5m`/`1h`) beat `ENABLE_PROMPT_CACHING_1H`: main = `CLAUDE_CODE_PROMPT_CACHE_TTL` or `promptCacheTtl`; everything else = `CLAUDE_CODE_SUBAGENT_PROMPT_CACHE_TTL` or `subagentPromptCacheTtl`; `promptCacheTtl: 1h` keeps 1 h on credits. | Extend the prompt cache TTL | N/A | - | NO | Claude API caching settings. |

## 26 Observability with OpenTelemetry
URL: https://code.claude.com/docs/en/agent-sdk/observability.md | fetched: 2026-10-29 | raw: inv/raw/SDK/observability.txt (255 lines) | method: curl-md

Harness mapping used throughout: no OpenTelemetry (ArcNave rule: stay offline, telemetry off). The equivalent is the per-session JSONL trajectory (trajectory.py:14-27) plus the in-process event bus streamed to the UI over SSE (events.py:12-54; api.py:192-199).
### Section ledger
| Section heading | rules |
|---|---|
| Observability with OpenTelemetry (intro + Claude API note) | 2 |
| How telemetry flows from the SDK (CLI child process, env config, 3 signals) | 4 |
| Enable telemetry export (switches, verification, silent failure, console-exporter note) | 4 |
| Flush telemetry from short-lived calls | 2 |
| Read agent traces (span names, nesting, session.id, beta note) | 4 |
| Link traces to your application (TRACEPARENT) | 3 |
| Tag telemetry from your agent | 1 |
| Attribute actions to your end users (identity, SIEM events) | 3 |
| Control sensitive data in exports | 3 |
| Related documentation | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-26-01 | Production agents need visibility into which tools ran, how long each model request took, tokens spent, and where failures happened. | intro | SAME | trajectory `llm` (latency, ttft, tokens, finish: orchestrator.py:756-761), `tool` (name, args, result, duration: orchestrator.py:619), `final` with `stopped_by`/error (orchestrator.py:244,658) | NO | |
| SDK-26-02 | The SDK exports traces, metrics and log events over OTLP to any backend; for the Claude API / Managed Agents see the platform OpenTelemetry page. | intro | DIFFERENT | no exporter; local JSONL only (trajectory.py:1-3 "trajectories stay on the machine") | NO | ArcNave rule: stay offline, telemetry off. |
| SDK-26-03 | The SDK runs the Claude Code CLI as a child process over a pipe; the CLI has the instrumentation (spans per model request and tool, token/cost counters, prompt and tool-result events); the SDK only passes configuration through. | How telemetry flows | N/A | - | NO | SDK architecture. Harness logs in-process. |
| SDK-26-04 | Configure through environment variables: process environment (recommended for production, picked up by every call) or per-call `env` (Python merges onto the inherited env; TS replaces it, so spread `process.env`). | How telemetry flows | SAME | ARCNAVE_* env over YAML over defaults (config.py:1-8,290-346) | NO | |
| SDK-26-05 | Three independent signals with their own switch and exporter: metrics (tokens, cost, sessions, lines of code, tool decisions) via `OTEL_METRICS_EXPORTER`; log events (prompt, API request, API error, tool result) via `OTEL_LOGS_EXPORTER`; traces (interaction, model request, tool call, hook) via `OTEL_TRACES_EXPORTER` + `CLAUDE_CODE_ENHANCED_TELEMETRY_BETA=1`. | How telemetry flows | PARTIAL | log-event equivalent = trajectory kinds (orchestrator.py:216,583,619,756,872); per-session totals via `summarize_session` (trajectory.py:54-84); no metrics counters, no spans | NO | Enough for one machine. |
| SDK-26-06 | Metric, event and attribute names are in the Claude Code Monitoring reference; the SDK emits the same data as the CLI. | How telemetry flows | N/A | - | NO | Pointer. |
| SDK-26-07 | Telemetry is off until `CLAUDE_CODE_ENABLE_TELEMETRY=1` plus at least one exporter; the common setup sends all three signals over OTLP HTTP (`OTEL_EXPORTER_OTLP_PROTOCOL=http/protobuf`, `OTEL_EXPORTER_OTLP_ENDPOINT`, `OTEL_EXPORTER_OTLP_HEADERS`). | Enable telemetry export | N/A | - | NO | No exporter by design. |
| SDK-26-08 | The same variables can be set in a Dockerfile, Kubernetes manifest or shell profile instead of per call. | Enable telemetry export | SAME | Dockerfile:6 `ENV ARCNAVE_CONFIG`; systemd/arcnave-harness.service:6-7 | NO | |
| SDK-26-09 | Verify export in the collector logs; export errors fail silently by default (the agent keeps running and drops the telemetry); `CLAUDE_CODE_OTEL_DIAG_STDERR=1` surfaces them via the stderr callback (v2.1.179+). | Enable telemetry export | DIFFERENT | `Trajectory.record` has no error handling (trajectory.py:23-27), so a write failure (e.g. disk full) raises inside the agent loop and ends the run | CHECK | Claude's rule is that logging never breaks the agent. A try/except with one stderr line would match it. |
| SDK-26-10 | Do not use the `console` exporter through the SDK: stdout is the SDK's message channel; point the OTLP endpoint at a local collector to inspect locally. | Enable telemetry export, note | SAME | protocol channel (SSE, events.py:53-54) is separate from logs (JSONL files) | NO | General rule: never write logs into the protocol stream. |
| SDK-26-11 | The CLI batches and exports on an interval; a clean exit flushes under a short timeout, a killed process loses the buffer; lower the intervals for short tasks. | Flush telemetry | SAME | each record is appended and the file closed at once (trajectory.py:26-27); nothing is buffered | NO | Better than batching for crash cases. |
| SDK-26-12 | Default intervals: metrics 60 s, traces and logs 5 s; set `OTEL_METRIC_EXPORT_INTERVAL`, `OTEL_LOGS_EXPORT_INTERVAL`, `OTEL_TRACES_EXPORT_INTERVAL` (ms, e.g. 1000). | Flush telemetry | N/A | - | NO | |
| SDK-26-13 | Span names: `claude_code.interaction` (one turn), `claude_code.llm_request` (model, latency, tokens), `claude_code.tool` with children `claude_code.tool.blocked_on_user` (permission wait) and `claude_code.tool.execution`, and `claude_code.hook` (needs `ENABLE_BETA_TRACING_DETAILED=1` and `BETA_TRACING_ENDPOINT`). | Read agent traces | PARTIAL | llm latency/ttft (orchestrator.py:758); tool duration (orchestrator.py:619); approval wait time not recorded (orchestrator.py:583-592 records only `why` and a deny); hook runs record exit code but no duration (hooks.py:419) | ADOPT | Add `wait_s` to the approval record and `duration_s` to `hook_command` records; both are one-liners. |
| SDK-26-14 | llm_request, tool and hook spans are children of the interaction span; a subagent's spans nest under the parent's tool span, so the delegation chain is one trace. | Read agent traces | PARTIAL | subagent trajectory is a separate file named `<parent>-sub<kind><n>` (subagents.py:60); the parent records the run_subagent tool call (orchestrator.py:619) | NO | Linkable by the id prefix. |
| SDK-26-15 | Spans carry `session.id` by default; filter on it to see several calls of one session as one timeline; a falsy `OTEL_METRICS_INCLUDE_SESSION_ID` removes it. | Read agent traces | SAME | one JSONL per session (trajectory.py:19); every bus event carries `session` (events.py:19) | NO | |
| SDK-26-16 | Tracing is beta; span names and attributes may change. | Read agent traces, note | N/A | - | NO | |
| SDK-26-17 | The SDK propagates W3C trace context: an active app span injects `TRACEPARENT`/`TRACESTATE` into the CLI so the agent run is a child of the app's trace; event records carry matching `trace_id`/`span_id` (outside an active span only since v2.1.212). | Link traces | N/A | - | NO | No OTel. Harness correlation key is the session id passed by the UI bridge (api.py:89). |
| SDK-26-18 | With propagation on, `TRACEPARENT` is forwarded to every Bash/PowerShell command, so their own spans nest under `claude_code.tool.execution`. | Link traces | N/A | sandbox clears the environment (sandbox.py:116-118 `--clearenv`) | NO | |
| SDK-26-19 | An explicit `TRACEPARENT` in `options.env` skips auto-injection (to pin a parent); interactive CLI sessions ignore inbound `TRACEPARENT`; only SDK and `claude -p` runs honour it. | Link traces | N/A | - | NO | |
| SDK-26-20 | Default `service.name` is `claude-code`; when several agents share a collector, set `OTEL_SERVICE_NAME` and `OTEL_RESOURCE_ATTRIBUTES` (e.g. `service.version`, `deployment.environment`) so data can be filtered by agent and release. | Tag telemetry | PARTIAL | trajectory `session_start` stores only `user` (trajectory.py:21); effort/workdir/sandbox go to the bus only (orchestrator.py:152-153); no config file, model or harness version in the trajectory | ADOPT | Record config path, served model, effort and harness git commit in the first trajectory line, so benchmark trajectories are attributable to a configuration. |
| SDK-26-21 | Identity attributes describe the credential, not the end user; for multi-user apps inject end-user identity per call as resource attributes, percent-encoding values (commas, spaces, `=` are reserved). | Attribute actions to end users | SAME | user from `x-user` header or body (api.py:72-73), written to the trajectory (orchestrator.py:127; trajectory.py:21) and used for workspace and memory (api.py:94-95) | NO | Value is cut to 64 chars; no encoding needed for JSONL. |
| SDK-26-22 | With identity attached, events form a per-user audit trail for a SIEM: `tool_decision`/`tool_result` (allowed or denied, result), `safety_event` (which check refused or prompted; v2.1.307+), `mcp_server_connection`, `permission_mode_changed`. | Attribute actions to end users | PARTIAL | approval `why` (orchestrator.py:583), denied tool records (orchestrator.py:591), hook blocks (orchestrator.py:578,605), interventions (orchestrator.py:872); gates PII/injection hits are not recorded as events (gates.py:64-104) | CHECK | A "safety_event" kind for PII and injection-scan hits would complete the audit trail. |
| SDK-26-23 | These events export as log records with a `claude_code.` prefix (e.g. `claude_code.safety_event`). | Attribute actions to end users | N/A | - | NO | |
| SDK-26-24 | Telemetry is structural by default: durations, model names and tool names always; token counts only when the API returned usage (failed or aborted requests may lack them); content read or written is not recorded unless opted in. | Control sensitive data | DIFFERENT | the trajectory stores content by default: task text (orchestrator.py:216), tool args and results up to 4,000 chars (orchestrator.py:619), model output up to 2,000 chars (orchestrator.py:761) | CHECK | Deliberate (local RFT data, trajectory.py:1-3), but bank-statement PII lands in data/trajectories with no retention or redaction rule. Needs an owner call on retention. |
| SDK-26-25 | Opt-in content variables: `OTEL_LOG_USER_PROMPTS=1` (prompt text), `OTEL_LOG_TOOL_DETAILS=1` (tool args, real agent/skill/plugin/MCP names, auto-mode `classifier_category`), `OTEL_LOG_TOOL_CONTENT=1` (a `tool.output` span event with file contents, Bash output, MCP/WebFetch/WebSearch returns; 60 KB default cap via `CLAUDE_CODE_OTEL_CONTENT_MAX_LENGTH`, v2.1.214+, web/MCP results v2.1.283+, needs tracing), `OTEL_LOG_RAW_API_BODIES` (`1` inline at 60 KB, or `file:<dir>` untruncated with `body_ref`; thinking redacted; implies consent to all three above). | Control sensitive data | PARTIAL | one fixed content level (truncation at 4,000 / 2,000 chars); no switch | NO | |
| SDK-26-26 | Leave the content variables unset unless the observability pipeline is approved to store the data the agent handles. | Control sensitive data | SAME | no telemetry exporter exists; trajectories are local files only (trajectory.py:17-19) | NO | Retention question is SDK-26-24. (The UI config does give the sandbox internet, config.ui.yaml:18,75, but nothing exports logs.) |

## 27 Track todos
URL: https://code.claude.com/docs/en/agent-sdk/todo-tracking.md | fetched: 2026-10-29 | raw: inv/raw/SDK/todo-tracking.txt (375 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| Track todos (intro) | 3 |
| Model availability (NOTE, opt-in list) | 5 |
| Todo lifecycle | 1 |
| When Claude creates todos | 2 |
| Examples (shared setup, NOTE) | 2 |
| Monitor todo changes | 2 |
| Display progress in real time | 3 |
| Related documentation | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-27-01 | Claude Code gives the task-tracking tools by default only on the models listed below; newer models track multi-step work without a written todo list and need nothing from this page. | intro | DIFFERENT | harness/tools/__init__.py:10 (`todo_write` always offered); harness/tools/todo.py:1-5 | CHECK | Reason: a 27B open model is closer to the older Claude models that keep the list (docs/17 line 181). Not measured on Qwen; an A/B on the benchmarks would settle it. The todo.py docstring says Claude Code "keeps it on for unrecognised models"; this page says unrecognised IDs get it only by opt-in. Fix the docstring wording. |
| SDK-27-02 | With the tools on, Claude keeps a written list and updates each item's status as it works; every change shows in the message stream as a structured tool call. | intro | PARTIAL | harness/tools/todo.py:40-42 (`todo` event on the bus, full list); harness/api.py:133-150 (the chat stream forwards no `todo` event; only the raw `tool_start` args, cut to 120 chars at api.py:137-138 and 174-176) | ADOPT | Forward the `todo` event in the chat stream (e.g. as a rendered checklist line) so the chat UI can show progress; `/events/{sid}` already has it. |
| SDK-27-03 | Opt a session in only when your application reads those tool calls, to log task activity or render its own progress display. | intro | PARTIAL | harness/trajectory.py:23-27 (logged); harness/orchestrator.py:808-812 (list re-attached after a summary); ui/index.html (bundled dev UI does not render it) | NO | The harness also uses the list for itself after compaction, which Claude Code does too. |
| SDK-27-04 | `TodoWrite`, `TaskCreate`, `TaskGet`, `TaskUpdate`, `TaskList` are on by default only for Claude Opus 4.7, Sonnet 4.6, Haiku 4.5 and earlier; every other model, including model IDs Claude Code does not recognise, needs an opt-in. | Model availability NOTE | DIFFERENT | (as SDK-27-01) | CHECK | Same item as SDK-27-01. |
| SDK-27-05 | Where available, Claude Code provides the four Task tools, or `TodoWrite` instead when `CLAUDE_CODE_ENABLE_TASKS=0`. | Model availability NOTE | SAME | harness/tools/todo.py:21-30 (TodoWrite style: the whole list each call replaces the old one) | NO | Mapped to the TodoWrite variant. |
| SDK-27-06 | These defaults apply from Claude Code v2.1.268 (TS SDK bundles it from v0.3.268). | Model availability NOTE | N/A | - | NO | Version. |
| SDK-27-07 | Without opt-in on such a model the stream holds no `tool_use` blocks for these tools; a custom `pathToClaudeCodeExecutable` / `cli_path` install brings its own tools and defaults; check the session's tool list to be sure. | Model availability | N/A | - | NO | |
| SDK-27-08 | Opt in by naming a task tool in `allowedTools`/`allowed_tools`, by listing it in `tools` (which restricts built-ins to that list, so include the others you use), or with `CLAUDE_CODE_ENABLE_TODO_TOOLS=1` in `env` (TS `env` replaces the environment, so spread `...process.env`; Py merges). | Model availability | SAME | harness/orchestrator.py:281-285 (per-orchestrator `tool_allowlist`), harness/tools/__init__.py:10 | NO | Mapped to the allowlist. |
| SDK-27-09 | Lifecycle: created as `pending` when Claude identifies a task, `in_progress` when work starts, `completed` when it finishes successfully, removed with `status: "deleted"` in `TaskUpdate`. | Todo lifecycle | SAME | harness/tools/todo.py:13 (pending, in_progress, completed), 21-26 (one in_progress at a time; mark done at once; add items found on the way; leaving an item out removes it), 43-44 (note when several are in_progress) | NO | |
| SDK-27-10 | Claude creates todos for most multi-step work: complex tasks with three or more distinct actions, user-provided lists of several items, longer operations that benefit from progress tracking, and explicit user requests for todos. | When Claude creates todos | PARTIAL | harness/tools/todo.py:22-23 (only "three or more steps" is stated) | ADOPT | Add the other three triggers to the tool description (user's own list of items, long operations, when asked). Wording only. |
| SDK-27-11 | Claude may skip todos for very short or single-step requests. | When Claude creates todos | SAME | harness/tools/todo.py:23 ("skip it for a simple question") | NO | |
| SDK-27-12 | Examples use `permissionMode: "acceptEdits"`, run to the final result; hitting the turn limit gives subtype `error_max_turns` and query() raises "Reached maximum number of turns"; wrap in try (examples use `maxTurns` 15 and 20). | Examples | SAME | harness/orchestrator.py:532-533 (`stopped_by` budget), 652-663 (receipt still produced) | NO | |
| SDK-27-13 | Task system messages (`SDKTaskNotificationMessage` / `TaskNotificationMessage`) report background tasks such as backgrounded commands and subagents; todo activity appears as `tool_use` blocks in assistant messages. | Examples NOTE | PARTIAL | harness/orchestrator.py:858-869 (running jobs listed only after a compaction); no event when a background job ends | NO | Background tasks belong to the tools cluster. |
| SDK-27-14 | Monitor pattern: watch `TaskCreate`/`TaskUpdate` tool_use blocks, print new subjects and status changes; capture the assigned IDs if updates must be matched to creates. | Monitor todo changes | N/A | harness/tools/todo.py:21 (full list each call, no IDs to correlate) | NO | |
| SDK-27-15 | Streamed tool input is the raw shape the model wrote; Claude Code repairs close-but-wrong key names before running (`id`/`task_id` to `taskId`, `active_form` to `activeForm`) without showing that in the stream, so read inputs defensively. | Monitor todo changes | PARTIAL | harness/tools/todo.py:33-38 (only `content` and `status` read; an item with another key such as `task` or `title` is dropped silently; an unknown status becomes `pending`) | CHECK | Qwen key drift would lose items without telling the model; repair common aliases or say which items were dropped. |
| SDK-27-16 | Progress display: keep tasks in a map by ID and re-render on each change: completed count, in-progress count, and each active item's `activeForm` label in place of its `subject`. | Display progress in real time | PARTIAL | harness/tools/todo.py:17-18, 43-46 (returns "(done/total done)" and a `[ ] [>] [x]` checklist; no `activeForm`) | NO | |
| SDK-27-17 | The assigned task ID is not in the `TaskCreate` input; it comes back as `tool_use_result` (`TaskCreateOutput`: `{task: {id, subject}}`) on the user message holding the `tool_result`; pair them by `tool_use_id`; skip errored creates. | Display progress in real time | N/A | - | NO | Task-tool wire detail. |
| SDK-27-18 | Claude reads the list back with `TaskList` and one task's details with `TaskGet`. | Display progress in real time | SAME | harness/tools/todo.py:46 (every write returns the full list); harness/orchestrator.py:808-812 (re-attached after a summary) | NO | TodoWrite model: no separate read tool needed. |

## 28 Hosting the Agent SDK
URL: https://code.claude.com/docs/en/agent-sdk/hosting.md | fetched: 2026-10-29 | raw: inv/raw/SDK/hosting.txt (357 lines) | method: curl-md

Harness mapping used throughout: one long-running Starlette process (harness/api.py:480-487; systemd/arcnave-harness.service:8-10 `Restart=always`) holds every chat as an in-memory Orchestrator (api.py:59,96-106); tools run per command in a bwrap sandbox (sandbox.py:115-134); vLLM is a separate service (systemd/arcnave-vllm.service; serve.sh). Benchmarks run one task per container/workspace (bench/harbor_runner.py; bench/phase2/tb/arcnave_agent_p2.py:46).
### Section ledger
| Section heading | rules |
|---|---|
| Hosting the Agent SDK (intro, cookbook, Managed Agents) | 2 |
| The subprocess model | 3 |
| State that lives on local disk | 3 |
| Choose a session pattern | 1 |
| Ephemeral sessions | 3 |
| Long-running sessions | 3 |
| Hybrid sessions | 2 |
| Multi-agent container | 2 |
| Provision the container (heading) | 0 (container heading) |
| Container-based sandboxing | 2 |
| Runtime dependencies | 2 |
| Resources | 2 |
| Network | 3 |
| Handle production concerns (heading) | 1 |
| Session and state persistence | 3 |
| Observability | 2 |
| Auth and secrets | 3 |
| Scaling and concurrency | 3 |
| Cost | 1 |
| Multi-tenant isolation | 6 |
| Known limitations | 4 |
| Troubleshoot deployment failures | 3 |
| Next steps | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-28-01 | The SDK supervises a CLI subprocess that owns a shell, a working directory and session files; every running agent is a long-lived process tied to local state, unlike a stateless API wrapper, and that drives resources, persistence and scaling. | intro | SAME | stateful in-process Orchestrator per chat with a workdir and state file (orchestrator.py:96-188; api.py:96-106) | NO | |
| SDK-28-02 | If you do not need to run the loop yourself, Managed Agents host it (Anthropic cloud sandbox or a self-hosted sandbox). | intro | N/A | - | NO | Owner runs Qwen locally. |
| SDK-28-03 | One session = one subprocess talking over stdio; N concurrent sessions = N process trees and N transcript files. | The subprocess model | DIFFERENT | sessions are objects in one process (api.py:59); one trajectory file each (trajectory.py:19) | NO | In-process design; isolation comes from the per-command sandbox. |
| SDK-28-04 | Sessions inherit the app's working directory by default; pass a distinct `cwd` per session when they need separate filesystems. | The subprocess model | PARTIAL | workdir = Workspace(user, workspace) (api.py:94; workspace.py:24): per user + workspace name, so all chats of one user in "default" share one /work | NO | Deliberate (files persist across a user's chats, ChatGPT-style), but two chats running at once can overwrite each other's files. |
| SDK-28-05 | TS examples use top-level await (`.mts` or `"type": "module"`). | The subprocess model | N/A | - | NO | TS packaging. |
| SDK-28-06 | Three kinds of agent state live on local disk and do not survive a container restart, scale-down or node move: transcripts (`~/.claude/projects/` or under `CLAUDE_CONFIG_DIR`), CLAUDE.md memory files, working-directory artifacts. | State on local disk | SAME | all state under one data dir: trajectories + state files (config.py:130-137; orchestrator.py:156-158), memory (data/memory), git workspaces; mounted as a volume (docker-compose.yml:14) and a fixed host dir (systemd/arcnave-harness.service:7) | NO | |
| SDK-28-07 | Persist transcripts across hosts with a `SessionStore` adapter; memory files and artifacts need their own storage (mounted volume, object-store sync). | State on local disk | SAME | single host; the data volume holds all three (docker-compose.yml:14) | NO | Multi-host is not a goal. |
| SDK-28-08 | Session semantics (resume, fork) are on the Sessions page. | State on local disk | N/A | - | NO | Pointer. |
| SDK-28-09 | Four session-lifecycle patterns (ephemeral, long-running, hybrid, multi-agent); pick a pattern here and a deployment target from the cookbook (Docker, Modal, Kubernetes). | Choose a session pattern | SAME | long-running for the UI (api.py), ephemeral for benchmarks (bench/harbor_runner.py) | NO | |
| SDK-28-10 | Ephemeral: one container per user task, destroyed on completion; suits bug fixing, invoice/receipt extraction, translation, media transformation. | Ephemeral sessions | SAME | TB/Harbor: one container per task (bench/harbor_runner.py:165; bench/phase2/tb/arcnave_agent_p2.py:46) | NO | |
| SDK-28-11 | Ephemeral entrypoint reads the task from `TASK_PROMPT`, calls the SDK with a turn cap (example `maxTurns: 20`), and exits. | Ephemeral sessions | SAME | step cap per run (config.py:63; hooks.py:107-111) | NO | |
| SDK-28-12 | A task that hits the turn cap yields a result with subtype `error_max_turns` and the call then raises; wrap it so the container exits cleanly (subtype `success` otherwise). | Ephemeral sessions | SAME | typed end reason `stopped_by` (budget_stop / loop_stop / verify_cap / final / error) in RunResult and trajectory (orchestrator.py:533,658-663); errors still emit final + receipt (orchestrator.py:241-248) | NO | |
| SDK-28-13 | Long-running: persistent containers, often several SDK processes each, for autonomous agents, content serving or high-volume streams (email triage, per-user site builder, Slack bot). | Long-running sessions | SAME | systemd service, Restart=always (systemd/arcnave-harness.service:8-10) | NO | |
| SDK-28-14 | The container exposes HTTP/WebSocket and maps each active session to a long-lived query; TS: `streamInput()` adds turns, `startup()` pre-warms, `prewarm()` when the cwd is unknown; Python: `ClaudeSDKClient` keeps a session open. | Long-running sessions | SAME | `_sessions[session_id]` reused for follow-ups (api.py:96-106,131); state reload after restart (api.py:104) | NO | Pre-warm N/A: vLLM loads at service start. |
| SDK-28-15 | Size the container to hold the maximum number of concurrent sessions in memory. | Long-running sessions | MISSING | no cap on concurrent runs; `_sessions` grows without eviction (api.py:59,106) and the bus keeps 2,000 events per session forever (events.py:15-23) | ADOPT | Evict idle orchestrators (state is already on disk and reloads at api.py:104) and drop their bus history. |
| SDK-28-16 | Hybrid: ephemeral containers hydrate from a SessionStore at start and write back; suit sessions with long idle gaps (project manager, multi-hour research, support with history). | Hybrid sessions | SAME | state file + git workspace reload on the next message (orchestrator.py:173-188; api.py:104-105) | NO | |
| SDK-28-17 | Tune the idle timeout to how often users return; without a store, shutting a container down loses the transcript, so the store is required for this pattern. | Hybrid sessions | SAME | state saved after every run and on cancel/error (orchestrator.py:239,247,252) | NO | |
| SDK-28-18 | Multi-agent container: several SDK processes in one container for closely collaborating agents (simulations). | Multi-agent container | SAME | subagents in one process (subagents.py:51-91) | NO | |
| SDK-28-19 | Give each agent its own working directory so they do not overwrite each other, and isolate settings loading so per-agent CLAUDE.md files do not leak. | Multi-agent container | DIFFERENT | subagents share the parent's /work on purpose (subagents.py:61) and each gets its own output_file; parallel wide_research writes item_NN files (subagents.py:117-122) | NO | Shared folder is the hand-off channel; the parallel case uses distinct files. |
| SDK-28-20 | Run the SDK in a sandboxed container for process isolation, resource limits, network control and an ephemeral filesystem. | Container-based sandboxing | SAME | bwrap per command: user/pid/ipc/uts namespaces, read-only system, private /tmp, no network unless allowed (sandbox.py:115-134); rlimits (sandbox.py:143-167); fail-closed self-test (sandbox.py:74-112,280-285) | NO | The harness process itself runs outside a container under systemd. |
| SDK-28-21 | Provider questions: who runs the sandbox, cold-start latency (ephemeral needs sub-second), persistent storage, pricing model (per-second vs hourly), networking (custom egress, outbound proxies, VPC peering); self-hosted options (Docker, gVisor, Firecracker) are on Secure deployment. | Container-based sandboxing | N/A | - | NO | Self-hosted single GPU box. |
| SDK-28-22 | Runtime: Python 3.10+ or Node.js 18.14+; both SDKs bundle a native Claude Code binary (no separate Node for the CLI in most installs). | Runtime dependencies | SAME | requires-python >=3.10 (pyproject.toml:5); Dockerfile:1 python:3.12-slim | NO | |
| SDK-28-23 | The bundled CLI is pinned to the SDK version; follow semver: take patch releases continuously, read the changelog before a minor. | Runtime dependencies | PARTIAL | Python deps are lower bounds only (requirements.txt; pyproject.toml:6); Dockerfile:5 installs unpinned; vLLM image `latest` (docker-compose.yml:4) | ADOPT | Pin versions (lock file, vLLM image tag): an untested vLLM or starlette release can change tool-call parsing or streaming. |
| SDK-28-24 | Starting point per agent: 1 GiB RAM, 5 GiB disk, 1 CPU for a fresh instance. | Resources | PARTIAL | per command: RLIMIT_AS 4,096 MB, CPU 300 s, file size 2,048 MB, NPROC 4,096 (config.py:50-52; sandbox.py:143-167); no per-session disk quota on /work | CHECK | A runaway job can fill the data disk with many files under 2 GB each. |
| SDK-28-25 | Memory grows with session length and tool activity; size for the real session lengths and concurrency, not the idle baseline. | Resources | MISSING | not measured | CHECK | See SDK-28-34. |
| SDK-28-26 | The SDK needs outbound HTTPS to `api.anthropic.com` (or the regional provider endpoint), plus any MCP or external tool endpoints. | Network | N/A | model is local (config.py:27) | NO | |
| SDK-28-27 | In production route outbound traffic through an egress proxy that enforces domain allowlists, injects credentials and logs requests. | Network | DIFFERENT | allowlist proxy exists (netproxy.py:43-101) with an in-memory allow/deny log (netproxy.py:52,70-72); the UI config gives the sandbox full internet instead (config.ui.yaml:18-21, owner decision 2026-10-28) | OWNER | The proxy log is not persisted to the trajectory even when used. |
| SDK-28-28 | Inbound: expose an HTTP/WebSocket port; the app handles requests and calls the SDK; the agent subprocess itself never listens on the network. | Network | PARTIAL | API port (config.py:260-261); sandbox commands run with `--unshare-net` when offline (sandbox.py:121-122), but with `network: true` (UI) a sandboxed command can open listening ports on the host network | NO | Owner's full-internet decision. |
| SDK-28-29 | Work through the production decisions below before shipping a self-hosted agent. | Handle production concerns | N/A | - | NO | Heading guidance. |
| SDK-28-30 | Local disk is lost on restart, scale-down or node moves; mirror any session a user expects to resume to durable storage (reference adapters for object store, KV store, database, plus a conformance suite). | Session and state persistence | SAME | data dir is a host directory/volume (systemd/arcnave-harness.service:7; docker-compose.yml:14) | NO | |
| SDK-28-31 | SessionStore mirrors transcripts only (not CLAUDE.md or artifacts); it is a mirror, not a replacement: the subprocess writes locally first; a fresh session's local transcript outlives the run, a resumed one deletes its local copy at the end so the store holds the only durable copy. | Session and state persistence | N/A | - | NO | SDK storage internals. |
| SDK-28-32 | When a batch cannot reach the store the SDK drops it, emits `system`/`mirror_error`, and continues; alert on these if durability matters. | Session and state persistence | PARTIAL | `save_state` swallows every error silently (orchestrator.py:170-171) | ADOPT | Emit an event and a trajectory record when the state write fails, so a chat that will not resume is visible. |
| SDK-28-33 | Long-lived agents need telemetry to see which tools ran, how long, and where a session stalled; set the OTEL variables at container or orchestrator level (`CLAUDE_CODE_ENHANCED_TELEMETRY_BETA` only for traces). | Observability | DIFFERENT | local trajectory instead (trajectory.py:14-27) | NO | See source 26. |
| SDK-28-34 | Prompt text and tool inputs are not exported by default; opt-in flags are on the Observability page. | Observability | DIFFERENT | see SDK-26-24 | CHECK | |
| SDK-28-35 | Model credentials: the subprocess reads `ANTHROPIC_API_KEY` from its env; supply it from a secret manager or set `ANTHROPIC_BASE_URL` to a proxy that injects the key outside the container. | Auth and secrets | SAME | local vLLM key `EMPTY` (config.py:29); the sandbox gets a cleared environment, so harness variables never reach tool commands (sandbox.py:116-118) | NO | |
| SDK-28-36 | Inbound auth belongs at a gateway in front of the agent; the agent should receive pre-authenticated requests and not validate user tokens itself. | Auth and secrets | DIFFERENT | the harness checks one shared token itself (api.py:462-478) and trusts `x-user` for identity (api.py:72-73); with the default config the token is empty and the API is open (config.py:263; api.py:463-464) on all interfaces (config.py:260 `0.0.0.0`; config.yaml has no host; systemd/arcnave-harness.service:6 uses config.yaml; docker-compose.yml:15 publishes 8080) | ADOPT | Bind 127.0.0.1 by default (config.ui.yaml:74 already does) or refuse to start on a non-loopback host without `api_token`. Anyone who reaches :8080 gets a shell-capable agent. |
| SDK-28-37 | Keep tool credentials out of the agent environment; an outbound proxy adds API keys after the request leaves the container. | Auth and secrets | SAME | `--clearenv` (sandbox.py:116-118); web_fetch refuses credentials in URLs (tools/web.py:83) | NO | No tool credentials exist today. |
| SDK-28-38 | Concurrency per host is bounded by how many sessions RAM can hold: agents per host = (host RAM - overhead) / per-session RAM ceiling. | Scaling and concurrency | MISSING | no concurrency limit or measurement | CHECK | On the GPU box the real limit is vLLM `--max-num-seqs 16` (serve.sh:21). |
| SDK-28-39 | Measure the per-session ceiling by running a representative session to target length under expected tool load and recording peak RSS; 1 GiB is a floor, not the ceiling. | Scaling and concurrency | MISSING | - | CHECK | Measurement task. |
| SDK-28-40 | Horizontal scale: a container pool behind a load balancer, sessions pinned to one container by consistent hashing on `sessionId`, until evicted or restarted. | Scaling and concurrency | N/A | single host | NO | |
| SDK-28-41 | Token cost usually dominates container cost by 10x or more (container about $0.05/hour vs dollars per long session); see cost tracking. | Cost | N/A | local GPU | NO | Harness analogue is GPU time; tokens are the budget unit (config.py:67). |
| SDK-28-42 | In a shared multi-tenant container, settings and CLAUDE.md files on the filesystem can leak one tenant's context into another's session. | Multi-tenant isolation | PARTIAL | per-user workspace (api.py:94) and memory (api.py:95); but any caller can pass another user's `session_id` and continue that orchestrator with its context and workdir (api.py:89,96-97), and GET /sessions and /sessions/{id} list and return every user's trajectories (api.py:275-284,349-354) | CHECK | Tie a session to its user before reuse. Matters only if more than one person uses the UI. |
| SDK-28-43 | Tenant isolation: `settingSources: []` / `setting_sources=[]` skips user, project and local settings. | Multi-tenant isolation | N/A | settings are one config file per deployment (config.py:336-346) | NO | |
| SDK-28-44 | Set `CLAUDE_CODE_DISABLE_AUTO_MEMORY=1`: auto memory under `~/.claude/projects/<project>/memory/` loads into the system prompt whatever `settingSources` says. | Multi-tenant isolation | SAME | memory text is per user (api.py:95,101) | NO | |
| SDK-28-45 | Point `CLAUDE_CONFIG_DIR` at a per-tenant directory (no shared `~/.claude.json`); optionally set `CLAUDE_CODE_PROJECT_DIR_NAME` for short transcript paths (TS v0.3.234+, Python v0.2.140+). | Multi-tenant isolation | N/A | - | NO | Claude Code config layout. |
| SDK-28-46 | Use a per-tenant working directory and pass `cwd` explicitly on every call. | Multi-tenant isolation | SAME | Workspace(user, ...) per request (api.py:94,99) | NO | Caveat in SDK-28-42 (session reuse). |
| SDK-28-47 | Apply per-tenant egress rules (distinct outbound IPs, credentials, allowlists) so a compromised tenant cannot exfiltrate through another tenant's policy; in TS `env` replaces the environment (spread `process.env`), in Python it merges. | Multi-tenant isolation | N/A | one egress policy per process (netproxy.py:125-136) | NO | Single-tenant deployment. |
| SDK-28-48 | No top-level session timeout: a session never times out on its own; bound it with `maxTurns` / `max_turns`. | Known limitations | SAME | UI: `max_wall_s: 0` (config.ui.yaml:26), step cap per effort (config.ui.yaml:42-45) and 600K tokens (config.ui.yaml:27) | NO | Owner decision: 600K per message, stop button. |
| SDK-28-49 | Memory grows over long sessions: cap session length or recycle subprocesses periodically. | Known limitations | MISSING | no recycle or eviction (api.py:59) | ADOPT | Same fix as SDK-28-15. |
| SDK-28-50 | Large parallel-subagent fan-outs can hit rate limits; dispatch in smaller batches. | Known limitations | SAME | wide_research items capped at 2 x allowed and run under a semaphore of min(4, allowed) (subagents.py:116-118) | NO | vLLM queues requests (`--max-num-seqs 16`, serve.sh:21). |
| SDK-28-51 | No per-subagent wall-clock deadline: cap each subagent with `maxTurns` in its AgentDefinition; `CLAUDE_ASYNC_AGENT_STALL_TIMEOUT_MS` is a stall watchdog (fires on no output), not a total-runtime limit. | Known limitations | SAME | each subagent has its own step cap from its effort (orchestrator.py:128; hooks.py:107-111) and returns PARTIAL + a resume handle when stopped (subagents.py:85-91) | NO | |
| SDK-28-52 | "CLI not found" at service start: the service manager or container runs with a different PATH than your shell (Python), or the image skipped optional deps / `pathToClaudeCodeExecutable` is wrong (TS). | Troubleshoot deployment failures | SAME | systemd runs a script that activates the venv itself (run.sh:4) and sets config/data paths (run.sh:5-6); serve.sh finds nvcc for vLLM (serve.sh:9-10) | NO | Same lesson applied. |
| SDK-28-53 | "Present but won't launch": binary built for another architecture or libc, or lost its execute bit in the image build. | Troubleshoot deployment failures | N/A | - | NO | Native-binary packaging. |
| SDK-28-54 | "Process exits mid-run": the error depends on the SDK language and on whether the CLI sent an error result first. | Troubleshoot deployment failures | SAME | run errors are caught, recorded and receipted (orchestrator.py:241-248); sandbox failure returns HTTP 503 with a typed error (api.py:107-108) | NO | |

## 29 Securely deploying AI agents
URL: https://code.claude.com/docs/en/agent-sdk/secure-deployment.md | fetched: 2026-10-29 | raw: inv/raw/SDK/secure-deployment.txt (347 lines) | method: curl-md

Harness mapping used throughout: the agent loop, hooks, web_fetch and check_page run in the harness process on the host; bash and scripts run per command in bwrap (sandbox.py:115-134) with an optional allowlist proxy reached through a mounted Unix socket (netproxy.py:1-6; sandbox.py:121-124,185-191).
### Section ledger
| Section heading | rules |
|---|---|
| Securely deploying AI agents (intro: dynamic actions, prompt injection, fit to need) | 2 |
| Threat model | 2 |
| Built-in security features | 4 |
| Security principles (heading) | 0 (container heading) |
| Security boundaries | 1 |
| Least privilege (table) | 4 |
| Defense in depth | 1 |
| Isolation technologies (table + "agent runs inside the boundary" note) | 2 |
| Sandbox runtime (how it works, security considerations) | 4 |
| Containers (hardened flags, Unix socket architecture, extra hardening) | 10 |
| gVisor | 2 |
| Virtual machines | 2 |
| Cloud deployments | 2 |
| Credential management (intro) | 0 (folded into The proxy pattern) |
| The proxy pattern | 1 |
| Configuring Claude Code to use a proxy | 2 |
| Implementing a proxy | 1 |
| Credentials for other services (intro) | 0 (folded into Custom tools) |
| Custom tools | 1 |
| Traffic forwarding (incl. transparent-proxy note) | 3 |
| Filesystem configuration (intro) | 0 (folded below) |
| Read-only code mounting (credential-file warning) | 2 |
| Writable locations | 2 |
| Further reading | 0 (links only; 5 are non-Anthropic) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-29-01 | Agents choose actions from context, so the content they process (files, web pages, user input) can steer them: prompt injection, e.g. odd instructions in a README. | intro | SAME | untrusted content is scanned and flagged as data: read (tools/fs.py:279), grep (tools/fs.py:487), web_fetch (tools/web.py:13,28); patterns in gates.py:31-40,87-98 | NO | |
| SDK-29-02 | Security should fit the deployment: a developer laptop and a multi-tenant customer-data service need different levels; options range from built-ins to hardened architectures. | intro | SAME | per-deployment configs: benchmarks offline (config.yaml:9-12,36), UI with internet (config.ui.yaml:15-18,75) | NO | |
| SDK-29-03 | Threat model: unintended actions come from prompt injection or plain model error; Claude models are trained to resist (see the model card). | Threat model | PARTIAL | heuristic injection scan only (gates.py:87-98); Qwen has no comparable published resistance figures | NO | Raises the weight of SDK-29-04 for a Qwen deployment. |
| SDK-29-04 | Use defence in depth anyway: e.g. network controls block a malicious file's "send customer data to a server" instruction outright. | Threat model | DIFFERENT | UI sandbox has full internet (config.ui.yaml:18), so a prompt-injected `curl` can reach any host; `network` is no longer an approval category in the UI (config.ui.yaml:58) | OWNER | Owner decision 2026-10-28 (full internet). The allowlist proxy is ready if that changes (config.ui.yaml:19-21). Bank statements + internet + untrusted PDFs is the "lethal trifecta" the doc links. |
| SDK-29-05 | Permission system: allow / block / prompt per tool and bash command with glob patterns (e.g. "allow all npm commands", "block any sudo"); organisations can set cross-user policies. | Built-in security features | PARTIAL | fixed regex categories (approvals.py:19-30,66-88; config.py:238-240) | CHECK | Same as SDK-22-05. |
| SDK-29-06 | Bash commands are parsed into an AST before matching; unparseable or non-matching commands need approval; constructs like `eval` always need approval. It is a permission gate, not a sandbox: apart from the critical-path check on rm/rmdir and the protected-paths list, it does not infer danger from targets or effects. | Built-in security features | PARTIAL | regex over the raw command text (approvals.py:19,22,28); obfuscated forms (`eval`, `$(...)`, `bash -c "$v"`, quoting tricks) are not detected | CHECK | The sandbox stays the real boundary; a shell parser would cut false positives and misses. Not proven on Qwen-written commands. |
| SDK-29-07 | Web search results are summarised rather than passed raw into context, which lowers injection risk from web content. | Built-in security features | SAME | web_fetch answers the prompt with a secondary extraction call (tools/web.py:430) and scans the page (tools/web.py:13) | NO | web_search itself dropped by owner decision. |
| SDK-29-08 | Sandbox mode runs Bash in an environment that limits filesystem and network access. | Built-in security features | SAME | sandbox.py:115-134; fail-closed (sandbox.py:280-285) | NO | |
| SDK-29-09 | Security boundary: keep sensitive resources such as credentials outside the boundary that holds the agent; e.g. a proxy outside injects the API key so the agent can call the API without seeing the key. | Security boundaries | SAME | `--clearenv` keeps ARCNAVE_API_TOKEN and other harness variables out of commands (sandbox.py:116-118) | NO | |
| SDK-29-10 | Least privilege, filesystem: mount only the directories needed, read-only where possible. | Least privilege | PARTIAL | system dirs read-only (sandbox.py:125-130), but `/opt` is bound whole (sandbox.py:128) and the systemd install puts the harness and its data dir under `/opt/arcnave-harness` (systemd/arcnave-harness.service:5-7), so any sandboxed command can READ every user's workspaces, uploads, trajectories, memory and the config files | ADOPT | Bind only the needed parts of /opt (e.g. the venv) or move the data dir out of /opt. Verify on the live VM, whose install path may differ. |
| SDK-29-11 | Least privilege, network: restrict to specific endpoints through a proxy. | Least privilege | DIFFERENT | proxy exists (netproxy.py:43-101); UI uses full internet (config.ui.yaml:18) | OWNER | |
| SDK-29-12 | Least privilege, credentials: inject them through a proxy rather than exposing them. | Least privilege | N/A | no tool credentials exist | NO | |
| SDK-29-13 | Least privilege, system capabilities: drop Linux capabilities in containers. | Least privilege | DIFFERENT | docker-compose adds `SYS_ADMIN` and `seccomp:unconfined` so bwrap can make namespaces (docker-compose.yml:1,16-17) | CHECK | Trade-off of nesting bwrap in Docker; the compose file is optional. |
| SDK-29-14 | Defence in depth for high security: container isolation, network restrictions, filesystem controls, request validation at a proxy; the mix depends on the threat model. | Defense in depth | PARTIAL | namespaces + read-only system + rlimits + optional allowlist proxy (sandbox.py:115-167; netproxy.py:84-89) | NO | |
| SDK-29-15 | Isolation options compared: sandbox runtime (good, very low overhead, low complexity), Docker (setup dependent, low, medium), gVisor (excellent with correct setup, medium/high overhead, medium), VMs such as Firecracker/QEMU (excellent with correct setup, high, medium/high). | Isolation technologies | SAME | bwrap = the sandbox-runtime approach (netproxy.py:1-6) | NO | |
| SDK-29-16 | In every configuration the agent application itself (Claude Code / the SDK app) runs inside the isolation boundary. | Isolation technologies, note | DIFFERENT | the harness loop, command hooks (hooks.py:358 "runs on the HOST"), web_fetch (tools/web.py) and check_page Chromium (tools/browser.py:6,52) run outside the sandbox with the service's privileges | CHECK | web_fetch blocks private/loopback targets (tools/web.py:85); check_page in the UI may load any host (config.ui.yaml:23). Running the whole service in a container or as a non-root user would put these inside a boundary. |
| SDK-29-17 | sandbox-runtime: OS-level filesystem and network restriction without Docker, images or network setup; proxy and filesystem rules are built in. | Sandbox runtime | SAME | sandbox.py:115-134; netproxy.py | NO | |
| SDK-29-18 | How it works: bubblewrap (Linux) / sandbox-exec (macOS) restrict read/write paths; the network namespace is removed (Linux) or Seatbelt is used (macOS) and traffic goes through a built-in proxy; JSON allowlists for domains and paths. | Sandbox runtime | SAME | `--unshare-net` + proxy socket + forwarder (sandbox.py:121-124,185-191; netproxy.py:21-40); domain allowlist `sandbox.proxy_domains` (config.py:57-58) | NO | |
| SDK-29-19 | Same-host kernel: sandboxed processes share the host kernel, so a kernel bug could allow escape; use gVisor or a VM when kernel-level isolation is needed. | Sandbox runtime | SAME | bwrap shares the kernel (sandbox.py:6-11) | NO | Accepted for a single-owner box. |
| SDK-29-20 | No TLS inspection: the proxy allowlists by the client-supplied hostname and does not inspect encrypted traffic, so domain fronting can reach other hosts; use a TLS-terminating proxy for stronger guarantees; and do not give the agent permissive credentials for an allowed domain it could use to fetch or exfiltrate. | Sandbox runtime | SAME | allowlist by CONNECT/Host name, ports 80/443 only, no TLS termination (netproxy.py:77-89) | NO | Same known limit; document it next to proxy_domains. |
| SDK-29-21 | Containers isolate with Linux namespaces (own filesystem view, process tree, network stack) while sharing the host kernel. | Containers | SAME | bwrap `--unshare-user --unshare-pid --unshare-ipc --unshare-uts` (+ `--unshare-net` offline) (sandbox.py:118-122) | NO | |
| SDK-29-22 | Hardened run: `--cap-drop ALL` (removes NET_ADMIN, SYS_ADMIN, etc.) and `--security-opt no-new-privileges` (no setuid escalation). | Containers | PARTIAL | bwrap sets no_new_privs (sandbox.py:8 "PR_SET_NO_NEW_PRIVS"); capabilities are dropped for an unprivileged caller, but the harness runs as root (SDK-29-27) and sandbox.py passes no `--cap-drop ALL` / `--uid` | CHECK | Not verified on the VM: confirm with `capsh --print` inside a sandboxed command. Adding `--cap-drop ALL` is harmless either way. |
| SDK-29-23 | Hardened run: a seccomp profile (Docker's default blocks about 44 syscalls; custom profiles block more). | Containers | MISSING | "seccomp-free" (sandbox.py:8) | CHECK | bwrap accepts `--seccomp <fd>`; needs a tested profile. |
| SDK-29-24 | Hardened run: `--read-only` root filesystem plus `--tmpfs /tmp:rw,noexec,nosuid,size=100m` and a size-capped tmpfs home. | Containers | PARTIAL | read-only system binds (sandbox.py:125-130), `--tmpfs /tmp` with no size cap and exec allowed (sandbox.py:119) | CHECK | A tmpfs without `--size` can grow in RAM beyond RLIMIT_AS (tmpfs pages are not process memory). |
| SDK-29-25 | Hardened run: `--network none`; the agent talks only through a mounted proxy Unix socket. | Containers | SAME | `--unshare-net` + read-only bind of the proxy socket folder (sandbox.py:121-124) | NO | Only in offline / allowlist mode; UI full-internet mode is the owner's choice. |
| SDK-29-26 | Hardened run: `--memory 2g`, `--cpus 2`, `--pids-limit 100` (fork bombs). | Containers | PARTIAL | RLIMIT_AS 4,096 MB, RLIMIT_CPU 300 s, RLIMIT_NPROC 4,096 per uid (config.py:50-51; sandbox.py:143-167) | CHECK | NPROC is per uid and set high because vLLM threads share it (sandbox.py:161-163); a per-sandbox pid cap would need cgroups. |
| SDK-29-27 | Hardened run: `--user 1000:1000`, not root. | Containers | MISSING | harness unit has no `User=` (systemd/arcnave-harness.service:4-10), so the harness and every bwrap sandbox it starts run with uid 0 | ADOPT | Same fix as SDK-22-54. |
| SDK-29-28 | Mount code read-only; never mount sensitive host dirs such as `~/.ssh`, `~/.aws`, `~/.config`. | Containers | PARTIAL | home dirs are not bound (sandbox.py:125-130, HOME=/work at :179); but see SDK-29-10 (`/opt`) | ADOPT | |
| SDK-29-29 | Unix-socket architecture: with no interfaces the only way out is the socket to a host proxy that enforces allowlists, injects credentials and logs traffic; even a prompt-injected agent cannot exfiltrate to arbitrary servers. Same design as sandbox-runtime. | Containers | PARTIAL | same architecture (netproxy.py:1-6,43-101); the allow/deny log is in memory, capped at 200 lines, never persisted (netproxy.py:52,70-72) | ADOPT | Write proxy decisions to the session trajectory so an exfiltration attempt is auditable. |
| SDK-29-30 | Extra hardening: `--userns-remap` (container root -> unprivileged host user) and `--ipc private`. | Containers | SAME | `--unshare-user`, `--unshare-ipc` (sandbox.py:118-119) | NO | Remap is undone in effect while the harness runs as root (SDK-29-27). |
| SDK-29-31 | gVisor intercepts syscalls in user space so malicious code must first break gVisor; install `runsc` and run with `--runtime=runsc`. | gVisor | N/A | - | NO | Not needed for single-owner use. |
| SDK-29-32 | gVisor overhead: about 0% for CPU-bound work, about 2x for simple syscalls, up to 10-200x for heavy open/close file I/O; often worth it for multi-tenant or untrusted content. | gVisor | N/A | - | NO | Document work is file-heavy; overhead would be high. |
| SDK-29-33 | VMs give hardware isolation with their own kernel, but are not automatically safer than gVisor (depends on hypervisor and device emulation); Firecracker boots in under 125 ms with under 5 MiB overhead. | Virtual machines | N/A | - | NO | |
| SDK-29-34 | VM pattern: no external interface; all traffic over `vsock` to a host proxy that enforces allowlists and injects credentials. | Virtual machines | N/A | - | NO | |
| SDK-29-35 | Cloud: private subnet without internet gateway; firewall blocks all egress except to the proxy; a proxy (e.g. Envoy `credential_injector`) validates, allowlists, injects credentials and forwards; minimal IAM for the agent's service account. | Cloud deployments | N/A | - | NO | GCP VM network design is owned elsewhere (memory: VM owned elsewhere). |
| SDK-29-36 | Cloud: log all traffic at the proxy for audit. | Cloud deployments | PARTIAL | see SDK-29-29 | ADOPT | Same fix. |
| SDK-29-37 | Proxy pattern for credentials: a proxy outside the boundary adds credentials to outgoing requests; benefits: the agent never sees them, endpoint allowlist, request logging, one secure credential store. | The proxy pattern | N/A | no outbound credentials | NO | Keep this pattern if git or API credentials are ever added. |
| SDK-29-38 | `ANTHROPIC_BASE_URL` routes only sampling requests to a plaintext HTTP proxy that can inspect, modify and inject credentials. | Configuring a proxy | N/A | model endpoint is `llm.base_url` (config.py:27) | NO | |
| SDK-29-39 | `HTTP_PROXY`/`HTTPS_PROXY` route all HTTP traffic system-wide; for HTTPS the proxy only sees a CONNECT tunnel unless it intercepts TLS. | Configuring a proxy | SAME | sandbox env sets HTTP(S)_PROXY and lower-case forms plus NO_PROXY (sandbox.py:185-188) | NO | |
| SDK-29-40 | Proxy choices: Envoy (`credential_injector`), mitmproxy (TLS-terminating), Squid (ACLs, caching), LiteLLM (LLM gateway with credential injection and rate limits). | Implementing a proxy | N/A | own small proxy (netproxy.py) | NO | |
| SDK-29-41 | Other services (git, databases, internal APIs): expose them through a custom tool / MCP server that forwards to a host-side service which adds credentials; no TLS interception needed and the agent sees only the tool interface. | Custom tools | SAME | web_fetch and check_page are harness-side tools outside the sandbox (tools/web.py; tools/browser.py:6) | NO | Pattern already used; no credentials today. |
| SDK-29-42 | Traffic forwarding: to modify HTTPS to arbitrary services you need a TLS-terminating proxy outside the container, its CA in the agent's trust store, and HTTP(S)_PROXY set; it covers any HTTP service at the cost of certificate management. | Traffic forwarding | N/A | - | NO | |
| SDK-29-43 | Not every program honours HTTP(S)_PROXY (Node `fetch()` ignores it unless `NODE_USE_ENV_PROXY=1` on Node 24+); cover the rest with proxychains or an iptables redirect to a transparent proxy. | Traffic forwarding | PARTIAL | programs that ignore the proxy fail closed because the sandbox has no network (sandbox.py:121-122); `NODE_USE_ENV_PROXY` is not set (sandbox.py:179-188) | CHECK | Safe as is; setting the variable would only make Node scripts work in allowlist mode. |
| SDK-29-44 | A transparent proxy intercepts at network level without client configuration (Squid or mitmproxy in transparent mode); both routes still need the TLS-terminating proxy and trusted CA. | Traffic forwarding, note | N/A | - | NO | |
| SDK-29-45 | Read-only access can still expose credentials; exclude or sanitise `.env`/`.env.local`, `~/.git-credentials`, `~/.aws/credentials`, `~/.config/gcloud/application_default_credentials.json`, `~/.azure/`, `~/.docker/config.json`, `~/.kube/config`, `.npmrc`/`.pypirc`, `*-service-account.json`, `*.pem`/`*.key`; copy only needed files or filter like `.dockerignore`. | Read-only code mounting | PARTIAL | none of these home paths are bound (sandbox.py:125-130); but whatever sits under `/opt` is readable (SDK-29-10) | ADOPT | Covered by the SDK-29-10 fix. |
| SDK-29-46 | Mount code read-only when the agent only analyses it. | Read-only code mounting | DIFFERENT | /work is writable by design; uploaded originals live in /work/docs (approvals.py:26) | CHECK | A read-only bind of `/work/docs` would protect the user's originals from edits as well as deletes (see SDK-22-29). |
| SDK-29-47 | Ephemeral writable space: tmpfs mounts (`/tmp:rw,noexec,nosuid,size=100m`, `/workspace:rw,noexec,size=500m`) cleared when the container stops. | Writable locations | PARTIAL | `/tmp` tmpfs per command (sandbox.py:119), no size cap | CHECK | See SDK-29-24. |
| SDK-29-48 | To review before persisting use an overlay filesystem (inspect, apply or discard the layer); for persistent output mount a dedicated volume kept apart from sensitive dirs. | Writable locations | SAME | git checkpoint before every user message and rewind/restore (api.py:109; workspace.py:46-50,71-90) give review/discard; workspaces are their own directory tree (config.py:131) | NO | |

## 30 Agent SDK reference - TypeScript
URL: https://code.claude.com/docs/en/agent-sdk/typescript.md | fetched: 2026-10-29 | raw: inv/raw/SDK/typescript.txt (6170 lines) | method: curl-md

Harness = `D:\arcnave-harness` (read-only). Evidence paths are relative to it. 326 rules (SDK-30-1..326).

### Section ledger
| Section heading | rules |
|---|---|
| # Agent SDK reference - TypeScript (intro) | 0 (title) |
| ## Installation | 1 |
| ### Compile to a single executable | 1 |
| ### Import the `/core` entry when you bundle the Agent SDK | 1 |
| ## Functions | 0 (group heading) |
| ### `query()` + #### Parameters + #### Returns | 2 |
| ### `startup()` + #### Parameters + #### Returns + #### Example | 2 |
| ### `prewarm()` + #### Example | 2 |
| ### `tool()` + #### Parameters | 1 |
| #### `ToolAnnotations` | 2 |
| ### `createSdkMcpServer()` + #### Parameters | 2 |
| ### `listSessions()` + #### Parameters + #### Return type: `SDKSessionInfo` + #### Example | 2 |
| ### `getSessionMessages()` + #### Parameters + #### Return type: `SessionMessage` + #### Example | 2 |
| ### `getSessionInfo()` + #### Parameters | 1 |
| ### `renameSession()` + #### Parameters | 1 |
| ### `tagSession()` + #### Parameters | 1 |
| ### `forkSession()` + #### Parameters | 2 |
| ### `resolveSettings()` + #### Parameters + #### Return type: `ResolvedSettings` + #### Example | 2 |
| ## Types | 0 (group heading) |
| ### `Options` | 52 (SDK-30-26..77) |
| #### Handle slow or stalled API responses | 4 |
| ### `Query` object + #### Methods | 12 |
| #### `setMcpPermissionModeOverride()` | merged into SDK-30-91 |
| #### `seedReadState()` | 1 |
| #### `backgroundTasks()` | 1 |
| #### `applyFlagSettings()` | 1 |
| #### `updateSettings()` | 1 |
| #### `toggleMcpServer()` | merged into SDK-30-91 |
| ### `WarmQuery` + #### Methods | 1 (SDK-30-98) |
| ### `SpareProcess` + #### Members | merged into SDK-30-98 |
| ### `SDKControlInitializeResponse` | 2 |
| ### `SDKControlInterruptResponse` | 2 |
| ### `SDKControlGetContextUsageResponse` | 3 |
| #### Find a row by ID, a server's instruction tokens, or an entry's plugin and file | 1 |
| ### `SDKControlReadFileResponse` + #### What `readFile()` can read | 1 |
| ### `SDKControlReloadPluginsResponse` | 1 |
| #### Load more plugin folders with `addPlugins` + ##### When `reloadPlugins()` doesn't load the `addPlugins` folders | 1 |
| ### `SDKControlReloadSkillsResponse` + ### `SDKControlReloadOutputStylesResponse` | 1 |
| ### `SDKControlMcpReadResourceResponse` | 1 |
| ### `AgentDefinition` | 9 |
| ### `AgentMcpServerSpec` | 1 (type signatures only) |
| ### `SettingSource` + #### Default behavior + #### Why use settingSources | 1 |
| #### Settings precedence | 1 |
| ### `PermissionMode` | 1 |
| ### `CanUseTool` | 4 |
| ### `PermissionResult` | 1 |
| ### `ToolConfig` | 1 |
| ### `McpServerConfig` + #### `McpStdioServerConfig` + #### `McpSSEServerConfig` + #### `McpHttpServerConfig` + #### `McpClaudeAIProxyServerConfig` | 1 (type signatures only) |
| #### `McpSdkServerConfigWithInstance` + #### `McpServerToolPolicy` + ##### `permission_policy` values | 2 |
| ##### Permission modes that can approve an `always_ask` call | 1 |
| ### `SdkPluginConfig` | 1 |
| ## Message Types | 0 (group heading) |
| ### `SDKMessage` | 2 |
| ### `SDKAssistantMessage` | 5 |
| ### `SDKUserMessage` | 7 |
| ### `SDKUserMessageReplay` | 1 |
| ### `SDKResultMessage` | 10 |
| #### `user_message_uuid` | 2 |
| #### `user_message_uuids` | 1 |
| #### `resume_reason` | 1 |
| #### `queued_turn_count` | 1 |
| #### `startup_failure_reason` | 1 |
| ### `SDKSystemMessage` | 2 |
| ### `SDKPartialAssistantMessage` | 1 |
| ### `SDKCompactBoundaryMessage` | 1 |
| ### `SDKInformationalMessage` | 1 |
| ### `SDKWorkerShuttingDownMessage` | 1 |
| ### `SDKPluginInstallMessage` | 1 |
| ### `SDKPermissionDeniedMessage` | 2 |
| ### `SDKPermissionDenial` | merged into SDK-30-175 |
| ### `SDKContextUsage` | 1 |
| ### `SDKContextUsageCategory` | 1 |
| ### `SDKUsageReport` | 1 |
| ### `SDKMessageOrigin` | 1 |
| ### Task-notification subkinds | 1 |
| #### Declare a scheduled run | 1 |
| ### Peer origin fields | 1 |
| ## Hook Types | 1 |
| ### `HookEvent` + ### `HookInput` | 1 |
| ### `HookCallback` + ### `HookCallbackMatcher` | 1 |
| ### `BaseHookInput` | 1 |
| #### `PreToolUseHookInput` | 1 |
| #### `PostToolUseHookInput` | 1 |
| #### `PostToolUseFailureHookInput` | 1 |
| #### `PostToolBatchHookInput` | 1 |
| #### `PermissionDeniedHookInput` + #### `NotificationHookInput` | 1 |
| #### `UserPromptSubmitHookInput` + #### `UserPromptExpansionHookInput` | 1 |
| #### `SessionStartHookInput` + #### `SessionEndHookInput` + #### `SetupHookInput` | 1 |
| #### `StopHookInput` | 1 |
| #### `StopFailureHookInput` | 1 |
| #### `SubagentStartHookInput` + #### `SubagentStopHookInput` | 1 |
| #### `PreCompactHookInput` + #### `PostCompactHookInput` | 1 |
| #### `PreModelSwitchHookInput` + #### `PostModelSwitchHookInput` | 1 |
| #### `PermissionRequestHookInput` | 1 |
| #### `TeammateIdleHookInput` + #### `TaskCreatedHookInput` + #### `TaskCompletedHookInput` | 1 |
| #### `ElicitationHookInput` + #### `ElicitationResultHookInput` | 1 |
| #### `ConfigChangeHookInput` + #### `InstructionsLoadedHookInput` | 1 |
| #### `DirectoryAddedHookInput` + #### `WorktreeCreateHookInput` + #### `WorktreeRemoveHookInput` + #### `CwdChangedHookInput` + #### `FileChangedHookInput` | 1 |
| #### `MessageDisplayHookInput` | 1 |
| ### `HookJSONOutput` + #### `AsyncHookJSONOutput` | 1 |
| #### `SyncHookJSONOutput` | 7 |
| ## Tool Input Types + ### `ToolInputSchemas` | 1 |
| ### Agent (input) | 1 |
| ### AskUserQuestion (input) | 1 |
| ### Bash (input) | 2 |
| ### Monitor (input) | 1 |
| ### TaskOutput | 1 |
| ### Edit (input) | 1 |
| ### Read (input) | 1 |
| ### Write (input) | 1 |
| ### Glob (input) | 1 |
| ### Grep (input) | 1 |
| ### TaskStop (input) | 1 |
| ### NotebookEdit (input) | 1 |
| ### WebFetch (input) | 1 |
| ### WebSearch (input) | 1 |
| ### Workflow (input) | 1 |
| ### TodoWrite (input) | 2 |
| ### TaskCreate + ### TaskUpdate + ### TaskGet + ### TaskList (input) | 1 |
| ### ExitPlanMode + ### EnterPlanMode (input) | 1 |
| ### ListMcpResources + ### ReadMcpResource + ### ReadMcpResourceDir + ### RefreshMcpTools + ### McpInput (input) | 1 |
| ### EnterWorktree + ### ExitWorktree (input) | 1 |
| ### CronCreate + ### CronDelete + ### CronList (input) | 1 |
| ### ScheduleWakeup (input) | 1 |
| ### RemoteTrigger (input) | 1 |
| ### PushNotification (input) | 1 |
| ### REPL | 1 |
| ### ReportFindings (input) | 1 |
| ### Artifact (input) | 1 |
| ### Projects (input) | 1 |
| ### ShowOnboardingRolePicker (input) | 1 |
| ## Tool Output Types + ### `ToolOutputSchemas` | 1 |
| ### Agent (output) | 2 |
| ### AskUserQuestion (output) | 1 |
| ### Bash (output) | 3 |
| ### Monitor (output) | 1 |
| ### Edit (output) | 1 |
| ### Read (output) | 1 |
| ### Write (output) | 1 |
| ### Glob (output) | 1 |
| ### Grep (output) | 1 |
| ### TaskStop (output) | 1 |
| ### NotebookEdit (output) | 1 |
| ### WebFetch (output) | 1 |
| ### WebSearch (output) | 1 |
| ### Workflow (output) | 1 |
| ### TodoWrite (output) | 1 |
| ### TaskCreate + ### TaskUpdate + ### TaskGet + ### TaskList (output) | 1 (type signatures only) |
| ### ExitPlanMode + ### EnterPlanMode (output) | 1 |
| ### ListMcpResources + ### ReadMcpResource + ### ReadMcpResourceDir + ### RefreshMcpTools + ### McpOutput (output) | 1 |
| ### EnterWorktree + ### ExitWorktree (output) | 1 (type signatures only) |
| ### CronCreate + ### CronDelete + ### CronList (output) | 1 |
| ### ScheduleWakeup (output) | 1 |
| ### RemoteTrigger + ### PushNotification (output) | 1 |
| ### ReportFindings (output) | 1 |
| ### Artifact (output) | 1 |
| ### Projects (output) | 1 |
| ### ShowOnboardingRolePicker (output) | 1 |
| ## Permission Types | 0 (group heading) |
| ### `PermissionUpdate` + ### `PermissionBehavior` + ### `PermissionUpdateDestination` + ### `PermissionRuleValue` | 1 |
| ## Other Types | 0 (group heading) |
| ### `ApiKeySource` | 1 |
| ### `SdkBeta` | 1 |
| ### `SlashCommand` | 1 |
| ### `ModelInfo` | 1 |
| ### `AgentInfo` | 1 |
| ### `McpServerProvenance` | 1 |
| ### `McpServerStatus` + #### When a tool's `_meta.ui` holds only `visibility` | 1 |
| ### `McpServerStatusConfig` + ### `AccountInfo` + ### `ConfigScope` | 1 (type signatures only) |
| ### `ModelUsage` | 1 |
| ### `NonNullableUsage` + ### `Usage` | 1 |
| ### `CallToolResult` + ### `SDKMcpResourceLink` | 1 |
| ### `ThinkingConfig` | 1 |
| ### `SpawnedProcess` + ### `SpawnOptions` | 1 |
| ### `McpSetServersResult` | 1 |
| ### `RewindFilesResult` | 1 |
| ### `SDKStatusMessage` | 1 |
| ### `SDKTaskNotificationMessage` | 2 |
| ### `SDKToolUseSummaryMessage` | 1 |
| ### `SDKHookStartedMessage` + ### `SDKHookProgressMessage` + ### `SDKHookResponseMessage` | 1 |
| ### `SDKToolProgressMessage` | 2 |
| ### `SDKAuthStatusMessage` | 1 |
| ### `SDKTaskStartedMessage` | 1 |
| ### `SDKTaskProgressMessage` | 1 |
| ### `SDKTaskUpdatedMessage` | 1 |
| ### `SDKBackgroundTasksChangedMessage` | 1 |
| ### `SDKThinkingTokensMessage` | 1 |
| ### `SDKSessionStateChangedMessage` | 1 |
| ### `SDKFilesPersistedEvent` | 1 |
| ### `SDKRateLimitEvent` | 1 |
| ### `SDKLocalCommandOutputMessage` | 1 (type signatures only) |
| ### `SDKCommandsChangedMessage` | 1 |
| ### `SDKPromptSuggestionMessage` | 1 |
| ### `SDKConversationResetMessage` | 1 |
| ### `BUILTIN_TOOL_NAMES` and `LEGACY_TOOL_NAME_ALIASES` | 1 |
| ### `AbortError` | 1 |
| ## Sandbox Configuration | 0 (group heading) |
| ### `SandboxSettings` + #### Example usage | 7 |
| ### `SandboxNetworkConfig` | 4 |
| ### `SandboxFilesystemConfig` | 1 |
| ### Permissions Fallback for Unsandboxed Commands | 1 (SDK-30-325; SDK-30-317 counted under SandboxSettings) |
| ## See also | 1 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-30-1 | The SDK ships a native Claude Code binary as an optional platform dependency; SDK version tracks the CLI version (v0.3.191 bundles CLI v2.1.191); missing binary throws "Native CLI binary for <platform>-<arch> not found", fix with `pathToClaudeCodeExecutable`. | Installation | N/A | - | NO | Packaging of a Node SDK; harness is an in-process Python package. |
| SDK-30-2 | `bun build --compile` cannot resolve the bundled CLI; embed the platform binary and extract with `extractFromBunfs()` (needs v0.3.144+); one platform binary per executable; Windows subpath `claude.exe`. | Compile to a single executable | N/A | - | NO | Build/packaging only. |
| SDK-30-3 | `/core` entry (v0.3.282+, TS 5.0+) exports the same core functions but omits `prewarm()`, `InMemorySessionStore`, list/read/fork/import/summarize helpers; never load root and `/core` in one process (two copies of state). | Import the `/core` entry | N/A | - | NO | Bundling only. |
| SDK-30-4 | `query({prompt, options})` takes either a string or an async iterable of user messages ("streaming mode") and returns an async generator of SDK messages with extra control methods. | query() | PARTIAL | harness/orchestrator.py:214 (run(task: str)), :255 (follow_up), harness/api.py:131-133 (SSE event stream) | CHECK | Harness streams events out (bus) but takes one string per run; no input stream that can push new user messages into a running loop. |
| SDK-30-5 | Messages yielded by the generator are the single output channel; every run ends with a result message. | query() Returns | SAME | harness/orchestrator.py:658-663 (final + receipt events, RunResult), :241-248 (error still emits final + receipt) | NO | Already done. |
| SDK-30-6 | `startup()` pre-spawns the CLI and completes the initialize handshake so the first query has no spawn cost; `initializeTimeoutMs` default 60000, timeout rejects. | startup() | N/A | harness/api.py:96-106 (Orchestrator built in-process per session) | NO | No subprocess to pre-warm. |
| SDK-30-7 | `startup()` keeps only the newest `hook_progress` of a SessionStart/Setup hook before the handshake, plus `hook_started`, and delivers them when `.query()` is iterated. | startup() Returns | N/A | - | NO | No SessionStart hooks in harness (see hook rows). |
| SDK-30-8 | `prewarm()` (alpha, v0.3.282+) starts a spare process (~230-260 MB) before the session cwd is known; throws if `resume`/`continue`/`forkSession` set; mcpServers/hooks/canUseTool/settingSources/systemPrompt/plugins are fixed for the spare's life. | prewarm() | N/A | - | NO | Process pool feature. |
| SDK-30-9 | After a refused `claim()`, the claimed query throws once it has yielded the error result; error text starting `option_not_applied` means the prompt did run. | prewarm() Example | N/A | - | NO | - |
| SDK-30-10 | `tool()` defines an in-process MCP tool with a Zod schema; `searchHint` is a one-line phrase shown in the deferred-tool list under tool search; `alwaysLoad: true` keeps the full schema in the first prompt. | tool() | DIFFERENT | harness/tools/base.py:27-43 (Tool dataclass: name, description, parameters, read_only, available), :58-60 (all available schemas sent every call) | NO | ~14 tools, all loaded every call; no tool search needed at this size. |
| SDK-30-11 | ToolAnnotations defaults: `readOnlyHint` false, `destructiveHint` true, `idempotentHint` false, `openWorldHint` true; hints only, never a security basis. | ToolAnnotations | PARTIAL | harness/tools/base.py:33 (read_only flag only); harness/approvals.py:19-22 (destruction judged by command regex, not a tool flag) | NO | Harness has the readOnly hint (used for parallel reads, orchestrator.py:287-289). Destructive/open-world hints are not needed: approvals classify bash commands. |
| SDK-30-12 | An `always_ask` tool must set `destructiveHint: true` explicitly: Claude Code treats unset as false for always_ask, so the auto-mode classifier could approve it. | ToolAnnotations | N/A | harness/approvals.py:90-95 (always_ask is a command category, checked before auto_allow) | NO | Harness always_ask cannot be overridden by a classifier (no classifier). |
| SDK-30-13 | `createSdkMcpServer({name, version, instructions, tools, alwaysLoad, timeout})`: `instructions` become an MCP instructions block for the model; `timeout` (ms, whole number >= 1000, else ignored; v0.3.248+) replaces `MCP_TOOL_TIMEOUT` for that server. | createSdkMcpServer() | MISSING | grep "mcp" over harness/*.py, harness/tools/*.py: no hits | NO | No MCP client in harness; offline local tools only. Not adopted (no use case named by owner). |
| SDK-30-14 | Per-tool-call timeout should be configurable per tool source. | createSdkMcpServer() | PARTIAL | harness/tools/shell.py:149 (bash 1-600 s), harness/config.py:192 (browser 90 s), :227 (web_fetch 300 s) | NO | Each harness tool has its own fixed timeout. |
| SDK-30-15 | `listSessions({dir, limit, includeWorktrees=true})` returns sessions sorted by `lastModified` descending; includes sessions of all worktree paths of the repo by default. | listSessions() | PARTIAL | harness/trajectory.py:41-43 (sorted by mtime desc), harness/api.py:275-284 (GET /sessions, first 100) | NO | No per-workspace filter or caller limit; fine for the UI. |
| SDK-30-16 | Session info carries: sessionId (UUID), summary (custom title, else most recent prompt, else auto summary, else first prompt), lastModified, fileSize, customTitle (set by --name, /rename, a hook's `sessionTitle`, renameSession, else AI title), firstPrompt, gitBranch, cwd, tag, createdAt. | listSessions() SDKSessionInfo | PARTIAL | harness/trajectory.py:54-56 (summarize_session: steps, tool_calls, interventions, tokens) | ADOPT | No title/summary/firstPrompt per session: the UI list cannot show a readable name. Small add (first user task text). |
| SDK-30-17 | `getSessionMessages(id, {dir, limit, offset, includeSystemMessages=false})` returns user/assistant messages; system ones (compact boundaries) only on request; subagent messages carry `parent_tool_use_id` and (nested, v2.1.202+) `parent_agent_id`. | getSessionMessages() | PARTIAL | harness/api.py:15 (GET /sessions/{id} replay), harness/subagents.py:60 (sub session id = parent id + "-sub<kind><n>") | NO | Replay returns the whole trajectory; subagent link is by id naming, not a field. |
| SDK-30-18 | Paging with limit/offset over a transcript. | getSessionMessages() | MISSING | harness/api.py:15 | NO | Not needed for local UI sizes. |
| SDK-30-19 | `getSessionInfo(id)` reads one session's metadata without scanning the project dir; returns undefined when not found. | getSessionInfo() | PARTIAL | harness/api.py:452 (/sessions/{id}) | NO | - |
| SDK-30-20 | `renameSession(id, title)` appends a custom-title entry; title must be non-empty after trimming; latest title wins. | renameSession() | MISSING | - | CHECK | UI has no session titles (ties to SDK-30-16). |
| SDK-30-21 | `tagSession(id, tag or null)`: null clears; latest tag wins. | tagSession() | MISSING | - | NO | Not needed. |
| SDK-30-22 | `forkSession(id, {upToMessageId, title})` copies the transcript (up to and including a message uuid) into a new session; default title "<original> (fork)"; the fork does not carry file checkpoints; throws on non-UUID id, missing/empty session, or unknown `upToMessageId`. | forkSession() | MISSING | harness/orchestrator.py:190-211 (rewind cuts in place, no copy) | CHECK | Harness can rewind but not branch. Fork = copy state.json + trajectory to a new id. |
| SDK-30-23 | Fork result id is passed as `resume` to continue the fork. | forkSession() | PARTIAL | harness/api.py:89 (session_id from body), :104 (load_state resumes) | NO | Resume by id exists; fork does not. |
| SDK-30-24 | `resolveSettings({cwd, settingSources, managedSettings, serverManagedSettings})` (alpha) merges settings like the CLI, without spawning it; returns `effective`, per-key `provenance`, and per-source `sources` low-to-high precedence; does not run `policyHelper`, does not fetch server-managed settings. | resolveSettings() | PARTIAL | harness/config.py:3-4, :336-346 (env > yaml > defaults), :271-273 (to_dict) | NO | Effective settings available; no per-key provenance. |
| SDK-30-25 | A live session ignores `permissions.defaultMode` values `auto` and `bypassPermissions` coming from project/local settings (only the snapshot shows them). | resolveSettings() | SAME (by design) | harness/approvals.py:60 (auto_allow only from env ARCNAVE_AUTO_APPROVE=1, never from a project file) | NO | Workspace files cannot raise the permission mode. |
| SDK-30-26 | Options.`abortController` default `new AbortController()`: cancels the run. | Options | SAME | harness/api.py:340-344 (POST /sessions/{id}/cancel -> task.cancel()), harness/orchestrator.py:238-240 (CancelledError keeps state) | NO | Stop button (owner decision). |
| SDK-30-27 | Options.`additionalDirectories` default `[]`: extra readable dirs (passed as `--add-dir`); with the `project` source their skills/commands/subagents also load. | Options | DIFFERENT | harness/sandbox.py:115-135 (bwrap binds only /work + ro system dirs) | NO | One workspace per chat by design. |
| SDK-30-28 | Options.`agent` default undefined: names the main-thread agent (must exist in `agents` or settings). | Options | PARTIAL | harness/orchestrator.py:100,116 (system_prompt override), harness/subagents.py:21-31 | NO | Main-thread prompt is replaceable in code only. |
| SDK-30-29 | Options.`agents` default undefined: define subagents in code (AgentDefinition). | Options | SAME | harness/subagents.py:21-37 (SUBAGENT_PROMPTS + KIND_TOOLS) | NO | Fixed kinds, defined in code. |
| SDK-30-30 | Options.`agentProgressSummaries` default false: one-line progress summaries for subagents, sent on `task_progress.summary` (foreground and background). | Options | MISSING | harness/subagents.py:62-66 (stream_content=False; parent sees only the final <=1500 chars) | CHECK | UI shows nothing readable while a subagent runs. |
| SDK-30-31 | Options.`allowDangerouslySkipPermissions` default false: required to use `bypassPermissions`, at start or via `setPermissionMode()`. | Options | SAME (equivalent) | harness/approvals.py:60 (auto_allow only via env ARCNAVE_AUTO_APPROVE=1), :93 (always_ask still asked) | NO | Explicit opt-in needed to skip prompts. |
| SDK-30-32 | Options.`allowedTools` default `[]`: auto-approve the named tools (except reads from network paths); it does NOT restrict the tool set; unlisted tools fall to permissionMode/canUseTool; naming a task-tracking tool opts the session into task tracking. | Options | DIFFERENT | harness/orchestrator.py:99,111,499 (tool_allowlist = which tools are offered), harness/approvals.py:66-88 (approval by command class) | NO | Harness allowlist restricts what is offered (like `tools`); approval is per command class. |
| SDK-30-33 | Options.`betas` default `[]`. | Options | N/A | - | NO | Claude API beta headers. |
| SDK-30-34 | Options.`canUseTool` default undefined: called only when the permission flow falls through to a prompt; never for calls auto-approved by allowedTools, allow rules or mode; an allow rule cannot pre-approve the actions no mode auto-approves. | Options | SAME | harness/orchestrator.py:581-592 (needs_approval -> approvals.confirm only for flagged calls), harness/approvals.py:90-111, :93 (always_ask beats auto_allow) | NO | - |
| SDK-30-35 | Options.`continue` default false: continue the most recent conversation. | Options | PARTIAL | harness/api.py:89,96-106 (same session_id -> load_state) | NO | Resume by explicit id only, no "most recent". |
| SDK-30-36 | Options.`cwd` default `process.cwd()`. | Options | SAME | harness/orchestrator.py:97,108 (workdir), harness/api.py:94 (Workspace per user) | NO | - |
| SDK-30-37 | Options.`debug` default false / `debugFile` (implies debug). | Options | SAME (equivalent) | harness/trajectory.py:14-28 (every event recorded to JSONL) | NO | Always-on trajectory log. |
| SDK-30-38 | Options.`disallowedTools` default `[]`: a bare name removes the tool from context; a scoped rule such as `Bash(rm *)` keeps the tool and denies matching calls in every mode, including bypassPermissions (for the command as written). | Options | PARTIAL | harness/orchestrator.py:499 (allowlist removes tools), harness/approvals.py:66-88 (destructive patterns ask; deny_all denies), harness/config.py:240 (always_ask) | NO | No user-configurable per-command deny that holds in auto_allow; always_ask covers delete_upload/send only. |
| SDK-30-39 | Options.`effort` low/medium/high/xhigh/max, default undefined: guides thinking depth with adaptive thinking. | Options | SAME (equivalent) | harness/config.py:120-125 (light/standard/high/ultra -> reasoning_effort + thinking_budget), config.ui.yaml:41-45 | OWNER | Thinking budgets 6K/12K/24K are an owner decision. |
| SDK-30-40 | Options.`enableFileCheckpointing` default false: track file changes so `rewindFiles` can restore them. | Options | SAME | harness/api.py:109 (ws.checkpoint before each user message), harness/workspace.py:71-93 (git checkpoint / rewind_files), harness/api.py:288-330 | NO | Always on (git), also covers changes made by bash. |
| SDK-30-41 | Options.`env` default `process.env`: when set it REPLACES the subprocess env (spread process.env to keep PATH); `CLAUDE_AGENT_SDK_CLIENT_APP` names the app in User-Agent. | Options | SAME (equivalent) | harness/sandbox.py:170-205 (_prepare builds a fresh env for the sandbox) | NO | Sandbox gets a constructed env, not the host env. |
| SDK-30-42 | Options.`executable` (auto) / `executableArgs` `[]` / `extraArgs` `{}` / `pathToClaudeCodeExecutable` (auto) / `spawnClaudeCodeProcess` / `stderr` callback. | Options | N/A | - | NO | Process-launch plumbing of the Node SDK. |
| SDK-30-43 | Options.`fallbackModel` default undefined: model(s) to use when the primary fails; comma-separated chain. | Options | MISSING | harness/llm.py:183-207 (retries on the same model only) | NO | One local model; no second model served. |
| SDK-30-44 | Options.`forkSession` default false: with `resume`, continue under a new session id, original untouched. | Options | MISSING | harness/api.py:96-106 | CHECK | See SDK-30-22. |
| SDK-30-45 | Options.`forwardSubagentText` default false: forward a foreground subagent's text/thinking as messages tagged `parent_tool_use_id`; otherwise they are omitted. | Options | DIFFERENT | harness/subagents.py:62-66 (stream_content=False), :83-86 (parent gets <=1500 chars) | NO | Same default (subagent text kept out of the parent); no nested view in the UI. |
| SDK-30-46 | Options.`hooks` default `{}`: in-process hook callbacks per event. | Options | PARTIAL | harness/config.py:255-258 (settings.hooks: command hooks), harness/hooks.py:355-443 | NO | Command hooks for PreToolUse/PostToolUse/Stop/SubagentStop only (see hook rows). |
| SDK-30-47 | Options.`includeHookEvents` default false: hook_started/progress/response messages in the stream; SessionStart/Setup lifecycle always included; Notification/SessionEnd/PreCompact/PostCompact never emit hook_started; progress only while a >1 s command hook prints; response only when a background hook finishes. | Options | PARTIAL | harness/orchestrator.py:366-368 (hook_command runs -> trajectory), :871-873 (hook events on bus) | NO | Logged/streamed, not split into started/progress/response. |
| SDK-30-48 | Options.`includePartialMessages` default false: stream partial (token) events. | Options | SAME | harness/orchestrator.py:692-709 (reasoning/content deltas on the bus), harness/api.py:133-140 | NO | Always streamed. |
| SDK-30-49 | Options.`loadTimeoutMs` default 60000 (alpha): per `sessionStore.load()/listSubkeys()` call on resume; fail instead of hang. | Options | N/A | harness/orchestrator.py:173-188 (local file load) | NO | No external session store. |
| SDK-30-50 | Options.`managedSettings`: host-supplied policy tier; ignored where admin managed settings exist unless `parentSettingsBehavior: 'merge'`; restrictive-only filter; never merged while a policyHelper supplies managed settings. | Options | N/A | - | NO | Enterprise policy tiers. |
| SDK-30-51 | Options.`maxBudgetUsd` default undefined: stop when the client-side cost estimate reaches it; the estimate can overshoot, so leave headroom; counts only this call's spend, not totals restored on resume. | Options | SAME (equivalent) | harness/config.py:67-70 (max_total_tokens 600000, cached prompt weight 0.1), harness/orchestrator.py:260-273 (budget reset per message) | OWNER | 600K tokens per message (owner). |
| SDK-30-52 | Options.`maxThinkingTokens` is deprecated; use `thinking`. | Options | SAME (equivalent) | harness/llm.py:143,167-170 (thinking_token_budget per request) | OWNER | Budgets 6K/12K/24K. |
| SDK-30-53 | Options.`maxTurns` default undefined (no cap): maximum agentic turns. | Options | DIFFERENT | harness/config.py:63 (max_steps 40), :115,120-125 (per-effort caps), config.ui.yaml:25,42-45 (40/40/60/80) | OWNER | Harness keeps step caps with the owner's guards; config.py:94-97 records that Claude has no default cap. |
| SDK-30-54 | Options.`mcpServers` default `{}` / `strictMcpConfig` default false (true = only passed servers; ignore .mcp.json, user settings, plugin servers, claude.ai connectors) / `onElicitation` (unhandled elicitations are declined automatically) / `permissionPromptToolName`. | Options | N/A | grep "mcp" over harness/*.py, harness/tools/*.py: no hits | NO | No MCP in harness. |
| SDK-30-55 | Options.`model` default from CLI. | Options | SAME | harness/config.py:28, harness/orchestrator.py:102,107 | NO | - |
| SDK-30-56 | Options.`outputFormat` `{type:'json_schema', schema}`: the agent's final result is structured output matching the schema. | Options | MISSING | grep response_format/json_schema/guided_json over harness: no hits | CHECK | Benchmarks that need exact JSON could use vLLM guided decoding on the final turn; needs a test. |
| SDK-30-57 | `outputStyle` is not an Options field; set it in inline `settings` or a settings file. | Options | N/A | - | NO | No output styles. |
| SDK-30-58 | Options.`permissionMode` default undefined -> session starts in `default` unless `permissions.defaultMode` sets one. | Options | SAME (equivalent) | harness/approvals.py:60 (default interactive) | NO | interactive = default mode. |
| SDK-30-59 | Options.`permissionPrompts` `'host'` (default) routes prompts to canUseTool / the prompt tool; `'none'` denies every call that would have prompted (v2.1.259+). | Options | SAME | harness/approvals.py:3-7,96-98 (deny_all = headless), config.yaml:32 (always_ask [] for headless benchmarks) | NO | - |
| SDK-30-60 | Options.`persistSession` default true; false = nothing on disk, cannot resume. | Options | SAME | harness/orchestrator.py:159-171 (save_state), :251-252 | NO | Always persisted. |
| SDK-30-61 | Options.`planModeInstructions`: in plan mode, replaces the plan-mode workflow body; the CLI still wraps it with the read-only preamble and the ExitPlanMode footer. | Options | MISSING | harness/orchestrator.py:234-235,438-446 (plan_preview: one plan call, no read-only mode) | CHECK | No read-only plan mode (see SDK-30-124). |
| SDK-30-62 | Options.`plugins` default `[]` (local plugin paths). | Options | N/A | harness/config.py:133 (skills_dir) | NO | No plugin system. |
| SDK-30-63 | Options.`projectConfigRoot` (v2.1.275+): trusted checkout that cwd is a worktree of; project settings/.mcp.json/.claude/* load from it; hooks start there; CLAUDE.md and .claude/rules still from cwd. | Options | N/A | - | NO | No worktrees. |
| SDK-30-64 | Options.`promptSuggestions` default false: after a turn emit a predicted next user prompt; skipped near usage limits. | Options | MISSING | - | NO | UI nicety; an extra model call on the local GPU. |
| SDK-30-65 | Options.`resume` / `resumeSessionAt` (resume at a message uuid) / `resumeDropsTurn` (v2.1.223+: refuse a truncating resume whose dropped range holds anything not from that turn, e.g. absorbed queued messages or task notifications). | Options | PARTIAL | harness/api.py:96-106 (resume by id), harness/orchestrator.py:190-211 (rewind to a user turn, then continue) | NO | Harness has no queued messages/notifications to absorb. |
| SDK-30-66 | Options.`sandbox` (SandboxSettings) default undefined. | Options | SAME (stronger) | harness/config.py:45-58, harness/sandbox.py:55-113,280-285 (fail-closed) | NO | See Sandbox rows. |
| SDK-30-67 | Options.`sessionId` default auto-generated UUID; may be set by caller. | Options | SAME | harness/api.py:89 (body session_id or header x-session or uuid4 hex[:12]) | NO | 12-hex ids, not UUID. |
| SDK-30-68 | Options.`sessionStore` (mirror transcripts to an external backend) / `sessionStoreFlush` default `'batched'`, or `'eager'` (alpha). | Options | N/A | - | NO | Single host. |
| SDK-30-69 | Options.`settings` (inline object, file path or JSON string) fills the flag-settings layer; runtime change via applyFlagSettings. `settingSources` default all sources; `[]` disables user/project/local; managed policy always loads. | Options | PARTIAL | harness/config.py:336-346 (ARCNAVE_CONFIG yaml + env) | NO | No runtime settings change. |
| SDK-30-70 | Options.`skills` `string[]` or `'all'`: exact names only (v0.3.221+ rejects malformed/wildcard names before start); adds the Skill tool to allowedTools; if `tools` is passed it must include `'Skill'`. | Options | PARTIAL | harness/orchestrator.py:112,115 (SkillRegistry, skills index in prompt), harness/tools/skill.py:27 | NO | All discovered skills offered; no per-session subset. |
| SDK-30-71 | Options.`systemPrompt` default = minimal prompt; string = custom; preset `claude_code` with `append`, `excludeDynamicSections` (move per-session context into the first user message for cache reuse across machines), `snapshot` (default reuses the prompt recorded on the first request; false rebuilds every request); an array with `SYSTEM_PROMPT_DYNAMIC_BOUNDARY` caches the static part. | Options | SAME (equivalent) | harness/orchestrator.py:116-126 (static SYSTEM; per-session lines swapped once "so the prefix cache still hits"), harness/api.py:111-118 (web on/off note in the user message) | NO | Static prompt per session = snapshot behaviour. |
| SDK-30-72 | Options.`taskBudget` `{total}` (alpha): API-side token budget; the model is told its remaining budget so it can pace tool use and wrap up. | Options | SAME | harness/config.py:71-72 (budget note every 10 %), harness/hooks.py:140-187 (budget_note / budget_warn) | OWNER | Owner's 600K budget with notes. |
| SDK-30-73 | Options.`thinking` default `{type:'adaptive'}` on supported models. | Options | DIFFERENT | harness/llm.py:143-170 (fixed thinking_token_budget per effort) | OWNER | Budgets 6K/12K/24K and reasoning_stall. |
| SDK-30-74 | Options.`title`: display title; on resume the persisted title wins; retitle with renameSession. | Options | MISSING | - | CHECK | See SDK-30-16/20. |
| SDK-30-75 | Options.`toolAliases`: map a built-in tool name to an MCP tool so Claude calls yours. | Options | N/A | - | NO | No MCP. |
| SDK-30-76 | Options.`toolConfig` (built-in tool behaviour) / `tools` (array of names, or preset `claude_code`). | Options | SAME (equivalent) | harness/orchestrator.py:99,111 (tool_allowlist), harness/api.py:99 (AGENT_TOOLS) | NO | - |
| SDK-30-77 | Options.`verbatimPrompts` default false: send every user message with `client_composed: true` (Claude Code skips some processing on those); use when the prompt includes content the end user did not type. | Options | PARTIAL | harness/api.py:111-127 (harness additions are bracketed notes / "[Attached]"), harness/prompts.py:3-5 | NO | Harness marks its own additions instead of a flag. |
| SDK-30-78 | `API_TIMEOUT_MS` default 600000: how long each attempt waits for response headers (not the whole stream); main loop and all subagents. | Handle slow or stalled API responses | SAME | harness/config.py:30 (timeout_s 600), harness/llm.py:192 (socket timeout per attempt) | NO | - |
| SDK-30-79 | `CLAUDE_CODE_MAX_RETRIES` default 10, cap 15, each retry with its own timeout; `CLAUDE_CODE_RETRY_WATCHDOG=1` retries capacity errors forever and raises other transient errors to 300 (v2.1.199+). | Handle slow or stalled API responses | DIFFERENT | harness/config.py:31 (max_retries 2; waits 1 s, 2 s, ...), harness/llm.py:183-207 | CHECK | A long benchmark dies on a short vLLM restart; consider more retries for connection/5xx only. |
| SDK-30-80 | `CLAUDE_ASYNC_AGENT_STALL_TIMEOUT_MS`: subagent stall watchdog, default stream-idle + 5 min (= 600000); resets on each stream event; on stall the subagent is aborted and the stall reported to the parent; a background subagent is marked failed with its partial result. | Handle slow or stalled API responses | PARTIAL | harness/llm.py:192 (600 s socket timeout also bounds a silent stream), harness/subagents.py:85-91 (stopped subagent -> PARTIAL result) | NO | An LLM error inside a subagent raises (orchestrator.py:241-248); no partial result in that path. |
| SDK-30-81 | Stream watchdog on by default (`CLAUDE_ENABLE_STREAM_WATCHDOG=0` disables); `CLAUDE_STREAM_IDLE_TIMEOUT_MS` default 300000, clamped to that minimum: aborts when headers arrived but the body stopped; then the automatic-retry rules apply; keep-alive `ping` events mean alive. | Handle slow or stalled API responses | PARTIAL | harness/llm.py:192 (idle socket timeout = 600 s) | NO | Idle limit 600 s, not 300 s; no retry after a mid-stream abort. |
| SDK-30-82 | Query.`interrupt()` (streaming input mode only) stops the current turn; with capability `interrupt_receipt_v1` returns the messages pending at the interrupt; undefined before v2.1.205. | Query object Methods | SAME (equivalent) | harness/api.py:340-344 (cancel), harness/orchestrator.py:238-240 (state saved; next message continues) | NO | Stop button (owner). |
| SDK-30-83 | Query.`rewindFiles(userMessageId, {dryRun})`: restore files to the state at a user message; dryRun previews; needs enableFileCheckpointing. | Query object Methods | PARTIAL | harness/api.py:288-330 (POST /sessions/{id}/rewind files/conversation), harness/workspace.py:86-93 | NO | No dry-run preview. |
| SDK-30-84 | Query.`setPermissionMode()` / `setModel()` (undefined or "default" resets; an auto-mode session falls back to default if the new model lacks auto) / `setMaxThinkingTokens()` (deprecated; null resets) — all only in streaming input mode. | Query object Methods | PARTIAL | harness/api.py:90 (effort per request via body/x-effort, used when a session is created), harness/approvals.py:60 (mode fixed at start) | NO | No mid-session mode switch. |
| SDK-30-85 | Query.`initializationResult()` (commands, models, account, output style) / `reinitialize()` (re-send initialize after a transport gap so pending permission requests reach canUseTool again; make the callback idempotent per request id; v2.1.195+). | Query object Methods | PARTIAL | harness/approvals.py:138-143 (resolve ignores unknown/done ids = idempotent), harness/api.py:8 (/events SSE) | CHECK | Check that a reconnecting UI sees a still-pending approval_request (subscribe uses replay=False at api.py:133). |
| SDK-30-86 | Query.`supportedCommands()` (mid-session changes from v0.3.216) / `supportedModels()` / `supportedAgents()` / `mcpServerStatus()` / `accountInfo()`. | Query object Methods | PARTIAL | harness/api.py:4 (GET /v1/models) | NO | Introspection only. |
| SDK-30-87 | Query.`getContextUsage({detail})`: context-window use by category, skill and tool (what `/context` shows), from token-counting requests that do not appear in the stream. | Query object Methods | PARTIAL | harness/orchestrator.py:756-763 (per-call prompt/completion/reasoning tokens to trajectory + bus) | CHECK | No breakdown by category (system, tools, skills, messages); would help tune the 600K budget. |
| SDK-30-88 | Query.`readFile(path, {maxBytes, encoding})`: resolved against cwd; default cap 1 MB, ceiling 10 MB; base64 for binaries; null on denial, missing file or transport error. | Query object Methods | N/A | harness/sandbox.py:260 (host_path) | NO | Host reads the workspace directly. |
| SDK-30-89 | Query.`reloadPlugins()` / `reloadSkills()` (skills added or edited mid-session become available) / `reloadOutputStyles()`. | Query object Methods | PARTIAL | harness/skills.py:64-69 (reload() runs only in __init__), :32-35 (a SKILL.md body is read from disk at each load), harness/api.py:99 (one process-wide `_skills`) | ADOPT | Edits to an existing skill apply at once; a new skill needs a restart. Call reload() per new session or add an endpoint. |
| SDK-30-90 | Query.`seedReadState(path, mtime)`: mark a file as read so a later Edit does not fail with "File has not been read yet" after the app dropped the Read; mtime in whole ms; skipped if the file changed after it; resolves either way. | seedReadState() | PARTIAL | harness/orchestrator.py:166,183 (files_read persisted across reload), harness/tools/fs.py:328-335 (edit needs a full read) | NO | No mtime check on the remembered read. |
| SDK-30-91 | Query.`reconnectMcpServer` / `toggleMcpServer` (disable = disconnect + remove tools; running calls of a disabled in-process server fail at once) / `setMcpServers` / `setMcpPermissionModeOverride` (`'default'`, `'auto'` or null; effective only in bypassPermissions or auto; never widens; unknown name stored with a warning) / `readMcpResource` (alpha, `ui://`). | Query object Methods; setMcpPermissionModeOverride(); toggleMcpServer() | N/A | grep mcp: no hits | NO | No MCP. |
| SDK-30-92 | Query.`streamInput(stream)`: feed further user messages for multi-turn. | Query object Methods | PARTIAL | harness/orchestrator.py:255-258 (follow_up after a run ends) | CHECK | No queued input while a run is in progress (Claude Code queues mid-turn messages). |
| SDK-30-93 | Query.`stopTask(taskId)`: stop one running background task. | Query object Methods | PARTIAL | harness/tools/shell.py:128 (bash kill=<job>), harness/orchestrator.py:407-412 (run end kills all jobs) | NO | No host-side per-task stop. |
| SDK-30-94 | Query.`backgroundTasks(toolUseId?)` (= Ctrl+B): move running Bash/subagents the turn waits on to the background; each returns at once with a running-in-background result; a task notification arrives when it finishes; true/false; rejects when background tasks are disabled (`CLAUDE_CODE_DISABLE_BACKGROUND_TASKS`). | backgroundTasks() | PARTIAL | harness/tools/shell.py:99-125,149-160 (a command over its timeout moves to a background job), config.ui.yaml:66 (background_exec false) | NO | Auto-move at timeout only; the model polls, no completion notification. |
| SDK-30-95 | Query.`applyFlagSettings()`: effortLevel/ultracode/permissions/hooks/skillOverrides/fastMode/agent apply next turn; `model` applies from the next model call of the current turn (subagents keep theirs); system prompt options never change mid-session; successive calls shallow-merge top-level keys; null clears (model -> CLI default; effortLevel -> model default; agent -> none; ultracode -> off); undefined does nothing; TypeScript only. Suggested use: tighten `permissions` after the agent reads untrusted input. | applyFlagSettings() | MISSING | harness/orchestrator.py:116-126 (system fixed per session), harness/approvals.py:60 | CHECK | Keep the idea: stricter approvals after web_fetch/untrusted input; harness has injection_scan (config.py:235) instead. |
| SDK-30-96 | Query.`updateSettings(source, settings)`: persists one allowlisted key: localSettings only `outputStyle`; userSettings only `effortLevel` (`max` writes nothing: session-only); rejects other keys, remote transport, excluded sources; no delete. | updateSettings() | N/A | - | NO | No settings files written by the host. |
| SDK-30-97 | Query.`close()`: terminate the process and clean up all resources. | Query object Methods | SAME | harness/orchestrator.py:249-250,407-412 (_kill_jobs in finally), :875-876 | NO | - |
| SDK-30-98 | WarmQuery: `query(prompt)` once per handle; `close()` discards; AsyncDisposable. SpareProcess: `claim` once (cwd required; may set additionalDirectories, model, permissionMode, maxThinkingTokens, settings overlay, appendSystemPrompt, title, agents, env tokens); refused for a missing folder or project settings that set env/agent/model; refused claim -> error result starting `not_claimed`; `exited` settles on exit. | WarmQuery; SpareProcess | N/A | - | NO | Process pooling. |
| SDK-30-99 | Initialize response reports commands, agents, output style(s), models, account, `fast_mode_state` (always, v2.1.219+) with `fast_mode_disabled_reason`, `claude_code_version` (v2.1.296+), and `hooks_applied`: true on the first initialize and on a repeated stdin initialize (new hooks replace old); false on a repeated initialize to a remote session (a second client cannot replace the first client's hooks); omitted when no hooks were sent. | SDKControlInitializeResponse | PARTIAL | harness/orchestrator.py:152-153 (session_start event: effort, workdir, sandbox), harness/hooks.py:363-369 (hooks fixed from settings at construction) | NO | Hooks come from config only; a client cannot replace them (same safety outcome as `false`). |
| SDK-30-100 | A successful initialize wrapper always carries `pending_permission_requests` (v2.1.268+): every unresolved permission request, re-dispatched to canUseTool; handle repeated request ids idempotently; a missing field means an older CLI, not "nothing pending". | SDKControlInitializeResponse | MISSING | harness/approvals.py:62,99-108 (pending futures kept in memory), harness/api.py:133 (subscribe(replay=False)) | ADOPT | A UI that reconnects mid-approval may never see the request again and the run waits 600 s then denies. Add a GET of pending approvals. |
| SDK-30-101 | Interrupt receipt `still_queued` lists UUIDs of user messages pending at the interrupt (queued plus already taken for the next turn); after the first turn started they are processed after the interrupt (possibly merged into one turn) unless cancelled; an interrupt before the first turn aborts it and those messages get no response; resending a listed message delivers it twice. | SDKControlInterruptResponse | N/A | harness/api.py:340-344 | NO | Harness has no queued-message model (see SDK-30-92). |
| SDK-30-102 | Receipt caveats: only messages enqueued with a UUID appear; only main-thread messages; may list UUIDs the client never sent (scheduled-task triggers) - ignore unknown ones; `cancel_queued: true` (capability `interrupt_cancel_queued_v1`, v2.1.219+) cancels them all (`cancelled` list, `still_queued` empty); the receipt is a snapshot that arrives before the interrupted turn's result. | SDKControlInterruptResponse | N/A | - | NO | Same reason. |
| SDK-30-103 | Context usage `detail: 'full'` (default) counts each category with token-counting requests that do not appear in the stream (cost tracking from the stream misses them; not billed on the Anthropic API); `'summary'` uses the last response usage plus local estimates, approximate; sending `/context` as a prompt attaches `context_usage` to the assistant message. | SDKControlGetContextUsageResponse | PARTIAL | harness/llm.py (estimate_tokens), harness/orchestrator.py:683,738-739 (server-counted prompt anchor + estimates) | NO | Harness already uses the "summary" method internally; no user-facing breakdown (SDK-30-87). |
| SDK-30-104 | Context categories: system_prompt, system_tools, mcp_tools, mcp_instructions, mcp_tools_deferred, system_tools_deferred, custom_agents, memory_files, skills, messages, autocompact_buffer, compact_buffer, free_space; `kind` used/free/buffer/deferred (classify on `kind`/`id`, not display name; treat unknown ids as absent); per-skill listing tokens with totalSkills vs includedSkills (shows whether every skill fit in the listing); messageBreakdown splits tool calls, tool results, attachments, assistant, user. | SDKControlGetContextUsageResponse | MISSING | harness/orchestrator.py:756-761 | CHECK | A per-category count in the trajectory would show where the 600K goes (tool results vs thinking). |
| SDK-30-105 | `maxTokens` is the model window or the lower auto-compaction window when one applies; `percentage` = totalTokens / that window; `apiUsage` is the latest response only, not a running total; deferredBuiltinTools/systemTools/systemPromptSections are left unset. | SDKControlGetContextUsageResponse | SAME (equivalent) | harness/config.py:98-103 (auto_compact window = served max_model_len - 33K reserve), harness/orchestrator.py:766-774 (room = window - prompt - margin) | NO | - |
| SDK-30-106 | Context-usage rows by `id`; `mcpInstructions` per server (estimates summing to the row); `pluginId` as `name@marketplace` (or origin like `inline`); `path` absent when no file defines the agent/skill. | Find a row by ID... | N/A | - | NO | MCP/plugins not in harness. |
| SDK-30-107 | `readFile()` response: contents, absPath, `truncated` when over maxBytes, `encoding: 'base64'`. It serves only regular files inside the session's working dirs plus a few of Claude Code's own session files (e.g. tool results); Read deny/ask rules still block; a broad Read allow does not widen it; else null. | SDKControlReadFileResponse; What readFile() can read | SAME (equivalent) | harness/sandbox.py:260-279 (host_path maps only /work paths), harness/tools/base.py:126-145 (spilled tool results readable under /spill) | NO | Host and model reads are confined to /work and /spill. |
| SDK-30-108 | `reloadPlugins()` response: commands, agents (read here, since supportedAgents() keeps the init list), plugins (name, path; `version` is author-controlled, validate), mcpServers, error_count; `holdOnCacheImpact: true` holds a reload that would invalidate the prompt cache (`held: true` + `cache_impact`: MCP servers added/removed as `plugin:<plugin>:<server>`, LSP tool adds/may-add/removes/may-remove). | SDKControlReloadPluginsResponse | N/A | - | NO | No plugins. Principle "do not invalidate the prompt cache mid-session" is kept: harness/orchestrator.py:121 (static SYSTEM per session). |
| SDK-30-109 | `addPlugins` (absolute paths, v0.3.301+/v2.1.301+) loads new plugin folders and reloads existing ones in one pass; added MCP servers connect unless `skipMcpDiscovery`; an added folder stays part of the session; on rejection nothing is added (relative path/malformed entry rejects the whole list; `disableSideloadFlags`; sandbox could not be rebuilt to keep shell writes out of the folder); held reloads add nothing; missing folder -> error_count >= 1 but stays listed. | Load more plugin folders with addPlugins; When reloadPlugins() doesn't load... | N/A | - | NO | No plugins. Note the sandbox rule: added config folders are kept unwritable by shell commands (harness: skills dir is outside /work, sandbox.py:115-135). |
| SDK-30-110 | `reloadSkills()` returns the skills after the reload (SlashCommand shape); `reloadOutputStyles()` returns built-in + custom style names. | SDKControlReloadSkillsResponse; SDKControlReloadOutputStylesResponse | PARTIAL | harness/skills.py:64-69 | ADOPT | See SDK-30-89. |
| SDK-30-111 | `readMcpResource()` reads only `ui://` URIs from a connected (non-SDK) server when capability `mcp_read_resource_v1` is present; strips `com.anthropic/` `_meta` keys; the HTML is untrusted third-party content: render it in a sandbox. | SDKControlMcpReadResourceResponse | N/A | - | NO | No MCP. Principle "render untrusted HTML sandboxed" matches harness/tools/browser.py:26 (check_page in headless Chromium outside the agent sandbox, allowlisted hosts config.py:189-191). |
| SDK-30-112 | AgentDefinition required fields: `description` (when to use it) and `prompt` (its system prompt). | AgentDefinition | SAME | harness/subagents.py:21-31 (per-kind prompt), :129-138 (tool description says when to use each kind) | NO | - |
| SDK-30-113 | AgentDefinition.`tools` omitted = inherits every tool available to subagents; to preload skills use `skills`, not 'Skill' in tools; `disallowedTools` also takes `mcp__server`, `mcp__server__*`, `mcp__*`. | AgentDefinition | SAME (equivalent) | harness/subagents.py:33-48 (SUB_TOOLS default; checker read-only list; web_fetch added when Web is on) | NO | - |
| SDK-30-114 | AgentDefinition.`model`: alias (`fable`, `opus`, `sonnet`, `haiku`, `inherit`) or full id; `inherit` = main model; omitted -> the subagent model order. | AgentDefinition | SAME (equivalent) | harness/subagents.py:62 (llm=ctx.llm: always the parent's model) | NO | One local model. |
| SDK-30-115 | AgentDefinition.`skills`: skill names preloaded into the agent's context. | AgentDefinition | MISSING | harness/subagents.py:62-66 (skills registry passed, nothing preloaded) | CHECK | Asset subagent is told to "use the relevant skill" but must load it itself; preloading the docx/xlsx skill would save a step. Needs a test. |
| SDK-30-116 | AgentDefinition.`maxTurns` (API round-trips before stopping); `effort` (named level or integer); `initialPrompt` (auto first user turn when the agent is the main thread). | AgentDefinition | SAME (equivalent) | harness/subagents.py:62,142 (effort light/standard -> per-effort max_steps, config.py:120-125) | NO | - |
| SDK-30-117 | AgentDefinition.`autoCompactWindow`: lower auto-compact window for this subagent, 100000-1000000 tokens (v0.3.296+). | AgentDefinition | PARTIAL | harness/config.py:98-103 (one auto_compact window for all agents) | NO | Same window for subagents. |
| SDK-30-118 | AgentDefinition.`background`: run as a non-blocking background task when invoked. | AgentDefinition | MISSING | harness/subagents.py:51-91 (run_subagent awaits the sub run), :112-125 (wide_research: parallel but the parent waits) | NO | Parent blocks; parallel fan-out via wide_research covers the main use. |
| SDK-30-119 | AgentDefinition.`omitClaudeMd`: leave user/project/local CLAUDE.md out of the agent's first context (managed policy still loads); for agents that get everything from the Agent prompt; ignored for the main thread (v0.3.271+). | AgentDefinition | SAME (equivalent) | harness/subagents.py:62-66 (no memory_text passed: subagents start without memory), :2-4 ("no memory tools") | NO | - |
| SDK-30-120 | AgentDefinition.`memory` source user/project/local; `permissionMode` follows the subagent inheritance rules; `criticalSystemReminder_EXPERIMENTAL` adds a critical reminder to the system prompt. | AgentDefinition | PARTIAL | harness/subagents.py:65 (approvals=ctx.approvals: parent's gate), :2-4 (no memory) | NO | Subagents inherit the parent's approval gate. |
| SDK-30-121 | AgentMcpServerSpec: a parent server name or an inline stdio/SSE/HTTP/SDK config. | AgentMcpServerSpec | N/A | - | NO | type signatures only, no rule beyond MCP. |
| SDK-30-122 | SettingSource values: `user` (~/.claude/settings.json), `project` (.claude/settings.json, version controlled), `local` (.claude/settings.local.json, gitignored when Claude Code writes it). Omitted -> all three load, like the CLI. CLAUDE.md project instructions load only when `project` is included. | SettingSource; Default behavior; Why use settingSources | DIFFERENT | harness/config.py:3-4,336-346 (one YAML file + env), harness/memory.py (memory injected per user) | NO | Harness has one config layer; workspace files cannot change settings. |
| SDK-30-123 | Precedence high->low: local > project > user; programmatic options (agents, allowedTools, settings) override all filesystem settings; managed policy beats programmatic options. | Settings precedence | SAME (equivalent) | harness/config.py:336-346 (env > yaml > defaults), :343-344 (offline_mode forces sandbox.network off whatever the yaml says) | NO | - |
| SDK-30-124 | PermissionMode values: `default`; `acceptEdits` (auto-accept file edits); `bypassPermissions` (skip checks, explicit ask rules still prompt); `plan` (explore without editing); `dontAsk` (no prompts, deny what is not pre-approved); `auto` (a model classifier reviews shell commands, network requests etc.). | PermissionMode | PARTIAL | harness/approvals.py:3-7 (interactive = default, auto_allow ~ bypassPermissions with always_ask kept, deny_all = dontAsk); harness/approvals.py:66-88 (file writes inside /work never ask = acceptEdits behaviour) | CHECK | No `plan` (read-only) mode and no `auto` classifier. Plan mode for the chat UI = offer only read-only tools (Tool.read_only, base.py:33) until the user approves a plan. |
| SDK-30-125 | `canUseTool` replaces the interactive prompt and runs only when evaluation resolves to a prompt; calls approved by allowedTools, an allow rule or the mode (acceptEdits, bypassPermissions) never reach it; to gate EVERY call use a PreToolUse hook. | CanUseTool | SAME | harness/orchestrator.py:575-592 (PreToolUse hook runs before every call, approval only for flagged calls) | NO | - |
| SDK-30-126 | canUseTool options: `signal`; `suggestions` (PermissionUpdate[]; Bash prompts include a `localSettings` rule so returning it persists across sessions); `blockedPath`; `mcpServer`; `decisionReason` (why it was triggered); `toolUseID`; `agentID` (subagent); `requestId`. | CanUseTool | PARTIAL | harness/approvals.py:90-102 (approval_request carries action text = reason, details = args JSON <=500 chars), harness/orchestrator.py:584 | NO | No "always allow" suggestion; no agent id on a subagent's request (sub session id differs, events go to the sub session). |
| SDK-30-127 | `defaultToNo: true`: a stray keystroke must not approve: open on decline, no pre-selected approve, no one-key approve; `suppressAlwaysAllowRule: true`: offer no persistent always-allow (v0.3.268+). | CanUseTool | PARTIAL | harness/approvals.py:51-55 (only True or an explicit yes approves; anything else is a denial) | NO | UI default focus not checked (UI lives in the arcnave repo). |
| SDK-30-128 | Return null from canUseTool only if the app already sent the control_response itself (echoing requestId); otherwise the call stays blocked forever, because permission prompts never time out (v2.1.199+). | CanUseTool | DIFFERENT | harness/approvals.py:59,104-106 (timeout_s 600 -> denied) | NO | Harness denies after 600 s so a headless or abandoned run cannot hang; safer for benchmarks. |
| SDK-30-129 | PermissionResult allow: optional `updatedInput` (rewrite the tool input), `updatedPermissions`, `toolUseID`; deny: `message` (to the model), optional `interrupt` (stop the run). More than 4096 items in updatedPermissions (each update and each rule/directory counts) -> invalid, call denied with "updatedPermissions may hold at most 4096 updates, rules and directories in all." | PermissionResult | PARTIAL | harness/orchestrator.py:588-592 (deny -> fixed message "[denied by user] do not perform this action; choose an alternative or finish"), :790-806 (3 in a row / 20 total denials -> hand back note) | NO | No input rewrite on approve; no deny-with-interrupt (stop button instead). |
| SDK-30-130 | ToolConfig.`askUserQuestion.previewFormat` `'markdown'`/`'html'` opts into a `preview` field on AskUserQuestion options; unset = no previews. | ToolConfig | MISSING | harness/tools/user.py:72-90 (options are labels + descriptions, no preview) | NO | UI feature; low value. |
| SDK-30-131 | McpServerConfig variants: stdio (command, args, env), sse (url, headers), http (url, headers), sdk (name, timeout, tools policy, instance), claudeai-proxy (url, id). | McpServerConfig; McpStdioServerConfig; McpSSEServerConfig; McpHttpServerConfig; McpSdkServerConfigWithInstance; McpClaudeAIProxyServerConfig | N/A | - | NO | type signatures only; no MCP. |
| SDK-30-132 | Per-tool policy on an in-process server (v0.3.301+/v2.1.301+; older CLIs ignore it, so nothing is enforced): `always_ask` = every call needs approval even if allowedTools/an allow rule covers it (denied in dontAsk; may be approved earlier in auto/plan/bypass); `always_deny` = denied in every mode including bypassPermissions (a plugin mod can still approve); `always_allow` and `org_max_permission` are ignored in-process. Change at runtime via setMcpServers `tools`: entries replace, `[]` clears, no key keeps; include the other servers or they disconnect. | McpSdkServerConfigWithInstance; McpServerToolPolicy; permission_policy values | PARTIAL | harness/config.py:240 (always_ask categories delete_upload/send, asked even in auto_allow), harness/approvals.py:33-48,90-95 | NO | Harness has always_ask for command classes; no always_deny class (deny_all is global). |
| SDK-30-133 | Without canUseTool/permissionPromptToolName, or with permissionPrompts 'none', an unsettled `always_ask` call is denied unless a PermissionRequest hook allows it. | permission_policy values | SAME | harness/approvals.py:96-98 (deny_all denies), config.yaml:32 (headless benchmarks: always_ask [] since nobody answers) | NO | - |
| SDK-30-134 | Modes that can approve an always_ask call before the callback: `auto` (classifier; set destructiveHint: true to force the callback), `plan` (read-only-hinted always_ask tools go to the classifier while auto is available; add destructiveHint or set `useAutoModeDuringPlan: false`), `bypassPermissions` (only when `CLAUDE_CODE_REMOTE` is true, i.e. cloud sessions; elsewhere the callback runs). Set destructiveHint explicitly: unset is read as false for always_ask. | Permission modes that can approve an always_ask call | SAME (stricter) | harness/approvals.py:93 (always_ask skips auto_allow in every case) | NO | No classifier can approve an always_ask action. |
| SDK-30-135 | SdkPluginConfig: `type: 'local'` only; relative `path` resolves against cwd at start, absolute required with addPlugins; `skipMcpDiscovery` loads skills/hooks/agents/commands but not the plugin's MCP servers. | SdkPluginConfig | N/A | - | NO | No plugins. |
| SDK-30-136 | SDKMessage is one union of ~39 message kinds (assistant, user, replay, result, system/init, partial stream, compact boundary, status, hook started/progress/response, tool progress, task started/progress/updated/notification, background-tasks changed, thinking tokens, session state, files persisted, tool-use summary, rate limit, permission denied, prompt suggestion, API retry, model refusal fallback/no-fallback, conversation reset, ...); consumers switch on `type` + `subtype`. | SDKMessage | PARTIAL | harness/events.py (bus), harness/orchestrator.py:152,296,618,659-660,709,762,873 (session_start, tool_start, tool_end, final, receipt, content, reasoning, llm, hook, compaction, approval_*) | NO | Harness has its own smaller event set; enough for the UI contract (docs/16). |
| SDK-30-137 | `model_refusal_fallback`: the model ended the stream with a refusal and the turn was retried on a fallback model (original_model, fallback_model); `model_refusal_no_fallback` when no retry runs; `control_request_progress` (started / api_retry) for long control requests. | SDKMessage | MISSING | harness/orchestrator.py:519-534 (an empty or refusal reply is just the final answer) | NO | One local model, no fallback. |
| SDK-30-138 | Assistant message error codes: authentication_failed, oauth_org_not_allowed, account_on_hold, billing_error, rate_limit (429 quota), overloaded (529 capacity), invalid_request, model_not_found, server_error, max_output_tokens, cloud_credential_error, unknown. | SDKAssistantMessage | PARTIAL | harness/orchestrator.py:74-77 (context overflow 400 recognised), :502-515 (finish_reason length -> truncation guard), :241-248 (other errors end the run with "Run stopped by an error") | NO | Errors are text, not typed codes. |
| SDK-30-139 | `aborted: true` marks an assistant message cut by an interrupt/abort: no stop_reason, content may end mid-word. | SDKAssistantMessage | MISSING | harness/orchestrator.py:238-240 (CancelledError: state saved, the partial streamed text is not kept as a marked message) | ADOPT | After Stop, the model's next turn does not know its last reply was cut; Claude Code keeps an "interrupted" marker. Small fix: add the partial text + "[interrupted by the user]". |
| SDK-30-140 | `agent_id` names the producing subagent (= task_id of its task events, unchanged on resume; nested subagent names itself); match subagent messages to task events on agent_id, not parent_tool_use_id (a resume call has a new tool_use_id). | SDKAssistantMessage | SAME (equivalent) | harness/subagents.py:56-60,96-101 (sub session id is stable and is the resume handle) | NO | - |
| SDK-30-141 | `timestamp` (ISO 8601 from the producing machine's clock) is for display only; never order messages by it; several assistant messages may share one message.id. | SDKAssistantMessage | SAME (equivalent) | harness/trajectory.py:23-28 (append-only JSONL order) | NO | Order = file order. |
| SDK-30-142 | `/context` and `/usage` sent as prompts return a markdown report plus structured `context_usage` / `usage_report` (usage_report only for claude.ai credentials with a known plan or `user:profile` scope, not usage-based billing). | SDKAssistantMessage | N/A | - | NO | Slash commands / claude.ai plans. |
| SDK-30-143 | User message `pasted_content` (one entry per paste, appended after typed text, maybe wrapped in `<pasted_content>`; non-text blocks ignored; >1000 entries+blocks -> field ignored) and `inline_pastes` (marks pasted spans of the last text block; first 100 non-blank used) let Claude tell pasted material from the user's own words. | SDKUserMessage | PARTIAL | harness/api.py:119-127 (attachment summaries prefixed "[Attached]" and put before the question) | NO | Uploaded files are marked; pasted text inside the message is not. |
| SDK-30-144 | User message `shouldQuery: false`: append to the transcript without a model turn; merged into the next turn-starting message (inject out-of-band context without a model call). | SDKUserMessage | MISSING | harness/orchestrator.py:226-227 (every user message starts a run) | NO | Not needed by the UI today. |
| SDK-30-145 | User message `client_composed: true`: deliver as written: no `@path` / `@server:resource` expansion, text starting with `/` is not run as a command. | SDKUserMessage | SAME (equivalent) | harness/api.py:111-127 (no @-mention or slash-command expansion exists) | NO | - |
| SDK-30-146 | User message `priority` during a running turn: `'next'` (default) = read in the same turn as soon as the running tool calls finish (if the turn ends first, it starts the next turn); `'later'` = held until the turn ends, then a new turn; `'now'` + `origin: {kind:'human'}` = movable work (shell, subagents, MCP calls, v2.1.287+ WebFetch/WebSearch) goes to the background and Claude reads the message in this turn, else interrupt; `'now'` without that origin = interrupt, read next. | SDKUserMessage | MISSING | harness/api.py:131-132 (a new message starts a new run task), :303-305 (rewind refused while a run is in progress) | CHECK | Mid-turn steering ("next" queue between tool calls) is how Claude Code handles a user who types during a run; the harness can only stop and resend. Code change of unclear size. |
| SDK-30-147 | A subagent's user messages (its tool_results) carry `agent_id`; `tool_use_result` holds the tool's structured output (not the model text); Agent tool -> AgentOutput (`completed` content = report, or a note when the report went through SubagentHandback; in auto mode v2.1.271+ every non-fork subagent reports that way). | SDKUserMessage | PARTIAL | harness/subagents.py:83-91 (text result only), harness/orchestrator.py:619 (trajectory keeps args/result text) | NO | No structured tool output beside the text. |
| SDK-30-148 | A WebFetch/WebSearch call moved to the background by a `'now'` message gets `tool_use_result: {detachedToolCall: true}`; no second tool_result follows; Claude gets the result when it finishes (v2.1.287+). | SDKUserMessage | N/A | - | NO | Depends on SDK-30-146. |
| SDK-30-149 | MCP results: `resourceLinks` (<=50 links, stops at 64 KiB JSON; omitted with no links and for subagents); `structuredContent` beside `content`; structuredContent over 1,048,576 chars is dropped with `structuredContentOmitted: true` (in-process servers exempt; MCP Apps `ui://` tools limit 8,388,608 chars, v2.1.295+). | SDKUserMessage | N/A | - | NO | No MCP. |
| SDK-30-150 | Replayed user message (`isReplay: true`, uuid required): turns injected from outside (origin `peer` or `channel`) reach the stream as replays whether the session was active or idle (v2.1.207+). | SDKUserMessageReplay | N/A | - | NO | No peer/channel injection. |
| SDK-30-151 | Result subtypes: `success` (has `result` text, `structured_output`, `stop_reason`, ttft fields) and error subtypes `error_max_turns`, `error_during_execution`, `error_max_budget_usd`, `error_max_structured_output_retries` (have `errors[]`, no `result`); both carry duration_ms, duration_api_ms, is_error, num_turns, total_cost_usd, usage, modelUsage, permission_denials. | SDKResultMessage | PARTIAL | harness/orchestrator.py:80-93 (RunResult: final, steps, tool_calls, receipt, stopped_by, files, interventions, tokens, wall_s), :532-533 (budget/loop stop -> stopped_by), :241-248 (error) | CHECK | No `is_error` flag, no permission_denials list, no api-time split. Harness DIFFERS on limits: at a step/budget limit it forces a final answer (orchestrator.py:463-466,554-560) instead of returning an error result without text; keep that (owner guards) but expose a typed status (success / max_steps / budget / loop_stop / error) to callers. |
| SDK-30-152 | `api_error_status` = HTTP status of the API error that ended the conversation (absent/null otherwise). | SDKResultMessage | MISSING | harness/orchestrator.py:243-246 (error text only) | NO | - |
| SDK-30-153 | `ttft_ms` (first complete assistant message), `ttft_stream_ms` (first message_start), `time_to_request_ms` (turn start to request sent, v2.1.162+), `first_content_frame_ms` (first content block, thinking counts), `request_sent_wall_ms` (epoch ms, for server joins), first_stream_post_* (claude.ai streaming only). | SDKResultMessage | PARTIAL | harness/orchestrator.py:756-763 (latency_s and ttft_s per LLM call in trajectory + bus) | NO | Per-call TTFT and latency are recorded. |
| SDK-30-154 | `local_command` names a command that finished without entering the agent loop (lowercase + underscores, e.g. `reload_plugins`; MCP commands `mcp`; user-defined `custom`; no arguments). | SDKResultMessage | N/A | - | NO | No slash commands. |
| SDK-30-155 | `usage` = main loop only (excludes subagents and auxiliary calls; per-turn in streaming input); `modelUsage` = per-model totals for every call through the pipeline incl. subagents, compaction and Workflow agents (excludes permission classifier and token counting); cumulative across turns in streaming input (read the latest result, do not sum); resumed sessions add restored totals; `total_cost_usd` is an estimate, not a bill. | SDKResultMessage | PARTIAL | harness/orchestrator.py:149,752-755 (main-loop usage), harness/subagents.py:62 (sub orchestrator keeps its own _usage; not added to the parent's receipt) | CHECK | Receipt undercounts: subagent and summariser tokens are not in the parent's totals or in its 600K budget. Check whether the owner's 600K/message should include subagent tokens. |
| SDK-30-156 | `queued_turn_count`, `result_index` (0-based delivery order across all results; a gap = a lost result), `startup_failure_reason`, `terminal_reason`, `fast_mode_*`, `origin`. | SDKResultMessage | N/A | - | NO | Queue/fast-mode/multi-result plumbing absent in harness. |
| SDK-30-157 | `terminal_reason` values: completed, max_turns, tool_deferred, aborted_streaming, aborted_tools, hook_stopped, stop_hook_prevented, background_requested, blocking_limit, rapid_refill_breaker, prompt_too_long, image_error, model_error, api_error, malformed_tool_use_exhausted, budget_exhausted, structured_output_retry_exhausted, tool_deferred_unavailable, turn_setup_failed. | SDKResultMessage | PARTIAL | harness/orchestrator.py:450-451,532-533 (stopped_by: final / budget / budget_stop / loop_stop / verify_cap), :244 (error), harness/hooks.py:157,229,263 | CHECK | Harness has no distinct reasons for aborted (stop button), prompt_too_long (overflow recovery exhausted), malformed tool use, or a Stop hook that hit its cap. A typed reason in the receipt helps benchmark triage. |
| SDK-30-158 | Fast mode reason codes: free, preference, extra_usage_disabled, network_error, unknown, not_first_party, disabled_by_env (`CLAUDE_CODE_DISABLE_FAST_MODE`), model_not_allowed, sdk_opt_in_required (`fastMode: true`), pending; cooldown after a fast-mode rate limit has no code. | SDKResultMessage | N/A | - | NO | Anthropic fast mode / billing. |
| SDK-30-159 | `origin: {kind:'task-notification'}` marks results of synthetic follow-up turns (finished background task), fired scheduled tasks and messages from other sessions; check kind before routing/suppressing, but declared scheduled runs carry it too; several background completions answered in one turn give empty `num_turns: 0` results except the last; absent before any user turn. | SDKResultMessage | N/A | harness/queue.py (scheduled jobs run as their own sessions, api.py:401-404) | NO | Scheduled jobs get their own session id, no injected turns. |
| SDK-30-160 | A PreToolUse hook returning `permissionDecision: "defer"` ends the turn with `stop_reason: "tool_deferred"` and `deferred_tool_use` {id, name, input}; surface it in your UI, then resume the same session_id. | SDKResultMessage | MISSING | harness/hooks.py:432-435 (only block/deny handled) | NO | Approval gate already pauses in-process; defer is for out-of-process approval. |
| SDK-30-161 | `user_message_uuid` echoes the uuid of the message the turn answers (only if you set one); merged messages -> the last one; synthetic messages answered until a regular message is picked up between tool calls; echoed on the result, the first reply (first non-ping stream event with partial messages) and every `thinking_tokens` frame; omitted on subagent frames and on results answering nothing (zeroed crash result). | user_message_uuid | N/A | - | NO | Needs the queued-message model (SDK-30-146). |
| SDK-30-162 | A UserPromptSubmit hook that blocks a turn-starting message, or stops it with `continue: false`, still yields a success result (`is_error: false`, `num_turns: 0`, `result` = block/stop message, no terminal_reason). | user_message_uuid | MISSING | harness/hooks.py:355-361 (no UserPromptSubmit event) | NO | See hook rows. |
| SDK-30-163 | `user_message_uuids`: all messages answered in the turn (<=64, always includes user_message_uuid); a message a UserPromptSubmit hook blocks at pickup during a running turn is dropped with no result (set a timeout when waiting); with `continue: false` (or a prompt hook `ok: false` without `continueOnBlock: true`) it is stopped instead and waits for its own turn. | user_message_uuids | N/A | - | NO | Queue model absent. |
| SDK-30-164 | `resume_reason` (e.g. `interrupted_turn`) marks the turn that continues one a restart interrupted under `CLAUDE_CODE_RESUME_INTERRUPTED_TURN`, on its result and its uuid-bearing reply frames. | resume_reason | MISSING | harness/orchestrator.py:238-240 (a cancelled run saves state; nothing resumes it automatically) | NO | Harness restart loses the in-flight turn; the user resends. |
| SDK-30-165 | `queued_turn_count`: messages sent with origin human still waiting; 0 does not count other messages or task notifications (a turn can still follow); absent on a crash/fatal-startup result, which may carry zeroed totals. | queued_turn_count | N/A | - | NO | Queue model absent. |
| SDK-30-166 | `startup_failure_reason` on an `error_during_execution` result written before exit on a known startup failure (zeroed totals; `errors` = stderr text); `CLAUDE_CODE_STARTUP_FAILURE_RESULTS=1` makes every reason produce a result; values include cwd_unavailable, temp_dir_unusable, shell_tool_missing (Windows: no Git Bash and no PowerShell), session_held_by_background, worktree_*, cli_version_too_old, bypass_root (bypass mode as root refused), proxy_invalid and org/managed-settings failures. | startup_failure_reason | PARTIAL | harness/api.py:107-108 (sandbox unavailable -> HTTP 503 "sandbox unavailable (fail-closed)"), harness/sandbox.py:280-285 | NO | Harness reports its one startup failure (sandbox) as a typed error. `bypass_root`: harness has no root check for auto_allow; sandbox drops privileges (sandbox.py:8 NO_NEW_PRIVS). |
| SDK-30-167 | The `system/init` message lists session_id, cwd, tools, mcp_servers (with status, source), model, permissionMode, slash_commands (terminal-bound ones also in `terminal_slash_commands`), output_style, skills, plugins + `plugin_errors` (positional tag `inline[0]` and `path` when the folder itself failed; unknown `type` = generic failure), claude_code_version, apiKeySource, betas; `effort` only on Remote Control init. | SDKSystemMessage | PARTIAL | harness/orchestrator.py:152-153 (session_start: effort, workdir, sandbox backend) | NO | Tool list/model/skills not announced at start; small add if the UI needs it. |
| SDK-30-168 | `capabilities` is an open set for feature detection (interrupt_receipt_v1, interrupt_cancel_queued_v1, sdk_mcp_manifests, sdk_mcp_tools_list_changed): ignore unknown values; check the capability, not the version string (v2.1.205+). | SDKSystemMessage | N/A | - | NO | Harness and UI ship together (docs/16 contract). |
| SDK-30-169 | Partial stream events (`stream_event`, only with includePartialMessages) are main-session only (`parent_tool_use_id` always null); for subagents use complete messages with agent_id or forwardSubagentText; `ttft_ms` only on message_start. | SDKPartialAssistantMessage | SAME | harness/subagents.py:66 (stream_content=False: sub content not streamed), harness/orchestrator.py:707-709 | NO | - |
| SDK-30-170 | Compaction emits a `compact_boundary` system message with `trigger` manual/auto and `pre_tokens`. | SDKCompactBoundaryMessage | SAME | harness/orchestrator.py:484-486 (compaction event + trajectory with tokens_before/after), harness/context.py:420-445 | NO | No manual trigger (/compact) - auto only. |
| SDK-30-171 | `informational` banners (info/notice/suggestion/warning; plaintext) carry notices and hook feedback such as a UserPromptSubmit block reason; a hook's `systemMessage` arrives as one, each line prefixed with the hook name (e.g. `PostToolUse:Bash says:`, v2.1.227+); `prevent_continuation` flag. | SDKInformationalMessage | PARTIAL | harness/orchestrator.py:871-873 (hook interventions emitted with note), harness/prompts.py HOOK_NOTE (event name in the note) | NO | Hook text goes to the model as a note; the UI sees the hook event. |
| SDK-30-172 | `worker_shutting_down` (reason e.g. host_exit) on graceful teardown so remote clients do not wait for a heartbeat timeout; ignore replayed ones on resume. | SDKWorkerShuttingDownMessage | MISSING | harness/orchestrator.py:875-876 (session_end on close only) | NO | Local UI; low value. |
| SDK-30-173 | `plugin_install` progress (started/installed/failed/completed) when `CLAUDE_CODE_SYNC_PLUGIN_INSTALL` is set. | SDKPluginInstallMessage | N/A | - | NO | No plugins. |
| SDK-30-174 | `permission_denied` stream event for denials decided without a prompt: with canUseTool -> the ones Claude Code decides itself; with neither callback nor prompt tool -> also every call that would have prompted (v2.1.223+); with an MCP prompt tool -> never emitted; with permissionPrompts 'none' -> all; never for denials on the PreToolUse hook path; best-effort: result.permission_denials is the authoritative record. | SDKPermissionDeniedMessage | PARTIAL | harness/approvals.py:96-97 (deny_all emits approval_auto approved=False), harness/orchestrator.py:588-591 (denied tool result + trajectory denied=True) | NO | Denials are events/trajectory rows; no authoritative list on the result (SDK-30-151). |
| SDK-30-175 | Denial event fields: tool_name, tool_use_id, agent_id (subagent), decision_reason_type (rule/mode/classifier/asyncAgent), decision_reason, message (rejection text sent to the model in the tool_result); SDKPermissionDenial = tool_name, tool_use_id, tool_input. | SDKPermissionDeniedMessage; SDKPermissionDenial | PARTIAL | harness/approvals.py:96-97 (action, details), harness/orchestrator.py:589 | NO | No decision-reason type. |
| SDK-30-176 | SDKContextUsage: total_tokens is an estimate not clamped to the window (can exceed it; percentage can pass 100); raw_max_tokens = window or the lower auto-compact window (e.g. the 200K boundary applied to some 1M models); `over_limit` {tokens_over, kind hard_limit or compaction_window}; per memory file, custom agent (built-ins not listed), skill; type evolves additively, ignore unknown fields. | SDKContextUsage | PARTIAL | harness/context.py:420-445 (tokens_before / tokens_after), harness/config.py:86,98-103 (hard limit 100K or auto-compact window) | NO | See SDK-30-104. |
| SDK-30-177 | Category `kind`: used (occupies the window), free (remaining), buffer (compaction reserve), deferred (tool schemas held out of the window, excluded from usage); classify by kind, not display name; rows may be 0. | SDKContextUsageCategory | PARTIAL | harness/config.py:103 (auto_compact_reserve_tokens 33000 = buffer) | NO | - |
| SDK-30-178 | `/usage` report (experimental): session totals (cost, API and wall duration, lines added/removed, per-model usage) and plan rate-limit rows rendered verbatim in server order (classify on `kind`), `extra_usage` in minor currency units; `monthly_limit` null is not "unlimited" on Team/Enterprise; cost is a local estimate. | SDKUsageReport | N/A | - | NO | claude.ai plan billing. |
| SDK-30-179 | `origin` kinds: human (set it explicitly when forwarding typed input: since v2.1.210 a message without origin is unattributed and human-only checks such as the `ultracode` keyword refuse it), channel (server), peer, task-notification, coordinator, auto-continuation, unclassified (an `isSynthetic` message that fits no kind is framed to the model as a non-user source, not human input; apps must not set it). | SDKMessageOrigin | PARTIAL | harness/api.py:111-127 (harness notes bracketed), harness/prompts.py:3-5 (model told bracketed notes are not the user), harness/api.py:396-404 (scheduled job task sent as a normal user message) | CHECK | Principle: never present machine-injected text as the human's words. Scheduled-job prompts are not framed as such (see SDK-30-181). |
| SDK-30-180 | Task-notification `subkind`: `scheduled-trigger` (a scheduled task's stored prompt fired; framed to the model as the session's assigned task with its own notice) or `peer-send-message` (server-verified message from another of your cloud sessions); unverified deliveries and PR activity get none; `fireReason` token (scheduled/manual/retry/catch_up/api); compare `runId`, not task_id, to tell runs of a resumed background task apart. | Task-notification subkinds | N/A | harness/queue.py:43-47 (job kind + payload) | NO | No injected notifications. |
| SDK-30-181 | Declare your own scheduled run: start with `CLAUDE_CODE_HOST_SCHEDULED_RUN=1` and send the run's message with origin {task-notification, scheduled-trigger, fireReason "scheduled"} and no isSynthetic, so the model treats it as a scheduled task, not live user input; ignored without the env var or under `CLAUDECODE`/`CLAUDE_CODE_CHILD_SESSION`; fireReason kept only if 1-32 lowercase letters/underscores. | Declare a scheduled run | MISSING | harness/api.py:396-404 (_h_agent_task runs payload task as a plain user message, interactive approvals) | ADOPT | Scheduled jobs: tell the model nobody is watching (no ask_user, approvals will not be answered) and use deny_all instead of waiting 600 s per approval. |
| SDK-30-182 | Peer origin trust model: `from` and `fromSession` are sender-asserted (navigation only, never identity); `verifiedPeerPid` (kernel-verified socket peer, absent = unverified; identifies a relay for relayed traffic; PIDs recycle: provenance, not auth); `name` normalised (control/format/surrogate/separator code points stripped, trimmed, capped at 64 code points); `body` byte-exact with what the model sees; `fromMode` bypass/prompting drives inbound controls. | Peer origin fields | N/A | - | NO | No agent-to-agent messaging. Principle "sender text is never identity" matches the injection_scan gate (config.py:235). |
| SDK-30-183 | Hook types section points to the Hooks guide for examples and patterns. | Hook Types | N/A | - | NO | Pointer only. |
| SDK-30-184 | Hook events (33): PreToolUse, PostToolUse, PostToolUseFailure, PostToolBatch, Notification, UserPromptSubmit, UserPromptExpansion, SessionStart, SessionEnd, Stop, StopFailure, SubagentStart, SubagentStop, PreCompact, PostCompact, PreModelSwitch, PostModelSwitch, PermissionRequest, PermissionDenied, Setup, TeammateIdle, TaskCreated, TaskCompleted, Elicitation, ElicitationResult, ConfigChange, DirectoryAdded, WorktreeCreate, WorktreeRemove, InstructionsLoaded, CwdChanged, FileChanged, MessageDisplay. | HookEvent; HookInput | PARTIAL | harness/hooks.py:355-361 (PreToolUse, PostToolUse, Stop, SubagentStop), harness/orchestrator.py:320-364 | CHECK | The useful missing ones for this harness: UserPromptSubmit, SessionStart, PreCompact/PostCompact, PostToolUseFailure, SubagentStart, PermissionRequest/PermissionDenied. Each is a small call site; add only on a concrete need (proven fixes only). |
| SDK-30-185 | HookCallback(input, toolUseID, {signal}) -> HookJSONOutput; HookCallbackMatcher {matcher?, hooks[], timeout? in seconds for all hooks of the matcher}. | HookCallback; HookCallbackMatcher | SAME (equivalent) | harness/hooks.py:356-358 ({"matcher": "<tool regex>", "hooks": [{"type":"command","command":..., "timeout": 60}]}), :374-381 (_matches), :417 (timeout default 60 s per command) | NO | Command hooks instead of in-process callbacks; timeout per command, not per matcher. |
| SDK-30-186 | Every hook input carries session_id, transcript_path, cwd, plus optional prompt_id (UUID of the prompt being processed; = OpenTelemetry prompt.id; absent before the first user input; v2.1.196+), permission_mode, effort {level}, agent_id, agent_type. | BaseHookInput | PARTIAL | harness/hooks.py:409-414 (session_id, transcript_path, cwd, hook_event_name, tool_name + fields) | NO | No permission_mode, effort, agent id/type, prompt id. Inside a subagent the session_id is the sub's id (subagents.py:60). |
| SDK-30-187 | PreToolUse input: tool_name, tool_input, tool_use_id, mcp_server (provenance; also on PostToolUse, PostToolUseFailure, PermissionRequest, PermissionDenied; v0.3.274+). | PreToolUseHookInput | PARTIAL | harness/orchestrator.py:325 (tool_input=tc.arguments) | NO | No tool_use_id in the payload. |
| SDK-30-188 | PostToolUse input adds tool_response and duration_ms. | PostToolUseHookInput | PARTIAL | harness/orchestrator.py:340 (tool_input, tool_response=obs) | NO | No duration_ms (known: dt at orchestrator.py:612). |
| SDK-30-189 | PostToolUseFailure input: error, is_interrupt, duration_ms - a separate event for failed tool calls. | PostToolUseFailureHookInput | MISSING | harness/orchestrator.py:642 (PostToolUse fires for failures too, no separate event) | NO | - |
| SDK-30-190 | PostToolBatch fires once after every tool call of a batch has resolved, before the next model request; tool_response there is the serialized tool_result the model sees (not the structured output). | PostToolBatchHookInput | MISSING | harness/orchestrator.py:643-644 (end of a step's calls) | NO | Natural site exists; no use case yet. |
| SDK-30-191 | PermissionDenied input: tool_name, tool_input, tool_use_id, reason. Notification input: message, title, notification_type. | PermissionDeniedHookInput; NotificationHookInput | MISSING | harness/orchestrator.py:588-592 (denial path), harness/approvals.py:102 (approval_request event) | NO | Bus events cover the UI. |
| SDK-30-192 | UserPromptSubmit input: prompt, session_title; UserPromptExpansion: expansion_type slash_command/mcp_prompt, command_name, command_args, command_source, prompt. | UserPromptSubmitHookInput; UserPromptExpansionHookInput | MISSING | harness/orchestrator.py:214-227 (run adds the task; only the built-in pushback hook sees it, :218) | NO | - |
| SDK-30-193 | SessionStart input: source startup/resume/clear/compact/fork, agent_type, model, session_title; SessionEnd: reason (ExitReason); Setup: trigger init/maintenance. | SessionStartHookInput; SessionEndHookInput; SetupHookInput | MISSING | harness/orchestrator.py:152-153 (session_start bus event), :875-876 (session_end) | NO | Events exist on the bus, no hook commands. |
| SDK-30-194 | Stop input: stop_hook_active (true when the agent is already continuing because of a Stop hook - use it to avoid infinite loops), last_assistant_message, background_tasks [{id, type, status, description, command, agent_type, server, tool, name}], session_crons [{id, schedule, recurring, prompt}]. | StopHookInput | PARTIAL | harness/orchestrator.py:350-364 (stop_hook_active, last_assistant_message; cap STOP_HOOK_MAX_BLOCKS = 8, :42) | NO | No running-jobs list in the payload (jobs exist: orchestrator.py:858-869). |
| SDK-30-195 | StopFailure input: error (SDKAssistantMessageError), error_details, last_assistant_message - fires when the turn ends on an API error. | StopFailureHookInput | MISSING | harness/orchestrator.py:241-248 | NO | - |
| SDK-30-196 | SubagentStart input: agent_id, agent_type; SubagentStop: stop_hook_active, agent_id, agent_transcript_path, agent_type, last_assistant_message, background_tasks, session_crons. | SubagentStartHookInput; SubagentStopHookInput | PARTIAL | harness/orchestrator.py:353 (SubagentStop when depth > 0), :356 | NO | No SubagentStart; SubagentStop payload lacks agent_type and agent_transcript_path (sub transcript = its own trajectory file). |
| SDK-30-197 | PreCompact input: trigger manual/auto, custom_instructions; PostCompact: trigger, compact_summary. | PreCompactHookInput; PostCompactHookInput | MISSING | harness/orchestrator.py:483-492 (compaction happens in ctx.enforce; summary re-attached via _compacted_note) | NO | - |
| SDK-30-198 | PreModelSwitch (before a requested switch; context_tokens, prompt_cache_warm, cache_ttl 5m/1h, estimated_cache_write_usd, pricing; source command/picker/sdk) and PostModelSwitch (adds source auto/resume) - lets a hook block a costly switch that would re-send the whole conversation. | PreModelSwitchHookInput; PostModelSwitchHookInput | N/A | - | NO | One model. |
| SDK-30-199 | PermissionRequest input: tool_name, tool_input, permission_suggestions, mcp_server (a hook can allow/deny instead of the prompt). | PermissionRequestHookInput | MISSING | harness/orchestrator.py:581-584 (approval goes straight to the gate) | NO | - |
| SDK-30-200 | TeammateIdle (teammate_name; `team_name` deprecated since v2.1.178), TaskCreated / TaskCompleted (task_id, task_subject, task_description, teammate_name). | TeammateIdleHookInput; TaskCreatedHookInput; TaskCompletedHookInput | N/A | harness/tools/todo.py:21 (todo list, no task events) | NO | Agent teams not in harness. |
| SDK-30-201 | Elicitation (mcp_server_name, message, mode form/url, url, elicitation_id, requested_schema) / ElicitationResult (action accept/decline/cancel, content). | ElicitationHookInput; ElicitationResultHookInput | N/A | - | NO | No MCP. |
| SDK-30-202 | ConfigChange (source user/project/local/policy settings or skills, file_path); InstructionsLoaded (file_path, memory_type User/Project/Local/Managed, load_reason session_start/nested_traversal/path_glob_match/include/compact, globs, trigger_file_path, parent_file_path). | ConfigChangeHookInput; InstructionsLoadedHookInput | N/A | harness/memory.py (memory injected at session start, api.py:102) | NO | No CLAUDE.md-style file instructions. |
| SDK-30-203 | DirectoryAdded (absolute directory; source slash_command for /add-dir or register_repo_root for the SDK request), WorktreeCreate (name), WorktreeRemove (worktree_path), CwdChanged (old_cwd, new_cwd), FileChanged (file_path, event change/add/unlink). | DirectoryAddedHookInput; WorktreeCreateHookInput; WorktreeRemoveHookInput; CwdChangedHookInput; FileChangedHookInput | N/A | harness/queue.py:51-54 (folder watches for scheduled jobs) | NO | One fixed /work. |
| SDK-30-204 | MessageDisplay input: turn_id, message_id, index, final, delta (streamed display text). | MessageDisplayHookInput | N/A | - | NO | UI-side. |
| SDK-30-205 | Async hook output `{async: true, asyncTimeout?}`: the hook runs in the background and does not block the loop. | HookJSONOutput; AsyncHookJSONOutput | MISSING | harness/hooks.py:404-443 (every command awaited in turn) | NO | - |
| SDK-30-206 | Sync hook output common fields: `continue` (false stops the agent), `stopReason`, `suppressOutput`, `decision` approve/block, `systemMessage` (shown to the user), `reason`, `terminalSequence` (only OSC 0,1,2,9,99,777 and BEL; anything else drops the whole value; SDK ignores it). | SyncHookJSONOutput | PARTIAL | harness/hooks.py:432-439 (decision block, reason, additionalContext only) | CHECK | `continue: false` (hard stop from a hook) and `systemMessage` are not read; a hook cannot end the run. |
| SDK-30-207 | PreToolUse hookSpecificOutput: `permissionDecision` allow/deny/ask/defer, `permissionDecisionReason`, `updatedInput` (rewrite the call), `additionalContext`. | SyncHookJSONOutput | PARTIAL | harness/hooks.py:432-439 (deny + reason + additionalContext) | CHECK | `allow` (skip the approval prompt), `ask` (force a prompt) and `updatedInput` are ignored. `ask` would let a hook route a call to the approval gate. |
| SDK-30-208 | UserPromptSubmit output: additionalContext, sessionTitle, suppressOriginalPrompt (with block, the block message omits the prompt); UserPromptExpansion/Setup/SubagentStart/PostToolUseFailure/PostToolBatch/Stop/SubagentStop/Notification: additionalContext. | SyncHookJSONOutput | PARTIAL | harness/orchestrator.py:327-328,347-348 (additionalContext -> note for PreToolUse/PostToolUse), :364 (Stop block reason -> note) | NO | Stop/SubagentStop additionalContext without a block is dropped (only `blocked` is used at orchestrator.py:358). |
| SDK-30-209 | SessionStart output: additionalContext, initialUserMessage, sessionTitle, watchPaths, `reloadSkills: true` (re-scan skill/command dirs after the hook so skills it installed are usable in the same session). | SyncHookJSONOutput | MISSING | - | NO | No SessionStart hook. |
| SDK-30-210 | PreModelSwitch output: allow/deny/ask (ask = refusal everywhere except interactive /model); PostModelSwitch additionalContext reaches the model with the next request on the new model. | SyncHookJSONOutput | N/A | - | NO | One model. |
| SDK-30-211 | PostToolUse output: additionalContext, `classifierContext` (note for the auto-mode classifier, <=2000 chars shared across hooks, sync only; never copy untrusted tool output into it), `updatedToolOutput` (replace what the model sees; works for all tools; `updatedMCPToolOutput` deprecated). | SyncHookJSONOutput | PARTIAL | harness/orchestrator.py:336-348 (additionalContext and block reason only) | NO | No output rewrite (e.g. redact PII in a tool result); harness has the PII gate instead (config.py:233). |
| SDK-30-212 | PermissionDenied output `retry` (let the model retry); PermissionRequest output `decision` {allow + updatedInput/updatedPermissions, or deny + message/interrupt}; Elicitation/ElicitationResult action+content; CwdChanged/FileChanged watchPaths; WorktreeCreate worktreePath; MessageDisplay displayContent (replace the shown delta). | SyncHookJSONOutput | N/A | - | NO | Events not in harness (see SDK-30-184). |
| SDK-30-213 | Built-in tool input types are exported from `@anthropic-ai/claude-agent-sdk/sdk-tools`; `StructuredOutput` has no fixed type: its schema is built from `outputFormat`. Union: Agent, Artifact, AskUserQuestion, Bash, CronCreate/Delete/List, EnterPlanMode, EnterWorktree, ExitPlanMode, ExitWorktree, Edit, Read, Write, Glob, Grep, ListMcpResources, Mcp, Monitor, NotebookEdit, Projects, PushNotification, ReadMcpResourceDir, ReadMcpResource, RefreshMcpTools, RemoteTrigger, ReportFindings, ScheduleWakeup, ShowOnboardingRolePicker, TaskCreate/Get/List/Stop/Update, TodoWrite, WebFetch, WebSearch, Workflow. | Tool Input Types; ToolInputSchemas | PARTIAL | harness/tools/*.py @tool: bash, read, write, edit, grep, glob, view_pages, check_page, load_skill, todo_write, ask_user, confirm_action, web_fetch; harness/subagents.py:129,145 (run_subagent, wide_research) | NO | Core coding/doc set present; web_search dropped (owner). |
| SDK-30-214 | Agent tool (alias `Task`; init lists it as `Task`): description, prompt, subagent_type, model (sonnet/opus/haiku/fable), effort, run_in_background, name, isolation worktree/remote; `mode` deprecated and ignored (v2.1.212+): the subagent runs in the parent's mode or its definition's permissionMode. | Agent (input) | PARTIAL | harness/subagents.py:139-144 (kind, task, output_file, effort light/standard, resume) | NO | No background run, no isolation; results come back via output_file + <=1500 chars. |
| SDK-30-215 | AskUserQuestion input: `questions[]` each with question, header, options [{label, description, preview?}], multiSelect (required); plus answers, annotations {preview, notes}, metadata.source. | AskUserQuestion (input) | SAME | harness/tools/user.py:19 (MAX_QUESTIONS 4), :72-90 (question, header, options 2-4 with descriptions, multi_select, questions list; implicit "Other") | NO | No preview field (SDK-30-130). |
| SDK-30-216 | Bash input: command, `timeout` ms - foreground capped at 600000 by default (higher values clamped); with run_in_background (v2.1.285+) it is the background time limit, default 1800000, cap 7200000 unless raised; description; run_in_background; dangerouslyDisableSandbox. | Bash (input) | PARTIAL | harness/tools/shell.py:28-37,149 (timeout_s default 120, max 600 = same cap), :128-145 (run_in_background, poll, kill), harness/orchestrator.py:407-412 (jobs killed when the task ends) | CHECK | No per-job time limit for background jobs (they live until the run ends); no `description` field; no sandbox escape (by design). |
| SDK-30-217 | Bash: the working directory persists between commands (even across later turns); shell state such as exported env vars does not. | Bash (input) | DIFFERENT | harness/tools/shell.py:7,40-41 (each call starts a new shell in /work; cd and export do not carry over) | CHECK | Claude keeps cwd; harness resets it every call and says so in the tool description. A model trained on Claude-style traces may `cd` once and expect it to stick (TB 2.1). Needs a test before changing. |
| SDK-30-218 | Monitor tool: exactly one of `command` (one event per stdout line) or `ws` (one event per WebSocket text frame, v2.1.195+); `timeout_ms` default 300000, accepts up to 3600000 but the effective deadline is at most 1800000 (30 min); at the deadline the watch ends with one notice; command follows Bash permission rules, ws prompts separately. | Monitor (input) | PARTIAL | harness/tools/shell.py:35-36 (poll waits up to wait_s, max 300) | NO | Polling instead of pushed events. |
| SDK-30-219 | TaskOutput was removed in v2.1.277; Claude reads a background task's output file with Read; a disallowedTools/deny entry naming TaskOutput is silently ignored. | TaskOutput | SAME | harness/tools/shell.py:142-145,155-158 (job output file under /spill, readable with read) | NO | - |
| SDK-30-220 | Edit input: file_path, old_string, new_string, replace_all (exact string replacement). | Edit (input) | SAME | harness/tools/fs.py:316-328 (path, old, new, replace_all default false; unique match required) | NO | - |
| SDK-30-221 | Read input: file_path, offset, limit, `pages` (PDF ranges like "1-5"), `allow_large` (read a text file past the usual size limits when the context window has room; v0.3.296+); reads text, images, PDFs, notebooks; PDF contents come inside the Read tool_result (summary text + document block, or one image/text block per page). | Read (input) | PARTIAL | harness/tools/fs.py:186-204 (path, offset, limit max 2000 lines, pages when scan_route=image, max 20), :227-231 (whole file over 256 KB refused), harness/orchestrator.py:383-392 (page images in a user message after the tool result) | NO | No allow_large; images attached in a separate user message (Claude did that before v0.3.242; vLLM tool messages cannot carry images). |
| SDK-30-222 | Write input: file_path, content; overwrites an existing file. | Write (input) | SAME | harness/tools/fs.py:285 | NO | - |
| SDK-30-223 | Glob input: pattern, optional path. | Glob (input) | PARTIAL | harness/tools/fs.py:496-499 (pattern only, relative to /work; newest first, max 100) | NO | No path argument (pattern may include the folder). |
| SDK-30-224 | Grep input: pattern, path, glob, type, output_mode content/files_with_matches/count, -i, -o (only matched parts; needs content mode), -n, -B, -A, -C, context, head_limit, offset, multiline; built on ripgrep. | Grep (input) | PARTIAL | harness/tools/fs.py:392-412 (pattern, path, glob, output_mode, -i, -A, -B, -C, head_limit default 100, offset) | NO | Missing type, -o, -n, multiline; Python regex, not ripgrep. |
| SDK-30-225 | TaskStop input: task_id (`shell_id` deprecated); since v2.1.198 also takes a teammate or named background agent by id or name. | TaskStop (input) | SAME (equivalent) | harness/tools/shell.py:35,134-135 (bash kill=<job id>) | NO | - |
| SDK-30-226 | NotebookEdit input: notebook_path, cell_id, new_source, cell_type code/markdown, edit_mode replace/insert/delete. | NotebookEdit (input) | MISSING | - | NO | No notebook use case; python in bash can edit .ipynb. |
| SDK-30-227 | WebFetch input: url, prompt (the page is processed by a model with this prompt), offset (characters to skip, to keep reading a long page; v0.3.290+). | WebFetch (input) | SAME | harness/tools/web.py:383-397 (url, prompt, offset), :412-437 (offset past end error; result says the offset to continue) | NO | - |
| SDK-30-228 | WebSearch input: query, allowed_domains, blocked_domains. | WebSearch (input) | DIFFERENT | harness/config.py:220-223 (search_enabled False, "No web_search") | OWNER | web_search dropped by the owner (web_fetch + Web toggle only). |
| SDK-30-229 | Workflow tool (v0.3.149+): runs a script that orchestrates many subagents in the background and returns one consolidated result; needs one of script / name / scriptPath (scriptPath wins; rejected without Read); script must begin with a literal `export const meta = { name, description }` and use agent()/parallel()/pipeline()/phase(); `args` as real JSON; `resumeFromRunId` reuses completed unchanged agent() calls (same session only); title/description ignored. | Workflow (input) | PARTIAL | harness/subagents.py:112-125 (wide_research: one question over a list with parallel research subagents, semaphore min(4, allowed)) | NO | Fixed fan-out pattern only, no scripted multi-stage orchestration. |
| SDK-30-230 | TodoWrite input: todos [{content, status pending/in_progress/completed, activeForm}]. | TodoWrite (input) | SAME | harness/tools/todo.py:13,21-46 (content <=200 chars, status enum, whole list each call, note when more than one item is in_progress) | NO | No activeForm (present-tense label for the spinner); UI-only. |
| SDK-30-231 | TodoWrite/TaskCreate/TaskGet/TaskUpdate/TaskList are on by default only on Claude Opus 4.7, Sonnet 4.6, Haiku 4.5 and earlier; on every other (or unknown) model they are off unless opted in; where available the four Task tools are provided, or TodoWrite when `CLAUDE_CODE_ENABLE_TASKS=0` (v2.1.268+). | TodoWrite (input) | DIFFERENT | harness/api.py:99 (AGENT_TOOLS includes todo_write for the chat UI), harness/tools/todo.py:21-25 (description: use it only for multi-step work, not for a simple question) | CHECK | Anthropic switched task tracking off by default for newer models; harness offers todo_write always. Worth an A/B on TB 2.1 (does Qwen waste steps on it?). |
| SDK-30-232 | TaskCreate (subject, description, activeForm, metadata; returns the new id), TaskUpdate (taskId; status pending/in_progress/completed/deleted - deleted removes it; subject, description, activeForm, addBlocks, addBlockedBy, owner, metadata), TaskGet (null if not found), TaskList (snapshot of all tasks). | TaskCreate; TaskUpdate; TaskGet; TaskList | DIFFERENT | harness/tools/todo.py:21-46 (one whole-list TodoWrite-style tool) | NO | Dependencies/owners are for agent teams; not needed. |
| SDK-30-233 | ExitPlanMode input: `allowedPrompts` deprecated and ignored (v2.1.205+); EnterPlanMode input {}: enter plan mode, where Claude researches and presents a plan before making changes. | ExitPlanMode (input); EnterPlanMode (input) | MISSING | harness/orchestrator.py:234-235,438-446 (plan_preview call; off in config.ui.yaml:40-45) | CHECK | See SDK-30-124. |
| SDK-30-234 | ListMcpResources (optional server) / ReadMcpResource (server, uri) / ReadMcpResourceDir (direct children only, not recursive; empty list + error when directory listing is off) / RefreshMcpTools (only with `CLAUDE_CODE_ENABLE_REFRESH_MCP_TOOLS=1` and at least one MCP server; v2.1.211+) / McpInput (open object, `mcp__<server>__<tool>`). | ListMcpResources; ReadMcpResource; ReadMcpResourceDir; RefreshMcpTools; McpInput | N/A | - | NO | No MCP. |
| SDK-30-235 | EnterWorktree (name or path, mutually exclusive; first entry must be a registered worktree of the repo or a nested repo; from inside a worktree session it must be under `.claude/worktrees/`) / ExitWorktree (keep leaves worktree + branch; remove deletes both; `discard_changes: true` required to remove one with uncommitted files or unmerged commits). | EnterWorktree; ExitWorktree | N/A | harness/workspace.py:22-93 (one git workspace per user, checkpoints instead of worktrees) | NO | - |
| SDK-30-236 | CronCreate: 5-field cron in local time; `recurring: false` fires once at the next match; session-scoped by default and restored on --resume/--continue if not expired; `durable: true` asks for persistence in `.claude/scheduled_tasks.json` (may silently stay session-only: read the output's `durable`). CronDelete by id; CronList shows durable + session jobs. | CronCreate; CronDelete; CronList | PARTIAL | harness/api.py:262-272 (GET/POST /tasks: run_at, every_s), harness/queue.py:43-47 | NO | Host API schedules jobs; the agent has no scheduling tool, and intervals, not cron. |
| SDK-30-237 | ScheduleWakeup (backs self-paced /loop): delaySeconds clamped to 60-3600; delaySeconds/reason/prompt/noop required unless `stop`; `noop: true` reports nothing changed; `stop: true` cancels and ends the loop (v2.1.202+). | ScheduleWakeup | MISSING | - | NO | - |
| SDK-30-238 | RemoteTrigger (backs /schedule): manages cloud scheduled tasks (list, get, create, update, run, create_webhook_trigger, list_runs, get_run_log); trigger_id required for get/update/run/list_runs; body for create/update/create_webhook_trigger; only with a claude.ai plan that has cloud scheduled tasks. | RemoteTrigger | N/A | - | NO | Cloud-only. |
| SDK-30-239 | PushNotification: message (keep under 200 chars: mobile OSes truncate), status "proactive"; delivered through Anthropic infrastructure (not on Bedrock/Vertex/Foundry). | PushNotification | N/A | - | NO | Anthropic push infra. |
| SDK-30-240 | REPL tool removed in v2.1.275 (was `CLAUDE_CODE_REPL=1`). | REPL | N/A | - | NO | Removed. |
| SDK-30-241 | ReportFindings: structured code-review findings, most severe first, at most 32 per call, empty array when none survived; each with file (repo-relative), line (1-indexed), one-sentence summary, failure_scenario, short_summary <=60 chars, kebab-case category, verdict CONFIRMED/PLAUSIBLE (only after a verify pass), outcome fixed/skipped/no_change_needed (only when re-reporting after fixes); `level` is not checked against the run level. | ReportFindings | PARTIAL | harness/subagents.py:27-31 (checker subagent: list each problem with file and line or page, or say none found) | NO | Text report, not structured; fine for the chat UI. |
| SDK-30-242 | Artifact tool (off by default in SDK sessions; needs the availability conditions API-key sessions do not meet): publish a local .html/.md (file_path required) or list (only limit 1-200, default 25, >50 needs v0.3.292; scope mine default/shared/all); icon on first publish only; title used when the HTML has no <title>; url updates in place; `force` discards a newer version only when the user explicitly asks, otherwise merge onto the returned newer content; capabilities ({} clears, omit keeps); contract (omit keeps, "latest" upgrades, a version pins). | Artifact | N/A | - | NO | claude.ai hosted pages. |
| SDK-30-243 | Projects tool: claude.ai Project docs: project_info, project_read, project_search (n default 5), project_write (exactly one of content or local_path; present_to_user marks the deliverable), project_delete. | Projects | N/A | harness/index.py (local document index), harness/api.py:10-12 (/ingest, /docs, /search) | NO | claude.ai-only; local index is the equivalent. |
| SDK-30-244 | ShowOnboardingRolePicker: Cowork onboarding chip row; blocks until the user responds. | ShowOnboardingRolePicker | N/A | - | NO | Cowork UI. |
| SDK-30-245 | Tool output types are exported from `sdk-tools` and represent the structured response of each built-in tool (union of ~38 outputs). | Tool Output Types; ToolOutputSchemas | DIFFERENT | harness/tools/base.py:68-90 (every tool returns one text string) | NO | Text-only results (OpenAI tool-message format); type signatures only otherwise. |
| SDK-30-246 | AgentOutput `completed`: agentId, agentType, content (text blocks with citations), resolvedModel (may differ from the requested model), modelsUsed (only when a mid-run swap happened), totalToolUseCount, totalDurationMs, totalTokens, usage, toolStats {readCount, searchCount, bashCount, editFileCount, linesAdded, linesRemoved, otherToolCount}, prompt, worktreePath/Branch when an isolated worktree was kept; `async_launched` (agentId, outputFile, canReadOutputFile) for background; `remote_launched` (taskId, sessionUrl, outputFile). | Agent (output) | PARTIAL | harness/subagents.py:83-91 ("[subagent <kind> finished in N steps] (output file written: ...)" + <=1500 chars; PARTIAL + resume handle when stopped) | NO | Step count and file are reported; tool counts/tokens not. |
| SDK-30-247 | Agent `usage` and `totalTokens` come from the subagent's FINAL API request, not the whole run; `output_tokens_details.thinking_tokens` is that request's thinking share; guard every optional level (`?.thinking_tokens ?? 0`). | Agent (output) | N/A | - | NO | Accounting detail of the API usage object. |
| SDK-30-248 | AskUserQuestion output: questions, answers (question -> answer), `response` when the user typed a freeform reply instead (Claude then gets "The user responded: ..." instead of per-question answers), annotations, afkTimeoutMs. | AskUserQuestion (output) | SAME (equivalent) | harness/tools/user.py:8-11,92-130 (any typed text accepted as the answer; implicit Other), harness/approvals.py:113-136 (unanswered -> None after 600 s) | NO | - |
| SDK-30-249 | Bash output: `stdout` carries stdout AND stderr merged into one interleaved stream; `stderr` carries only the tool's own notices (e.g. a working-directory reset); also interrupted, backgroundTaskId, rawOutputPath / persistedOutputPath + persistedOutputSize (large output saved to a file), returnCodeInterpretation (e.g. grep exit 1 = no match), noOutputExpected, isImage, staleReadFileStateHint, ghRateLimitHint, gitOperation (commit sha/kind/branch, push, merge/rebase, PR action). | Bash (output) | PARTIAL | harness/tools/shell.py:165-172 (stdout, then "[stderr]" block, then "[exit N in Ts]"), harness/tools/base.py:126-145 (over cap -> head + tail + /spill path), harness/hooks.py:71-96,290-299 (benign exit 1 for grep/rg/find/diff/test/git diff) | NO | Harness keeps streams apart (not interleaved); the order of mixed output is lost, but the model sees both. |
| SDK-30-250 | `timedOutAfterMs` set when a command hit its timeout and moved to the background (not started there); `backgroundCwdHint` when that command contained cd/pushd/popd/chdir: the session cwd did not change (v2.1.210+). | Bash (output) | SAME | harness/tools/shell.py:155-161 ("did not complete within its Ns timeout and was moved to the background"; "Shell cwd remains /work; directory changes made by the backgrounded command do not apply") | NO | - |
| SDK-30-251 | A background command owned by a foreground subagent ends when that subagent's run ends (`backgroundEndsWithFinalResponse: true`); commands from the main conversation or background subagents survive the turn. | Bash (output) | PARTIAL | harness/orchestrator.py:249-250,646 (_kill_jobs at the end of every run - main thread included), harness/subagents.py:62-77 (sub has its own run) | CHECK | Harness kills main-thread jobs at the end of each message too: a dev server started in one chat turn dies before the next. Claude keeps main-thread jobs across turns. |
| SDK-30-252 | Monitor output: taskId (stop it with TaskStop), timeoutMs, persistent. | Monitor (output) | N/A | - | NO | No Monitor tool (SDK-30-218). |
| SDK-30-253 | Edit output: filePath, oldString, newString, originalFile, structuredPatch (hunks), userModified, replaceAll, gitDiff {additions, deletions, patch}. | Edit (output) | PARTIAL | harness/tools/fs.py:369-372 ("edited <path> (N replacements)" + note when the file changed since the last read) | NO | No diff shown back to the model; the model already knows old/new. |
| SDK-30-254 | Read output kinds: text (content, numLines, startLine, totalLines, `truncatedByTokenCap` when a whole-file read was auto-paginated to a partial first page), image (base64, media type, original and display dimensions), notebook (cells), pdf (base64), parts (page images extracted to outputDir; firstPage labels them), `file_unchanged` (a re-read of an unchanged file returns a stub instead of the content; `source: "seeded"` when it matched CLAUDE.md/memory loaded at start). | Read (output) | PARTIAL | harness/tools/fs.py:270-276 (PARTIAL view footer with the offset to read on), :71-85 (mtime + hash stamp per read), harness/tools/docs.py:302-309 (page images) | CHECK | No `file_unchanged` dedup: re-reading an unchanged file costs its full tokens again. The read stamps already exist, so a stub ("unchanged since your last read at step N") is a small change; needs a test that Qwen does not lose content after compaction (only stub when the earlier read is still in context). |
| SDK-30-255 | Write output: type create/update, structuredPatch, originalFile (null for a new file; skipped diff when the old content is over ~10 MB; patch empty when nothing changed or the diff timed out), gitDiff, userModified. | Write (output) | PARTIAL | harness/tools/fs.py:285-315 (overwrite refused unless the whole file was read or written in this chat; U+FFFD refused) | NO | Harness adds a read-before-overwrite guard. |
| SDK-30-256 | Glob output: filenames sorted by modification time, numFiles, truncated, totalMatches (before truncation; a lower bound when countIsComplete is false), durationMs. | Glob (output) | SAME | harness/tools/fs.py:496-519 (newest first, max 100, "[100 of N shown; narrow the pattern]") | NO | - |
| SDK-30-257 | Grep output: mode, filenames, content, numLines, numMatches; in count mode numFiles/numMatches are totals over the FULL result, not the page; totalFiles (files_with_matches, before head_limit/offset) and totalLines (content mode, before pagination). | Grep (output) | SAME | harness/tools/fs.py:392-396 (count mode gives a total; result says when more exist and the offset to continue), :478-481 | NO | - |
| SDK-30-258 | TaskStop output: message, task_id, task_type, command. | TaskStop (output) | SAME (equivalent) | harness/tools/shell.py:134-135 (jobs.kill returns a message) | NO | - |
| SDK-30-259 | NotebookEdit output: new/old source, cell id/type, language, edit_mode, error, original and updated file. | NotebookEdit (output) | N/A | - | NO | No notebook tool. |
| SDK-30-260 | WebFetch output: bytes, HTTP code + codeText, result (model-processed answer), durationMs, url, artifactRead (internal record of an artifact read; `seeded: false` = full source did not reach Claude). | WebFetch (output) | SAME (equivalent) | harness/tools/web.py:357-370 (HTTP status checked; >=400 -> error with code), :397-437 (answer + unread-remainder note) | NO | - |
| SDK-30-261 | WebSearch output: query, results (title + url per hit, or text), durationSeconds, searchCount. | WebSearch (output) | DIFFERENT | harness/config.py:220-223 | OWNER | web_search dropped. |
| SDK-30-262 | Workflow output returns at once (status async_launched / remote_launched, taskId, taskType, workflowName, runId for resumeFromRunId, summary, transcriptDir, scriptPath to edit and rerun, sessionUrl, warning); the final result arrives later as a task completion; check `error` first: a script failing its syntax check reports async_launched with `error` and never runs. | Workflow (output) | N/A | - | NO | No Workflow tool (SDK-30-229). Principle "a launched status is not proof it ran" is worth keeping for background jobs: harness/tools/shell.py:140-145 checks `out.startswith("[error]")` before adding the output file. |
| SDK-30-263 | TodoWrite output: oldTodos and newTodos (content, status, activeForm). | TodoWrite (output) | PARTIAL | harness/tools/todo.py:33-46 (returns the rendered new list + counts) | NO | - |
| SDK-30-264 | TaskCreate -> task {id, subject}; TaskUpdate -> success, taskId, updatedFields, error, statusChange {from, to}; TaskGet -> task with blocks/blockedBy or null; TaskList -> tasks with owner and blockedBy. | TaskCreate/TaskUpdate/TaskGet/TaskList (output) | N/A | - | NO | type signatures only; see SDK-30-232. |
| SDK-30-265 | ExitPlanMode output: plan (or null), isAgent, filePath, hasTaskTool, planWasEdited (user edited the plan), awaitingLeaderApproval, requestId; EnterPlanMode output: message. | ExitPlanMode (output); EnterPlanMode (output) | MISSING | - | NO | See SDK-30-124. |
| SDK-30-266 | ListMcpResources / ReadMcpResource (text or `blobSavedTo` file) / ReadMcpResourceDir (subdirs have mimeType `inode/directory`) / RefreshMcpTools (per server refreshed / error = previous tool set kept / not_connected; toolCount, added, removed) / McpOutput (string or content blocks; may be undefined at runtime). | ListMcpResources; ReadMcpResource; ReadMcpResourceDir; RefreshMcpTools; McpOutput (output) | N/A | - | NO | No MCP. |
| SDK-30-267 | EnterWorktree output: worktreePath, worktreeBranch, message; ExitWorktree output: action, originalCwd, worktreePath, branch, tmuxSessionName, discardedFiles, discardedCommits, message. | EnterWorktree; ExitWorktree (output) | N/A | - | NO | type signatures only. |
| SDK-30-268 | CronCreate output: id, humanSchedule, recurring, durable (true = persisted, false = session-only), nextFireAt (epoch ms with jitter applied); CronDelete -> id; CronList -> jobs (durable from disk omit the field; session-only carry `durable: false`; nextFireAt never earlier than the call: a missed job shows the call time). | CronCreate; CronDelete; CronList (output) | N/A | harness/api.py:262-272 | NO | Host API only. |
| SDK-30-269 | ScheduleWakeup output: scheduledFor (epoch ms), clampedDelaySeconds, wasClamped, stopped, cancelledWakeups (0 = nothing pending; a recurring /loop cron is not cancelled by stop). | ScheduleWakeup (output) | N/A | - | NO | No self-paced loop. |
| SDK-30-270 | RemoteTrigger output: HTTP status, json body, summary. PushNotification output: message, pushSent, localSent, disabledReason config_off/user_present/no_transport, sentAt. | RemoteTrigger; PushNotification (output) | N/A | - | NO | Cloud/push. |
| SDK-30-271 | ReportFindings output echoes count, level and the findings for the result body. | ReportFindings (output) | N/A | - | NO | No structured findings tool. |
| SDK-30-272 | Artifact output: publish -> url, local path, title, version, `updated` (redeploy), warnings, stored contract/capabilities, liveSubscription; list -> rows {title, url, updatedAt, rel mine/shared on non-default scopes}, truncated, total (a lower bound when total_at_least). | Artifact (output) | N/A | - | NO | claude.ai artifacts. |
| SDK-30-273 | Projects output by method: project_read returns small docs inline and writes larger ones to a `local_file`; project_search returns RAG hits (`rag: true`) when the index is available, else a docs path list; project_info includes knowledge_size vs max_knowledge_size. | Projects (output) | PARTIAL | harness/api.py:10-12 (/search over the local index), harness/tools/base.py:126-145 (large tool output saved to a file, path returned) | NO | Same "big content goes to a file, not inline" pattern. |
| SDK-30-274 | ShowOnboardingRolePicker output: role, or dismissed: true; an empty object = approved without picking. | ShowOnboardingRolePicker (output) | N/A | - | NO | Cowork UI. |
| SDK-30-275 | PermissionUpdate ops: addRules / replaceRules / removeRules (rules + behavior), setMode, addDirectories / removeDirectories, each with a destination: userSettings, projectSettings, localSettings, session (current session only), cliArg; PermissionBehavior allow/deny/ask; PermissionRuleValue {toolName, ruleContent?}. | PermissionUpdate; PermissionBehavior; PermissionUpdateDestination; PermissionRuleValue | MISSING | harness/approvals.py:90-111 (each approval is one-off; no "allow for this session" rule) | CHECK | An "allow this command class for the rest of the chat" (destination `session`) answer would cut repeated prompts in the UI. UI + gate change. |
| SDK-30-276 | ApiKeySource reported values: ANTHROPIC_API_KEY, apiKeyHelper, "/login managed key", none (other auth); `user`/`project`/`org`/`temporary`/`oauth` kept only for compilation, never reported. | ApiKeySource | N/A | harness/config.py:29 (api_key "EMPTY" for local vLLM), :263 (api_token for the harness API) | NO | Anthropic auth. |
| SDK-30-277 | SdkBeta `context-1m-2025-08-07` is retired for Sonnet 4.5 and Sonnet 4 (requests over 200K then error); use a model that runs 1M by default (e.g. claude-sonnet-5-5, claude-opus-5-5) or the `[1m]` model-id suffix. | SdkBeta | N/A | harness/config.py:32,98-102 (window from the served max_model_len; UI serves 1,048,576 with YaRN, config.ui.yaml:31) | NO | Claude API model naming. |
| SDK-30-278 | SlashCommand {name, description, argumentHint, aliases, builtin}; `builtin` true only for Claude Code's own commands, absent for user/project/plugin/MCP commands and for a bundled command replaced by name. | SlashCommand | N/A | - | NO | No slash commands. |
| SDK-30-279 | ModelInfo {value, resolvedModel (alias -> id), displayName, description, supportsEffort, supportedEffortLevels, supportsAdaptiveThinking, supportsFastMode, supportsAutoMode}. | ModelInfo | PARTIAL | harness/api.py:4 (GET /v1/models lists `arcnave`), harness/config.py:120-125 (effort levels) | NO | type signatures only otherwise. |
| SDK-30-280 | AgentInfo {name e.g. "Explore", "general-purpose"; description = when to use it; model alias/id or 'inherit'; undefined -> subagent model order}. | AgentInfo | SAME (equivalent) | harness/subagents.py:129-139 (kinds and when to use each, in the tool description) | NO | - |
| SDK-30-281 | McpServerProvenance {name, source}: source `sdk` (only the host app can register one), `plugin` (name `plugin:<plugin>:<server>`), or a config scope (user, project (.mcp.json), local, dynamic (mcpServers option), managed, enterprise, claudeai, agent); open set: treat unknown as configured, never as sdk; base trust on `source`, never on name or the `mcp__<server>__` prefix; escape non-sdk names before display. | McpServerProvenance | N/A | - | NO | No MCP. Trust principle: decide by where a thing came from, never by a name it chose. |
| SDK-30-282 | McpServerStatus {name, status connected/failed/needs-auth/pending/disabled, serverInfo, error, config, scope, source, tools with annotations and `_meta`}; only `ui` and `ui/resourceUri` _meta keys are passed (when capability `mcp_tool_ui_meta_v1` is listed). `ui` passes unchanged only if resourceUri is absent or starts with `ui://`, visibility lists only "model"/"app", and the object is <= 4,096 chars of JSON; otherwise only a visibility array survives; `ui/resourceUri` kept only if it starts with `ui://` and is <= 4,096 chars. | McpServerStatus; When a tool's _meta.ui holds only visibility | N/A | - | NO | No MCP. |
| SDK-30-283 | McpServerStatusConfig = union of stdio/SSE/HTTP/SDK/claudeai-proxy configs; AccountInfo {email, organization, subscriptionType, tokenSource, apiKeySource}; ConfigScope local/user/project. | McpServerStatusConfig; AccountInfo; ConfigScope | N/A | - | NO | type signatures only, no rule. |
| SDK-30-284 | ModelUsage per model: inputTokens, outputTokens (already INCLUDES thinkingTokens - do not add them), thinkingTokens (absent until a turn runs on a version that records it), cacheRead/CreationInputTokens, webSearchRequests, costUSD (client estimate), contextWindow, maxOutputTokens, canonicalModel (pricing id), provider, costBasis list/managed/unknown. | ModelUsage | SAME (equivalent) | harness/hooks.py:336-343 (budget adds completion once, cached prompt at 0.1), harness/orchestrator.py:652-657 (receipt shows reasoning beside completion) | NO | Checked: no double count in the budget; the receipt reasoning figure is a subset of completion. |
| SDK-30-285 | Usage (BetaUsage): input/output tokens, cache creation/read, cache_creation 5m/1h, server_tool_use, service_tier, speed, inference_geo, iterations, output_tokens_details.thinking_tokens (observability, not billing; output_tokens is authoritative; counts raw reasoning incl. delimiters, can exceed the returned thinking text; on streamed messages it is a message_start placeholder - read it from the result; 0 when not reported; null on synthesized error messages), fallback_credit. NonNullableUsage = all non-null except fallback_credit. | NonNullableUsage; Usage | PARTIAL | harness/llm.py (reasoning_tokens parsed from vLLM usage), harness/orchestrator.py:754 | NO | - |
| SDK-30-286 | CallToolResult {content blocks text/image/audio/resource/resource_link, structuredContent, isError}. SDKMcpResourceLink {uri, name, title, description, mimeType, size, annotations}: blocks with non-string uri/name are dropped; wrongly typed optional fields are left out. | CallToolResult; SDKMcpResourceLink | PARTIAL | harness/tools/base.py:68-90 (text result; "[error] ..." prefix = error), harness/orchestrator.py:292-300 (tools attach images separately) | NO | No isError flag; errors are marked by text prefix. |
| SDK-30-287 | ThinkingConfig: `adaptive` (model decides when and how much; Opus 4.6+), `enabled` with budgetTokens (fixed budget), `disabled`; `display` summarized/omitted - on Opus 4.7+ the API default is omitted, so set summarized to get thinking text (some providers ignore it and return empty thinking blocks). Takes precedence over maxThinkingTokens. | ThinkingConfig | SAME (equivalent) | harness/llm.py:143-170 (fixed thinking_token_budget = `enabled` with budget; enable_thinking False = `disabled`), harness/orchestrator.py:748-751 (thinking off for one turn after a stall) | OWNER | Fixed budgets 6K/12K/24K (owner). Reasoning is streamed to the UI (api.py:148). |
| SDK-30-288 | SpawnedProcess / SpawnOptions {command, args, cwd, env, signal} for custom spawning (VMs, containers); `signal` fires only after the SDK closes stdin and waits ~2 s for a clean CLI shutdown; to react at the instant of abort, listen on your own abortController.signal. | SpawnedProcess; SpawnOptions | N/A | harness/sandbox.py:237-258 (popen inside the sandbox) | NO | Node process plumbing. Pattern "graceful close, then kill" is in harness/fixes.py BackgroundJobs.kill_all (not re-checked). |
| SDK-30-289 | setMcpServers() resolves after new stdio/HTTP/SSE servers connect or fail (tools usable next turn); servers not named are disconnected only if an earlier setMcpServers added them or they are in-process (others keep running); identical config keeps its connection; changed config reconnects and is listed in `added`; built-in servers named are dropped with an error; a same-named installation-scope server is shadowed by yours; a failed server appears in both added and errors; `Blocked by enterprise policy (allowedMcpServers/deniedMcpServers)` = not added; `Blocked by enterprise managed policy` = added with a failed row. | McpSetServersResult | N/A | - | NO | No MCP. |
| SDK-30-290 | RewindFilesResult {canRewind, error, filesChanged, insertions, deletions, skippedLinks}: the rewind refuses to restore or delete, for link safety, a symlink/hard link/non-regular file at a tracked path, a parent directory that no longer resolves where it did at checkpoint time, or an unreadable backup (v2.1.216+); a dry run never sets skippedLinks. | RewindFilesResult | PARTIAL | harness/workspace.py:86-91 (git restore of the checkpoint commit; returns ok, ref, git output), harness/api.py:288-330 | NO | No files-changed list. Restore is `git read-tree -u --reset` (workspace.py:46-50), which writes links as links, and the current state is committed first so a restore can be undone. |
| SDK-30-291 | SDKStatusMessage `status: "compacting"` (or null) with the current permissionMode: lets the UI show that compaction is running. | SDKStatusMessage | PARTIAL | harness/orchestrator.py:483-486 (compaction event after it finished) | ADOPT | No "compacting..." event before a slow summarisation call; UI shows nothing during it. Small add. |
| SDK-30-292 | `task_notification` when a background task (run_in_background Bash, Monitor watch, background subagent) completes/fails/stops: task_id, run_id, tool_use_id, status, output_file, summary, usage {total_tokens, tool_uses, duration_ms}; `reason: worker_restart` (claude.ai-connected sessions only) = status stopped, neither completed nor failed. A long MCP call moved to the background leaves a placeholder tool_result; the real result arrives here (match on tool_use_id). | SDKTaskNotificationMessage | MISSING | harness/tools/shell.py:35-36,136-138 (model must poll a job), harness/orchestrator.py:858-869 (running jobs listed only after compaction) | CHECK | The model is not told when a background job finishes; it has to poll. A "job N finished (exit X)" note at the next step would match Claude. Needs a test on TB 2.1 (servers/long builds). |
| SDK-30-293 | Every task notification sent to the model gets a prepended notice that NO human input has occurred, so the model does not treat it as a user instruction or approval (scheduled-trigger deliveries get an assigned-task framing instead); detect such turns by `origin.kind`, never by the notice text. | SDKTaskNotificationMessage | PARTIAL | harness/prompts.py:3-5 (harness notes arrive bracketed and SYSTEM says where they come from), harness/orchestrator.py:557 ("[Harness note] ...") | NO | Harness notes are labelled; keep the rule for any future job-finished note (SDK-30-292) and for scheduled jobs (SDK-30-181). |
| SDK-30-294 | `tool_use_summary` message: summary + preceding_tool_use_ids. | SDKToolUseSummaryMessage | MISSING | harness/api.py:137-140 (each tool start/end streamed as a reasoning line) | NO | UI-side summary. |
| SDK-30-295 | Hook lifecycle messages hook_started / hook_progress (stdout, stderr, output) / hook_response (output, exit_code, outcome success/error/cancelled), delivered live, including during SessionStart/Setup (live again since v2.1.204); with startup() they arrive once .query() is iterated. | SDKHookStartedMessage; SDKHookProgressMessage; SDKHookResponseMessage | PARTIAL | harness/orchestrator.py:366-368 (hook_command trajectory row: event, command, exit, stderr), harness/hooks.py:419-440 | NO | Recorded after each hook command finishes; no live progress. |
| SDK-30-296 | `tool_progress` heartbeat every 30 s with tool name and elapsed seconds while a main-conversation tool call runs (not inside subagents; foreground Agent calls since v2.1.257) to tell a long call from a stalled session. | SDKToolProgressMessage | MISSING | harness/orchestrator.py:296,618 (tool_start and tool_end events only) | ADOPT | A 10-minute bash or subagent shows no sign of life in the UI. A 30 s heartbeat event is a small add. |
| SDK-30-297 | Subagent retry indicator: `subagent_retry` {agent_id, attempt, max_retries, retry_delay_ms, error_status, error_category} while a subagent waits out an API backoff; track by parent_tool_use_id (tool_use_id is shared by parallel subagents of one turn); clear on a later non-heartbeat progress or the result; attempt can exceed max_retries; error_category (rate_limit, overloaded, authentication_failed, server_error, cloud_credential_error, unknown) is a token, unknown values = unknown. | SDKToolProgressMessage | MISSING | harness/llm.py:183-207 (retries are silent) | NO | Local vLLM retries are short. |
| SDK-30-298 | `auth_status` during authentication flows (isAuthenticating, output, error). | SDKAuthStatusMessage | N/A | - | NO | Anthropic auth. |
| SDK-30-299 | `task_started`: task_type local_bash (Bash, Monitor) / local_agent / remote_agent; `run_id` per run (resumed subagents get a new run_id; run ids of one task sort in start order as plain strings, so an older id = a late message; no run_id -> attribute by task_id); `ambient` = not the session's own work (exclude from activity indicators); `is_backgrounded` (resumed subagents always true; later moves reported via task_updated); `spawn_depth` (1 = spawned by main thread); `parent_task_id` (absent for main-thread tasks; treat unknown ids as no parent). | SDKTaskStartedMessage | PARTIAL | harness/orchestrator.py:296 (tool_start for run_subagent / bash), harness/subagents.py:53-60 (depth, stable sub id), harness/tools/shell.py:140-145 (job id) | NO | Sub runs emit their own session events on their own id; no parent link field. |
| SDK-30-300 | `task_progress` periodically for a running subagent/background task: description, subagent_type, usage {total_tokens, tool_uses, duration_ms}, last_tool_name, summary (model-written, only with agentProgressSummaries; for backgrounded MCP calls the server's progress). | SDKTaskProgressMessage | MISSING | harness/subagents.py:62-66 | CHECK | Ties to SDK-30-30: the UI cannot show subagent progress; even last_tool_name + tool count would help. |
| SDK-30-301 | `task_updated` patch (status pending/running/completed/failed/killed, description, end_time epoch ms, total_paused_ms, error, is_backgrounded) merged into a task map by task_id. | SDKTaskUpdatedMessage | MISSING | - | NO | - |
| SDK-30-302 | `background_tasks_changed` carries the FULL live set on every membership change (replace your cache, do not pair start/end events); a task's task_updated + task_notification arrive before the change that drops it; nothing at startup (reset to empty on process start); a repeated initialize is followed by a snapshot even when empty (v2.1.203+). | SDKBackgroundTasksChangedMessage | MISSING | harness/orchestrator.py:858-869 (_running_jobs_block exists but only used after compaction) | NO | - |
| SDK-30-303 | `thinking_tokens` frames while a thinking block streams: running estimate + delta, for progress display only; the final count is result usage.output_tokens_details.thinking_tokens (excludes subagents). | SDKThinkingTokensMessage | SAME (equivalent) | harness/orchestrator.py:694-696 (reasoning deltas emitted live), :754 (reasoning_tokens from usage) | NO | - |
| SDK-30-304 | `session_state_changed` (with `CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS=1`): running / idle / requires_action (blocked on a host request such as a permission prompt); may repeat (read as current state, not a transition); idle and result may arrive in either order; `CLAUDE_CODE_BG_TASKS_REPORT_RUNNING` decides whether idle waits for background work. | SDKSessionStateChangedMessage | PARTIAL | harness/approvals.py:102,127 (approval_request event = requires_action), harness/orchestrator.py:659-660 (final/receipt = idle) | NO | - |
| SDK-30-305 | `files_persisted` when file checkpoints are written (files with ids, failed with errors, processed_at). | SDKFilesPersistedEvent | PARTIAL | harness/api.py:109,155,161 (checkpoint before and commit after each message) | NO | No event; git commit is synchronous. |
| SDK-30-306 | `rate_limit_event` (allowed / allowed_warning / rejected, resetsAt, utilization; `credits_required` = claude.ai usage exhausted, with canUserPurchaseCredits and hasChargeableSavedPaymentMethod). | SDKRateLimitEvent | N/A | - | NO | Anthropic plans. |
| SDK-30-307 | `local_command_output` is never emitted; command output arrives as an assistant message. | SDKLocalCommandOutputMessage | N/A | - | NO | type signatures only, no rule. |
| SDK-30-308 | `commands_changed` carries the full new command list when commands change mid-session (e.g. skills discovered in a subdirectory, MCP prompts joining); replace the cached list; supportedCommands() follows it from v0.3.216. | SDKCommandsChangedMessage | N/A | - | NO | No slash commands; skills fixed at start (SDK-30-89). |
| SDK-30-309 | `prompt_suggestion` (predicted next user prompt) after a turn when promptSuggestions is on. | SDKPromptSuggestionMessage | MISSING | - | NO | See SDK-30-64. |
| SDK-30-310 | `conversation_reset` (only `/clear` and aliases in query()): mount an empty transcript under new_conversation_id and drop the cached title; reset on every such message whatever `trigger` says (clear, plan_mode_exit, fresh_session, onboarding); timestamp for display only. | SDKConversationResetMessage | N/A | harness/api.py:89 (a new chat = a new session id) | NO | No /clear; the UI starts a new session. |
| SDK-30-311 | `BUILTIN_TOOL_NAMES` (alphabetical built-in names, no MCP) and `LEGACY_TOOL_NAME_ALIASES` (e.g. Task -> Agent, KillShell/KillBash -> TaskStop; old names still accepted in rules, matchers, tools and disallowedTools) (alpha, v0.3.301+). A deny list built from BUILTIN_TOOL_NAMES misses tools it omits: use `disallowedTools: ["*"]` to deny all. Being listed does not mean the session has the tool (TodoWrite is listed but off by default): read the init `tools` array and map names through the aliases. | BUILTIN_TOOL_NAMES and LEGACY_TOOL_NAME_ALIASES | PARTIAL | harness/tools/base.py:68-70 (unknown tool -> "[error] unknown tool: X. Available: ..."), harness/orchestrator.py:99,499 (allowlist; [] = no tools) | NO | No legacy alias map (e.g. a model calling `Bash`/`Read` gets an error listing the real names). Qwen trained on Claude traces may emit Claude tool names; check trajectories before adding aliases. |
| SDK-30-312 | `AbortError` is the only typed error class; other failures (process exit, launch failure) reject the iteration with untyped errors keyed by message in Troubleshooting. | AbortError | SAME (equivalent) | harness/orchestrator.py:238-248 (CancelledError for stop; other errors re-raised after final + receipt + saved state) | NO | - |
| SDK-30-313 | SandboxSettings.`enabled` default false: sandbox for command execution is opt-in. | SandboxSettings | DIFFERENT (stricter) | harness/config.py:46 (backend bwrap by default), harness/sandbox.py:280-285 (make_sandbox) | NO | Harness always sandboxes bash. |
| SDK-30-314 | `failIfUnavailable` default true: stop at startup when enabled but the sandbox cannot start (query() yields an `error_during_execution` result with the reason in `errors`, then a single-message query throws); false = fall back to unsandboxed with a stderr warning. On Linux the sandbox needs bubblewrap and socat. | SandboxSettings | SAME | harness/config.py:47 (fail_closed True), harness/sandbox.py:74-113 (self-test: canary, network must be closed, /usr must be read-only), :280-285, harness/api.py:107-108 (HTTP 503 "sandbox unavailable (fail-closed)") | NO | Harness also self-tests the isolation, not just the start. |
| SDK-30-315 | `autoAllowBashIfSandboxed` default true: Bash commands are auto-approved when the sandbox is on. | SandboxSettings | SAME (with exceptions) | harness/approvals.py:66-88 (bash runs without a prompt except destructive/send/network classes), config.ui.yaml:58 | NO | Harness still asks for delete/send inside the sandbox (files in /work are the user's documents). |
| SDK-30-316 | `excludedCommands` default `[]` (e.g. `['docker *']`): those commands run outside the sandbox automatically, without the model asking. | SandboxSettings | MISSING | harness/sandbox.py:206-218 (every command goes through the sandbox) | NO | By design; no host-escape list. |
| SDK-30-317 | `allowUnsandboxedCommands` default true: the model may set `dangerouslyDisableSandbox` on a call, which then goes to the permission system (canUseTool); such commands get full system access; with bypassPermissions + this option the model can escape the sandbox silently (except actions no mode auto-approves). | SandboxSettings; Permissions Fallback for Unsandboxed Commands | DIFFERENT (stricter) | harness/tools/shell.py:28-37 (no sandbox-escape parameter), harness/config.py:46 ("unsafe (dev only)"), harness/sandbox.py:77-79 (unsafe refused unless ARCNAVE_ALLOW_UNSAFE_SANDBOX=1) | NO | The model can never leave the sandbox. |
| SDK-30-318 | `ignoreViolations` map (command substring or `*` -> violation-text substrings to ignore, e.g. `{"*": ["/etc/hosts"]}`); `enableWeakerNestedSandbox` default false (weaker nested sandbox for compatibility); `allowNestedUserNamespaces` default false (let sandboxed commands create user namespaces on Linux/WSL2; turns off a security boundary; v2.1.305+); `ripgrep` custom binary. | SandboxSettings | N/A | harness/sandbox.py:118 (bwrap --unshare-user: nested namespaces not offered) | NO | - |
| SDK-30-319 | Unix socket warning: allowing e.g. `/var/run/docker.sock` gives full host access through the Docker API; allow only sockets strictly needed. | SandboxSettings (warning) | SAME | harness/sandbox.py:117-135 (no host sockets bound; only the proxy's own socket folder, read-only) | NO | - |
| SDK-30-320 | SandboxNetworkConfig applies to sandboxed Bash only; it does not restrict WebFetch, which uses permission rules. `allowedDomains` default `[]`; `deniedDomains` default `[]` and wins over allowed. | SandboxNetworkConfig | PARTIAL | harness/netproxy.py:1-6,45 (default-deny allowlist proxy; host or subdomain match; ports 80/443), harness/config.py:58 (proxy_domains), harness/tools/web.py:383-397 (web_fetch outside the sandbox, only while Web is on) | NO | No deny list (allowlist only, so not needed unless "*" is used). UI config uses full network (config.ui.yaml:18, owner 2026-10-28). |
| SDK-30-321 | `strictAllowlist` default false: deny hosts outside the allowlist instead of prompting (sandboxed commands only; not WebFetch; honoured only from user/managed/CLI settings, never project settings; v2.1.219+). `allowManagedDomainsOnly` (managed settings only). | SandboxNetworkConfig | SAME (strict by default) | harness/netproxy.py:4-5 (everything else gets 403, no prompt) | NO | - |
| SDK-30-322 | `allowLocalBinding` default false (bind local ports, e.g. dev servers); `allowUnixSockets` `[]`; `allowAllUnixSockets` false (also AF_VSOCK on Linux); `httpProxyPort` / `socksProxyPort`. | SandboxNetworkConfig | DIFFERENT | harness/sandbox.py:121-124 (--unshare-net: a private loopback exists, so local servers work inside one sandbox call), harness/sandbox.py:185-191 (proxy on 127.0.0.1:3128 inside) | NO | Local binding is private to the namespace; check_page cannot reach a server started in bash (browser runs outside). |
| SDK-30-323 | The built-in proxy enforces `allowedDomains` on the requested hostname and does not terminate or inspect TLS, so domain fronting can bypass it; use a TLS-terminating proxy for stronger control. | SandboxNetworkConfig (note) | SAME (same limit) | harness/netproxy.py:78-92 (CONNECT host:port checked by name, TLS passed through) | NO | Same known limitation; documented here. |
| SDK-30-324 | SandboxFilesystemConfig: `allowWrite` `[]`, `denyWrite` `[]` (to block writes to a file inside the working directory list its absolute path), `denyRead` `[]`. | SandboxFilesystemConfig | PARTIAL | harness/sandbox.py:118-130 (only /work and /tmp writable; system dirs read-only binds), :107-108 (self-test: /usr write must fail), harness/config.py:241 (protected_scopes for /ingest) | NO | No deny-write inside /work (uploaded documents in /work/docs are writable by bash; approvals ask before deleting them, approvals.py:24-42). No denyRead (nothing secret is mounted: --clearenv, sandbox.py:116-118). |
| SDK-30-325 | `excludedCommands` take a call out of the sandbox with no model involvement, unlike `dangerouslyDisableSandbox`, which the model requests and the permission handler decides; validate such requests carefully. | Permissions Fallback for Unsandboxed Commands | N/A | - | NO | Neither path exists in harness (SDK-30-316/317). |
| SDK-30-326 | See also: SDK overview, Python SDK reference, CLI reference, Common workflows. | See also | N/A | - | NO | Links only. |

## 31 TypeScript SDK V2 session API (removed)
URL: https://code.claude.com/docs/en/agent-sdk/typescript-v2-preview.md | fetched: 2026-10-29 | raw: inv/raw/SDK/typescript-v2-preview.txt (396 lines) | method: curl-md

### Section ledger
| Section heading | rules |
|---|---|
| (preamble: title, removal warning, intro bullets) | 4 |
| Installation | 2 |
| Quick start | 0 (container heading) |
| One-shot prompt | 1 |
| Basic session | 3 |
| Multi-turn conversation | 2 |
| Session resume | 3 |
| Cleanup | 1 |
| API reference | 0 (container heading) |
| `unstable_v2_createSession()` | 0 (type signature only, no rule) |
| `unstable_v2_resumeSession()` | 0 (type signature only, no rule) |
| `unstable_v2_prompt()` | 1 |
| SDKSession interface | 1 |
| Feature availability | 2 |
| See also | 0 (links only) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-31-1 | The V2 session API is removed: TS Agent SDK 0.3.142 drops `unstable_v2_createSession`, `unstable_v2_resumeSession`, `unstable_v2_prompt`, `SDKSession`, `SDKSessionOptions`. | preamble | N/A | - | NO | TS package versioning; harness has no Claude SDK dependency. |
| SDK-31-2 | Migration path: use `query()` with session options; pass an `AsyncIterable<SDKUserMessage>` for multi-turn, or `options.resume` to continue a saved session. | preamble | SAME | api.py:96-106 (one Orchestrator per session_id, `load_state()` resumes), api.py:131,160 (`run` vs `follow_up`) | NO | Harness equivalent of "resume" is session_id + `<sid>.state.json`. |
| SDK-31-3 | V2 design: each turn is its own send()/stream() cycle instead of one async generator coordinating input and output. | preamble | SAME | api.py:129-158 (each POST /v1/chat/completions = one turn, streamed as SSE) | NO | Harness is per-request already. |
| SDK-31-4 | Surface is three things: create/resume a session, send a message, stream the response. | preamble | SAME | api.py:89 (session_id), api.py:131 (run/follow_up), api.py:133-151 (stream) | NO | |
| SDK-31-5 | Agent SDK 0.2.x is the last release with V2; version jumped 0.2.x -> 0.3.142; pin `@anthropic-ai/claude-agent-sdk@0.2` to keep V2. | Installation | N/A | - | NO | npm packaging. |
| SDK-31-6 | The SDK bundles a native Claude Code binary for the platform as an optional dependency; most installs need no separate Claude Code install. | Installation | N/A | - | NO | Packaging. |
| SDK-31-7 | One-shot result: check `result.subtype === "success"` before reading `result.result` (the result message carries a status subtype). | One-shot prompt | PARTIAL | orchestrator.py:87 (`RunResult.stopped_by`), api.py:153-157 and api.py:187 (client always gets `finish_reason: "stop"`; only a "(no final answer; see receipt)" text) | CHECK | The harness knows why a run ended (final/budget/loop_stop/error) but the OpenAI response never says so in a machine-readable field. See SDK-32 ResultMessage rows. |
| SDK-31-8 | `send()` dispatches the message and `stream()` returns the response; separating them lets the caller run logic between turns. | Basic session | SAME | api.py:129-158 | NO | |
| SDK-31-9 | Close a session with `await using` (TS 5.2+, automatic on block exit) or `session.close()` manually. | Basic session / Cleanup | PARTIAL | orchestrator.py:875-876 (`close()` only emits session_end); api.py:59,106 (chat sessions stay in `_sessions` for the life of the process; never closed or evicted); api.py:406 (only queue jobs call close) | CHECK | No session release in the chat path: memory grows with every chat. Low risk for one user, real for a shared server. |
| SDK-31-10 | Human-readable output = assistant messages filtered to `text` blocks and joined. | Basic session | SAME | api.py:135-136 (only `content` events become chat `content`; tool steps go to `reasoning_content`) | NO | |
| SDK-31-11 | Multi-turn: call `send()` again on the same session; the agent keeps previous turns in context. | Multi-turn conversation | SAME | orchestrator.py:255-258 (`follow_up` keeps context), api.py:131 | NO | |
| SDK-31-12 | V1 multi-turn needs an input generator yielding user messages (`type`, `session_id`, `message`, `parent_tool_use_id`) and coordinating when to yield. | Multi-turn conversation | N/A | - | NO | SDK input plumbing; harness takes one HTTP message per turn. |
| SDK-31-13 | Resume by session ID later, including across application restarts (long workflows). | Session resume | SAME | orchestrator.py:156-188 (`save_state`/`load_state` to trajectories/<sid>.state.json), api.py:104-105 (`session_resumed` event) | NO | Images saved as stubs (orchestrator.py:161). |
| SDK-31-14 | The session ID is available on every message received (`msg.session_id`). | Session resume | PARTIAL | api.py:89 (server generates an id when the client sends none), api.py:164 (non-stream reply returns `arcnave.session_id`), api.py:179-182 (stream chunks carry no session id) | CHECK | A streaming client that did not send `session_id` cannot learn the generated one, so its next message starts a new session. |
| SDK-31-15 | V1 resume = `query(prompt, options: {resume: sessionId})`. | Session resume | SAME | api.py:89,96-105 | NO | Same as SDK-31-13. |
| SDK-31-16 | `unstable_v2_prompt()` is a one-shot single-turn convenience returning the result message. | `unstable_v2_prompt()` | SAME | api.py:398-408 (`_h_agent_task`: one run, close, return final) | NO | |
| SDK-31-17 | A session exposes a read-only `sessionId`, `send(string or user message)`, `stream()`, `close()`. | SDKSession interface | PARTIAL | api.py:89,131,133,340-346 (id, send, stream, cancel exist; no close/evict) | NO | Covered by SDK-31-9 / SDK-31-14. |
| SDK-31-18 | V2 lacks session forking (`forkSession`); forking needs V1. | Feature availability | MISSING | grep "fork" in harness/: no session fork (only sandbox.py:232, unrelated); api.py:287-337 has rewind only | CHECK | Fork = branch a chat into a new session id from a saved state. Not asked for by the owner; rewind covers "try again". |
| SDK-31-19 | Some advanced streaming-input patterns also need V1. | Feature availability | N/A | - | NO | Unspecified in the source. |

## 32 Agent SDK reference - Python
URL: https://code.claude.com/docs/en/agent-sdk/python.md | fetched: 2026-10-29 | raw: inv/raw/SDK/python.txt (3759 lines) | method: curl-md

Note: lines starting with `# ` at raw lines 249, 444, 449, 956, 1044, 1069, 1090, 1091, 1390, 1393, 1396, 3500-3506, 3716 are Python comments inside code blocks, not headings, so they are not in the ledger.

### Section ledger
| Section heading | rules |
|---|---|
| (title: Agent SDK reference - Python) | 0 (title) |
| Installation | 1 |
| Choosing between `query()` and `ClaudeSDKClient` | 4 |
| Functions | 0 (note: code fragments are illustrative) |
| `query()` | 2 |
| `query()` > Parameters | 1 |
| `query()` > Returns; Example - With options | 0 (type signature / example only, no rule) |
| `tool()` | 1 |
| `tool()` > Parameters; Returns; Example | 0 (type signatures only, no rule) |
| `tool()` > Input schema options | 2 |
| `ToolAnnotations` | 6 |
| `create_sdk_mcp_server()` | 1 |
| `create_sdk_mcp_server()` > Parameters; Returns | 0 (type signatures only, no rule) |
| `create_sdk_mcp_server()` > Example | 1 |
| `list_sessions()` (+ Parameters, Example) | 1 |
| `list_sessions()` > Return type: `SDKSessionInfo` | 1 |
| `get_session_messages()` (+ Parameters, Return type: `SessionMessage`, Example) | 2 |
| `get_session_info()` (+ Parameters, Example) | 1 |
| `rename_session()` (+ Parameters, Example) | 1 |
| `tag_session()` (+ Parameters, Example) | 1 |
| `fork_session()` (+ Parameters, Example) | 3 |
| Classes | 0 (container heading) |
| `ClaudeSDKClient` | 1 |
| `ClaudeSDKClient` > Methods | 9 |
| `ClaudeSDKClient` > Context Manager Support | 2 |
| `ClaudeSDKClient` > Example - Continuing a conversation | 0 (example of SDK-32-4) |
| `ClaudeSDKClient` > Example - Streaming input with ClaudeSDKClient | 2 |
| `ClaudeSDKClient` > Example - Using interrupts | 2 |
| `ClaudeSDKClient` > Example - Advanced permission control | 2 |
| Types | 0 (dataclass vs TypedDict access: type plumbing, no rule) |
| `SdkMcpTool` | 0 (type signatures only, no rule) |
| `Transport` | 1 |
| `ClaudeAgentOptions` | 39 (one or more per field with a behaviour or default) |
| `ClaudeAgentOptions` > Handle slow or stalled API responses | 6 |
| `OutputFormat` | 1 |
| `SystemPromptPreset` | 3 |
| `SystemPromptCustom` | 1 |
| `SystemPromptFile` | 1 |
| `SettingSource` | 1 |
| `SettingSource` > Default behavior | 1 |
| `SettingSource` > Why use setting_sources | 2 |
| `SettingSource` > Settings precedence | 2 |
| `AgentDefinition` | 9 |
| `PermissionMode` | 1 |
| `EffortLevel` | 1 |
| `CanUseTool` | 2 |
| `ToolPermissionContext` | 2 |
| `PermissionResult` | 0 (type union only, no rule) |
| `PermissionResultAllow` | 2 |
| `PermissionResultDeny` | 1 |
| `PermissionUpdate` | 1 |
| `PermissionRuleValue`; `ToolsPreset` | 0 (type signatures only, no rule) |
| `ThinkingConfig` | 2 |
| `TaskBudget` | 1 |
| `SdkBeta` | 1 |
| `McpSdkServerConfig`; `McpServerConfig`; `McpStdioServerConfig`; `McpSSEServerConfig`; `McpHttpServerConfig`; `McpServerStatusConfig`; `McpStatusResponse` | 0 (type signatures only, no rule) |
| `McpServerStatus` | 1 |
| `ContextUsageResponse` | 2 |
| `SdkPluginConfig` | 1 |
| Message Types; `Message` | 0 (container / union type) |
| `UserMessage` | 2 |
| `AssistantMessage` | 1 |
| `AssistantMessageError` | 1 |
| `SystemMessage` | 1 |
| `ResultMessage` | 10 |
| `StreamEvent` | 1 |
| `RateLimitEvent`; `RateLimitInfo` | 1 |
| `ConversationResetMessage` | 1 |
| `TaskStartedMessage` | 1 |
| `TaskUsage` | 0 (type signature only, no rule) |
| `TaskProgressMessage` | 1 |
| `TaskNotificationMessage` | 2 |
| Content Block Types; `ContentBlock`; `TextBlock`; `ThinkingBlock`; `ToolUseBlock`; `ToolResultBlock` | 1 (grouped) |
| Error Types | 0 (intro; link to Troubleshooting) |
| `ClaudeSDKError` | 1 |
| `CLINotFoundError`; `CLIConnectionError`; `ProcessError`; `CLIJSONDecodeError` | 1 (grouped) |
| `ResultError` | 2 |
| Hook Types | 0 (intro; link to Hooks guide) |
| `HookEvent` | 1 |
| `HookCallback` | 1 |
| `HookContext` | 0 (reserved abort signal, no rule) |
| `HookMatcher` | 2 |
| `HookInput` | 0 (union type only, no rule) |
| `BaseHookInput` | 1 |
| `PreToolUseHookInput`; `PostToolUseHookInput` | 1 (grouped) |
| `PostToolUseFailureHookInput` | 1 |
| `UserPromptSubmitHookInput` | 1 |
| `StopHookInput` | 1 |
| `SubagentStopHookInput` | 1 |
| `PreCompactHookInput` | 1 |
| `NotificationHookInput` | 1 |
| `SubagentStartHookInput` | 1 |
| `PermissionRequestHookInput` | 1 |
| `HookJSONOutput` | 0 (union type only, no rule) |
| `HookJSONOutput` > `SyncHookJSONOutput` | 1 |
| `HookJSONOutput` > `HookSpecificOutput` | 3 |
| `HookJSONOutput` > `AsyncHookJSONOutput` | 1 |
| Hook Usage Example | 1 |
| Tool Input/Output Types | 1 |
| Agent | 5 |
| AskUserQuestion | 3 |
| Bash | 2 |
| Monitor | 1 |
| Edit | 1 |
| Read | 2 |
| Write | 1 |
| Glob | 1 |
| Grep | 1 |
| NotebookEdit | 1 |
| WebFetch | 1 |
| WebSearch | 1 |
| TodoWrite | 2 |
| TaskCreate; TaskUpdate; TaskGet; TaskList | 1 (grouped) |
| TaskOutput | 1 |
| TaskStop | 1 |
| ExitPlanMode | 1 |
| ListMcpResources; ReadMcpResource | 1 (grouped) |
| Build a continuous conversation interface | 1 |
| Error handling | 1 |
| Sandbox Configuration | 0 (container heading) |
| `SandboxSettings` | 5 |
| `SandboxSettings` > Example usage | 1 (Unix socket warning) |
| `SandboxNetworkConfig` | 4 |
| `SandboxIgnoreViolations` | 1 |
| Permissions Fallback for Unsandboxed Commands | 3 |
| See also | 0 (links only) |
| **Total** | **223** |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| SDK-32-1 | Install into a virtual environment; plain `pip install` into system Python fails on recent Debian/Ubuntu/Homebrew ("externally-managed-environment"). | Installation | SAME | install.sh:23 (`python3 -m venv .venv`), install.sh:14 (`--break-system-packages` only as a fallback for the sandbox's system python) | NO | |
| SDK-32-2 | `query()` creates a new session per call by default; `ClaudeSDKClient` reuses one session across exchanges with manual connection control. | Choosing between | SAME | api.py:96-106 (one Orchestrator per session_id, reused), api.py:398-408 (queue job = one-shot run) | NO | |
| SDK-32-3 | Interrupts are supported only by `ClaudeSDKClient`, not by `query()`; hooks, custom tools and streaming input work in both. | Choosing between | SAME | api.py:340-346 (POST /sessions/{id}/cancel cancels the run task), orchestrator.py:238-240 (state saved on cancel) | NO | Interrupt quality: SDK-32-44/45. |
| SDK-32-4 | Continuing a chat is automatic with the client; with `query()` it needs `continue_conversation` or `resume`. | Choosing between | SAME | api.py:131 (`follow_up` when the session already answered) | NO | |
| SDK-32-5 | Use the client for interactive apps such as chat UIs, or when the next action depends on the response. | Choosing between | SAME | api.py:81-165 (chat path keeps the Orchestrator) | NO | |
| SDK-32-6 | Each `query()` call starts with no memory of earlier calls unless `continue_conversation=True` or `resume` is set. | `query()` | SAME | api.py:89 (new id when none is sent), orchestrator.py:173-188 | NO | Cross-session user memory is separate: memory.py:21 (MAX_INJECT 2000), api.py:95,101. |
| SDK-32-7 | `query()` yields messages as they arrive (async iterator). | `query()` | SAME | api.py:129-158 (SSE chunks as events arrive) | NO | |
| SDK-32-8 | `options=None` means default `ClaudeAgentOptions()`; an optional custom `transport` replaces the CLI subprocess channel. | `query()` > Parameters | SAME | config.py:336-346 (defaults when no YAML), config.py:244-264 | NO | |
| SDK-32-9 | Custom tools are defined with `@tool(name, description, input_schema, annotations)`; the name is a unique identifier. | `tool()` | SAME | tools/base.py:162-166 (`@tool` registers name/description/parameters); tools/base.py:49-51 (a repeated name silently overwrites) | NO | |
| SDK-32-10 | Input schema may be a simple type map (recommended), full JSON Schema (for validation such as `minimum`/`required`), or a TypedDict whose NotRequired keys are left out of `required`. | Input schema options | PARTIAL | tools/base.py:26-42 (JSON Schema only); tools/base.py:70-88 (no schema validation: unknown args dropped, missing ones surface as a TypeError message) | NO | JSON Schema is the one format the OpenAI tool API takes. |
| SDK-32-11 | `Annotated[type, "description"]` sets a field description in the simple and TypedDict forms. | Input schema options | N/A | - | NO | Python typing sugar; harness writes descriptions in JSON Schema. |
| SDK-32-12 | `ToolAnnotations.readOnlyHint` default False; True = the tool does not modify its environment. | `ToolAnnotations` | SAME | tools/base.py:33 (`read_only: bool = False`); orchestrator.py:287-289,594-601 (read-only calls run together) | NO | |
| SDK-32-13 | `destructiveHint` default True (meaningful only when not read-only); `idempotentHint` default False. | `ToolAnnotations` | PARTIAL | tools/base.py:32 (`requires_approval`); approvals.py:66-88 (destructive judged per bash command text, not per tool) | NO | Per-command judgement is finer than a per-tool hint. |
| SDK-32-14 | `openWorldHint` default True: the tool touches external entities (web); False = closed domain (e.g. memory). | `ToolAnnotations` | PARTIAL | tools/web.py:396 (`available=_available`: web_fetch only while Web is on); api.py:111-117 | NO | Gated by the per-message Web toggle (owner decision), not a hint. |
| SDK-32-15 | Clients must not rely on annotation hints for security decisions. | `ToolAnnotations` | SAME | approvals.py:66-88 (approval decided by the gate; `read_only` only changes parallelism, orchestrator.py:594) | NO | |
| SDK-32-16 | `maxResultSizeChars` per tool: chars kept inline before the result is saved to a file, up to 500,000; results with images are not affected; sent in `_meta` as `anthropic/maxResultSizeChars`. | `ToolAnnotations` | PARTIAL | tools/base.py:125-156 (one global cap `tool_output_max_tokens` 8,000, config.py:93; read/view_pages use `read_tool_max_tokens`, tools/base.py:132-133; over the cap: spill to /spill with head + tail) | CHECK | Spill-to-file is SAME; per-tool override exists only for read/view_pages. |
| SDK-32-17 | Hint names work in camelCase or snake_case; snake_case and typed `maxResultSizeChars` need SDK 0.2.140+. | `ToolAnnotations` | N/A | - | NO | SDK versioning. |
| SDK-32-18 | `create_sdk_mcp_server(name, version="1.0.0", tools)` runs an in-process MCP server, passed via `mcp_servers`. | `create_sdk_mcp_server()` | MISSING | grep "mcp" in harness/*.py and harness/tools/*.py: no hits | CHECK | No MCP client or server; all tools are in-process Python (tools/base.py:159). Not requested by the owner. |
| SDK-32-19 | MCP tools are named `mcp__<server>__<tool>`; list them in `allowed_tools` to auto-approve. | `create_sdk_mcp_server()` > Example | MISSING | as SDK-32-18 | CHECK | |
| SDK-32-20 | `list_sessions(directory, limit, offset=0, include_worktrees=True)` lists past sessions, newest `last_modified` first; synchronous. | `list_sessions()` | SAME | api.py:275-284 (GET /sessions, first 100); trajectory.py:41-43 (sorted by mtime, newest first) | NO | No limit/offset paging (fixed 100). |
| SDK-32-21 | Session info: id, summary (custom title, else latest prompt, auto summary, or first prompt), last_modified, file_size, custom_title, first_prompt, git_branch, cwd, tag, created_at. | `list_sessions()` > Return type | PARTIAL | trajectory.py:54-84 (`task` = last task text, steps, tokens, files, final, wall_s; no title, tag, created_at, cwd) | NO | Titles/tags are UI features in the arcnave repo. |
| SDK-32-22 | `get_session_messages(session_id, directory, limit, offset)` returns user/assistant messages with uuid, session_id, parent_tool_use_id, parent_agent_id (nested subagent). | `get_session_messages()` | PARTIAL | api.py:349-354 (GET /sessions/{id}: all trajectory records, no paging) | NO | No per-message uuid; rewind uses a user-turn index (orchestrator.py:190-211). |
| SDK-32-23 | Subagent messages carry the id of the spawning Agent tool call; main-session messages have None. | `get_session_messages()` | PARTIAL | subagents.py:60,62-66 (separate trajectory per subagent, linked by id prefix `<sid>-sub<kind><n>`, not by tool_call id) | NO | |
| SDK-32-24 | `get_session_info(session_id)` reads one session's metadata without scanning the directory; None if not found. | `get_session_info()` | PARTIAL | api.py:349-354 (404 when missing; returns the full record list, no metadata-only call) | NO | |
| SDK-32-25 | `rename_session` appends a custom-title entry (latest wins); title must be non-empty; ValueError on bad UUID or empty title, FileNotFoundError when missing. | `rename_session()` | MISSING | api.py:438-458 (no rename route) | NO | Chat titles live in the UI (arcnave repo). |
| SDK-32-26 | `tag_session` sets or clears (None) a Unicode-sanitised tag; latest wins. | `tag_session()` | MISSING | api.py:438-458 | NO | UI concern. |
| SDK-32-27 | `fork_session(session_id, up_to_message_id, title)` copies a transcript into a new session id; the original is unchanged; default title adds "(fork)"; resume the new id to continue. | `fork_session()` | MISSING | api.py:438-458 (no fork route); orchestrator.py:190-211 (rewind cuts the same session instead) | CHECK | Same gap as SDK-31-18. |
| SDK-32-28 | A fork does not include the original's file checkpoints, so it cannot be rewound to a pre-fork checkpoint. | `fork_session()` | N/A | - | NO | No fork. |
| SDK-32-29 | `fork_session` raises ValueError for a bad UUID, an empty session or an unmatched message id; FileNotFoundError when missing. | `fork_session()` | N/A | - | NO | No fork. |
| SDK-32-30 | `ClaudeSDKClient` keeps one conversation session across exchanges (the Python counterpart of how TS `query()` works inside). | `ClaudeSDKClient` | SAME | api.py:59,96-106 | NO | |
| SDK-32-31 | `receive_messages()` yields everything; `receive_response()` yields up to and including the ResultMessage. | Methods | PARTIAL | api.py:133-151 (chat stream ends at the `receipt` event); api.py:192-199 (/events SSE = every event) | NO | The receipt is text, not a typed result (SDK-32-138). |
| SDK-32-32 | `interrupt()` sends a stop signal; works only in streaming mode. | Methods | SAME | api.py:340-346 | NO | |
| SDK-32-33 | `set_permission_mode(mode)` changes the permission mode for the current session. | Methods | MISSING | approvals.py:58-62 (mode fixed at process start from ARCNAVE_AUTO_APPROVE) | NO | One process-wide mode; not asked for. |
| SDK-32-34 | `set_model(model)` switches the model mid-session; None resets to the default; a session in `auto` mode drops to `default` if the new model lacks auto support. | Methods | N/A | - | NO | One served model (config.py:28). |
| SDK-32-35 | `rewind_files(user_message_id)` restores files to their state at a user message; requires `enable_file_checkpointing=True`. | Methods | SAME | api.py:287-337 (POST /sessions/{id}/rewind); api.py:109 (git checkpoint before every user message) | NO | Always on, no opt-in flag. |
| SDK-32-36 | `get_context_usage()` returns context use broken down by category, skill and tool (the `/context` data). | Methods | MISSING | context.py (only total_tokens); no route in api.py:438-458 | CHECK | Cheap to add from Context: system, skills index, memory, messages, tool results, images. |
| SDK-32-37 | `get_mcp_status`, `reconnect_mcp_server`, `toggle_mcp_server` (disabling a server removes its tools). | Methods | N/A | - | NO | No MCP (SDK-32-18). |
| SDK-32-38 | `stop_task(task_id)` stops one background task; a TaskNotification with status "stopped" follows. | Methods | PARTIAL | fixes.py:263-282 (`bash(kill='jobN')` by the model); orchestrator.py:407-412 (every job killed at run end) | NO | No user-side stop of one job, no notification event. |
| SDK-32-39 | `get_server_info()` returns init info (commands, output styles); `disconnect()` ends the client. | Methods | PARTIAL | api.py:377-389 (GET /health: model, sandbox, skills, session count, offline_mode) | NO | |
| SDK-32-40 | The client works as an async context manager that connects and disconnects automatically. | Context Manager Support | PARTIAL | orchestrator.py:875-876 (`close()` only emits an event); api.py:59 (chat sessions are never closed or evicted) | CHECK | Same as SDK-31-9. |
| SDK-32-41 | Do not `break` out of message iteration early (asyncio cleanup problems); let it finish or use flags. | Context Manager Support | PARTIAL | api.py:147-151 (`break` on receipt/final), api.py:152 (`await run_task` afterwards) | NO | The task is awaited after the break, so the run is not orphaned. |
| SDK-32-42 | Streaming input: the agent starts on the first yielded message without waiting for the iterable to end; put everything it must read into one message; pair each query with its own receive loop. | Example - Streaming input | SAME | api.py:118-127 (attachment summaries and the Web note merged into one user message, documents first) | NO | |
| SDK-32-43 | User messages may hold content blocks such as images. | Example - Streaming input | PARTIAL | api.py:168-171 (`_content_text` keeps only text parts); images go through /ingest and are attached by hash (api.py:121-127) | NO | Deliberate ingest route. |
| SDK-32-44 | After `interrupt()`, the interrupted turn still ends with a ResultMessage whose `terminal_reason` is "aborted_streaming" or "aborted_tools". | Example - Using interrupts | MISSING | orchestrator.py:238-240 (on cancel: save_state and re-raise; no `final`/`receipt` event, no stopped_by value); compare orchestrator.py:241-248 (errors do emit final + receipt) | ADOPT | Proven pattern. The chat stream (api.py:133-151) waits for `receipt`/`final`, so after Stop it gets neither. |
| SDK-32-45 | `interrupt()` does not clear the buffer: drain the interrupted turn's messages before reading the next response. | Example - Using interrupts | PARTIAL | api.py:133 (`bus.subscribe(..., replay=False)` per request, so a new request never sees old events) | CHECK | No stale-buffer risk, but a stop during a tool call leaves an assistant tool_call without a tool result (orchestrator.py:540-542 adds the call before running it; llm.py:50-87 does no repair). |
| SDK-32-46 | A permission callback can deny (message; `interrupt=True` stops the run) or allow with `updated_input` (e.g. redirect a path). | Example - Advanced permission control | PARTIAL | orchestrator.py:581-592 (deny → "[denied by user]" result, run continues); approvals.py:90-111 (yes/no only) | NO | No input rewrite, no deny-and-stop. |
| SDK-32-47 | Do not also list gated tools in `allowed_tools`: allow rules approve calls before `can_use_tool` runs. | Example - Advanced permission control | N/A | - | NO | No allow-rule list; the gate always runs (orchestrator.py:581). |
| SDK-32-48 | `Transport` is a low-level, unstable interface (connect, write JSON + newline, read_messages, close, is_ready, end_input). | `Transport` | N/A | - | NO | SDK internals. |
| SDK-32-49 | `tools` (default None) sets the tool set; `{"type":"preset","preset":"claude_code"}` = Claude Code's default tools. | `ClaudeAgentOptions` | SAME | tools/__init__.py:10-12 (`AGENT_TOOLS`), api.py:100 (`tool_allowlist=AGENT_TOOLS`), orchestrator.py:281-285 | NO | |
| SDK-32-50 | `allowed_tools` (default []) only auto-approves listed tools (reads from network paths excepted); it does not restrict the tool set; unlisted tools fall through to `permission_mode` and `can_use_tool`; listing a task-tracking tool opts the session into it. | `ClaudeAgentOptions` | DIFFERENT | approvals.py:66-88 (approval is by bash command category, `gates.require_approval_for`, config.py:238); non-bash tools never prompt | NO | Harness has no allow-rule list: reads/writes in /work are free, risky bash words ask. |
| SDK-32-51 | `disallowed_tools` (default []): a bare name removes the tool from context; a scoped rule like `Bash(rm *)` keeps the tool but denies matching calls in every mode, including bypassPermissions, matched on the command as written. | `ClaudeAgentOptions` | PARTIAL | orchestrator.py:281-285,499 (allowlist removes tools from the schema); approvals.py:19-22,66-88 (regex categories ask, never hard-deny); approvals.py:93 (always_ask survives auto_allow) | CHECK | No hard deny rules; `always_ask` is the "asked in every mode" analogue. |
| SDK-32-52 | `system_prompt` (default None): a string, the `claude_code` preset with optional `append`, `{"type":"custom"}` with `snapshot`, or `{"type":"file","path"}`. | `ClaudeAgentOptions` | SAME | orchestrator.py:100,116 (`system_prompt or prompts.SYSTEM`); subagents.py:21-31,64 (per-kind prompts) | NO | No append mode or file form; the prompt is code. |
| SDK-32-53 | `mcp_servers` (default {}) and `strict_mcp_config` (default False; True ignores `.mcp.json`, user settings, plugin servers, claude.ai connectors). | `ClaudeAgentOptions` | N/A | - | NO | No MCP (SDK-32-18). |
| SDK-32-54 | `permission_mode` (default None = default mode) sets tool-permission behaviour. | `ClaudeAgentOptions` | PARTIAL | approvals.py:3-6,58-62 (interactive / auto_allow / deny_all, chosen by env) | NO | See SDK-32-115. |
| SDK-32-55 | `continue_conversation` (default False) continues the most recent conversation; `resume` (default None) resumes a session id. | `ClaudeAgentOptions` | PARTIAL | api.py:89,96-106 (resume by id only; no "most recent" shortcut) | NO | |
| SDK-32-56 | `session_id` (default None) sets a specific id instead of a generated one; must be a valid UUID; cannot be combined with `continue_conversation`/`resume` unless `fork_session` is set. | `ClaudeAgentOptions` | PARTIAL | api.py:89 (client `session_id` taken as-is, no format check); trajectory.py:19 and orchestrator.py:157 (it becomes a file name under trajectories_dir) | ADOPT | A session_id such as `../x` from the request body becomes a path outside trajectories_dir. Validate the id (e.g. `[0-9a-zA-Z_-]{1,64}`) like `_manifest` does for hashes (api.py:234). |
| SDK-32-57 | `max_turns` (default None = no cap) caps agentic turns. | `ClaudeAgentOptions` | DIFFERENT | config.py:63 (`max_steps` 40), config.ui.yaml (80 ceiling, per-effort 40/40/60/80); hooks.py:108-111 (effort cap under the ceiling); orchestrator.py:459-466 (at the cap tools are removed and one final turn is given) | NO | Owner keeps caps; at the cap the harness asks for a final answer instead of returning `error_max_turns` with no result. |
| SDK-32-58 | `max_budget_usd` (default None) stops when the client-side cost estimate reaches it; the estimate can overshoot, so leave headroom; counts only this call's spend, not totals restored from a resumed session. | `ClaudeAgentOptions` | SAME | config.py:67 (`max_total_tokens` 600,000 per message), orchestrator.py:257,260-273 (budget reset per user message, not carried over); prompts.py:129 (warning before 100%) | OWNER | Token budget (owner decision 600K) instead of USD; per-message reset matches "own spend only". |
| SDK-32-59 | `enable_file_checkpointing` (default False) tracks file changes for rewinding. | `ClaudeAgentOptions` | DIFFERENT | api.py:109 (git checkpoint before every user message, always on); workspace.py:71-76 | NO | Always on: covers bash-written files too. |
| SDK-32-60 | `model` (default None): alias or full id; `fallback_model` (default None) used if the primary fails, comma-separated list allowed. | `ClaudeAgentOptions` | N/A | config.py:28 (one served model) | NO | One local vLLM model; nothing to fall back to. |
| SDK-32-61 | `betas` (default []): beta features, e.g. `context-1m-2025-08-07`. | `ClaudeAgentOptions` | N/A | - | NO | Claude API beta headers. |
| SDK-32-62 | `output_format` (default None): structured output, e.g. `{"type":"json_schema","schema":{...}}`. | `ClaudeAgentOptions` | MISSING | grep "response_format/json_schema/structured" in harness/: no hits | CHECK | vLLM supports guided JSON; useful for benchmark adapters that need a fixed answer shape. Not requested. |
| SDK-32-63 | `permission_prompt_tool_name` (default None): an MCP tool that answers permission prompts. | `ClaudeAgentOptions` | DIFFERENT | approvals.py:90-111 (prompts go to the UI via `approval_request` event and POST /approve, api.py:202-211) | NO | |
| SDK-32-64 | `cwd` (default None) sets the working directory. | `ClaudeAgentOptions` | SAME | orchestrator.py:97,108 (`workdir`), api.py:94,99 (per-user workspace) | NO | |
| SDK-32-65 | `cli_path`, `extra_args`, `max_buffer_size`, `debug_stderr` (deprecated, ignored), `stderr` callback: CLI subprocess plumbing. | `ClaudeAgentOptions` | N/A | - | NO | No CLI subprocess. `sandbox.max_output_chars` 1,000,000 (config.py:54) is the analogue of a buffer cap. |
| SDK-32-66 | `settings` (default None): path to a settings file or inline JSON. | `ClaudeAgentOptions` | SAME | config.py:336-346 (ARCNAVE_CONFIG YAML), config.py:290-333 (env overrides) | NO | |
| SDK-32-67 | `add_dirs` (default []) grants extra directories (`--add-dir`); with the `project` source their skills, commands and subagents also load. | `ClaudeAgentOptions` | PARTIAL | config.py:55-56 (`ro_binds` system dirs only); sandbox.py:120 (only the workspace is bound read-write at /work) | NO | No user-chosen extra dirs; uploads are linked into /work (api.py:121-125). |
| SDK-32-68 | `env` (default {}) is merged over the inherited environment; `CLAUDE_AGENT_SDK_CLIENT_APP` names the app in the User-Agent. | `ClaudeAgentOptions` | DIFFERENT | sandbox.py:116-118,179-184 (`--clearenv`; sandbox gets only PATH, HOME=/work, LANG and proxy vars) | NO | Deliberate isolation: the sandbox does not inherit the harness environment. |
| SDK-32-69 | `can_use_tool` (default None) is called only when the permission flow falls through to a prompt, never for calls already approved by `allowed_tools`, allow rules or the mode; an allow rule does not pre-approve actions no mode auto-approves. | `ClaudeAgentOptions` | SAME | orchestrator.py:581-592 (gate runs only when `needs_approval` returns a reason); approvals.py:93 (always_ask = asked in every mode) | NO | |
| SDK-32-70 | `hooks` (default None): hook callbacks per event. | `ClaudeAgentOptions` | PARTIAL | config.py:255-258 (`hooks` setting), hooks.py:355-443 (command hooks: PreToolUse, PostToolUse, Stop, SubagentStop) | CHECK | Only 4 of the events; see SDK-32 hook rows. |
| SDK-32-71 | `user` (default None): on POSIX, the OS account the CLI subprocess runs as (keeps parent env incl. HOME, runs in cwd). | `ClaudeAgentOptions` | DIFFERENT | sandbox.py:118 (`--unshare-user`: bwrap runs commands in a user namespace) | NO | |
| SDK-32-72 | `include_partial_messages` (default False) adds StreamEvent partial deltas to the stream. | `ClaudeAgentOptions` | SAME | orchestrator.py:707-709 (content deltas emitted as they stream), api.py:135-136 | NO | Always on for the chat UI; subagents off (subagents.py:66). |
| SDK-32-73 | `include_hook_events` (default False) adds hook lifecycle events to the stream. | `ClaudeAgentOptions` | SAME | orchestrator.py:871-873 (`hook` events on the bus), api.py:141-142 (streamed as `[harness:<name>]`) | NO | Always on. |
| SDK-32-74 | `forward_subagent_text` (default False): without it, a foreground subagent's text and thinking are left out of the stream. | `ClaudeAgentOptions` | SAME | subagents.py:66 (`stream_content=False`); orchestrator.py:708 | NO | Default matches. Subagent reasoning is still emitted on the bus under its own session id (orchestrator.py:696). |
| SDK-32-75 | `verbatim_prompts` (default False): send each user message with `client_composed=True` when the prompt holds text the end user did not type; Claude Code then skips some processing on it. | `ClaudeAgentOptions` | DIFFERENT | prompts.py:42-43 (system prompt says bracketed blocks are written by the application, not the user); api.py:117,127 | NO | Harness labels app-written text inside the message instead. |
| SDK-32-76 | `fork_session` (default False): resuming forks to a new id instead of continuing the original. | `ClaudeAgentOptions` | MISSING | api.py:96-106 | CHECK | See SDK-32-27. |
| SDK-32-77 | `resume_session_at` (default None): resume only up to and including a message uuid (with `fork_session` to branch from an earlier point). | `ClaudeAgentOptions` | PARTIAL | orchestrator.py:190-211 (`rewind(user_turn)` cuts the same session at a user message) | NO | Cut-in-place, not branch. |
| SDK-32-78 | `resume_drops_turn` (default None): the CLI refuses a truncating resume if the dropped range holds entries not attributable to that turn. | `ClaudeAgentOptions` | MISSING | orchestrator.py:196-205 (rewind drops everything after the cut without a check) | NO | Safety check for concurrent writers; api.py:303-305 already refuses rewind while a run is in progress. |
| SDK-32-79 | `agents` (default None): subagents defined programmatically. | `ClaudeAgentOptions` | DIFFERENT | subagents.py:21-37 (5 fixed kinds in code) | NO | Fixed kinds by design. |
| SDK-32-80 | `plugins` (default []): load local plugins from paths. | `ClaudeAgentOptions` | N/A | - | NO | No plugin system; skills dir is the extension point (config.py:133). |
| SDK-32-81 | `sandbox` (default None): sandbox settings set in code. | `ClaudeAgentOptions` | SAME | config.py:44-58 (`SandboxConfig`), config.yaml/config.ui.yaml `sandbox:` | NO | Detail in the SandboxSettings rows. |
| SDK-32-82 | `setting_sources` (default None = CLI default: user, project, local); `[]` disables filesystem settings; with `skills` set and this unset, only user + project load; managed policy always loads. | `ClaudeAgentOptions` | N/A | config.py:336-346 (one YAML + env) | NO | Single config source. |
| SDK-32-83 | `skills` (default None): `"all"` or exact skill names; malformed or wildcard names raise ValueError before start; setting it adds the Skill tool to `allowed_tools`; with `tools` set, include `"Skill"`. | `ClaudeAgentOptions` | PARTIAL | skills.py:63-90 (every skill under skills_dir; ones with missing dependencies hidden); tools/skill.py:27 (`load_skill`, enum of loaded names) | NO | No per-session skill subset. |
| SDK-32-84 | `max_thinking_tokens` is deprecated; `thinking` takes precedence. | `ClaudeAgentOptions` | N/A | - | NO | SDK deprecation. |
| SDK-32-85 | `thinking` (default None) controls extended thinking; `effort` (default None) sets thinking depth. | `ClaudeAgentOptions` | SAME | config.py:110-125, config.ui.yaml `efforts:` (reasoning_effort + thinking_budget 2048/6000/12000/24000 per effort); llm.py:140-170 (`thinking_token_budget`, kept <= max_tokens - 256) | OWNER | Thinking budgets 6K/12K/24K are an owner decision. |
| SDK-32-86 | `session_store` (default None) mirrors transcripts to an external backend so another host can resume; `session_store_flush` default "batched" (once per turn or when the buffer fills) vs "eager" (after every frame); `load_timeout_ms` 60000 per load/list call during resume. | `ClaudeAgentOptions` | N/A | orchestrator.py:156-171 (local state file written at run end / on cancel / on error) | NO | Single host. |
| SDK-32-87 | `task_budget` (default None): API-side token budget `{"total": N}`, sent as `output_config.task_budget` with beta `task-budgets-2026-03-13`. | `ClaudeAgentOptions` | SAME | config.py:67-72 (`max_total_tokens`, cached prompt weight 0.1, reminders every 10%) | OWNER | Harness-side token budget = owner decision (600K). |
| SDK-32-88 | `include_partial_messages` hosts should treat keep-alive `ping` StreamEvents as liveness, not time out on silence. | Handle slow or stalled API responses | N/A | - | NO | Gateway keep-alive frames; vLLM streams directly. |
| SDK-32-89 | `API_TIMEOUT_MS` (default 600000) limits how long each attempt waits for response headers, not how long a stream runs; applies to main loop and subagents. | Handle slow or stalled API responses | SAME | config.py:30 (`timeout_s` 600), llm.py:192 (socket timeout per connection) | NO | The socket timeout also applies to every read, so it doubles as a 600 s idle timeout. |
| SDK-32-90 | `CLAUDE_CODE_MAX_RETRIES` default 10, capped at 15, each retry with its own timeout window; `CLAUDE_CODE_RETRY_WATCHDOG=1` retries capacity errors indefinitely (other transient errors default 300, cap removed, v2.1.199+). | Handle slow or stalled API responses | PARTIAL | config.py:31 and config.yaml/config.ui.yaml (`max_retries: 2`), llm.py:182-211 (408/409/429/5xx and connection errors, waits 1 s, 2 s, ...) | CHECK | 2 retries vs Claude's 10. A local vLLM restart (minutes) kills the run; a longer retry window for the chat UI is cheap. |
| SDK-32-91 | `CLAUDE_ASYNC_AGENT_STALL_TIMEOUT_MS`: subagent stall watchdog, default stream idle timeout + 5 min (600000); timer resets on each stream event; on a stall the subagent is aborted and the stall is reported to the parent (background: task marked failed with partial result). | Handle slow or stalled API responses | PARTIAL | llm.py:192 (600 s socket timeout also covers subagents, which share the client, subagents.py:62); subagents.py:85-91 (a stopped subagent returns PARTIAL with a resume handle) | NO | An LLMError in a subagent surfaces as a tool error string (tools/base.py:87-88), so the parent is told. |
| SDK-32-92 | Stream watchdog (`CLAUDE_ENABLE_STREAM_WATCHDOG`, on by default; `CLAUDE_STREAM_IDLE_TIMEOUT_MS` default and minimum 300000) aborts a request whose body stops streaming after headers arrived, then automatic retries apply. | Handle slow or stalled API responses | PARTIAL | llm.py:192 (600 s read timeout = idle abort); llm.py:182-186 (no retry once the body started: "nothing is streamed twice") | NO | Idle abort at 600 s, not 300 s; no retry after a mid-stream stall. |
| SDK-32-93 | Pass these timeout variables through `options.env`. | Handle slow or stalled API responses | SAME | config.py:30-31 (`llm.timeout_s`, `llm.max_retries` in YAML) | NO | |
| SDK-32-94 | `OutputFormat` = `{"type": "json_schema", "schema": {...}}`, both required. | `OutputFormat` | MISSING | as SDK-32-62 | CHECK | |
| SDK-32-95 | Preset system prompt `append` adds instructions to the Claude Code prompt. | `SystemPromptPreset` | PARTIAL | orchestrator.py:116-125 (fixed `<environment>` line swaps per session), context.py (skills index + memory blocks) | NO | No user-supplied append. |
| SDK-32-96 | `exclude_dynamic_sections` moves per-user context (e.g. memory location) from the system prompt into the first user message to improve prompt-cache reuse across users and machines. | `SystemPromptPreset` | PARTIAL | orchestrator.py:121 (per-session lines kept so SYSTEM stays static within a session); orchestrator.py:126 (memory text still in the system block via Context) | CHECK | Memory/skills in the system prompt break prefix-cache sharing across users; matters only with several users on one vLLM. |
| SDK-32-97 | `snapshot` default reuses the system prompt recorded on the session's first request; `snapshot=False` rebuilds it every request (SDK 0.2.153+). | `SystemPromptPreset` | SAME | orchestrator.py:116-126 (system prompt built once per Orchestrator); orchestrator.py:156-188 (a reloaded session rebuilds it from code) | NO | |
| SDK-32-98 | A string or custom prompt is passed as a CLI argument, so command-line length limits apply. | `SystemPromptCustom` | N/A | - | NO | No CLI argv. |
| SDK-32-99 | Use the file form for large prompts: Linux fails a single argument over ~128 KB ("Argument list too long"); Windows caps the whole command line at ~32 KB. | `SystemPromptFile` | N/A | - | NO | CLI argv limit; the harness sends the prompt in the HTTP body. |
| SDK-32-100 | Setting sources: `user` (~/.claude/settings.json), `project` (.claude/settings.json, version controlled), `local` (.claude/settings.local.json, gitignored). | `SettingSource` | N/A | - | NO | Claude Code settings files. |
| SDK-32-101 | With `setting_sources` omitted and no `skills`, `query()` loads user, project and local like the CLI; endpoint-managed policy always loads; server-managed settings are fetched with an org credential. | Default behavior | N/A | - | NO | |
| SDK-32-102 | `setting_sources=[]` disables filesystem settings (SDK 0.1.59 and earlier treated `[]` as omitted); a list loads only the named sources; SDK-only apps define everything in code. | Why use setting_sources | N/A | - | NO | |
| SDK-32-103 | CLAUDE.md project instructions load only when `"project"` is in `setting_sources`. | Why use setting_sources | MISSING | grep "CLAUDE.md/AGENTS.md" in harness/: no project-instruction file is read from /work | CHECK | A per-workspace instruction file (AGENTS.md style) is the Claude Code pattern; the harness has only per-user memory (memory.py). |
| SDK-32-104 | Precedence: local > project > user settings. | Settings precedence | N/A | - | NO | |
| SDK-32-105 | Programmatic options (`agents`, `allowed_tools`, `settings`) override filesystem settings; managed policy overrides programmatic options. | Settings precedence | SAME | config.py:3-4,336-342 (env > YAML > defaults) | NO | Same layering idea. |
| SDK-32-106 | AgentDefinition `description` (required) says when to use the agent; `prompt` (required) is its system prompt. | `AgentDefinition` | SAME | subagents.py:129-138 (when-to-use text in the run_subagent description), subagents.py:21-31 (per-kind prompts) | NO | |
| SDK-32-107 | `tools`: allowed tool names; omitted = inherit every tool available to subagents. `disallowedTools` removes tools (MCP patterns `mcp__server`, `mcp__server__*`, `mcp__*` accepted). | `AgentDefinition` | SAME | subagents.py:33-48 (SUB_TOOLS; checker gets READ_ONLY_TOOLS; web_fetch added only with Web on) | NO | |
| SDK-32-108 | `model` override (`sonnet`/`opus`/`haiku`/`inherit`/full id); omitted = subagent model order. | `AgentDefinition` | N/A | subagents.py:62 (`llm=ctx.llm`, same model) | NO | One served model. |
| SDK-32-109 | `skills`: skills preloaded into the subagent's context at startup; unlisted skills stay invocable via the Skill tool. | `AgentDefinition` | PARTIAL | subagents.py:33,63 (`load_skill` in the subagent tools); no preload | CHECK | An asset subagent must spend a turn loading its skill; preloading the named skill is the documented pattern. |
| SDK-32-110 | `memory` source per agent (`user`/`project`/`local`); `mcpServers` per agent. | `AgentDefinition` | DIFFERENT | subagents.py:3 ("no memory tools"); subagents.py:62-66 (no `memory_text` passed) | NO | Deliberate. |
| SDK-32-111 | `initialPrompt` is auto-submitted as the first user turn when the agent runs as the main thread. | `AgentDefinition` | N/A | - | NO | Main-thread agent selection is not a harness feature. |
| SDK-32-112 | `maxTurns` caps the agent's turns before it stops. | `AgentDefinition` | SAME | subagents.py:62 (`effort` light/standard → per-effort `max_steps`, config.py:120-125); subagents.py:85-91 (PARTIAL + resume handle at the cap) | NO | |
| SDK-32-113 | `background` runs the agent as a non-blocking background task. | `AgentDefinition` | MISSING | subagents.py:94-109 (run_subagent blocks until done); subagents.py:112-125 (wide_research runs several in parallel but still blocks) | NO | Not asked for; background subagents need task notifications (SDK-32-131). |
| SDK-32-114 | `effort` (named level or integer) and `permissionMode` per agent; AgentDefinition fields are camelCase (snake_case raises TypeError). | `AgentDefinition` | PARTIAL | subagents.py:142 (effort enum light/standard); subagents.py:65 (shares the parent's approval gate) | NO | |
| SDK-32-115 | Permission modes: `default`; `acceptEdits` (auto-accept edits); `plan` (explore, no edits); `dontAsk` (deny anything not pre-approved instead of asking); `bypassPermissions` (skip checks, explicit ask rules still prompt); `auto` (a classifier reviews shell and network actions). | `PermissionMode` | PARTIAL | approvals.py:3-6,58-62 (interactive ≈ default, deny_all ≈ dontAsk, auto_allow ≈ bypassPermissions with `always_ask` still asking, approvals.py:93) | NO | No plan or auto (classifier) mode; edits in /work never ask, which is acceptEdits-like by design (prompts.py:85-89). |
| SDK-32-116 | Effort levels `low`, `medium`, `high`, `xhigh` (falls back to `high` where unsupported), `max`. | `EffortLevel` | DIFFERENT | config.py:33-34 (Qwen3.8 levels low/medium/xhigh), config.py:120-125 (light/standard/high/ultra → low/medium/medium/xhigh) | OWNER | Effort map tied to the owner's thinking budgets. |
| SDK-32-117 | `can_use_tool(tool_name, input, context)` returns Allow or Deny; it replaces the interactive prompt and runs only when evaluation resolves to a prompt; to gate every call, use a PreToolUse hook. | `CanUseTool` | SAME | orchestrator.py:575-592 (PreToolUse hook runs on every call before the approval gate) | NO | |
| SDK-32-118 | An allow rule does not pre-approve the actions no mode auto-approves; in `dontAsk`/`auto` some of them reach the callback. | `CanUseTool` | SAME | approvals.py:24-48,93 (`always_ask` categories asked even in auto_allow) | NO | |
| SDK-32-119 | Permission context carries `suggestions` (bash prompts suggest a `localSettings` rule that persists across sessions), `tool_use_id`, `agent_id` (subagent), `blocked_path`, `decision_reason` (from a PreToolUse "ask"). | `ToolPermissionContext` | PARTIAL | orchestrator.py:584 (`confirm(session_id, why, args)`); approvals.py:102 (event: request_id, action, details) | NO | No "always allow this" option: every risky command asks again. |
| SDK-32-120 | Prompt display fields: `title` (full sentence, primary text), `display_name` (short label for buttons), `description` (subtitle). | `ToolPermissionContext` | PARTIAL | approvals.py:72,80-87 (action text such as "destructive command: <cmd>") | NO | UI wording lives in the arcnave UI. |
| SDK-32-121 | Allow may carry `updated_input` (used instead of the original) and `updated_permissions`. | `PermissionResultAllow` | MISSING | approvals.py:90-111 (bool only) | NO | |
| SDK-32-122 | More than 4,096 items in `updated_permissions` (each update and each rule/directory entry counts) makes the result invalid and the call is denied. | `PermissionResultAllow` | N/A | - | NO | No permission updates. |
| SDK-32-123 | Deny carries `message` (default "") and `interrupt` (default False; True stops the current execution). | `PermissionResultDeny` | PARTIAL | orchestrator.py:588-592 (fixed denial text; run continues); orchestrator.py:790-806 (after 3 denials in a row or 20 per session the model is told to stop asking) | NO | |
| SDK-32-124 | Permission updates: addRules / replaceRules / removeRules / setMode / addDirectories / removeDirectories, with behavior allow/deny/ask and destination userSettings / projectSettings / localSettings / session. | `PermissionUpdate` | MISSING | approvals.py (no rule store) | NO | |
| SDK-32-125 | Thinking config: `adaptive`, `enabled` with `budget_tokens`, or `disabled`. | `ThinkingConfig` | SAME | llm.py:147-151,166-170 (`enable_thinking` False / `thinking_token_budget`); orchestrator.py:750-751 (thinking off for the stall retry) | OWNER | Budgets are owner decisions. |
| SDK-32-126 | `display` "summarized" or "omitted"; on Opus 4.7+ the API default is "omitted", so set "summarized" to get thinking text; some providers ignore it. | `ThinkingConfig` | N/A | orchestrator.py:696 (raw reasoning streamed on the bus) | NO | Claude API display setting; Qwen returns raw reasoning. |
| SDK-32-127 | `TaskBudget` = `{"total": int}` tokens for the whole task. | `TaskBudget` | SAME | config.py:67 | OWNER | As SDK-32-87. |
| SDK-32-128 | `context-1m-2025-08-07` beta is retired for Sonnet 4.5 / Sonnet 4 (requests over 200K then error); use a model with 1M by default or the `[1m]` suffix. | `SdkBeta` | N/A | - | NO | Claude model specifics; the harness reads the served window from vLLM (llm.py:355-370). |
| SDK-32-129 | MCP server status is one of `connected`, `failed`, `needs-auth`, `pending`, `disabled`, with error text and tool list. | `McpServerStatus` | N/A | - | NO | No MCP. |
| SDK-32-130 | Context usage: categories with tokens; `totalTokens` vs `maxTokens` (model window or the lower auto-compaction window); `apiUsage` is the latest response, not a running total; built by token-counting requests that do not appear in the message stream (not billed on the Anthropic API). | `ContextUsageResponse` | MISSING | as SDK-32-36; context.py `total_tokens()` and orchestrator.py:738-739 (server-counted prompt anchor) exist | CHECK | |
| SDK-32-131 | Context usage also reports `isAutoCompactEnabled`, `autoCompactThreshold`, memory files, agents, skills breakdown. | `ContextUsageResponse` | MISSING | config.py:101-103 (auto_compact, reserve 33,000) not exposed through the API | CHECK | |
| SDK-32-132 | Plugins: only `{"type":"local","path"}` is supported. | `SdkPluginConfig` | N/A | - | NO | |
| SDK-32-133 | `UserMessage.parent_tool_use_id` marks a tool-result message; `tool_use_result` passes tool result data through; `origin` marks injected turns (task notifications, peer messages). | `UserMessage` | PARTIAL | llm.py:50-65 (harness notes sent as user turns tagged `[Harness note]`); prompts.py:42-43 | NO | Origin is marked in text, not a field. |
| SDK-32-134 | MCP `resource_link` results: `resourceLinks` list in `tool_use_result`; Claude sees each link as a text line; at most 50 links and 64 KiB of JSON per result; omitted for subagents and in-process tools. | `UserMessage` | N/A | - | NO | No MCP. |
| SDK-32-135 | AssistantMessage carries model, per-message usage, `message_id` (shared by messages of one turn), `stop_reason` (e.g. `end_turn`, `tool_use`), session_id, uuid, `error`. | `AssistantMessage` | PARTIAL | orchestrator.py:756-763 (`llm` record/event: tokens, finish reason, latency, tool names) | NO | On the trajectory, not on each streamed chunk. |
| SDK-32-136 | Assistant error types: authentication_failed, billing_error, rate_limit, invalid_request, server_error, unknown; the CLI may send others (e.g. `max_output_tokens`), so treat unknown strings as `unknown`. | `AssistantMessageError` | PARTIAL | orchestrator.py:710-718 (errors raised; only context overflow is recovered), orchestrator.py:241-248 (error text in final + receipt) | NO | |
| SDK-32-137 | Untyped system subtypes arrive as SystemMessage; with `CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS=1`, `session_state_changed` reports state between turns and can come after the result (use `receive_messages()`). | `SystemMessage` | PARTIAL | events.py (bus events: session_start, session_resumed, compaction, rewind, session_end ...), api.py:192-199 | NO | |
| SDK-32-138 | Every run ends with a ResultMessage whose `subtype` is `success`, `error_during_execution`, `error_max_turns`, `error_max_budget_usd` or `error_max_structured_output_retries`; fields not used by that subtype are None. | `ResultMessage` | PARTIAL | orchestrator.py:80-93 (`RunResult.stopped_by`: final / budget / budget_stop / loop_stop / verify_cap / error), orchestrator.py:658-663; api.py:157,187 (OpenAI reply always `finish_reason: "stop"`; api.py:164 non-stream adds steps/tool_calls/interventions/files but not stopped_by) | ADOPT | The status exists internally; expose `stopped_by` (and an is_error flag) in the API reply and the stream's last chunk so clients and benchmark adapters can tell a cut-off run from an answer. |
| SDK-32-139 | Result carries `duration_ms`, `duration_api_ms`, `num_turns`, `session_id`, `total_cost_usd`, `usage`, `result`, `model_usage`, `permission_denials`, `errors`, `api_error_status`, `terminal_reason`. | `ResultMessage` | PARTIAL | prompts.py:150-160 and orchestrator.py:652-657 (receipt text: steps, tool calls, prompt/completion/reasoning tokens, wall time, effort, files, interventions); orchestrator.py:797-798 (denials counted but not reported) | CHECK | Same data as text; no API-time split, no denial list. |
| SDK-32-140 | `is_error` is always True on `error_*`; on `success` it is True for `stop_reason` "refusal" (read the refusal text), "tool_deferred_unavailable", or an error reported instead of a model reply (see `terminal_reason`, `result`, `api_error_status`). | `ResultMessage` | MISSING | orchestrator.py:519-534 (an empty or refusal answer ends the run as `final` like any answer) | CHECK | |
| SDK-32-141 | Deferred tool: resuming with no prompt runs the still-pending call first; resuming with a prompt answers without the tool result and the deferred call is dropped. | `ResultMessage` | N/A | - | NO | No deferred tool calls (hooks "defer" decision) in the harness. |
| SDK-32-142 | `result` is the final assistant text on success and None on `error_*`; `errors` holds loop-level messages (e.g. the max-turns message) only on `error_*`. | `ResultMessage` | DIFFERENT | orchestrator.py:519-534,532-533 (at a cap the model still writes a final answer: BUDGET_STOP_NOTE, prompts.py:133) | NO | Harness always tries to give the user an answer. |
| SDK-32-143 | `terminal_reason` says why the loop ended: completed, max_turns, api_error, aborted_streaming, aborted_tools (interrupt, or a deny with `interrupt=True`). | `ResultMessage` | PARTIAL | orchestrator.py:450-451,533 (`stopped_by` / `final_by`); orchestrator.py:238-240 (no value on cancel) | ADOPT | Merge with SDK-32-44 and SDK-32-138: add "cancelled" and expose it. |
| SDK-32-144 | Several background-task notifications answered in one turn still give one ResultMessage each, in order; all but the last have `num_turns` 0 and empty `result`. | `ResultMessage` | N/A | - | NO | No task notifications. |
| SDK-32-145 | `usage` covers the main loop only (no subagents); in streaming input it is per turn; prefer `model_usage` for whole-tree accounting. | `ResultMessage` | SAME | orchestrator.py:149,752-754 (`_usage` of this orchestrator only; subagents have their own, subagents.py:62) | NO | Matches `usage`; there is no whole-tree total (see SDK-32-146). |
| SDK-32-146 | `model_usage` covers every call in the query pipeline (main loop, subagents, compaction) but not helper calls (permission classifier, token counting); it is an estimate; in streaming mode it and `total_cost_usd` are cumulative, so read the latest, and resumed sessions include restored totals. | `ResultMessage` | PARTIAL | orchestrator.py:755 (`hooks.add_usage` counts the message's own calls into the 600K budget); context.py summarize calls and subagent runs are not added to the parent's receipt | CHECK | The 600K owner budget does not count subagent tokens; a run with 8 subagents can spend far more than 600K. Check whether that is intended. |
| SDK-32-147 | `ModelUsage` keys: inputTokens, outputTokens, cacheRead/CreationInputTokens, webSearchRequests, thinkingTokens (already in outputTokens), costUSD, contextWindow, maxOutputTokens, canonicalModel, provider, costBasis. | `ResultMessage` | PARTIAL | orchestrator.py:752-761 (prompt, completion, reasoning, cached estimate); llm.py:240-241 (reasoning_tokens from completion_tokens_details) | NO | |
| SDK-32-148 | StreamEvent (only with `include_partial_messages`) carries the raw API stream event; `parent_tool_use_id` is always None because stream events come from the main session only. | `StreamEvent` | SAME | subagents.py:66 (subagent content not streamed to the chat), api.py:133-136 | NO | |
| SDK-32-149 | RateLimitEvent fires when rate-limit status changes (allowed → allowed_warning → rejected) to warn or back off; fields: resets_at, rate_limit_type (five_hour, seven_day, ...), utilization, overage. | `RateLimitEvent`; `RateLimitInfo` | N/A | - | NO | Claude subscription limits; local vLLM. |
| SDK-32-150 | ConversationResetMessage after `/clear`: a fresh conversation without ending the connection; later messages carry a new session_id. | `ConversationResetMessage` | N/A | - | NO | The UI starts a new chat with a new session id. |
| SDK-32-151 | TaskStartedMessage when a background task starts (background Bash, Monitor watch, Agent subagent, remote agent; `task_type` local_bash / local_agent / remote_agent). | `TaskStartedMessage` | PARTIAL | fixes.py:271-282 (background job start text returned to the model); no bus event for it | NO | |
| SDK-32-152 | TaskProgressMessage is sent periodically with usage (total_tokens, tool_uses, duration_ms) and last tool name. | `TaskProgressMessage` | MISSING | - | NO | No progress events for background jobs. |
| SDK-32-153 | TaskNotificationMessage when a background task completes, fails or is stopped, with output file and summary. | `TaskNotificationMessage` | MISSING | fixes.py:263-357 (the model must poll; no completion notice); orchestrator.py:858-869 (running jobs listed only after compaction) | CHECK | Claude Code tells the model when a background job ends; the harness needs a poll. `background_exec` is off in the UI (config.ui.yaml fixes). |
| SDK-32-154 | Long MCP calls moved to the background return a placeholder; the real result (and `resource_links`) arrives in the notification. | `TaskNotificationMessage` | N/A | - | NO | No MCP. |
| SDK-32-155 | Content blocks: Text, Thinking (`thinking` + `signature`), ToolUse (id, name, input), ToolResult (tool_use_id, content, `is_error`), ServerToolUse, ServerToolResult. | `ContentBlock` … `ToolResultBlock` | PARTIAL | llm.py:226-236 (content, reasoning, tool_calls with id/name/arguments); tools/base.py:73,86-88 (errors are text starting `[error]`, no is_error flag) | NO | OpenAI chat format has no is_error field; the `[error]` prefix is the harness convention (trajectory.py:72 counts it). |
| SDK-32-156 | All SDK errors derive from `ClaudeSDKError`; when a single-shot `query()` ends with an error result (e.g. turn limit) the SDK raises `ResultError`. | `ClaudeSDKError` | PARTIAL | orchestrator.py:241-248 (exceptions end with a final + receipt and are re-raised); api.py:107-108 (SandboxUnavailable → HTTP 503 with a typed error) | NO | Other run errors reach the client as an HTTP 500 from Starlette, not a typed body. |
| SDK-32-157 | `CLINotFoundError` (CLI missing), `CLIConnectionError` (cannot connect), `ProcessError` (exit_code, stderr), `CLIJSONDecodeError` (line, original error). | `CLINotFoundError`; `CLIConnectionError`; `ProcessError`; `CLIJSONDecodeError` | PARTIAL | llm.py:182-211 (`LLMError` for connection failures and HTTP errors, with status and body) | NO | |
| SDK-32-158 | `ResultError` carries subtype, errors, result, api_error_status, terminal_reason, session_id and the raw data, so code branches on the reason without parsing text; it subclasses ProcessError. | `ResultError` | MISSING | api.py:153-165 (only text: "(no final answer; see receipt)") | ADOPT | Same fix as SDK-32-138. |
| SDK-32-159 | To classify a failure check `stop_reason` first (refusal), then `terminal_reason` (api_error, max_turns), then `subtype`; a hit limit you set gives an `error_*` subtype. | `ResultError` | MISSING | as SDK-32-158 | CHECK | |
| SDK-32-160 | Python hook events: PreToolUse, PostToolUse, PostToolUseFailure, UserPromptSubmit, Stop, SubagentStop, PreCompact, Notification, SubagentStart, PermissionRequest. TypeScript supports more events than Python. | `HookEvent` | PARTIAL | hooks.py:355-361 (PreToolUse, PostToolUse, Stop, SubagentStop only); orchestrator.py:320-364 | CHECK | Missing: PostToolUseFailure, UserPromptSubmit, PreCompact, Notification, SubagentStart, PermissionRequest (also SessionStart/SessionEnd, which only TS has). |
| SDK-32-161 | A hook callback gets the typed input (by `hook_event_name`), the `tool_use_id` for tool hooks, and a context. | `HookCallback` | PARTIAL | hooks.py:409-414 (stdin JSON: session_id, transcript_path, cwd, hook_event_name, tool_name, tool_input / tool_response) | CHECK | No `tool_use_id` in the payload (orchestrator.py:325,340 pass only name and input). |
| SDK-32-162 | `HookMatcher.matcher` is a tool name or pattern (e.g. "Bash", "Write\|Edit"); None matches all. | `HookMatcher` | SAME | hooks.py:373-381 (`re.fullmatch`; "" or "*" match all) | NO | |
| SDK-32-163 | Hook timeout default is 600 s for most events and 30 s for UserPromptSubmit. | `HookMatcher` | DIFFERENT | hooks.py:417 (`timeout` default 60 s) | CHECK | Harness default is 10x shorter; a slow test-running hook gets killed at 60 s. |
| SDK-32-164 | Every hook input has session_id, transcript_path, cwd and optional permission_mode. | `BaseHookInput` | PARTIAL | hooks.py:409-410 (no permission_mode) | NO | |
| SDK-32-165 | PreToolUse/PostToolUse inputs carry tool_name, tool_input, tool_use_id, and agent_id/agent_type when fired inside a subagent; PostToolUse adds tool_response. | `PreToolUseHookInput`; `PostToolUseHookInput` | PARTIAL | orchestrator.py:325 (`tool_input`), orchestrator.py:340 (`tool_response`); hooks.py:409 (session_id is the subagent's own id, no agent_type) | NO | |
| SDK-32-166 | PostToolUseFailure fires when a tool fails, with `error` and `is_interrupt` (abort vs a tool-reported error); cancelling a running tool with `interrupt()` does not fire it (the result carries the interruption message). | `PostToolUseFailureHookInput` | MISSING | orchestrator.py:642 (PostToolUse fires for every result, error text included) | NO | |
| SDK-32-167 | UserPromptSubmit carries the submitted `prompt`. | `UserPromptSubmitHookInput` | MISSING | orchestrator.py:214-227 (built-in `hooks.on_user_message` pushback check only, no command hook) | CHECK | Useful for a local prompt-screening hook (PII is already in gates.py). |
| SDK-32-168 | Stop carries `stop_hook_active` (True when already continuing because of a stop hook, to avoid loops). | `StopHookInput` | SAME | orchestrator.py:356 (`stop_hook_active=self._stop_blocks > 0`), orchestrator.py:42,354 (cap 8 blocks) | NO | |
| SDK-32-169 | SubagentStop adds agent_id, agent_transcript_path, agent_type. | `SubagentStopHookInput` | PARTIAL | orchestrator.py:353-356 (event chosen by depth; session_id/transcript_path are the subagent's; no agent_type) | NO | |
| SDK-32-170 | PreCompact carries `trigger` (manual or auto) and `custom_instructions`. | `PreCompactHookInput` | MISSING | orchestrator.py:483-492 (compaction runs with no hook) | NO | |
| SDK-32-171 | Notification carries message, optional title, notification_type. | `NotificationHookInput` | MISSING | - | NO | UI notifications live in the arcnave UI. |
| SDK-32-172 | SubagentStart carries agent_id and agent_type; its output can add context. | `SubagentStartHookInput` | MISSING | subagents.py:51-77 (no hook) | NO | |
| SDK-32-173 | PermissionRequest lets a hook decide a permission programmatically (tool_name, tool_input, permission_suggestions, agent ids); output `decision` dict. | `PermissionRequestHookInput` | MISSING | approvals.py:90-111 (UI or env mode only) | NO | |
| SDK-32-174 | Sync hook output: `continue` (default True; False stops with `stopReason`), `suppressOutput`, `decision: "block"`, `systemMessage` (warning for the user), `reason` (feedback for Claude). In Python write `continue_`. | `SyncHookJSONOutput` | PARTIAL | hooks.py:431-438 (`decision: block` + `reason`, `additionalContext` read; `continue`, `stopReason`, `systemMessage`, `suppressOutput` ignored) | CHECK | `continue: false` (stop the whole run from a hook) is the documented emergency brake. |
| SDK-32-175 | PreToolUse output: `permissionDecision` allow / deny / ask / defer, `permissionDecisionReason`, `updatedInput`, `additionalContext`. | `HookSpecificOutput` | PARTIAL | hooks.py:432-438 (only "deny" and additionalContext) | CHECK | No "allow" (skip the approval prompt), "ask" (force one), or `updatedInput`. |
| SDK-32-176 | PostToolUse output: `additionalContext`, `updatedToolOutput` (replaces the tool result; works for all tools), `updatedMCPToolOutput` (MCP only). | `HookSpecificOutput` | PARTIAL | orchestrator.py:336-348 (block reason and context become notes; result cannot be replaced) | NO | |
| SDK-32-177 | PostToolUseFailure, UserPromptSubmit, Notification and SubagentStart outputs can add `additionalContext`; PermissionRequest returns a `decision`. | `HookSpecificOutput` | MISSING | as SDK-32-160 | NO | |
| SDK-32-178 | Async hook output `{"async": true, "asyncTimeout": ms}` defers the hook so it runs without blocking (Python: `async_`). | `AsyncHookJSONOutput` | MISSING | hooks.py:416-418 (each command awaited in turn) | NO | |
| SDK-32-179 | Matchers can target one tool (a Bash guard) while another hook with no matcher logs every tool; each matcher may set its own timeout. | Hook Usage Example | SAME | hooks.py:383-391,417 (per-entry matcher, per-command timeout) | NO | |
| SDK-32-180 | Built-in tool outputs are what `UserMessage.tool_use_result` holds; keys are exactly as Claude Code emits them; "present when" keys are omitted when they do not apply. | Tool Input/Output Types | N/A | - | NO | Structured result payloads for SDK hosts; harness tools return text (tools/__init__.py:4-5). |
| SDK-32-181 | `Agent` tool (old name `Task` still accepted; the init SystemMessage still lists it as `Task`): input description (3-5 words), prompt, subagent_type, model, effort, run_in_background, name, isolation (worktree/remote); `team_name` and `mode` deprecated and ignored (inheritance rules decide the subagent's permission mode). | Agent | PARTIAL | subagents.py:139-144 (kind, task, output_file, effort light/standard, resume) | NO | No short description field, no isolation option (subagents share /work, subagents.py:61). |
| SDK-32-182 | When `run_in_background` is left out, a main-agent Agent call runs the new agent in the background (`status: "async_launched"`), while a call from a subagent waits (unless the definition sets `background` or fork mode is off with `CLAUDE_CODE_FORK_SUBAGENT=0`); before Python SDK v0.2.169 nested agents also defaulted to background. | Agent | DIFFERENT | subagents.py:94-109 (always blocking); subagents.py:53-55 (subagents cannot spawn subagents: max depth 2) | CHECK | Claude's current default is background from the main agent. Adopting it needs task notifications (SDK-32-153) and a free GPU slot; not proven for one local 27B. |
| SDK-32-183 | Completed Agent output: agentId, agentType, content blocks, resolvedModel, modelsUsed, totalToolUseCount, totalDurationMs, totalTokens (final request only), usage, toolStats (reads, searches, bash, edits, lines added/removed), prompt, worktreePath/Branch. | Agent | PARTIAL | subagents.py:83-91 (steps, output-file status, first 1,500 chars of the final text; PARTIAL marker and resume handle) | NO | |
| SDK-32-184 | Background launch output: agentId, description, prompt, `outputFile`, `canReadOutputFile`; remote launch output: taskId, sessionUrl, outputFile. | Agent | N/A | - | NO | No background or remote agents. |
| SDK-32-185 | `resolvedModel` can differ from the requested model when `availableModels` or another override applies; `modelsUsed` set only when the model changed mid-run; `usage`/`totalTokens` come from the final API request, not the whole run. | Agent | N/A | - | NO | One model. |
| SDK-32-186 | AskUserQuestion: 1-4 questions; `header` chip max 12 chars; 2-4 options each with a 1-5 word label, description, optional preview; `multiSelect`; multi-select answers are comma-joined labels. | AskUserQuestion | SAME | tools/user.py:19 (MAX_QUESTIONS 4), tools/user.py:72-89 (2-4 options, header max 12 chars, multi_select, no "Other" option needed) | NO | No option preview. |
| SDK-32-187 | The user may type a free-form reply instead of answering; Claude then gets "The user responded: ..." instead of the answer list. | AskUserQuestion | SAME | tools/user.py:120-121,130 ("[user answered in their own words]") | NO | |
| SDK-32-188 | `afkTimeoutMs` is set when the dialog auto-resolved after user inactivity. | AskUserQuestion | SAME | approvals.py:59,130-132 (600 s timeout → None); tools/user.py:21,118 (NO_ANSWER: proceed with a stated assumption) | NO | |
| SDK-32-189 | Bash input: command, timeout (ms; foreground capped at 600000 by default, higher values clamped), description (5-10 words), run_in_background; with background (v2.1.285+) timeout is the background time limit, default 1800000, capped at 7200000 unless raised. | Bash | PARTIAL | tools/shell.py:29-36,42-44 (timeout_s default 120, max 600; still running at the timeout → moved to the background; poll wait max 300 s); orchestrator.py:407-412 (jobs killed at run end) | NO | Foreground cap SAME (600 s). No background time limit of its own (bounded by the run); no description field. |
| SDK-32-190 | Bash output: stdout (stdout and stderr merged in one interleaved stream), stderr (only notices the tool adds), interrupted, isImage, backgroundTaskId. | Bash | PARTIAL | tools/shell.py:99-117 (separate stdout and stderr captures, stderr capped at a quarter) | NO | Interleaving order is lost when stderr is separate; minor. |
| SDK-32-191 | Monitor runs a background source (a command: one event per stdout line, exit ends it; or a WebSocket: one event per text frame) and delivers events without polling; exactly one source; same permission rules as Bash, WebSocket asks separately; `timeout_ms` default 300000, max 3600000, effective at most 1800000. | Monitor | MISSING | fixes.py:263-357 (background jobs must be polled) | NO | Needs task notifications (SDK-32-153). |
| SDK-32-192 | Edit input: absolute file_path, old_string, new_string, replace_all (default False); output carries a structured patch, the original file, `userModified`, `replaceAll`, optional git diff. | Edit | SAME | tools/fs.py:316-369 (old/new/replace_all default False; refused when `old` is not unique unless replace_all; read-before-edit check, tools/fs.py:328-335) | NO | Result is a one-line summary, no patch. |
| SDK-32-193 | Read input: absolute file_path, offset, limit. Output types: text (content, numLines, startLine, totalLines, `truncatedByTokenCap` when a whole-file read hit the cap and only the first page is returned), image (base64, mime jpeg/png/gif/webp, sizes), notebook (cells), pdf (base64), parts (pages extracted as images to a directory). | Read | SAME | tools/fs.py:35-36 (256 KB whole-file limit, 2,000 lines per ranged read), tools/fs.py:240-276 (offset past end, PARTIAL view with offset to continue), tools/fs.py:146 (PDF/images through read_media), config.py:178-180 (page images, 20 pages per call) | NO | No notebook type. |
| SDK-32-194 | Read returns `file_unchanged` (content not repeated) when the file has not changed since Claude last read it in this session; `source: "seeded"` when the earlier copy came from CLAUDE.md or memory loaded at start. | Read | MISSING | tools/fs.py:206-276 (every read returns the content again) | CHECK | Saves context when the model re-reads a file it already has; the harness clears old tool results (context.py), so "unchanged" must only be returned while the earlier copy is still in context (context.py:189,217). |
| SDK-32-195 | Write input: absolute file_path, content; output `type` create or update, structured patch, original file (None when new or too large), optional git diff. | Write | SAME | tools/fs.py:285-300 (create or replace; replacing needs a whole-file read first; U+FFFD refused) | NO | |
| SDK-32-196 | Glob input: pattern, path (default cwd); output has `truncated` at the 100-file limit, plus totalMatches/countIsComplete. | Glob | SAME | tools/fs.py:496-519 (newest first, at most 100, "[100 of N shown; narrow the pattern]") | NO | No `path` argument; patterns are relative to /work. |
| SDK-32-197 | Grep input: pattern, path, glob, type, output_mode (content / files_with_matches / count), -i, -n, -B, -A, -C/context, -o, head_limit, offset, multiline; output reports totals before head_limit/offset and the applied limit/offset. | Grep | PARTIAL | tools/fs.py:376,392-411 (pattern, path, glob, output_mode default files_with_matches, -i, -A/-B/-C, head_limit default 100, offset) | NO | No `type`, `-o` or `multiline`. |
| SDK-32-198 | NotebookEdit: notebook_path, cell_id, new_source, cell_type code/markdown, edit_mode replace/insert/delete. | NotebookEdit | MISSING | - | NO | Not a harness use case (notebooks via python in bash). |
| SDK-32-199 | WebFetch input: url, prompt, offset (chars to skip, SDK 0.2.164+); output: bytes, code, codeText, result (prompt applied to the content), durationMs, url. | WebFetch | SAME | tools/web.py:383-396 (url, prompt, offset; 100,000 chars per call; http upgraded; cross-host redirect returned not followed; 15-min cache) | NO | |
| SDK-32-200 | WebSearch input: query, allowed_domains, blocked_domains; output: results with title/url and duration. | WebSearch | DIFFERENT | config.py:220-224 (`search_enabled` False, "No web_search: the owner keeps the existing Web toggle") | OWNER | web_search dropped by the owner. |
| SDK-32-201 | TodoWrite input: todos with content, status (pending / in_progress / completed), activeForm; output: old and new lists. | TodoWrite | SAME | tools/todo.py:21-46 (whole list each time, content + status, one in_progress, at most 30 items, `todo` event to the UI) | NO | No activeForm. |
| SDK-32-202 | TodoWrite/TaskCreate/TaskGet/TaskUpdate/TaskList are on by default only for Opus 4.7, Sonnet 4.6, Haiku 4.5 and earlier; other models need an opt-in; Task tools replace TodoWrite unless `CLAUDE_CODE_ENABLE_TASKS=0` (Claude Code v2.1.268+). | TodoWrite | N/A | - | NO | Claude model gating. |
| SDK-32-203 | Task tools: TaskCreate (subject, description, activeForm, metadata → id), TaskUpdate (status incl. deleted, addBlocks/addBlockedBy, owner, metadata → updatedFields, statusChange), TaskGet (task with blocks/blockedBy or None), TaskList (id, subject, status, owner, blockedBy). | TaskCreate; TaskUpdate; TaskGet; TaskList | MISSING | tools/todo.py (flat list only) | NO | Dependency-tracked tasks are for multi-agent teams. |
| SDK-32-204 | TaskOutput (alias BashOutput) was removed in Claude Code v2.1.277; read a background task's output file with Read; deny rules naming it are ignored silently. | TaskOutput | SAME | tools/shell.py:66-67 (job output files under /spill/<session>/jobs/, readable with read) | NO | Harness also keeps `poll`. |
| SDK-32-205 | TaskStop (aliases KillShell, KillBash): task_id (shell_id deprecated); output: message, task_id, task_type, command. | TaskStop | SAME | tools/shell.py:35 (`kill` = job id) | NO | |
| SDK-32-206 | ExitPlanMode: the agent submits a plan for the user's approval; output says whether the user edited it, whether it went to a team lead, where it was saved. | ExitPlanMode | MISSING | orchestrator.py:438-445 (plan_preview shows a plan, no approval step); config.ui.yaml efforts `plan_preview: false` | NO | No plan mode in the UI by design (config.ui.yaml header comment). |
| SDK-32-207 | ListMcpResources (optional server filter; result is a list) and ReadMcpResource (server, uri → contents with text or `blobSavedTo`, error). | ListMcpResources; ReadMcpResource | N/A | - | NO | No MCP. |
| SDK-32-208 | A continuous chat keeps one client connected across turns so earlier messages are remembered; "new" disconnects and reconnects for a fresh session; "interrupt" stops the current task. | Build a continuous conversation interface | SAME | api.py:96-106,131 (session kept), api.py:340-346 (stop) | NO | New chat = new session id from the UI. |
| SDK-32-209 | Error handling order: catch ResultError before ProcessError; for ResultError check `stop_reason == "refusal"`, then `terminal_reason == "api_error"`, else report terminal_reason or subtype. | Error handling | MISSING | api.py:153-165 | CHECK | Depends on SDK-32-138. |
| SDK-32-210 | SandboxSettings: `enabled` default False; `autoAllowBashIfSandboxed` default True (sandboxed bash needs no approval). | `SandboxSettings` | SAME | config.py:46-48 (bwrap on by default); approvals.py:66-88 (bash asks only for delete/send/network categories) | NO | Harness sandbox is always on. |
| SDK-32-211 | `excludedCommands` (default []) run outside the sandbox automatically (e.g. `docker *`); `allowUnsandboxedCommands` (default True) lets the model set `dangerouslyDisableSandbox`, which goes through permissions. | `SandboxSettings` | DIFFERENT | sandbox.py:115-135 (every command runs in bwrap; no escape option) | NO | Stricter by design. |
| SDK-32-212 | `network` and `ignoreViolations` sub-configs; `enableWeakerNestedSandbox` default False (weaker nested sandbox for compatibility, e.g. inside Docker). | `SandboxSettings` | PARTIAL | config.py:46 (`unshare` backend as the fallback when bwrap is not usable), sandbox.py:85 | NO | |
| SDK-32-213 | On Linux the sandbox needs bubblewrap and socat; in Python, `enabled` True with a sandbox that cannot start runs commands unsandboxed with a stderr warning (TypeScript defaults `failIfUnavailable` to true); set `failIfUnavailable: True` to stop instead, which yields `error_during_execution` with the reason in `errors`. | `SandboxSettings` | SAME | config.py:47 (`fail_closed` True), sandbox.py:282-284 (self-test failure raises SandboxUnavailable), api.py:107-108 (HTTP 503) | NO | Harness = fail-closed (TS default). |
| SDK-32-214 | `filesystem.denyWrite` (absolute paths) blocks sandboxed writes to those paths, e.g. a project `.env`. | `SandboxSettings` | PARTIAL | sandbox.py:120,125 (only /work is writable; system dirs are read-only binds) | NO | No deny list inside /work. |
| SDK-32-215 | Unix socket access (`allowUnixSockets`) can reach services outside the sandbox; allowing `/var/run/docker.sock` is full host access. Allow only what is strictly needed. | Example usage | SAME | netproxy.py:1-6 (only the proxy's own socket folder is mounted into the sandbox) | NO | |
| SDK-32-216 | Network config applies to sandboxed Bash only, not to WebFetch (WebFetch uses permission rules). | `SandboxNetworkConfig` | SAME | tools/web.py:383-396 (web_fetch runs in the harness outside the sandbox, gated by the Web toggle); config.py:220-221 | NO | |
| SDK-32-217 | `allowedDomains` (default []) and `deniedDomains` (default [], wins over allowed); `allowManagedDomainsOnly` works only from managed settings. | `SandboxNetworkConfig` | PARTIAL | netproxy.py:1-6 (default deny; `proxy_domains` allowlist incl. subdomains, ports 80/443), config.py:57-58; config.ui.yaml (`network: true` = full internet, owner decision 2026-10-28) | NO | No deny list. |
| SDK-32-218 | `allowAllUnixSockets` (default False; on Linux also VM sockets), `allowLocalBinding` (default False; bind local ports, e.g. dev servers), macOS-only `allowUnixSockets` and `allowMachLookup`, `httpProxyPort`/`socksProxyPort`. | `SandboxNetworkConfig` | PARTIAL | sandbox.py:122 (`--unshare-net`: loopback inside the sandbox only, so local binding works there); netproxy.py:17 (proxy at 127.0.0.1:3128) | NO | |
| SDK-32-219 | The sandbox proxy filters by requested hostname and does not inspect TLS, so domain fronting can bypass it; use a TLS-terminating proxy for stronger control. | `SandboxNetworkConfig` | SAME | netproxy.py:1-6 (hostname allowlist on CONNECT, no TLS inspection) | NO | Same known limit. |
| SDK-32-220 | `ignoreViolations.file` / `.network`: path and network patterns whose violations are ignored. | `SandboxIgnoreViolations` | N/A | - | NO | No violation reporting in bwrap mode. |
| SDK-32-221 | `dangerouslyDisableSandbox: True` requests go to the permission system (`can_use_tool`); `excludedCommands` skip the sandbox with no model involvement. Unsandboxed commands have full system access, so validate them. | Permissions Fallback for Unsandboxed Commands | DIFFERENT | sandbox.py:115-135 (no unsandboxed path) | NO | |
| SDK-32-222 | `bypassPermissions` plus `allowUnsandboxedCommands` lets the model leave the sandbox silently (except actions no mode auto-approves). | Permissions Fallback for Unsandboxed Commands | N/A | - | NO | No escape path exists. |
| SDK-32-223 | Using `can_use_tool` with `query()` needs streaming input plus a PreToolUse hook (a dummy hook returning continue keeps the stream open). | Permissions Fallback for Unsandboxed Commands | N/A | - | NO | SDK stream plumbing. |

Status counts, source 32: SAME 61, PARTIAL 65, MISSING 37, DIFFERENT 16, N/A 44 (223 rules). Verdicts: ADOPT 5, CHECK 32, OWNER 7, NO 179.
Status counts, source 31: SAME 9, PARTIAL 4, MISSING 1, N/A 5 (19 rules). Verdicts: CHECK 4, NO 15.

## Top gaps
ADOPT items with status MISSING or PARTIAL, most important first. Duplicates found by several workers are merged under one line with all their IDs. Line numbers refer to the local copy `D:\arcnave-harness` as read on 2026-10-29; the live VM copy may differ.

1. **Open API on the benchmark/systemd config** (SDK-28-36). config.yaml binds `0.0.0.0` (config.py:260) with an empty `api_token` (config.py:263; api.py:463-464). Anyone who can reach :8080 can drive a shell-capable agent and read every trajectory. config.ui.yaml binds 127.0.0.1, so the UI deployment is not affected. Fix: default to loopback, or refuse a non-loopback host without a token.
2. **The sandbox can read all users' data under /opt** (SDK-29-10, SDK-29-28, SDK-29-45). bwrap binds `/opt` read-only (sandbox.py:128), and the systemd install keeps the harness and its data under `/opt/arcnave-harness`.
3. **The harness runs as root** (SDK-29-27, SDK-22-54, SDK-07-50). The unit has no `User=`. Claude refuses bypass mode as root. Fix: run as a non-root user and refuse auto_allow as root.
4. **session_id path traversal** (SDK-09-24, SDK-32-56). The body or `x-session` id goes raw into file paths (api.py:89; trajectory.py:19; orchestrator.py:157). Fix: validate the id like `_manifest` does (api.py:234).
5. **Stop and errors end the stream badly** (SDK-32-44, SDK-32-143, SDK-13-12, SDK-07-75, SDK-07-77).
   - A cancelled run emits no `final`/`receipt` (orchestrator.py:238-240), and the chat stream waits for them (api.py:133-151).
   - On an error, `await run_task` re-raises, so there is no stop chunk and no `[DONE]` (api.py:151).
   - Fix: emit `final` + `receipt` with `stopped_by: "cancelled"`, and always close the stream.
6. **The client never learns how a run ended** (SDK-07-18, SDK-07-21, SDK-07-36, SDK-07-82, SDK-05-18, SDK-32-138, SDK-32-158, SDK-31-7).
   - `stopped_by`, the vLLM `finish_reason` and token usage stay internal.
   - The reply always says `finish_reason: "stop"` (api.py:157, 187), and the `arcnave` block leaves out the status (api.py:164).
7. **Session id and metadata are missing on streaming replies** (SDK-09-17, SDK-07-72, SDK-07-03, SDK-31-14). The id exists only in the non-stream `arcnave` block (api.py:164). The `session_start` event fires before the stream subscribes (orchestrator.py:152; api.py:133, replay=False).
8. **Look-alike harness markers in untrusted text are not neutralised** (SDK-18-41, SDK-18-42, SDK-18-44, SDK-18-45).
   - SYSTEM tells the model to follow `[Harness note]`, `[Attached]` and similar blocks (prompts.py:44-45).
   - Tool results and subagent reports are not escaped (subagents.py:79-91), and gates.py:31-40 does not cover these tags.
9. **Two runs can share one session** (SDK-10-15, SDK-11-05). A second message during a run starts a second loop on the same Orchestrator (api.py:129-160). Fix: queue per session or return 409, and write state atomically.
10. **A truncated stream is taken as a finished reply** (SDK-13-13). A stream with no `finish_reason` (dropped connection) is accepted (llm.py:266-268, 315-318; orchestrator.py:503-515).
11. **State is saved only at the end of a run, and save errors are silent** (SDK-10-08, SDK-12-05, SDK-10-28, SDK-28-32). Saves happen only on finish, cancel or error (orchestrator.py:239, 247, 252), and `save_state` swallows errors (orchestrator.py:170-171). A crash mid-run loses that message's work and any open approval.
12. **A PreToolUse hook that times out fails open** (SDK-23-57). The tool runs anyway (hooks.py:399-400, 439-440); Claude blocks it.
13. **No critical paths, protected paths or hard deny rules** (SDK-22-04, SDK-22-11, SDK-22-16, SDK-22-31, SDK-22-55, SDK-22-49, SDK-22-05, SDK-22-25).
    - `rm -rf /work`, `rm -rf ~` (HOME=/work) and `/work/.git` deletion are auto-approved under auto_allow (approvals.py:93-95).
    - `/work/.git` holds the rewind checkpoints and is writable.
14. **Effort changes mid-chat are ignored** (SDK-05-22). `effort` is read only when the Orchestrator is first created (api.py:90, 97-103), so a later message's effort choice has no effect. Claude switches settings mid-session. Check that the UI sends effort per message.
15. **No compaction status reaches the user** (SDK-07-63, SDK-30-291). The `compaction` event is emitted (orchestrator.py:484-486) but not forwarded on the chat stream (api.py:136-150).
16. **Token reporting is incomplete** (SDK-25-17, SDK-07-80, SDK-25-31, SDK-25-16, SDK-25-06).
    - No whole-tree total: subagents, summaries, view_pages VLM calls and web_fetch extraction are not counted.
    - An aborted (stall-cut) stream counts 0 tokens.
    - The error receipt has no token totals, and the receipt mixes per-message and per-session scopes.
    - Whether these count toward the 600K is the owner's call; reporting them is the ADOPT part.
17. **Subagent resume handles are lost** (SDK-18-62, SDK-18-60, SDK-09-21, SDK-10-13). `subagent_handles` and `subagents_used` are not saved (orchestrator.py:159-169), and a finished subagent returns no handle (subagents.py:86).
18. **Scheduled jobs are run as if a person typed them** (SDK-30-181). They use the interactive approval gate (api.py:396-404), so each approval waits 600 s and is then denied. Fix: frame the run as an assigned task with nobody present, and use deny_all.
19. **Pending approvals are not re-sent on reconnect** (SDK-30-100, SDK-30-85). The stream subscribes with replay=False (api.py:133).
20. **Denials and questions carry too little** (SDK-12-19, SDK-12-30).
    - A denial cannot carry the user's reason (orchestrator.py:589).
    - The `ask_user` schema hides option descriptions that the code already supports (tools/user.py:81, 88 vs 25-35).
21. **No "interrupted" marker after Stop** (SDK-30-139). The cut reply is not kept with a marker. Related CHECK: SDK-32-45, a tool call left with no result.
22. **Hook protocol gaps** (SDK-23-23, SDK-23-30, SDK-23-31, SDK-23-33, SDK-23-34, SDK-23-35, SDK-23-41, SDK-23-70, SDK-23-55, SDK-23-28, SDK-23-08).
    - Matchers use `re.fullmatch` (hooks.py:379).
    - Outputs other than deny are ignored.
    - The default timeout is 60 s against Claude's 600 s (hooks.py:417).
    - There is no `tool_use_id` and no PostToolUseFailure event.
23. **Idle sessions are never evicted** (SDK-28-15, SDK-28-49). `_sessions` (api.py:59, 106) and the bus history (events.py:15-23) grow for the life of the process.
24. **Todo progress is not on the chat stream, and todo triggers are missing** (SDK-27-02, SDK-27-10).
25. **Skills scanned once; sessions have no titles** (SDK-30-89, SDK-30-110, SDK-30-16, SDK-30-20, SDK-30-74).
26. **Observability and hygiene** (SDK-29-29, SDK-29-36, SDK-28-23, SDK-26-13, SDK-26-20, SDK-22-02, SDK-30-296).
    - The proxy log is not persisted.
    - Dependencies are unpinned and the vLLM image is `latest`.
    - Approval and hook durations are not recorded.
    - Trajectories do not record config or version.
    - The permission order is not written down as steps.
    - There is no 30 s progress heartbeat.

**Owner questions (not changed by us):**
- Does the 600K-per-message budget include subagent, summariser and VLM tokens? (SDK-07-37, SDK-18-74, SDK-18-75, SDK-25-17, SDK-30-155, SDK-32-146.)
- Claude's budget covers subagents and refuses new subagents at the cap.

**Important CHECK items (size or benefit unclear, need a test or decision):**
- **Rewind resets the whole shared workspace** (SDK-24-06, SDK-24-21): `git read-tree --reset` in workspace.py:22-24, 46-50. Data-loss risk; treat as first among the CHECKs.
- **Sessions are not scoped to the caller** (SDK-09-26, SDK-28-42).
- **Messages cannot reach a running run** (SDK-30-146, SDK-07-16); Stop and resend is the only way.
- **No project instruction file** (CLAUDE.md / AGENTS.md / rules) (SDK-07-56, SDK-07-65, SDK-08-04, SDK-08-16, SDK-08-18, SDK-19-17, SDK-32-103). Test on Terminal-Bench first.
- **TB and eval runs use the chat SYSTEM prompt** (SDK-19-14).
- **No plan mode** (SDK-07-47, SDK-22-41, SDK-30-124). No per-session permission-mode switch (SDK-05-24). No `Bash(npm *)`-style rules (SDK-07-30).
- **Retries**: 2 against Claude's 10 (SDK-32-90, SDK-30-79).
- **Background jobs**: no completion notice (SDK-30-292, SDK-32-153), and they are killed at the end of every message (SDK-30-251).
- **Bash working directory** resets on every call (SDK-30-217). Needs a TB A/B.
- **No `file_unchanged` re-read stub** (SDK-30-254, SDK-32-194).
- **No refusal detection** (SDK-07-83, SDK-04-16, SDK-32-140).
- **No structured output** (SDK-14-*, SDK-30-56, SDK-32-62).
- **No fork** (SDK-09-09, SDK-07-73).
- **todo_write is always on**, while Claude turns task tools off on newer models (SDK-07-26, SDK-27-01, SDK-30-231).
- **Subagent effort, memory and skill preload** (SDK-07-44, SDK-18-33, SDK-18-35, SDK-18-16).
- **No manual /compact** (SDK-07-67).
- **Approval timeout** is 600 s, while Claude waits indefinitely (SDK-12-04).
- **No retention or cleanup** of trajectories and uploads (SDK-10-34, SDK-26-24).

## Linked sources not assigned
Agent SDK pages link mostly to each other; all 32 are in this cluster and are not repeated here. The pages below are outside the SDK cluster and were not read; most belong to CC1, CC2, BUILD, TOOLS, MA or GH2:
- **code.claude.com/docs/en/ (Claude Code):**
  - how-claude-code-works, features-overview (#understand-context-costs), tools-reference, model-config (adjust effort, fallback chains, aliases, default model), memory, sessions, claude-directory (cleanupPeriodDays)
  - permissions (network paths, bash rule limits, precedence, additional directories), permission-modes (critical and protected paths, auto mode), sandboxing
  - hooks (matcher patterns, JSON output, defer), hooks-guide, sub-agents, skills, output-styles, mcp
  - settings, settings-reference, env-vars, errors, headless, cli-reference, setup
  - prompt-caching (switching models), server-managed-settings, managed-settings, authentication, amazon-bedrock, claude-platform-on-aws, google-vertex-ai, microsoft-foundry
  - plugins/mods/overview, plugins/mods/api, plugins/overview, plugins/manifest-reference
  - agent-teams, workflows, monitoring-usage, security, worktrees, routines, scheduled-tasks, cross-session-messaging, commands, glossary
  - llm-gateway pages, hipaa-setup, cloud-environments, claude-code-on-the-web
  - llms.txt (index)
- **platform.claude.com:**
  - Effort and thinking: build-with-claude/effort, extended-thinking, preserved-thinking.
  - Caching, streaming and output: prompt-caching, streaming, structured-outputs, token-counting, usage-cost-api.
  - Tools and skills: agents-and-tools/tool-use/tool-runner, tool-search-tool, agent-skills overview and best-practices.
  - Products and models: cli-sdks-libraries/overview, managed-agents/overview, quickstart, self-hosted-sandboxes; about-claude/models/overview, pricing.
  - Prompting and API: the Opus 5 prompting guide, manage-claude/opentelemetry, api/messages, api/beta-headers.
  - Cookbook: the Agent SDK series (00 one-liner research agent, 04 migrating from the OpenAI Agents SDK), the skills notebook, and use-case-guides/commerce-agents.
- **GitHub (anthropics):** claude-agent-sdk-demos (hello-world, hello-world-v2), claude-agent-sdk-typescript and claude-agent-sdk-python (CHANGELOG, issues, examples/session-stores), sandbox-runtime, claude-cookbooks claude_agent_sdk/hosting.
- **Other Anthropic:** anthropic.com/engineering/claude-code-sandboxing; claude.com/blog posts a-harness-for-every-task-dynamic-workflows-in-claude-code and getting-started-with-loops; support.claude.com article 12429409; anthropic.com/legal/commercial-terms.

## Doubts
- **Local copy only.** All harness evidence comes from the local copy `D:\arcnave-harness`, read-only. Memory says the live VM runs the "Claude-rep" code, which may differ. Line numbers can drift.
- **Not run.** Nothing was executed: no harness run and no tests. Every status comes from reading code and config.
- **Read from code, not reproduced:**
  - the stream hang after Stop (SDK-32-44, SDK-13-12);
  - concurrent runs on one session (SDK-10-15);
  - the session_id path escape (SDK-09-24, SDK-32-56);
  - the ignored mid-chat effort change (SDK-05-22);
  - the zero-token count for aborted streams (SDK-25-31).
- **Not confirmed on the VM:**
  - the `/opt` bind, root user and open-API findings (SDK-29-10, SDK-29-27, SDK-28-36) come from the repo's systemd unit and config.yaml;
  - whether bwrap drops capabilities under root is unverified.
- **The chat bridge was not read.** It lives in the arcnave repo (`scripts/harness_bridge.py`, docs/16). It may already send session ids, effort per message, or handle Stop on its side (SDK-09-17, SDK-05-22, SDK-32-44).
- **Untested:**
  - whether Qwen3.8's chat template rejects a tool call with no result (SDK-32-45);
  - whether the model follows look-alike `[Harness note]` text (SDK-18-42).
- **Facts taken from the pages without checking a running build:** version floors and defaults such as CC v2.1.217 for subagent budget enforcement, v2.1.268 task-tool defaults and the 600 s hook timeout.
- **Not on the assigned pages.** The exact critical-path, protected-path and hook matcher rules are defined on permission-modes.md and hooks.md, which were not assigned.
