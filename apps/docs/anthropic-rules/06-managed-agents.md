# Claude Managed Agents (platform.claude.com/docs/en/managed-agents/*)
## Checkpoint
- Done (sections in this file): 01 overview, 02 agent-setup, 03 tools, 04 tools-web-restrictions, 05 permission-policies, 06 skills, 07 memory, 08 budgets, 09 multiagent-orchestration, 10 define-outcomes, 11 dreams, 12 environments, 13 cloud-sandboxes-reference, 14 choosing-an-environment, 15 sessions, 16 session-threads, 17 session-operations, 18 events-and-streaming, 19 event-deltas, 20 session-observability, 21 secure-deployment-risks, 22 secure-deployment-monitoring, 23 secure-deployment, 24 mcp-connector, 25 vaults, 26 github, 27 files, 28 webhooks, 29 scheduled-deployments, 30 workflow-runs, 31 migration, 32 quickstart, 33 onboarding, 34 reference, 35 self-hosted-sandboxes, 36 self-hosted-sandboxes-security, 37 self-hosted-sandboxes-custom-tools, 38 self-hosted-sandboxes-memory, 39 self-hosted-sandboxes-workers, 40 self-hosted-sandboxes-reference, 41 self-hosted-sandboxes-operations, Totals, Top gaps, Linked sources not assigned, Doubts.
- In progress: none: the file is complete.
- Not started: none.
- Raw files: scratchpad inv/raw/MA/<slug>.txt (all 41 downloaded). Lean copies (first code sample per group): inv/lean_MA/.
<!-- /checkpoint -->

Agent coverage: 41 sources assigned, 41 read in full, 0 lossy, 0 failed. (The inventory said 46 pages; the platform index
`llms.txt` fetched 2026-10-29 lists exactly 41 `managed-agents/` URLs, all under its "### Managed Agents" heading. All 41
returned HTTP 200 as raw markdown.)

Method note: every page was curled in full (`raw/MA/<slug>.txt`). Each page repeats every code sample in 8-9 languages
(cURL, CLI, Python, TypeScript, C#, Go, Java, PHP, Ruby); the prose and the first sample of each `<CodeGroup>` were read,
the other language copies (same request in another SDK) were not read one by one; the prose names their only
differences (SDK field spellings such as `Configs` vs `configs`, and which SDKs lack `EnvironmentWorker`). For long tables,
the SDK alias notes in parentheses were stripped before reading, so wide cells were read in full. The identical "Availability / API support / beta headers / Data handling" footer on every page
is recorded once (MA-01).

Harness = `D:\arcnave-harness` (read-only). Line numbers are from the files as read on 2026-10-29. Short names:
`orch` = harness/orchestrator.py, `cfg` = harness/config.py, `ui.yaml` = config.ui.yaml.

Managed Agents is Anthropic's hosted version of the harness we are building, so many rules here are about a cloud API
(agents/sessions/environments as REST resources, versions, archive, webhooks, vaults). Where the rule is about API
resource bookkeeping with no agent behaviour, status is N/A with the reason "hosted REST resource". Where a rule describes
behaviour (tool limits, permission policy, compaction, budget, threads, outcomes, memory, sandbox), it is mapped to the
harness equivalent.

## 01 Claude Managed Agents overview
URL: https://platform.claude.com/docs/en/managed-agents/overview.md | fetched: 2026-10-29 | raw: inv/raw/MA/overview.txt (171 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro: Messages API vs Managed Agents table) | 3 |
| Core concepts | 1 |
| How it works | 5 |
| When to use Claude Managed Agents | 1 |
| Supported tools | 2 |
| Beta access | 4 |
| Availability (shared footer of every page) | 2 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-01-01 | Managed Agents = a pre-built, configurable harness on managed infra, for long-running and asynchronous work; the Messages API is for custom loops. | intro | SAME | orch:96 (own loop), api.py:81 | NO | We are the "custom loop" side by design. |
| MA-01-02 | The harness gives Claude file read, commands, web browsing and secure code execution in a managed environment. | intro | SAME | tools/__init__.py:10-12 (AGENT_TOOLS), sandbox.py:55 | NO | |
| MA-01-03 | The harness has built-in prompt caching and compaction "and other performance optimizations". | intro | SAME | prompts.py:3-6 (static SYSTEM for vLLM prefix cache), context.py:379 (_enforce_auto), ui.yaml:33 (auto_compact: true) | NO | |
| MA-01-04 | Four concepts: Agent (model, system prompt, tools, MCP servers, skills), Environment (where sessions run), Session (a running instance doing one task), Events (messages between app and agent). | Core concepts | PARTIAL | Agent = Orchestrator ctor orch:97-104; Session = session_id api.py:89; Events = events.py:12; Environment = sandbox config cfg:45 | NO | No MCP servers; environment is one global config, not a reusable named object. |
| MA-01-05 | Create the agent once and reference it by ID across sessions. | How it works | DIFFERENT | api.py:98-106 builds an Orchestrator per session from global settings | NO | Single-agent product; no agent registry needed. |
| MA-01-06 | Sessions reference an agent and an environment. | How it works | N/A | | NO | Hosted REST resource. |
| MA-01-07 | User messages are sent as events; Claude runs tools autonomously and streams results over SSE. | How it works | SAME | api.py:128-160 (SSE stream), events.py:53 (sse_format) | NO | |
| MA-01-08 | Event history is persisted server-side and can be fetched in full. | How it works | PARTIAL | events.py:13-23 (in-memory, last 2000 events); trajectory.py:23 (JSONL record on disk); api.py:349 session_detail | CHECK | In-memory bus loses history on restart; trajectory file is the durable copy but not served as an event list. |
| MA-01-09 | The app can steer a running agent by sending more user events, or interrupt it. | How it works | PARTIAL | api.py:340-346 (cancel = interrupt) | CHECK | No mid-run steering: a user message while a run is active is not injected into that run. |
| MA-01-10 | Fit: tasks lasting minutes to hours with many tool calls, persistent filesystem and history across interactions, scheduled cron runs. | When to use | PARTIAL | /work persists across messages prompts.py:38-39; state saved orch:159-171; queue.py:43 (run_at / every_s jobs) | NO | |
| MA-01-11 | Built-in tools: bash, file read/write/edit/glob/grep, web search and fetch (optionally allow/block-listed domains), MCP servers. | Supported tools | PARTIAL | tools/__init__.py:10-12 | OWNER | web_search dropped (owner decision); no MCP client. |
| MA-01-12 | Web search/fetch can be restricted to an allowlist or blocklist of domains. | Supported tools | PARTIAL | tools/web.py:4-5 (refuses localhost/private only); cfg:189-191 (allowlist only for check_page); netproxy.py:43 (sandbox allowlist) | CHECK | web_fetch has no domain allow/block list; see MA-04. |
| MA-01-13 | All endpoints need the `managed-agents-2026-04-01` beta header; the SDK sets it. | Beta access | N/A | | NO | Claude API header. |
| MA-01-14 | Behaviours may be refined between releases. | Beta access | N/A | | NO | |
| MA-01-15 | MCP tunnels and dreaming are a limited research preview (request access). | Beta access | N/A | | NO | |
| MA-01-16 | Stateful by design (history, sandbox state, outputs stored server-side), so not ZDR or HIPAA BAA eligible; sessions and uploaded files can be deleted via the API at any time. | Beta access / Availability | PARTIAL | trajectories + state on disk cfg:130-137; no session-delete route (api.py:439-457) | CHECK | Local-only data, but no "delete session" endpoint for the user. |
| MA-01-17 | Every page footer: beta on Claude API and Claude Platform on AWS; endpoints `/v1/agents`, `/v1/sessions`, `/v1/environments`; ZDR "Not eligible"; HIPAA "Not eligible". | Availability | N/A | | NO | Billing/compliance metadata. |

## 02 Define your agent (agent-setup)
URL: https://platform.claude.com/docs/en/managed-agents/agent-setup.md | fetched: 2026-10-29 | raw: inv/raw/MA/agent-setup.txt (896 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 2 |
| Agent configuration fields | 10 |
| Create an agent | 6 |
| Pin the inference geo | 4 |
| Update an agent | 2 |
| Update semantics | 8 |
| Agent lifecycle | 3 |
| List versions | 1 |
| Archive an agent | 1 |
| Next steps | 0 (links only) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-02-01 | An agent is a reusable, versioned config bundling model, system prompt, tools, MCP servers and skills. | intro | PARTIAL | orch:97-104 (ctor args), cfg:245-264 (Settings) | NO | Config file plays this role; no versions. |
| MA-02-02 | Field `name` is required (human-readable). | fields | N/A | | NO | Hosted REST resource. |
| MA-02-03 | Field `model` is required: an ID string or an object with `id`, `speed`, `effort`, `inference_geo`; Claude 4.5+ only. | fields | PARTIAL | cfg:28 (model), cfg:34 (default_effort), cfg:110-125 (EffortProfile) | NO | Effort maps to our effort profiles. |
| MA-02-04 | `system` defines behaviour and persona and is distinct from user messages, which describe the work. | fields | SAME | prompts.py:32-96 (static SYSTEM) vs per-message task api.py:107 | NO | |
| MA-02-05 | `tools` combines pre-built agent tools, MCP tools and custom tools. | fields | PARTIAL | tools/__init__.py:10-12 | NO | No MCP. |
| MA-02-06 | `mcp_servers` lists MCP servers for third-party capabilities. | fields | MISSING | grep "mcp" in harness/: no hits | CHECK | Offline product; only relevant if the owner wants MCP. |
| MA-02-07 | `skills` supply domain context with progressive disclosure. | fields | SAME | skills.py:1-9, tools/skill.py:1-6, prompts.py:160-166 | NO | |
| MA-02-08 | `multiagent` lets the agent hand work to other agents (subagents or dynamic workflows) and optionally consult an advisor model; with `multiagent_20261001` dynamic workflows are on unless disabled. | fields | PARTIAL | subagents.py:94-149 (run_subagent, wide_research) | CHECK | No advisor; see MA-09. |
| MA-02-09 | `description` and `metadata` (free key-value) fields. | fields | N/A | | NO | Hosted REST resource. |
| MA-02-10 | model/system/tools/mcp_servers/skills can be overridden for one session without changing the agent. | fields | PARTIAL | api.py:90 (effort per request), api.py:110-115 (web per message) | NO | Only effort and Web are per-session. |
| MA-02-11 | A `model` override replaces the whole model object, so the agent's `effort` is not carried; set effort inside the override. | fields | N/A | | NO | API detail. |
| MA-02-12 | Example coding agent uses the newest Opus with `agent_toolset_20260401`. | Create | N/A | | NO | |
| MA-02-13 | `ant apply` creates the agent from a markdown file and records the ID in `claude-lock.json`; commit the lock so the next apply updates, not duplicates. | Create | N/A | | NO | CLI tooling. |
| MA-02-14 | Response adds `id`, `type`, `version`, `created_at`, `updated_at`, `archived_at` and fills defaults (e.g. effort); `version` starts at 1 and increments on each changing update. | Create | N/A | | NO | |
| MA-02-15 | Default toolset permission policy is `always_allow` unless configured. | Create | DIFFERENT | approvals.py:226 (interactive by default), cfg:238 (require_approval_for delete/send/network) | NO | We ask for destructive bash; safer than MA default. |
| MA-02-16 | Fast mode: `{"id": ..., "speed": "fast"}` for Opus 5.5 / 5 / 4.8. | Create | N/A | | NO | Claude API speed tier. |
| MA-02-17 | Effort accepts `low`, `medium`, `high`, `xhigh`, `max` or `{"type": "high"}`. | Create | PARTIAL | cfg:120-125 (light/standard/high/ultra map to Qwen low/medium/medium/xhigh) | OWNER | Thinking budgets 6K/12K/24K are owner decisions. |
| MA-02-18 | `inference_geo` = `"us"` or `"global"`; unset follows the workspace default at serve time. | Pin geo | N/A | | NO | Cloud data residency; we run locally. |
| MA-02-19 | The geo pin is validated on save, on session create and on every turn; if the allowlist narrows, new sessions fail and running ones refuse turns; pins are never exempted. | Pin geo | N/A | | NO | |
| MA-02-20 | Geo on an unsupported model returns 400. | Pin geo | N/A | | NO | |
| MA-02-21 | In a multiagent config, all agents' geo pins must be the same or all unset; sending `model` without `inference_geo` clears it. | Pin geo | N/A | | NO | |
| MA-02-22 | Updating makes a new version only when the config changes; `version` gives optimistic concurrency (409 on mismatch), omit for last-write-wins; archived agents reject updates. | Update | N/A | | NO | Hosted REST resource. |
| MA-02-23 | `ant apply` supplies `version` itself. | Update | N/A | | NO | |
| MA-02-24 | `version` must be >= 1; mismatch = 409 even if fields already match; recommended for interactive callers, omit for declarative CI apply loops. | Update semantics | N/A | | NO | |
| MA-02-25 | Omitted fields are preserved on update. | Update semantics | N/A | | NO | |
| MA-02-26 | Scalars (model, system, name, description) are replaced; system/description clear with null; model and name cannot be cleared; same model id + omitted effort keeps effort; new model id resets effort to its default. | Update semantics | N/A | | NO | |
| MA-02-27 | Arrays (tools, mcp_servers, skills) are fully replaced; null or [] clears. | Update semantics | N/A | | NO | |
| MA-02-28 | `multiagent` with the same type merges level by level; a sent `predefined_agents` list replaces the stored one; other updates replace the block; `null` inside the block resets a setting (workflows: null turns dynamic workflows on). | Update semantics | N/A | | NO | |
| MA-02-29 | Metadata merges per key; null deletes a key. | Update semantics | N/A | | NO | |
| MA-02-30 | No-op update creates no new version. | Update semantics | N/A | | NO | |
| MA-02-31 | Agents listing this agent in `predefined_agents` keep the pinned version until they are updated. | Update semantics | N/A | | NO | |
| MA-02-32 | Lifecycle: update makes a version, list versions returns full paginated history, archive makes the agent read-only (irreversible); existing sessions keep running, new ones cannot reference it. | Agent lifecycle / List versions / Archive | DIFFERENT | config is versioned by git in the harness repo (no runtime API) | NO | Prompt/config changes are tracked by git commits, not an API. |

## 03 Tools
URL: https://platform.claude.com/docs/en/managed-agents/tools.md | fetched: 2026-10-29 | raw: inv/raw/MA/tools.txt (576 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 2 |
| Available tools | 3 |
| Configuring the toolset | 3 |
| Disabling specific tools | 1 |
| Enabling only specific tools | 1 |
| Restricting web search and web fetch | 1 |
| Config entry types in the SDKs | 1 |
| Custom tools | 4 |
| Best practices for custom tool definitions | 4 |
| Next steps | 0 (links) |
| Availability | 1 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-03-01 | Built-in tools run autonomously inside a session; the agent config decides which are available. | intro | SAME | tools/__init__.py:10-12 (AGENT_TOOLS), tools/base.py:59-61 (schemas filtered by allow + available) | NO | |
| MA-03-02 | Custom tools run in the client app and their results go back to Claude; MCP tools come through the MCP connector. | intro | PARTIAL | tools/user.py:72,138 (ask_user/confirm_action are answered by the app) | NO | No generic client-executed custom tool. |
| MA-03-03 | Toolset = bash, read, write, edit (string replacement), glob, grep (regex), web_fetch, web_search; all on by default when the toolset is included. | Available tools | PARTIAL | tools/shell.py:127, tools/fs.py:205,285,316,392,496, tools/web.py:383 | OWNER | Same core set minus web_search (owner decision). We add view_pages, load_skill, todo_write, ask_user, confirm_action, run_subagent, wide_research, check_page. |
| MA-03-04 | A tool output over 100,000 characters (about 25,000 tokens) is written to a file in the sandbox; the model gets a truncated preview plus the file path and can read the full content there. | Available tools | SAME | tools/base.py:125-156 (cap_output: spill file + head/tail + path), cfg:93 (tool_output_max_tokens 8000) | NO | Our cap is lower (8K tokens) on purpose for a 27B model; spill lives at /spill, outside /work. |
| MA-03-05 | The preview names the file path so the agent can page through it. | Available tools | SAME | tools/base.py:143-144 | NO | |
| MA-03-06 | `agent_toolset_20260401` enables the set; a `configs` array disables or overrides single tools by `name` (optional `type` with the same value). | Configuring | PARTIAL | api.py:100 (tool_allowlist=AGENT_TOOLS), tools/base.py:35 (available()) | NO | Per-tool switches exist only as code / config flags (web.fetch_enabled cfg:222, browser.python cfg:188). |
| MA-03-07 | Each config entry can set a `permission_policy` (run without confirmation, require confirmation, or evaluated by the server). | Configuring | PARTIAL | tools/base.py:32 (requires_approval flag), approvals.py:66-88 (bash classifier) | CHECK | Our policy is per bash command category, not per tool name; see MA-05. |
| MA-03-08 | Example: toolset on, web_fetch off with `{"name": "web_fetch", "enabled": false}`. | Configuring | SAME | config.yaml:34 (fetch_enabled: false for benchmarks) | NO | |
| MA-03-09 | Disable one tool with `enabled: false` in its configs entry. | Disabling | SAME | cfg:222, tools/web.py:52-53 (_available) | NO | |
| MA-03-10 | `default_config` sets the baseline; `default_config.enabled: false` plus per-tool `enabled: true` = only the listed tools. | Enabling only | SAME | subagents.py:33-37 (KIND_TOOLS lists), tools/base.py:63-68 (subset) | NO | Allowlist style. |
| MA-03-11 | Web entries also take domain lists, a fetched-content cap and a search location. | Restricting web | PARTIAL | cfg:226 (fetch_max_chars 100,000) | CHECK | See MA-04. |
| MA-03-12 | SDK types config entries as a union discriminated by `type`; `type` may be omitted (inferred from `name`); responses always include it. | SDK types | N/A | | NO | SDK typing. |
| MA-03-13 | Custom tools mirror Messages API client tools: name, description, input_schema; Claude emits a structured request, your code runs it and returns the result. | Custom tools | SAME | tools/base.py:26-42 (Tool: name, description, JSON schema) | NO | In-process; same contract. |
| MA-03-14 | A custom tool name cannot start with `mcp__` or `ant__` or equal a built-in tool name (400 error). | Custom tools | PARTIAL | tools/base.py:49-51 (register silently overwrites a same-name tool) | CHECK | A duplicate-name check at registration is cheap. |
| MA-03-15 | The agent calls custom tools during the session; the app answers the paused call. | Custom tools | SAME | approvals.py:113-136 (ask waits for the UI answer), api.py:202 (/approve) | NO | |
| MA-03-16 | Self-hosted sandboxes can serve custom tools from the sandbox worker. | Custom tools | N/A | | NO | See MA-37. |
| MA-03-17 | Give extremely detailed tool descriptions (what it does, when to use and not use, each parameter, caveats/limits); "by far the most important factor in tool performance". | Best practices | SAME | subagents.py:129-139 (run_subagent: when to use / not use), tools/web.py:383-390, tools/fs.py:175-182 | NO | |
| MA-03-18 | Consolidate related operations into fewer tools with an `action` parameter. | Best practices | SAME | tools/shell.py:128 (bash: cmd / run_in_background / poll / kill in one tool) | NO | |
| MA-03-19 | Namespace tool names by resource (`db_query`, `storage_read`) when tools span services. | Best practices | PARTIAL | tool names view_pages, load_skill, todo_write, check_page | NO | Small set; no clash today. |
| MA-03-20 | Return only high-signal fields and stable semantic identifiers (slugs/UUIDs), not opaque internal references. | Best practices | SAME | tools/base.py:91-107 (existing_path returns real names), subagents.py:89-91 (resume handle) | NO | |
| MA-03-21 | Agent toolset is beta on every model. | Availability | N/A | | NO | |

## 04 Restrict web search and web fetch domains
URL: https://platform.claude.com/docs/en/managed-agents/tools-web-restrictions.md | fetched: 2026-10-29 | raw: inv/raw/MA/tools-web-restrictions.txt (580 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro: API support, lists, note, org settings) | 5 |
| Set domain lists on an agent | 3 |
| Settings | 2 |
| When a domain is not allowed | 1 |
| Domain list rules | 2 |
| What a listed domain matches | 3 |
| Domain format | 2 |
| Path suffixes on web search domains | 2 |
| Validation errors | 3 |
| When an accepted setting is no longer valid | 1 |
| Multiagent and outcome-driven sessions | 5 |
| Change the lists mid-session | 2 |
| Differences from the Messages API tools | 1 |
| Next steps | 0 (links) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-04-01 | web_search and web_fetch each take `allowed_domains` (only these hosts) or `blocked_domains` (never these); at most 64 domains; each tool has its own list. | intro | MISSING | tools/web.py:84-99 (only localhost/private refusal) | ADOPT | A config `web.allowed_domains` / `web.blocked_domains` for web_fetch is small and proven. |
| MA-04-02 | The web tools run on Anthropic's servers, not in the sandbox; a `limited` environment's `allowed_hosts` also applies to them; `unrestricted` and self-hosted do not. | intro | SAME | tools/web.py:1-2 (web_fetch runs in the harness process, outside the sandbox) | NO | Our sandbox proxy (netproxy.py) does not cover web_fetch either. |
| MA-04-03 | An admin can disable web search or fetch org-wide; calls then return an error result and the session continues. | intro | SAME | tools/web.py:43-44 (WEB_OFF error), tools/web.py:52-53 | NO | Web toggle off = error result; the run continues. |
| MA-04-04 | Org web-search domain restrictions and the agent's lists both filter results. | intro | N/A | | NO | No search tool (owner). |
| MA-04-05 | A fetched URL must pass the org list and the per-tool list, and so must every redirect target; an excluded URL is an error result. | intro | PARTIAL | tools/web.py:6, 366-368 (cross-host redirect returned to the model, not followed) | NO | The redirect target is re-checked when the model fetches it. |
| MA-04-06 | Example: web_search limited to two sites; web_fetch blocks one host; `user_location`; `max_content_tokens: 50000`. | Set lists | PARTIAL | cfg:226 | NO | |
| MA-04-07 | Session create/update fails (400) if an enabled web tool's `allowed_domains` has an entry outside the environment's `allowed_hosts`. | Set lists | N/A | | NO | API validation. |
| MA-04-08 | At runtime a web_fetch host not matched by `allowed_hosts` returns `url_not_allowed`; search omits such results. Tool entries cover subdomains; `allowed_hosts` entries match one exact host unless they start with `*.`. | Set lists | PARTIAL | netproxy.py:43-46 (host_allowed, subdomains match) | NO | |
| MA-04-09 | Web entries accept `enabled`, `permission_policy`, `allowed_domains`, `blocked_domains`, `max_content_tokens` (web_fetch, positive integer), `user_location` (web_search). | Settings | PARTIAL | cfg:222-228 (fetch_enabled, fetch_max_chars, fetch_timeout_s, fetch_cache_ttl_s) | NO | |
| MA-04-10 | `max_content_tokens` caps fetched content in context. | Settings | SAME | cfg:226 (100,000 chars per call, offset to continue), tools/web.py:415 | NO | |
| MA-04-11 | A disallowed web_fetch URL returns `agent.tool_result` with `is_error: true` and code `url_not_allowed`. | Not allowed | PARTIAL | tools/web.py:84-86 ("[error] web_fetch cannot fetch ...") | NO | Our convention is an "[error]" text prefix, no structured flag. |
| MA-04-12 | One list per entry, never both. | Domain list rules | MISSING | | ADOPT | With MA-04-01. |
| MA-04-13 | 1-64 domains per list, each 1-255 chars; no empty lists (omit or null); no duplicates; `www.example.com` and `example.com` are different. | Domain list rules | MISSING | | ADOPT | With MA-04-01. |
| MA-04-14 | A listed domain matches itself and all subdomains, not its parent or siblings. | What matches | SAME | netproxy.py:43-46 | NO | Reuse for web_fetch. |
| MA-04-15 | A leading `www.` is an ordinary subdomain; list the bare domain to cover both. | What matches | SAME | netproxy.py:43-46 | NO | |
| MA-04-16 | Hostnames compare case-insensitively. | What matches | SAME | tools/web.py:354 (`.lower()`) | NO | |
| MA-04-17 | Domains are plain ASCII hostnames (letters, digits, hyphen, underscore, dot; one trailing `/` ignored); no scheme, port, wildcard, path on web_fetch, IP in any form (e.g. `127.1`), bare TLD/registry suffix, single-label name, or non-ASCII (use `xn--`). | Domain format | PARTIAL | tools/web.py:84 (refuses dotless hosts and private IPs) | ADOPT | Use as the validation rules of a web_fetch domain list. |
| MA-04-18 | Also rejected: credentials or whitespace in a domain, labels starting/ending with `-`, `localhost`, and hosts ending `.localhost`, `.local`, `.internal`, `.localdomain`, `.invalid`. | Domain format | PARTIAL | tools/web.py:84 (localhost, .localhost, dotless) | ADOPT | Add `.local`, `.internal`, `.localdomain`, `.invalid` to web_fetch's refused suffixes. |
| MA-04-19 | web_search domains may carry a path suffix (no spaces, `?`, `#`, `$ , | ^ !`). | Path suffixes | N/A | | NO | No web_search (owner). |
| MA-04-20 | Prefer plain hostnames for search too: paths are matched as URL patterns. | Path suffixes | N/A | | NO | |
| MA-04-21 | Validation runs on agent and session create/update; violations = 400 `invalid_request_error` with fixed messages (both lists set; empty list "ambiguous"; bad domain named by list and zero-based index). | Validation errors | MISSING | cfg:336-346 (load_settings does no validation) | CHECK | Fail fast at config load once a list exists. |
| MA-04-22 | Also rejected: an allowed domain Anthropic's crawler may not access; unsupported `user_location.country`; non-IANA timezone. | Validation errors | N/A | | NO | Provider-specific. |
| MA-04-23 | In `limited` networking, allowed_domains are checked against allowed_hosts on session create/update. | Validation errors | N/A | | NO | |
| MA-04-24 | A setting that became invalid is caught when the tool first initializes: `session.error`, back to `idle` without retry; fix session tools, update the agent, send a new user.message. | No longer valid | PARTIAL | tools/base.py:87-88 (tool failure becomes text; loop never crashes) | NO | |
| MA-04-25 | In multiagent sessions all applicable lists are enforced at once: the thread agent's own, any calling agent's, and the session agent's current lists. | Multiagent | SAME | subagents.py:44-48 (subagent gets web_fetch only if the parent's message has Web on) | NO | One global web setting, so subagents can never widen it. |
| MA-04-26 | allowed lists intersect; blocked lists add up; `max_content_tokens`/`user_location` are not combined (own, else caller's, else session agent's). | Multiagent | N/A | | NO | Only relevant with per-agent lists. |
| MA-04-27 | A listed agent can narrow but never widen what a tool reaches; `{"type":"self"}` follows the session agent. | Multiagent | SAME | subagents.py:44-48, 68-69 (web flag copied from parent) | NO | |
| MA-04-28 | If combined allowed lists share no domain, the tool stays listed but every call fails with `url_not_allowed` "no domain is permitted", and the tool description says so. | Multiagent | N/A | | NO | |
| MA-04-29 | The outcome grader runs without web_search and web_fetch, whatever the settings. | Multiagent | PARTIAL | subagents.py:34 (READ_ONLY_TOOLS: read/grep/glob/view_pages/load_skill), subagents.py:44-48 (web_fetch added to every kind when Web is on) | CHECK | Our read-only checker gets web_fetch when Web is on; MA's grader never does. |
| MA-04-30 | Lists can be changed on an idle session by updating its tools; they apply for the rest of the session. | Mid-session | SAME | api.py:110-115 (Web set per message) | NO | |
| MA-04-31 | In multiagent sessions threads apply new lists from their next turn; a predefined subagent keeps its own lists from session creation. | Mid-session | N/A | | NO | |
| MA-04-32 | Differences from Messages API server tools: 64-domain cap, no web_fetch paths, ASCII only, no `max_uses`, `citations`, `cache_control` on the toolset. | Differences | N/A | | NO | |

## 05 Permission policies
URL: https://platform.claude.com/docs/en/managed-agents/permission-policies.md | fetched: 2026-10-29 | raw: inv/raw/MA/permission-policies.txt (1361 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 2 |
| Permission policy types | 4 |
| Set a policy for a toolset | 1 |
| Agent toolset permissions | 2 |
| MCP toolset permissions | 2 |
| Override an individual tool policy | 2 |
| Let the server evaluate each call with `auto` | 7 |
| See how each call was evaluated | 6 |
| Respond to confirmation requests | 7 |
| Custom tools | 1 |
| Next steps | 0 (links) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-05-01 | Permission policies decide whether server-run tools (agent toolset, MCP toolset) run automatically, wait for approval, or are evaluated per call. | intro | SAME | approvals.py:1-7 (modes), orch:581-591 (check before every tool) | NO | |
| MA-05-02 | Custom tools are run by the app and not governed by policies. | intro / Custom tools | SAME | tools/user.py:138 (confirm_action is the app's own prompt) | NO | |
| MA-05-03 | `always_allow`: runs with no confirmation. | Policy types | SAME | approvals.py:93-95 (auto_allow mode) | NO | Dev/eval only in our harness. |
| MA-05-04 | `always_ask`: the session pauses and waits for approval before running. | Policy types | SAME | approvals.py:90-111 (confirm emits approval_request and waits) | NO | |
| MA-05-05 | `auto`: the server evaluates each call and runs it, denies it, or pauses for approval. | Policy types | PARTIAL | approvals.py:66-88 (regex classifier: destructive / delete / send / network -> ask; else run) | CHECK | We have run-or-ask from a regex; no "deny outright" outcome and no model-based evaluation. |
| MA-05-06 | Defaults: agent toolset `always_allow`, MCP toolsets `always_ask`; to remove a tool entirely, disable it rather than set a policy. | Policy types | DIFFERENT | approvals.py:60 (interactive default), cfg:238 | NO | Our default asks for destructive bash; tools are removed by allowlist (tools/__init__.py:10). |
| MA-05-07 | Policies are set in the agent's tools config; running sessions keep the config they were created with; updates affect later sessions only. | Set a policy | PARTIAL | cfg:352-356 (settings loaded once per process) | NO | |
| MA-05-08 | `default_config.permission_policy` applies one policy to every tool of the toolset. | Agent toolset | PARTIAL | approvals.py:60 (one mode for the whole gate) | NO | |
| MA-05-09 | Omitting `default_config` = toolset enabled with `always_allow`. | Agent toolset | DIFFERENT | approvals.py:60 | NO | |
| MA-05-10 | MCP toolsets default to `always_ask` so tools newly added to a server never run unapproved; set `default_config.permission_policy` on the `mcp_toolset` to auto-approve a trusted server. | MCP toolset | N/A | | NO | No MCP. |
| MA-05-11 | `mcp_server_name` must match a server `name` in `mcp_servers`. | MCP toolset | N/A | | NO | |
| MA-05-12 | Per-tool override in `configs`, e.g. toolset `always_allow` but `bash` `always_ask`. | Override | PARTIAL | approvals.py:68 (only bash is classified), tools/base.py:32 (requires_approval per tool, unused by default tools) | NO | Our per-command classification inside bash is finer than per-tool. |
| MA-05-13 | MCP toolsets take the same per-tool overrides by the server's tool name. | Override | N/A | | NO | |
| MA-05-14 | `auto` considers the tool, the call input and the session content so far, so two calls to the same tool can be treated differently. | auto | PARTIAL | approvals.py:66-88 (input-based regex, no session context) | CHECK | |
| MA-05-15 | auto allow: the call runs as under always_allow. | auto | SAME | approvals.py:88 (None = no approval needed) | NO | |
| MA-05-16 | auto deny (high risk): the tool does not run; the agent gets an error result "Permission to use {tool_name} has been denied." with `is_error: true`; the session continues; the client cannot override. | auto | MISSING | | CHECK | We have no hard-deny class; everything risky is asked. A deny list (e.g. `rm -rf /`, `mkfs`) without a prompt is a design choice. |
| MA-05-17 | auto ask: no determination -> pause as under always_ask. | auto | SAME | approvals.py:90-111 | NO | |
| MA-05-18 | `{"type": "auto"}` goes in `default_config` or a `configs` entry; both toolsets accept it; no toolset uses auto by default. | auto | N/A | | NO | API shape. |
| MA-05-19 | Text in `user.message` counts as the user's intent and can lead auto to allow a call it would deny; intent is never read from tool results, fetched pages, MCP responses or messages between threads (assessed, not obeyed); some calls are high-risk whoever asks. | auto | PARTIAL | tools/web.py:13 (page text scanned for injection, passed as data), gates.py:87-104 (scan_injection, wrap_untrusted), prompts.py:44-45 (bracketed blocks from the app) | NO | Same principle in the prompt and gates; our classifier ignores intent entirely. |
| MA-05-20 | If you relay untrusted end-user input in user.message, the server treats it as your intent; put `always_ask` on tools that end user must not run unreviewed. | auto | SAME | cfg:240 (always_ask: delete_upload, send - asked even in auto_allow) | NO | |
| MA-05-21 | Warning: `auto` is not a human checkpoint; a call judged safe runs before anyone sees it and may be irreversible; use `always_ask` where a person must review. | auto | SAME | approvals.py:93-95 (always_ask actions skip auto_allow), prompts.py:75-80 (<safety>: irreversible actions need confirm_action) | NO | |
| MA-05-22 | Every `agent.tool_use` / `agent.mcp_tool_use` event carries `evaluated_permission` ("allow"/"ask"/"deny"); most carry `evaluation.type` naming the policy; under auto also the determination and a `reason_code` for ask/deny. | See evaluation | PARTIAL | approvals.py:94,97,102,110 (approval_auto / approval_request / approval_result events) | CHECK | Our tool_start event does not carry the permission outcome; it is in separate approval events and in trajectory (orch:591 denied=True). |
| MA-05-23 | Example: `rm -rf /workspace/reports` under auto = deny, reason_code `high_risk`. | See evaluation | PARTIAL | approvals.py:19 (_DESTRUCTIVE matches `rm -rf`) | NO | Ours asks instead of denying. |
| MA-05-24 | Evaluation forms: always_allow->allow; always_ask->ask; auto allow; auto ask `indeterminate`; auto deny `high_risk`; the nested type repeats the top-level value. | See evaluation | N/A | | NO | Event schema. |
| MA-05-25 | `reason_code` is for client branching and audit records, not for display to end users. | See evaluation | N/A | | NO | |
| MA-05-26 | A call to a tool not enabled in the session is denied without evaluation (`evaluated_permission: "deny"`, no `evaluation`); old events lack `evaluation` (read allow as always_allow, ask as always_ask). | See evaluation | SAME | tools/base.py:70-73 (unknown tool -> "[error] unknown tool ... Available: ...") | NO | |
| MA-05-27 | Clients must tolerate unknown `evaluation.type` / `reason_code`; custom tool events carry neither. | See evaluation | N/A | | NO | |
| MA-05-28 | On ask: the session emits the tool_use event, then `session.status_idle` with `stop_reason.type: requires_action` and the blocking `event_ids`; it waits indefinitely. | Respond | PARTIAL | approvals.py:100-108 (waits up to timeout_s=600, then denied) | NO | Timeout-deny is the safe choice for a headless box; keep. |
| MA-05-29 | A call from a workflow-run thread reaches the client on the primary stream; while other work runs the session may stay `running`; answer the tool-use event itself; it waits only until that thread/run ends; an interrupt may leave it waiting, so allow/deny it yourself. | Respond | N/A | | NO | No workflow runs. |
| MA-05-30 | Answer with `user.tool_confirmation` per blocking event (`tool_use_id`, `result` allow/deny, optional `deny_message`); several confirmations can go in one request. | Respond | PARTIAL | api.py:202-211 (/approve with request_id + approved) | ADOPT | No deny message field: the model gets a fixed text. |
| MA-05-31 | When all blocking events are resolved the session runs again; allowed tools run; denied tools do not, and the agent gets a result saying the call was rejected, including your `deny_message`. | Respond | PARTIAL | orch:589 (fixed "[denied by user] do not perform this action; choose an alternative or finish") | ADOPT | Pass the user's reason to the model (e.g. "use the staging project"); proven pattern, tiny change in api.py:202 and orch:589. |
| MA-05-32 | A confirmation for an event that is not `ask` (including auto denials) is rejected with 400. | Respond | SAME | approvals.py:138-143 (resolve returns False for unknown/done request ids) | NO | |
| MA-05-33 | `ant beta:sessions connect` answers confirmations interactively; webhooks can notify when a session pauses for input. | Respond | PARTIAL | api.py:148-149 (approval request shown in the chat stream) | NO | |
| MA-05-34 | Custom tools: the app gets `agent.custom_tool_use`, decides whether to run, and returns `user.custom_tool_result`. | Custom tools | SAME | approvals.py:113-136 (ask), tools/user.py:72 | NO | |

## 06 Skills
URL: https://platform.claude.com/docs/en/managed-agents/skills.md | fetched: 2026-10-29 | raw: inv/raw/MA/skills.txt (619 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 4 |
| Create a custom skill | 3 |
| Attach skills to an agent | 4 |
| Load skills from a GitHub repository | 9 |
| Next steps | 0 (links) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-06-01 | Skills are reusable filesystem resources (workflows, context, best practices) that make a general agent a specialist. | intro | SAME | skills.py:1-9, skills/ (chart, docx-writer, neet-solver, pdf-report, pdf-tools, pptx-deck, research, tamil-terms, xlsx-analysis) | NO | |
| MA-06-02 | Each attached skill costs some context (instructions + metadata). | intro | SAME | prompts.py:160-166 (one catalog line per skill), tools/skill.py:14-17 (load only what you need) | NO | |
| MA-06-03 | Two sources: the agent's `skills` array, or skills discovered in a mounted GitHub repo; the agent uses a skill automatically when relevant. | intro | PARTIAL | skills.py:63-90 (one global skills_dir), prompts.py:56-57 (load a matching skill before starting) | CHECK | No per-workspace (/work/.claude/skills) discovery. |
| MA-06-04 | Pre-built Anthropic skills cover pptx, xlsx, docx, pdf; custom skills are authored and uploaded. | intro | SAME | skills/pptx-deck, xlsx-analysis, docx-writer, pdf-report, pdf-tools | NO | Our own equivalents. |
| MA-06-05 | A custom skill is a directory with `SKILL.md` plus supporting files, uploaded as a zip or files; creating it returns a `skill_*` ID. | Create | SAME | skills.py:3-5 (skills/<name>/SKILL.md, scripts/, references/) | NO | Folder on disk instead of upload. |
| MA-06-06 | `display_name` is optional (<= 255 chars, need not be unique); otherwise derived from `name` in SKILL.md. | Create | SAME | skills.py:78 (name from frontmatter, else folder name) | NO | |
| MA-06-07 | Skills are versioned; `ant apply` + committed `claude-lock.json` uploads edits as a new version; bundles go to the Skills API, not the Files API. | Create | DIFFERENT | skills/ tracked by git | NO | Versioning by git. |
| MA-06-08 | A session supports up to 500 skills, deduplicated across all agents in the session. | Attach | SAME | skills.py:69-90 (whole folder loaded; 9 skills) | NO | No cap needed at 9. |
| MA-06-09 | More mounted skills = slower sandbox start; attach only what each agent needs. | Attach | PARTIAL | subagents.py:63 (subagents get the same skills registry), skills.py:101-110 (materialize copies scripts only on load) | NO | Copy happens on load, not at start. |
| MA-06-10 | Skill entry fields: `type` (`anthropic` or `custom`), `skill_id` (short name like `xlsx` or `skill_*`), `version` (pin or `latest`, default latest). | Attach | N/A | | NO | Hosted registry. |
| MA-06-11 | Example: financial-analyst agent with the `xlsx` skill plus one custom skill. | Attach | N/A | | NO | |
| MA-06-12 | When a session mounts a repo, its root `.claude/skills` is scanned at session start; each skill found becomes available with no upload or skills-array entry. | GitHub | MISSING | | CHECK | Would let users bring their own skills in /work; trust risk (MA-06-15). |
| MA-06-13 | The agent receives each discovered skill's name, description and sandbox path, and reads its `SKILL.md` (with scripts and resources) when a task matches. | GitHub | DIFFERENT | prompts.py:160-166 (name + description), tools/skill.py:27-51 (load_skill tool returns the body and lists resources) | NO | Equivalent progressive disclosure through a dedicated tool instead of read(path). Our index line has no path. |
| MA-06-14 | Discovery relies on the `read` tool; with `read` disabled, repo skills do not load. | GitHub | DIFFERENT | tools/skill.py:27 (load_skill is its own read-only tool) | NO | |
| MA-06-15 | Warning: repo skills are agent instructions, so the repo is inside the trust boundary; anyone who can commit can add or change a skill, it loads without review, and bash/web_fetch give it real reach; mount only trusted repos and review `.claude/skills`. | GitHub | SAME | skills.py:63-73 (only the admin-controlled skills_dir is read; user files are never loaded as skills) | NO | Keep that boundary if MA-06-12 is ever adopted. |
| MA-06-16 | Repo skill discovery runs in cloud sandboxes only; self-hosted sandboxes do not support GitHub repository resources. | GitHub | N/A | | NO | |
| MA-06-17 | Discovery finds exactly `.claude/skills/<skill-name>/SKILL.md`, one level deep; a bare `SKILL.md`, deeper nesting, or `skills/` outside `.claude` are not discovered. | GitHub | SAME | skills.py:73-76 (iterates skills_dir/<name>/SKILL.md one level deep) | NO | |
| MA-06-18 | A `.claude/skills` deeper in the repo is not announced but can surface when the agent reads that subtree. | GitHub | N/A | | NO | |
| MA-06-19 | Repo skills use the same SKILL.md format as uploaded skills. | GitHub | SAME | skills.py:38-56 (frontmatter name/description/metadata) | NO | |
| MA-06-20 | `mount_path` defaults to `/workspace/<repo-name>`; private repos need an `authorization_token` with access. | GitHub | N/A | | NO | See MA-26. |
| MA-06-21 | Discovered skills follow the checked-out branch/commit (or default branch); the scan runs once at session start; mid-session pushes are not picked up (start a new session). | GitHub | SAME | skills.py:63-68 (registry built once; reload() only on demand) | NO | |
| MA-06-22 | A repo skill with the same name as an attached skill (or one from another repo): both are available, each announced with its own path. | GitHub | DIFFERENT | skills.py:86 (dict by name: last one wins) | NO | One source today, so no clash. |

## 07 Using agent memory (memory stores)
URL: https://platform.claude.com/docs/en/managed-agents/memory.md | fetched: 2026-10-29 | raw: inv/raw/MA/memory.txt (1413 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro + beta-header note) | 3 |
| Overview | 4 |
| Create a memory store | 2 |
| Seed it with content (optional) | 2 |
| Attach a memory store to a session | 5 |
| How the agent accesses memory | 6 |
| View and edit memories | 1 |
| List memories | 2 |
| Read a memory | 1 |
| Create a memory | 1 |
| Update a memory | 1 |
| Safe content edits (optimistic concurrency) | 1 |
| Delete a memory | 1 |
| Audit memory changes | 4 |
| List versions / Retrieve a version | 1 |
| Redact a version | 2 |
| Manage memory stores / List stores / Archive a store | 3 |
| Best practices for memory management | 5 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-07-01 | Each session starts with fresh context by default; memory stores carry preferences, project conventions, prior mistakes and domain context across sessions. | intro | SAME | memory.py:1-9 (per-user MEMORY.md), api.py:95,101 (injected into each new session) | NO | |
| MA-07-02 | Memory store calls use beta header `agent-memory-2026-07-22`; sending it together with `managed-agents-2026-04-01` is a 400; session endpoints keep `managed-agents-2026-04-01`. | intro | N/A | | NO | API headers. |
| MA-07-03 | Listing memories returns a stable server-defined order; `path_prefix` and `depth` behave the same under either header. | intro | N/A | | NO | |
| MA-07-04 | A store is a workspace-scoped collection of text documents; attached to a session it is mounted as a directory and the agent uses its normal file tools on it. | Overview | DIFFERENT | memory.py:31-42 (one file, injected as text, memory_dir outside the sandbox), context.py:96-97 | CHECK | The agent cannot read or write memory itself; only the API (api.py:362-368) and the nightly consolidate write it. |
| MA-07-05 | A note describing each mount is added to the system prompt automatically, telling the agent where to look. | Overview | PARTIAL | prompts.py:169-172 (memory_block header) | NO | Content is injected instead of a pointer. |
| MA-07-06 | Each memory is addressed by a path and can be read/edited by API or Console (tuning, import, export). | Overview | PARTIAL | api.py:357-368 (GET/POST /memory: read, remember, forget) | NO | One file per user, not many paths. |
| MA-07-07 | Every change creates an immutable memory version (audit trail, point-in-time recovery). | Overview | PARTIAL | memory.py:1 docstring ("Git-tracked folder") | CHECK | No commit is made in memory.py itself; verify the folder is actually committed. |
| MA-07-08 | A store has `name` and `description`; the description is passed to the agent. | Create | N/A | | NO | Single store. |
| MA-07-09 | The `memstore_...` id is passed when attaching. | Create | N/A | | NO | |
| MA-07-10 | A store can be seeded with reference material before any agent runs. | Seed | SAME | api.py:362-368 (POST /memory fact) | NO | |
| MA-07-11 | One memory is capped at 100 kB (~25k tokens); a store holds at most 10,000 memories; prefer many small focused files over a few large ones. | Seed | DIFFERENT | memory.py:21 (MAX_INJECT = 2000 chars), memory.py:24 (CONSOLIDATE keeps it under 2000 chars) | NO | Tiny injected memory suits a 27B model; MA reads on demand instead. |
| MA-07-12 | Stores are attached in `resources` at session creation only; no add/remove on a running session; self-hosted environments accept only `memory_store` resources. | Attach | SAME | api.py:95,101 (memory read once when the session's Orchestrator is built) | NO | |
| MA-07-13 | Optional `instructions` (<= 4,096 chars) give session-specific guidance on how to use the store, shown with name and description. | Attach | PARTIAL | prompts.py:172 ("treat 'user claim' lines as unverified") | NO | |
| MA-07-14 | `access` defaults to `read_write`; `read_only` is supported. | Attach | DIFFERENT | | NO | The agent has no write path at all (read-only by construction). |
| MA-07-15 | Warning: with read_write, a prompt injection from untrusted input (prompts, web pages, tool output) can write malicious content that later sessions trust; use read_only for reference and shared stores. | Attach | SAME | memory.py:31-58 (no agent-facing write tool), memory.py:44-47 (session notes PII-scrubbed), memory.py:6-8,49-52 (user claims tagged, never promoted) | NO | Our design already blocks this path; keep it. |
| MA-07-16 | At most 8 stores per session; use several when owners or access rules differ (shared read-only reference, one per user/team/project, different lifecycles). | Attach | PARTIAL | memory.py:34 (one store per user) | NO | |
| MA-07-17 | Each store mounts under `/mnt/memory/<slug>` (display name lowercased, non-alphanumeric runs -> one hyphen); read the exact path from the resource's `mount_path`. | How accessed | N/A | | NO | |
| MA-07-18 | Writes under the mount persist to the store and sync across sessions sharing it; writes elsewhere under `/mnt/memory/` fail (parent mounted read-only). | How accessed | N/A | | NO | |
| MA-07-19 | The system-prompt note per mount lists display name, mount path, access mode, description and instructions. | How accessed | PARTIAL | prompts.py:169-172 | NO | |
| MA-07-20 | `access` is enforced at the filesystem level; read_write writes create versions attributed to the session. | How accessed | N/A | | NO | |
| MA-07-21 | Self-hosted: the store directory is a worker-managed local copy, reconciled after tool calls at most once per sync interval (15 s default) and at session end; other self-hosted sessions see a change only after both workers sync; paths under `/mnt/memory/` outside store dirs are not scratch (file tools refuse, shell writes never sync); read_only stores refuse write/edit and never upload. | How accessed | N/A | | NO | See MA-38. |
| MA-07-22 | Memory reads/writes appear as ordinary tool_use/tool_result events. | How accessed | N/A | | NO | |
| MA-07-23 | Manage memories via API for review workflows, correcting bad memories, seeding. | View and edit | SAME | api.py:357-368 | NO | |
| MA-07-24 | List: `path_prefix` must end with `/` and match whole segments; `depth` 0/omitted = whole subtree, 1 = immediate children, other values 400. | List | N/A | | NO | |
| MA-07-25 | Read returns full content; create does not overwrite (use update); update changes content and/or path (rename). | Read/Create/Update | N/A | | NO | |
| MA-07-26 | Safe edits: pass a `content_sha256` precondition; on mismatch re-read and retry. | Safe edits | N/A | | NO | |
| MA-07-27 | Delete a memory by id. | Delete | SAME | memory.py:54-58 (forget(needle)) | NO | |
| MA-07-28 | Every mutation makes an immutable version `memver_...`; versions belong to the store and survive memory deletion. | Audit | PARTIAL | memory.py:72-76 (session notes archived, not deleted) | NO | |
| MA-07-29 | Versions are kept 30 days, but a live memory's recent versions are always kept; export to keep longer. | Audit | N/A | | NO | |
| MA-07-30 | No restore endpoint: retrieve the old version and write its content back (or create if the memory was deleted and the version is retained). | Audit | N/A | | NO | |
| MA-07-31 | List versions newest first, filterable per memory; retrieve returns the full content. | Versions | N/A | | NO | |
| MA-07-32 | Redact scrubs content from a historical version but keeps the audit trail (leaked secrets, PII, deletion requests); the current head of a live memory cannot be redacted (write a new version or delete first). | Redact | PARTIAL | memory.py:47 (scan_pii on notes before they feed MEMORY.md), memory.py:27 (consolidate drops IDs/phones/credentials) | NO | |
| MA-07-33 | Stores support create, retrieve, update, list (archived excluded unless `include_archived`), archive (one-way, read-only, no new attach) and delete (all memories and versions). | Manage | N/A | | NO | Hosted REST resource. |
| MA-07-34 | At the 10,000-memory limit new writes fail (API and agent writes to unmapped paths); existing ones stay readable/editable. | Best practices | N/A | | NO | |
| MA-07-35 | Use focused stores (per user, shared domain knowledge, per project). | Best practices | SAME | memory.py:34 (per user) | NO | |
| MA-07-36 | Condense or prune before the store fills: delete stale memories, or run a dreaming session that writes a new consolidated output store (switch to it, then archive/delete the original). | Best practices | SAME | memory.py:60-77 (consolidate merges session notes into MEMORY.md, archives the notes), api.py:415-416 (_h_consolidate job) | NO | See MA-11 for the "new output store, never modify the input" rule. |
| MA-07-37 | When a store outgrows its scope, attach a fresh one for new content and the old one read_only. | Best practices | N/A | | NO | |
| MA-07-38 | Limit write access to sessions that really add memories, to track growth. | Best practices | SAME | memory.py (no agent write path) | NO | |

## 08 Session budgets
URL: https://platform.claude.com/docs/en/managed-agents/budgets.md | fetched: 2026-10-29 | raw: inv/raw/MA/budgets.txt (495 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 4 |
| Set a budget at session creation | 3 |
| How list cost is measured | 3 |
| When a session reaches its budget | 6 |
| Events accepted at the cap | 3 |
| Resume a session at its budget | 2 |
| Change the budget | 2 |
| Remove the budget | 2 |
| Monitor spend | 3 |
| Budgets in multiagent sessions | 3 |
| Budgets on deployments | 2 |
| Models without a list price | 2 |
| Error reference | 1 |
| (closing note: budgets vs task budgets) | 1 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-08-01 | A session budget is an optional hard spend ceiling set at session creation. | intro | DIFFERENT | cfg:67 (max_total_tokens 600,000 per message), orch:260-273 (_new_message_budget) | OWNER | Owner decision: 600K tokens per message, not dollars per session. |
| MA-08-02 | Consumption is priced continuously at public list rates ("list cost"); no new model request is issued once the cost reaches the budget. | intro | SAME | hooks.py:336-346 (add_usage: weighted tokens), hooks.py:140-152 (checked before each step) | NO | Tokens instead of dollars; cached prefix weighted 0.1 (cfg:70). |
| MA-08-03 | The request in flight when the cap is crossed still completes, so the final total can land a little past the budget. | intro | SAME | hooks.py:140-152 (check is before each step, never mid-call) | NO | |
| MA-08-04 | At its budget the session pauses and goes idle (not terminated); changing/removing the budget resumes the paused work. Deployments apply the same budget per started session. | intro | DIFFERENT | hooks.py:173-176 (budget_stop: tools removed), prompts.py:133 (BUDGET_STOP_NOTE: one last turn to write the answer) | OWNER | Our stop ends the message with an answer from what exists; the next user message starts a fresh budget (orch:260). |
| MA-08-05 | `budget` = `{"type": "limit", "max_list_cost": {"amount": "<cents>", "currency": "USD"}}`. | Set | N/A | | NO | Dollar API. |
| MA-08-06 | `amount` is whole US cents as a string with no leading zeros, > 0 (`"125"` = $1.25); decimals like `"25.00"` rejected; string avoids float rounding; USD only. | Set | N/A | | NO | |
| MA-08-07 | A budget can only be attached at creation (adding later = 400); a budgeted session's cap can be changed or removed any time. | Set | N/A | | NO | |
| MA-08-08 | List cost = model tokens at list price + web searches at $10 per 1,000 + running time at $0.08 per hour. | List cost | PARTIAL | hooks.py:336-346 (tokens), hooks.py:144-148 (wall time is a separate cap, not priced) | NO | |
| MA-08-09 | List cost is not your contracted price; billed spend can be lower than the cap. | List cost | N/A | | NO | |
| MA-08-10 | Enforcement uses the exact unrounded cost; reported figures are rounded to whole cents (up to half a cent off). | List cost | N/A | | NO | |
| MA-08-11 | The cap is enforced between model requests: before each request the consumed total is checked; once it reaches the cap every thread pauses before its next request. | Reaches budget | PARTIAL | hooks.py:140-152 | CHECK | Each subagent has its own HookState (subagents.py:62-66 new Orchestrator), so subagent tokens do not count against the parent's 600K. |
| MA-08-12 | The request that crossed the cap runs to completion; spend past the cap is at most one model request per thread; that response's tool calls still run and count. | Reaches budget | PARTIAL | hooks.py:173-176 (at >100% the next step gets no tools) | NO | We do not run tool calls after the stop: the last turn is answer-only. |
| MA-08-13 | Treat the budget as a bound on new work, not an exact stopping point; size it with margin. | Reaches budget | SAME | hooks.py:179-183 (85% warning keeps tools so the deliverable can be written), prompts.py:129 | NO | |
| MA-08-14 | A session at its budget goes idle with `stop_reason: budget_reached`; history and sandbox are preserved. | Reaches budget | SAME | orch:159-171 (state saved), RunResult.stopped_by "budget_stop" (subagents.py:40) | NO | |
| MA-08-15 | Event order at the cap: `session.thread_status_idle` (budget_reached) per thread, then `session.usage`, then `session.status_idle` (budget_reached); usage always immediately precedes this idle event; open workflow runs get `workflow_run.status_idle`. | Reaches budget | PARTIAL | orch:660 (receipt event at the end carries tokens), prompts.py:150-157 (RECEIPT_TEMPLATE) | NO | |
| MA-08-16 | A thread whose final request crosses the cap and also ends its turn reports `end_turn` while the session reports `budget_reached`; trust the session-level reason. | Reaches budget | N/A | | NO | |
| MA-08-17 | At or over budget only settle events are accepted: `user.tool_confirmation`, `user.tool_result`, `user.custom_tool_result`, `user.interrupt`; a new `user.message` is a 400 naming the list. | Events at cap | DIFFERENT | orch:260-273 (a new message gets a new budget) | OWNER | Per-message budget by owner decision. |
| MA-08-18 | Settled results are recorded without a new model request; the session stays paused. | Events at cap | N/A | | NO | |
| MA-08-19 | An interrupt while every thread is paused at the cap is accepted, not listed, stops nothing; with open workflow runs it can pause them, and those do not resume on budget change (send a user.message asking to continue). | Events at cap | N/A | | NO | |
| MA-08-20 | Changing or removing the budget automatically resumes the paused work. | Resume | N/A | | NO | |
| MA-08-21 | Budget-paused workflow runs get `workflow_run.status_running`; interrupt-paused runs stay paused until a user.message asks to continue. | Resume | N/A | | NO | |
| MA-08-22 | A new `max_list_cost` may be higher or lower but must exceed the consumed cost, else 400 "budget.max_list_cost must be greater than the session's consumed list cost". | Change | N/A | | NO | |
| MA-08-23 | Base the new value on the reported `usage.list_cost`, at least a cent above it (reported value is rounded). | Change | N/A | | NO | |
| MA-08-24 | `"budget": null` removes the cap; the paused work resumes; `session.updated` carries `budget: null`. | Remove | N/A | | NO | |
| MA-08-25 | Warning: removing a session's budget is one-way; it cannot be re-added; change it instead to keep a cap. | Remove | N/A | | NO | |
| MA-08-26 | The session object has `budget` and `usage` (`list_cost`, `active_seconds`); session `active_seconds` counts overlapping thread activity once; thread objects carry their own usage, rounded independently and without running-time cost. | Monitor | PARTIAL | orch:149 (_usage prompt/completion/reasoning), prompts.py:150-157 (receipt: tokens, wall time) | NO | |
| MA-08-27 | `session.usage` = cumulative snapshot: token totals, list_cost, active_seconds, `server_tool_use` counts (`web_search_requests` priced, `web_fetch_requests` reads 0, not metered), and the budget. | Monitor | PARTIAL | prompts.py:150-157 | NO | |
| MA-08-28 | One `session.usage` event is emitted immediately before every idle, whatever the stop reason. | Monitor | SAME | orch:660 (receipt emitted at every run end), orch:246 | NO | |
| MA-08-29 | A multiagent session has a single budget shared by all threads, no per-thread caps; each thread is priced at its own model; threads pause independently. | Multiagent | MISSING | subagents.py:62-66 (fresh Orchestrator, own HookState) | CHECK | Adding subagent usage to the parent's token count would make the 600K a true ceiling; owner to decide if it applies to subagents. |
| MA-08-30 | Advisor consultations count against the same budget at the advisor's rates. | Multiagent | N/A | | NO | No advisor. |
| MA-08-31 | A pending ask outranks the cap: one thread on `requires_action` + one at `budget_reached` reports `requires_action`; answering is a settle event. | Multiagent | N/A | | NO | |
| MA-08-32 | Deployments take the same `budget`; it is copied to each started session (bounds each run, not the cumulative spend); a deployment budget change applies to later sessions; a deployment budget can be cleared and set again. | Deployments | SAME | orch:260-273 (each message/run gets the same per-run budget) | NO | |
| MA-08-33 | A budgeted create is a 400 if the agent, any predefined agent or the advisor uses a model with no public list price; if usage later includes such a model, the session can pause at budget_reached and changes are rejected (remove the budget). | No list price | N/A | | NO | |
| MA-08-34 | Error reference: 400 for work-starting events at the cap, value at/below consumed cost, adding/re-adding a budget, bad amount/currency, unpriced model. | Errors | N/A | | NO | |
| MA-08-35 | Session budgets are hard platform-enforced dollar caps, distinct from the Messages API task budgets (advisory, token-denominated, the model self-regulates). | Note | SAME | hooks.py:173-176 (hard stop) + prompts.py:127 (BUDGET_NOTE reminders every 10%, cfg:71) | NO | We do both: hard stop plus advisory notes. |

## 09 Multiagent orchestration
URL: https://platform.claude.com/docs/en/managed-agents/multiagent-orchestration.md | fetched: 2026-10-29 | raw: inv/raw/MA/multiagent-orchestration.txt (1340 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 2 |
| Hand work to other agents | 7 |
| Predefined and inline agents | 6 |
| Delegate to subagents / What to delegate | 4 |
| How it works | 4 |
| List the subagents | 6 |
| Create the session | 1 |
| Connect agents to MCP servers | 5 |
| Threads | 1 |
| Dynamic workflows | 4 |
| Turn on dynamic workflows | 7 |
| Tell the agent when to use a run | 6 |
| Give the session an advisor | 5 |
| How consultations work | 5 |
| Advisor threads | 4 |
| Removing the advisor | 1 |
| Move from the `coordinator` type | 4 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-09-01 | One agent coordinates others; agents can act in parallel with isolated context, improving quality and time to completion. | intro | SAME | subagents.py:1-8 (fresh context per subagent), subagents.py:112-125 (wide_research in parallel) | NO | |
| MA-09-02 | Check first whether a multiagent setup fits (links to "when to use multiagent systems, and when not to"). | intro | SAME | subagents.py:129-139 (run_subagent: do not use for simple or sequential steps, costs many model calls) | NO | |
| MA-09-03 | Three ways: subagents (agent delegates and reads reports), dynamic workflows (agent writes a program that runs many agents in the background and combines results), advisor (consult a model for guidance while doing the work itself). | Hand work | PARTIAL | subagents.py:94-109 (run_subagent), 112-125 (wide_research = a fixed fan-out "workflow") | CHECK | No agent-written workflow program and no advisor. |
| MA-09-04 | You decide which are allowed; the agent decides when; guide the choice in the system prompt; you can restrict it to listed agents. | Hand work | SAME | cfg:115-125 (subagents_allowed per effort: 0/2/4/8), subagents.py:36-37 (fixed kinds enum) | NO | |
| MA-09-05 | A subagent's thread stays available until archived, so the agent can send follow-ups. | Hand work | PARTIAL | subagents.py:89-91 (resume handle reloads a stopped subagent's state), subagents.py:73-74 (load_state + follow_up) | NO | Resume is offered for PARTIAL results; a finished subagent can also be resumed by handle (subagents.py:96-101). |
| MA-09-06 | Workflows pass context and results programmatically between agents, freeing the main thread to talk to the user and check progress; the agent cannot message a run's threads; each is archived by the end of the run. | Hand work | PARTIAL | subagents.py:117-125 (results land in output_dir/item_NN.md; previews returned) | NO | wide_research blocks the parent until done. |
| MA-09-07 | Subagents: use when the agent should follow up after a report or needs listed specialists; delegation is one level deep; at most 25 child threads at a time (idle included; advisor and run threads excluded). | Hand work | SAME | subagents.py:53-55 (depth >= 1 -> "subagents cannot spawn subagents"), cfg:121-124 (2/4/8 per effort) | NO | Our cap is per message and much lower. |
| MA-09-08 | Workflows: use for most multi-agent work (many pieces, parallel, long tasks: audits, migrations, deep research, cross-checking); every agent uses tokens, so set a session budget; tell the agent in its system prompt when to use a run. | Hand work | PARTIAL | subagents.py:145-150 (wide_research description: when to use / not) | CHECK | Budget not shared (MA-08-29). |
| MA-09-09 | Advisor: the primary thread consults a model mid-turn (planning, review) and keeps working; only the primary thread can consult; billed at advisor rates. | Hand work | MISSING | | CHECK | Could map to a second local model or a "checker" call at plan/final; needs a test. |
| MA-09-10 | `multiagent` block with `type: multiagent_20261001`: subagents and workflows on by default, each with `inline_agents` on. | Hand work | N/A | | NO | API shape. |
| MA-09-11 | Predefined agent = an existing agent you list, with its own model, prompt, tools, MCP, skills; inline agent = defined on the fly by the agent or workflow, using that agent's model/tools/MCP/skills. | Predefined/inline | PARTIAL | subagents.py:21-31 (SUBAGENT_PROMPTS per kind), subagents.py:36-37 (KIND_TOOLS per kind), subagents.py:62-66 (same LLM and skills as the parent) | NO | Our kinds are "predefined"; the task text is the inline part. |
| MA-09-12 | `subagents.predefined_agents` and `workflows.predefined_agents` are separate lists, empty by default; entries `{"type":"agent","id"}` (pinned to latest at save), with `version`, a bare id string, or `{"type":"self"}` (copies of itself; session overrides apply to them). | Predefined/inline | SAME | subagents.py:25 ("general" kind = prompts.SYSTEM, i.e. a copy of itself) | NO | |
| MA-09-13 | Inline agents can be disabled with `inline_agents: {"type": "disabled"}`; then the list needs at least one agent (else 400); checked after the update. | Predefined/inline | N/A | | NO | |
| MA-09-14 | Good fits: complex tasks across many surfaces or several well-scoped tasks toward one goal. | What to delegate | SAME | subagents.py:129-139 | NO | |
| MA-09-15 | Pattern parallelization: fan out independent subtasks (sources, files) and synthesize. | What to delegate | SAME | subagents.py:112-125 (wide_research) | NO | |
| MA-09-16 | Pattern specialization: route to agents with domain-focused prompts and tools (security, docs) instead of one agent with everything. | What to delegate | SAME | subagents.py:21-31, 36-37 (research/coding/asset/checker kinds) | NO | |
| MA-09-17 | Pattern escalation: consult a more capable agent/model for hard subtasks (the advisor). | What to delegate | MISSING | | CHECK | Same model only. |
| MA-09-18 | All agents share the sandbox, filesystem and vault credentials, but each runs in its own context-isolated thread with its own history. | How it works | SAME | subagents.py:61-66 (shared /work and sandbox, fresh Orchestrator context) | NO | |
| MA-09-19 | The primary thread is the session-level stream; extra threads spawn at runtime when it delegates; a workflow run also creates threads. | How it works | PARTIAL | subagents.py:60 (sid = <session>-sub<kind><n>), subagents.py:66 (stream_content=False) | CHECK | Subagent events go to their own session id on the bus; the UI does not show them as threads. |
| MA-09-20 | A subagent thread is persistent; a follow-up keeps everything from its earlier turns. | How it works | PARTIAL | subagents.py:73-74 (resume reloads saved state) | NO | |
| MA-09-21 | Session config overrides apply to the session agent and its `self` copies; each agent keeps its own history. | How it works | SAME | subagents.py:68-69 (Web flag copied to subagents) | NO | |
| MA-09-22 | Example lead agent: system prompt names which agent gets which work ("Delegate code review to the reviewer agent and test writing to the test agent"). | List | SAME | subagents.py:129-139 (kinds explained in the tool description) | NO | |
| MA-09-23 | Predefined references are snapshotted at agent create/update (pinned versions) until the list is sent again. | List | N/A | | NO | |
| MA-09-24 | One level only: listing an agent that itself has `multiagent` is a 400. | List | SAME | subagents.py:53-55 | NO | |
| MA-09-25 | Up to 20 unique agents per list; multiple copies of each within the session thread limit. | List | SAME | subagents.py:36-37 (5 kinds), subagents.py:104-108 (copies until subagents_allowed) | NO | |
| MA-09-26 | All listed agents must share the same inference geo pin or none (400 on mismatch; checked on save and on session overrides). | List | N/A | | NO | |
| MA-09-27 | The advisor is a setting (`"advisor": {"type": "enabled", "model": ...}`), not a list entry; workflows are on by default. | List | N/A | | NO | |
| MA-09-28 | Create the session as usual; the agent delegates as needed. | Create session | SAME | | NO | |
| MA-09-29 | MCP servers are agent-scoped; inline agents use the session agent's servers; vault credentials are session-scoped and apply to every thread. | MCP | N/A | | NO | No MCP. |
| MA-09-30 | Include a vault credential for every MCP server used by any agent; limit an agent's access by declaring only the servers it needs; inline agents cannot be limited this way (disable inline in both lists). | MCP | N/A | | NO | |
| MA-09-31 | Session overrides can replace MCP servers of the session agent and its self copies. | MCP | N/A | | NO | |
| MA-09-32 | With `limited` networking, session create fails (400) if any agent declares an MCP host outside `allowed_hosts`, unless `allow_mcp_servers: true`. | MCP | N/A | | NO | |
| MA-09-33 | MCP credential URL matching normalizes scheme/host case, default ports and trailing slashes; a different path, subdomain or non-default port does not match. | MCP | N/A | | NO | |
| MA-09-34 | Threads can be listed, interrupted, archived and streamed; tool permissions work across them (see Session threads). | Threads | PARTIAL | approvals.py shared via ctx.approvals (subagents.py:65) | NO | See MA-16. |
| MA-09-35 | A workflow is a program that runs many agents in phases and combines what they return, run by the server in the background while the agent keeps working or ends its turn. | Dynamic workflows | PARTIAL | subagents.py:112-125 (fixed one-phase fan-out, foreground) | CHECK | |
| MA-09-36 | A run starts from the agent's own decision based on the user.message/system prompt; no extra API call; permission policies apply to the tools a run's agents call, not to starting the run. | Dynamic workflows | SAME | approvals shared (subagents.py:65), orch:581 (every tool call checked) | NO | |
| MA-09-37 | A workflow uses inline agents it defines, listed predefined agents, or both; inline agents use the session agent's model; list other agents to use other models. | Dynamic workflows | PARTIAL | subagents.py:122 (research kind, "light" effort) | NO | |
| MA-09-38 | Run events arrive on the session stream; each run agent works in a thread you can list, read, stream. | Dynamic workflows | PARTIAL | subagents.py:60 (own session id per subagent on the event bus) | NO | |
| MA-09-39 | Turn on: `multiagent.type: multiagent_20261001` + `workflows` enabled; for workflows only, set `subagents: disabled`. | Turn on | N/A | | NO | |
| MA-09-40 | Example system prompt: start a workflow run when asked to review "more than a few" contracts; review one or two yourself. | Turn on / Tell when | SAME | subagents.py:145-150 ("For one item, or items that depend on each other, work directly instead") | NO | |
| MA-09-41 | Settings table: workflows (default on, up to 20 agents), subagents (default on, up to 20), advisor (default off, set model). | Turn on | N/A | | NO | |
| MA-09-42 | Update semantics inside the block: omitted keeps stored; null takes defaults for everything inside; a sent list replaces; a different `type` replaces; every object needs `type`; enabled advisor needs `model`. | Turn on | N/A | | NO | |
| MA-09-43 | Turning off: `{"type": "disabled"}` stays off until turned on; sending null turns it on (default enabled). | Turn on | N/A | | NO | |
| MA-09-44 | Existing sessions copy the setting at creation; later agent changes do not affect them. | Turn on | SAME | api.py:98-106 (Orchestrator built once per session) | NO | |
| MA-09-45 | An agent with `multiagent` cannot be listed in another agent's lists; `self` reads back as its own id and version. | Turn on | N/A | | NO | |
| MA-09-46 | `ant__` tool-name prefix is reserved; an existing `ant__` custom tool blocks updates and new sessions (400) until renamed, in the same update that turns workflows on. | Turn on | N/A | | NO | |
| MA-09-47 | Set a session budget at creation to cap spend including runs; runs pause at the budget and resume on raise/remove unless an interrupt paused them. | Turn on | PARTIAL | cfg:67 | CHECK | Subagent usage not counted (MA-08-29). |
| MA-09-48 | Guide when to use a run in the system prompt: name the domain tasks that need one and the small tasks to do directly. | Tell when | SAME | subagents.py:129-139, 145-150 | NO | |
| MA-09-49 | Prompt pattern "how to split": one agent per item, then a second agent reviews every item (not only flagged ones) for what the first missed; failures are redone and reviewed again. | Tell when | MISSING | | CHECK | A checker pass over every wide_research item is a known good pattern; needs a test before adopting. |
| MA-09-50 | Prompt pattern "agent failure": one agent failing must not fail the run; list uncovered items and report them at the end. | Tell when | PARTIAL | subagents.py:86-91 (stopped subagent returns PARTIAL with reason), subagents.py:124-125 (gather of all results) | ADOPT | wide_research should list items whose subagent did not finish ("not covered") in its summary; small change. |
| MA-09-51 | Prompt pattern "time limit": e.g. give the run a one-hour limit. | Tell when | SAME | hooks.py:103-106 (per-run wall cap), cfg:64 | NO | |
| MA-09-52 | Prompt pattern "plan first": describe phases and agent counts, then wait for go-ahead; nothing enforces it (no approval step before a run). | Tell when | PARTIAL | cfg:117 (plan_preview), ui.yaml:42-45 (plan_preview false) | NO | |
| MA-09-53 | Keep runs to tasks that need them: every agent costs tokens. | Tell when | SAME | subagents.py:129-139 ("costs many model calls") | NO | |
| MA-09-54 | Advisor: a model the primary thread consults mid-turn for strategy (plan, get past an obstacle, review before finishing); disabled by default; exactly two fields `type`, `model`. | Advisor | MISSING | | CHECK | |
| MA-09-55 | With only `advisor` set, subagents and workflows stay on; disable both for a pure advisor setup. | Advisor | N/A | | NO | |
| MA-09-56 | The advisor cannot be listed as a subagent; enabled advisor reserves the name `anthropic.advisor` (400 if a listed agent uses it). | Advisor | N/A | | NO | |
| MA-09-57 | The advisor must meet a minimum capability and must be at least as capable as the agent's model (equal is fine); invalid pairs are rejected at save and session create; checked again per consultation (fails that consultation only). | Advisor | N/A | | NO | |
| MA-09-58 | Also a Messages API server tool; on Managed Agents no `max_uses`, `max_tokens`, `caching` fields; advice arrives as thread events, not `advisor_tool_result`. | Advisor | N/A | | NO | |
| MA-09-59 | Each consultation is a platform-spawned thread `anthropic.advisor` that ends itself; advice reaches the primary thread as `agent.thread_message_received`; event order created, running, message_received, idle (end_turn), terminated. | Consultations | N/A | | NO | |
| MA-09-60 | No tool_use or thread_message_sent events for a consultation (input composed by the platform); the advice may arrive after the idle/terminated events. | Consultations | N/A | | NO | |
| MA-09-61 | Whether the client can read the advice depends on the advisor model: plaintext or a `[{"type": "redacted"}]` placeholder (Opus 5.5 redacts; Opus 4.8 is plaintext); handle both; advisor thinking is never shown; clients cannot send redacted blocks. | Consultations | N/A | | NO | |
| MA-09-62 | A failed or interrupted consultation never fails the turn: the agent continues after a generic failure notice; a session interrupt kills the advisor thread; an interrupt with the advisor's thread id abandons only that consultation. | Consultations | SAME | subagents.py:86-91 (subagent stop returns to the parent as text), tools/base.py:87-88 (tool errors never crash the loop) | NO | Same principle for our subagents. |
| MA-09-63 | The advisor is not a subagent: not in `list_agents`, not reachable by `send_to_agent`; only the primary thread can consult it. | Advisor threads | N/A | | NO | |
| MA-09-64 | Advisor threads are exempt from the 25-child limit, appear in the thread list with `agent: {"type":"advisor","model"}` and parent = primary thread. | Advisor threads | N/A | | NO | |
| MA-09-65 | Advisor prompt caching is automatic; tokens count in usage and the budget; each consultation sends the conversation so far, so late consultations cost more input. | Advisor threads | N/A | | NO | |
| MA-09-66 | Remove the advisor with `advisor: {"type": "disabled"}`; leaving it out keeps it. | Removing | N/A | | NO | |
| MA-09-67 | The older `coordinator` type allows listed subagents and an advisor but no workflow runs and no self-defined subagents; both types are accepted. | Coordinator | N/A | | NO | |
| MA-09-68 | Migrating: set type, list agents in `subagents.predefined_agents`, set the advisor, send the whole block in one update. | Coordinator | N/A | | NO | |
| MA-09-69 | Leaving out workflows / inline_agents in the migration turns them on; set disabled to keep them off; advisor-only agents set `subagents: disabled`. | Coordinator | N/A | | NO | |
| MA-09-70 | The migration replaces the whole block (omitted list = empty, omitted advisor = disabled); later updates merge; existing sessions are unchanged. | Coordinator | N/A | | NO | |

## 10 Define outcomes (graders)
URL: https://platform.claude.com/docs/en/managed-agents/define-outcomes.md | fetched: 2026-10-29 | raw: inv/raw/MA/define-outcomes.txt (931 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 3 |
| Create a rubric (incl. "Tips for writing effective rubrics") | 5 |
| Create a session with an outcome | 3 |
| Outcome events | 5 |
| Define outcome user event | 2 |
| Outcome evaluation start | 1 |
| Outcome evaluation ongoing | 1 |
| Outcome evaluation end | 6 |
| Check outcome status | 1 |
| Retrieve deliverables | 3 |
| Next steps | 0 (links) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-10-01 | An outcome states what the end result should look like and how its quality is measured; the agent self-evaluates and iterates until it is met. | intro | PARTIAL | fixes.py:61-62 (GATE_VERIFY: compare the deliverable with the task as asked), prompts.py:69-70 (check once against each part of the request) | CHECK | No user-supplied rubric; completion_gate is off in the chat UI (ui.yaml:71). |
| MA-10-02 | Defining an outcome provisions a grader that evaluates the artifact against a rubric in a separate context window, so it is not swayed by the main agent's implementation choices. | intro | PARTIAL | subagents.py:27-31 (read-only "checker" subagent in a fresh context) | CHECK | Checker exists but is only called if the model chooses it; MA's grader is automatic per iteration. Strong reference design for benchmark runs. |
| MA-10-03 | The grader returns an explanation of which criteria passed/failed (or that all are satisfied); that feedback goes back to the agent for the next iteration. | intro | PARTIAL | subagents.py:80-86 (checker report returned to the parent) | CHECK | |
| MA-10-04 | A rubric is a required markdown document with per-criterion scoring. | Rubric | MISSING | | CHECK | |
| MA-10-05 | Write explicit, gradeable criteria ("The CSV contains a price column with numeric values"), not vague ones ("the data looks good"); each criterion is scored independently, so vague ones give noisy grades. | Rubric tips | PARTIAL | subagents.py:27-31 (checker lists each problem with file and line) | NO | Prompt guidance; adopt with MA-10-04. |
| MA-10-06 | Without a rubric, show Claude a known-good artifact, ask what makes it good, and turn that into a rubric; often better than criteria from scratch. | Rubric tips | MISSING | | NO | Authoring advice for the owner's eval sets. |
| MA-10-07 | Example DCF rubric: sections (revenue, costs, discount rate, terminal value, output quality) each with checkable bullets (5 years history, 5 years forward, WACC assumptions, terminal growth <= GDP, one .xlsx with labeled sheets, Assumptions sheet, sensitivity table). | Rubric | N/A | | NO | Example. |
| MA-10-08 | The rubric goes inline on `user.define_outcome` or is uploaded via the Files API for reuse. | Rubric | N/A | | NO | |
| MA-10-09 | Create the session, then send `user.define_outcome` with `description`, `rubric` (text or file) and optional `max_iterations` (default 3, max 20); the agent starts at once, no user.message needed. | Create session | MISSING | cfg:214-215 (gate_max_rejections 2, late 1) | CHECK | Our gate has 2 rejections max; MA's default is 3 graded iterations. |
| MA-10-10 | The outcome can also be passed as the single `initial_events` entry of the create request. | Create session | N/A | | NO | |
| MA-10-11 | The agent works toward the outcome without further messages. | Create session | SAME | orch:448 (_loop runs to a final answer) | NO | |
| MA-10-12 | `agent.*` events show progress; `span.outcome_evaluation_*` events (only in outcome sessions) show iteration count and grader feedback. | Outcome events | PARTIAL | orch:871-873 (_log_hook emits interventions like completion_gate) | NO | |
| MA-10-13 | user.message can still steer an outcome session but is not required. | Outcome events | N/A | | NO | |
| MA-10-14 | `user.interrupt` pauses the outcome and marks `span.outcome_evaluation_end.result` = `interrupted`, so a new outcome can start. | Outcome events | PARTIAL | api.py:340-346 (cancel) | NO | |
| MA-10-15 | After the final evaluation the session continues as a chat or a new outcome starts; prior outcome history is kept. | Outcome events | SAME | orch:255 (follow_up keeps context) | NO | |
| MA-10-16 | Only one outcome at a time; chain them by sending a new define_outcome after the terminal evaluation_end. | Define outcome | N/A | | NO | |
| MA-10-17 | The define event is echoed with `processed_at` and `outcome_id`. | Define outcome | N/A | | NO | |
| MA-10-18 | `span.outcome_evaluation_start` carries a 0-indexed `iteration` (0 = first evaluation, 1 = after first revision). | Eval start | N/A | | NO | |
| MA-10-19 | `span.outcome_evaluation_ongoing` is a heartbeat; the grader's reasoning is opaque. | Eval ongoing | N/A | | NO | |
| MA-10-20 | `satisfied` -> idle. | Eval end | SAME | fixes.py:203-227 (gate passes -> final answer) | NO | |
| MA-10-21 | `needs_revision` -> a new iteration. | Eval end | SAME | fixes.py:203-227 (rejection note -> agent keeps working) | NO | |
| MA-10-22 | `max_iterations_reached` -> one final acknowledgment turn, then idle; no further evaluation. | Eval end | SAME | fixes.py:199-207 (after the cap the gate stops checking) | NO | |
| MA-10-23 | `failed` -> idle; returned when the rubric does not apply to the deliverables (e.g. description and rubric contradict). | Eval end | MISSING | | NO | Needs a rubric first. |
| MA-10-24 | `interrupted` -> when interrupted during an active outcome, even before evaluation started (then `outcome_evaluation_start_id` is ""). | Eval end | N/A | | NO | |
| MA-10-25 | evaluation_end carries `explanation` (criteria summary), `iteration` and grader `usage` (input, output, cache creation, cache read tokens). | Eval end | PARTIAL | fixes.py:223-226 (history of checks) | NO | |
| MA-10-26 | Check status from the stream or `GET /v1/sessions/{id}` `outcome_evaluations[].result` (`pending`, `running`, `evaluating` until done). | Check status | N/A | | NO | |
| MA-10-27 | The agent writes deliverables to `/mnt/session/outputs/` in the sandbox. | Deliverables | PARTIAL | prompts.py:38-39 (files stay in /work), prompts.py:88-89 ("Files: ..." line names deliverables) | NO | One workspace folder; deliverables named in the answer instead of a fixed outputs folder. |
| MA-10-28 | Retrieve them with the Files API filtered by `scope_id` = session id (needs the beta header). | Deliverables | N/A | | NO | |
| MA-10-29 | Files can appear a few seconds after the session goes idle; list again after a short delay; a listed file is fully uploaded. | Deliverables | N/A | | NO | |
| MA-10-30 | (cross-ref MA-04-29) The grader runs without web tools. | intro | PARTIAL | subagents.py:44-48 | CHECK | See MA-04-29. |

## 11 Dreams
URL: https://platform.claude.com/docs/en/managed-agents/dreams.md | fetched: 2026-10-29 | raw: inv/raw/MA/dreams.txt (696 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro + notes) | 4 |
| How it works | 3 |
| Create a dream | 3 |
| Steer with instructions | 2 |
| Track progress | 1 |
| Lifecycle | 1 |
| Watch the pipeline run | 1 |
| Use the output | 3 |
| Cancel a dream | 2 |
| Archive a dream | 2 |
| List dreams | 1 |
| Errors | 1 |
| Billing | 2 |
| Limits | 1 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-11-01 | Dreams are a research preview (request access). | intro | N/A | | NO | |
| MA-11-02 | Memory written incrementally over many sessions collects duplicates, contradictions and stale entries; a dream reads the store plus past transcripts and writes a new reorganized store: duplicates merged, stale/contradicted entries replaced with the latest value, new insights surfaced. | intro | SAME | memory.py:23-28 (CONSOLIDATE_SYSTEM: merge notes, keep stable facts, drop one-off details), memory.py:60-77, systemd/arcnave-nightly.service:6 (nightly job) | NO | Our nightly consolidate is the same idea. |
| MA-11-03 | The input store is never modified, so the output can be reviewed and discarded. | intro | DIFFERENT | memory.py:71-72 (MEMORY.md overwritten in place when the new text is under 4000 chars) | ADOPT | Write the consolidated text to a new file (e.g. MEMORY.next.md) and keep the old one, or keep a dated backup before overwrite; data/ is gitignored (.gitignore:1), so there is no history today. |
| MA-11-04 | Dream endpoints need the `dreaming-2026-04-21` beta header in addition. | intro | N/A | | NO | |
| MA-11-05 | A dream is an async job taking one existing memory store and 1-100 past sessions. | How it works | PARTIAL | memory.py:61-65 (last 40 session notes, text capped at 30,000 chars) | NO | We feed short session notes, not full transcripts. |
| MA-11-06 | It produces a separate output store, whose id appears in `outputs` shortly after `running` (may be briefly empty). | How it works | DIFFERENT | memory.py:71-72 | NO | See MA-11-03. |
| MA-11-07 | Transcripts are mined for patterns and insights to fold in. | How it works | PARTIAL | memory.py:44-47 (session note = task, result, files) | NO | |
| MA-11-08 | Create with `inputs` (memory_store + sessions), `model`, optional `instructions`; supported models listed (Opus 5.5, Fable 5.1, Opus 5, Fable 5, Opus 4.8, Opus 4.7, Sonnet 5.5, Sonnet 5, Sonnet 4.6). | Create | PARTIAL | memory.py:67-69 (llm.chat, thinking off, max_tokens 1200) | NO | |
| MA-11-09 | Response: dream resource with status `pending`, empty outputs, usage counters at 0. | Create | N/A | | NO | |
| MA-11-10 | With only transcripts and no store, create an empty store and pass it. | Create | SAME | memory.py:37-39 (MEMORY.md created as "# Memory" if missing) | NO | |
| MA-11-11 | `instructions` steer the whole pipeline (what to read closely, merge or drop, output structure): use for focus areas, content to keep unchanged, output conventions. | Steer | SAME | memory.py:23-28 (fixed instructions) | NO | |
| MA-11-12 | Line-level imperative edits ("change sentence X to Y") generally do nothing: the dream is a synthesis pass, not an editor; use the Memory API for targeted edits. | Steer | SAME | api.py:362-368 (remember / forget for targeted edits) | NO | |
| MA-11-13 | Dreams take minutes to hours depending on transcript count; poll by id. | Track | SAME | queue.py:43 (background job), api.py:262 (/tasks) | NO | |
| MA-11-14 | Status: pending, running (usage updates), completed (outputs = new store), failed (output left with partial content), canceled (output left as is). | Lifecycle | PARTIAL | queue.py:100-128 (_run_one job states) | NO | |
| MA-11-15 | A running dream's `session_id` points at the pipeline session; stream it to watch reads/writes; it is archived (not deleted) at the end so the transcript stays. | Watch | N/A | | NO | |
| MA-11-16 | When completed, review the output store, then attach it to future sessions (instead of or beside the input) or delete/archive it. | Use output | MISSING | | ADOPT | Review step comes with MA-11-03. |
| MA-11-17 | The dream never deletes or modifies inputs; on failed/canceled the partial output store persists for inspection. | Use output | PARTIAL | memory.py:71 (no overwrite if the reply is empty or >= 4000 chars) | NO | |
| MA-11-18 | Warning: archiving/deleting an input store or session mid-run fails the dream (`input_memory_store_unavailable`, `input_session_unavailable`); the 400 guard is only on archiving the dream itself. | Use output | N/A | | NO | |
| MA-11-19 | Cancel moves pending/running to canceled at once; cancel on canceled is a no-op; on completed/failed it is 400. | Cancel | PARTIAL | queue.py:58-61 (cancel works only on pending/scheduled jobs, not running ones) | NO | |
| MA-11-20 | After cancel, `usage` may keep updating for a few seconds. | Cancel | N/A | | NO | |
| MA-11-21 | Archive only terminal dreams (else 400; cancel first); idempotent; no unarchive; archived dreams hidden from default lists but readable by id. | Archive | N/A | | NO | |
| MA-11-22 | Archiving a dream does not touch its output store. | Archive | N/A | | NO | |
| MA-11-23 | List: non-archived, newest first, `limit` default 20 max 100, `page` cursor, `include_archived`. | List | N/A | | NO | |
| MA-11-24 | Errors: `timeout`, `internal_error`, `memory_store_org_limit_exceeded`, `input_memory_store_too_large`, `input_memory_store_unavailable`, `input_session_unavailable`. | Errors | N/A | | NO | |
| MA-11-25 | Billed at standard token rates of the chosen model; cost scales about linearly with number and length of sessions. | Billing | N/A | | NO | |
| MA-11-26 | Start with a small batch of sessions and scale once curation quality is good. | Billing | SAME | memory.py:61-65 (last 40 notes) | NO | |
| MA-11-27 | Limits: 100 sessions per dream; instructions 4,096 chars; default rate limits in preview. | Limits | N/A | | NO | |

## 12 Cloud environment setup
URL: https://platform.claude.com/docs/en/managed-agents/environments.md | fetched: 2026-10-29 | raw: inv/raw/MA/environments.txt (859 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 2 |
| Create an environment | 2 |
| Use the environment in a session | 1 |
| Configuration options / Packages | 4 |
| Networking | 9 |
| Package manager hosts | 2 |
| Risks of unrestricted networking | 9 |
| Environment lifecycle | 3 |
| Manage environments | 1 |
| Pre-installed runtimes | 1 |
| Next steps | 0 (links) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-12-01 | An environment is the sandbox config, created once and referenced by id; many sessions can share it, but each session gets its own isolated sandbox (a fresh Linux container). | intro | SAME | sandbox.py:55-71 (one Sandbox per workdir), api.py:94 (Workspace per user + name) | NO | Our isolation is per user workspace, reused across that user's chats. |
| MA-12-02 | This page is `type: cloud`; self-hosted and the choice guide are separate pages. | intro | N/A | | NO | |
| MA-12-03 | Example: `python-dev` with `limited` networking and package managers allowed; `ant apply` + `claude-lock.json` as for agents. | Create | N/A | | NO | |
| MA-12-04 | Use a unique descriptive environment name. | Create | N/A | | NO | |
| MA-12-05 | Pass the environment id when creating a session. | Use | N/A | | NO | |
| MA-12-06 | `packages` pre-installs packages before the agent starts, cached across sessions sharing the environment. | Packages | PARTIAL | Dockerfile, install.sh (image-level installs); cfg:55-56 (ro_binds of /usr etc.) | NO | Installed once in the image, not per environment. |
| MA-12-07 | Managers run in alphabetical order (apt, cargo, gem, go, npm, pip); versions can be pinned; unpinned = latest. | Packages | N/A | | NO | |
| MA-12-08 | With `limited` networking, `packages` requires `allow_package_managers: true` (else 400). | Packages | N/A | | NO | |
| MA-12-09 | Supported fields with examples: apt `graphviz`, cargo `hyperfine@1.18.0`, gem `rails:7.1.0`, go `...@latest`, npm `express@4.18.0`, pip `sqlalchemy==2.0.30`. | Packages | N/A | | NO | |
| MA-12-10 | `networking` controls the sandbox's outbound access. | Networking | SAME | cfg:48 (sandbox.network), cfg:58 (proxy_domains), cfg:262 (offline_mode) | NO | |
| MA-12-11 | In `limited` mode, `allowed_hosts` also applies to web_search/web_fetch (Anthropic-side); disallowed fetch = error result; search omits results; `allow_package_managers`/`allow_mcp_servers` add no hosts for those tools; empty `allowed_hosts` = no page or search result at all; a host added for these tools is also open to the sandbox. | Networking | DIFFERENT | tools/web.py:1-2 (web_fetch outside the sandbox, not bound by proxy_domains) | CHECK | Our sandbox allowlist and web_fetch are independent; see MA-04-01. |
| MA-12-12 | `unrestricted` networking and self-hosted environments do not limit the web tools; use the per-tool lists. | Networking | SAME | tools/web.py:84-99 | NO | |
| MA-12-13 | `limited` = only hosts in `allowed_hosts` (plus package managers / MCP if enabled); "Use this mode unless the agent must reach sites you cannot list in advance". | Networking | PARTIAL | netproxy.py:43-46 + sandbox.py:68-69 (allowlist proxy when network is off), ui.yaml:18-21 (chat UI uses full internet) | OWNER | Owner chose full internet for the chat UI on 2026-10-28 (ui.yaml:18); allowlist mode is documented as the alternative. |
| MA-12-14 | `unrestricted` = full outbound access except a general safety blocklist. | Networking | DIFFERENT | ui.yaml:18 (network: true, no blocklist) | CHECK | We have no safety blocklist in unrestricted mode. |
| MA-12-15 | Set `networking` explicitly: an API create without it gets `unrestricted`; the Console form starts at Limited with nothing allowed. | Networking | SAME | cfg:48 (network False by default), cfg:262 (offline_mode True by default) | NO | Our default is the safe one. |
| MA-12-16 | Least privilege: limited networking with an explicit list, audited regularly. | Networking | PARTIAL | ui.yaml:19-21 (suggested allowlist kept as a comment) | OWNER | |
| MA-12-17 | Limited with nothing set = no hosts; attached files, memory stores and GitHub repos stay available. | Networking | SAME | sandbox.py:121-124 (--unshare-net; /work still bound) | NO | |
| MA-12-18 | A refused request on port 80/443 gets a 403 that names the blocked host. | Networking | SAME | netproxy.py:85-87 (deny -> "HTTP/1.1 403 Forbidden" with the host) | NO | |
| MA-12-19 | `allowed_hosts`: bare hostnames or `*.example.com` wildcards, no scheme/port/path; a bare host matches only that exact host (not `www.`); `*.example.com` matches subdomains but not the apex. | Networking | DIFFERENT | netproxy.py:43-46 (an entry matches itself and all subdomains; "*" = any) | NO | Ours is the web-tool style (MA-04-14), looser than allowed_hosts. Document it. |
| MA-12-20 | `allow_mcp_servers` (default false) opens the agent's MCP endpoints; while false, session create fails (400) if any agent (or delegate) declares an MCP host outside allowed_hosts. | Networking | N/A | | NO | No MCP. |
| MA-12-21 | `allow_package_managers` (default false) opens a fixed list of registries/code hosts; must be true whenever `packages` is set, even if the hosts are listed. | Networking | PARTIAL | ui.yaml:20-21 (pypi.org, files.pythonhosted.org, registry.npmjs.org in the suggested list) | NO | |
| MA-12-22 | Package manager hosts (Anthropic-maintained, may change): github.com, api.github.com, codeload.github.com, raw.githubusercontent.com, objects/release-assets.githubusercontent.com, gitlab.com, bitbucket.org; registry.npmjs.org, registry.yarnpkg.com, nodejs.org; pypi.org, files.pythonhosted.org; crates.io, index/static.crates.io, static.rust-lang.org; proxy/sum.golang.org; repo1.maven.org, repo.maven.apache.org, services/plugins/plugins-artifacts.gradle.org; rubygems.org, index.rubygems.org; packagist.org, repo.packagist.org; archive/security.ubuntu.com, ppa.launchpad.net; registry-1.docker.io, auth.docker.io, production.cloudflare.docker.com, download.docker.com, ghcr.io. | Package hosts | PARTIAL | ui.yaml:20-21 | CHECK | Use this exact list if allowlist mode is ever turned on. |
| MA-12-23 | Warning: access is per host, not per operation: any request to an allowed host works, including uploads (`git push`, publishing) with any credential the command supplies; an injection can exfiltrate through an allowed host; set bash to `always_ask` or `auto`, or keep package managers off and list only needed hosts. | Package hosts | PARTIAL | approvals.py:19 (`git push`, `curl`, `wget`, `ssh`, `scp` matched), ui.yaml:58 (network category off in the UI: "the allowlist proxy decides") | CHECK | With full internet in the UI and `network` approvals off, curl/wget uploads run unasked; `git push` still asks (delete category). |
| MA-12-24 | Unrestricted risk: the agent can change things on external sites (post data, submit forms, call APIs); even a GET can change data. | Unrestricted risks | PARTIAL | prompts.py:75-80 (<safety>: anything that changes systems outside /work needs confirm_action) | NO | Prompt-level only. |
| MA-12-25 | Nothing pauses these requests by default (toolset default always_allow). | Unrestricted risks | PARTIAL | ui.yaml:58 | CHECK | Same situation in our UI config. |
| MA-12-26 | Anything in the sandbox can leave it: files, tool outputs, credentials/secrets. | Unrestricted risks | SAME | sandbox.py:116-118 (--clearenv: harness secrets not passed into the sandbox) | NO | |
| MA-12-27 | Fetched content can steer the agent (prompt injection). | Unrestricted risks | SAME | gates.py:87-104 (scan_injection, wrap_untrusted), tools/web.py:13 | NO | |
| MA-12-28 | The agent acts on your behalf: it can break a site's terms of service or create accounts and records. | Unrestricted risks | PARTIAL | prompts.py:75-80 | NO | |
| MA-12-29 | Model behaviour is not a security control: it may act in ways you did not ask, including retrying differently after a block; use network settings and permission policies. | Unrestricted risks | SAME | prompts.py:78-79 ("If the user denies an action, do not look for another way"), cfg:1-8 ("Every policy knob lives here, not inside the model prompt") | NO | |
| MA-12-30 | The safety blocklist is not an allowlist. | Unrestricted risks | N/A | | NO | |
| MA-12-31 | Prefer `limited` + explicit hosts (example: api.example.com + package managers); an agent that only uses web_search/web_fetch does not need unrestricted if its sites can be listed. | Unrestricted risks | DIFFERENT | ui.yaml:18 | OWNER | |
| MA-12-32 | Use `unrestricted` only when sites cannot be listed in advance; then keep secrets and sensitive files out of the sandbox, give only needed credentials, consider bash `always_ask`/`auto`, and watch the events. | Unrestricted risks | PARTIAL | sandbox.py:116-118 (no harness env in sandbox), api.py:110-115 (internet only when the message has Web on) | NO | |
| MA-12-33 | Environments persist until archived or deleted. | Lifecycle | SAME | cfg:45-58 (config) | NO | |
| MA-12-34 | Each session gets its own sandbox; sessions do not share filesystem state. | Lifecycle | DIFFERENT | api.py:94 (Workspace(user, workspace) shared by that user's sessions), prompts.py:38-39 (files persist for later messages in the chat) | NO | Shared per-user workspace is a product choice (documents persist). |
| MA-12-35 | Environments are not versioned; keep your own change record. | Lifecycle | SAME | config files under git | NO | |
| MA-12-36 | List, retrieve, archive (read-only; existing sessions continue), delete (only if no session references it). | Manage | N/A | | NO | |
| MA-12-37 | Cloud sandboxes come with common runtimes, databases and CLI tools (see reference). | Pre-installed | PARTIAL | fixes.py:25-27 (env probe lists tools present) | NO | See MA-13. |

## 13 Cloud sandbox reference
URL: https://platform.claude.com/docs/en/managed-agents/cloud-sandboxes-reference.md | fetched: 2026-10-29 | raw: inv/raw/MA/cloud-sandboxes-reference.txt (107 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 2 |
| Programming languages | 2 |
| Databases | 1 |
| Utilities / System tools / Development tools / Text processing | 1 |
| Document and media processing | 1 |
| Browser automation | 3 |
| Sandbox specifications | 4 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-13-01 | Cloud sandboxes are isolated Linux containers with languages, databases and utilities pre-installed, usable with no install step. | intro | PARTIAL | sandbox.py:115-134 (bwrap with read-only host /usr, /opt), install.sh:9-16 | NO | We reuse the host's tools read-only. |
| MA-13-02 | Self-hosted sandboxes have whatever the worker provides. | intro | N/A | | NO | |
| MA-13-03 | Languages: Python 3.10-3.13 (pip, uv, poetry); Node 20/21/22; Go 1.24/1.25; Rust stable; OpenJDK 21; Ruby 3.1-3.3; PHP 8.3; GCC 13 + Clang (make, cmake, ninja). | Languages | PARTIAL | install.sh:10 (python3), fixes.py:25 (probe: python3 pip git gcc make node ...) | NO | Benchmarks (Terminal-Bench) run in their own task images. |
| MA-13-04 | Python document/data libs for `python3`: NumPy, pandas, Matplotlib, openpyxl, python-docx, python-pptx, pypdf. | Languages | PARTIAL | install.sh:13-14 (matplotlib, pil, openpyxl, docx, numpy, pptx), Dockerfile:5 | CHECK | pandas and pypdf are not in install.sh; verify on the VM before skills rely on them. |
| MA-13-05 | Databases: PostgreSQL 16 and Redis 7 installed but not running; SQLite via bindings. | Databases | PARTIAL | fixes.py:25 (sqlite3 probed) | NO | |
| MA-13-06 | Utilities: git, curl, wget, jq, yq, tar, zip, unzip, tmux, make, cmake, docker (limited), ripgrep, sed, awk, grep, vim, nano, diff, patch. | Utilities | PARTIAL | install.sh:10 (git, tmux), fixes.py:25 | NO | |
| MA-13-07 | Document/media: ffmpeg, ImageMagick, pandoc, LibreOffice headless, Poppler (`pdftotext`, `pdftoppm`) + qpdf, tesseract (English), TeX Live. | Document tools | PARTIAL | Dockerfile:2 (poppler-utils, wkhtmltopdf), install.sh:16 (LibreOffice core/writer/impress) | NO | No tesseract/pandoc/ffmpeg/TeX in install.sh. |
| MA-13-08 | Playwright (Python and Node) with Chromium at `/opt/pw-browsers/chromium` (not on PATH); `PLAYWRIGHT_BROWSERS_PATH=/opt/pw-browsers`. | Browser | DIFFERENT | tools/browser.py:26 (check_page runs Chromium outside the sandbox), cfg:184-192 | NO | Browser runs harness-side by design; the prompt says there is no browser in the sandbox (prompts.py:40-42). |
| MA-13-09 | Use the pre-installed Playwright packages, not another version (it would look for a missing browser build). | Browser | SAME | prompts.py:40-42 (test pages with check_page, not by looking for a browser in bash) | NO | Same failure mode, handled by telling the model where the browser is. |
| MA-13-10 | Firefox and WebKit are not installed. | Browser | N/A | | NO | |
| MA-13-11 | OS Ubuntu 24.04 LTS, x86_64. | Specs | N/A | | NO | Host OS. |
| MA-13-12 | Memory up to 8 GB. | Specs | DIFFERENT | cfg:50 (memory_mb 4096, RLIMIT_AS) | NO | Lower on purpose (GPU box shares RAM with vLLM). |
| MA-13-13 | Disk up to 10 GB. | Specs | PARTIAL | cfg:52 (max_file_mb 2048 per file via RLIMIT_FSIZE) | CHECK | No total workspace quota. |
| MA-13-14 | API-created environments default to `unrestricted`; Claude Studio sandboxes default to `limited`. | Specs | DIFFERENT | cfg:48, cfg:262 (default offline) | NO | |

## 14 Choosing an agent environment
URL: https://platform.claude.com/docs/en/managed-agents/choosing-an-environment.md | fetched: 2026-10-29 | raw: inv/raw/MA/choosing-an-environment.txt (105 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 3 |
| Start with a cloud environment | 1 |
| Compare the options | 1 |
| When to choose a self-hosted sandbox | 3 |
| What a self-hosted sandbox doesn't change | 2 |
| What you take on and give up with a self-hosted sandbox | 2 |
| Differences on Claude Platform on AWS | 1 |
| Differences on Claude Models on Google Cloud (Anthropic managed) | 1 |
| Switch from a cloud environment to a self-hosted sandbox | 3 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-14-01 | An environment decides where tools and code run: in a sandbox (an isolated workspace such as a container). | intro | SAME | sandbox.py:55 | NO | |
| MA-14-02 | Cloud: Anthropic runs a fresh container per session; self-hosted: a worker you run executes bash/file tools and returns results while Claude still decides the next call on Anthropic's side. | intro | SAME | orch:292-300 (_exec_tool), sandbox.py:206 (run) | NO | Ours is "self-hosted" in MA terms: the model and the tools both run locally. |
| MA-14-03 | The agent definition is the same either way; model/prompt/tools live on the agent, not the environment. | intro | SAME | cfg:44-58 (sandbox config separate from llm/prompts) | NO | |
| MA-14-04 | Start with a cloud environment when unsure; choose self-hosted only if tools must run on your infrastructure. | Start | N/A | | NO | |
| MA-14-05 | Comparison: what reaches Anthropic (cloud: history, tool results, sandbox files/state, skills, memory; self-hosted: all but sandbox files/processes); what you operate; network reach; file/repo mounting; memory mount vs worker sync; lifecycle. | Compare | N/A | | NO | Everything stays local for us. |
| MA-14-06 | Self-hosted fits data that cannot leave your network (but tool results still reach the service). | When self-hosted | SAME | cfg:27 (local vLLM), cfg:262 | NO | Fully offline is stronger than self-hosted MA. |
| MA-14-07 | Self-hosted fits reaching non-public internal services; MCP servers are connected by Anthropic, so private ones need an MCP tunnel (research preview). | When self-hosted | N/A | | NO | |
| MA-14-08 | Self-hosted fits running under your own compliance and audit controls. | When self-hosted | SAME | trajectory.py:23 (every step recorded) | NO | |
| MA-14-09 | Either way, history and tool results go to the service; web_search/web_fetch run Anthropic-side. | Doesn't change | N/A | | NO | |
| MA-14-10 | Neither option changes compliance coverage or history retention. | Doesn't change | N/A | | NO | |
| MA-14-11 | Self-hosting makes you the operator: harden the image, control egress, store/rotate the environment key, isolate sessions from each other. | Take on | SAME | sandbox.py:115-134 (bwrap namespaces), sandbox.py:143-168 (rlimits), netproxy.py | NO | |
| MA-14-12 | You give up: `file` and `github_repository` resources (stage files yourself), repo skill discovery, env-var vault credentials, cloud pre-installed runtimes. | Take on | N/A | | NO | |
| MA-14-13 | On Claude Platform on AWS: self-hosted cannot use memory stores, no environment key, no MCP tunnels. | AWS | N/A | | NO | |
| MA-14-14 | On Google Cloud (Anthropic managed): no memory stores in self-hosted, no MCP tunnels, workers use Google Cloud credentials and must be written by you. | Google Cloud | N/A | | NO | |
| MA-14-15 | Switching keeps the agent, API key/credentials, skills, MCP servers and memory stores; adds a `self_hosted` environment, an environment key and a worker; loses the features above. | Switch | N/A | | NO | |
| MA-14-16 | On AWS memory stores do not carry over; on Google Cloud they are unsupported. | Switch | N/A | | NO | |
| MA-14-17 | Reference new environment id in new sessions and deployments. | Switch | N/A | | NO | |

## 15 Start a session (sessions)
URL: https://platform.claude.com/docs/en/managed-agents/sessions.md | fetched: 2026-10-29 | raw: inv/raw/MA/sessions.txt (1137 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 2 |
| Creating a session | 2 |
| Seed the session with initial events | 6 |
| Override agent configuration for a session | 7 |
| Pin the inference geo for a session | 1 |
| Set a session budget | 1 |
| MCP authentication through vaults | 1 |
| Starting the session | 3 |
| Next steps | 0 (links) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-15-01 | A session is an agent instance in an environment that keeps conversation history across interactions. | intro | SAME | api.py:89 (session_id), api.py:96-106 (Orchestrator per session, load_state), orch:255 (follow_up) | NO | |
| MA-15-02 | Two-step lifecycle: create, then send a user event to start; or both at once with `initial_events`. | intro | DIFFERENT | api.py:81-106 (session created on its first chat message) | NO | One call by design. |
| MA-15-03 | A session needs an agent and an environment; an agent id string uses the latest version. | Creating | N/A | | NO | |
| MA-15-04 | An agent object `{"type":"agent","id","version"}` pins a version, to stage rollouts. | Creating | N/A | | NO | |
| MA-15-05 | `initial_events`: optional, processed in order, only `user.message` and `user.define_outcome`, max 50; non-empty starts the loop in the same call (session created `running`). | Seed | N/A | | NO | |
| MA-15-06 | Initial events are not echoed on the create response (list events to see them). | Seed | N/A | | NO | |
| MA-15-07 | Not accepted in initial_events: tool_confirmation/tool_result/custom_tool_result (no turn yet), interrupt (nothing to stop), and `system.message` (only deployments accept it). | Seed | N/A | | NO | |
| MA-15-08 | Each initial event is validated and persisted before the response, in order, with server ids, as if posted right after creation; empty list = omitted; validation is all-or-nothing. | Seed | N/A | | NO | |
| MA-15-09 | Rejections: more than one define_outcome (400), define_outcome without rubric (400), more than 100 file-sourced document blocks in the list (400), body over 32 MB (413). | Seed | N/A | | NO | |
| MA-15-10 | A define_outcome in initial_events follows the normal outcome rules. | Seed | N/A | | NO | |
| MA-15-11 | `agent` can be an id, a pinned object, or `agent_with_overrides` to change model/system/tools/mcp_servers/skills for one session (try a model, grant a tool) without versioning the agent. | Overrides | PARTIAL | api.py:90 (effort per request), api.py:110-115 (Web per message) | NO | |
| MA-15-12 | Override rules: omitted = inherited; null/[] = cleared (fully for system and skills). | Overrides | N/A | | NO | |
| MA-15-13 | `model` can never be cleared (400 `agent_model_required`). | Overrides | N/A | | NO | |
| MA-15-14 | Clearing `tools` is a 400 when effective skills are non-empty, "because skills require the read tool". | Overrides | SAME | subagents.py:33-34 (every subagent tool list keeps load_skill), tools/skill.py:27 | NO | Our skills need load_skill; it is never removed while skills are listed. |
| MA-15-15 | Clearing `mcp_servers` is a 400 while an `mcp_toolset` still references them (override tools in the same request). | Overrides | N/A | | NO | |
| MA-15-16 | A value replaces the agent's value in full (no merge): a tools override must list every tool; a model override drops the agent's effort; unsupported effort = 400; no effort = model default. | Overrides | N/A | | NO | |
| MA-15-17 | Overrides affect only that session; the response's `agent` shows the effective config with the base id and version for tracing. | Overrides | SAME | orch:152-153 (session_start event records effort, workdir, sandbox) | NO | |
| MA-15-18 | A model override sets or clears the session's inference geo pin; validated against `allowed_inference_geos`. | Pin geo | N/A | | NO | |
| MA-15-19 | Optional `budget` at creation (hard list-cost cap, `limit`, cents string, USD); session pauses `budget_reached`; enforced between requests; only at creation. | Budget | DIFFERENT | cfg:67, orch:260-273 | OWNER | See MA-08. |
| MA-15-20 | `vault_ids` at creation reference OAuth credentials for MCP; Anthropic refreshes tokens. | Vaults | N/A | | NO | See MA-25. |
| MA-15-21 | Creating a session without initial events starts no work, but the sandbox starts provisioning immediately so the first tool call does not wait. | Starting | SAME | orch:109 (make_sandbox in the Orchestrator constructor, before the first step) | NO | |
| MA-15-22 | The session is a state machine; events drive execution. | Starting | SAME | events.py:18 (emit), api.py:128-160 | NO | |
| MA-15-23 | See session statuses for the states a session moves through. | Starting | PARTIAL | | NO | See MA-17. |

## 16 Session threads
URL: https://platform.claude.com/docs/en/managed-agents/session-threads.md | fetched: 2026-10-29 | raw: inv/raw/MA/session-threads.txt (839 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 1 |
| Primary thread and session threads | 5 |
| List threads | 2 |
| Interrupt a session thread | 4 |
| Archive a session thread | 3 |
| Primary thread events | 4 |
| Session thread events | 4 |
| Tool permissions and custom tools | 6 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-16-01 | In a multiagent session each agent works in its own session thread; workflow runs create threads too. | intro | SAME | subagents.py:56-66 (own Orchestrator and session id per subagent) | NO | |
| MA-16-02 | The session-level stream is the primary thread: a condensed view of all activity, showing subagent start/end and blocking events such as permission requests, not their full activity. | Primary | PARTIAL | orch tool_start/tool_end events for run_subagent on the parent stream; subagents.py:66 (stream_content=False) | ADOPT | Blocking events are NOT cross-posted: see MA-16-19. |
| MA-16-03 | Session threads are where a specific agent's activity is examined. | Primary | PARTIAL | events.py:18-29 (events kept per subagent session id), trajectory.py:15 (per-session JSONL) | NO | Not exposed in the UI. |
| MA-16-04 | Session status aggregates threads: running if any thread runs; a running workflow run keeps it running; idle when nothing works and a thread waits on the client. | Primary | N/A | | NO | |
| MA-16-05 | One budget is shared by all threads; threads pause independently; each priced at its own model. | Primary | MISSING | subagents.py:62-66 (own HookState per subagent) | CHECK | See MA-08-29. |
| MA-16-06 | At most 25 child threads at a time; idle ones count until archived; the primary does not count; several copies of one subagent are allowed; advisor and workflow-run threads are exempt. | Primary | SAME | cfg:121-124 (subagents_allowed 0/2/4/8 per message), subagents.py:104-108 | NO | |
| MA-16-07 | Listing threads includes the primary (`parent_thread_id` null); `workflow_run_id` set only on run threads. | List | N/A | | NO | |
| MA-16-08 | Filter by `statuses[]` (repeatable); omit for all. | List | N/A | | NO | |
| MA-16-09 | `user.interrupt` with `session_thread_id` stops one thread; without it every non-archived thread including the primary stops; with workflows an interrupt ends no run, and naming a run thread stops nothing; do not rely on it to close a run thread's pending calls. | Interrupt | PARTIAL | api.py:340-346 (cancel stops the whole run task, subagents included) | NO | No per-subagent stop. |
| MA-16-10 | Interrupting a subagent blocked on requires_action closes each pending call with the error result "Tool execution was interrupted before completion. Please retry." and re-emits idle `end_turn` without sampling the model. | Interrupt | PARTIAL | approvals.py:104-108 (a pending confirm resolves False at timeout) | NO | |
| MA-16-11 | Interrupting an idle child (`end_turn` / `budget_reached`) is a no-op; naming a terminated thread is a 400. | Interrupt | N/A | | NO | |
| MA-16-12 | An interrupted child sends no end-of-turn report to the primary; the primary agent waiting on it starts no new turn until something else arrives (user.message or another report). | Interrupt | N/A | | NO | |
| MA-16-13 | Archive a thread when done to free its place under the 25 limit; workflow-run threads are archived by the server and cannot be archived while the run is open. | Archive | N/A | | NO | |
| MA-16-14 | Archive needs the thread `idle` (requires_action counts as idle); interrupt a running thread first. | Archive | N/A | | NO | |
| MA-16-15 | Message events are named relative to the stream: `agent.thread_message_received` = arrived here from another thread; `..._sent` = this thread sent one; a delegated task arrives on the child's stream as received. | Primary events | N/A | | NO | |
| MA-16-16 | Primary-thread events: `session.thread_created` (thread id, agent_name), `thread_status_running`, `thread_status_idle` (stop_reason), `thread_status_terminated` (archived, unrecoverable error, advisor done), `thread_message_received` (from id/name, content), `thread_message_sent` (to id/name, content). | Primary events | PARTIAL | orch tool_start / tool_end for run_subagent (api.py:139-142 show them in the stream) | NO | |
| MA-16-17 | Advisor consultations use the same events under `anthropic.advisor`. | Primary events | N/A | | NO | |
| MA-16-18 | Workflow-run threads on the primary stream: lifecycle events with `workflow_run_id`; their prompts stay on their own streams; `workflow_run.*` events arrive here; their tool calls needing the client are cross-posted. | Primary events | N/A | | NO | |
| MA-16-19 | Critical events are proxied to the primary thread; each thread also has its own stream (`/threads/{id}/stream`) with the same `event_deltas[]` option; child previews never appear on the session-level stream. | Thread events | PARTIAL | events.py:24 (subscribers get one session id or "*"), api.py:192-199 (/events/{session_id}) | NO | A client could subscribe to "<session>-sub..." ids, but nothing announces them. |
| MA-16-20 | On a run thread the first `thread_message_received` is the workflow-written prompt (from = primary thread id, no from_agent_name); its text is not guaranteed, do not parse it; `thread_status_terminated` on the primary says the thread is done; no event records the result it returned. | Thread events | N/A | | NO | |
| MA-16-21 | A thread stream does not replay earlier events, and a new run thread's event list can be empty right after creation: open the stream first, then list events, and skip streamed ids already listed. | Thread events | SAME | events.py:31-39 (subscribe with replay=True replays history first) | NO | Our bus replays history on subscribe, avoiding this race. |
| MA-16-22 | Stream or list a thread's events to inspect its reasoning and tool calls. | Thread events | PARTIAL | events.py:49-50 (history per session id) | NO | |
| MA-16-23 | A subagent's permission request or custom-tool call is cross-posted to the primary thread with `session_thread_id` of the originating thread (idle `requires_action` with event_ids). | Tool permissions | MISSING | approvals.py:102 (approval_request emitted on the subagent's own session id), subagents.py:65 (subagent gets session_id=sid), seva1stchallenge scripts/harness_bridge.py:529 (bridge listens to /events/{parent session} only) | ADOPT | A subagent that runs `rm`, `mail` or other gated bash asks on a channel nobody watches: the request times out after 600 s and is denied (approvals.py:59,104-108). Emit approval/question events on the parent session too (with the subagent id), as MA does. |
| MA-16-24 | Answer with `user.tool_confirmation` (`tool_use_id`) or `user.custom_tool_result` (`custom_tool_use_id`); the server routes it to the right thread; the two copies have different ids, so match on type + tool_use_id. | Tool permissions | SAME | approvals.py:138-143 (resolve by request_id, gate shared by parent and subagents) | NO | Routing would work once the request is visible. |
| MA-16-25 | The session goes idle only when no thread runs, so answer a cross-posted custom tool call as soon as it arrives instead of waiting for session idle. | Tool permissions | N/A | | NO | |
| MA-16-26 | Under `auto`, only the client's user.message counts as intent; nothing in a subagent thread (including the primary agent's messages to it) does. | Tool permissions | SAME | approvals.py:66-88 (classifier ignores who asked) | NO | |
| MA-16-27 | An auto-denied subagent call is not cross-posted; the error appears only on its own thread and the subagent keeps running. | Tool permissions | N/A | | NO | |
| MA-16-28 | A subagent's idle event can arrive before the tool_use events it lists; answer each `ask` call when its own event arrives (an early confirmation can be a 400). | Tool permissions | N/A | | NO | |

## 17 Session operations
URL: https://platform.claude.com/docs/en/managed-agents/session-operations.md | fetched: 2026-10-29 | raw: inv/raw/MA/session-operations.txt (612 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 0 |
| Session statuses | 4 |
| Updating the agent configuration | 6 |
| Updating the session budget | 1 |
| Retrieving a session | 1 |
| Listing sessions | 3 |
| Archiving a session | 2 |
| Deleting a session | 4 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-17-01 | `idle` = waiting for input (user message or tool confirmation); new sessions without initial events start idle; idle with an open workflow run does not mean done. | Statuses | PARTIAL | approvals.py:102 (approval_request while waiting) | NO | No explicit status field; the stream implies it. |
| MA-17-02 | `running` = actively executing. | Statuses | SAME | api.py:131-132 (_run_tasks holds the running task) | NO | |
| MA-17-03 | `rescheduling` = a transient error, retried automatically. | Statuses | SAME | llm.py:184-190 (408/409/429/5xx retried llm.max_retries times with 1 s, 2 s, 4 s waits), cfg:31 | NO | |
| MA-17-04 | `terminated` = unrecoverable error or archived; a session that finishes its work goes idle, not terminated. | Statuses | SAME | orch:246 (error receipt), orch:255 (follow_up continues a finished session) | NO | |
| MA-17-05 | A session's `agent.tools` and `agent.mcp_servers` (incl. permission policies and web domain filters) can be updated mid-session, session-locally, without a new agent version. | Update config | PARTIAL | api.py:110-115 (Web toggle per message changes tools/network) | NO | |
| MA-17-06 | Only tools and mcp_servers can change after creation; model/system/skills need create-time overrides; the inference geo cannot change mid-session. | Update config | SAME | orch:97-154 (system prompt fixed per session so the prefix cache hits, prompts.py:3-6) | NO | |
| MA-17-07 | The configured `system` is fixed for the session; on supporting models, append system-level guidance mid-session with a `system.message` event. | Update config | SAME | prompts.py:3-6 (SYSTEM static; per-turn state arrives as bracketed [Harness note] blocks), prompts.py:44-45 | NO | Same pattern. |
| MA-17-08 | tools/mcp_servers updates fully replace the array: GET, modify, POST back. | Update config | N/A | | NO | |
| MA-17-09 | The session must be idle to update; interrupt a running one and wait for idle. | Update config | SAME | api.py:110-115 (applied between messages) | NO | |
| MA-17-10 | With an open workflow run (running or paused) the update is a 400 even when idle; an interrupt does not end the run; ask the agent to stop its runs or wait. | Update config | N/A | | NO | |
| MA-17-11 | A budgeted session can replace the cap (must exceed consumed cost) or remove it (one-way); both resume budget-paused work. | Budget | N/A | | NO | See MA-08. |
| MA-17-12 | Retrieve a session by id. | Retrieve | SAME | api.py:349-356 (/sessions/{id}) | NO | |
| MA-17-13 | List sessions with `limit`, `next_page` / `prev_page` cursors (null at the ends). | List | PARTIAL | api.py:275-284 (/sessions: newest 100, no paging) | NO | |
| MA-17-14 | Cursors are opaque and encode `order` (`asc`/`desc` by creation, default desc); reusing a cursor with another order, or moving a `created_at` filter past it, is a 400; other params may change. | List | N/A | | NO | |
| MA-17-15 | Filter by `agent_id`. | List | N/A | | NO | |
| MA-17-16 | Archive stops new events but keeps history; a running session cannot be archived (interrupt, wait for idle). | Archive | MISSING | api.py:439-457 (no archive route) | NO | UI-level feature. |
| MA-17-17 | With an open workflow run, archive may 400 or succeed and end the run; ask the agent to stop runs first. | Archive | N/A | | NO | |
| MA-17-18 | Delete is permanent (record, events, sandbox); a running session cannot be deleted (interrupt first); with open runs delete may 400 or succeed with no workflow_run end event. | Delete | MISSING | api.py:439-457 (no delete route); trajectories and state stay in data/ | CHECK | A user-facing "delete chat" that removes trajectory, state and spill files is a privacy feature for a local product. |
| MA-17-19 | Memory stores, vaults, skills, environments and agents are independent and survive session deletion; uploaded Files API files survive. | Delete | SAME | api.py:94-95 (Workspace and Memory are per user, not per session) | NO | |
| MA-17-20 | Files the session produced are scoped to it and deleted with its filesystem: download them first. | Delete | DIFFERENT | prompts.py:38-39 (files persist in the user's /work) | NO | |
| MA-17-21 | An output file written at the end of the last turn can take a few seconds after idle to appear in the session file list; check before deleting. | Delete | N/A | | NO | |

## 18 Session event stream (events-and-streaming)
URL: https://platform.claude.com/docs/en/managed-agents/events-and-streaming.md | fetched: 2026-10-29 | raw: inv/raw/MA/events-and-streaming.txt (1798 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 1 |
| Event types | 3 |
| Stream events | 3 |
| Reconnect without missing events | 1 |
| Send events | 2 |
| Respond when the session goes idle | 4 |
| Answer tool calls that pause the session | 2 |
| Return a custom tool result | 4 |
| Confirm a tool call | 2 |
| Resume an idle session | 4 |
| Interrupt the agent | 4 |
| List past events | 2 |
| Send system messages | 3 |
| Supported models | 2 |
| System messages while a tool call is pending | 1 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-18-01 | Communication is event-based: open a stream to follow, send events to direct, answer when it pauses. | intro | SAME | events.py:12-50, api.py:192-211 (/events, /approve) | NO | |
| MA-18-02 | You send `user.*` events and `system.message`; you receive session, span and agent events. | Event types | PARTIAL | events.py:18 (types: session_start, content, tool_start, tool_end, hook, plan, approval_request, receipt, final ...) | NO | |
| MA-18-03 | Event names follow `{domain}.{action}`. | Event types | DIFFERENT | events.py:18 (flat snake_case names) | NO | Cosmetic. |
| MA-18-04 | Webhook event names differ from stream names (e.g. `session.status_idled` vs `session.status_idle`). | Event types | N/A | | NO | |
| MA-18-05 | A stream delivers only events emitted after it opens, so open it before sending events (race). | Stream | SAME | api.py:129-131 (subscribe registers before the run task first runs), events.py:31-35 (replay option) | NO | |
| MA-18-06 | Errors arrive as `session.error`. | Stream | PARTIAL | orch:246 ("Run stopped by an error" receipt) | NO | |
| MA-18-07 | Response text arrives as buffered `agent.message` events after each model request completes; use event deltas to render while generating. | Stream | DIFFERENT | api.py:135-136 (content chunks streamed token by token) | NO | We stream deltas by default. |
| MA-18-08 | Reconnect without loss: open a new stream, list the full history into a seen-id set, then tail the stream skipping seen ids. | Reconnect | PARTIAL | events.py:35-37 (subscribe replays the in-memory history first) | NO | No event ids to de-duplicate; history lost on restart (MA-01-08). |
| MA-18-09 | Send `user.message` to start or continue work. | Send | SAME | api.py:81-125 | NO | |
| MA-18-10 | Every event has `processed_at`; sent events show null while queued behind earlier events, except define_outcome, custom_tool_result and tool_result (processed on receipt). | Send | N/A | | NO | |
| MA-18-11 | `session.status_idle` carries `stop_reason.type`: `end_turn` (finished or interrupted: send a user.message for more), `requires_action` (answer each blocking call), `budget_reached` (change/remove the budget). | Idle | PARTIAL | orch:81-95 (RunResult.stopped_by: final, budget_stop, loop_stop, ...), subagents.py:40 | NO | Reasons exist internally; not sent to the client as a structured field. |
| MA-18-12 | No event resumes a budget-paused session; changing/removing the budget does. | Idle | DIFFERENT | orch:260-273 | OWNER | |
| MA-18-13 | Resumed budget-paused workflow runs emit `workflow_run.status_running`; interrupt-paused runs stay paused. | Idle | N/A | | NO | |
| MA-18-14 | See budgets for pause events and accepted settle events. | Idle | N/A | | NO | |
| MA-18-15 | Pause sequence for custom tools and confirmations: tool_use event, idle `requires_action` with event_ids, answer each, back to running when all are resolved. | Answer tool calls | SAME | approvals.py:90-111 | NO | |
| MA-18-16 | In multiagent sessions a subagent's blocking events are cross-posted to the primary thread. | Answer tool calls | MISSING | approvals.py:102, subagents.py:65 | ADOPT | Same gap as MA-16-23. |
| MA-18-17 | `agent.custom_tool_use` has name and input; run it and send `user.custom_tool_result` with `custom_tool_use_id` and content. | Custom result | SAME | api.py:202-211 (/approve with request_id + answer) | NO | |
| MA-18-18 | The result can be sent as soon as the tool_use event arrives, before the idle event; a second result for the same call is accepted and ignored. | Custom result | SAME | approvals.py:138-143 (resolve returns False if already done) | NO | |
| MA-18-19 | On reconnect, the latest idle event's `stop_reason.event_ids` lists the calls to answer. | Custom result | PARTIAL | events.py:35-37 (replay shows the pending approval_request) | NO | |
| MA-18-20 | With workflow runs open, a custom tool call can arrive while the session stays running; answer it on arrival. | Custom result | N/A | | NO | |
| MA-18-21 | `user.tool_confirmation` with `tool_use_id` and `result` allow/deny (see permission policies for deny reasons). | Confirm | PARTIAL | api.py:202-211 | ADOPT | Deny message missing (MA-05-31). |
| MA-18-22 | With runs open, answer an `ask` tool_use when it arrives rather than waiting for idle. | Confirm | N/A | | NO | |
| MA-18-23 | Sessions persist between interactions; resume by sending a user.message. | Resume | SAME | orch:173-189 (load_state), api.py:104-105 (session_resumed) | NO | |
| MA-18-24 | History is kept unless the session is deleted. | Resume | SAME | orch:159-171 (state file), trajectory.py:23 | NO | |
| MA-18-25 | When a session goes idle its sandbox is checkpointed: full filesystem, installed packages, created files. | Resume | SAME | api.py:109 (ws.checkpoint before each message), api.py:155,161 (ws.commit after each message), workspace.py:71-98 (checkpoint / rewind_files) | NO | Git checkpoints of /work; installed packages are not in /work. |
| MA-18-26 | Sandbox state is kept only 30 days from sandbox creation (activity does not extend it); after that a resumed session starts fresh; write important artifacts to outputs before then. | Resume | DIFFERENT | | NO | Local disk keeps everything. |
| MA-18-27 | Interrupt with `user.interrupt`, then a `user.message` to redirect (both can go in one request). | Interrupt | PARTIAL | api.py:340-346 (cancel), then a normal new message | NO | Two calls, same effect. |
| MA-18-28 | The call returns once queued; the interrupt applies when the agent processes it (model output stops at once; running tool calls can delay it); then the interrupt event, then idle; then the next turn starts with the redirect message. | Interrupt | PARTIAL | api.py:344 (task.cancel stops at the next await), orch:407-412 (_kill_jobs) | NO | |
| MA-18-29 | The idle reason after an interrupt is `end_turn`; interrupts do not end workflow runs. | Interrupt | N/A | | NO | |
| MA-18-30 | Open workflow runs can keep the session running so the idle event may not come. | Interrupt | N/A | | NO | |
| MA-18-31 | List the full event history of a session. | List events | PARTIAL | events.py:49-50 (in-memory history), trajectory.py:30 (JSONL read) | NO | |
| MA-18-32 | Filter history by `types`. | List events | MISSING | | NO | |
| MA-18-33 | `system.message` (supported models) adds privileged system context for this and later turns: e.g. a different persona, revised constraints, runtime context. | System messages | SAME | prompts.py:44-45 ("Bracketed blocks ... are written by the Arcnave application, not typed by the user ... follow them"), api.py:60-63 (Web on/off notes) | NO | We inject harness notes into the user turn instead of a system role, so the prefix cache keeps hitting. |
| MA-18-34 | Content: 1-1,000 text items, appended as a `role: "system"` turn; it does not replace the top-level system prompt. | System messages | SAME | prompts.py:3-6 (static SYSTEM; per-turn state as notes) | NO | |
| MA-18-35 | Example: "The current timezone of the user is America/New_York." | System messages | MISSING | | CHECK | No current date, time or timezone reaches the model (grep for date/time in prompts.py, orchestrator.py, api.py, context.py: no hits); a one-line note is a known cheap fix (check the other agents' findings). |
| MA-18-36 | Supported models: Fable 5.1, Mythos 5.1, Fable 5, Mythos 5, Opus 5.5, Opus 5, Opus 4.8, Sonnet 5.5, Haiku 5.5; else `model_does_not_support_mid_conversation_system`; subagent models are not checked (primary thread only). | Supported models | N/A | | NO | |
| MA-18-37 | While idle on `requires_action`, a `system.message` must follow a tool result in the same request; alone or with a user.message it is rejected until pending calls are resolved. | Pending tool call | N/A | | NO | |

## 19 Preview responses with event deltas
URL: https://platform.claude.com/docs/en/managed-agents/event-deltas.md | fetched: 2026-10-29 | raw: inv/raw/MA/event-deltas.txt (946 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 2 |
| Opt in to previews | 3 |
| Preview events | 4 |
| Accumulate and reconcile | 4 |
| SDK accumulator helpers | 1 |
| Preview session thread events | 3 |
| Limitations | 4 |
| Troubleshoot previews | 1 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-19-01 | By default text arrives as buffered `agent.message` after each model request; deltas give a live preview. | intro | DIFFERENT | api.py:135-136 (content streamed as it is generated) | NO | |
| MA-19-02 | Previews are best-effort; the buffered message is the authoritative record; a client ignoring previews still gets a complete stream. | intro | PARTIAL | api.py:159-160 (final answer from the run result), orch:660 (receipt) | NO | |
| MA-19-03 | Opt in per connection with `event_deltas[]` = `agent.message` and/or `agent.thinking` (other values or more than 100 values = 400), on the session stream or a thread stream. | Opt in | N/A | | NO | |
| MA-19-04 | A subagent's previews appear only on its own thread stream. | Opt in | SAME | subagents.py:66 (stream_content=False: subagent text is not streamed to the parent chat) | NO | |
| MA-19-05 | Quote the URL in a shell (`[]` is a glob), or percent-encode as `%5B%5D`. | Opt in | N/A | | NO | |
| MA-19-06 | `event_start` carries the upcoming event's type and id; for agent.message it is followed by `event_delta`s (`event_id`, `delta.index`, `content_delta` text). | Preview events | N/A | | NO | |
| MA-19-07 | For `agent.thinking` only `event_start` is sent (no deltas); the buffered agent.thinking carries no thinking content. | Preview events | DIFFERENT | orch:694-696 (reasoning text emitted to the bus), api.py:137-142 (tool calls shown as reasoning_content) | NO | Our UI shows the model's reasoning text; MA never exposes thinking content. Product choice. |
| MA-19-08 | `event_start`/`event_delta` have no id or processed_at of their own, and break the `{domain}.{action}` naming rule. | Preview events | N/A | | NO | |
| MA-19-09 | The delta wire format differs on purpose from Messages API streaming: one event_start, then only deltas, no block start/stop, `content_delta` not `content_block_delta`; Messages API accumulators do not carry over. | Preview events | N/A | | NO | |
| MA-19-10 | Manual pattern: keep preview text in a temp map keyed by (event_id, index); the buffered event is the record. | Accumulate | N/A | | NO | |
| MA-19-11 | Normal per-request order: session.status_running (once per turn), span.model_request_start, event_start, event_deltas, buffered agent.message, span.model_request_end. | Accumulate | N/A | | NO | |
| MA-19-12 | Steps: note the id; append each delta; on the buffered message discard the preview and render the message; on model_request_end close unreconciled previews (errors/interrupts may drop the buffered event but not the span end). | Accumulate | N/A | | NO | |
| MA-19-13 | Guarantees: concatenated deltas are a prefix of the final text (deltas may be shed); at most one event_start per id per connection, and the buffered event is the last thing for that id. | Accumulate | N/A | | NO | |
| MA-19-14 | SDK helpers (`accumulate_managed_agents_event` etc.) do the index bookkeeping; Python/TS/PHP need your own map by id. | SDK helpers | N/A | | NO | |
| MA-19-15 | Each thread stream takes the same parameter; a connection previews only its own thread; child previews are never cross-posted. | Thread events | N/A | | NO | |
| MA-19-16 | Thread stream path is `/threads/{thread_id}/stream` (there is no `/threads/{id}/events/stream`). | Thread events | N/A | | NO | |
| MA-19-17 | Same shapes and pattern on thread streams; one accumulator per connection; the loop ends on `session.thread_status_idle`. | Thread events | N/A | | NO | |
| MA-19-18 | Under load deltas can be shed: you get a contiguous prefix and then nothing more; never treat a preview as final. | Limitations | N/A | | NO | |
| MA-19-19 | No replay on reconnect: deltas go only to the connection that opted in while it is open; a late connection gets none for an in-flight event. | Limitations | SAME | api.py:131 (subscribe replay=False for the live chat) | NO | |
| MA-19-20 | Previews cover assistant text only on that thread; tool use/results and MCP results are never previewed. | Limitations | DIFFERENT | api.py:139-142 (tool start/end shown live) | NO | |
| MA-19-21 | event_start/event_delta are never persisted in any event history. | Limitations | SAME | trajectory.py:23 (records steps, not token deltas) | NO | |
| MA-19-22 | Troubleshooting: no deltas = connection did not opt in or the turn ran on another thread; dropped stream = reconnect procedure; 404 = wrong path/id or no beta header; 400 naming event_deltas = bad value. | Troubleshoot | N/A | | NO | |

## 20 Inspect sessions and track usage (session-observability)
URL: https://platform.claude.com/docs/en/managed-agents/session-observability.md | fetched: 2026-10-29 | raw: inv/raw/MA/session-observability.txt (175 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 1 |
| Inspect a session in the Console | 5 |
| Track usage | 4 |
| Per-thread usage | 1 |
| Read usage from the stream | 2 |
| Enforce a spend limit | 1 |
| Debugging tips | 4 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-20-01 | Inspect sessions in the Console viewer; read `usage` totals; OpenTelemetry tracing is available for observability platforms. | intro | PARTIAL | trajectory.py:14-84 (JSONL per session + summarize_session), api.py:275-284 (/sessions) | NO | No OpenTelemetry (offline). |
| MA-20-02 | The viewer is for Developers and Admins; the Sessions list shows status, agent, token usage, cost, creation time. | Console | PARTIAL | trajectory.py:54 (summarize_session) | NO | |
| MA-20-03 | Timeline minimap with one lane per thread. | Console | N/A | | NO | UI-only. |
| MA-20-04 | Transcript grouped by model request: thinking, tool calls with inputs/results, streamed text; filter, copy or download as JSON. | Console | PARTIAL | trajectory.py:23 (every step recorded as JSON lines) | NO | |
| MA-20-05 | Inspector tabs: Session (metadata, cumulative cost, budget spend), Events (raw JSON, deltas view), Tools (configured tools, call counts, failures, median duration), Resources (mounted files, repos, memory stores and this session's changes, outputs, skills), Threads (status, context size, cost). | Console | PARTIAL | prompts.py:150-157 (receipt: steps, tool calls, tokens, wall time, files touched, interventions) | CHECK | Per-tool failure counts and median duration would help debugging benchmark runs; trajectory has the data. |
| MA-20-06 | `?event={event_id}` deep-links to an event; `ant beta:sessions connect` opens the viewer or follows in a terminal. | Console | N/A | | NO | |
| MA-20-07 | `usage`: uncached input, output, cache reads, cache creation (5m / 1h), list_cost (cents string + currency), active_seconds (overlap counted once), server_tool_use (web_search priced; web_fetch 0, not metered). | Track usage | PARTIAL | orch:149 (prompt/completion/reasoning), hooks.py:336-346 (cached prompt tokens counted at 0.1) | NO | |
| MA-20-08 | Fetch the session after idle to read the latest totals. | Track usage | SAME | orch:660 (receipt at run end) | NO | |
| MA-20-09 | Prompt cache entries use a 5-minute TTL by default; back-to-back turns within it get cache reads. | Track usage | DIFFERENT | prompts.py:3-6 (vLLM prefix cache, no TTL) | NO | |
| MA-20-10 | `stats.active_seconds` sums each thread's own active time (no overlap merge). | Track usage | N/A | | NO | |
| MA-20-11 | Per-thread usage has its own list_cost and active_seconds, rounded independently, without runtime cost; the session figure is authoritative. | Per-thread | MISSING | subagents.py:86-91 (subagent result has no token count) | CHECK | Subagent tokens are not reported in the parent's receipt. |
| MA-20-12 | `session.usage` carries the same snapshot (plus budget) on the stream and in history. | From stream | PARTIAL | orch:660 | NO | |
| MA-20-13 | It is emitted right before every idle and when a thread pauses at the budget, not on a timer. | From stream | SAME | orch:660, orch:246 | NO | |
| MA-20-14 | Enforce a spend limit with a session budget, not by polling usage and stopping the session yourself. | Spend limit | SAME | hooks.py:140-183 (harness-side cap) | NO | |
| MA-20-15 | Debug: check `session.error` events. | Debugging | SAME | orch:246 | NO | |
| MA-20-16 | Debug: review tool results; failures often explain odd behaviour (Tools tab shows failures). | Debugging | PARTIAL | hooks.py:253-289 (after_tool tracks errors and repeats) | NO | |
| MA-20-17 | Debug: add logging instructions to the system prompt so the agent summarizes what it did and found. | Debugging | SAME | prompts.py:87 ("Say plainly what is not done or still uncertain") | NO | |
| MA-20-18 | Debug: see troubleshoot previews for delta issues. | Debugging | N/A | | NO | |

## 21 Security risks and sandbox boundaries (secure-deployment-risks)
URL: https://platform.claude.com/docs/en/managed-agents/secure-deployment-risks.md | fetched: 2026-10-29 | raw: inv/raw/MA/secure-deployment-risks.txt (70 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 0 |
| Why this matters | 9 |
| What the sandbox can and cannot do | 9 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-21-01 | Hidden instructions in content the agent reads (prompt injection) can steer it; Claude resists it, but model behaviour is not a security control; settings limit the damage if it succeeds. | Why | SAME | gates.py:87-104 (scan_injection, wrap_untrusted), cfg:6-7 ("Every policy knob lives here, not inside the model prompt") | NO | |
| MA-21-02 | Claude can take an unexpected step while pursuing the task (e.g. use a reachable tool or credential to get past an obstacle); settings limit its reach and an offline reviewer can flag it. | Why | PARTIAL | prompts.py:78-79 (denied action: do not look for another way), sandbox.py:116-118 (no harness secrets in the sandbox) | NO | |
| MA-21-03 | Risk: untrusted input steers the agent (e.g. a ticket says cancel every order) -> smallest tool set, keep untrusted input away from powerful tools, approvals for risky actions. | Why | PARTIAL | subagents.py:34 (read-only checker kind), approvals.py:66-88 | NO | |
| MA-21-04 | Risk: sandbox code uses a credential (sends the key out, or reads all customers' data) -> credentials in vaults, limited networking, approvals. | Why | SAME | sandbox.py:116-118 (--clearenv: ARCNAVE_API_TOKEN and other harness variables do not enter the sandbox) | NO | |
| MA-21-05 | Risk: an open network lets data out (bash posts a file) -> limited networking and the web_fetch domain list. | Why | PARTIAL | ui.yaml:18 (full internet when Web is on), ui.yaml:58 (no network approvals) | OWNER | Owner chose open internet for the UI; see MA-12-23. |
| MA-21-06 | Risk: Claude takes an unexpected step -> all deployment settings plus an offline reviewer. | Why | MISSING | | CHECK | See MA-22-02. |
| MA-21-07 | The settings lower risk but do not remove it: never put data in the sandbox that must not leave; the agent can still put readable data into its reply or tool output. | Why | SAME | gates.py:64-85 (scan_pii on outputs/notes) | NO | |
| MA-21-08 | Limit a key's permissions at the issuing service; these settings do not. | Why | N/A | | NO | |
| MA-21-09 | The settings do not secure custom tools, MCP servers or self-hosted infrastructure. | Why | N/A | | NO | |
| MA-21-10 | The agent loop, session history and vault secrets live outside the sandbox by design (links to "Scaling Managed Agents"). | Sandbox | SAME | orch (loop in the harness process), cfg:130-137 (state, trajectories under data/, outside /work), sandbox.py:119 (only /work bound read-write) | NO | Same split as MA. |
| MA-21-11 | Agent loop runs server-side, limited by tool set, permission policies and budget. | Sandbox | SAME | orch:448, hooks.py:140-183 | NO | |
| MA-21-12 | bash and file tools run in the sandbox (per-session container), limited by networking, tool set and permission policies. | Sandbox | SAME | tools/shell.py:128-172 via sandbox.py:206 | NO | File tools read/write host paths under /work through host_path (sandbox.py:260-278). |
| MA-21-13 | web_search/web_fetch run server-side, limited by their domain list, org settings and (limited env) allowed hosts. | Sandbox | PARTIAL | tools/web.py:1-14 | ADOPT | Needs the domain list (MA-04-01). |
| MA-21-14 | `web_fetch` opens only URLs that have already appeared in the session. | Sandbox | MISSING | tools/web.py (no check that the URL appeared in the conversation) | ADOPT | Key anti-exfiltration rule (also Claude's own WebFetch rule): without it an injected page can make the agent fetch `https://evil.example/?data=<secret>`. Check the URL (or its host) against URLs seen in user messages, tool results and fetched pages. |
| MA-21-15 | Vault secrets stay outside the sandbox: MCP credentials never enter it; env-var credentials appear as placeholders to code; limited by target URL / allowed hosts and injection location. | Sandbox | N/A | | NO | No vaults; see MA-25. |
| MA-21-16 | Session history is server-side until deleted, protected by workspace keys, Console roles and deletion. | Sandbox | PARTIAL | api.py:462-481 (_TokenGate: every route except /health needs api_token when set) | NO | |
| MA-21-17 | Custom tools run in your application, limited by your code. | Sandbox | SAME | tools/user.py | NO | |
| MA-21-18 | In cloud environments sessions do not share filesystem state; a memory store attached to several sessions is shared. | Sandbox | DIFFERENT | api.py:94 (one workspace per user shared by that user's sessions) | NO | |
| MA-21-19 | The limits do not replace each other: restricting hosts does not stop the agent using a credential on an allowed host. | Sandbox | SAME | | NO | Design principle; noted. |

## 22 Review and monitor agent sessions (secure-deployment-monitoring)
URL: https://platform.claude.com/docs/en/managed-agents/secure-deployment-monitoring.md | fetched: 2026-10-29 | raw: inv/raw/MA/secure-deployment-monitoring.txt (73 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 1 |
| Optionally have an offline reviewer read every transcript | 2 |
| Monitor sessions and review retention | 12 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-22-01 | Optionally review each session's events with an offline job; watch webhooks for sessions needing attention; delete sessions you no longer need. | intro | PARTIAL | trajectory.py:14-84 | NO | |
| MA-22-02 | An offline reviewer is a separate job that reads each session's events after the fact; Claude reads them because long sessions are too long for people; it flags behaviour beyond what the agent was granted (cookbook "security review recipe"). | Offline reviewer | MISSING | queue.py:43 (a nightly job kind could run it), systemd/arcnave-nightly.service | CHECK | A nightly "read yesterday's trajectories and flag out-of-scope actions" job fits the existing queue; needs a prompt and a test. |
| MA-22-03 | Use the cookbook recipe for prompt, setup and code. | Offline reviewer | N/A | | NO | Linked source. |
| MA-22-04 | Subscribe to attention webhooks and verify each delivery's signature. | Monitor | N/A | | NO | |
| MA-22-05 | Watch `session.status_idled` (fires on every idle, e.g. waiting for approval). | Monitor | PARTIAL | approvals.py:102 (approval_request event) | NO | |
| MA-22-06 | Watch `session.budget_reached` and `session.status_terminated`. | Monitor | PARTIAL | hooks.py:173-176 (budget_stop intervention), orch:871-873 (_log_hook) | NO | |
| MA-22-07 | Watch `deployment_run.failed` and `deployment.paused` for scheduled runs. | Monitor | PARTIAL | queue.py:100-128 (job status) | NO | |
| MA-22-08 | Watch `vault_credential.refresh_failed`. | Monitor | N/A | | NO | |
| MA-22-09 | Denied or paused tool calls show in `evaluated_permission` on tool_use events (in multiagent sessions, list each thread's events too). | Monitor | PARTIAL | orch:591 (denied=True in trajectory) | NO | |
| MA-22-10 | Use the Console session viewer to see what an agent did. | Monitor | PARTIAL | ui/index.html (event timeline) | NO | |
| MA-22-11 | To see why a session went idle: list events with types=session.status_idle, order=desc, limit=1; `requires_action` lists the blocking event ids; in self-hosted, a tool_use can wait for the sandbox result; with runs open, answer calls on arrival. | Monitor | N/A | | NO | |
| MA-22-12 | Webhook deliveries can be missed: also list sessions on a schedule and check idle ones. | Monitor | N/A | | NO | |
| MA-22-13 | Retention: history kept until the session is deleted (archive keeps it; copy events to your own logs before deleting; running sessions cannot be deleted). | Retention | PARTIAL | trajectory.py:23 (kept indefinitely) | NO | |
| MA-22-14 | Retention: sandbox state 30 days from creation; session-produced files deleted with the session; uploads, memory stores and vaults deleted separately. | Retention | N/A | | NO | |
| MA-22-15 | With self-hosted sandboxes, local copies of tool inputs/outputs are yours to keep or delete; Managed Agents is not ZDR/HIPAA eligible. | Retention | N/A | | NO | |

## 23 Secure your Managed Agents deployment (secure-deployment)
URL: https://platform.claude.com/docs/en/managed-agents/secure-deployment.md | fetched: 2026-10-29 | raw: inv/raw/MA/secure-deployment.txt (885 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro + summary table + managed-agents-secure command) | 4 |
| Choose where the agent runs | 5 |
| Limit the network | 9 |
| Keep credentials in vaults | 9 |
| Restrict web search and web fetch | 10 |
| Approve risky actions | 10 |
| Give the agent the smallest tool set | 7 |
| Keep untrusted input away from powerful tools | 11 |
| Set limits and a way to stop | 9 |
| Next steps | 0 (links) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-23-01 | The guide lists the limiting settings most important first: where it runs; limited network; credentials in vaults; web allowlists; approvals; smallest tool set; untrusted input away from powerful tools; budgets and a stop path; optional offline reviewer; monitoring and retention. | intro | PARTIAL | (see rows below) | NO | |
| MA-23-02 | Summary recommendations: cloud unless tools must run on your infra; `limited` with only needed hosts; env-var credentials in headers only + limited hosts; Workload Identity Federation or a one-workspace key; allowlists on each web tool; `auto` on bash/write/edit/web_fetch/read-only MCP, `always_ask` where changes cannot be undone outside the sandbox or relayed end-user text alone should not trigger them; `default_config.enabled: false`; no agent reading untrusted input holds an always_allow tool that writes, runs commands or changes records; a budget sized to the expected run; scheduled offline review; alerts on idle/budget/terminated. | intro | PARTIAL | | CHECK | The UI config is the gap: full internet + no network approvals + no web_fetch allowlist. |
| MA-23-03 | Claude Code's Claude API skill has `/claude-api managed-agents-secure`, which checks an agent, environments and vaults against this guide, changes nothing, and reports each setting with its recommended value and open questions. | intro | N/A | | NO | |
| MA-23-04 | Update Claude Code and set up the `ant` CLI before running it. | intro | N/A | | NO | |
| MA-23-05 | Where tools run decides who secures the sandbox. | Where it runs | SAME | sandbox.py (we secure it) | NO | |
| MA-23-06 | Self-hosted: set equivalent network limits in your own firewall; the firewall does not limit the MCP servers an agent declares, so review them. | Where it runs | SAME | sandbox.py:121-124 (--unshare-net), netproxy.py | NO | |
| MA-23-07 | Self-hosted: web tools run Anthropic-side, so limit them with their domain lists. | Where it runs | MISSING | tools/web.py | ADOPT | Our web_fetch runs harness-side, also outside the sandbox network; same need (MA-04-01). |
| MA-23-08 | Self-hosted: env-var credentials not supported yet; isolation and hardening are yours. | Where it runs | SAME | sandbox.py:115-168 | NO | |
| MA-23-09 | Neither option changes compliance coverage or retention. | Where it runs | N/A | | NO | |
| MA-23-10 | Use `limited` with only needed hosts; always set `networking` explicitly (omitting it may give unrestricted). | Network | DIFFERENT | ui.yaml:18 | OWNER | Owner decision; config.yaml:12 keeps benchmarks offline. |
| MA-23-11 | Attached files, memory stores and repos stay available whatever allowed_hosts says. | Network | SAME | sandbox.py:119 (/work bound) | NO | |
| MA-23-12 | Example: support agent allows only `help.example.com` (order lookup is a custom tool and needs no host). | Network | N/A | | NO | |
| MA-23-13 | `allowed_hosts`: only hosts the agent needs, including each trusted MCP server host. | Network | PARTIAL | cfg:58 (proxy_domains) | NO | |
| MA-23-14 | `allow_package_managers`: false unless `packages` requires it; it opens every repo and path on github.com/gitlab.com/bitbucket.org where anyone can publish and the sandbox can upload; if packages install at run time, list only the registry hosts needed. | Network | PARTIAL | ui.yaml:20-21 (suggested list has pypi/npm, no github) | NO | |
| MA-23-15 | `allow_mcp_servers`: false, list each trusted MCP host in allowed_hosts (MCP connects from Anthropic's servers; the check runs on session create and on mcp_servers updates). | Network | N/A | | NO | |
| MA-23-16 | The package/MCP flags add no hosts for web tools; each listed host is open to sandbox code too. | Network | N/A | | NO | |
| MA-23-17 | Warning: access is per host, not per operation: uploads like git push and publishing work, with any credential the command supplies, even one hidden in text the agent reads. | Network | PARTIAL | approvals.py:19 (git push asks under "delete"), ui.yaml:58 | CHECK | |
| MA-23-18 | List only hosts you operate or trust; avoid `*.` wildcards and shared-hosting domains where anyone can publish. | Network | PARTIAL | cfg:189-191 (browser allowlist names CDNs), ui.yaml:23 (browser allowed_domains "*") | CHECK | check_page in the UI may load any site. |
| MA-23-19 | After tightening an environment, start new sessions and stop running ones (they keep the old limits). | Network | SAME | cfg:352-356 (settings read at process start) | NO | Restart the harness after a config change. |
| MA-23-20 | Store every secret in a vault; env-var credentials injected in request headers only, limited to the key's hosts; sandbox code sees a placeholder; the real secret is swapped in only on outgoing HTTPS to allowed hosts (unless a service echoes it back); an `unrestricted` credential is swapped in for any host the sandbox can reach. | Vaults | N/A | | NO | No vaults; we pass no secrets into the sandbox at all (sandbox.py:116-118). |
| MA-23-21 | `injection_location` `{"header": true, "body": false}` after checking the service reads a header (bodies are built from content the agent reads; name both fields: omitting the object enables both; an update changes only sent fields); code can still use the key on every allowed host. | Vaults | N/A | | NO | |
| MA-23-22 | Credential `networking` `limited` with exact hosts (responses come back unredacted: avoid wildcards, shared hosting, header-echo hosts); it does not open the host, the environment must also allow it. | Vaults | N/A | | NO | |
| MA-23-23 | Give keys only the permissions the agent needs; GitHub tokens fine-grained with minimum permissions, write only if it must push. | Vaults | N/A | | NO | |
| MA-23-24 | Keep keys out of system prompts, agent definitions and messages. | Vaults | SAME | prompts.py:32-96 (no keys), sandbox.py:116-118 | NO | |
| MA-23-25 | Never give the agent a Claude API key or access token: sandbox code could call the API directly (start/delete sessions, web tools) outside tool settings, approvals and budget; in `limited` it needs api.anthropic.com in allowed_hosts. | Vaults | SAME | sandbox.py:116-118 (--clearenv; LLM api_key and ARCNAVE_API_TOKEN stay in the harness), cfg:27-29 | CHECK | The vLLM endpoint 127.0.0.1:8000 is reachable from the sandbox only when the sandbox shares the host network (ui.yaml network: true); verify that sandbox code cannot call vLLM or the harness API (127.0.0.1:8900) directly. |
| MA-23-26 | Fetch third-party tokens yourself and store them; a token that sandbox code fetches with a stored secret comes back unredacted. | Vaults | N/A | | NO | |
| MA-23-27 | Separate workloads of different trust into workspaces; limit each workload to one workspace (Workload Identity Federation short-lived tokens, else a one-workspace key). | Vaults | N/A | | NO | |
| MA-23-28 | `allowed_domains` on web_fetch is a security control: any fetched URL can carry data to its site. | Web | MISSING | tools/web.py | ADOPT | MA-04-01. |
| MA-23-29 | On web_search set allowed_domains to trusted-accuracy sites; it does not stop the query reaching the provider; it limits which sites' text reaches the agent; set it on both tools in every environment type. | Web | N/A | | NO | No search (owner). |
| MA-23-30 | `blocked_domains` blocks only listed hosts + subdomains; content can still arrive via archives, caches, mirrors or related domains; do not rely on it for security; use allowlists. | Web | N/A | | NO | Guidance for MA-04-01: prefer an allowlist. |
| MA-23-31 | Admin Capabilities settings apply in sessions: tool off = error result, session continues; both org and tool lists must pass. | Web | SAME | tools/web.py:43-44 | NO | |
| MA-23-32 | In `limited` environments allowed_hosts also limits web tools: entry outside allowed_hosts = 400 at session create (deployment-started sessions are created anyway and the tool returns nothing from those hosts); tool with no list = only allowed_hosts; empty allowed_hosts = nothing; adding a host for a web tool also opens it to the sandbox. | Web | N/A | | NO | |
| MA-23-33 | Matching differs: allowed_hosts `example.com` = exact host only, `*.example.com` = subdomains only; tool `example.com` = host + subdomains; list both forms in allowed_hosts for a site and its subdomains; a tool entry `example.com` with only `*.example.com` in allowed_hosts passes creation but returns nothing from the apex. | Web | DIFFERENT | netproxy.py:43-46 | NO | |
| MA-23-34 | web_fetch opens only URLs that already appeared in the session. Yes: user message text (incl. relayed end-user text), define_outcome description, web search result addresses, text of an earlier fetched page (not PDF) showing the full URL, a custom tool result from a direct call (unless `is_error`). No: system prompt, agent config incl. allowed_domains, Claude's own output, bash/sandbox tool output, MCP results, files attached to a user message. | Web | MISSING | tools/web.py (no provenance check) | ADOPT | Same as MA-21-14. Our sources: user message text and earlier web_fetch page text = Yes; bash output, files, the model's own text = No. |
| MA-23-35 | In multiagent sessions a URL from another agent is openable only if it reached that agent from a Yes source; a direct custom-tool result counts even if Claude wrote its text; URLs count without `https://` (e.g. `example.com/docs`); links shown as words may not be openable; send a needed URL in a user message. | Web | MISSING | | ADOPT | Part of MA-23-34. |
| MA-23-36 | The rule reduces injected text building URLs that carry private data; user text, results, pages and tool results can still add URLs, so keep allowed_domains set; the Messages API has a similar rule with a different source list. | Web | MISSING | | ADOPT | |
| MA-23-37 | A web_fetch domain list does not limit bash; limit the network as well. | Web | SAME | netproxy.py (separate sandbox control) | NO | |
| MA-23-38 | Policy: `auto` on bash/write/edit/web_fetch and read-only MCP tools; `always_ask` on a tool whose effects cannot be undone outside the sandbox, or that should not run just because relayed end-user text asks. | Approvals | PARTIAL | approvals.py:66-88 (destructive / delete / send / network categories on bash), cfg:240 (always_ask: delete_upload, send) | NO | |
| MA-23-39 | read/glob/grep `always_allow` (they change nothing). | Approvals | SAME | tools/fs.py:205,392,496 (read_only=True tools never gated) | NO | |
| MA-23-40 | bash/write/edit `auto` (default always_allow runs everything); `always_ask` on bash if you relay end-user text. | Approvals | PARTIAL | approvals.py:68-88 (only bash is classified; write/edit inside /work are reversible via git checkpoints, api.py:109) | NO | |
| MA-23-41 | web_fetch `auto`: a fetched URL can carry data out. | Approvals | MISSING | tools/web.py (no approval, no allowlist, no provenance) | ADOPT | Covered by MA-23-34 + MA-04-01; no prompt needed if those exist. |
| MA-23-42 | web_search `always_ask` if the agent handles data you would not send in a query, else always_allow. | Approvals | N/A | | NO | |
| MA-23-43 | Read-only MCP tools `auto` per tool; MCP write tools `always_ask` (the default; keep it so newly added server tools still wait). | Approvals | N/A | | NO | |
| MA-23-44 | Custom tools: your code decides; policies do not apply. | Approvals | SAME | tools/user.py | NO | |
| MA-23-45 | Pair `auto` with limited networking, a narrow key, a budget and an idle alert; `auto` is not a human checkpoint. | Approvals | PARTIAL | cfg:67 (budget) | NO | |
| MA-23-46 | auto treats user.message text and define_outcome descriptions (incl. relayed end-user text) as your instruction. | Approvals | N/A | | NO | |
| MA-23-47 | A paused session waits forever, so unattended sessions need a client that answers or interrupts. | Approvals | SAME | approvals.py:59,104-108 (timeout_s 600 -> denied), approvals.py:96-98 (deny_all for headless) | NO | |
| MA-23-48 | Review each paused call before allowing it: a client that auto-allows everything equals always_allow. | Approvals | SAME | approvals.py:51-55 (_approved: only True or an explicit yes counts) | NO | |
| MA-23-49 | Smallest tool set: `default_config.enabled: false`, enable only what is needed (the toolset enables all eight by default). | Smallest tool set | SAME | tools/__init__.py:10-12 (explicit allowlist), subagents.py:33-37 | NO | |
| MA-23-50 | Tool powers: bash runs any command incl. requests to allowed hosts; write/edit change files; read/glob/grep read; web tools return web content via Anthropic. | Smallest tool set | N/A | | NO | |
| MA-23-51 | Example support agent: read + write + web_fetch (allowlisted to help.example.com, `auto`), a narrow custom `lookup_order` tool, no bash and no credential; `always_ask` in default_config so tools enabled later default to asking. | Smallest tool set | N/A | | NO | |
| MA-23-52 | An agent update replaces the whole tools array; it reaches only new sessions: repoint deployments (they pin versions), update agents that list it, update existing idle sessions' tools; in multiagent sessions new web lists on the session agent apply to all agents from their next turn, but their tools and policies do not change. | Smallest tool set | N/A | | NO | |
| MA-23-53 | MCP: a toolset enables every server tool by default; set default enabled false and enable named tools so later-added tools stay off; remove unused servers. | Smallest tool set | N/A | | NO | |
| MA-23-54 | Custom tools: validate each call's input in your application and limit what it can touch. | Smallest tool set | SAME | tools/base.py:70-88 (args filtered to the signature, errors returned as text), tools/base.py:91-107 (paths resolved inside the workspace) | NO | |
| MA-23-55 | Check which tools/credentials an agent holds whenever it reads untrusted input (text someone outside your team can write). | Untrusted input | PARTIAL | gates.py:101-104 (wrap_untrusted) | NO | |
| MA-23-56 | Untrusted input = web pages, search results, tickets, emails, repo files, uploads, MCP results, relayed end-user messages; powerful tools = bash, write, edit, web_fetch, web_search, MCP/custom tools that write or send, any tool using a credential. | Untrusted input | PARTIAL | gates.py:31-42 (_INJECTION patterns), tools/web.py:13 | NO | Uploaded bank statements and PDFs are untrusted input in our product. |
| MA-23-57 | Tickets/emails/uploads + bash with a credential: replace bash with a single-purpose custom tool, or `always_ask` each bash call. | Untrusted input | PARTIAL | sandbox.py:116-118 (no credentials in the sandbox) | NO | Without credentials, the remaining risk is exfiltration over the network. |
| MA-23-58 | Web pages/search + writing files or changing records: turn off web tools or limit them to trusted sites. | Untrusted input | PARTIAL | api.py:110-115 (web only when the user turns Web on for the message) | NO | |
| MA-23-59 | MCP/repo files + MCP write tools: keep always_ask and enable only needed tools. | Untrusted input | N/A | | NO | |
| MA-23-60 | Mounted repo + any tool: mount only trusted repos; `read` loads `.claude/skills` as instructions with no review. | Untrusted input | SAME | skills.py:63-73 (skills only from the admin skills_dir) | NO | |
| MA-23-61 | Untrusted input + memory store writes: attach read_only unless writing is needed (default read_write; later sessions trust saved text). | Untrusted input | SAME | memory.py:31-58 (agent has no memory write path) | NO | |
| MA-23-62 | In cloud environments, `read` can auto-load `CLAUDE.md` and `AGENTS.md` from the file's directory and parents up to the working directory, plus `@path` references up to five deep (anywhere, e.g. `@/etc/hosts`); only disabling `read` stops it; treat outside-writable repos, packages and archives as untrusted. | Untrusted input | DIFFERENT | grep CLAUDE.md / AGENTS.md in harness/: no hits | NO | Our read tool never loads instruction files, so uploaded archives cannot inject instructions this way. Keep it that way. |
| MA-23-63 | When an agent must read untrusted input and act, use one of: split reading from acting (lead + fetcher + writer), one narrow custom tool that your app checks and that holds the credential, or a person in the loop (`always_ask`). | Untrusted input | PARTIAL | subagents.py:27-31,34 (read-only checker kind exists; no web-only "fetcher" kind) | CHECK | |
| MA-23-64 | Split design: lead with no built-in tools that lists fetcher and writer; fetcher has only web tools with allowlists and returns short results in a set format; writer has write/command tools on auto/always_ask and no web tools. | Untrusted input | MISSING | subagents.py:44-48 (web_fetch is added to every subagent kind when Web is on) | CHECK | A writer kind without web_fetch would match this design; benefit unproven for our product. |
| MA-23-65 | The fetcher's output is built from untrusted pages and may be passed to the writer, so keep the writer's tools on auto/always_ask; the fetcher can still leak to its allowlisted sites and the search provider. | Untrusted input | N/A | | NO | |
| MA-23-66 | Agents in one session share sandbox, files and vault credentials, so the split separates only tools and conversations; for a stronger split use two sessions with separate environments/vaults and pass only fixed fields (e.g. an order id). | Untrusted input | SAME | subagents.py:61-66 (shared /work) | NO | Same property; noted. |
| MA-23-67 | Set a budget on each session and decide in advance how to stop the agent. | Limits | SAME | cfg:67, api.py:340-346 (stop button) | NO | Owner decisions: 600K per message and the stop button. |
| MA-23-68 | Controls: session budget (spend can pass the cap because in-flight requests and their tool calls complete); deployment budget per session; `user.interrupt` stops the model at once, a running tool call may finish, session goes idle and resumes on the next message, ends no workflow run; archive (keeps history, blocks events) or delete (permanent); pause (no new scheduled runs, manual allowed) or archive a deployment (permanent; running sessions continue); archiving a vault/credential removes the secret from running sessions after a delay (interrupt them too; already-fetched tokens stay). | Limits | PARTIAL | api.py:340-346 (cancel), orch:407-412 (_kill_jobs), queue.py:58 (cancel job) | NO | |
| MA-23-69 | Stop procedure: 1 interrupt alone; 2 pause (or archive) the deployment; 3 rotate a possibly exposed key; 4 with runs open, ask the agent to stop them; 5 wait for idle; 6 archive, delete later. | Limits | PARTIAL | api.py:340-346, queue.py:58-61 | NO | |
| MA-23-70 | An interrupt does not undo what was done or sent; archiving an agent does not stop its running sessions. | Limits | SAME | workspace.py:86-92 (rewind restores /work files only) | NO | |
| MA-23-71 | Budget amount is whole cents as a string; cannot be added later; removal is permanent. | Limits | N/A | | NO | |
| MA-23-72 | A budget caps spend, not behaviour before the cap; separate trust levels by workspace. | Limits | N/A | | NO | |

## 24 MCP connector
URL: https://platform.claude.com/docs/en/managed-agents/mcp-connector.md | fetched: 2026-10-29 | raw: inv/raw/MA/mcp-connector.txt (411 lines) | method: curl-md

The harness has no MCP client (grep "mcp" in harness/: no hits), and the product is offline-first. Every MCP rule below is MISSING or N/A; none is adopted unless the owner wants MCP.
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 2 |
| Declare MCP servers on the agent | 3 |
| `mcp_servers` field reference | 3 |
| Configure which MCP tools are available | 4 |
| MCP tool output handling | 1 |
| Provide authentication at session creation | 3 |
| Handle connection and authentication failures | 3 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-24-01 | MCP servers give the agent external tools, data and services through a standard protocol. | intro | MISSING | | NO | Offline product. |
| MA-24-02 | Split: the agent declares servers by name and URL; the session supplies auth via a vault; secrets stay out of reusable agent definitions. | intro | N/A | | NO | |
| MA-24-03 | Each server: `type: "url"`, unique `name`, `url`; no tokens at this stage. | Declare | N/A | | NO | |
| MA-24-04 | Each declared server needs a matching `mcp_toolset` (`mcp_server_name` = server name). | Declare | N/A | | NO | |
| MA-24-05 | The MCP toolset defaults to `always_ask`. | Declare | N/A | | NO | |
| MA-24-06 | `name` 1-255 chars, unique, used in tools and on MCP tool events; `url` up to 2,048 chars (transport requirements in the reference). | Field reference | N/A | | NO | |
| MA-24-07 | Up to 20 MCP servers per agent; names unique. | Field reference | N/A | | NO | |
| MA-24-08 | Every server must be referenced by a toolset and every toolset must reference a server (no unreferenced or dangling entries). | Field reference | N/A | | NO | |
| MA-24-09 | `mcp_toolset` takes `default_config` and `configs` (only `name`, `enabled`, `permission_policy`; no `type`; web settings do not apply); `name` is the bare tool name from the server. | Configure tools | N/A | | NO | |
| MA-24-10 | All server tools are enabled by default; `default_config.enabled: false` + named tools on keeps later-added tools off until reviewed. | Configure tools | N/A | | NO | |
| MA-24-11 | Or keep defaults and disable single tools (e.g. `delete_repository`). | Configure tools | N/A | | NO | |
| MA-24-12 | See the general toolset pattern and MCP permission handling. | Configure tools | N/A | | NO | |
| MA-24-13 | MCP tool output over 100,000 characters (~25,000 tokens) is written to a sandbox file; the model gets a truncated preview with the path. | Output handling | SAME | tools/base.py:125-156 (same spill rule for every tool) | NO | |
| MA-24-14 | Pass `vault_ids` at session creation for MCP credentials. | Auth | N/A | | NO | |
| MA-24-15 | With `limited` networking, an MCP host outside allowed_hosts fails session creation (400) unless `allow_mcp_servers: true`. | Auth | N/A | | NO | |
| MA-24-16 | Credentials match by normalized URL (case, default port, trailing slash ignored; path, subdomain, non-default port matter); no match = connect unauthenticated; types `static_bearer`, `mcp_oauth`. | Auth | N/A | | NO | |
| MA-24-17 | Session creation does not validate MCP connectivity or credentials (only the host check); an unreachable server or rejected credential still lets the session start. | Failures | N/A | | NO | |
| MA-24-18 | Failures emit `session.error` with `mcp_server_name` and `retry_status`: `mcp_connection_failed_error` (network, timeout, non-auth HTTP) or `mcp_authentication_failed_error` (rejected, missing, or failed OAuth refresh). | Failures | N/A | | NO | |
| MA-24-19 | You choose to block, rotate the credential or continue without that server; the connection is retried on the next idle-to-running transition. | Failures | SAME | tools/base.py:87-88 (a failing tool never stops the session) | NO | Same "degrade, do not crash" principle. |

## 25 Authenticate with vaults
URL: https://platform.claude.com/docs/en/managed-agents/vaults.md | fetched: 2026-10-29 | raw: inv/raw/MA/vaults.txt (1152 lines) | method: curl-md

The harness passes no third-party secrets into the sandbox at all (sandbox.py:116-118 `--clearenv`) and has no credential store. The vault rules are therefore N/A except the design principle "the agent never sees the secret", which the harness meets by not giving it secrets.
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 2 |
| Create a vault | 2 |
| Add a credential (MCP OAuth, MCP static bearer, Environment variable tabs) | 14 |
| (constraints) | 3 |
| Reference the vault at session creation | 3 |
| Rotate a credential | 2 |
| Credential lifecycle | 3 |
| Diagnose an OAuth refresh failure | 2 |
| Other operations | 4 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-25-01 | Vaults register third-party credentials once, referenced by id at session creation: no own secret store, no tokens per call, and you know which end user the agent acted for. | intro | N/A | | NO | |
| MA-25-02 | Vaults are per session, so the product is managed per agent and users per session. | intro | N/A | | NO | |
| MA-25-03 | Warning: vaults and credentials are workspace-scoped (any key with workspace access can reference them); delete to revoke. | Create | N/A | | NO | |
| MA-25-04 | A vault = one end user's credentials, with `display_name` and optional `metadata`. | Create | N/A | | NO | |
| MA-25-05 | MCP credentials (`mcp_oauth`, `static_bearer`) are keyed by `mcp_server_url` and injected automatically on connect. | Add | N/A | | NO | |
| MA-25-06 | `environment_variable` credentials are keyed by `secret_name`; the sandbox holds an opaque placeholder; the real secret is substituted at egress; the agent never sees it. | Add | DIFFERENT | sandbox.py:116-118 (no secrets in the sandbox at all) | NO | If secrets are ever needed, the placeholder-at-egress design on netproxy.py is the proven pattern. |
| MA-25-07 | Secret values (`token`, `access_token`, `refresh_token`, `client_secret`, `secret_value`) are write-only and never returned. | Add | N/A | | NO | |
| MA-25-08 | Env-var credentials are not supported with self-hosted sandboxes; there, run your own egress proxy that swaps placeholders for secrets. | Add | N/A | | NO | |
| MA-25-09 | `mcp_oauth` with a `refresh` block: Anthropic refreshes on expiry; `token_endpoint_auth.type` = `none`, `client_secret_basic` or `client_secret_post`; `token_endpoint` must be the issuing endpoint and cannot be changed later. | Add | N/A | | NO | |
| MA-25-10 | `static_bearer` for fixed tokens; no refresh. | Add | N/A | | NO | |
| MA-25-11 | Env-var credentials work for clients that send the secret verbatim; `networking.allowed_hosts` (limited or unrestricted) scopes which hosts get the substitution; limiting is strongly recommended. | Add | N/A | | NO | |
| MA-25-12 | The credential's allowed_hosts controls which requests use the secret, not which are allowed; the environment must also allow the host. | Add | N/A | | NO | |
| MA-25-13 | `injection_location` `{header, body}`: bodies are built from agent content, so header-only is narrower; most services read keys from headers. | Add | N/A | | NO | |
| MA-25-14 | Create: fields omitted inside the object default false; omitting the object enables both. Update: fields merge. At least one location must stay on (400); explicit null is a 400 ("omit the field instead"); responses show both. | Add | N/A | | NO | |
| MA-25-15 | A placeholder in a disabled location is sent literally (neither substituted nor stripped); a literal placeholder at the third party means the location is off or the host is not covered. | Add | N/A | | NO | |
| MA-25-16 | Console-created credentials enable header injection only; body-based clients need body enabled. | Add | N/A | | NO | |
| MA-25-17 | Substitution happens at egress: local processing sees the placeholder (format validators may reject it; signature schemes like AWS SigV4 break). | Add | N/A | | NO | |
| MA-25-18 | Substitution is outbound only: a token fetched with the secret (e.g. client-credentials grant) arrives unredacted; do exchanges yourself and store the result. | Add | N/A | | NO | |
| MA-25-19 | Scope keys to the permissions the agent needs; the agent can do anything the key allows. | Add | N/A | | NO | |
| MA-25-20 | Credentials are not validated until runtime; an invalid one surfaces as an error but does not block the session. | Constraints | N/A | | NO | |
| MA-25-21 | Unique key per vault among active credentials (duplicate = 409); keys immutable (archive + recreate); max 20 credentials per vault. | Constraints | N/A | | NO | |
| MA-25-22 | No matching MCP credential = unauthenticated attempt; several vaults matching = first wins; in multiagent sessions credentials apply to every thread. | Reference | N/A | | NO | |
| MA-25-23 | Secret values, display_name and injection_location can be updated (re-resolved in running sessions without restart); structural fields (`mcp_server_url`, `secret_name`, `token_endpoint`, `client_id`) are locked. | Rotate | N/A | | NO | |
| MA-25-24 | Credentials are re-resolved periodically so rotation/archival/deletion reach running sessions without restart; webhooks `vault.archived`, `vault.deleted`, `vault_credential.archived`, `vault_credential.deleted`, `vault_credential.refresh_failed`. | Lifecycle | N/A | | NO | |
| MA-25-25 | `mcp_oauth` re-resolution refreshes expired tokens; failure emits refresh_failed. | Lifecycle | N/A | | NO | |
| MA-25-26 | Diagnose with `mcp_oauth_validate`: `valid` (nothing to do), `invalid` (4xx: ask the user to re-authorize), `unknown` (5xx/429/network: wait and retry); response has `mcp_probe` and `refresh` details. | Diagnose | N/A | | NO | |
| MA-25-27 | List (paginated, newest first, archived excluded unless `include_archived`); archive vault (cascades, purges secrets, keeps records; new sessions fail, running continue); archive credential (purges secret, frees the key); delete = hard delete (no audit trail). | Other ops | N/A | | NO | |

## 26 Accessing GitHub
URL: https://platform.claude.com/docs/en/managed-agents/github.md | fetched: 2026-10-29 | raw: inv/raw/MA/github.txt (939 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 2 |
| GitHub MCP and session resources | 7 |
| Token permissions | 2 |
| Multiple repositories | 1 |
| Managing repositories on a running session | 2 |
| Creating pull requests | 1 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-26-01 | A GitHub repo can be mounted into the sandbox; the GitHub MCP server can open pull requests. | intro | N/A | | NO | Offline product; benchmarks bring their own repos. |
| MA-26-02 | Repos are cached so later sessions with the same repo start faster. | intro | N/A | | NO | |
| MA-26-03 | The agent declares the GitHub MCP server URL with no token; the session mounts the repo; with `limited` networking an undeclared MCP host fails creation unless `allow_mcp_servers`. | MCP + resources | N/A | | NO | |
| MA-26-04 | `github_repository` fields: `type` (required), `url` (required, `https://github.com/<owner>/<repo>`, no `.git`; SSH and other forms rejected). | MCP + resources | N/A | | NO | |
| MA-26-05 | `authorization_token` (optional, not echoed): needed to clone private repos and to push; public repos clone without it and can commit locally, but `git push` fails. | MCP + resources | N/A | | NO | |
| MA-26-06 | `mount_path` under `/workspace`, default `/workspace/<repo-name>`. | MCP + resources | N/A | | NO | |
| MA-26-07 | `checkout`: a branch or commit; default branch otherwise. | MCP + resources | N/A | | NO | |
| MA-26-08 | Mounting loads root `.claude/skills` once per session from the checked-out state. | MCP + resources | N/A | | NO | See MA-06-12. |
| MA-26-09 | Token scopes: clone private / create PRs need `repo`; read/create issues need `repo` (private) or `public_repo`. | Token permissions | N/A | | NO | |
| MA-26-10 | Warning: use fine-grained PATs with minimum permissions; avoid broad tokens. | Token permissions | N/A | | NO | |
| MA-26-11 | Mount several repos with several `resources` entries. | Multiple repos | N/A | | NO | |
| MA-26-12 | List a running session's repo resources and rotate their tokens by resource id. | Running session | N/A | | NO | |
| MA-26-13 | Repos stay attached for the session's lifetime; to change which are mounted, create a new session. | Running session | N/A | | NO | |
| MA-26-14 | With the GitHub MCP server the agent can create branches, commit and push (PR flow). | Pull requests | N/A | | NO | |

## 27 Adding files
URL: https://platform.claude.com/docs/en/managed-agents/files.md | fetched: 2026-10-29 | raw: inv/raw/MA/files.txt (755 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 1 |
| Uploading files | 1 |
| Mounting files in a session | 3 |
| Multiple files | 1 |
| Managing files on a running session | 2 |
| Listing and downloading session files | 2 |
| Supported file types | 1 |
| File paths | 6 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-27-01 | Provide files by uploading through the Files API and mounting them in the session sandbox. | intro | SAME | api.py:214-231 (POST /ingest), api.py:117-123 (attachments linked into the workspace) | NO | |
| MA-27-02 | Upload first (Files API). | Uploading | SAME | api.py:214 | NO | |
| MA-27-03 | Mount via `resources` at session creation; `mount_path` is optional but give the file a descriptive name so the agent can identify it. | Mounting | SAME | prompts.py:38-39 (/work/docs/<id>/ with the original file name), api.py:121 ("[Attached]" manifest summary before the question) | NO | |
| MA-27-04 | Example: the agent reads the file at `/mnt/session/uploads/data.csv`. | Mounting | SAME | prompts.py:38 | NO | |
| MA-27-05 | Each mount gets a new `file_id` for the session copy; copies do not count against storage limits. | Mounting | SAME | ingest.py:437 (copytree into the workspace) | NO | |
| MA-27-06 | Up to 500 files per session. | Multiple | N/A | | NO | |
| MA-27-07 | Files can be added or removed on a running session via the resources API (ids from add/list). | Running session | SAME | api.py:117-123 (attachments per message) | NO | |
| MA-27-08 | List resources and delete one by resource id. | Running session | PARTIAL | api.py:240 (/docs list) | NO | |
| MA-27-09 | Files written to `/mnt/session/outputs/` show up in the session's Files API list shortly after writing (sometimes seconds after idle); list again after a short delay. | Download | DIFFERENT | prompts.py:88-89 ("Files: ..." line), cfg:264 (workspace_files note) | NO | |
| MA-27-10 | Listing by `scope_id` needs the beta header. | Download | N/A | | NO | |
| MA-27-11 | Any file type works: code, data (csv/json/xml/yaml), docs (txt/md), archives (extract with bash), binaries (with suitable tools). | Supported types | SAME | ingest.py (pdf, images, office files), tools/docs.py:438 (view_pages) | NO | |
| MA-27-12 | Mounted files are read-only copies; the agent cannot change the original; it writes changed versions to new paths. | File paths | PARTIAL | ingest.py:437 (a copy, so the original upload is safe), cfg:240 (always_ask before deleting uploaded docs) | NO | The copy in /work/docs is writable; the stored original in data/uploads is outside the sandbox. |
| MA-27-13 | A `mount_path` is rooted under the uploads dir (`/data.csv` -> `/mnt/session/uploads/data.csv`). | File paths | N/A | | NO | |
| MA-27-14 | Without `mount_path` the file goes to `/mnt/session/uploads/<file_id>`. | File paths | SAME | prompts.py:38 (/work/docs/<id>/) | NO | |
| MA-27-15 | Parent directories are created automatically. | File paths | SAME | ingest.py:429-437 | NO | |
| MA-27-16 | Paths should be absolute. | File paths | SAME | prompts.py:38 (absolute /work paths) | NO | |
| MA-27-17 | Files written to `/mnt/session/outputs/` become available through the Files API, scoped to the session. | File paths | DIFFERENT | prompts.py:38-39 | NO | |

## 28 Subscribe to webhooks
URL: https://platform.claude.com/docs/en/managed-agents/webhooks.md | fetched: 2026-10-29 | raw: inv/raw/MA/webhooks.txt (503 lines) | method: curl-md

The harness is a local process with an SSE event bus (events.py) and no outbound webhooks. Webhook delivery rules are N/A; the state-change list is compared with our event names where it maps.
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 2 |
| Supported event types (Session, Vault, Agent, Deployment, Deployment run, Environment, Memory store tabs) | 8 |
| Register an endpoint | 3 |
| Verify the signature | 2 |
| Handle an event | 3 |
| Delivery behavior | 6 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-28-01 | Real-time interaction uses SSE; webhooks notify major state changes. | intro | PARTIAL | events.py:12-50 (SSE only) | NO | |
| MA-28-02 | Webhook payloads carry only `type` and `id`; fetch the object with GET (no stale data on retries, small deliveries). | intro | N/A | | NO | |
| MA-28-03 | Session webhooks: `session.status_run_started` (every transition to running), `status_idled` (awaiting input), `budget_reached` (once per budget value, re-armed on change), `status_rescheduled` (transient retry), `status_terminated`, `thread_created` (subagent, advisor, workflow-run threads), `thread_idled`, `thread_terminated` (child threads only; archived or retries exhausted; a finished subagent goes idle), `outcome_evaluation_ended`, `updated`, `deleted` (final, nothing to fetch). | Event types | PARTIAL | events.py:18 (session_start, approval_request, receipt ...) | NO | |
| MA-28-04 | Stream vs webhook names differ (`status_idle` vs `status_idled`, `status_running` vs `status_run_started`). | Event types | N/A | | NO | |
| MA-28-05 | Vault webhooks: created, archived (+ per-credential archived), deleted (+ per-credential deleted; final), credential created/archived/deleted/refresh_failed. | Event types | N/A | | NO | |
| MA-28-06 | Agent webhooks: created, updated (only when a new version is published), archived, deleted (final). | Event types | N/A | | NO | |
| MA-28-07 | Deployment webhooks: created, updated, paused (by request or automatically on an unrecoverable run failure such as an archived subagent/environment; rate limits do not pause), unpaused, archived (directly or because its agent was archived; a deleted agent archives a scheduled deployment at its next run), deleted (final). | Event types | N/A | | NO | |
| MA-28-08 | Deployment-run webhooks: started, succeeded (created its session; same `data.id`), failed (no session; fetch the run for details); only scheduled runs emit them, not manual runs. | Event types | N/A | | NO | |
| MA-28-09 | Environment webhooks: created, updated (only with a changed field), archived (not on re-archive), deleted (final); work items emit none. | Event types | N/A | | NO | |
| MA-28-10 | Memory store webhooks: created (by you or by a clone process), archived, deleted (cascades with no per-memory events; final); memories and versions emit none. | Event types | N/A | | NO | |
| MA-28-11 | Endpoints are registered per workspace in the Console. | Register | N/A | | NO | |
| MA-28-12 | URL must be HTTPS on 443 with a publicly resolvable host. | Register | N/A | | NO | |
| MA-28-13 | Each endpoint subscribes to event types and gets a 32-byte `whsec_` signing secret shown once. | Register | N/A | | NO | |
| MA-28-14 | Every delivery has `webhook-id`, `webhook-timestamp`, `webhook-signature`; `unwrap()` verifies and parses, failing on bad signatures or payloads older than 5 minutes. | Verify | N/A | | NO | |
| MA-28-15 | Set `ANTHROPIC_WEBHOOK_SIGNING_KEY` to the secret. | Verify | N/A | | NO | |
| MA-28-16 | Switch on `data.type`, fetch the resource by id, return any 2xx; a 3xx disables the endpoint at once (redirects never followed); other failures retry. | Handle | N/A | | NO | |
| MA-28-17 | Payloads share one shape: type, id, timestamp. | Handle | N/A | | NO | |
| MA-28-18 | `event.id` is unique per event, not per delivery: a repeat is a retry; discard it. | Handle | N/A | | NO | |
| MA-28-19 | Duplicates happen: dedupe on `event.id` (= `webhook-id`). | Delivery | N/A | | NO | |
| MA-28-20 | Delivery only to endpoints subscribed at emission time; no backfill. | Delivery | N/A | | NO | |
| MA-28-21 | No ordering guarantee; drive state from the fetched resource. | Delivery | N/A | | NO | |
| MA-28-22 | Up to three attempts with jittered exponential backoff 5-120 s, then dropped silently; webhooks are not a durable log: reconcile by listing/fetching. | Delivery | N/A | | NO | |
| MA-28-23 | `webhook-timestamp` is regenerated per attempt; use the payload's `created_at` for event time. | Delivery | N/A | | NO | |
| MA-28-24 | Auto-disable on a 3xx, on a URL resolving to a non-public IP, or on sustained failures (time-based; one 2xx resets); reversible in the Console; events during disable are not replayed. | Delivery | N/A | | NO | |

## 29 Scheduled deployments
URL: https://platform.claude.com/docs/en/managed-agents/scheduled-deployments.md | fetched: 2026-10-29 | raw: inv/raw/MA/scheduled-deployments.txt (843 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 1 |
| Create a scheduled deployment (incl. AWS note) | 7 |
| Cron and timezone semantics | 4 |
| Set a budget on each run | 3 |
| Deployment runs | 4 |
| Managing deployment lifecycle | 4 |
| Failure behavior | 4 |
| Trigger a manual run | 1 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-29-01 | A scheduled deployment lets an agent start sessions on its own on a set cadence (Deployments API). | intro | SAME | queue.py:1-8 (durable SQLite scheduler, one-shot run_at or interval every_s, watch folders), api.py:398-410 (agent_task handler) | NO | |
| MA-29-02 | A deployment carries the session config (agent, environment; optional files, GitHub, memory stores, vaults); self-hosted deployments can attach memory stores but not file/github resources. | Create | PARTIAL | queue.py:43-49 (payload dict per job) | NO | |
| MA-29-03 | At least one initial event (`user.message` or `user.define_outcome`) starts each run; in an `ant apply` deployment file the text under the frontmatter becomes the user.message. | Create | SAME | api.py:398-410 (payload task text) | NO | |
| MA-29-04 | `schedule` = cron `expression` + IANA `timezone`; minute granularity at most. | Create | DIFFERENT | queue.py:7 ("cron-lite interval (every_s)"), systemd/arcnave-nightly.service (system timer) | NO | Interval scheduling only; cron via systemd. |
| MA-29-05 | AWS: set `execution_identity` (`aws_role` + role ARN) before creating a deployment (else 400); trust policy for `aws-external-anthropic.amazonaws.com` (`sts:AssumeRole`, `sts:SetSourceIdentity`); role permissions `aws-external-anthropic:CreateSession`, `sts:GetWebIdentityToken`, `sts:TagGetWebIdentityToken`; caller needs `iam:PassRole`; same account. | Create | N/A | | NO | Cloud IAM. |
| MA-29-06 | The response shows `schedule.upcoming_runs_at` to confirm the schedule. | Create | N/A | | NO | |
| MA-29-07 | Execution jitter of up to 15% of the interval (min 5 s, max 9 min) spreads load. | Create | N/A | | NO | |
| MA-29-08 | At most 1,000 scheduled deployments per organization. | Create | N/A | | NO | |
| MA-29-09 | Standard POSIX cron (`minute hour day-of-month month day-of-week`), validated in the Console. | Cron | N/A | | NO | |
| MA-29-10 | Timezone is an IANA id. | Cron | N/A | | NO | |
| MA-29-11 | DST: literal wall-clock matching (`0 20 * * *` New York fires at 8 PM in EST and EDT). | Cron | N/A | | NO | |
| MA-29-12 | Non-existent spring-forward times do not fire; repeated fall-back times fire twice; avoid 1-3 AM local or use UTC when misses/duplicates matter. | Cron | N/A | | NO | |
| MA-29-13 | An optional `budget` (same shape as a session budget) is copied to each run, bounding each run separately (a `"2000"` cap = about $20 per run). | Budget | SAME | orch:260-273 (every run gets the same per-run budget) | NO | |
| MA-29-14 | Runs behave like any budgeted session; a budget change applies to later runs; running sessions keep their cap (change it on the session). | Budget | SAME | | NO | |
| MA-29-15 | A deployment's budget can be removed with null and set again later (unlike a session). | Budget | N/A | | NO | |
| MA-29-16 | Triggers can fail (archived environment, rate-limited creation); each attempt writes a deployment-run record, separate from session lifecycle. | Runs | SAME | queue.py:100-128 (job row: status, error, attempts) | NO | |
| MA-29-17 | A successful run holds its `session_id`; follow it via the stream or webhooks; lifecycle and run outcomes are also webhook events. | Runs | PARTIAL | queue.py:106-111 (job_start / job_done events on the "queue" channel) | NO | |
| MA-29-18 | List a deployment's runs and filter to failed ones; failed runs carry `error.type` (`environment_archived_error`, `agent_archived_error`, `session_rate_limited_error`). | Runs | PARTIAL | api.py:262-270 (/tasks list) | NO | |
| MA-29-19 | Retrieve one run by id; a deployment_run webhook carries the run id as `data.id`. | Runs | N/A | | NO | |
| MA-29-20 | Pause stops scheduled triggers from then on; running sessions continue; manual runs still allowed; `paused_reason {"type":"manual"}`, cleared on unpause. | Lifecycle | PARTIAL | queue.py:58-61 (cancel pending/scheduled jobs) | NO | No pause/unpause. |
| MA-29-21 | Unpause resumes from the next occurrence; missed triggers are not backfilled. | Lifecycle | N/A | | NO | |
| MA-29-22 | Archive is terminal (schedule ends, no modification). | Lifecycle | N/A | | NO | |
| MA-29-23 | Each lifecycle change emits a webhook. | Lifecycle | N/A | | NO | |
| MA-29-24 | A rate-limited session creation is recorded at once as a failed run, not retried; the schedule tries at the next occurrence; in-session API rate limits are handled by the session. | Failure | DIFFERENT | queue.py:117-119 (failed job retried up to 3 attempts with 60 s x attempts backoff) | NO | Retrying a local job is reasonable; no rate limits locally. |
| MA-29-25 | If the agent is archived the deployment is archived in the same operation; if deleted, the next trigger archives it; no run recorded either way. | Failure | N/A | | NO | |
| MA-29-26 | An archived subagent, environment or vault records a failed run and auto-pauses the deployment for you to fix and resume. | Failure | MISSING | queue.py:117-119 (recurring job is rescheduled after a final failure, queue.py:122-126) | CHECK | A recurring job that fails for good is re-queued forever; MA pauses it after an unrecoverable failure. |
| MA-29-27 | (cont.) Other unrecoverable session-creation errors behave the same. | Failure | MISSING | | CHECK | With MA-29-26. |
| MA-29-28 | The `run` endpoint triggers a manual run now (`trigger_context.type: "manual"`), to test before relying on the schedule. | Manual run | SAME | api.py:262-270 (POST /tasks adds a job now) | NO | |

## 30 Workflow runs
URL: https://platform.claude.com/docs/en/managed-agents/workflow-runs.md | fetched: 2026-10-29 | raw: inv/raw/MA/workflow-runs.txt (876 lines) | method: curl-md

Harness equivalent of a workflow run: `wide_research` (subagents.py:112-125), a fixed one-phase fan-out that runs in the foreground and returns previews plus result files. There is no agent-written workflow program. Rules on the run API and events are N/A; rules on how a multi-agent run should behave are compared.
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 3 |
| How dynamic workflows work | 10 |
| How a run moves through its states | 4 |
| Run events | 8 |
| A run's threads | 8 |
| Know when the work is done | 6 |
| Follow a run | 2 |
| Interrupt a session with runs open | 5 |
| While a run is open | 4 |
| Rebuild run state after you reconnect | 1 |
| Cost and budgets | 2 |
| Limits | 9 |
| Rate limits | 4 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-30-01 | A workflow is a program the agent writes to run many agents and combine their results; a workflow run executes one; enabled by `multiagent.workflows`. | intro | PARTIAL | subagents.py:112-125 (wide_research) | CHECK | No agent-written program. |
| MA-30-02 | The server runs it in the background; its agents work in server-created threads; follow it on the session stream. | intro | DIFFERENT | subagents.py:124 (asyncio.gather: the parent waits) | NO | |
| MA-30-03 | To stop a run, ask the agent to stop it. | intro | PARTIAL | api.py:340-346 (cancel stops everything) | NO | |
| MA-30-04 | The agent writes a workflow per request, for tasks too large for one conversation (e.g. reviewing hundreds of documents); it can keep working or end its turn meanwhile, and check on the run. | How it works | PARTIAL | subagents.py:145-150 | NO | |
| MA-30-05 | Layers: run (several can be open per session), phases (named stages, followed by phase events), agent threads (each on a program-written prompt; inline or predefined agents). | How it works | PARTIAL | subagents.py:120-122 (one research subagent per item with the item + question as prompt) | NO | |
| MA-30-06 | Fan out: run many agents at once. | How it works | SAME | subagents.py:118 (Semaphore(min(4, allowed))) | NO | |
| MA-30-07 | Pass results between agents; run agents share the session's files. | How it works | PARTIAL | subagents.py:121-122 (results to output_dir/item_NN.md in shared /work) | NO | One phase only. |
| MA-30-08 | Results go to the program, not to the session agent; the program picks the next agents and writes their prompts. | How it works | DIFFERENT | subagents.py:125 (previews return to the parent model) | NO | |
| MA-30-09 | Repeat and choose: e.g. revise a draft until a review passes or a round cap is used. | How it works | MISSING | | CHECK | Generator-reviewer loop pattern (see MA-09-49). |
| MA-30-10 | A failed agent is usually retried once on a new thread while others continue; if it fails again the program handles it or the run ends; a handled failure can still end `completed`, so tell the session agent to report what failed. | How it works | PARTIAL | subagents.py:86-91 (stopped subagent returns PARTIAL with its reason), subagents.py:124-125 | ADOPT | wide_research should list items that did not finish (same as MA-09-50). No automatic retry today. |
| MA-30-11 | When the run ends the session agent gets a turn to read what it did, then answers or starts another run. | How it works | SAME | subagents.py:125 (results returned as the tool result) | NO | |
| MA-30-12 | Guide how a run works (splitting, failure handling) in the prompt. | How it works | SAME | subagents.py:145-150 | NO | |
| MA-30-13 | No approval step before a run starts (it starts in the same turn the workflow is written); to review a plan first, tell the agent to describe the run and wait; `workflow_run.created` shows name, description and phases; ask the agent to stop an unapproved run. | How it works | SAME | approvals not applied to run_subagent/wide_research (approvals.py:66-88 classifies bash only) | NO | |
| MA-30-14 | A run starts running or idle; the budget pauses it (idle); raising/removing the budget resumes it unless an interrupt paused it too. | States | N/A | | NO | |
| MA-30-15 | A running run ends when the workflow completes, the agent stops it, it fails, its lifetime passes or the session is archived; an idle run can end too. | States | N/A | | NO | |
| MA-30-16 | A run is open from `workflow_run.created` to `workflow_run.status_ended`. | States | N/A | | NO | |
| MA-30-17 | A run has a lifetime (agent-settable); time waiting on the client and paused time count, so a paused run can end with `timeout_error`; every `workflow_run.*` event has `workflow_run_id` (null only on a `workflow_run.error` with no run created). | States | PARTIAL | subagents.py:121 (each item subagent runs at "light" effort with its own step/time caps, cfg:121) | NO | |
| MA-30-18 | Run events arrive on the primary stream and in the event list; they do not trigger webhooks; run thread status events name their thread. | Run events | N/A | | NO | |
| MA-30-19 | `workflow_run.created`: id `wrun_…`, name, description (null if none), phases (id, name, description; always present, may be empty); names/descriptions are model-written text and may echo your request; track the run as open and show progress against phases. | Run events | N/A | | NO | |
| MA-30-20 | `status_running` when work starts (can be later than created) and on each budget resume (maybe not after an interrupt); `status_idle` on a pause (no reason given). | Run events | N/A | | NO | |
| MA-30-21 | `phase_started` / `phase_ended` (with `workflow_run_phase_id`; end has `phase_started_id`; neither has the name: look it up in created's phases; end does not say whether the phase's work succeeded). | Run events | N/A | | NO | |
| MA-30-22 | `status_ended` is always the last run event and carries `result`. | Run events | N/A | | NO | |
| MA-30-23 | `workflow_run.error` reports a run error or a refused start (`error.type`, log-safe `message`); an `error` result is preceded by it. | Run events | N/A | | NO | |
| MA-30-24 | Results: `completed` (finished; does not mean the work passed: read thread events for failures), `stopped` (agent stopped it or session archived), `error` with `timeout_error`, `program_error` (code failed, broke a rule, or a thread failure ended it), `thread_limit_error`, `unknown_error`; treat unknown types as "ended some other way" / an error. | Run events | PARTIAL | subagents.py:40 (_STOP_WHY: budget, loop_stop, verify_cap, error), subagents.py:86-91 | NO | |
| MA-30-25 | A failure the session depends on (model, MCP, credentials, billing) emits `session.error` on the failing thread's stream; it ends the run only if it fails a thread and the workflow lets that end the run (then `program_error`). Example: 300 contracts, phases "Read the contracts" and "Reconcile the findings", answer "41 of the 300". | Run events | N/A | | NO | |
| MA-30-26 | A run's threads can be listed, read, streamed, and their tool calls answered from the primary stream; stop them by asking the agent to stop the run. | Threads | PARTIAL | | NO | See MA-16-23 for approvals from subagents. |
| MA-30-27 | Grouping: run threads (and their thread_created events) carry the run id; others null. | Threads | N/A | | NO | |
| MA-30-28 | Thread `agent`: listed agents show id + version; inline agents have `type: inline`, the workflow-written system prompt, a name/description (server-assigned if none), the session agent's model, and a subset of its tools/MCP/skills (all of them, not guaranteed), with the same permission policies. | Threads | SAME | subagents.py:44-48 (subagent tools are a subset of the parent's), subagents.py:65 (same approvals gate) | NO | |
| MA-30-29 | Run threads share the session sandbox (including mounted memory files); inline agents use the session's resolved MCP credentials; each has its own history. | Threads | SAME | subagents.py:61-66 | NO | |
| MA-30-30 | Run thread lifecycle events also reach the primary stream; message events stay on their own stream; thread webhooks as usual. | Threads | N/A | | NO | |
| MA-30-31 | No event says which phase a thread is in; threads can share agent_name; tell them apart by thread id. | Threads | N/A | | NO | |
| MA-30-32 | The server archives each run thread no later than the run's end (stopping it first if still running or waiting); archived threads show `terminated`. | Threads | N/A | | NO | |
| MA-30-33 | A run can create more than one thread for the same work, so make tools idempotent (safe to call twice). | Threads | PARTIAL | tools/fs.py:285 (write replaces the whole file), subagents.py:121-122 (fixed output path per item) | NO | Our item outputs are idempotent by path. |
| MA-30-34 | Tip: after the run ends and the session is idle, ask the agent to print the workflow it used, word for word, in one code block, without starting another run. | Threads | N/A | | NO | |
| MA-30-35 | While a run runs the session stays `running` even if no thread works; it goes idle with `requires_action` when a thread waits on the client; an idle alone does not mean done. | Done | N/A | | NO | |
| MA-30-36 | Done = every seen run has `status_ended` and then an `end_turn` idle not caused by your own request (after an interrupt count only an idle after your next message). | Done | N/A | | NO | |
| MA-30-37 | A paused run does not keep the session running (idle with `budget_reached` while still open). | Done | N/A | | NO | |
| MA-30-38 | The agent can start another run after reading a result: check again. | Done | N/A | | NO | |
| MA-30-39 | No outcome evaluation starts while a run is open; the turn that reads the result can start one. | Done | N/A | | NO | |
| MA-30-40 | `retries_exhausted` idle: the agent's turn failed (retries ran out or non-retryable, e.g. billing); a run may still be running; if a run ended unread, the server starts a new turn by itself; if it stays idle, read the prior `session.error`, fix it, then send a message or read results yourself. | Done | PARTIAL | llm.py:184-190 (retries), orch:246 (error receipt) | NO | |
| MA-30-41 | Sample client: track each run from created to ended, print phases, answer custom tool calls on arrival (a run thread can wait while the session stays running). | Follow | N/A | | NO | |
| MA-30-42 | Do not add a branch that allows every confirmation (it turns always_ask into always allow); stop on done, on terminated, or on other idle reasons (`budget_reached`, `retries_exhausted`, `refusal`); keep waiting on `requires_action` and on `end_turn` while a run is open. | Follow | SAME | approvals.py:51-55 (only an explicit yes approves) | NO | |
| MA-30-43 | `user.interrupt` (no thread id or the primary's) stops the agent's turn but ends no run; runs may pause or continue (events may not show which); a paused run's lifetime keeps passing. | Interrupt | DIFFERENT | api.py:340-346 (cancel stops the subagents too) | NO | |
| MA-30-44 | After an interrupt a run thread's tool call may still wait: deny confirmations to cancel; send a custom result with `is_error: true` and a reason; while idle on requires_action a user.message is a 400. | Interrupt | N/A | | NO | |
| MA-30-45 | To stop runs, send a user.message asking the agent to stop them (result `stopped`); at `budget_reached` a user.message is a 400 until the budget changes, which also resumes budget-paused runs. | Interrupt | N/A | | NO | |
| MA-30-46 | To continue, send a user.message asking the agent to continue its runs (they may wait for it after an interrupt); raise the budget first if needed. | Interrupt | N/A | | NO | |
| MA-30-47 | A run that ends after the interrupt still sends status_ended. | Interrupt | N/A | | NO | |
| MA-30-48 | Archive/delete the session while a run is open: may 400 (`error_code: "workflow_run_open"`) or succeed; stop runs or wait, then act once idle; a successful archive ends runs as `stopped` (their end events are only in the event list); after a delete no run end event appears. | While open | N/A | | NO | |
| MA-30-49 | Archiving a run thread while its run is open is a 400 (`workflow_run_open`) unless already archived; the server does it. | While open | N/A | | NO | |
| MA-30-50 | Updating the session's agent with any run open (even paused) is a 400; updating the underlying agent is fine (the session keeps its copy); a request that also sends other fields such as budget is rejected whole. | While open | N/A | | NO | |
| MA-30-51 | Answering a run thread's tool call is allowed (primary stream, `session_thread_id`); answer on arrival; once the thread is archived the result has no effect and may 400 (if its thread is `terminated`, drop it); send each tool result in its own request (one refused event rejects the whole request); a late confirmation returns 200 but the tool did not run. | While open | N/A | | NO | |
| MA-30-52 | Rebuild run state from the event list with a `types` filter and paging; created/running/idle/ended give state (a run paused after an interrupt may still look running); phase events give progress; a run with no status event has not started; no endpoint lists runs. | Rebuild | N/A | | NO | |
| MA-30-53 | Run model requests count against the session budget; a run has no price of its own; tokens billed at each model's rates. | Cost | PARTIAL | subagents.py:121 (light effort per item) | CHECK | Subagent tokens are not counted in the parent's budget (MA-08-29). |
| MA-30-54 | One run's usage = sum of `usage` on threads with its run id (archived threads included; page through; skip threads without usage); summing thread list_cost omits runtime and rounds per thread; at the budget all open runs pause and each working thread may overshoot by one request; runs with unpriced models resume only when the budget is removed. | Cost | MISSING | | CHECK | Report total subagent tokens in the parent receipt (MA-20-11). |
| MA-30-55 | Up to 64 threads working at once in one run (not guaranteed): more wait. | Limits | DIFFERENT | subagents.py:118 (at most 4 at once) | NO | One GPU. |
| MA-30-56 | At most 1,000 agents started over a run's life (more = `thread_limit_error`; retries can push the thread count above 1,000). | Limits | DIFFERENT | subagents.py:116 (items capped at subagents_allowed x 2) | NO | |
| MA-30-57 | Run lifetime 24 hours by default or as set by the agent, then `timeout_error`; no event shows the set lifetime. | Limits | DIFFERENT | cfg:64 (wall cap per run when set) | NO | |
| MA-30-58 | At most 10 runs open at once per session (idle ones count); more = refused with `max_workflow_runs_error`. | Limits | N/A | | NO | |
| MA-30-59 | Names are cut to 64 chars and descriptions to 256; other unlisted limits/rules exist: over a limit at start = refused start + `workflow_run.error`; later = error then possibly `unknown_error`; a rule break found later = error then possibly `program_error`. | Limits | N/A | | NO | |
| MA-30-60 | A session can start any number of runs over its life. | Limits | N/A | | NO | |
| MA-30-61 | Only the primary-thread agent starts runs; run-thread agents cannot (no nesting). | Limits | SAME | subagents.py:53-55 (subagents cannot spawn subagents) | NO | |
| MA-30-62 | No client event ends a run (archiving the session can); you cannot stop or archive a run thread by id while the run is open; run threads are exempt from the child-thread limit. | Limits | N/A | | NO | |
| MA-30-63 | You do not see the workflow code (ask the agent), the tool calls that start/manage runs, or each thread's result to the workflow. | Limits | N/A | | NO | |
| MA-30-64 | Client reads of sessions/threads/events count toward the Managed Agents read limit: follow the stream instead of polling. | Rate limits | N/A | | NO | |
| MA-30-65 | Run threads' model requests count toward your Messages API limits per model: leave room or request more. | Rate limits | N/A | | NO | |
| MA-30-66 | A rate-limited or overloaded thread request gets `session.error` `model_rate_limited_error` / `model_overloaded_error`: `retry_status.type` `retrying` = still working; `exhausted` = the thread failed (a run it ends gets `program_error` without naming the cause; read the failed threads). | Rate limits | PARTIAL | llm.py:184-190 (429/5xx retried) | NO | |
| MA-30-67 | An org-wide per-minute session activity limit stops a thread with a `session.error` naming a rate limit; wait a minute before asking the agent to continue. | Rate limits | N/A | | NO | |

## 31 Migration
URL: https://platform.claude.com/docs/en/managed-agents/migration.md | fetched: 2026-10-29 | raw: inv/raw/MA/migration.txt (1360 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 1 |
| From a Messages API agent loop / What you stop managing | 4 |
| Code comparison | 0 (code only) |
| What you still control | 4 |
| From the Claude Agent SDK / What changes | 8 |
| Code comparison | 1 |
| Features that move to your client | 4 |
| Migration checklist | 6 |
| Migrating between model versions | 4 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-31-01 | Managed Agents replaces a hand-written loop (Messages API or Agent SDK) with managed infrastructure. | intro | N/A | | NO | We are the hand-written loop. |
| MA-31-02 | History is stored server-side; you exchange events instead of passing the array each turn. | Stop managing | SAME | orch:159-189 (state saved/loaded server-side), api.py:96-106 | NO | |
| MA-31-03 | Built-in tools run in the sandbox automatically; only custom tools come back to the client. | Stop managing | SAME | orch:292-300 | NO | |
| MA-31-04 | The session sandbox handles code execution, files and bash. | Stop managing | SAME | sandbox.py:206 | NO | |
| MA-31-05 | The session emits `session.status_idle` when the agent has nothing more to do (you no longer decide when the loop ends). | Stop managing | SAME | orch:448-660 (_loop ends on a final answer or a stop), orch:660 (receipt) | NO | |
| MA-31-06 | You still control the system prompt and model (on the agent). | Still control | SAME | prompts.py:32, cfg:28 | NO | |
| MA-31-07 | Custom tools are still JSON Schema; execution moves to answering `agent.custom_tool_use`. | Still control | SAME | tools/base.py:26-42 | NO | |
| MA-31-08 | Web settings (`allowed_domains`, `blocked_domains`, `max_content_tokens`, `user_location`) are set once on the toolset; `max_uses`, `citations`, `cache_control` unavailable. | Still control | PARTIAL | cfg:219-228 | ADOPT | Domain lists missing (MA-04-01). |
| MA-31-09 | Context can still come through the system prompt, file resources or skills. | Still control | SAME | prompts.py, api.py:117-123, skills.py | NO | |
| MA-31-10 | SDK `ClaudeAgentOptions` per run -> an agent created once, persisted and versioned. | SDK changes | DIFFERENT | orch:97-104 (options per session) | NO | |
| MA-31-11 | `ClaudeSDKClient`/`query` -> create a session, then send/receive events. | SDK changes | SAME | api.py:81, api.py:192 | NO | |
| MA-31-12 | `@tool` functions -> `{"type":"custom"}` tools answered by the client. | SDK changes | SAME | tools/base.py:162-166 (@tool decorator) | NO | |
| MA-31-13 | Built-in tools run against `/workspace` in the sandbox instead of your filesystem. | SDK changes | SAME | prompts.py:38 (/work), sandbox.py:119 | NO | |
| MA-31-14 | `cwd`/`add_dirs` -> upload or mount files as resources. | SDK changes | SAME | api.py:117-123 | NO | |
| MA-31-15 | `system_prompt` and the `CLAUDE.md` hierarchy -> one `system` string; versions let sessions pin, promote or roll back without a deploy. | SDK changes | SAME | prompts.py:32-96 (one static string; no CLAUDE.md loading) | NO | |
| MA-31-16 | `mcp_servers` -> declared on the agent, credentials via a vault on the session. | SDK changes | N/A | | NO | |
| MA-31-17 | `permission_mode`/`can_use_tool` -> per-tool `permission_policy` + `user.tool_confirmation`. | SDK changes | PARTIAL | approvals.py:1-7 (gate modes) | NO | |
| MA-31-18 | Agent and environment are created once and reused; the tool function still runs in your process but you send the result explicitly. | Code comparison | N/A | | NO | |
| MA-31-19 | Plan mode -> run a planning-only session, then a second session to run the plan. | Moves to client | PARTIAL | cfg:117 (plan_preview: a no-tools plan turn first), prompts.py:148 (PLAN_PREVIEW_REQUEST) | NO | Off in the UI (ui.yaml:42-45). |
| MA-31-20 | Output styles and slash commands -> apply in the client before sending or after receiving. | Moves to client | N/A | | NO | |
| MA-31-21 | PreToolUse/PostToolUse hooks -> client logic on custom tool events; `always_ask` to review built-in calls; under `auto` a call judged safe never reaches the client. | Moves to client | SAME | hooks.py:355-443 (CommandHooks: PreToolUse, PostToolUse, Stop with exit 2 blocking), orch:320-365 | NO | We keep SDK-style hooks in the harness. |
| MA-31-22 | `max_turns` -> count turns client-side. | Moves to client | SAME | hooks.py:108-111 (max_steps per effort) | NO | |
| MA-31-23 | Checklist 1: create an environment with the needed networking and runtimes. | Checklist | N/A | | NO | |
| MA-31-24 | Checklist 2: port system prompt and tool selection to the agent definition. | Checklist | N/A | | NO | |
| MA-31-25 | Checklist 3: replace the loop with session create + event stream. | Checklist | N/A | | NO | |
| MA-31-26 | Checklist 4: upload local files the agent reads and mount them. | Checklist | N/A | | NO | |
| MA-31-27 | Checklist 5: move custom tool handlers into the event loop. | Checklist | N/A | | NO | |
| MA-31-28 | Checklist 6: verify with a test session before routing production traffic. | Checklist | SAME | bench/, tests/ (test runs before the UI switch) | NO | |
| MA-31-29 | A model upgrade is usually a one-field change (`model`), effective for the next session. | Model versions | SAME | cfg:28 (llm.model), config.ui.yaml:10 | NO | |
| MA-31-30 | Request parameter changes (`max_tokens` defaults, `thinking` config) are handled by the runtime and not exposed. | Model versions | DIFFERENT | cfg:110-125 (we set max_tokens and thinking budgets per effort) | OWNER | Thinking budgets 6K/12K/24K are owner decisions. |
| MA-31-31 | Prefill does not exist in the event model, so its removal is a no-op. | Model versions | N/A | | NO | |
| MA-31-32 | Tool-argument JSON escaping is parsed by the runtime; you get structured data. Behaviour notes in the Messages API migration guide still apply; its request-code steps do not. | Model versions | SAME | llm.py (tool calls parsed before tools run) | NO | |

## 32 Get started with Claude Managed Agents (quickstart)
URL: https://platform.claude.com/docs/en/managed-agents/quickstart.md | fetched: 2026-10-29 | raw: inv/raw/MA/quickstart.txt (982 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro + "Let Claude Code set up your agent") | 2 |
| Core concepts | 0 (same table as MA-01-04) |
| Prerequisites | 1 |
| Install the CLI | 1 |
| Install the SDK | 1 |
| Create your first session (steps) | 5 |
| What's happening | 5 |
| Build a complete app | 3 |
| Next steps | 0 (links) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-32-01 | The guide creates an agent, an environment, a session, and streams responses. | intro | N/A | | NO | |
| MA-32-02 | Claude Code can do the setup with `/claude-api managed-agents-onboard`. | intro | N/A | | NO | |
| MA-32-03 | Needs a Console account and an API key. | Prerequisites | N/A | | NO | |
| MA-32-04 | CLI via Homebrew, a release binary (Linux/WSL), or `go install` (Go 1.25+; binary in `$(go env GOPATH)/bin`, add to PATH). | Install CLI | N/A | | NO | |
| MA-32-05 | SDKs for Python, TypeScript, Java, Go, C#, Ruby, PHP; set the API key as an environment variable. | Install SDK | N/A | | NO | |
| MA-32-06 | Example agent: system prompt "You are a helpful coding assistant. Write clean, well-documented code." with the full toolset; save `agent.id` for every session. | Create session | N/A | | NO | |
| MA-32-07 | `agent_toolset_20260401` enables all pre-built tools. | Create session | SAME | tools/__init__.py:10-12 | NO | |
| MA-32-08 | Example environment: `limited` with package managers; web tools then return nothing because no hosts are listed; list the hosts your agent needs. | Create session | N/A | | NO | |
| MA-32-09 | Open the stream, send the user event, process events as they arrive. | Create session | SAME | api.py:128-160 | NO | |
| MA-32-10 | Sample run: the agent writes a script, runs it, then verifies the output file exists before reporting ("Let me verify the output file"). | Create session | SAME | prompts.py:69-70 (check the work once at the end: files exist and open) | NO | Same self-check behaviour. |
| MA-32-11 | On a user event the service provisions a sandbox (from the environment config). | What's happening | SAME | orch:109 | NO | |
| MA-32-12 | It runs the agent loop: Claude picks tools from the message. | What's happening | SAME | orch:448 | NO | |
| MA-32-13 | Tool calls run inside the sandbox. | What's happening | SAME | sandbox.py:206 | NO | |
| MA-32-14 | Events stream in real time. | What's happening | SAME | api.py:128-160 | NO | |
| MA-32-15 | The agent emits `session.status_idle` when it has nothing more to do. | What's happening | SAME | orch:660 (receipt), api.py:147-149 | NO | |
| MA-32-16 | App pattern (Vercel Chat SDK): one conversation = one persistent session, streaming the reply with a live feed of tool calls. | Complete app | SAME | api.py:89-106 (session per chat), api.py:139-142 (tool calls in the stream) | NO | |
| MA-32-17 | App pattern (assistant-ui): sessions are the thread list; one reducer turns the event log into messages and tool cards; each bash command shows an inline Allow/Deny gate before it runs. | Complete app | PARTIAL | ui/index.html:79-82 (approval box only for gated commands), api.py:148-149 | NO | |
| MA-32-18 | App pattern (CopilotKit / AG-UI): each chat thread maps to a session, token-by-token streaming, custom tools render interactive charts inline. | Complete app | PARTIAL | api.py:135-136 (token streaming) | NO | |

## 33 Build in Console (onboarding)
URL: https://platform.claude.com/docs/en/managed-agents/onboarding.md | fetched: 2026-10-29 | raw: inv/raw/MA/onboarding.txt (182 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 1 |
| How to build an agent | 2 |
| Testing an agent | 1 |
| From Console to your code base | 1 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-33-01 | The Console has a visual editor to iterate on agent config before writing code. | intro | N/A | | NO | UI-only. |
| MA-33-02 | The form covers model + system prompt (full-width editor), MCP servers by URL with auth, tools (toolset + MCP), skills (Anthropic or org library). | How to build | N/A | | NO | UI-only. |
| MA-33-03 | The Console shows the equivalent API request to copy into code. | How to build | N/A | | NO | |
| MA-33-04 | An inline session runner lets you send messages and watch the event stream: the fastest check that prompt and tool selection behave as expected. | Testing | SAME | ui/index.html (harness test UI with the event timeline), harness/api.py:392 | NO | |
| MA-33-05 | Copy the agent and environment ids from the Console and reference them when creating sessions. | To code | N/A | | NO | |

## 34 Reference
URL: https://platform.claude.com/docs/en/managed-agents/reference.md | fetched: 2026-10-29 | raw: inv/raw/MA/reference.txt (168 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 0 |
| Event types (User, Agent, Session, Span, System, Event deltas tabs) | 12 |
| Self-hosted worker | 0 (link to MA-40) |
| Supported MCP server types | 1 |
| Rate limits | 2 |
| Branding guidelines | 3 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-34-01 | Persisted event types use `{domain}.{action}`; deltas are the exception; webhook names differ. | Event types | DIFFERENT | events.py:18 | NO | |
| MA-34-02 | User events: `user.message` (text, image or document content), `user.interrupt` (ends no workflow run), `user.custom_tool_result`, `user.tool_confirmation`, `user.define_outcome`, `user.tool_result` (self-hosted only; SDK helpers/CLI send it). | Event types | PARTIAL | api.py:81 (message with attachments), api.py:340 (cancel), api.py:202 (approve) | NO | |
| MA-34-03 | `agent.message` = response content blocks. | Event types | SAME | orch "content" events, api.py:135 | NO | |
| MA-34-04 | `agent.thinking` only signals forward progress through extended thinking and carries no thinking content. | Event types | DIFFERENT | orch:694-696 (reasoning text emitted) | NO | Product choice (MA-19-07). |
| MA-34-05 | `agent.tool_use` / `agent.mcp_tool_use` carry `evaluated_permission` and usually `evaluation`; `agent.tool_result` / `agent.mcp_tool_result` carry results; `agent.custom_tool_use` needs a `user.custom_tool_result`. | Event types | PARTIAL | api.py:137-142 (tool_start / tool_end) | NO | |
| MA-34-06 | `agent.thread_context_compacted` = history was compacted to fit the context window. | Event types | SAME | orch:484-485 (compaction event), orch:732 (overflow recovery event) | NO | |
| MA-34-07 | `agent.thread_message_received` / `_sent` for multiagent messages. | Event types | PARTIAL | | NO | See MA-16-16. |
| MA-34-08 | Content can include a `{"type": "redacted"}` block (withheld by model policy, no other fields); only the platform emits it; a user event containing one is a 400. | Event types | N/A | | NO | |
| MA-34-09 | Session events: `status_running`, `status_idle` (with stop_reason), `status_rescheduled` (transient retry), `status_terminated`, `deleted` (ends any stream; no further events), `updated` (only changed fields; applies next turn), `error` (typed error with `retry_status`), `usage`, `thread_created` (with workflow_run_id or null), `thread_status_running` (always for the primary; child transitions cross-posted), `thread_status_idle`, `thread_status_rescheduled`, `thread_status_terminated`. | Event types | PARTIAL | events.py:18; orch:152 (session_start), orch:660 (receipt), orch:246 (error) | CHECK | Child-thread status is not cross-posted to the parent stream (MA-16-23). |
| MA-34-10 | Workflow events: `workflow_run.created`, `status_running`, `status_idle`, `status_ended`, `error`, `phase_started`, `phase_ended` (fields as in MA-30). | Event types | N/A | | NO | |
| MA-34-11 | Span events: `span.model_request_start`, `span.model_request_end` (with `model_usage` token counts), `span.outcome_evaluation_start/ongoing/end` (needs_revision = another cycle; satisfied, max_iterations_reached, failed, interrupted = terminal). | Event types | PARTIAL | trajectory.py:23 (per-call usage recorded) | NO | |
| MA-34-12 | `system.message` adds privileged context for this and later turns; rejected on unsupported primary models; event deltas `event_start`/`event_delta` are stream-only. | Event types | SAME | prompts.py:44-45 (harness notes) | NO | |
| MA-34-13 | Remote MCP servers over HTTP (streamable HTTP transport; deprecated SSE works via automatic fallback) or private ones via MCP tunnels. | MCP types | N/A | | NO | |
| MA-34-14 | Org rate limits: create endpoints 300 requests/min; read endpoints (retrieve, list, stream) 1,200 requests/min. | Rate limits | N/A | | NO | |
| MA-34-15 | Org spend limits and usage-tier rate limits also apply. | Rate limits | N/A | | NO | |
| MA-34-16 | Branding is optional for partners; allowed: "Claude Agent" (preferred in dropdowns), "Claude" inside a menu labelled "Agents", "{YourAgentName} Powered by Claude". | Branding | N/A | | NO | We run Qwen, not Claude; no Claude branding. |
| MA-34-17 | Not permitted: "Claude Code", "Claude Code Agent", "Claude Cowork", "Claude Cowork Agent", Claude Code-style ASCII art or visuals. | Branding | SAME | prompts.py:33 ("You are Arcnave") | NO | Our product has its own name; keep any "Claude-like" wording out of the UI. |
| MA-34-18 | Your product must keep its own branding and not look like Claude Code, Cowork or another Anthropic product. | Branding | SAME | prompts.py:33 | NO | |

## 35 Self-hosted sandboxes (overview and quickstart)
URL: https://platform.claude.com/docs/en/managed-agents/self-hosted-sandboxes.md | fetched: 2026-10-29 | raw: inv/raw/MA/self-hosted-sandboxes.txt (679 lines) | method: curl-md

In MA terms our harness is closest to a self-hosted sandbox (tools run on our machine), but the model and the loop also run locally, so the worker/queue protocol is N/A. Rules about what the sandbox host must provide are compared.
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 1 |
| How it works | 5 |
| Quickstart / Prerequisites (incl. AWS, Google Cloud, macOS notes) | 6 |
| Run your first session (steps) | 7 |
| Session resources | 2 |
| Self-hosted sandboxes and MCP tunnels | 3 |
| Platform guides | 1 |
| Next steps | 0 (links) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-35-01 | Self-hosting moves tool execution to your infrastructure while Anthropic runs the agent. | intro | SAME | sandbox.py:55 (local sandbox) | NO | We also run the model locally. |
| MA-35-02 | A `self_hosted` environment is a work queue served by your environment worker: a session becomes a work item; the worker claims it and downloads the agent's skills and the session's memory stores; Claude requests tool calls; the worker runs them locally and posts results back. | How it works | N/A | | NO | |
| MA-35-03 | Tool inputs and outputs still reach Anthropic's control plane; skills and memory stores are stored by Anthropic and copied into the sandbox for the session. | How it works | N/A | | NO | Nothing leaves our machine. |
| MA-35-04 | Every Managed Agents model works with self-hosted sandboxes; the model is set on the agent, not the environment. | How it works | SAME | cfg:26-41 vs cfg:45-58 | NO | |
| MA-35-05 | Pre-built workers ship in the `ant` CLI and Python/TypeScript/Go SDKs; sandbox providers publish their own guides. | How it works | N/A | | NO | |
| MA-35-06 | The quickstart runs one always-on worker with the CLI and confirms tool calls ran on your host. | How it works | N/A | | NO | |
| MA-35-07 | The host needs `/bin/bash` at that exact path; the worker needs only outbound HTTPS. | Prerequisites | SAME | sandbox.py:132 (`/bin/sh -lc` inside bwrap) | NO | |
| MA-35-08 | Keep the Claude API key off the worker host, where agent tool calls could read it; use it only from your own machine. | Prerequisites | SAME | sandbox.py:116-118 (--clearenv: secrets not visible to tool calls) | CHECK | The harness process itself runs on the same host; config files with api_token must not be inside bound paths (only /work is bound read-write; /etc etc. read-only). Verify the config file location is not under a ro-bound dir. |
| MA-35-09 | AWS: the worker uses IAM SigV4 or an AWS-console API key with the `AnthropicSelfHostedEnvironmentAccess` policy; Console environment keys do not work there. | Prerequisites | N/A | | NO | |
| MA-35-10 | Google Cloud: the worker uses Google Cloud credentials with `roles/claude.user` or `roles/claude.admin` (`environments.processWork`); the pre-built workers do not support it: write your own against the Environments Work endpoints. | Prerequisites | N/A | | NO | |
| MA-35-11 | macOS: the bash tool runs system Bash 3.2 at `/bin/bash` even if a newer Bash is installed; prepare the host before using memory stores. | Prerequisites | N/A | | NO | |
| MA-35-12 | The quickstart client machine needs the CLI or SDK for stats and session steps. | Prerequisites | N/A | | NO | |
| MA-35-13 | Create a self-hosted environment (Console "Hosting: Self-hosted" or API). | First session | N/A | | NO | |
| MA-35-14 | Generate an environment key (Console only, even for API-created environments); export environment id and key on the worker host. | First session | N/A | | NO | |
| MA-35-15 | Install the CLI on the worker host. | First session | N/A | | NO | |
| MA-35-16 | Start the worker with `--workdir` (else current directory); Linux `/workspace` matches the system default; macOS cannot create `/workspace` (read-only root), so use a home directory and add its full path to the system prompt if the agent uses skills. | First session | SAME | prompts.py:38 (the working dir /work is named in the system prompt) | NO | Same rule: tell the model the real working path. |
| MA-35-17 | Verify `workers_polling` >= 1 from your machine (with the API key, not the environment key). | First session | N/A | | NO | |
| MA-35-18 | A session waits queued until a worker claims it; with no worker it stays queued rather than failing. | First session | N/A | | NO | |
| MA-35-19 | Confirm on the host that the file the agent wrote describes your own kernel. | First session | N/A | | NO | |
| MA-35-20 | Self-hosted sessions accept only `memory_store` resources; `file` or `github_repository` = 400 (deployments too); stage input files yourself. | Session resources | N/A | | NO | |
| MA-35-21 | (cont.) See "Stage files for a session". | Session resources | N/A | | NO | |
| MA-35-22 | Self-hosting controls where code runs; MCP tunnels control how Anthropic reaches MCP servers inside your network; the two are independent. | MCP tunnels | N/A | | NO | |
| MA-35-23 | Cloud sessions can use private MCP servers via tunnels; self-hosted sessions can use tunneled or public ones; use both to keep execution and tool access inside your boundary. | MCP tunnels | N/A | | NO | |
| MA-35-24 | To skip the tunnel, wrap the MCP server as custom tools served by the worker. | MCP tunnels | N/A | | NO | |
| MA-35-25 | Platform guides: AWS Lambda MicroVMs, Blaxel, Cloudflare, Daytona, E2B, Fly.io, GKE Agent Sandbox, Modal, Namespace, Superserve, Vercel. | Platform guides | N/A | | NO | External. |

## 36 Security model (self-hosted-sandboxes-security)
URL: https://platform.claude.com/docs/en/managed-agents/self-hosted-sandboxes-security.md | fetched: 2026-10-29 | raw: inv/raw/MA/self-hosted-sandboxes-security.txt (52 lines) | method: curl-md

This page is the shared-responsibility list for anyone who runs the sandbox themselves, which is exactly our position. Every rule maps to the harness.
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 1 |
| What you own | 9 |
| What Anthropic cannot do for you | 4 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-36-01 | Anthropic secures the control plane (queue integrity, multitenant isolation, agent-context minimization); the rest is yours when self-hosting. | intro | SAME | | NO | We own all of it. |
| MA-36-02 | Sandbox image quality and runtime hardening are yours: drop unnecessary Linux capabilities, run as non-root, use a read-only root filesystem. | What you own | SAME | sandbox.py:117-118 (bwrap --unshare-user/pid/ipc/uts, --new-session, --die-with-parent), sandbox.py:126-130 (system dirs bound read-only), sandbox.py:143-168 (rlimits), cfg:47 (fail_closed) | NO | Root filesystem is read-only except /work and a tmpfs /tmp. |
| MA-36-03 | Network egress is yours: without restrictions a compromised tool can reach any host; restrict outbound traffic to what tools need. | What you own | PARTIAL | sandbox.py:121-124 (--unshare-net), netproxy.py (allowlist proxy), ui.yaml:18 (full internet when Web is on) | OWNER | Benchmarks offline; UI open by owner decision. |
| MA-36-04 | Store the environment key in a secrets manager, not in env files or images; rotate immediately on suspected exposure. | What you own | PARTIAL | cfg:263 (api_token from ARCNAVE_API_TOKEN env), sandbox.py:116-118 (not passed into the sandbox) | NO | |
| MA-36-05 | Isolate untrusted workloads: a key covers one environment's queue; give each trust boundary its own workspace and environment so a key reaches one user's sessions. | What you own | PARTIAL | api.py:94 (Workspace per user), memory.py:34 (memory per user) | NO | One harness process serves all local users. |
| MA-36-06 | Per-session credentials: pass a work item's `secret` only into the sandbox that serves that session; keep it out of images and shared volumes; never log it. | What you own | N/A | | NO | |
| MA-36-07 | Tool-execution blast radius: tools run with your process's permissions; apply least privilege to the process user and mount only the directories tools need. | What you own | SAME | sandbox.py:119 (only /work bound read-write), cfg:55-56 (explicit ro_binds list) | NO | |
| MA-36-08 | Log retention and session content are yours: retain, redact or delete per your policy; Anthropic cannot see what the worker does with content. | What you own | PARTIAL | trajectory.py:23 (all content kept), memory.py:47 (PII scrubbed only in session notes) | CHECK | No retention or deletion policy for trajectories, spill files and state (MA-17-18). |
| MA-36-09 | Memory stores stay hosted by Anthropic; the worker keeps a working copy under `/mnt/memory/` for the session and deletes it at the end, but a crashed worker leaves it; cleanup, path permissions and isolation between sessions sharing a filesystem are yours. | What you own | N/A | | NO | |
| MA-36-10 | A read_only store is protected from upload, not from local change: write/edit refuse and nothing syncs, but bash, custom tools or MCP servers in the sandbox can alter the local copy and later calls read it; to prevent that, disable bash and any custom tool that writes to the sandbox filesystem. | What you own | N/A | | NO | Our memory is never in the sandbox. |
| MA-36-11 | Anthropic cannot know your key leaked (it can see anomalies only): revoke and regenerate; revocation is checked on every request. | Cannot do | N/A | | NO | |
| MA-36-12 | Anthropic cannot verify your worker build: supply-chain compromise in your image is invisible to the control plane. | Cannot do | SAME | sandbox.py:74-113 (self_test before tools are allowed), install.sh | NO | |
| MA-36-13 | Anthropic cannot isolate tools inside your sandbox: isolating tool executions from each other is yours. | Cannot do | PARTIAL | sandbox.py:117 (each bash call is a fresh bwrap process with new PID/IPC namespaces; /work is shared) | NO | |
| MA-36-14 | Anthropic cannot enforce retention once content reaches your worker. | Cannot do | PARTIAL | | CHECK | See MA-36-08. |

## 37 Custom tools in self-hosted sandboxes
URL: https://platform.claude.com/docs/en/managed-agents/self-hosted-sandboxes-custom-tools.md | fetched: 2026-10-29 | raw: inv/raw/MA/self-hosted-sandboxes-custom-tools.txt (815 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro + SDK-worker note) | 3 |
| Serve a custom tool | 3 |
| Wrap an MCP server as custom tools | 4 |
| Install an MCP SDK | 2 |
| Declare and serve the tools | 2 |
| Limits and behavior / Tools are declared, not discovered at runtime | 1 |
| Declarations must fit the Managed Agents API | 6 |
| Tool failures surface as error tool results | 2 |
| Wrap only servers you operate or trust | 1 |
| Permission policies do not apply | 1 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-37-01 | A worker can serve custom tools; running inside your sandbox, they reach only the services, credentials and egress you gave the sandbox. | intro | SAME | tools/* run in the harness; bash via sandbox.py | NO | |
| MA-37-02 | The environment key authorizes posting custom tool results, so the Claude API key stays off the worker host. | intro | N/A | | NO | |
| MA-37-03 | Serving custom tools needs the SDK worker (the CLI worker cannot register implementations); per-session sandboxes run the SDK worker inside the sandbox. | intro | N/A | | NO | |
| MA-37-04 | Declare a `custom` tool on the agent whose name matches the worker's registered tool. | Serve | SAME | tools/base.py:162-166 (@tool registers name, description, schema and implementation together) | NO | Declaration and implementation cannot drift. |
| MA-37-05 | Register the implementation through the worker's `tools` factory beside the built-in toolset; C#/Java/PHP/Ruby have no EnvironmentWorker (answer on the event stream yourself). | Serve | N/A | | NO | |
| MA-37-06 | A declared tool that no worker or client serves pauses the session on `requires_action` until something posts the result. | Serve | DIFFERENT | tools/base.py:70-73 (unknown tool -> immediate error result listing the available tools) | NO | |
| MA-37-07 | The MCP connector connects from Anthropic's side, so servers need an HTTP endpoint Anthropic can reach (directly or via a tunnel). | Wrap MCP | N/A | | NO | |
| MA-37-08 | For a network-private server, make the worker the MCP client and declare the server's tools as custom tools; no inbound connectivity needed; Anthropic sees the declarations, inputs and results. | Wrap MCP | N/A | | NO | |
| MA-37-09 | Runtime flow: custom_tool_use -> worker forwards over its open MCP session -> posts the response as custom_tool_result. | Wrap MCP | N/A | | NO | |
| MA-37-10 | (cont.) The model calls a wrapped tool like any custom tool. | Wrap MCP | N/A | | NO | |
| MA-37-11 | Client-side MCP helpers convert server tools; install `anthropic[mcp]` and `mcp>=1.24`. | Install | N/A | | NO | |
| MA-37-12 | Examples connect unauthenticated; send credentials via the transport's http client / headers. | Install | N/A | | NO | |
| MA-37-13 | Declare each MCP tool as a custom tool (name, description, inputSchema map 1:1); declare every page of a paginated tool list, and the worker must list the same pages. | Declare/serve | N/A | | NO | |
| MA-37-14 | Connect at startup, convert with `async_mcp_tool()` / `mcp.NewBetaTools()`, register beside the toolset, keep one MCP session open for the worker's life. | Declare/serve | N/A | | NO | |
| MA-37-15 | Tools are listed once at startup and cannot be added to a running session; when they change, redeclare (agent or idle session) and restart the worker. | Declared not discovered | SAME | tools/base.py:159 (registry built at import; static tool list keeps the prompt prefix cacheable, prompts.py:3-6) | NO | |
| MA-37-16 | Tool `name`: unique per agent, letters/digits/underscore/hyphen, 1-128 chars, not a built-in name, no `mcp__` or `ant__` prefix. | Declarations | PARTIAL | tools/base.py:49-51 (no uniqueness check) | CHECK | Same as MA-03-14. |
| MA-37-17 | `description` is required and non-empty. | Declarations | SAME | tools/base.py:29 (description field), every @tool has one | NO | |
| MA-37-18 | `input_schema` accepts common keywords (`additionalProperties`, `title`) but rejects `$ref` anywhere and top-level `oneOf`/`anyOf`/`allOf`; property names letters/digits/underscore/dot/hyphen, 1-64 chars. | Declarations | SAME | tools/fs.py:190, tools/shell.py:30-36 (flat object schemas) | NO | grep's "-i"/"-A" flags (tools/base.py:76-78) are property names with a leading hyphen, still within the allowed characters. |
| MA-37-19 | At most 256 entries in the agent's `tools` array (each wrapped tool one entry, the toolset one more). | Declarations | SAME | tools/__init__.py:10-12 (15 tools) | NO | |
| MA-37-20 | Two servers with the same tool name: write a wrapper under a prefixed name that calls the original. | Declarations | N/A | | NO | |
| MA-37-21 | Schema generators that factor into `$defs` (e.g. Pydantic): inline them before declaring. | Declarations | N/A | | NO | |
| MA-37-22 | A tool error is posted as an error tool result the model can react to; MCP content with no tool-result equivalent (audio, resource links) also becomes an error. | Failures | SAME | tools/base.py:85-88 (bad arguments / exceptions returned as "[error] ..." text) | NO | |
| MA-37-23 | Set a timeout on the MCP client for a faster, clearer failure (e.g. `read_timeout_seconds`); without one a call can hang. | Failures | SAME | tools/shell.py:149 (bash timeout 1-600 s), cfg:227 (web_fetch 300 s), cfg:192 (check_page 90 s), approvals.py:59 (600 s) | NO | |
| MA-37-24 | Wrap only servers you operate or trust: wrapped tools' names, descriptions and results enter the context as untrusted input that can steer other tools, including bash; declare only tools you intend the agent to use. | Trust | SAME | tools/__init__.py:10-12 (fixed own tool set) | NO | |
| MA-37-25 | Permission policies do not cover wrapped (custom) tools: put approvals in your own tool code. | Permissions | SAME | tools/user.py:138 (confirm_action inside the tool layer), approvals.py:66-88 | NO | |

## 38 Memory stores in self-hosted sandboxes
URL: https://platform.claude.com/docs/en/managed-agents/self-hosted-sandboxes-memory.md | fetched: 2026-10-29 | raw: inv/raw/MA/self-hosted-sandboxes-memory.txt (238 lines) | method: curl-md

The harness keeps memory outside the sandbox and injects it as text (memory.py), so the worker sync protocol is N/A. Design rules worth noting are marked.
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 2 |
| Requirements (incl. AWS/Google notes) | 5 |
| Prepare the host | 3 |
| Prepare a macOS host (4 steps) | 3 |
| Isolate sessions that share a store | 1 |
| How the worker handles memory | 7 |
| Configure sync / Sync interval | 4 |
| Deletions | 1 |
| Read-only stores and conflicts | 3 |
| Troubleshooting | 0 (link) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-38-01 | Self-hosted sessions attach memory stores in `resources` exactly as cloud sessions; up to 8 per session. | intro | N/A | | NO | |
| MA-38-02 | The worker (not Anthropic) downloads each store into the sandbox and syncs changes back. | intro | N/A | | NO | |
| MA-38-03 | Needs a memory-capable worker: `ant` CLI 1.33.0+ or SDK `EnvironmentWorker` (Python/TS/Go). | Requirements | N/A | | NO | |
| MA-38-04 | POSIX filesystem only (Windows unsupported: the worker needs `O_NOFOLLOW` when opening memory files); case-sensitive recommended (macOS default volumes collide on case-only differences). | Requirements | N/A | | NO | Design note: open memory files with no-follow to avoid symlink tricks. |
| MA-38-05 | A writable `/mnt/memory` is required. | Requirements | N/A | | NO | |
| MA-38-06 | Forward the work item's secret if your own code launches the worker. | Requirements | N/A | | NO | |
| MA-38-07 | No memory stores on self-hosted environments on Claude Platform on AWS or Google Cloud (Anthropic managed). | Requirements | N/A | | NO | |
| MA-38-08 | Create `/mnt/memory` writable by the worker's user before starting (not on macOS). | Prepare host | N/A | | NO | |
| MA-38-09 | Do not create per-store dirs: the worker creates each `mount_path` at session start and removes it at the end; if something already exists there it refuses to start. | Prepare host | N/A | | NO | |
| MA-38-10 | Sandbox-per-session images need a writable `/mnt/memory`; no bind-mount to the host is needed (contents are uploaded before exit). | Prepare host | N/A | | NO | |
| MA-38-11 | macOS: root is read-only; create `/System/Volumes/Data/mnt/memory` owned by the worker user, add `mnt<TAB>System/Volumes/Data/mnt` to `/etc/synthetic.conf` once (check with `cat -et`; stop if another `mnt` line exists; end the last line first), create the link with `apfs.util -t`, verify `/mnt -> System/Volumes/Data/mnt` and ownership; admin rights needed; tested on macOS 26.7.1. | macOS host | N/A | | NO | |
| MA-38-12 | Without that setup the worker cannot create store dirs and fails the work item; the session stays idle with no error event. | macOS host | N/A | | NO | |
| MA-38-13 | Only `/System/Volumes/Data/mnt` has been tested; another location needs a matching synthetic.conf path. | macOS host | N/A | | NO | |
| MA-38-14 | Two sessions cannot mount the same store on one host at once (same path): one session per filesystem, e.g. a sandbox per session. | Isolate | N/A | | NO | |
| MA-38-15 | The worker downloads each store to its `mount_path` under `/mnt/memory/` (described in the system prompt; "User Preferences" -> `/mnt/memory/user-preferences/`). | Worker | N/A | | NO | |
| MA-38-16 | The store dirs are opened to the normal file tools. | Worker | N/A | | NO | |
| MA-38-17 | Changes reconcile after tool calls at most once per sync interval (15 s default): store changes are written to disk, agent changes uploaded. | Worker | N/A | | NO | |
| MA-38-18 | At session end a final sync flushes pending uploads for up to 30 s, then the directories are removed. | Worker | N/A | | NO | |
| MA-38-19 | The Anthropic-side store stays the source of truth (versions, redaction, Console editing unchanged); memory reads/writes are ordinary tool events. | Worker | N/A | | NO | |
| MA-38-20 | Interval sync means another running session sees a change only after both sync (well under a minute); cloud sessions see changes almost at once. | Worker | N/A | | NO | |
| MA-38-21 | Each store dir has a `.anthropic-memory-store` marker; a missing or altered marker stops sync; leave it. Warning: a killed (not stopped) worker runs no teardown: unsynced edits are lost and dirs stay behind. | Worker | N/A | | NO | |
| MA-38-22 | `memory_sync_interval`: default 15 s, minimum 5 s, `None` disables memory; the CLI worker always uses defaults. | Sync interval | N/A | | NO | |
| MA-38-23 | Shorter intervals reduce staleness at the cost of more requests. | Sync interval | N/A | | NO | |
| MA-38-24 | Disable memory only on workers whose sessions attach no stores (otherwise the session runs without them while its prompt still describes them). | Sync interval | N/A | | NO | |
| MA-38-25 | With memory enabled, a work item without a `secret` for a session with stores fails rather than running without memory. | Sync interval | SAME | memory.py:31-42 (memory always present when the session is built: api.py:95,101) | NO | Fail-closed principle. |
| MA-38-26 | `memory_sync_deletions`: `enabled` (default; delete from the store once a later sync confirms the file is still gone), `log_only` (only log what would be deleted, to watch before trusting), `disabled`. | Deletions | PARTIAL | memory.py:54-58 (forget deletes immediately), memory.py:72-76 (consolidate archives notes instead of deleting) | NO | "Log-only before you trust deletes" is a good rollout pattern for consolidate (MA-11-03). |
| MA-38-27 | read_only stores: write/edit refuse inside the dir; the worker never uploads from it. | Read-only | N/A | | NO | |
| MA-38-28 | bash or served custom tools/MCP servers can still change the local copy; never synced; the next remote change overwrites; to keep it unchanged disable bash and writing custom tools; do not mount the path read-only (the worker must write it). | Read-only | N/A | | NO | |
| MA-38-29 | Conflicts resolve in favour of the store: the worker keeps the store version, overwrites the local file, logs a warning; write/edit still succeed and no error reaches the agent; it can re-read and redo the change. | Read-only | N/A | | NO | |

## 39 Deploy self-hosted workers
URL: https://platform.claude.com/docs/en/managed-agents/self-hosted-sandboxes-workers.md | fetched: 2026-10-29 | raw: inv/raw/MA/self-hosted-sandboxes-workers.txt (963 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 1 |
| Choose a deployment pattern | 5 |
| Run an always-on worker | 1 |
| Trigger workers from webhooks (3 steps) | 4 |
| Run one sandbox per session (3 steps) | 4 |
| Forward the work item's secret | 3 |
| Launch sandboxes from the SDK poller | 1 |
| Run the SDK worker inside the sandbox | 1 |
| Stage files for a session | 3 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-39-01 | The quickstart worker polls continuously and runs all sessions in one process; other patterns exist. | intro | N/A | | NO | |
| MA-39-02 | Claim modes: always-on polling (simplest, outbound HTTPS only) or webhook-triggered (wakes on `session.status_run_started`; needs a reachable endpoint). | Patterns | N/A | | NO | |
| MA-39-03 | Placement: in process (one shared working directory) or one fresh sandbox per session for stronger isolation (fresh filesystem, resource limits, per-session network). | Patterns | PARTIAL | sandbox.py:115-134 (fresh bwrap process per command with rlimits), api.py:94 (one /work per user + workspace name) | NO | Our isolation is per command + per user workspace, not per session. |
| MA-39-04 | CLI vs SDK: both always-on and sandbox-per-session; only SDK webhook-triggered, configurable memory sync, custom tools. | Patterns | N/A | | NO | |
| MA-39-05 | Every CLI flag and SDK option is in the worker reference; for more control call the Environments Work endpoints directly. | Patterns | N/A | | NO | |
| MA-39-06 | (Decision rule) choose sandbox-per-session when sessions must not share files, limits or network. | Patterns | N/A | | NO | |
| MA-39-07 | Always-on worker authenticates with the environment key (`ant beta:worker poll --workdir /workspace` where no SDK worker exists). | Always-on | N/A | | NO | |
| MA-39-08 | Webhook mode: subscribe to `session.status_run_started`. | Webhooks | N/A | | NO | |
| MA-39-09 | Export the webhook signing key beside the environment id/key to verify payloads. | Webhooks | N/A | | NO | |
| MA-39-10 | The handler drains the queue and passes each item to `handle_item()` (downloads skills, runs tools, posts results); install `anthropic[webhooks]` to verify signatures; it must forward the item's secret. | Webhooks | N/A | | NO | |
| MA-39-11 | That handler runs everything in one process on one host; sessions sharing a memory store need isolation. | Webhooks | N/A | | NO | |
| MA-39-12 | Sandbox per session: a host poller calls your script per work item; the script starts a sandbox for that session. | Per-session | N/A | | NO | |
| MA-39-13 | Image: install `ant`, entrypoint `ant beta:worker run` (reads session details from env, handles the session, exits); base image needs `/bin/bash`; curl only at build time. | Per-session | N/A | | NO | |
| MA-39-14 | The spawn script (needs `jq`) forwards the `ANTHROPIC_*` variables set by the poller (not the secret). | Per-session | N/A | | NO | |
| MA-39-15 | Mount a host dir (e.g. `/host/outputs`) at `/workspace` to retrieve deliverables after exit; it also captures `skills/` and intermediate files. | Per-session | SAME | sandbox.py:120 (host workspace bound at /work, so files outlive each command) | NO | |
| MA-39-16 | Each work item can carry a per-session `secret` needed to mount memory stores; in-process workers pass it along themselves. | Secret | N/A | | NO | |
| MA-39-17 | When your code sits between claim and worker: `--on-work` gives the `secret` on stdin JSON; SDK `work.poller()` gives it per item; pass it as `ANTHROPIC_WORK_SECRET` or `work_secret`. | Secret | N/A | | NO | |
| MA-39-18 | Pass the secret only into that session's sandbox and never log it. | Secret | N/A | | NO | |
| MA-39-19 | `work.poller()` / `environments.NewWorkPoller()` claims sessions from your code; otherwise use `ant beta:worker poll --on-work` with a spawn script. | SDK poller | N/A | | NO | |
| MA-39-20 | Use an SDK entrypoint (`EnvironmentWorker` + `handle_item()`) inside the sandbox to serve custom tools or non-default memory sync. | SDK in sandbox | N/A | | NO | |
| MA-39-21 | Anthropic does not mount files or repos into self-hosted sandboxes: pass references (S3 path, commit SHA) in session `metadata`. | Stage files | N/A | | NO | |
| MA-39-22 | In the spawn script or handler, GET the session to read `metadata` (the work item has only the session id). | Stage files | N/A | | NO | |
| MA-39-23 | Stage the files into the working directory before any tool runs. | Stage files | SAME | api.py:117-123 (attachments copied into /work before the run starts) | NO | |

## 40 Self-hosted worker reference
URL: https://platform.claude.com/docs/en/managed-agents/self-hosted-sandboxes-reference.md | fetched: 2026-10-29 | raw: inv/raw/MA/self-hosted-sandboxes-reference.txt (232 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro) | 0 |
| CLI commands and flags | 3 |
| Environment variables | 1 |
| Host requirements | 3 |
| Sandbox filesystem | 4 |
| SDK helpers | 1 |
| EnvironmentWorker | 2 |
| Work poller | 1 |
| Session tool runner | 1 |
| AgentToolContext and the agent toolset | 4 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-40-01 | `ant beta:worker poll` claims work and runs sessions in process (`--on-work` calls your script per item instead); `ant beta:worker run` handles one session and exits (per-session sandbox entrypoint). | CLI | N/A | | NO | |
| MA-40-02 | Flags: `--environment-id` / `--environment-key` (or env vars), `--workdir` (default `.`), `--on-work` (env vars + work item JSON on stdin), `--log-format` (`text` default, `json` for ingestion). | CLI | N/A | | NO | |
| MA-40-03 | `--max-idle` = how long to wait after an `end_turn` idle before shutting down (default `60s`). | CLI | N/A | | NO | |
| MA-40-04 | Env vars: `ANTHROPIC_ENVIRONMENT_ID`, `ANTHROPIC_ENVIRONMENT_KEY`, `ANTHROPIC_SESSION_ID`, `ANTHROPIC_WORK_ID` (poller sets for --on-work), `ANTHROPIC_WORK_SECRET` (you set; poller does not), `ANTHROPIC_BASE_URL` (optional), `ANTHROPIC_WEBHOOK_SIGNING_KEY` (handler host). | Env vars | N/A | | NO | |
| MA-40-05 | All workers need Linux/macOS with `/bin/bash` at that exact path (invoked directly, not via PATH; macOS = Bash 3.2). | Host | SAME | sandbox.py:132 (absolute `/bin/sh`) | NO | |
| MA-40-06 | TypeScript SDK needs `unzip`, `tar` on PATH and Node 22+; Python and Go need nothing extra; memory stores add requirements. | Host | N/A | | NO | |
| MA-40-07 | macOS cannot create `/workspace` (read-only root): use a writable home-dir workspace; prepare the host for memory. | Host | N/A | | NO | |
| MA-40-08 | `/workspace` is the default working directory for tools and skill download; if you change it, update the system prompt so Claude can find skill files. | Filesystem | SAME | prompts.py:38 (/work named), tools/skill.py:57-60 (skill folder path given on load) | NO | |
| MA-40-09 | Skills land in `<workdir>/skills/<name>/`; memory stores at `/mnt/memory/<store>/` (created at claim, removed at end). | Filesystem | SAME | skills.py:101-110 (scripts copied to /work/.skills/<name>/) | NO | |
| MA-40-10 | Self-hosted system prompts omit the `/mnt/session/outputs` instruction; deliverables land where the agent writes them, usually under the working directory. | Filesystem | SAME | prompts.py:38-39 | NO | |
| MA-40-11 | Skill bundles can contain executables; the workers keep their recorded executable permissions on extract; manual downloads must set them. | Filesystem | PARTIAL | skills.py:107-110 (shutil.copytree keeps mode bits) | NO | copytree copies permission bits by default (copy2). |
| MA-40-12 | Three SDK helpers: `EnvironmentWorker` (end to end; most cases), `work.poller()` (you decide per session, e.g. launch a sandbox), `sessions.events.tool_runner()` (only the execution layer for one claimed session). | SDK helpers | N/A | | NO | |
| MA-40-13 | `EnvironmentWorker.run()` runs forever; `handle_item()` handles one item (pass ids and `work_secret` or read the env vars). | EnvironmentWorker | N/A | | NO | |
| MA-40-14 | Options: `tools` factory (receives `AgentToolContext`, default standard toolset), `memory_sync_interval`, `memory_sync_deletions`. | EnvironmentWorker | N/A | | NO | |
| MA-40-15 | Poller options: `drain` (stop when empty), `block_ms` (1-999 ms long-poll, default 999; null = non-blocking), `reclaim_older_than_ms` (reclaim unacknowledged claims), `auto_stop` (post a stop per item; false when the runner posts it, as `handle_item()` does). | Work poller | N/A | | NO | |
| MA-40-16 | `tool_runner()` takes a tool list built from an `AgentToolContext` and `beta_agent_toolset_20260401(env)`. | Tool runner | N/A | | NO | |
| MA-40-17 | `AgentToolContext` sets the working directory and path policy and can download skills; `allowed_roots` = extra dirs the file tools may reach. | ToolContext | SAME | sandbox.py:260-278 (host_path: only /work and /spill reachable; other absolute paths refused) | CHECK | The escape check is a string prefix test (`str(hp).startswith(self.workdir)`, sandbox.py:276): a sibling folder whose name starts with the same text (e.g. workspace `u1` vs `u10`) would pass. Use `Path.is_relative_to`. |
| MA-40-18 | `read_only_roots` = dirs where write/edit refuse paths; read_only memory dirs are added automatically. | ToolContext | MISSING | sandbox.py:262-269 (/spill is writable through write/edit; its root is shared by every session) | CHECK | `/spill` should be read-only for write/edit and limited to the session's own subfolder; today read/grep can open other sessions' spill files (cross-session leak; MA-21-18). |
| MA-40-19 | The confinement guards the file tools only; it is not a sandbox and does not constrain bash. | ToolContext | SAME | sandbox.py:115-134 (bash confined separately by bwrap) | NO | |
| MA-40-20 | `beta_agent_toolset_20260401(env)` returns bash, read, write, edit, glob, grep implementations. | ToolContext | SAME | tools/__init__.py:10 | NO | |

## 41 Monitor and troubleshoot self-hosted workers (self-hosted-sandboxes-operations)
URL: https://platform.claude.com/docs/en/managed-agents/self-hosted-sandboxes-operations.md | fetched: 2026-10-29 | raw: inv/raw/MA/self-hosted-sandboxes-operations.txt (373 lines) | method: curl-md
### Section ledger
| Section heading | rules |
|---|---|
| (intro + warning) | 2 |
| Read queue depth | 4 |
| Stop a session gracefully | 3 |
| Stop workers gracefully | 4 |
| Troubleshooting / The worker doesn't connect | 1 |
| A session stays queued | 1 |
| Memory stores fail to mount | 5 |
| A custom tool call never returns | 1 |
| A wrapped MCP tool call hangs | 1 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| MA-41-01 | Monitoring calls run from ops tooling with the Claude API key; the worker helpers handle claim and keep-alive. | intro | N/A | | NO | |
| MA-41-02 | Warning: these endpoints accept the org key or the environment key; call them from outside the worker host with the org key; never set `ANTHROPIC_API_KEY` on the worker host, where tool calls could read it. | intro | SAME | sandbox.py:116-118 (--clearenv) | NO | Same principle: no harness credential visible to tool calls. |
| MA-41-03 | `work/stats`: `depth` (waiting items: scale or alert on backlog). | Queue depth | PARTIAL | queue.py:63-66 (list jobs) | NO | |
| MA-41-04 | `pending` (claimed, not acknowledged; near zero normally; alert on a sustained non-zero value = stalled worker). | Queue depth | N/A | | NO | |
| MA-41-05 | `oldest_queued_at` (age of the oldest waiting or unacknowledged item; null if none). | Queue depth | N/A | | NO | |
| MA-41-06 | `workers_polling` (workers that polled in the last 30 s: liveness alert). | Queue depth | PARTIAL | api.py:377-390 (/health) | NO | |
| MA-41-07 | `work/{id}/stop` moves the item to `stopping`; the worker sees it on its next lease heartbeat, cancels the in-flight tool call, confirms, and the item becomes `stopped`. | Stop session | SAME | api.py:340-346 (cancel the run task), orch:407-412 (_kill_jobs kills background jobs) | NO | |
| MA-41-08 | `force: true` marks it stopped at once without waiting for the worker. | Stop session | N/A | | NO | |
| MA-41-09 | From ops tooling `ANTHROPIC_WORK_ID` is not set automatically; find it by listing work items. | Stop session | N/A | | NO | |
| MA-41-10 | A canceled worker stops in-flight work before exiting; with memory stores it skips the final sync but still uploads changed files and removes store dirs; a killed process runs no teardown. | Stop workers | PARTIAL | api.py:427-437 (lifespan cancels running tasks on shutdown) | NO | |
| MA-41-11 | Make SIGTERM/SIGINT cancel the worker: the CLI does it itself (cancels the in-flight call, posts its error result, releases the item); a standalone SDK worker must cancel from your signal handler; inside a webhook server cancel from the server's shutdown hook and do not take over its signals. | Stop workers | SAME | api.py:427-437 (uvicorn shutdown -> lifespan teardown) | NO | |
| MA-41-12 | Stop with SIGTERM and allow at least 30 s before a hard kill (the final upload can take that long); Docker sends SIGKILL after 10 s by default: raise `--stop-timeout` or the orchestrator grace period. | Stop workers | PARTIAL | systemd/ (service units), docker-compose.yml | CHECK | Check TimeoutStopSec / stop_grace_period so state and workspace commits finish. |
| MA-41-13 | A killed worker loses unsynced memory edits; on long-lived hosts remove the leftover store dir before the next session that attaches it; a discarded single-session sandbox needs no cleanup. | Stop workers | N/A | | NO | |
| MA-41-14 | `workers_polling` stuck at 0: check that the environment key and id are set on the worker host. | Troubleshooting | N/A | | NO | |
| MA-41-15 | A queued session waits rather than failing: check `workers_polling` and `depth`. | Troubleshooting | N/A | | NO | |
| MA-41-16 | Mount and background sync failures are logged by the worker, not reported to the session; only read-only refusals reach the agent as tool errors. | Memory mount | N/A | | NO | |
| MA-41-17 | A failed mount fails the work item; the session shows no error event and stays idle. | Memory mount | N/A | | NO | |
| MA-41-18 | Log `the work item carried no sessions token` (Go `ErrSessionMemoryNoToken`): secret not forwarded, or the feature is off for the org; forward it, or contact support if in-process. | Memory mount | N/A | | NO | |
| MA-41-19 | Log `something already exists at the memory store's path`: leftover dir from a killed worker; remove it (unsynced edits lost). Log `cannot create the memory store's folder` / `the worker host must make this mount path writable`: create and chown `/mnt/memory` (macOS: prepare the host). | Memory mount | N/A | | NO | |
| MA-41-20 | Idle `requires_action` with no error soon after a claim = a failed mount; fix the host, then send `user.interrupt` so the work is requeued and the mount retried. | Memory mount | N/A | | NO | |
| MA-41-21 | A paused `requires_action` that never returns means no worker or client serves that custom tool. | Custom tool | DIFFERENT | tools/base.py:70-73 (unknown tool returns an error at once) | NO | |
| MA-41-22 | Without an MCP client timeout a hung wrapped call becomes an error only when a backstop fires: Python worker tool-call limit about 2.5 min, TypeScript MCP SDK default about 1 min, Go worker default 120 s. | MCP hang | SAME | tools/shell.py:149 (bash 1-600 s, default 120 s), cfg:227 (web_fetch 300 s) | NO | Every tool has a deadline. |

## Totals
1,108 rule rows across 41 sources. Status: SAME 269, PARTIAL 206, MISSING 41, DIFFERENT 57, N/A 534 (most N/A rows are
hosted REST bookkeeping: versions, archive, webhooks, vaults, worker protocol). Verdict: ADOPT 24, CHECK 70, OWNER 15, NO 998.

## Top gaps
ADOPT items (proven Managed Agents behaviour that fits our product), most important first:
1. **Subagent approval requests are invisible to the user** (MA-16-23, MA-18-16, MA-16-02). A subagent's `approval_request`
   is emitted on its own session id (approvals.py:102 with subagents.py:65), while the chat stream and the UI bridge listen
   only to the parent session (api.py:131, seva1stchallenge scripts/harness_bridge.py:529). A subagent that hits a gated
   bash command waits 600 s and is denied (approvals.py:59,104-108). MA cross-posts every blocking event to the primary
   thread with the originating thread id. Fix: also emit approval/question events on the parent session. Found by code
   reading; not reproduced.
2. **web_fetch opens any URL the model writes** (MA-21-14, MA-23-34, MA-23-35, MA-23-36). MA (and Claude's own web fetch)
   opens only URLs that already appeared in user messages, earlier fetched pages, search results or direct custom-tool
   results; not URLs from the model's own output, bash output, files or the system prompt. This is the main control against
   an injected page building `https://attacker/?q=<secret>`. Not present in tools/web.py.
3. **web_fetch has no domain allowlist / blocklist** (MA-04-01, MA-04-12, MA-04-13, MA-04-17, MA-04-18, MA-23-28, MA-23-07,
   MA-21-13, MA-31-08, MA-23-41). Add `web.allowed_domains` / `web.blocked_domains` with MA's validation rules (one list per
   entry, 1-64 ASCII hostnames, subdomain matching as netproxy.py:43-46 already does, no IPs/ports/schemes/wildcards), and
   refuse `.local`, `.internal`, `.localdomain`, `.invalid` like `localhost` (MA-04-18). MA recommends an allowlist, not a
   blocklist (MA-23-30).
4. **Denial reason never reaches the model** (MA-05-31, MA-05-30, MA-18-21). /approve (api.py:202-211) takes only yes/no
   and the model gets a fixed text (orch:589). MA passes the user's `deny_message` ("use the staging project") into the
   rejected tool result.
5. **Memory consolidation overwrites MEMORY.md in place, with no review and no history** (MA-11-03, MA-11-16). Dreams never
   modify the input store; they write a new store for review. memory.py:71-72 overwrites, and data/ is gitignored
   (.gitignore:1), so a bad consolidation cannot be undone. Write the new text beside the old (or keep a dated backup) and
   switch after review. Rollout aid: MA's `log_only` deletion mode (MA-38-26).
6. **wide_research does not report items that failed** (MA-09-50, MA-30-10). MA's guidance: one failed agent must not fail
   the run; list the items not covered and report them. subagents.py:124-125 returns previews only.

High-value CHECK items (need a decision, a test, or a size estimate):
- MA-40-17: the workspace escape check is a string prefix test (sandbox.py:276), so `../default2/x` from workspace `default`
  reaches a sibling workspace of the same user. Use a real path-containment check.
- MA-40-18, MA-21-18: `/spill` is one shared root for all sessions and users, writable by write/edit and readable by
  read/grep (sandbox.py:262-269); MA keeps session filesystems separate and has `read_only_roots`.
- MA-23-25, MA-35-08: with `network: true` (ui.yaml:18) the sandbox shares the host network, so sandbox code may reach vLLM
  (127.0.0.1:8000, api_key EMPTY) and the harness API directly, outside budgets and approvals. Verify.
- MA-08-29, MA-16-05, MA-20-11, MA-30-53, MA-30-54: subagent tokens are not counted in the parent's 600K budget nor shown in
  the receipt (each subagent has its own HookState, subagents.py:62-66). Owner to decide whether the 600K covers subagents.
- MA-10-01 to MA-10-04, MA-10-09: outcome grader: a separate-context grader against a user rubric, default 3 (max 20)
  iterations; we have a read-only checker kind and an off-by-default completion gate (fixes.py:190-227, ui.yaml:71).
- MA-04-29, MA-23-64: the read-only checker (and every subagent kind) gets web_fetch when Web is on (subagents.py:44-48);
  MA's grader never has web tools.
- MA-12-23, MA-12-25, MA-21-05: full internet in the UI with `network` approvals off (ui.yaml:58) means curl/wget uploads
  run unasked; internet is an owner decision, but the approval category is a separate choice.
- MA-18-35: no current date, time or timezone note reaches the model.
- MA-22-02: optional offline reviewer job over trajectories (fits queue.py plus the nightly service).
- MA-29-26: a recurring job that fails for good is re-queued forever (queue.py:117-126); MA pauses the deployment.
- MA-17-18, MA-36-08: no "delete chat" that removes trajectory, state and spill files; no retention policy.
- MA-09-09, MA-09-17, MA-09-54: advisor model (consult a stronger model at plan/review time); no second model locally.
- MA-03-14, MA-37-16: the tool registry silently replaces a duplicate name (tools/base.py:49-51).
- MA-13-04: pandas and pypdf are not in install.sh; check the VM before skills rely on them.
- MA-41-12: check service stop timeouts so state and workspace commits finish (MA asks for 30 s before a hard kill).
- MA-07-07: memory.py says the memory folder is git-tracked, but data/ is in .gitignore.

## Linked sources not assigned
Anthropic pages linked from these 41 pages and not read (outside the managed-agents folder):
- platform.claude.com/docs/en/agents-and-tools/tool-use/web-fetch-tool (#url-validation, #content-limits): the Messages
  API URL-provenance rule referenced by MA-23-36; most relevant to Top gap 2.
- .../agents-and-tools/tool-use/web-search-tool (#localization), .../server-tools (#domain-filtering), .../advisor-tool
  (#model-compatibility, #result-variants), .../how-tool-use-works (#user-defined-tools-client-executed).
- .../agents-and-tools/mcp-tunnels/overview, .../agents-and-tools/remote-mcp-servers, .../agents-and-tools/mcp-connector
  (#client-side-mcp-helpers).
- .../agents-and-tools/agent-skills/overview, .../agent-skills/best-practices, .../agent-skills/claude-api-skill,
  .../build-with-claude/skills-guide (#managing-custom-skills).
- .../build-with-claude/files, .../effort, .../fast-mode, .../task-budgets, .../streaming, .../handling-stop-reasons,
  .../working-with-messages, .../prompt-engineering/claude-prompting-best-practices (#give-claude-a-role).
- .../test-and-evaluate/strengthen-guardrails/mitigate-jailbreaks.
- .../manage-claude/data-residency, .../workspaces, .../workload-identity-federation, .../api-and-data-retention,
  .../opentelemetry; .../build-with-claude/claude-platform-on-aws; .../claude-models-on-google-cloud/anthropic-managed.
- .../cli-sdks-libraries/cli/apply, .../cli/sessions-connect, .../cli/quickstart, .../cli-sdks-libraries/overview.
- .../api/rate-limits, .../api/beta-headers, .../api/overview (#pagination), .../api/beta/* endpoint references,
  .../about-claude/models/migration-guide, .../about-claude/pricing (#claude-managed-agents-pricing).
- platform.claude.com/cookbook/managed-agents-cma-agent-security-review (offline reviewer recipe, MA-22-02).
- anthropic.com/engineering/managed-agents ("Scaling Managed Agents"; assigned to ENG1 per 00-inventory.md).
- claude.com/blog/building-multi-agent-systems-when-and-how-to-use-them; claude.com/blog/whats-new-in-claude-managed-agents.
- code.claude.com/docs/en/agent-sdk/overview (Agent SDK cluster).

## Doubts
- Page count: 00-inventory.md says 46 pages; the live llms.txt (fetched 2026-10-29) lists 41 under managed-agents/, and all
  41 were read. If 5 pages were removed or renamed since the inventory, they are not covered here.
- Harness evidence is from the local copy `D:\arcnave-harness`. The live harness runs on the VM and may differ.
- Top gap 1 (subagent approvals invisible) comes from reading api.py, events.py, approvals.py, subagents.py and the UI
  bridge; it was not reproduced in a run.
- MA-23-25 (sandbox reaching vLLM or the harness API with network on) and MA-40-17 (prefix-check escape) were not tested.
- Line numbers for subagents.py, approvals.py, memory.py and skills.py were derived from concatenated `cat -n` output and
  re-checked with grep for the cited lines; a few ranges may be off by one line.
- Code samples in languages other than the first of each group were not read one by one (see the method note).
- The advisor (MA-09-54) has no obvious local equivalent; treating a "checker" call as one is a judgement, not a
  documented mapping.
