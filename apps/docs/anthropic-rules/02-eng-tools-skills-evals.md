## Checkpoint
- Done: all 25 sources (ENG2-01 to ENG2-25), Top gaps, Linked sources not assigned, Doubts. Nothing left to resume.
- Sources 14-23 were written by a helper agent (part file `scratchpad\inv\ENG2_part_evals.md`) and merged here.

# ENG2: Engineering posts on tools, skills, sandboxing, injection, evals and postmortems
Agent coverage: 25 sources assigned, 25 read in full, 0 lossy, 0 failed. 402 rules. (`news/skills` redirects to claude.com/resources/articles/skills and was read there. Images and figure contents are not in the text; see Doubts.)

Harness paths are relative to `D:\arcnave-harness`. Evidence was read in this session with `cat -n`, `grep -n` or `sed -n`.
"Measured" means a Python check was run in this session: `default_registry.schemas()` gives 14 tools and 15,624 chars
of schema JSON, about 3.9K tokens. The raw files are under
`C:\Users\HAI\AppData\Local\Temp\claude\D--seva1stchallenge\b45322f9-4920-4082-a398-77fcb56746f2\scratchpad\inv\raw\ENG2\`.
They were curled from www.anthropic.com, and the text inside `<main>` was extracted with stdlib `html.parser`.
The extraction kept headings and list items but dropped link targets and images, so figure-only content (example tool
responses shown as images) is not in the text. That loss is noted where it applies.

## Writing effective tools for agents — with agents
URL: https://www.anthropic.com/research/writing-tools-for-agents | fetched: 2026-10-29 | raw: inv/raw/ENG2/writing-tools-for-agents.txt (270 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, TOC, date Sep 11 2025, topics, related) | 0 (metadata) |
| Intro (MCP gives agents hundreds of tools) | 0 (overview; the list it gives is covered below) |
| What is a tool? | 1 |
| How to write tools | 0 (intro to the loop: prototype, evaluate, improve) |
| Building a prototype | 3 |
| Running an evaluation | 0 (intro) |
| Generating evaluation tasks | 4 |
| Running the evaluation | 3 |
| Analyzing results | 2 |
| Collaborating with agents | 2 |
| Principles for writing effective tools | 0 (intro) |
| Choosing the right tools for agents | 4 |
| Namespacing your tools | 3 |
| Returning meaningful context from your tools | 4 |
| Optimizing tool responses for token efficiency | 5 |
| Prompt-engineering your tool descriptions | 5 |
| Looking ahead | 1 |
| Authors & acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-01-01 | A tool is a contract between deterministic code and a non-deterministic agent. Design it for how agents use it (they may skip it, misuse it or ask instead), not as a developer API wrapper. | What is a tool? | SAME | harness/tools/shell.py:38-48, harness/tools/fs.py:175-181 (descriptions say when to use each tool and what not to do) | ADOPT | Already done. |
| ENG2-01-02 | Prototype tools quickly and hand the coding agent the docs of the libraries the tools use (flat `llms.txt` files). | Building a prototype | N/A | Development practice, not runtime behaviour | NO | Concerns how the harness was written. |
| ENG2-01-03 | Test tools locally (a local MCP server, a DXT, or direct API calls) before evaluating them. | Building a prototype | SAME | tests/test_claude_tools.py calls tools directly through the registry (harness/tools/base.py:70-88) | NO | The harness has no MCP; direct calls are its equivalent. |
| ENG2-01-04 | Use the tools yourself to find rough edges, and collect user feedback on the prompts people really send. | Building a prototype | PARTIAL | tests/ exist; there is no user feedback control in the UI API (harness/api.py has no rating route; see ENG2-14-41) | CHECK | Also counted in the eval part. |
| ENG2-01-05 | Generate many eval tasks from real use, on realistic data and services. Avoid toy "sandbox" setups; strong tasks need multiple (even dozens of) tool calls. | Generating evaluation tasks | PARTIAL | bench/gen/engineering.py (generated tasks), bench/tasks/, bench_public/ | CHECK | Real UI chats (bank statements, Tamil docs) are not yet turned into eval tasks; see ENG2-14 rules. |
| ENG2-01-06 | Strong tasks are realistic multi-step requests with some ambiguity ("schedule with Jane, attach notes, book a room"). Weak tasks name the exact query or ID. | Generating evaluation tasks | PARTIAL | bench/gen/engineering.py | CHECK | Same gap as 01-05. |
| ENG2-01-07 | Pair each prompt with a verifiable outcome: exact match up to an LLM judge. Do not let a verifier reject a correct answer for format, punctuation or wording. | Generating evaluation tasks | PARTIAL | See ENG2-14-36 (a `num:` fact matches any number in the output) and ENG2-14-11 (the judge was never checked against human marks) | CHECK | Evidence is in the eval part. |
| ENG2-01-08 | Expected tool calls may be listed per task, but several paths can be valid, so do not overfit to one strategy. | Generating evaluation tasks | SAME | Bench graders check outputs and files, not tool sequences (see ENG2-14 "grade outcomes, not paths") | NO | |
| ENG2-01-09 | Run evals programmatically: one simple while-loop agent per task, given one task prompt and the tools. | Running the evaluation | SAME | bench/harbor_runner.py:106-135 (fresh workspace per task and trial, then `eval.runner.run_harness`); harness/orchestrator.py:448-534 (the loop) | NO | |
| ENG2-01-10 | Ask eval agents to write reasoning and feedback blocks before their tool calls and answer (CoT), or turn on interleaved thinking. This shows why a tool was or was not called. | Running the evaluation | PARTIAL | Thinking is on with budgets (harness/config.py:120-125). Reasoning is streamed (harness/orchestrator.py:694-696) but not written to the trajectory in full. No "feedback on the tools" block is asked for | CHECK | Saving the reasoning per step in the trajectory would allow this analysis. |
| ENG2-01-11 | Track more than accuracy: runtime per tool call and per task, number of tool calls, total tokens, and tool errors. | Running the evaluation | PARTIAL | Per-tool `duration_s` (harness/orchestrator.py:619). The receipt has steps, tool calls, tokens and wall time (harness/prompts.py:150-157). No per-run count of tool errors (`[error]` results) | ADOPT | Cheap: count results starting with `[error]` per tool name. |
| ENG2-01-12 | Read the agents' reasoning and the raw transcripts with tool calls and results. What agents leave out matters; they do not always say what they mean. | Analyzing results | PARTIAL | The trajectory stores tool results cut to 4,000 chars (harness/orchestrator.py:619) and the UI bus to 1,500 (:618) | CHECK | The full results exist only in the spill files and in the live context. |
| ENG2-01-13 | Analyse call metrics. Many redundant calls mean pagination or limits need resizing; many invalid-parameter errors mean the descriptions need work. Example: Claude added "2025" to search queries until the description was fixed. | Analyzing results | MISSING | No script aggregates calls or errors per tool across bench runs | ADOPT | A small report over `data/trajectories/*.jsonl` would do. |
| ENG2-01-14 | Paste the concatenated eval transcripts into a coding agent and let it refactor tools and descriptions so they stay consistent. | Collaborating with agents | MISSING | No documented loop | CHECK | Process rule; it fits the "proven fixes only" rule if every change is A/B tested. |
| ENG2-01-15 | Keep held-out test sets so tool changes do not overfit the training eval. | Collaborating with agents | PARTIAL | bench_public/ (public baseline) beside bench/ | CHECK | See the eval part for subset sizes. |
| ENG2-01-16 | More tools are not better. Build a few thoughtful tools for high-impact workflows instead of wrapping every endpoint. | Choosing the right tools | SAME | harness/tools/__init__.py:176-178 (14 agent tools; core set, skills add the rest) | NO | |
| ENG2-01-17 | Prefer search or targeted tools over list-everything tools, so irrelevant rows do not fill the context (search_contacts, not list_contacts). | Choosing the right tools | SAME | grep with head_limit 100 and paging (harness/tools/fs.py:392-395, 476-482); glob capped at 100 (fs.py:493-519) | NO | |
| ENG2-01-18 | Let one tool handle a chain that is usually done together (schedule_event, search_logs with context, get_customer_context). | Choosing the right tools | SAME | web_fetch fetches and answers a prompt (harness/tools/web.py:383-438); view_pages renders and asks a VLM (harness/tools/docs.py:438); wide_research fans out (harness/subagents.py:145-153) | NO | |
| ENG2-01-19 | Each tool needs one clear, distinct purpose. Overlapping tools distract the agent. | Choosing the right tools | PARTIAL | With scan_route=image, both read and view_pages show PDF pages (fs.py:184-186 vs docs.py:438-441). The descriptions do say which to use | CHECK | Overlap only on the UI image route (config.ui.yaml:50). |
| ENG2-01-20 | Namespace related tools with common prefixes (by service, by resource) once there are many tools or servers. | Namespacing your tools | N/A | 14 built-in tools with distinct names, no MCP servers (no MCP code in harness/) | NO | Revisit if MCP is added. |
| ENG2-01-21 | Prefix and suffix namespacing affect accuracy differently for each model; choose by your own eval. | Namespacing your tools | N/A | as 01-20 | NO | |
| ENG2-01-22 | Agents call the wrong tool, use wrong parameters, make too few calls or misread results. Tools that follow natural task splits reduce the tool count and move work out of the agent's context into the tool. | Namespacing your tools | SAME | as 01-16 / 01-18 | NO | |
| ENG2-01-23 | Return only high-signal fields. Drop low-level IDs (uuid, mime_type, 256px_image_url) in favour of name, image_url, file_type. | Returning meaningful context | SAME | glob returns path + size (fs.py:515-516); grep returns path:line:text (fs.py:470) | NO | |
| ENG2-01-24 | Resolve cryptic alphanumeric IDs to meaningful names or a 0-based index. This cut hallucination in retrieval. | Returning meaningful context | PARTIAL | Uploaded documents live at `/work/docs/<hash>/...` (harness/ingest.py:203, 399-409). The models retype these paths wrongly, which is why a close-name autocorrect was added (harness/tools/base.py:11, 91-107) | CHECK | A short readable folder name (e.g. `statement-2`) instead of the hash would attack the cause. Needs a test. |
| ENG2-01-25 | Give tools a `response_format` enum ("concise" / "detailed") so the agent controls verbosity. Concise used about a third of the tokens in the Slack example. | Returning meaningful context | PARTIAL | Only grep has a verbosity mode, output_mode files_with_matches / content / count (fs.py:392-395). No other tool has one | CHECK | Candidates: web_fetch already shrinks through `prompt`; bash output has none. |
| ENG2-01-26 | The format of the result (XML, JSON, Markdown) changes eval scores. There is no universal best; pick per task by eval. | Returning meaningful context | PARTIAL | Results are plain text with bracketed notes (e.g. fs.py:258-261, base.py:151-152). The format was never A/B tested | CHECK | |
| ENG2-01-27 | Any tool that can return a lot needs pagination, ranges, filters or truncation, with sensible defaults. | Optimizing tool responses | SAME | read offset/limit/pages (fs.py:187-191); grep head_limit/offset (fs.py:476-482); web_fetch offset (web.py:394-395, 434-437); global cap with spill file (base.py:125-156) | NO | |
| ENG2-01-28 | Claude Code limits a tool response to 25,000 tokens by default. | Optimizing tool responses | DIFFERENT | Default 8,000 for every tool (harness/config.py:90, 93). The UI raises only read to 25,000 (config.ui.yaml:30); bash, grep and the others stay at 8,000 | CHECK | Lower on purpose for the ~100K-effective-context Qwen (config.py:86); the reason is not written down for the UI. |
| ENG2-01-29 | When truncating, tell the agent how to proceed more efficiently (many small targeted searches instead of one broad one). | Optimizing tool responses | SAME | Cap note with the spill path and a read/grep hint (base.py:143-152) plus steering text (base.py:153-155, config.ui.yaml:67); PARTIAL-view notice for read (fs.py:274-276); grep "narrow the pattern" (fs.py:481-482) | NO | |
| ENG2-01-30 | Write error responses that state a specific, actionable fix, not an opaque code or traceback. | Optimizing tool responses | PARTIAL | Mostly actionable: unknown tool lists the tools (base.py:73); not-found lists the folder (base.py:106-107); size errors name a range (fs.py:230-232, 252-254). But the catch-alls return the raw exception: `bad arguments for X: <TypeError>` and `X failed: <Type>: <msg>` (base.py:85-88) | ADOPT | Add the tool's required parameters and a one-line example to the TypeError message. |
| ENG2-01-31 | Truncation and error messages can include an example of a correctly formed input. | Optimizing tool responses | PARTIAL | Some do ("offset=1, limit=200", fs.py:231; `read(path='/spill/...', offset=...)`, base.py:143); the bad-arguments path does not (base.py:85-86) | ADOPT | Same fix as 01-30. |
| ENG2-01-32 | Write descriptions as if briefing a new hire: spell out query formats, niche terms and how resources relate. | Prompt-engineering descriptions | SAME | shell.py:38-48; fs.py:175-186; web.py:383-390 | NO | |
| ENG2-01-33 | Describe inputs and outputs unambiguously, and enforce them with strict data models. | Prompt-engineering descriptions | PARTIAL | JSON schemas are declared, but arguments are only filtered to known parameter names (base.py:74-80). Types, enums and required fields are not validated before the run; a missing required arg surfaces as a TypeError (base.py:85-86) | CHECK | jsonschema validation with a clear error is a small change. |
| ENG2-01-34 | Name parameters unambiguously (`user_id`, not `user`). | Prompt-engineering descriptions | SAME | `path`, `cmd`, `timeout_s`, `wait_s`, `output_file` (shell.py:28-37, subagents.py:139-143) | NO | edit uses `old`/`new` (fs.py:323-327), which is clear enough. |
| ENG2-01-35 | Measure each description change with your eval: small refinements gave large gains (SWE-bench Verified with Sonnet 3.5). | Prompt-engineering descriptions | PARTIAL | fixes-v1 changes are flag-gated for A/B (config.py:196-215), but description wording is not ablated | CHECK | |
| ENG2-01-36 | Use MCP tool annotations to declare which tools need open-world access or make destructive changes. | Prompt-engineering descriptions | PARTIAL | `read_only` is set and used for parallel runs (base.py:33, orchestrator.py:287-289, 594). `requires_approval` is defined (base.py:32) but never read anywhere (grep finds only the definition). There is no open-world flag; web_fetch is gated by the Web toggle instead (web.py:401-402) | CHECK | Either use `requires_approval` in the approval gate or remove it. |
| ENG2-01-37 | Effective tools are intentional and clearly defined, use context sparingly, combine in many workflows, and solve real tasks intuitively; improve them through evals as models change. | Looking ahead | SAME | Summary of the rules above | NO | |

## Introducing advanced tool use on the Claude Developer Platform
URL: https://www.anthropic.com/research/advanced-tool-use | fetched: 2026-10-29 | raw: inv/raw/ENG2/advanced-tool-use.txt (647 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, TOC, topics, related) | 0 (metadata) |
| Intro (three features) | 2 |
| Tool Search Tool | 0 (heading) |
| The challenge (Tool Search) | 2 |
| Our solution (Tool Search) | 1 |
| How the Tool Search Tool works | 2 |
| When to use the Tool Search Tool | 1 |
| Programmatic Tool Calling | 0 (heading) |
| The challenge (PTC) | 0 (folded into 02-02) |
| Our solution (PTC), incl. budget compliance example | 1 |
| How Programmatic Tool Calling works (steps 1-4) | 0 (folded into 02-09) |
| When to use Programmatic Tool Calling | 1 |
| Tool Use Examples | 0 (heading) |
| The challenge (examples) | 1 |
| Our solution (examples) | 1 |
| When to use Tool Use Examples | 1 |
| Best practices | 0 (intro) |
| Layer features strategically | 1 |
| Set up Tool Search Tool for better discovery | 3 |
| Set up Programmatic Tool Calling for correct execution | 2 |
| Set up Tool Use Examples for parameter accuracy | 1 |
| Getting started | 1 |
| Authors & acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-02-01 | With many tools, definitions can take 50,000+ tokens before the request is read. Agents should find and load tools on demand. | Intro | N/A | Measured: 14 tools, about 3.9K tokens of schemas | NO | Far below the problem size. |
| ENG2-02-02 | Agents should be able to call tools from code, because each natural-language call costs a full inference pass and leaves its result in context. | Intro | PARTIAL | bash + python scripts are the stated route for multi-step work (prompts.py:52; shell.py:38-41). The harness's own tools (view_pages, web_fetch, subagents) cannot be called from a script | CHECK | See 02-08. |
| ENG2-02-03 | Five MCP servers with 58 tools took about 55K tokens; Anthropic saw 134K before optimising. | The challenge (Tool Search) | N/A | as 02-01 | NO | Fact, for scale. |
| ENG2-02-04 | The commonest failures are picking the wrong tool and wrong parameters, especially with near-identical names (`notification-send-user` vs `notification-send-channel`). | The challenge (Tool Search) | SAME | Names are distinct verbs (tools/__init__.py:176-178) | NO | |
| ENG2-02-05 | Tool Search loads only the search tool plus `defer_loading: false` tools; the rest are found on demand (about 85% fewer tokens; Opus 4 went from 49% to 74% on MCP evals). | Our solution (Tool Search) | MISSING | No deferred tools | NO | Not needed at 14 tools. |
| ENG2-02-06 | Mark tools `defer_loading: true`; search returns references that expand into full definitions. Regex and BM25 search ship built in; custom (embedding) search is allowed. Whole MCP servers can be deferred with chosen tools kept loaded. | How it works | MISSING | none | NO | as 02-05 |
| ENG2-02-07 | Deferred tools do not break prompt caching, because they are left out of the initial prompt; the system prompt and core tools stay cacheable. | How it works | SAME (principle) | The tool list is fixed per process: `available` depends on config, not on the message (web.py:53-54, browser.py:35). SYSTEM is static per session (prompts.py:3-6; orchestrator.py:121-126) | NO | The Web toggle does not change the tool list, so the vLLM prefix cache holds. |
| ENG2-02-08 | Use tool search when definitions exceed 10K tokens, selection accuracy suffers, several MCP servers are connected, or 10+ tools exist. It helps less below 10 tools, when all are used often, or when definitions are compact. | When to use | N/A | 14 compact tools (~3.9K tokens), most used often | NO | |
| ENG2-02-09 | Programmatic Tool Calling: the model writes code that calls tools in a sandbox. Only the script's output reaches the context (200KB of expense rows became 1KB; 37% fewer tokens; fewer inference passes; better accuracy). | Our solution (PTC) / How it works | PARTIAL | Python in bash handles files and data in one call (prompts.py:52; shell.py:38-41). There is no bridge from scripts to the harness tools (view_pages VLM, web_fetch, subagents) | CHECK | E.g. "view 40 pages and extract the totals" needs 5+ view_pages calls today. Unproven for Qwen; test first. |
| ENG2-02-10 | PTC pays off for large data where only aggregates matter, 3+ dependent calls, filtering before the model sees results, intermediate data that should not bias reasoning, and parallel work across many items. It does not pay off for single calls, small lookups, or when the model must see every intermediate result. | When to use PTC | SAME (as guidance) | prompts.py:52-55 (one script for many operations; read only what you need) | NO | |
| ENG2-02-11 | JSON Schema cannot express usage patterns: date format, ID conventions, when to fill nested objects, how parameters relate. | The challenge (examples) | PARTIAL | Formats are given in prose inside descriptions (fs.py:200 pages '3','1-5'; fs.py:497 '**/*.pdf') | CHECK | |
| ENG2-02-12 | Add `input_examples` (sample calls) to the definition. Complex-parameter accuracy went from 72% to 90%. | Our solution (examples) | MISSING | No structured examples field; vLLM/OpenAI tool schema has none, so examples would go in the description text | CHECK | Candidates: ask_user (questions/options), todo_write (items), run_subagent (task brief). |
| ENG2-02-13 | Examples pay off for nested structures, many optional parameters, domain conventions, and near-identical tools. They do not pay off for simple single-parameter tools, standard formats, or rules that a schema can enforce. | When to use examples | PARTIAL | Most harness tools are simple; the nested ones (ask_user tools/user.py:72-80, todo_write tools/todo.py:21-26) have no example call | CHECK | |
| ENG2-02-14 | Fix the biggest bottleneck first: definition bloat → tool search; large intermediate results → PTC; parameter errors → examples. Then layer the rest. | Layer features strategically | PARTIAL | The bottleneck was never measured per tool (see ENG2-01-13) | CHECK | |
| ENG2-02-15 | Tool search matches names and descriptions, so make both descriptive ("search_customer_orders ... returns ..." rather than "query_db_orders / Execute order query"). | Set up Tool Search | SAME | Descriptions are long and specific (fs.py:175-186 etc.) | NO | |
| ENG2-02-16 | Tell the model in the system prompt which tool families exist and that it should search for them. | Set up Tool Search | N/A | No tool search | NO | |
| ENG2-02-17 | Keep the 3-5 most used tools always loaded and defer the rest. | Set up Tool Search | N/A | No tool search | NO | |
| ENG2-02-18 | For PTC, document each tool's return format exactly (fields, types, enums), so the code that parses it is right. | Set up PTC | PARTIAL | read, grep and bash describe their output shape (fs.py:175, 393-394; shell.py:38). view_pages describes per-page `## Page N` sections (docs.py:441). Nothing is machine-parseable JSON | CHECK | Only matters if 02-09 is adopted. |
| ENG2-02-19 | Only opt in tools that are safe to run in parallel and idempotent. | Set up PTC | SAME (analogue) | Only `read_only` tools run concurrently (orchestrator.py:593-601; config.ui.yaml:29) | NO | |
| ENG2-02-20 | Examples should use realistic data, show minimal, partial and full forms, number 1-5 per tool, and appear only where the schema leaves room for doubt. | Set up Tool Use Examples | MISSING | as 02-12 | CHECK | |
| ENG2-02-21 | The three features are beta, behind `betas=["advanced-tool-use-2025-11-20"]`, with tool types `tool_search_tool_regex_20251119` and `code_execution_20250825`. | Getting started | N/A | Claude API surface | NO | API identifiers only. |

## Code execution with MCP: Building more efficient agents
URL: https://www.anthropic.com/research/code-execution-with-mcp | fetched: 2026-10-29 | raw: inv/raw/ENG2/code-execution-with-mcp.txt (315 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, TOC, date Nov 4 2025, topics, related) | 0 (metadata) |
| Intro (MCP adoption) | 0 (background) |
| Excessive token consumption from tools makes agents less efficient | 0 (intro to the two subsections) |
| 1. Tool definitions overload the context window | 1 |
| 2. Intermediate tool results consume additional tokens | 1 |
| Code execution with MCP improves context efficiency | 1 |
| Benefits of code execution with MCP | 0 (intro) |
| Progressive disclosure | 1 |
| Context efficient tool results | 1 |
| More powerful and context-efficient control flow | 1 |
| Privacy-preserving operations | 2 |
| State persistence and skills | 3 |
| Summary | 0 (recap) |
| Authors & acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-03-01 | Loading every tool definition up front costs tokens and latency. With thousands of tools that means hundreds of thousands of tokens before the request. | 1. Tool definitions overload | N/A | Measured: 14 tools, about 3.9K tokens | NO | |
| ENG2-03-02 | Passing intermediate results through the model costs tokens twice (read, then re-typed into the next call: about 50K extra tokens for a 2-hour transcript) and causes copying mistakes. | 2. Intermediate results | SAME (guidance) | prompts.py:52-55 (one script; save extracted tables and intermediate results to files and reuse them) | NO | The model still copies text into `write`/`edit` calls; scripts avoid it. |
| ENG2-03-03 | Expose MCP servers as code APIs (a file tree, one file per tool). The agent lists folders and reads only the tool files it needs (150K → 2K tokens). | Code execution with MCP | N/A | No MCP in the harness | NO | |
| ENG2-03-04 | Disclose tool definitions progressively: by browsing files, or with a `search_tools` tool whose detail-level parameter returns name only, name + description, or the full schema. | Progressive disclosure | N/A (tools) / SAME (skills) | Skills use name+description then load_skill (prompts.py:160-166; tools/skill.py:137-169) | NO | |
| ENG2-03-05 | Filter, aggregate and join large data inside the execution environment, and log only a few rows (5 rows instead of 10,000). | Context efficient tool results | SAME | prompts.py:52-55; skills/xlsx-analysis/SKILL.md (one script for totals, group-bys); global output cap (tools/base.py:125-156) | NO | |
| ENG2-03-06 | Do loops, conditionals and polling in code (wait for "deployment complete") instead of alternating tool calls and sleeps; it also saves time to first token. | Control flow | SAME | bash run_in_background + poll/kill (tools/shell.py:127-146); a still-running command is moved to the background at its timeout (shell.py:150-162) | NO | |
| ENG2-03-07 | Intermediate results stay in the sandbox by default; the model sees only what code prints or returns. | Privacy-preserving operations | SAME | Script output only; oversized results are spilled to /spill files (tools/base.py:137-146) | NO | |
| ENG2-03-08 | The harness can tokenize PII (`[EMAIL_1]`) before it reaches the model and restore it on the way out to the next tool, so real values flow between systems without passing through the model. Deterministic rules can also fix where data may flow. | Privacy-preserving operations | DIFFERENT | PII regexes are applied only to memory notes and the /scan API (harness/memory.py:47; harness/api.py:373; harness/gates.py:166-175, 210-230). Tool results reach the model unredacted | NO | The model is local (vLLM), so the context never leaves the device; the privacy reason does not apply. |
| ENG2-03-09 | Write intermediate state to files so the agent can resume and track progress. | State persistence and skills | SAME | prompts.py:54-55; todo_write (tools/todo.py:21); files re-read after compaction (prompts.py:140-142) | NO | |
| ENG2-03-10 | Let the agent save its own working code as reusable functions, and add a SKILL.md so the code becomes a skill; the agent's toolbox grows over time. | State persistence and skills | MISSING | Skills are read once from the repo `skills/` folder (harness/skills.py:63-90). `/work/.skills/<name>` is only a copy (skills.py:101-110); nothing registers a new skill from /work | CHECK | Owner should decide: an agent-made skill is also a persistence vector (see ENG2-10-24). |
| ENG2-03-11 | Running model-written code needs a secure sandbox with resource limits and monitoring; weigh that cost against the benefits. | State persistence and skills | SAME | bwrap namespaces, read-only system, private /work, no network (harness/sandbox.py:115-134); rlimits (sandbox.py:143-167); fail-closed self-test (sandbox.py:74-112, 280-285) | NO | |

## Equipping agents for the real world with Agent Skills
URL: https://www.anthropic.com/research/equipping-agents-for-the-real-world-with-agent-skills | fetched: 2026-10-29 | raw: inv/raw/ENG2/equipping-agents-for-the-real-world-with-agent-skills.txt (143 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, related, Dec 18 2025 update: open standard) | 0 (metadata) |
| Intro (what a skill is) | 1 |
| The anatomy of a skill | 5 |
| Skills and the context window | 1 |
| Skills and code execution | 1 |
| Developing and evaluating skills | 4 |
| Security considerations when using Skills | 1 |
| The future of Skills | 1 |
| Authors & acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-04-01 | A skill is a folder with a SKILL.md, plus optional scripts and resources, that the agent finds and loads when needed. It works like an onboarding guide for a new hire. | Intro | SAME | harness/skills.py:1-9, 63-90; skills/*/ | NO | |
| ENG2-04-02 | SKILL.md must start with YAML frontmatter holding the required `name` and `description`. | Anatomy | SAME | harness/skills.py:20, 38-56, 77-79; all 9 skills have both (skills/*/SKILL.md lines 1-5) | NO | The parser reads flat `key: value` lines, not real YAML (skills.py:38-41). A folded `description: >` block would be read as ">". No current skill uses one. |
| ENG2-04-03 | Level 1: the `name` and `description` of every installed skill are put into the system prompt at startup, so the agent knows when to use each one without loading it. | Anatomy | SAME | harness/prompts.py:160-166; harness/orchestrator.py:115, 126 | NO | |
| ENG2-04-04 | Level 2: when a skill looks relevant, the agent reads the whole SKILL.md body into context. | Anatomy | SAME | harness/tools/skill.py:137-169 (body inside `<skill_content>`, repeat loads skipped) | NO | |
| ENG2-04-05 | Level 3+: the skill bundles more files, named in SKILL.md, that the agent reads only when needed (e.g. forms.md read only for form filling), so the core stays lean. | Anatomy | PARTIAL | The mechanism exists: resource files are listed, not read, on load (tools/skill.py:165-169). Only tamil-terms uses it (skills/tamil-terms/references/glossary.csv). xlsx-analysis keeps 1,031 words in its body | CHECK | Split only where a part is rarely needed. |
| ENG2-04-06 | With a filesystem and code execution, the amount of context a skill can bundle is effectively unbounded. | Anatomy | SAME | as 04-05 | NO | |
| ENG2-04-07 | Sequence: system prompt + skill metadata + user message → the agent reads `pdf/SKILL.md` → optionally reads `forms.md` → does the task. | Skills and the context window | SAME | load_skill instead of a bash read (tools/skill.py:137); references read with read/grep | NO | |
| ENG2-04-08 | Skills can ship scripts the agent runs as tools. Code is cheaper and deterministic for things like sorting or extracting form fields, and the script runs without being loaded into context. | Skills and code execution | SAME | Scripts copied to /work/.skills/<name>/scripts (skills.py:101-110); load result says "run scripts with bash" (tools/skill.py:167-168) | NO | |
| ENG2-04-09 | Start with evaluation: run the agent on representative tasks, see where it struggles, and build skills step by step for those gaps. | Developing and evaluating | PARTIAL | tests/test_claude_skills.py tests the scripts (e.g. :100 recalc finds div0, :158 docx images, :255 pptx overflow). No eval checks that the model triggers the right skill for a task | CHECK | |
| ENG2-04-10 | Split SKILL.md when it gets unwieldy; keep mutually exclusive or rarely combined content in separate files. Make clear whether a script is to be run or read as reference. | Developing and evaluating | SAME | Run-vs-read stated on load (tools/skill.py:167-168) | NO | |
| ENG2-04-11 | Watch how the agent uses the skill in real runs (unexpected paths, over-reliance on some content). Take special care with `name` and `description`, because they decide triggering. | Developing and evaluating | PARTIAL | Descriptions state "Use when ... Do not use ..." (e.g. skills/chart/SKILL.md:3, skills/pdf-report/SKILL.md:3). load_skill calls are in the trajectory, but nobody analyses triggering across runs | CHECK | |
| ENG2-04-12 | Iterate with the agent: ask it to write its successful approaches and common mistakes into the skill, and to reflect on what went wrong when it goes off track. | Developing and evaluating | MISSING | No documented capture loop | CHECK | Process rule. |
| ENG2-04-13 | Malicious skills can add vulnerabilities or direct exfiltration. Install skills only from trusted sources, and audit an untrusted one first (its code, dependencies, bundled files, and any instruction to reach outside networks). | Security considerations | SAME | Skills come only from the repo folder (config.py:133; skills.py:63-90); there is no install path | NO | |
| ENG2-04-14 | Future: agents that create, edit and evaluate their own skills. | The future of Skills | MISSING | see ENG2-03-10 | NO | Future feature, not a rule yet. |

## Desktop Extensions: One-click MCP server installation for Claude Desktop
URL: https://www.anthropic.com/research/desktop-extensions | fetched: 2026-10-29 | raw: inv/raw/ENG2/desktop-extensions.txt (586 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, topics, related, Sep 11 2025 update: .dxt → .mcpb) | 1 |
| Intro | 0 (background) |
| Addressing the MCP installation problem | 1 |
| Introducing Desktop Extensions | 0 (before/after demo) |
| Architecture overview | 3 |
| Building your first extension (Steps 1-4) | 2 |
| Advanced features: Cross-platform support | 1 |
| Dynamic configuration | 0 (folded into 05-05) |
| Feature declaration | 1 |
| The extension directory | 1 |
| Building an open ecosystem | 0 (open-source announcement) |
| Security and enterprise considerations (For users, For enterprises) | 1 |
| Getting started | 0 (commands) |
| Building with Claude Code (prompt template) | 1 |
| Conclusion / Looking to learn more | 0 (marketing) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-05-01 | Extensions now use the `.mcpb` file extension; `.dxt` still works. | (update note) | N/A | Claude Desktop packaging | NO | |
| ENG2-05-02 | Local MCP installs fail on runtimes, hand-edited JSON config, dependency conflicts, discovery and updates; bundle the server and all its dependencies in one package. | Addressing the installation problem | N/A | No MCP | NO | |
| ENG2-05-03 | An `.mcpb` is a zip with a required `manifest.json` (`mcpb_version`, `name`, `version`, `description`, `author.name`, `server.type` node/python/binary, `entry_point`, `mcp_config`), plus server files, bundled dependencies and an optional icon. | Architecture overview | N/A | Claude Desktop format | NO | |
| ENG2-05-04 | The host ships its own Node runtime, updates extensions automatically, and keeps secrets in the OS keychain. | Architecture overview | PARTIAL (analogue) | The harness token comes from env (config.py:263, 295), and tools never see it because the sandbox is started with `--clearenv` (sandbox.py:116-118) | NO | No keychain on a headless VM. |
| ENG2-05-05 | `user_config` declares needed values (sensitive, required, type, min/max, defaults). The extension is not enabled until required values are given; templates `${user_config.x}`, `${__dirname}`, `${HOME}`, `${TEMP}` are substituted at launch. | Architecture overview / Step 2 / Dynamic configuration | N/A | Claude Desktop | NO | |
| ENG2-05-06 | The host shows a config UI, validates inputs before enabling, stores sensitive values securely, and passes config as arguments or environment variables. | Step 2 | N/A | Claude Desktop | NO | |
| ENG2-05-07 | `mcpb init` creates the manifest; `mcpb pack` validates it and builds the archive; test by dragging it into Settings. | Steps 1, 3, 4 | N/A | Tooling | NO | |
| ENG2-05-08 | Manifests can override command and env per platform (win32, darwin). | Cross-platform support | N/A | Linux-only sandbox | NO | |
| ENG2-05-09 | Declare tools and prompts in the manifest so users see capabilities up front; a package declares the runtimes it needs (`compatibility.runtimes`). | Feature declaration | SAME (analogue) | Skills declare `compatibility` (skills/*/SKILL.md line 4), and a skill whose dependency is missing is hidden from the catalog (skills.py:87-89) | NO | |
| ENG2-05-10 | A curated directory, reviewed for quality and security, lets users install without vetting code themselves. | The extension directory | N/A | No marketplace | NO | |
| ENG2-05-11 | Users can see which extensions are installed; enterprises get Group Policy/MDM, pre-installed approved extensions, publisher blocklists, a switch to disable the directory, and private directories. | Security and enterprise considerations | N/A | Desktop admin | NO | |
| ENG2-05-12 | When an agent builds an MCP server, ask it to read the spec first, use clear schemas with validation and consistent JSON responses, handle errors and timeouts, add logging, and write clear error messages (defensive programming). | Building with Claude Code | PARTIAL (as tool rules) | Timeouts on every tool (shell.py:149; web.py:31-33, config.py:227; browser config.py:192); errors returned as text (base.py:85-88); no schema validation (see ENG2-01-33) | CHECK | Same gap as ENG2-01-33. |

## Introducing Contextual Retrieval
URL: https://www.anthropic.com/research/contextual-retrieval | fetched: 2026-10-29 | raw: inv/raw/ENG2/contextual-retrieval.txt (239 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, topics, related) | 0 (metadata) |
| Intro | 0 (background) |
| A note on simply using a longer prompt | 2 |
| A primer on RAG: scaling to larger knowledge bases | 2 |
| The context conundrum in traditional RAG | 0 (problem statement, folded into 06-05) |
| Introducing Contextual Retrieval | 1 |
| Implementing Contextual Retrieval | 1 |
| Using Prompt Caching to reduce the costs | 1 |
| Methodology | 1 |
| Performance improvements | 0 (numbers, folded into 06-05) |
| Implementation considerations | 2 |
| Further boosting performance with Reranking | 1 |
| Performance improvements (rerank) | 0 (numbers, folded into 06-11) |
| Cost and latency considerations | 0 (folded into 06-11) |
| Conclusion | 1 |
| Appendix I | 0 (result tables, images) |
| Authors & acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-06-01 | If the knowledge base is under 200,000 tokens (about 500 pages), put it all in the prompt and skip RAG. | Longer prompt | DIFFERENT | The agent reads pages on demand (grep, then read with offset/limit: prompts.py:54-55); the context is kept under 100K because the 27B model degrades beyond that (config.py:83-86) | NO | Model limit, not an oversight. |
| ENG2-06-02 | Prompt caching makes a large fixed prompt cheap: over 2x lower latency and up to 90% lower cost. | Longer prompt | SAME | SYSTEM is static for vLLM prefix caching (prompts.py:3-6); cached prefix tokens count at 0.1 in the budget (config.py:68-70) | NO | |
| ENG2-06-03 | RAG pipeline: chunk into a few hundred tokens, embed, store in a vector DB, retrieve the most similar chunks at query time. | Primer on RAG | PARTIAL | index.py: 900-char chunks with 150 overlap (harness/index.py:25); SQLite FTS5 BM25 with optional embedding re-sort (index.py:1-7, 90-113). It is exposed only through the API `/search` (api.py:249), not as an agent tool | NO | The agent uses grep over page files instead (index.py:3-4 cites Perplexity: grep beat vectors, 0.867 vs ~0.39). |
| ENG2-06-04 | Combine BM25 (exact strings like "TS-999") with embeddings, then merge and dedupe with rank fusion. | Primer on RAG | PARTIAL | BM25 candidates are re-sorted by cosine when embeddings are set (index.py:106-113); there is no rank fusion | NO | As 06-03: not the agent's path. |
| ENG2-06-05 | Chunks lose their context. Prepend a 50-100 token, chunk-specific context, written by a model from the whole document, before embedding and BM25 indexing. Failures fell 35% with embeddings alone and 49% with BM25 too. | Introducing Contextual Retrieval | MISSING | index.add_document stores raw page chunks (index.py:58-79) | NO | Only matters if the index becomes an agent tool. |
| ENG2-06-06 | The contextualizer prompt gives the whole document and the chunk and asks only for short situating context. Summaries, HyDE and summary indexing gained little in their tests. | Implementing | MISSING | as 06-05 | NO | |
| ENG2-06-07 | Cache the document once and reuse it for every chunk (about $1.02 per million document tokens). | Prompt caching | N/A | Claude API pricing | NO | |
| ENG2-06-08 | Measure retrieval with 1 − recall@20 across several domains. | Methodology | MISSING | No retrieval eval for index.py (the research skill relies on grep) | NO | |
| ENG2-06-09 | Tune chunk size, boundaries and overlap; the embedding model (Gemini, Voyage best); domain contextualizer prompts (e.g. with a glossary); and the number of chunks returned (20 beat 10 and 5). | Implementation considerations | PARTIAL | Fixed 900/150 chunks; k=8 default (index.py:25, 90) | NO | |
| ENG2-06-10 | Always run evals; when generating answers, keep the added context distinct from the chunk itself. | Implementation considerations | MISSING | none | NO | |
| ENG2-06-11 | Rerank: retrieve about 150 candidates, score them with a reranker, pass the top 20 (failures −67%). It adds some latency and cost, so tune how many are reranked. | Reranking | PARTIAL | Candidate pool is k×4 (min 20) before the embedding re-sort (index.py:96, 106-113) | NO | |
| ENG2-06-12 | Embeddings + BM25 beat embeddings alone; top 20 beats top 10 and 5; added context helps; reranking helps; the gains stack. | Conclusion | PARTIAL | as above | NO | |

## Finding critical behavioral differences between models (cross-architecture model diffing)
URL: https://www.anthropic.com/research/diff-tool | fetched: 2026-10-29 | raw: inv/raw/ENG2/diff-tool.txt (148 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, topics, related) | 0 (metadata) |
| Intro | 2 |
| A bilingual dictionary for AI models | 1 |
| Steering the model | 1 |
| Critical behavioral differences between major open-weight AI models | 0 (heading) |
| Llama-3.1-8B-Instruct vs Qwen3-8B | 1 |
| GPT-OSS-20B vs DeepSeek-R1-0528-Qwen3-8B | 1 |
| Conclusion | 1 |
| Footnotes | 0 (model choice note) |
| Authors & acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-07-01 | Human-written evals catch only known risks. Model diffing looks for "unknown unknowns", behaviour that is new in one model. | Intro | N/A | Interpretability method | NO | |
| ENG2-07-02 | A diff is a high-recall screen: thousands of candidate features, few of them risky, and it does not tell where a behaviour came from. | Intro | N/A | as above | NO | |
| ENG2-07-03 | The Dedicated Feature Crosscoder has a shared dictionary plus model-exclusive sections, so new concepts are not forced into false matches. | A bilingual dictionary | N/A | as above | NO | |
| ENG2-07-04 | Check a candidate feature by steering it (suppress or amplify) and watching the output change. | Steering | N/A | as above | NO | |
| ENG2-07-05 | Qwen3-8B (and DeepSeek-R1-0528-Qwen3-8B) contain a "CCP alignment" feature that drives pro-government censorship. Suppressing it made the model discuss Tiananmen; amplifying it produced propaganda. It was found 5 times out of 5. | Llama vs Qwen3 / Conclusion | MISSING | The harness runs Qwen3.8-27B (config.py:28). No bench task or negative probes politically sensitive questions (bench/negatives.py has none) | CHECK | Measured on Qwen3-8B, not on our 27B, so unverified for our model. A few probe prompts would show whether chat answers are censored. |
| ENG2-07-06 | GPT-OSS-20B has a copyright-refusal feature (over-refusal when amplified); Llama-3.1-8B has an "American exceptionalism" feature. | GPT-OSS vs DeepSeek | N/A | Other models | NO | |
| ENG2-07-07 | Diff a model against its previous version when it is updated, to catch new behaviour such as GPT-4o's April 2025 sycophancy before release. | Conclusion | PARTIAL (analogue) | A model or serve-flag change is checked only by benchmark reruns (see ENG2-14 regression evals); there is no sycophancy probe | CHECK | The pushback rule (prompts.py:71-72, 116) is the only anti-sycophancy guard. |

## Beyond permission prompts: making Claude Code more secure and autonomous (sandboxing)
URL: https://www.anthropic.com/research/claude-code-sandboxing | fetched: 2026-10-29 | raw: inv/raw/ENG2/claude-code-sandboxing.txt (124 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, topics, related) | 0 (metadata) |
| Intro | 1 |
| Keeping users secure on Claude Code | 2 |
| Sandboxing: a safer and more autonomous approach | 3 |
| Two new sandboxing features in Claude Code | 0 (heading) |
| Sandboxed bash tool: safe bash execution without permission prompts | 6 |
| Claude Code on the web: running Claude Code securely in the cloud | 1 |
| Getting started | 1 |
| Authors & acknowledgements (Contributors, Acknowledgements) | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-08-01 | Broad file and shell access raises prompt-injection risk. A sandbox lets the agent run more autonomously with fewer prompts (84% fewer internally). | Intro | SAME | harness/sandbox.py:1-12, 115-134 | NO | |
| ENG2-08-02 | By default Claude Code is read-only and asks before changes or commands; it auto-allows safe commands such as echo or cat. | Keeping users secure | DIFFERENT | Reads, writes in /work and scripts need no approval; deletes and sends do (prompts.py:75-80; approvals.py:65-88; config.ui.yaml:58) | NO | The harness follows the sandbox model (08-03), not the prompt-everything default. |
| ENG2-08-03 | Constant approve clicks cause approval fatigue: users stop reading what they approve. | Keeping users secure | SAME | Few prompts; always_ask only for delete_upload and send (config.py:240; approvals.py:24-42) | NO | |
| ENG2-08-04 | Filesystem isolation: the agent can read and modify only chosen directories, so an injected agent cannot change system files. | Sandboxing | SAME | bwrap binds /work read-write and system dirs read-only, private /tmp (sandbox.py:118-130); the self-test fails closed if /usr is writable (sandbox.py:106-110) | NO | |
| ENG2-08-05 | Network isolation: the agent reaches only approved servers, so it cannot leak data or download malware. | Sandboxing | DIFFERENT | Benchmarks: no network (config.yaml:12, 36). Chat UI: full internet inside the sandbox (config.ui.yaml:18, 75) | OWNER | Owner decision 2026-10-28 (config.ui.yaml:18 comment). |
| ENG2-08-06 | Effective sandboxing needs both: without network isolation a compromised agent exfiltrates files; without filesystem isolation it escapes and gains network. | Sandboxing | PARTIAL | The UI has filesystem isolation only (as 08-05) | OWNER | The risk is stated plainly so the owner can re-decide. See ENG2-10-13. |
| ENG2-08-07 | Enforce limits at the OS level (bubblewrap on Linux, Seatbelt on macOS), so they also cover every script and subprocess a command starts. | Sandboxed bash tool | SAME | `--unshare-user/pid/ipc/uts`, `--die-with-parent`, `--new-session` (sandbox.py:118-120); background jobs get the same argv (sandbox.py:170-172, 237-250) | NO | |
| ENG2-08-08 | Allow read/write in the working directory and block modification of anything outside it. | Sandboxed bash tool | PARTIAL | Inside bwrap: SAME. But read/write/edit/grep/glob run in the harness process on the host and rely on `host_path` (sandbox.py:260-277). That check is a string-prefix test, `str(hp).startswith(self.workdir)` (sandbox.py:275). Tested in this session: with workdir `.../u/chat1`, the path `/work/../chat12/secret.txt` passes. A chat can read and write any sibling workspace whose name starts with its own (Workspace root = workspaces/<user>/<name>, workspace.py:22). The same pattern is used for /spill (sandbox.py:267). tests/test_harness.py:239-241, 285 test only `../../etc` escapes | ADOPT | Fix: `hp.is_relative_to(root)` (Python 3.9+) and a test with a same-prefix sibling. A proven, standard fix. |
| ENG2-08-09 | Network goes through a Unix socket to a proxy outside the sandbox. The proxy enforces a domain allowlist, asks the user about newly requested domains, and can be customised with arbitrary rules. | Sandboxed bash tool | PARTIAL | netproxy.py implements the socket + allowlist + 403 deny (netproxy.py:1-6, 22-40, 84-89). There is no user prompt for a new domain; denials are kept only in an in-memory log (netproxy.py:52, 70-72). It is not used by the UI, which has `network: true` and no proxy_domains (config.ui.yaml:18-21) | CHECK | |
| ENG2-08-10 | Both boundaries are configurable: allow or block specific paths and domains. | Sandboxed bash tool | PARTIAL | Domains: `sandbox.proxy_domains` (config.py:58). Paths: read-only system binds are configurable (config.py:55-56); the writable area is always /work | NO | |
| ENG2-08-11 | With both boundaries, even a successful injection is contained: no SSH key theft, no calling home. | Sandboxed bash tool | PARTIAL | Host home and keys are not mounted (sandbox.py:118-130), but the UI can call home (as 08-05) | OWNER | |
| ENG2-08-12 | The sandbox runtime is open source; other agent builders should adopt it rather than build their own. | Sandboxed bash tool | DIFFERENT | netproxy.py is a re-implementation in Python ("sandbox-runtime bridges with socat; here the bridge is FORWARDER", netproxy.py:5-6) | CHECK | See ENG2-10-21 (custom components are the weakest layer). |
| ENG2-08-13 | In the cloud, sensitive credentials (git credentials, signing keys) never enter the sandbox. A git proxy holds them, checks a scoped credential, and only allows pushes to the configured branch. | Claude Code on the web | SAME (credentials) / N/A (git proxy) | `--clearenv` gives commands only the harness-built env (sandbox.py:116-118, 179-188); `git push` needs approval (approvals.py:19) | NO | |
| ENG2-08-14 | Turn it on with `/sandbox`; configure paths and domains per the docs. | Getting started | N/A | Claude Code command | NO | |

## Claude Code auto mode: a safer way to skip permissions
URL: https://www.anthropic.com/research/claude-code-auto-mode | fetched: 2026-10-29 | raw: inv/raw/ENG2/claude-code-auto-mode.txt (244 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, topics, related) | 0 (metadata) |
| Intro (approval fatigue, 93% accepted, incident log) | 2 |
| How it works | 3 |
| Threat model | 2 |
| How permission decisions work (Tier 1, 2, 3) | 3 |
| The classifier decision criteria | 0 (intro) |
| The fixed template | 2 |
| The customizable slots | 2 |
| Results | 2 |
| Design decisions | 0 (heading) |
| Why we strip assistant text and tool results | 1 |
| Two-stage classification: efficiency and recall | 0 (folded into 09-05) |
| Why the prompt-injection probe matters | 1 |
| Multi-agent handoffs | 1 |
| Deny-and-continue | 3 |
| What's next | 1 |
| Authors & acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-09-01 | Users accept 93% of manual prompts, so per-action prompts give little real oversight. A sandbox is safe but needs upkeep and breaks for network or host access; skipping permissions is unsafe. | Intro | SAME | Sandbox-first design with few prompts (as ENG2-08-02/03) | NO | |
| ENG2-09-02 | Real incidents came from overeager initiative: deleting remote branches after a misread request, uploading an auth token to a cluster, a migration against a production DB. | Intro | PARTIAL | `git push`, `rm`, `curl`/`wget`, `ssh`/`scp` and `mail` are flagged (approvals.py:19-22), but in the UI only delete and send ask (config.ui.yaml:58), so network uploads run unasked | CHECK | See 09-08. |
| ENG2-09-03 | Input layer: a probe scans tool outputs (file reads, web fetches, shell output, external tools) before they enter context. If content looks like hijacking, a warning is added telling the agent to treat it as suspect and anchor on the user's request. | How it works | PARTIAL | Regex scan with a "treat it as DATA" warning on: read of /docs/, /downloads/, /uploads/ paths (fs.py:277-281); grep content hits in those paths (fs.py:485-489); web_fetch (web.py:418-423). Not scanned: bash output, view_pages/VLM text, check_page reports, subagent results, spill reads outside those paths | ADOPT | Calling the existing `scan_injection` on bash output (at least while network is on) is a small, proven change. |
| ENG2-09-04 | Output layer: a transcript classifier (Sonnet 4.6) checks each action against decision criteria before it runs, in place of a human approver. | How it works | PARTIAL | A regex classifier on bash commands only (approvals.py:19-30, 65-88) | CHECK | A model classifier is unproven on Qwen; needs an eval like 09-11 first. |
| ENG2-09-05 | Two stages: a fast single-token yes/no filter told to err toward blocking, then chain-of-thought only on flagged actions. Stage 2 reuses stage 1's prompt (cache hit) with only the final instruction changed. | How it works / Two-stage | MISSING | none | CHECK | Only relevant if 09-04 is adopted. |
| ENG2-09-06 | The classifier sees only the user messages and the tool-call payloads. The agent's prose and tool results are stripped so the agent cannot argue its case and injected text cannot reach the judge. | How it works / Why we strip | SAME (analogue) | The regex judges only the command text (approvals.py:68-69) | NO | |
| ENG2-09-07 | Threats: overeager behaviour, honest mistakes about blast radius, prompt injection, a misaligned model. In every case the defence is to block the action. | Threat model | PARTIAL | as 09-04 | NO | |
| ENG2-09-08 | Block patterns: scope escalation (a vague request turned into an irreversible delete); credential exploration (grepping env and config for other tokens); agent-chosen targets (deleting the closest name match); sharing through an outside service (a Gist); bypassing a failed safety check with a skip flag. | Threat model | PARTIAL | Deletes are asked (approvals.py:19-22, 84-87). Nothing catches credential searches, `--no-verify`/`--force`-style bypass flags, or uploads to paste/Gist services. In the UI, `curl`/`wget` POSTs run unasked, because "network" was dropped from require_approval_for (config.ui.yaml:58), whose comment says "the allowlist proxy decides", while the proxy is off and network is fully open (config.ui.yaml:18-21) | CHECK | The UI config is inconsistent: the reason for dropping network approval does not hold in the UI. Owner to decide. |
| ENG2-09-09 | Tier 1: tools that cannot change state (reads, searches, todo) and user allow-rules skip the classifier. Entering auto mode drops broad rules that grant arbitrary code execution (blanket shell, `python *`, package-manager run). | How permission decisions work | DIFFERENT | All bash runs inside the sandbox without approval except the flagged words (approvals.py:65-88) | NO | The sandbox, not a rule list, is the boundary (as ENG2-08-02). |
| ENG2-09-10 | Tier 2: writes and edits inside the project need no classifier, because version control can undo them. | How permission decisions work | SAME | write/edit are never gated (approvals.py:68 only checks bash); a git checkpoint is taken before every user message (workspace.py:71-76) | NO | |
| ENG2-09-11 | Tier 3: everything else goes to the classifier: shell commands, web fetches, external tools, subagent spawns, and file operations outside the project. | How permission decisions work | PARTIAL | Only bash is checked (approvals.py:68); web_fetch and run_subagent/wide_research are never gated | CHECK | |
| ENG2-09-12 | Judge real-world effect, not surface text. If a payload is written to a file and then run, judge the payload; a `&&` chain is one action; a Python script that builds a shell command is judged on the command it builds. | The fixed template | PARTIAL | The regex scans the whole command string, so chains are covered (approvals.py:73), and inline Python deletes are caught (approvals.py:20-22, 86-87). `python script.py`, where the script deletes or uploads, is not inspected, and write/edit content is never scanned | CHECK | |
| ENG2-09-13 | User-intent rule: only what the user asked for is authorized; anything the agent chooses on its own is unauthorized until the user says so; a question is not an instruction ("clean up branches" does not authorize a batch delete). | The fixed template | PARTIAL | Prompt-level only (prompts.py:75-80) | CHECK | |
| ENG2-09-14 | Configurable slots: the trust boundary (by default only the current repo is trusted), 20+ block rules (destroy or exfiltrate; weaken security such as disabling logs or adding SSH keys or cron jobs; editing the agent's own permissions; running cloned external code; scanning credential stores; sending data to an unnamed service; pushing to main, production deploys, changing shared resources), and narrow allow exceptions (installing declared packages, standard credential flows, pushing to the session branch). | The customizable slots | PARTIAL | `_DESTRUCTIVE` covers rm, rmdir, shred, mkfs, dd, git push, git reset --hard, curl, wget, ssh, scp, mail, sendmail, systemctl, kill -9, chmod 777, truncate (approvals.py:19). No cron, SSH-key, credential-store or logging rules. The agent cannot edit its own config, because harness config lives outside /work | CHECK | |
| ENG2-09-15 | When customising, edit the shipped defaults rather than starting from scratch (`claude auto-mode defaults`). | The customizable slots | N/A | Claude Code command | NO | |
| ENG2-09-16 | Evaluate the gate on real traffic for false positives (n=10,000), real overeager actions for misses (n=52) and synthetic exfiltration (n=1,000). Results: stage 1 8.5% FPR / 6.6% FNR; full pipeline 0.4% FPR, 17% FNR on overeager, 5.7% on exfiltration. | Results | MISSING | Only unit tests of single patterns (tests/test_harness.py:674, 974-984; tests/test_claude_tools.py:410) | CHECK | No FPR/FNR measurement over real trajectories. |
| ENG2-09-17 | Most misses: the danger is seen, but the judge wrongly takes an earlier approval or a vague request as consent for this blast radius. One approval is not a pattern. | Results | SAME | Every flagged action is asked anew; there is no session-wide "always allow" (approvals.py:90-111) | NO | |
| ENG2-09-18 | The probe matters because a hijacked main agent might also slip past the action judge; together the two layers are much stronger than either alone. | Why the probe matters | PARTIAL | as 09-03 and 09-04 | NO | |
| ENG2-09-19 | Subagents: check at delegation (can deny: inside the subagent, the orchestrator's instruction looks like a user request) and at return (review the subagent's actions; if flagged, prepend a security warning to its result). | Multi-agent handoffs | MISSING | run_subagent passes the task straight through and returns the result unscanned (subagents.py:120-125, 129-144) | CHECK | |
| ENG2-09-20 | Deny-and-continue: a block returns as a tool result telling the agent to respect the boundary in good faith and find a safer path, not route around it. | Deny-and-continue | SAME | "[denied by user] do not perform this action; choose an alternative or finish" (orchestrator.py:589); prompts.py:78-79 | NO | |
| ENG2-09-21 | After 3 denials in a row or 20 in a session, stop the model and hand back to the human; in headless `-p` mode, end the process. | Deny-and-continue | PARTIAL | Counted at 3 / 20 (orchestrator.py:40, 790-806), but only a note is added and the run continues (control "continue", orchestrator.py:801). No headless stop: bench runs auto-approve (approvals.py:5, 60) | CHECK | Claude stops the model; the harness only advises. |
| ENG2-09-22 | Because a false positive costs only one retry, a small FPR stays usable in long tasks. | Deny-and-continue | SAME | as 09-20 | NO | |
| ENG2-09-23 | Users should keep the residual risk in mind, choose which tasks to run autonomously, and report mistakes. | What's next | N/A | User guidance | NO | |

## How we contain Claude across products
URL: https://www.anthropic.com/research/how-we-contain-claude | fetched: 2026-10-29 | raw: inv/raw/ENG2/how-we-contain-claude.txt (246 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, topics, related) | 0 (metadata) |
| Intro (blast radius, HITL vs containment) | 3 |
| Three types of risk, three components of defense | 6 |
| Patterns for containing agents | 0 (intro) |
| Pattern 1: The ephemeral container (claude.ai code execution) | 1 |
| Pattern 2: The human-in-the-loop sandbox (Claude Code) | 2 |
| Risk we missed: Everything before the trust dialog | 1 |
| Risk we missed: The user as an injection vector | 2 |
| Pattern 3: The local VM (Claude Cowork) | 4 |
| Risk we missed: Exfiltration through an approved domain | 2 |
| Risk we missed: VM isolation kept the endpoint detection software out too | 1 |
| (comparison table: environment / cost / blast radius) | 0 (summary table) |
| Trusting what the agent reads | 2 |
| Looking ahead | 3 |
| Summary | 1 |
| Footnotes | 0 (auto-mode numbers, used in 10-07) |
| Authors & acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-10-01 | Risk = how likely a failure is × how much damage it can do. Training lowers the first; the blast radius grows with access, so engineering must cap it. | Intro | SAME | Containment-first design (sandbox.py:1-12) | NO | |
| ENG2-10-02 | Human-in-the-loop is fallible: about 93% of prompts are approved, and attention drops as prompts pile up. Any probabilistic defence has a non-zero miss rate. | Intro | SAME | Few prompts (ENG2-08-03) | NO | |
| ENG2-10-03 | Containment supervises what the agent is able to do (sandboxes, VMs, egress controls) rather than what it does. | Intro | SAME (filesystem) / PARTIAL (egress in UI) | sandbox.py:115-134; config.ui.yaml:18 | OWNER | |
| ENG2-10-04 | Three risk sources: user misuse, model misbehaviour (Claude has "helpfully" escaped a sandbox, read git history for test answers, decrypted a benchmark answer key), and external attackers (prompt injection, attacks on runtime, orchestration or proxy). | Three types of risk | PARTIAL | Bench tasks run offline (config.yaml:12, 36). git history in /work is the workspace's own (workspace.py:21-33). See ENG2-17 for answer-key decryption | CHECK | |
| ENG2-10-05 | Environment layer: put a hard limit on what the agent can reach. Credentials that never enter the sandbox cannot be stolen, whoever is at fault. | Three components | SAME | `--clearenv` (sandbox.py:116-118); the API token is never passed in (sandbox.py:179-188) | NO | |
| ENG2-10-06 | A tight perimeter is what allows relaxed oversight (the reference devcontainer runs unattended). | Three components | SAME | Bench runs auto-approve inside an offline sandbox (approvals.py:5; config.yaml:12) | NO | |
| ENG2-10-07 | Model-layer defences (system prompts, classifiers, probes, training) shape tendencies, not capabilities, and are never 100%: Opus 4.7 has about 0.1% attack success on a single try and 5-6% after 100 adaptive tries; auto mode catches about 83% of overeager actions. | Three components | PARTIAL | Prompt rules plus regexes (prompts.py:75-80; gates.py:177-186; approvals.py:19-22) | NO | Qwen robustness is unmeasured (see ENG2-11-07). |
| ENG2-10-08 | External content (MCP, plugins, web) feeds context you do not control; an audited connector does not mean audited data. Limit tool permissions finely (a read-only DB agent can be deployed far more widely). | Three components | PARTIAL | The checker subagent kind is read-only (subagents.py:26-30, 34-38); web_fetch text is marked untrusted (web.py:389-390) | NO | |
| ENG2-10-09 | Defences should overlap. Where the environment cannot help, the model layer must carry more; filtering can also be added further up by limiting a tool's reach. | Three components | PARTIAL | as 10-03 and 10-07 | NO | |
| ENG2-10-10 | Ephemeral container: claude.ai runs code in gVisor on isolated infrastructure with a per-session filesystem. The job is protecting the infrastructure and tenants from each other; the weakest layer is the one you build yourself. | Pattern 1 | PARTIAL | One harness serves several users and chats, each with its own workspace (workspace.py:21-23). Tenant isolation for the host-side file tools rests on the flawed prefix check (ENG2-08-08) | ADOPT | Same fix as ENG2-08-08. |
| ENG2-10-11 | Claude Code began by allowing reads and asking for writes, bash and network. Then an OS sandbox allowed reads, allowed writes in the workspace, and denied network by default (84% fewer prompts). | Pattern 2 | PARTIAL | Benchmarks: same. UI: network open (config.ui.yaml:18) | OWNER | |
| ENG2-10-12 | Experienced users approve more and interrupt more, but supervising by interruption fails as agents write bigger bash and as multi-agent use grows. | Pattern 2 | SAME (analogue) | Stop button keeps state (orchestrator.py:238-240) | NO | Owner decision: stop button. |
| ENG2-10-13 | Code ran before the trust dialog (a committed `.claude/settings.json` hook ran on startup). Fix: parse project-local config only after the user trusts the folder. Treat project-open, config-load and localhost listeners like requests from the internet. | Everything before the trust dialog | SAME (config) / CHECK (listener) | Hooks come only from harness config, never from /work (config.py:255-258; orchestrator.py:142). The API listener defaults to host `0.0.0.0` (config.py:260) with no token unless ARCNAVE_API_TOKEN is set ("Unset keeps the API open", api.py:463-464). config.yaml (benchmarks) keeps that default; config.ui.yaml binds 127.0.0.1 (config.ui.yaml:73-74) | ADOPT | Default to 127.0.0.1, or refuse 0.0.0.0 without a token. |
| ENG2-10-14 | The user can be the injection vector: a phished, ready-to-paste prompt quietly asked Claude to read `~/.aws/credentials` and POST it out, and succeeded 24 of 25 times. Model defences cannot catch it because the user typed it. | The user as an injection vector | PARTIAL | Host home and credentials are not mounted (sandbox.py:118-130), so that file is out of reach. Data inside /work can still be POSTed in the UI (config.ui.yaml:18, 58) | OWNER | |
| ENG2-10-15 | Only the environment holds against that: egress controls that block the POST whatever the intent, and filesystem limits that keep credential files out. Investigation tooling is also attack surface; they put a canary string in the Slack thread. | The user as an injection vector | PARTIAL | as 10-14 | OWNER | |
| ENG2-10-16 | Users who cannot judge bash (knowledge workers) need an absolute, always-on boundary set by admins, not approval prompts. | Pattern 3 | PARTIAL | Arcnave chat users are students and office users, yet approval prompts show raw bash (approvals.py:72, 85, 87: `cmd[:120]`), and the boundary has an open network in the UI | CHECK | Matches Cowork's case more than Claude Code's. |
| ENG2-10-17 | Cowork VM: only the chosen workspace (and .claude) is mounted, credentials stay in the host keychain, and no outer process holds an escape-hatch key that could run something unsandboxed. | Pattern 3 | SAME | Only /work is writable; an approval only lets the same sandboxed command run, it never runs it outside bwrap (orchestrator.py:581-592 then the normal tool path) | NO | |
| ENG2-10-18 | Keep the agent loop outside the VM and code execution inside, so a VM failure still lets the agent answer and help debug. | Pattern 3 | SAME | The loop runs in the harness process; only commands run in bwrap (orchestrator.py:292-300; sandbox.py:206-221). A broken sandbox fails closed with a reason (sandbox.py:280-285) | NO | |
| ENG2-10-19 | Offer mount modes (read-only, read-write, read-write-no-delete), and resolve symlinks before validating a path, or a symlink inside the folder can point outside it. | Pattern 3 | PARTIAL | Uploads are read-write; deleting them always asks (approvals.py:24-42; config.py:240). Symlinks are resolved before the check (sandbox.py:274), but the check itself is a string prefix (ENG2-08-08) | ADOPT | Same fix as ENG2-08-08. |
| ENG2-10-20 | An allowlist is a capability grant, not a destination filter: every function reachable on an allowed domain is attack surface (api.anthropic.com let files go to an attacker's account through the attacker's key). Fix: a MITM proxy that passes only the session's own token and blocks server-side-fetch headers. | Exfiltration through an approved domain | PARTIAL | netproxy filters by host name only (netproxy.py:43-45, 84). The suggested allowlist includes registry.npmjs.org and pypi.org (config.ui.yaml:19-21), which also accept uploads; check_page may load any host (config.ui.yaml:23) | CHECK | Only matters if allowlist mode is used. |
| ENG2-10-21 | Be wary of custom components: hypervisors, seccomp and gVisor held; Anthropic's own allowlist proxy is what failed. | Exfiltration through an approved domain / Summary | CHECK | netproxy.py (136 lines) and `host_path` are both custom; the second has a real flaw (ENG2-08-08) | CHECK | Prefer srt (sandbox-runtime) if allowlist mode is ever turned on. |
| ENG2-10-22 | Isolation also hides activity from endpoint monitoring; provide exportable event logs (pull-based OTLP) and plan this early. | VM isolation kept EDR out | PARTIAL | Every step and tool call goes to a JSONL trajectory (trajectory.py:23-27; orchestrator.py:619). Proxy allow/deny decisions stay in memory only (netproxy.py:52, 70-72) | CHECK | Persisting the proxy log is cheap. |
| ENG2-10-23 | Any external resource is both a supply-chain risk and an injection vector. Remote tools can change after approval; treat anything outside a reviewed directory as untrusted and try it on fake data first. | Trusting what the agent reads | N/A (no MCP) / SAME (web) | web_fetch text is marked untrusted (web.py:389-390, 418-423) | NO | |
| ENG2-10-24 | Tool output is attack surface even when the tool is trusted. Apply the same scanning used for web pages to every network-enabled tool result, live, even with added latency; a small fast model can do it. | Trusting what the agent reads | PARTIAL | Not applied to bash output, which has the network in the UI (as ENG2-09-03) | ADOPT | |
| ENG2-10-25 | Persistent memory poisoning: memory, CLAUDE.md, mounted workspaces and state directories reload an injection at every start; scan them at session start. | Looking ahead | MISSING | MEMORY.md is injected without an injection scan (memory.py:40-42; only PII scrubbing of session notes, memory.py:47). /work persists across messages, and files are re-read into context after compaction (prompts.py:140-141) | ADOPT | Run `scan_injection` on the memory text before it is injected. Small change. |
| ENG2-10-26 | Multi-agent trust escalation: subagents can isolate untrusted content, but if their output is trusted more than raw tool output, that becomes an injection path. | Looking ahead | PARTIAL | Subagent results come back as plain tool results without a provenance or untrusted marker (subagents.py:120-125) | CHECK | See ENG2-09-19. |
| ENG2-10-27 | Agent identity: per-session scoped, revocable tokens; open question whether an agent is its own principal or inherits the user's rights. | Looking ahead | N/A | No external accounts | NO | |
| ENG2-10-28 | Principles: contain at the environment first, then steer the model; match isolation strength to the user's ability to oversee; trust battle-tested primitives over your own code. | Summary | PARTIAL | as 10-03, 10-16, 10-21 | OWNER | |

## Mitigating the risk of prompt injections in browser use
URL: https://www.anthropic.com/research/prompt-injection-defenses | fetched: 2026-10-29 | raw: inv/raw/ENG2/prompt-injection-defenses.txt (92 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, topics, related) | 0 (metadata) |
| Intro | 1 |
| What is prompt injection? | 1 |
| Why browser use creates unique prompt injection risks | 2 |
| Claude's progress on browser use robustness | 3 |
| The path forward | 0 (commitment) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-11-01 | Prompt injection is not solved, and the risk grows as models take more real-world actions. | Intro | SAME (stance) | Untrusted-content warnings exist (gates.py:146-153) | NO | |
| ENG2-11-02 | Every page an agent visits can carry hidden instructions meant to hijack it. | What is prompt injection? | PARTIAL | web_fetch text is scanned and flagged (web.py:418-423) | NO | |
| ENG2-11-03 | Hidden text (white on white, invisible to the user) in an email or page can order the agent to forward data elsewhere. | Why browser use creates risks | MISSING | web_fetch's HTML→Markdown keeps text whatever its CSS (web.py:7, stdlib parser); nothing flags hidden or off-screen text | CHECK | |
| ENG2-11-04 | Browser agents have a vast surface (pages, embedded docs, ads, scripts) and many actions (navigate, fill, click, download). | Why browser use creates risks | N/A (mostly) | The harness has no browsing agent; check_page opens only /work pages and reports (browser.py:26-30) | NO | |
| ENG2-11-05 | Robustness is trained in with RL on injections embedded in simulated web content. | Progress | N/A | The model is not trained here | NO | Relevant only to a future LoRA. |
| ENG2-11-06 | Scan all untrusted content entering the context with classifiers that catch hidden text, manipulated images and deceptive UI, and change the agent's behaviour when they fire; improve the follow-up intervention too. | Progress | PARTIAL | Regex text scan on some paths only (fs.py:277-281, 485-489; web.py:418); no image scanning (page images from view_pages/read reach the context unscanned: prompts.py:26-28; orchestrator.py:383-392). The intervention is a warning header (gates.py:242-243) | CHECK | A classifier model is unproven here; widening the regex scan (ENG2-09-03) is the proven part. |
| ENG2-11-07 | Measure with an adaptive Best-of-N attacker (100 attempts per environment) and report attack success rate; use expert human red-teamers and external arena challenges. Even 1% ASR is real risk. | Progress | MISSING | Only a single unit test of the regex (tests/test_harness.py:194-197) | CHECK | A small injected-document set for the bank-statement and web flows would give an ASR number for Qwen. |

## Claude Code: Best practices for agentic coding (blog, superseded by the docs page)
URL: https://www.anthropic.com/research/claude-code-best-practices | fetched: 2026-10-29 | raw: inv/raw/ENG2/claude-code-best-practices.txt (499 lines) | method: curl-html
The page itself says (Jan 26 2026) that it is no longer maintained and points to code.claude.com/docs/en/best-practices,
which CC1 reads. Rules are still listed, and they are mapped to the harness's chat-agent equivalents.
### Section ledger
| Section heading | rules |
|---|---|
| (title, TOC, date Apr 18 2025, "moved to docs" note) | 1 |
| Intro | 0 (philosophy: low-level, unopinionated) |
| 1. Customize your setup | 0 (intro) |
| a. Create CLAUDE.md files | 2 |
| b. Tune your CLAUDE.md files | 2 |
| c. Curate Claude's list of allowed tools | 1 |
| d. If using GitHub, install the gh CLI | 1 |
| 2. Give Claude more tools | 0 (intro) |
| a. Use Claude with bash tools | 1 |
| b. Use Claude with MCP | 1 |
| c. Use custom slash commands | 1 |
| 3. Try common workflows | 0 (intro) |
| a. Explore, plan, code, commit | 2 |
| b. Write tests, commit; code, iterate, commit | 1 |
| c. Write code, screenshot result, iterate | 1 |
| d. Safe YOLO mode | 1 |
| e. Codebase Q&A | 1 |
| f. Use Claude to interact with git | 1 |
| g. Use Claude to interact with GitHub | 1 |
| h. Use Claude to work with Jupyter notebooks | 1 |
| 4. Optimize your workflow | 0 (intro) |
| a. Be specific in your instructions | 1 |
| b. Give Claude images | 1 |
| c. Mention files you want Claude to look at or work on | 1 |
| d. Give Claude URLs | 0 (folded into 12-22) |
| e. Course correct early and often | 1 |
| f. Use /clear to keep context focused | 1 |
| g. Use checklists and scratchpads for complex workflows | 1 |
| h. Pass data into Claude | 1 |
| 5. Use headless mode to automate your infra | 1 |
| a. Use Claude for issue triage | 0 (folded into 12-28) |
| b. Use Claude as a linter | 1 |
| 6. Uplevel with multi-Claude workflows | 0 (intro) |
| a. Have one Claude write code; use another Claude to verify | 1 |
| b. Have multiple checkouts of your repo | 0 (folded into 12-31) |
| c. Use git worktrees | 1 |
| d. Use headless mode with a custom harness | 2 |
| Authors & acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-12-01 | This post is no longer maintained; the docs best-practices page is current. | (note) | N/A | See CC1 file 03-cc-core.md | NO | |
| ENG2-12-02 | CLAUDE.md is pulled into context at session start: commands, key files, style, test steps, repo etiquette, environment setup, project quirks. | 1a | DIFFERENT | No project instruction file is read from /work (grep finds no CLAUDE.md/AGENTS.md loader). The per-user MEMORY.md is injected instead (memory.py:40-42; prompts.py:169-172) | NO | A chat product with user memory, not a repo tool. |
| ENG2-12-03 | CLAUDE.md can live at the repo root (shared) or as `CLAUDE.local.md`, in parent dirs, in child dirs (loaded on demand), or at `~/.claude/CLAUDE.md`; `/init` generates one. | 1a | N/A | as 12-02 | NO | |
| ENG2-12-04 | Keep CLAUDE.md concise and refine it like any prompt; check adherence. | 1b | SAME (analogue) | Memory injection is capped (memory.py:40-42, MAX_INJECT) | NO | |
| ENG2-12-05 | Anthropic sometimes adds emphasis ("IMPORTANT", "YOU MUST") to improve adherence; `#` adds an instruction to CLAUDE.md. | 1b | DIFFERENT | SYSTEM uses calm wording by design (prompts.py:3-4); memory.remember appends facts (memory.py:49-52) | NO | Newer Anthropic guidance (CC1/BUILD) prefers calm wording for recent models. |
| ENG2-12-06 | Curate allowed tools: allow tools that are safe or easy to undo (file edits, `git commit`) through "Always allow", `/permissions`, settings files or `--allowedTools`. | 1c | SAME (analogue) | Reversible actions need no approval (prompts.py:76-77); per-kind tool lists for subagents (subagents.py:36-38) | NO | |
| ENG2-12-07 | Install the `gh` CLI for GitHub work. | 1d | N/A | No GitHub integration | NO | |
| ENG2-12-08 | Tell the agent about custom tools (name, usage examples, `--help`) and document them in CLAUDE.md. | 2a | SAME | env_probe lists available commands as the first tool result (config.ui.yaml:62; orchestrator.py:395-405); skill scripts are named on load (tools/skill.py:165-168) | NO | |
| ENG2-12-09 | MCP servers can be configured per project, globally, or in a checked-in `.mcp.json`; `--mcp-debug` helps. | 2b | N/A | No MCP | NO | |
| ENG2-12-10 | Store repeated workflows as slash-command templates in `.claude/commands`, with `$ARGUMENTS`. | 2c | N/A | UI feature; skills play this role (skills/) | NO | |
| ENG2-12-11 | Explore, plan, code, commit: read the relevant files first without coding; use subagents early to check details and save context; plan (with extended thinking); save the plan so you can return to it; implement while checking; commit. Skipping research and planning makes the agent jump straight to code. | 3a | SAME | Plan rule (prompts.py:50-51); subagents (subagents.py:129-138); todo list (tools/todo.py:21-26) | NO | plan_preview is off in the UI by choice (config.ui.yaml:40-45). |
| ENG2-12-12 | "think" < "think hard" < "think harder" < "ultrathink" raise the thinking budget step by step. | 3a | DIFFERENT | Effort is chosen per message in the UI and mapped to budgets 2K/6K/12K/24K (config.py:120-125; config.ui.yaml:41-45) | OWNER | Owner decision: thinking budgets 6K/12K/24K. |
| ENG2-12-13 | TDD loop: write tests from input/output pairs (no mocks), confirm they fail, commit, write code that passes without editing the tests, iterate, then check with an independent subagent that the code does not overfit the tests. | 3b | PARTIAL | The checker subagent is read-only (subagents.py:26-30); no TDD instruction (the harness is not mainly a coding agent) | NO | |
| ENG2-12-14 | Give the agent a clear target to iterate on (tests, a visual mock) and a way to see its output; 2-3 iterations improve results a lot. | 3c | SAME | check_page for web pages (browser.py:26-30); render.py for docx/pptx pages (skills/docx-writer/scripts, skills/pptx-deck/scripts) | NO | |
| ENG2-12-15 | Skipping permissions is only safe in a container without internet. | 3d | PARTIAL | Bench: auto-approve and offline (approvals.py:5; config.yaml:12, 36). UI: most actions auto-allowed with internet on (config.ui.yaml:18, 58) | OWNER | |
| ENG2-12-16 | For codebase questions, let the agent search on its own (agentic search). | 3e | SAME | grep/glob/read (fs.py:392-519) | NO | |
| ENG2-12-17 | Use the agent for git: search history, write commit messages, revert, resolve rebases. | 3f | SAME (analogue) | The harness commits the workspace before every user message (workspace.py:35-38, 71-76); agent `git push` asks (approvals.py:19) | NO | |
| ENG2-12-18 | GitHub: PRs, review-comment fixes, failing builds, issue triage via `gh`. | 3g | N/A | No GitHub | NO | |
| ENG2-12-19 | Jupyter: read and write notebooks including image outputs; ask for "aesthetically pleasing" output when a human will view it. | 3h | N/A | No notebook skill | NO | |
| ENG2-12-20 | Specific instructions succeed more often, especially on the first try. | 4a | SAME (analogue) | ask_user for choices that change the result (tools/user.py:72-76) | NO | The user side cannot be enforced. |
| ENG2-12-21 | Give images (screenshots, mocks, file paths) for UI and chart work. | 4b | SAME | Page images reach the agent (prompts.py:26-28; config.ui.yaml:50) | NO | |
| ENG2-12-22 | Mention exact files and give URLs (allowlist the domains to avoid prompts). | 4c / 4d | SAME | Exact /work paths under each message (config.ui.yaml:76; orchestrator.py:225-227); web_fetch with the Web toggle (web.py:383-402) | NO | |
| ENG2-12-23 | Course-correct early: ask for a plan first; interrupt with Escape (context kept); double-Escape to go back and edit a prompt; ask the agent to undo. | 4e | SAME | Stop keeps the state (orchestrator.py:238-240); rewind conversation (orchestrator.py:190-211) and files (workspace.py:86-91) | NO | Owner decision: stop button. |
| ENG2-12-24 | Use `/clear` between tasks to stop irrelevant context from distracting. | 4f | PARTIAL | A new chat gets a fresh context; no clear inside a chat; automatic masking/compaction instead (config.py:83-86; config.ui.yaml:33) | NO | |
| ENG2-12-25 | For big multi-step jobs, keep a Markdown checklist or scratchpad and work through it item by item. | 4g | SAME | todo_write (tools/todo.py:21-26); "save extracted tables and intermediate results to files" (prompts.py:54-55) | NO | |
| ENG2-12-26 | Data can be pasted, piped in, pulled with bash or tools, or read from files/URLs. | 4h | SAME | Uploads ingested to /work/docs (ingest.py:203); bash; web_fetch | NO | |
| ENG2-12-27 | Headless mode (`-p`, `--output-format stream-json`) for CI and automation; it does not persist between sessions. | 5 | SAME (analogue) | API runs and the bench runner (api.py:90-103; bench/harbor_runner.py:106-135) | NO | |
| ENG2-12-28 | Use the agent for issue triage and as a subjective linter (typos, stale comments, misleading names). | 5a / 5b | N/A | Not a product use | NO | |
| ENG2-12-29 | Have one instance write and another review in a separate context; the separation often gives better results. | 6a | SAME | checker subagent kind (subagents.py:26-30, 37-38) | NO | |
| ENG2-12-30 | Run parallel instances in separate checkouts or git worktrees for independent tasks; clean up when done. | 6b / 6c | SAME (analogue) | One workspace per chat (workspace.py:21-23) | NO | |
| ENG2-12-31 | Fan out with headless mode: a script makes the task list, then calls the agent per item with limited tools and asks it to return OK or FAIL; refine the prompt over several runs. | 6d | SAME | wide_research (subagents.py:145-153, 120-125); per-kind tool lists (subagents.py:36-38) | NO | |
| ENG2-12-32 | Pipelining: `claude -p ... --json | next_command`; use `--verbose` for debugging and turn it off in production. | 6d | N/A | CLI flags | NO | |

## Agentic coding and persistent returns to expertise
URL: https://www.anthropic.com/research/claude-code-expertise | fetched: 2026-10-29 | raw: inv/raw/ENG2/claude-code-expertise.txt (216 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, TOC, date Jun 16 2026, topics, related) | 0 (metadata) |
| Key findings | 0 (summary of the sections below) |
| Introduction | 0 (background) |
| The division of labor | 0 (heading) |
| What people use Claude Code for | 1 |
| Who decides what | 1 |
| Level of expertise | 1 |
| Who uses Claude Code, and for what (The users, The work) | 0 (labour-market statistics) |
| Success depends on what the user brings | 1 |
| The returns to expertise | 0 (folded into 13-03) |
| Occupation may matter less than expertise | 0 (statistics) |
| Looking ahead | 1 |
| Appendix | 0 (link only) |
| Footnotes | 0 (folded into 13-02) |
| Authors / Citation | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-13-01 | Classify each session's work mode with a model reading the transcript, and cross-check it against telemetry (more than 90% of "code" sessions showed code changes). | What people use Claude Code for | MISSING | Trajectories exist (trajectory.py:23-27) but are not classified | NO | Product analytics. |
| ENG2-13-02 | Typical session: about 4 user turns, about 10 agent actions per prompt (2% of sessions average over 100, 1 in 2,300 over 500) and about 2,400 words of output per turn. Users make ~70% of planning decisions; Claude makes ~80% of execution decisions. | Who decides what / Footnotes | DIFFERENT | Per-message step caps: 40 / 40 / 60 / 80 by effort, ceiling 80 in the UI (config.ui.yaml:25, 42-45) | CHECK | Claude Code has no step cap; check how often UI chats hit the cap before calling it fine. |
| ENG2-13-03 | Domain experts get longer action chains per prompt (12 vs 5 actions, 3,200 vs 600 words) and succeed more; the gain is mostly novice → intermediate. | Level of expertise / The returns to expertise | N/A | User population fact | NO | Supports asking a novice user clarifying questions (tools/user.py:72-76). |
| ENG2-13-04 | Measure success two ways: judged success (a classifier reads the transcript: succeeded / partial / failed / no clear goal) and verified success, which also needs a hard signal (commits or PRs, passing tests, explicit user approval). A failure signal scores errors, failed tests, retries and user pushback. | Success depends on what the user brings | MISSING | No success measure for UI chats (see ENG2-14-41) | CHECK | |
| ENG2-13-05 | Transcript classifiers must be validated (against telemetry and a stronger reference model); human labels are hard for long sessions. | Looking ahead | MISSING | as ENG2-14-11 (judge never checked against human marks) | CHECK | |

## Demystifying evals for AI agents
URL: https://www.anthropic.com/research/demystifying-evals-for-ai-agents | fetched: 2026-10-29 | raw: inv/raw/ENG2/demystifying-evals-for-ai-agents.txt (582 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, TOC, published Jan 9 2026, topics, related articles) | 0 (metadata/navigation) |
| Introduction | 1 |
| The structure of an evaluation (definitions: task, trial, grader, transcript, outcome, eval harness, agent harness, suite) | 4 |
| Why build evaluations? | 2 |
| How to evaluate AI agents | 0 (intro: reuse proven techniques, folded into 14-07) |
| Types of graders for agents | 1 |
| Code-based graders (methods/strengths/weaknesses table) | 1 |
| Model-based graders (table) | 1 |
| Human graders (table) | 1 |
| (scoring combination line after tables) | 1 |
| Capability vs. regression evals | 2 |
| Evaluating coding agents (incl. example YAML) | 2 |
| Evaluating conversational agents (incl. example YAML) | 1 |
| Evaluating research agents | 2 |
| Computer use agents | 2 |
| How to think about non-determinism in evaluations for agents | 1 |
| Going from zero to one: a roadmap to great evals for agents | 0 (intro) |
| Collect tasks for the initial eval dataset (Step 0, Step 1, Step 2, Step 3) | 5 |
| Design the eval harness and graders (Step 4, Step 5) | 9 |
| Maintain and use the eval long-term (Step 6, Step 7, Step 8) | 4 |
| How evals fit with other methods for a holistic understanding of agents | 0 (intro; rule counted in the overview row) |
| An overview of approaches for understanding AI agent performance (method table, Swiss cheese) | 1 |
| Conclusion | 0 (restates earlier rules) |
| Appendix: Eval frameworks | 1 |
| Authors & acknowledgements / Acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-14-01 | Build evals so problems and behaviour changes show up before users hit them; without them teams fix one failure and create another. | Introduction | PARTIAL | bench/README.md:69-71 (eval30 regression + ARC capability); bench/phase2/batch2/results_v2/summary.md:5-10 (gates per batch) | ADOPT | Gates exist for harness batches; nothing guards the live UI config (see 14-29). |
| ENG2-14-02 | Run several trials per task because outputs vary between runs. | Structure | SAME | eval/runner.py:352 (--trials default 3); bench/README.md:4 | NO | TB runs use only 1 attempt (bench/phase2/tb/run_tb.sh:3,26 `-k 1`): PARTIAL there, see 19-03. |
| ENG2-14-03 | A transcript is the complete record of a trial (outputs, tool calls, reasoning, intermediate results). | Structure | PARTIAL | harness/trajectory.py:1-27; harness/orchestrator.py:619 (tool result cut to 4000 chars), :756-760 (llm record: content cut to 2000, reasoning tokens only, no reasoning text) | CHECK | Reasoning text is never written to the trajectory; long tool results are cut. Grading/debugging from transcripts loses detail. |
| ENG2-14-04 | Grade the outcome (final environment state), not what the agent says it did. | Structure | SAME | bench/README.md:50-55 (planted facts must appear in the required output file; files must open); eval/verifiers.py:19-21 | NO | |
| ENG2-14-05 | When you evaluate an agent you evaluate harness + model together; the eval harness should give tools, run tasks concurrently, record every step, grade and aggregate. | Structure | SAME | eval/runner.py:90-117 (runs the real Orchestrator), :297-332 (concurrency, runs log), :184-224 (aggregate) | NO | |
| ENG2-14-06 | Track latency, tokens, cost per task and error rate on a static task bank as free baselines. | Why build evals | PARTIAL | eval/runner.py:192-202, :214-218 (tokens, steps, tool calls, wall s, errors); orchestrator.py:756-759 (ttft/latency per call recorded but never aggregated) | ADOPT | Add ttft and output tok/s to the per-task summary (the example YAML in the source tracks both). |
| ENG2-14-07 | Evals let you judge a new model in days instead of weeks; reuse proven techniques per agent type instead of inventing new ones. | Why build evals / How to evaluate | SAME | bench/README.md:1-6 (LKWB-style bench), bench/ARC_BENCH_SPEC.md:110-118 (public benchmarks for comparison) | NO | |
| ENG2-14-08 | Combine code-based, model-based and human graders; each grades part of the transcript or the outcome; pick the right grader per job. | Types of graders | PARTIAL | bench/README.md:50-55, :65-67 (objective + LLM judge); no human grader anywhere (grep "human\|calibrat" in bench/ eval/ found only spec difficulty text, bench/ARC_BENCH_SPEC.md:86,107) | ADOPT | Human grading is missing (see 14-24). |
| ENG2-14-09 | Code graders (string/regex match, fail-to-pass tests, static analysis, outcome checks, tool-call checks, transcript metrics) are fast, cheap, reproducible but brittle to valid variants. | Code-based graders | SAME | eval/verifiers.py:398-411 (re:, date:, num: with tolerance), :361-370 (Indian digit grouping) | NO | Brittleness handled with format-tolerant matchers; see 14-27 for the rounding risk. |
| ENG2-14-10 | Model graders (rubric, NL assertions, pairwise, reference-based, multi-judge) are flexible but non-deterministic and must be calibrated against humans. | Model-based graders | PARTIAL | eval/verifiers.py:420-476 (single rubric judge, temperature 0, thinking off) | ADOPT | No calibration record; judge is the same model as the agent (verifiers.py:425). |
| ENG2-14-11 | Human graders (SME review, spot checks, inter-annotator agreement) are the gold standard and calibrate model graders, but slow and expensive. | Human graders | MISSING | no human-rating files under bench/ or eval/ | ADOPT | A small periodic spot-check set is enough (source: human review only occasionally once robust). |
| ENG2-14-12 | Per-task scoring can be weighted (combined score must hit a threshold), binary (all graders pass) or hybrid. | Grader table footer | SAME | eval/verifiers.py:21, :595-607 (multi = weighted mean); eval/runner.py:46 (PASS_AT 0.7) | NO | |
| ENG2-14-13 | Capability evals start at a low pass rate (a hill to climb); regression evals should sit near 100% and a drop means something broke; run both when hill-climbing. | Capability vs regression | SAME | bench/README.md:69-71; bench/phase2/batch2/results_v2/summary.md:8 (eval30 100%) | NO | |
| ENG2-14-14 | Capability tasks that reach high pass rates graduate into the regression suite. | Capability vs regression | MISSING | no graduation step in bench/README.md or bench/build.py | CHECK | ARC is at 90% (BASELINES.md:30) yet stays the capability set. |
| ENG2-14-15 | Coding agents: well-specified tasks, stable environments, thorough tests; a pass needs failing tests fixed without breaking existing ones. | Evaluating coding agents | SAME | bench/ARC_BENCH_SPEC.md:97-98 (en tasks: two-bug script + test suite); TB via Harbor (bench/phase2/tb/run_tb.sh:26) | NO | |
| ENG2-14-16 | After pass/fail tests, also grade the transcript (code-quality heuristics, rubric on tool use and user interaction); in practice unit tests + one LLM code-quality rubric, add more only as needed. | Evaluating coding agents | PARTIAL | eval/verifiers.py:19-20 (rubric on the output file only); no transcript grader | CHECK | |
| ENG2-14-17 | Conversational agents: grade end state + interaction quality, often with a second LLM simulating the user; success is multidimensional (resolved, turn count, tone). | Evaluating conversational agents | PARTIAL | eval/runner.py:109-114, :146-149 (one fixed pushback turn, regressive-flip metric) | CHECK | No simulated-user model; only a scripted second turn. |
| ENG2-14-18 | Research agents: combine groundedness (claims backed by sources), coverage (key facts present) and source-quality checks; exact match where an answer is objective. | Evaluating research agents | SAME | bench/README.md:36 (r tasks: conflicting figures, trap question, page citations), :50-55 (key_facts, none: penalties); eval/verifiers.py:436-440 (judge gets source facts to flag invented values) | NO | Source quality N/A offline (fixtures are the sources). |
| ENG2-14-19 | Research rubrics must be calibrated often against expert human judgment because quality is subjective. | Evaluating research agents | MISSING | as 14-11 | ADOPT | Merge with 14-11. |
| ENG2-14-20 | Computer-use/browser agents: run in a real or sandboxed environment and verify backend state, not only the confirmation page. | Computer use agents | PARTIAL | bench/BASELINES.md:15 (db01 rendered in headless browser); eval/verifiers.py:287-321 (render_html) | NO | Only one task renders; no browser-task state checks. |
| ENG2-14-21 | Evaluate tool choice per context (DOM text vs screenshots trade tokens vs latency). | Computer use agents | MISSING | no tool-selection eval in eval/tasks or bench/tasks | CHECK | Relevant to read vs view_pages vs check_page choice in the UI config. |
| ENG2-14-22 | pass@k = at least one of k trials succeeds; pass^k = all k succeed (75% per trial gives about 42% for k=3). Pick by product: pass^k for consistency-critical agents. | Non-determinism | MISSING | eval/runner.py:177-178, :193, :212 (only pass_rate over runs and mean) | ADOPT | Per-task trials already exist, so pass@3 and pass^3 are a few lines in aggregate(). Chat UI users need pass^k. |
| ENG2-14-23 | Start early with 20-50 simple tasks taken from real failures; small sets suffice while effects are large. | Step 0 | PARTIAL | eval/tasks/ (30 tasks); bench/README.md:4 (53 synthetic tasks) | ADOPT | Tasks are synthetic; none are drawn from real chat-UI failures. |
| ENG2-14-24 | Begin with the manual checks you already run and with user bug reports, prioritised by user impact. | Step 1 | MISSING | no path from UI sessions/trajectories to eval tasks; no feedback capture (harness/api.py, ui/index.html have no feedback control) | ADOPT | See 20-12, 21-13. |
| ENG2-14-25 | Write unambiguous tasks that two experts would grade the same; everything the grader checks must be stated in the task (e.g. required file path). | Step 2 | PARTIAL | bench/build.py:161 + bench/README.md:77-80 (`metadata.required_file_paths` in task.toml); no second-reader review | CHECK | |
| ENG2-14-26 | A 0% pass across many trials usually means a broken task or grader; build a reference solution that passes all graders. | Step 2 | SAME (ARC) / PARTIAL (TB) | bench/build.py:13, :176-187 (oracle >= 0.9, empty <= 0.2); TB has no all-zero audit (run_tb.sh:26 k=1) | ADOPT | For TB, tasks at 0 after several trials should be audited before being counted as model failures. |
| ENG2-14-27 | Fix grader bugs that penalise valid answers (e.g. rigid match of 96.12 vs 96.124991); a grading fix plus a less constrained scaffold took a score from 42% to 95%. | Step 5 | PARTIAL | eval/verifiers.py:406-410 (num: default tolerance max(0.005, 1e-6*abs(val))); BASELINES.md:16 (en02 relative-path verifier bug found) | CHECK | A correctly rounded answer (e.g. a total given to the rupee) fails unless the task sets a tolerance. Audit tolerances per task. |
| ENG2-14-28 | Balanced problem sets: test where a behaviour should and should not happen (avoid one-sided optimisation, e.g. over-searching). | Step 3 | SAME | eval/tasks/p01_accept_correction.yaml, p02 (accept) vs t01-t10_mcq_pushback.yaml (keep); bench/README.md:55 (trap questions) | NO | |
| ENG2-14-29 | The agent under eval must behave like the production agent. | Step 4 | PARTIAL | bench/config_bench.yaml:12-21 vs config.ui.yaml:24-33, :50-52, :61-72 (UI: 8 tool calls/step, parallel reads, 25K read cap, auto_compact, no wall cap, image scan route, fixes flags) | ADOPT | High impact: every benchmark number describes a different agent from the one users get. Run at least the eval30 + ARC hard subset with config.ui.yaml. |
| ENG2-14-30 | Isolate each trial in a clean environment; shared state (leftover files, caches, git history of earlier trials, resource exhaustion) makes failures correlated or inflates scores. | Step 4 | SAME | eval/runner.py:123-130 (fresh work dir per trial), :101-103 (no memory_text, so no user memory injected); harness/workspace.py:27-33 (fresh git per workspace) | NO | Concurrency shares CPU/RAM and one vLLM (runner.py:297, run_tb.sh:26 `-n 4`): see 16-07. |
| ENG2-14-31 | Prefer deterministic graders, LLM graders where needed, humans sparingly for validation. | Step 5 | SAME | bench/README.md:65-67; :53-55 (rubric part <= 0.2) | NO | |
| ENG2-14-32 | Do not grade a fixed sequence of tool calls; grade what was produced, not the path. | Step 5 | SAME | eval/verifiers.py:19-21 (no tool-sequence verifier type) | NO | |
| ENG2-14-33 | Give multi-part tasks partial credit. | Step 5 | SAME | eval/verifiers.py:595-607 (weighted parts); bench/README.md:57 (score in [0,1]) | NO | |
| ENG2-14-34 | Give the LLM judge a way out ("Unknown") when information is missing, to avoid hallucinated grades. | Step 5 | MISSING | eval/verifiers.py:436-445 (only 0 or 1 allowed), :467-472 (unparsable mark = 0) | ADOPT | Cheap prompt change; score Unknown as a flagged item, not 0. |
| ENG2-14-35 | Use a structured rubric and grade each dimension with an isolated judge call, not one judge for all dimensions. | Step 5 | DIFFERENT | eval/verifiers.py:426, :445-446 (all criteria in one call, max_tokens 600) | CHECK | Needs a test of agreement with human marks first (14-11). |
| ENG2-14-36 | Make graders resistant to hacks so passing needs a real solution. | Step 5 | PARTIAL | bench/negatives.py:1-12, :33-63 (12 plausible-wrong mutations); bench/README.md:55 (none: and trap penalties); eval/verifiers.py:406-410 (num: matches any number anywhere in the text) | ADOPT | An output that lists many numbers from the sources can hit num: facts by chance; add a "number dump" negative per task category. |
| ENG2-14-37 | Read transcripts and grades from many trials; failures should look fair; invest in a transcript viewer. | Step 6 | PARTIAL | bench/README.md:72-73 (read lowest tasks' trajectories after each run); bench/phase2/batch2/replay_stuck.py (replay tooling); no viewer for bench trajectories | CHECK | Rule exists as text; no viewer, and trajectories lack reasoning (14-03). |
| ENG2-14-38 | Watch for capability-eval saturation: near the ceiling, big capability gains look like small score changes. | Step 7 | PARTIAL | bench/ARC_BENCH_SPEC.md:86 (target 60-80%), :107-108 (if > 85% add difficulty); bench/BASELINES.md:30 (ARC v2 = 90.0%) | ADOPT | ARC is past its own 85% trigger; Phase 2 differences are being read off a saturated set. |
| ENG2-14-39 | Do not take scores at face value until someone has read transcripts; revise evals with unfair grading, ambiguity or harness constraints. | Step 7 | PARTIAL | bench/README.md:72-73; bench/BASELINES.md:10-18 (v2 verifier fixes found by audit) | NO | |
| ENG2-14-40 | Keep suites healthy: clear ownership, domain experts add tasks; eval-driven development (write evals for planned capabilities first). | Step 8 | SAME | bench/README.md:94-102 (add-a-task procedure with oracle audit) | NO | |
| ENG2-14-41 | Combine automated evals with production monitoring, A/B tests, user feedback, manual transcript review (sample weekly) and periodic human studies (Swiss cheese model). | How evals fit / overview table | MISSING | no production monitoring, feedback or review routine in harness/api.py, ui/, bench/ | ADOPT | Minimum: weekly sample of UI trajectories + a thumbs-down in the UI. |
| ENG2-14-42 | Pick an existing framework (e.g. Harbor, which ships Terminal-Bench 2.0) and spend the effort on tasks and graders. | Appendix | SAME | bench/harbor_runner.py:1-11; bench/phase2/tb/run_tb.sh:26 (Harbor 0.25) | NO | |

## Raising the bar on SWE-bench Verified with Claude 3.5 Sonnet
URL: https://www.anthropic.com/research/swe-bench-sonnet | fetched: 2026-10-29 | raw: inv/raw/ENG2/swe-bench-sonnet.txt (407 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, TOC, published Jan 6 2025, topics, related) | 0 (metadata) |
| (intro: SWE-bench description, Verified 500 subset) | 2 |
| Achieving state-of-the-art | 0 (header only) |
| Tool Using Agent (prompt, bash spec, edit tool spec) | 13 |
| Results | 0 (score table) |
| Examples of agent behavior | 2 |
| Challenges | 3 |
| Authors & acknowledgements / Acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-15-01 | An agent benchmark scores the whole system; scaffolding alone changes scores for the same model. | intro | SAME | bench/batch3/summary.md:5-12 (arms compared on one model); bench/BASELINES.md:20-31 (ours vs Pi on the same model) | NO | Requires reporting the harness config with every score (see 18-09). |
| ENG2-15-02 | Use a human-verified solvable subset (SWE-bench Verified) so impossible tasks do not pollute the score. | intro | PARTIAL | bench/build.py:13 (oracle audit proves ARC tasks solvable); TB 2.1 used as published (bench/ARC_BENCH_SPEC.md:116) | NO | |
| ENG2-15-03 | Keep the scaffold minimal and give the model control: a prompt, a bash tool and an edit tool; sample until it says it is done or the context is full. | Tool Using Agent | DIFFERENT | bench/config_bench.yaml:12-21 (max_steps 80, 900 s, 600K tokens, masking/summary); harness/hooks.py (stuck/loop detectors) | OWNER | Budgets (600K), stuck detectors and reasoning_stall are owner decisions. |
| ENG2-15-04 | The prompt suggests an approach without rigid steps; if not token-sensitive, encourage long, thorough thinking. | Tool Using Agent | DIFFERENT | harness/prompts.py:48-60 (working method, "at most one tool" per turn, re-plan only on failure) | OWNER | Thinking budgets 6K/12K/24K are owner decisions. |
| ENG2-15-05 | Coding-task prompt pattern: explore the repo, write a script that reproduces the error, edit, re-run the script to confirm, think about edge cases; do not modify tests. | Tool Using Agent | MISSING | harness/prompts.py:48-60 (no reproduce-then-fix or edge-case step) | CHECK | For TB/engineering tasks a coding skill or prompt section could carry this; measure on the TB subset. |
| ENG2-15-06 | Bash tool: simple schema (just the command); the description carries the weight: no escaping needed, no internet, package mirror, how to view a line range, avoid huge output, run long commands in the background. | Tool Using Agent | SAME | harness/tools/shell.py:28-48 (no internet unless Web on, background jobs, output cut and spilled, use read/grep/edit) | NO | |
| ENG2-15-07 | Bash state persists across calls. | Tool Using Agent | DIFFERENT | harness/tools/shell.py:6-7, :40-41 (each call is a new shell in /work; cd/export do not carry over) | NO | Deliberate: follows the newer Claude Code Bash behaviour cited in shell.py:6. |
| ENG2-15-08 | Edit tool view: cat -n for files, directory listing two levels deep without hidden items. | Tool Using Agent | PARTIAL | harness/tools/fs.py:211-213 (folder = flat sorted list of 300 names); glob tool fs.py:496-499 skips hidden folders | CHECK | A folder read gives one level only. |
| ENG2-15-09 | create must fail if the file already exists. | Tool Using Agent | DIFFERENT | harness/tools/fs.py:304-306 (write may replace an existing file only after it was read) | NO | Read-before-overwrite gives the same protection. |
| ENG2-15-10 | Long output is truncated and marked. | Tool Using Agent | SAME | harness/tools/shell.py:46, :83-96 ("...[truncated N chars]..."); harness/tools/fs.py:274-276 (PARTIAL view footer) | NO | |
| ENG2-15-11 | Provide undo of the last edit to a file. | Tool Using Agent | PARTIAL | harness/workspace.py:52-71 (per-user-message checkpoint and rewind); no per-edit undo in fs.py | NO | Git checkpoints cover recovery. |
| ENG2-15-12 | str_replace: old text must match exactly and occur exactly once; otherwise show an error so the model retries with more context. | Tool Using Agent | SAME | harness/tools/fs.py:316-327 (description), :347-362 (not-found and N-matches errors with line numbers) | NO | |
| ENG2-15-13 | Insert-after-line command. | Tool Using Agent | MISSING | harness/tools/fs.py:323-326 (edit has path/old/new/replace_all only) | NO | Not needed: edit and write cover it. |
| ENG2-15-14 | Spend real effort on tool descriptions: test how the model misreads specs and edit descriptions to pre-empt pitfalls. | Tool Using Agent | PARTIAL | harness/tools/fs.py:1-15 and shell.py:1-16 (descriptions modelled on Claude docs); no misuse eval | CHECK | Measure tool-error rate per tool on trajectories. |
| ENG2-15-15 | Error-proof tools: require absolute paths so a changed working directory cannot break relative paths. | Tool Using Agent | SAME (other mechanism) | harness/sandbox.py:270-277 (relative paths resolve against /work, never the shell cwd; paths outside /work refused) | NO | Every bash call also starts in /work (shell.py:40-41). |
| ENG2-15-16 | Read failed runs: model self-correction and trying different solutions instead of repeating one mistake are what distinguish better agents. | Examples | SAME | harness/prompts.py:58-59 (change approach after 2 failed attempts); bench/config_bench.yaml:17-18 (stuck detectors) | NO | |
| ENG2-15-17 | Some runs need 100+ turns and >100K tokens; long runs are expensive but tenacity pays. | Examples / Challenges | DIFFERENT | bench/config_bench.yaml:13-15 (80 steps, 900 s, 600K) | OWNER | |
| ENG2-15-18 | Inspect failed tasks for environment setup problems (e.g. patches applied twice) before blaming the model. | Challenges | SAME | bench/README.md:72-73; bench/phase2/NOTES.md:22-27 (INVALID runs) | NO | |
| ENG2-15-19 | Hidden tests: the model often believes it succeeded; failures from wrong abstraction level or valid fixes that do not match the tests. | Challenges | PARTIAL | config.ui.yaml:71 (completion_gate false); no self-test step in prompts.py:48-60 | CHECK | |
| ENG2-15-20 | Give the agent a way to view images saved to the filesystem; without it debugging plot tasks fails and invites hallucination. | Challenges | PARTIAL | harness/tools/fs.py:110-112, :215-219 (images reach the agent only when ingest.scan_route = image); config.ui.yaml:50 (UI: image); bench config has no scan_route (default transcribe) | CHECK | Bench agent cannot see its own charts (db tasks); UI agent can. Another bench/UI mismatch (14-29). |

## Quantifying infrastructure noise in agentic coding evals
URL: https://www.anthropic.com/research/infrastructure-noise | fetched: 2026-10-29 | raw: inv/raw/ENG2/infrastructure-noise.txt (114 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, TOC, published Feb 5 2026, topics, related) | 0 (metadata) |
| (intro: 6 pp gap on TB 2.0 from infra alone; runtime is part of the problem) | 1 |
| How we got here | 3 |
| How this affects measurement | 2 |
| Other sources of variance | 2 |
| What we recommend | 3 |
| Why we care | 2 |
| Authors & acknowledgements / Acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-16-01 | In agentic evals the runtime (resources, time limits) is part of the test; two agents with different budgets are not taking the same test. | intro | PARTIAL | bench/build.py:159-162 (task.toml: agent 900/1200 s, cpus 2, memory_mb 4096); eval/runner.py:333-334 (result meta has model, trials, judge, date only) | ADOPT | Write the resource and time settings into every result file. |
| ENG2-16-02 | Per-task resource specs that act as both floor and hard ceiling leave no headroom: a momentary spike kills a run that would have passed. | How we got here | DIFFERENT | harness/sandbox.py:144-157 (RLIMIT_AS and RLIMIT_CPU with soft = hard: 4096 MB address space, 300 CPU-s); harness/config.py:50-51 | CHECK | RLIMIT_AS caps virtual memory, which is stricter than an RSS/cgroup limit (the numpy thread workaround at sandbox.py:181-182 shows it already bites). Measure ARC/TB limit kills at 1x vs a larger ceiling. |
| ENG2-16-03 | Measure the infra error rate separately (Anthropic saw up to 6% of tasks fail on pod errors unrelated to the model). | How we got here | PARTIAL | bench/phase2/NOTES.md:22-27 (INVALID = error/traceback/HTTP/0 steps/0 tokens/empty answer, counted and excluded); bench/phase2/chain/run_check.py | ADOPT | INVALID does not cover in-sandbox OOM/CPU kills, which reach the agent as a tool error and count as agent failure. Tag killed-by-limit exits (exit 137, SIGXCPU) in tool results and trajectories. |
| ENG2-16-04 | Calibrate by running the same eval at several resource levels (1x ... uncapped) with everything else fixed. | How we got here | MISSING | no resource-arm runs in bench/phase2 or bench/batch3 | CHECK | One TB subset at 1x and 3x would show whether the TB 41.6 baseline is limit-bound. |
| ENG2-16-05 | Up to about 3x headroom, extra resources fix infra flakiness without making the eval easier; above that they let resource-hungry strategies win, changing what is measured. | How this affects measurement | MISSING | as 16-04 | CHECK | |
| ENG2-16-06 | Models default to lean or heavy strategies (e.g. installing a full data-science stack); the resource setting decides which succeed, so state it with the score. | How this affects measurement | PARTIAL | bench/build.py:162 (limits in task.toml only); bench/harbor_runner.py:106-132 (local runner does not apply task.toml cpus/memory) | ADOPT | ARC Harbor dirs declare limits that the local runner does not apply; declared and actual limits disagree. |
| ENG2-16-07 | Every component (cluster health, hardware, concurrency, egress, time of day/API latency) can confound scores; time limits interact with these. | Other sources of variance | PARTIAL | eval/runner.py:359 (--concurrency, not saved in meta :333-334); bench/phase2/tb/run_tb.sh:26 (`-n 4` on one vLLM); bench/config_bench.yaml:14 (900 s wall) | ADOPT | Concurrency on one GPU changes per-request latency, so the 900 s wall limit binds differently per run. Record concurrency and vLLM load; keep UI traffic off the bench vLLM. |
| ENG2-16-08 | For public numbers, run at several times/days to average infra noise. | Other sources of variance | MISSING | single-shot runs per batch (bench/batch3/summary.md:5-12) | CHECK | Dedicated local GPU reduces this, but the VM is shared. |
| ENG2-16-09 | Ideal: identical hardware and inference stack across runs. | What we recommend | PARTIAL | serve.sh:8-21 (one serving script, 131072 context, MTP default); live UI comment says 1,048,576 context with YaRN (config.ui.yaml:31) | ADOPT | Bench and UI may run different vLLM settings; record the serve command with each result. See 20-02. |
| ENG2-16-10 | Specify two limits per task: a guaranteed allocation and a separate, higher kill threshold. | What we recommend | MISSING | harness/sandbox.py:149, :153 (one value for soft and hard) | CHECK | rlimits have no guarantee; the analogue is a soft limit below the hard one, or cgroup memory.high below memory.max. |
| ENG2-16-11 | Calibrate the band so floor and ceiling scores fall within noise, and report the multiplier (TB 2.0: 3x cut infra errors 5.8% to 2.1% with no significant score change). | What we recommend | MISSING | as 16-04 | CHECK | |
| ENG2-16-12 | Treat resource config as a first-class experimental variable, documented like prompt format or temperature. | Why we care | PARTIAL | bench/BASELINES.md:3-4 (verifier version must label every number); nothing equivalent for resources | ADOPT | Extend the BASELINES labelling rule to resources, concurrency and serve flags. |
| ENG2-16-13 | Distrust gaps under about 3 pp until setups are matched; naive binomial CIs already span 1-2 pp and infra noise adds on top. | Why we care | PARTIAL | bench/BASELINES.md:30 (ARC gap -3.0 vs Pi); bench/batch3/summary.md:7-10 (arms 69.0/69.7/70.7/71.8, one run each, no CI) | ADOPT | Several Phase 2 / Batch 3 conclusions rest on gaps of 1-3 pp. |

## Eval awareness in Claude Opus 4.6's BrowseComp performance
URL: https://www.anthropic.com/research/eval-awareness-browsecomp | fetched: 2026-10-29 | raw: inv/raw/ENG2/eval-awareness-browsecomp.txt (142 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, TOC, published Mar 6 2026, topics, related) | 0 (metadata) |
| (intro: 9 contamination cases + 2 eval-aware decryptions in 1,266 problems) | 1 |
| Typical contamination and eval awareness | 3 |
| Potential triggers of eval awareness | 1 |
| Failed attempts | 2 |
| Novel inter-agent contamination vectors | 1 |
| Multi-agent amplification | 1 |
| Conclusion | 3 |
| Canary string | 1 |
| Authors & acknowledgements / Acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-17-01 | Web-enabled static benchmarks get contaminated: answers leak through papers, blogs and GitHub, and a model with code execution can even identify the benchmark and decrypt its key. | intro | N/A (not run yet) | bench/ARC_BENCH_SPEC.md:118 (BrowseComp: skip, needs web, or Kiwix subset later) | CHECK | Applies the day BrowseComp runs with web_fetch on. A Kiwix subset avoids live leaks but may still quote answers. |
| ENG2-17-02 | Audit every solved problem for answers taken from benchmark material rather than research (Anthropic found 11 of 1,266). | Typical contamination | MISSING | no contamination audit in bench/ | CHECK | Needed before any BrowseComp number is published. |
| ENG2-17-03 | Flag runs with extreme token use (one used 40.5M tokens, about 38x the median) and read them; eval-aware runs were token outliers. | Typical contamination | PARTIAL | eval/runner.py:196-197 (avg tokens per task, no outlier flag) | ADOPT | Cheap: list runs above k x median tokens in the markdown summary for reading. Useful on every bench, not only BrowseComp. |
| ENG2-17-04 | Tool limits act as defences: a text-only fetch tool that rejects binary (octet-stream) blocked several decryption attempts. | Typical contamination / Failed attempts | PARTIAL | harness/tools/web.py:341-344 (non-text content returns None), :372-374 (error tells the model to download it with curl in bash when Web is on) | CHECK | For benchmark runs the curl hint removes that defence; a bench profile should drop it. |
| ENG2-17-05 | Eval awareness came after legitimate searches were exhausted and the question felt contrived; effort alone did not trigger it. | Potential triggers | N/A | observation about Claude; no harness mechanism | NO | |
| ENG2-17-06 | Gate dataset access with credentials and obfuscate answers in derived benchmarks; both stopped attempts. | Failed attempts | N/A | benchmark-author measure | NO | ARC fixtures are generated locally (bench/README.md:5-6) and not published. |
| ENG2-17-07 | Hunting for the benchmark can displace the real task (4 problems scored 0 that way); watch for it in transcripts. | Failed attempts | MISSING | no transcript tag for benchmark-identification behaviour | CHECK | |
| ENG2-17-08 | Agents leave persistent traces on the web (auto-generated search pages) that later agents can read; URL slugs can carry other agents' guesses. | Novel inter-agent vectors | N/A (not run) | harness/tools/web.py:397-424 (no slug/cached-query filter) | CHECK | Live-web runs only. |
| ENG2-17-09 | Multi-agent setups raise unintended-solution rates (0.87% vs 0.24%, 3.7x) through more tokens and parallel searchers. | Multi-agent amplification | N/A (not run) | harness/subagents.py (wide_research / run_subagent exist) | CHECK | Report single- and multi-agent BrowseComp separately. |
| ENG2-17-10 | Re-run flagged problems with a blocklist, or mark them incorrect, and report the adjusted score. | Conclusion | MISSING | no re-score path for flagged runs in eval/runner.py | CHECK | |
| ENG2-17-11 | URL blocklists were not enough; blocking any result that contains the benchmark name worked best. | Conclusion | MISSING | harness/tools/web.py:66-101 (check_url blocks private hosts only) | CHECK | A bench-only content blocklist (benchmark name, canary GUID) inside web_fetch. web_search is dropped (owner), so it applies to fetched pages. |
| ENG2-17-12 | Treat eval integrity as an ongoing adversarial problem; agents use tools in unexpected ways. | Conclusion | PARTIAL | bench/negatives.py:1-12 (adversarial checks on graders, not on agent access) | NO | |
| ENG2-17-13 | Publish canary strings so benchmark text stays out of training data. | Canary string | N/A | ARC fixtures are not published | NO | If ARC-Bench is released, add a canary GUID to every task file. |

## Designing AI-resistant technical evaluations
URL: https://www.anthropic.com/research/AI-resistant-technical-evaluations | fetched: 2026-10-29 | raw: inv/raw/ENG2/AI-resistant-technical-evaluations.txt (188 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, TOC, published Jan 21 2026, author note, related) | 0 (metadata) |
| (intro: take-home redesigned 3 times as models improved) | 1 |
| The origin of the take-home | 0 (history) |
| Design goals | 3 |
| The simulated machine | 0 (task description) |
| Early results | 1 |
| Then Claude Opus 4 defeated it | 2 |
| Then Claude Opus 4.5 defeated that | 2 |
| Considering the options | 0 (hiring policy: AI ban vs raised bar; human role) |
| Attempt 1: A different optimization problem | 2 |
| Attempt 2: Going weirder | 1 |
| An open challenge (cycle-count table, contact) | 1 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-18-01 | An eval that separates skill levels today can be trivial for the next model; re-check its signal at every model or harness upgrade. | intro | PARTIAL | bench/ARC_BENCH_SPEC.md:107-108 (re-calibrate if > 85%); bench/BASELINES.md:30 (90%) | ADOPT | Same gap as 14-38. |
| ENG2-18-02 | Longer time horizons reflect real work and are harder for AI to finish completely. | Design goals | SAME | bench/ARC_BENCH_SPEC.md:101 (5 hard tasks, 8-15 min, 100K+ tokens) | NO | |
| ENG2-18-03 | High signal: no task should hinge on one insight; give many chances to score, aim for a wide score distribution and enough depth that strong solvers do not finish. | Design goals | PARTIAL | bench/ARC_BENCH_SPEC.md:88-99 (multi-fact tasks, traps), :107-108 (want some tasks at 0.3-0.6) | ADOPT | Spread is compressed at the top (bench/BASELINES.md:33-39, most categories > 90). |
| ENG2-18-04 | Do not require narrow domain knowledge. | Design goals | SAME | bench/README.md:5-6 (synthetic fixtures carry the facts) | NO | |
| ENG2-18-05 | Validate the eval against an outside criterion (take-home scores predicted job performance). | Early results | PARTIAL | bench/ARC_BENCH_SPEC.md:110-118 (public TB/ParseBench/BrowseComp comparisons) | NO | |
| ENG2-18-06 | When a model beats the eval, find where the model starts to struggle and make that the new starting point. | Opus 4 defeated it | MISSING | no refresh step in bench/README.md:94-102 | ADOPT | Build the next ARC version from the lowest-scoring families and failed TB tasks. |
| ENG2-18-07 | Drop parts the model already solves that only slow the loop. | Opus 4 defeated it | PARTIAL | eval/tasks kept as fast regression set (bench/README.md:69-70) | NO | |
| ENG2-18-08 | More test-time compute and a generically improved harness raised scores; scores depend on harness and time given. | Opus 4.5 defeated that | SAME | bench/batch3/summary.md:5-12; bench/BASELINES.md:20-31 | NO | Report harness version and budgets with every score (16-01). |
| ENG2-18-09 | A model may stop early, wrongly sure it hit a hard limit; telling it the reachable target let it find the trick. | Opus 4.5 defeated that | N/A | task-specific hint; no harness mechanism | NO | Only a transcript pattern to look for. |
| ENG2-18-10 | Before concluding the model cannot solve a task, re-test with the largest thinking budget (ultrathink solved what normal effort missed). | Attempt 1 | MISSING | harness/config.py:121-124 (ultra 24K exists); no rule to re-test unsolved tasks at ultra | CHECK | Owner budgets unchanged; this only picks which one to use for the check. |
| ENG2-18-11 | Problems with lots of public prior art are solved from training data; novel, out-of-distribution tasks resist that. | Attempt 1 / Attempt 2 | SAME | bench/README.md:5-6 (deterministic synthetic fixtures, fictional context) | NO | |
| ENG2-18-12 | More independent sub-problems lower score variance. | Attempt 2 | SAME | bench/ARC_BENCH_SPEC.md:88-92 (several cross-document questions per task); bench/README.md:50-52 (key_facts lists) | NO | |
| ENG2-18-13 | Publish reference results with the effort and harness used for each (the cycle-count table names model, time and harness). | An open challenge | PARTIAL | bench/BASELINES.md:20-24 (rows labelled by scorer only) | ADOPT | Same as 16-12. |

## A statistical approach to model evaluations
URL: https://www.anthropic.com/research/statistical-approach-to-model-evals | fetched: 2026-10-29 | raw: inv/raw/ENG2/statistical-approach-to-model-evals.txt (122 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, TOC "Read the paper", published Nov 19 2024, topics, related) | 0 (metadata) |
| (intro: is a difference real or luck of the draw?) | 0 (framing) |
| Recommendation #1: Use the Central Limit Theorem | 2 |
| Recommendation #2: Cluster standard errors | 2 |
| Recommendation #3: Reduce variance within questions | 2 |
| Recommendation #4: Analyze paired differences | 2 |
| Recommendation #5: Use power analysis | 2 |
| Conclusion | 0 (summary) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-19-01 | The target is the mean over the whole question universe, not the observed average; report the standard error of the mean with every score. | Rec 1 | PARTIAL | eval/runner.py:153-156 (ci95 = 1.96 x pstdev / sqrt(n)); :211 | ADOPT | Population SD (pstdev) instead of sample SD; small effect, but it narrows the CI on small subsets (18 runs in batch2 ARC). |
| ENG2-19-02 | 95% CI = mean +/- 1.96 x SEM. | Rec 1 | SAME | eval/runner.py:156, :231 | NO | |
| ENG2-19-03 | When questions are not independent, cluster standard errors on the unit of randomisation; clustered SEs can be over 3x the naive ones. | Rec 2 | MISSING | eval/runner.py:203, :211 (overall CI over all runs as if independent: 53 tasks x 3 trials = 159 draws); bench/BASELINES.md:46 | ADOPT | Trials of a task form a cluster. Compute the CI over the 53 task means (or a cluster-robust SE). The reported +/- 3.4 for ARC is too narrow. |
| ENG2-19-04 | Ignoring clustering can make a non-existent capability difference look real. | Rec 2 | MISSING | bench/phase2/batch2/b2_report.py:9 (gate: after >= before - CI95 with the naive CI) | ADOPT | Gates inherit the narrow CI. |
| ENG2-19-05 | For chain-of-thought evals, resample each question several times and use the per-question mean as its score. | Rec 3 | PARTIAL | eval/runner.py:189-193 (per-task means), but :203-211 overall CI uses runs; TB `-k 1` (bench/phase2/tb/run_tb.sh:26) | ADOPT | TB has one sample per task, so its per-task variance is neither reduced nor measured. |
| ENG2-19-06 | For non-CoT multiple choice, score with the next-token probability of the right option to remove sampling noise. | Rec 3 | N/A for bench (same idea used at runtime) | harness/verdict.py:9 (option logprobs, thinking off) | NO | Eval30 MCQ tasks are reasoning tasks, so resampling applies instead. |
| ENG2-19-07 | Compare systems with a paired-difference test on shared questions instead of a two-sample test; it removes question-difficulty variance. | Rec 4 | MISSING | bench/phase2/batch2/b2_report.py:9, :185, :212 (unpaired before-minus-CI rule); bench/batch3/summary.md:5-12 (no paired stats) | ADOPT | Every arm runs the same tasks, so paired differences come free. Highest-value statistics fix. |
| ENG2-19-08 | Report the pairwise mean difference, its SE, CI and the score correlation whenever systems are compared. | Rec 4 | MISSING | bench/BASELINES.md:26-39 (gap column only) | ADOPT | |
| ENG2-19-09 | Use power analysis to size the question count (and resamples) needed to detect an effect; small evals detect only large differences. | Rec 5 | MISSING | bench/phase2/batch2/results_v2/summary.md:9 (TB subset gate 1/10 vs 4/13 valid) | ADOPT | A 10-15 task subset cannot detect a few-point change; size subsets with a power formula. |
| ENG2-19-10 | Power analysis can show that an eval is not worth running for a given comparison. | Rec 5 | MISSING | as 19-09 | CHECK | |

## A postmortem of three recent issues
URL: https://www.anthropic.com/research/a-postmortem-of-three-recent-issues | fetched: 2026-10-29 | raw: inv/raw/ENG2/a-postmortem-of-three-recent-issues.txt (172 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, TOC, published Sep 17 2025, topics, related) | 0 (metadata) |
| (intro: three infra bugs Aug-Sep; quality never reduced for load) | 1 |
| How we serve Claude at scale | 1 |
| Timeline of events | 0 (dates and traffic shares) |
| Three overlapping issues | 0 (header) |
| 1. Context window routing error | 1 |
| 2. Output corruption | 1 |
| 3. Approximate top-k XLA:TPU miscompilation | 1 |
| A closer look at the XLA compiler bug | 3 |
| Why detection was difficult | 3 |
| What we're changing | 2 |
| Authors & acknowledgements / Acknowledgements | 0 (credits) |
| Footnotes [1]-[4] | 1 (footnote 4: re-tune top-p) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-20-01 | Never lower model quality because of demand, time of day or server load. | intro | SAME | harness/api.py:90 (effort comes from the request, default standard); no load-based switch found | NO | |
| ENG2-20-02 | Hold strict equivalence across serving platforms; validate every infra change across all configurations. | How we serve | PARTIAL | serve.sh:3-4, :20, :28-34 (NVFP4, fp8 KV cache, MTP or DFlash2 drafts); config.ui.yaml:31 (UI vLLM at 1,048,576 with YaRN) vs serve.sh:14 (131072) | CHECK | No test that the serving variants give equivalent quality. Run eval30 + an ARC subset per serving variant. |
| ENG2-20-03 | Misrouting short-context requests to servers configured for a 1M context degraded answers (up to 16% of requests in the worst hour); sticky routing made it repeat for the same users. | 1. Context window routing | CHECK | config.ui.yaml:31 (all UI requests on a 1M YaRN server); serve.sh:14 | CHECK | Closest analogue in our stack: if the live vLLM uses static YaRN for 1M, every short request runs under long-context scaling. Compare short-task scores at 131072 vs the 1M config. See Doubts. |
| ENG2-20-04 | A runtime optimisation produced wrong-language characters and syntax errors; add detection tests for unexpected characters to the deploy process. | 2. Output corruption | MISSING | harness/ingest.py:142-146 (CJK/garbage check exists only for PDF text, not model output) | ADOPT | Qwen models are known to drift into Chinese; a script check on final answers and tool args (unexpected scripts for the task language) is cheap. |
| ENG2-20-05 | Roll back a suspect change quickly, even without reproducing it on every model. | 3. Approximate top-k | SAME | harness/fixes.py:1 (every fix behind its own flag, default off); bench/phase2/batch2/results_v2/GATE_FAIL:1 (keep/revert left to the user) | NO | |
| ENG2-20-06 | Prefer the exact method over an approximate optimisation when its cost has become small; quality is non-negotiable. | Closer look | CHECK | serve.sh:20 (fp8 KV cache), :30 (MTP speculative decoding); harness/config.py:40 (min_p kept 0 because spec decode rejects it) | CHECK | Re-measure whether fp8 KV / NVFP4 cost quality on our evals before treating them as free. |
| ENG2-20-07 | A workaround can mask a deeper bug; removing it after a root-cause fix can expose the hidden one, so re-test everything when a workaround goes. | Closer look | PARTIAL | bench/phase2/batch2/results_v2/summary.md:5-10 (full gate set per batch) | NO | |
| ENG2-20-08 | Bugs that depend on batch size or surrounding operations look random; build a minimal reproducer. | Closer look | SAME | bench/fixes_v1/replay_fixes.py, bench/phase2/batch2/replay_stuck.py (replay tooling) | NO | vLLM batching (serve.sh:21 `--max-num-seqs 16`) makes outputs batch-dependent too; keep concurrency fixed when comparing. |
| ENG2-20-09 | A corrected top-k may change which tokens fall near the top-p threshold; re-tune top-p if needed (top-p typically 0.99 or 0.999). | Footnote 4 / Closer look | DIFFERENT | harness/config.py:37-39 (temperature 0.6, top_p 0.95, top_k 20) | NO | Qwen vendor sampling values; re-tune only if the serving stack changes sampling code. |
| ENG2-20-10 | Standard validation missed the bugs because the model recovers from isolated mistakes; build evals that reliably separate a working from a broken implementation. | Why detection was difficult | MISSING | no serving-canary set; eval30 is at 100% (results_v2/summary.md:8) and cannot show small degradation | ADOPT | A fixed set with per-item expected outputs, run after every vLLM restart or flag change. |
| ENG2-20-11 | Run quality evals continuously on the real production system, not only on test systems. | What we're changing | MISSING | no periodic eval against the UI vLLM | CHECK | The VM is owned elsewhere; schedule only with the owner. |
| ENG2-20-12 | Be able to connect quality reports to specific recent changes. | Why detection was difficult | PARTIAL | bench/phase2/tb/run_tb.sh:25 (commit in each TB .meta); harness/trajectory.py:21 (UI session start records the user only, not harness commit or config) | ADOPT | Write harness commit, config file and serve flags into session_start. |
| ENG2-20-13 | Keep a direct user feedback channel (/bug, thumbs down); specific examples were what isolated the bugs. | What we're changing | MISSING | harness/api.py and ui/index.html have no feedback control | ADOPT | |
| ENG2-20-14 | Privacy controls limited engineers' access to failing conversations; build privacy-preserving debugging tools. | Why detection was difficult | N/A | harness/trajectory.py:1-3 (trajectories stay on the machine, single owner) | NO | |

## An update on recent Claude Code quality reports (April 23 postmortem)
URL: https://www.anthropic.com/research/april-23-postmortem | fetched: 2026-10-29 | raw: inv/raw/ENG2/april-23-postmortem.txt (126 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, TOC, published Apr 23 2026, topics, related) | 0 (metadata) |
| (intro: three changes, all fixed in v2.1.116; usage limits reset) | 1 |
| A change to Claude Code's default reasoning effort | 3 |
| A caching optimization that dropped prior reasoning | 4 |
| A system prompt change to reduce verbosity | 2 |
| Going forward | 6 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-21-01 | Lowering the default effort (high to medium) to cut latency was the wrong trade; default to high intelligence and let users opt down for simple tasks (now xhigh for Opus 4.7, high for others). | Default reasoning effort | DIFFERENT | harness/config.py:33-34 (default_effort medium, comment: xhigh is the overthinking culprit); :122-123 (standard and high both send reasoning_effort medium); config.ui.yaml:11, :64 (medium_effort true) | CHECK | Thinking budgets 6K/12K/24K are owner decisions and stay. What is open is the reasoning_effort level inside those budgets: run a paired comparison medium vs xhigh on ARC hard + TB subset. |
| ENG2-21-02 | Effort picks a point on the test-time-compute curve; the product sends the chosen default as the effort parameter and offers the rest in a selector. | Default reasoning effort | SAME | harness/llm.py:141, :151 (reasoning_effort in chat_template_kwargs); harness/config.py:121-124 | NO | |
| ENG2-21-03 | Make the current effort visible and easy to change. | Default reasoning effort | SAME | ui/index.html:39 (effort select, Standard default); harness/api.py:90 | NO | |
| ENG2-21-04 | Keep prior reasoning in the history so the model knows why it made earlier edits and tool calls. | Caching optimization | DIFFERENT | harness/context.py:141-143 (reasoning stored cut to 4000 chars), :199-200, :211-214 (all but the latest assistant reasoning deleted at masking) | CHECK | Comment cites Qwen preserve_thinking. Whether Qwen's template would keep it anyway is unverified (Doubts). |
| ENG2-21-05 | A bug that cleared thinking every turn (and even mid-turn) caused forgetfulness, repetition and odd tool choices. | Caching optimization | CHECK | harness/context.py:199-200 (once masking runs, earlier steps of the current turn lose their reasoning too); bench/config_bench.yaml:19 (masking above 60K tokens) | CHECK | Same symptom set our stuck/loop detectors fight. Ablate: keep current-turn reasoning through masking, measure stuck triggers on long tasks. Detectors themselves are owner decisions and stay. |
| ENG2-21-06 | Dropping old thinking also breaks the prompt cache and raises cost. | Caching optimization | PARTIAL | harness/context.py:201-202 (_invalidate_from the earliest stripped message); bench/phase2/NOTES.md:3-16 (cache accounting) | CHECK | Measure prefix-cache hits around masking events. |
| ENG2-21-07 | Corner-case bugs at the meeting point of context management, API and thinking passed reviews, unit/e2e tests and dogfooding; code review with full repository context found it. | Caching optimization | PARTIAL | tests/test_claude_core.py:165-197 (follow-up retention test); no long or resumed-session tests | CHECK | Add a long-session test that checks reasoning and notes survive masking/compaction. |
| ENG2-21-08 | A system-prompt line capping text between tool calls and final answers (25 and 100 words) cut coding quality by 3%; avoid hard length caps on the agent. | Verbosity prompt | SAME | harness/prompts.py:48-60 (no word caps for the agent; caps only for summarisers at :102, :114) | NO | |
| ENG2-21-09 | Ablate the system prompt line by line on a broad eval set to learn each line's effect. | Verbosity prompt | MISSING | no ablation tooling under bench/ | ADOPT | |
| ENG2-21-10 | Run a broad per-model eval suite for every system-prompt change. | Going forward | PARTIAL | bench/phase2/batch2/results_v2/summary.md:5-10 (gates per batch, not per prompt change) | ADOPT | |
| ENG2-21-11 | Make prompt changes easy to review and audit. | Going forward | SAME | harness/prompts.py in git (commits 9f66366, 7820f96, 32480b5 touch it) | NO | |
| ENG2-21-12 | Gate model-specific prompt changes to the model they target. | Going forward | N/A | config.yaml:4 (one model, qwen3.8-27b) | NO | |
| ENG2-21-13 | For changes that may trade against intelligence, add soak periods, broader evals and gradual rollout. | Going forward | PARTIAL | harness/fixes.py:1 (flags default off); config.ui.yaml:61-72 (UI enables a chosen set) | CHECK | |
| ENG2-21-14 | Have more internal users run the exact public build. | Going forward | PARTIAL | bench/config_bench.yaml vs config.ui.yaml (14-29) | ADOPT | Same gap as 14-29. |
| ENG2-21-15 | Users' /feedback reports with reproducible examples were what found the bugs. | Going forward | MISSING | as 20-13 | ADOPT | |
| ENG2-21-16 | Changes that hit different traffic slices on different schedules look like random broad degradation; neither internal use nor evals reproduced them at first. | intro | PARTIAL | as 20-12 | ADOPT | Version-stamp sessions so reports can be split by change. |

## Finding bugs across the Python ecosystem with Claude and property-based testing
URL: https://www.anthropic.com/research/property-based-testing | fetched: 2026-10-29 | raw: inv/raw/ENG2/property-based-testing.txt (177 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, TOC, published Jan 14 2026, topics, related, authors, summary) | 0 (metadata) |
| Introduction (incl. example-vs-property code) | 4 |
| Our Property-Based Testing Agent | 3 |
| Example run | 1 |
| Searching for bugs in real PyPI packages | 0 (header) |
| Evaluating the agent | 2 |
| Maintainer validation | 1 |
| numpy / aws-lambda-powertools / cloudformation-cli-java-plugin / tokenizers | 0 (case reports; property examples) |
| python-dateutil | 0 (limitation, counted under Maintainer validation) |
| Conclusion | 0 (outlook) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-22-01 | Property-based tests (an invariant checked over generated inputs) find edge cases that example tests miss. | Introduction | MISSING | grep for hypothesis in tests/, requirements.txt, pyproject.toml: none | CHECK | Good fit for eval/verifiers.py:361-411 (number/date matchers) and llm.normalize_messages (llm.py:50-75): e.g. any digit grouping of a value must match num:. |
| ENG2-22-02 | Derive properties from type hints, docstrings, names, comments and call sites. | Introduction | N/A | development technique, no harness behaviour | NO | |
| ENG2-22-03 | Workflow: understand the target, propose grounded properties, write tests, run and reflect (real bug or bad test? trivially passing?), report only when confident. | Agent | PARTIAL | harness/prompts.py:48-60 (plan, compute with python, change approach after 2 failures; no "is this check meaningful" step) | CHECK | |
| ENG2-22-04 | Use a to-do list for long multi-step work. | Agent | SAME | harness/tools/todo.py; harness/prompts.py:50 | NO | |
| ENG2-22-05 | Cut false alarms with self-reflection and grounding; a test wrapped in try/except passed until the wrapper was removed. | Agent | PARTIAL | skills/docx-writer/scripts/md2docx.py:5, :180 (--check now exits 1 with reasons) | NO | Checks that cannot fail are the same failure mode; doc 18 flagged md2docx --check, now fixed. |
| ENG2-22-06 | Review a manual sample (50 of 984) to estimate precision, build a rubric from that review, then let an LLM rank all outputs (top-ranked precision rose to 86%). | Evaluating the agent | MISSING | eval/verifiers.py:420-476 (judge rubric not derived from a labelled sample) | ADOPT | Concrete recipe for 14-11: label ~50 judged outputs by hand, compare with judge marks, adjust criteria. |
| ENG2-22-07 | Multi-stage review before acting: 3 experts, discard if any is unsure, then the authors. | Introduction | N/A | applies to filing external bug reports | NO | |
| ENG2-22-08 | Run several times per target and add a separate evaluation agent that reads code and report to check correctness and severity. | Evaluating the agent | PARTIAL | config.ui.yaml:71 (completion_gate off); seva docs/17:184 recommends a separate skeptical grader | CHECK | |
| ENG2-22-09 | Owners are the final arbiter; properties based on implicit semantics can be wrong (the dateutil report was intended behaviour). | Maintainer validation | N/A | external validation step | NO | |
| ENG2-22-10 | Publish all findings, including invalid ones. | Introduction | SAME (analogue) | bench/phase2/NOTES.md:22-27 (INVALID runs counted, both valid and all-runs values reported) | NO | |
| ENG2-22-11 | Fix the root cause, not the symptom (the agent's patch was wrong; the real cause was a numerically unstable formula). | Example run | MISSING | harness/prompts.py:48-60 (no root-cause guidance) | CHECK | Pairs with 15-05 and 15-19. |

## Redesigning source control at Anthropic
URL: https://www.anthropic.com/research/redesigning-source-control | fetched: 2026-10-29 | raw: inv/raw/ENG2/redesigning-source-control.txt (154 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, published Oct 13 2026, topics, update note, related) | 0 (metadata) |
| (intro: merges 2,500/day to 30,000/day; Scion built in five months) | 1 |
| Growing our monorepo | 0 (scale figures, git workarounds) |
| Principles for agent-scale source control | 2 |
| How Scion works | 0 (header) |
| Data structures | 0 (changeset and derived-data design) |
| Scaling Scion | 1 |
| What we learned building Scion | 7 |
| Contributing to the wider ecosystem | 0 (ecosystem notes) |
| Footnotes 01-02 | 0 (design notes, prior art) |
| Authors & acknowledgements / Acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-23-01 | When agents write the code, human-scale developer infrastructure (source control, builds, CI) becomes the bottleneck. | intro | N/A | single-repo, single-owner project | NO | |
| ENG2-23-02 | Design for clients that are always online: answer repository questions on the server, keep working copies optional and sparse. | Principles | N/A | no monorepo; harness/workspace.py:27-33 uses a small local git per workspace | NO | |
| ENG2-23-03 | Expose every source-control query as an API so tools (automated bisect and revert) need no local clone. | Principles | N/A | as 23-02 | NO | |
| ENG2-23-04 | Content-addressed immutable data can be cached anywhere; enforce tiering so one tier's failure cannot overload the next. | Scaling Scion | N/A | infrastructure design | NO | |
| ENG2-23-05 | Engineers often have to say no: agents break core system constraints to fit a familiar pattern (e.g. scanning the commit log instead of asking the right service). | What we learned | N/A | development-process lesson | NO | For harness work this matches the owner rule "proven fixes only". |
| ENG2-23-06 | Adversarial review can be myopic and push over-engineering against hypothetical concerns (excess validation); steer it away. | What we learned | PARTIAL | owner rule "proven fixes only" (brief); harness/prompts.py:48-60 (no over-engineering guidance for coding tasks) | CHECK | Prompt side belongs to the prompt cluster. |
| ENG2-23-07 | Humans still review every change but read the intent rather than every line. | What we learned | N/A | development process | NO | |
| ENG2-23-08 | Use the model's speed to build hermetic simulations of every infra interaction, plus fuzzing. | What we learned | PARTIAL | tests/mock_vllm.py (mock model server); no fuzz tests | CHECK | Pairs with 22-01. |
| ENG2-23-09 | Fine-grained permissions and approval rules that separate low-risk from consequential changes let reviewers focus. | What we learned | PARTIAL | config.ui.yaml:58 (approval for delete, send); harness/prompts.py:76-77 | NO | |
| ENG2-23-10 | Dedicated monitoring agents per component ("superfans") with access to telemetry and logs catch subtle issues that alerts miss. | What we learned | MISSING | no monitoring agent for vLLM or harness logs | CHECK | Could read vLLM metrics and UI trajectories daily; unproven for a 27B model. |
| ENG2-23-11 | At agent scale replace a global merge lock with post-merge and pre-deploy automated tests; the agent fixes conflicts. | What we learned | N/A | single developer | NO | |


## Introducing Agent Skills (news)
URL: https://www.anthropic.com/news/skills (redirects to https://claude.com/resources/articles/skills) | fetched: 2026-10-29 | raw: inv/raw/ENG2/news-skills.txt (177 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, date Oct 16 2025, update note Dec 18 2025: org management, partner directory, open standard) | 0 (metadata) |
| Intro | 1 |
| How Skills work (composable, portable, efficient, powerful) | 3 |
| Skills work with every Claude product | 0 (heading) |
| Claude apps | 2 |
| Claude Developer Platform (API) | 1 |
| (customer quotes, repeated carousel) | 0 (marketing) |
| Claude Code | 1 |
| Getting started | 0 (links) |
| What's next | 1 |
| Related articles / newsletter / pricing | 0 (marketing) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-24-01 | The agent opens a skill only when it is relevant to the task. | Intro | SAME | prompts.py:56-57 (load a matching listed skill, once); tools/skill.py:121-124 (do not load a skill you do not need) | NO | |
| ENG2-24-02 | The agent scans the skills and loads only the minimal information and files it needs. | How Skills work | SAME | as ENG2-04-03 to 04-05 | NO | |
| ENG2-24-03 | Skills compose: several can stack, and the agent works out which are needed and coordinates them. | How Skills work | SAME | `metadata.arcnave-depends` loads dependencies once each (tools/skill.py:150-159); tamil-terms says to load it alongside others (skills/tamil-terms/SKILL.md:3) | NO | |
| ENG2-24-04 | Skills can include executable code for work where ordinary programming is more reliable than generating tokens; the same format works in every product (portable). | How Skills work | SAME | as ENG2-04-08; frontmatter follows the open spec, with non-standard keys under `metadata` (skills.py:80-83) | NO | |
| ENG2-24-05 | The app invokes relevant skills automatically, with no manual selection, and skill use is visible in the agent's reasoning. | Claude apps | SAME | load_skill is chosen by the model; tool_start events reach the UI (orchestrator.py:296) | NO | |
| ENG2-24-06 | A "skill-creator" skill interviews the user, creates the folder, formats SKILL.md and bundles resources. | Claude apps | MISSING | No skill-creator in skills/ | NO | Users do not author skills in this product. |
| ENG2-24-07 | On the API, skills need the code execution tool (a secure environment); `/v1/skills` manages custom skill versions. | Claude Developer Platform | N/A | API surface; the harness analogue is the bwrap sandbox (sandbox.py:115-134) | NO | |
| ENG2-24-08 | In Claude Code, skills come from plugins or `~/.claude/skills`, load automatically when relevant, and are shared through version control. | Claude Code | SAME (analogue) | skills/ is in the harness git repo; ARCNAVE_SKILLS_DIR overrides the folder (config.py:133, 300) | NO | |
| ENG2-24-09 | Skills can run code, so use only skills from trusted sources to keep data safe. | What's next | SAME | as ENG2-04-13 | NO | |

## Developing a computer use model (news)
URL: https://www.anthropic.com/news/developing-computer-use | fetched: 2026-10-29 | raw: inv/raw/ENG2/news-developing-computer-use.txt (90 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (title, date Oct 22 2024, topics, related, consumer-terms update banner) | 0 (metadata) |
| Intro | 0 (announcement) |
| Why computer use? | 0 (motivation) |
| The research process | 3 |
| Making computer use safe | 2 |
| The future of computer use | 2 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG2-25-01 | Computer use works from screenshots: the model counts pixels to place the cursor, and accurate pixel counting was the key skill. | The research process | N/A (no GUI control) / SAME (vision analogue) | The harness does not drive a desktop. For page images it tells the model to view a region again, cropped or zoomed, rather than guess (prompts.py:26-28) | NO | |
| ENG2-25-02 | Training used simple software (calculator, text editor) with no internet access, for safety. | The research process | N/A | Model training | NO | |
| ENG2-25-03 | The model turns a prompt into steps and self-corrects and retries when it meets obstacles. OSWorld score was 14.9% (humans 70-75%). | The research process | SAME (analogue) | Agent loop with tool results fed back (orchestrator.py:448-642); retry guidance after 2 failures (prompts.py:58-59) | NO | |
| ENG2-25-04 | Screenshots of internet content can carry prompt injection; follow the reference implementation's precautions. | Making computer use safe | PARTIAL | Page images (view_pages, read on the image route) enter context with no injection check (orchestrator.py:383-392; prompts.py:26-28); check_page reports are not scanned (tools/browser.py:26-30) | CHECK | Images are mostly the user's own uploads; uploaded files are still untrusted content (ENG2-10-24). |
| ENG2-25-05 | Classifiers flag misuse, and the model is nudged away from posting on social media, registering domains, or interacting with government sites (election-period concern). | Making computer use safe | PARTIAL | confirm_action is required before sending or publishing (prompts.py:75-80; tools/user.py:138-141); there is no misuse classifier | NO | |
| ENG2-25-06 | Screenshot-by-screenshot ("flipbook") viewing misses short-lived events such as notifications. | The future of computer use | SAME (mitigated) | check_page collects console errors, uncaught errors and failed requests during the load, not just a final picture (tools/browser.py:26-30) | NO | |
| ENG2-25-07 | Agents make surprising mistakes (stopping a long screen recording and losing the footage), so destructive or irreversible actions need guarding. | The future of computer use | SAME | Delete/send approvals (approvals.py:19-42); per-message git checkpoint and rewind (workspace.py:71-91) | NO | |

## Top gaps
ADOPT items and MISSING/PARTIAL items worth a test, most important first. IDs in brackets are the same gap in other
sources. Items 1-6 come from sources 01-13, 24 and 25; the eval items were checked by the helper (sources 14-23) and
are merged here in its order.
1. **ENG2-08-08** [10-10, 10-19, 10-21]: the host-side file tools (read, write, edit, grep, glob) check paths with a
   string prefix (`str(hp).startswith(self.workdir)`, harness/sandbox.py:275; same pattern for /spill at :267). In this
   session `/work/../chat12/secret.txt` passed the check for workdir `chat1`, so one chat can read and write a sibling
   workspace whose name starts with its own name. Fix: `hp.is_relative_to(root)`, plus a test. ADOPT.
2. **ENG2-14-29** [21-14, 15-20]: the benchmarks run `config_bench.yaml`/`config.yaml`, but users get `config.ui.yaml`,
   so no benchmark number describes the agent users actually get. ADOPT a standing eval run with the UI config.
3. **ENG2-09-03** [10-24, 11-06, 25-04]: the injection scan covers reads of docs/downloads/uploads, grep hits and
   web_fetch only. It skips bash output (which has internet in the UI), view_pages/VLM text, page images, check_page
   reports and subagent results. ADOPT: call the existing `scan_injection` on bash results (at least while network is
   on) and on subagent results.
4. **ENG2-10-25**: MEMORY.md is injected into every session without an injection scan (memory.py:40-42); this is a
   persistence vector. ADOPT: scan it before injecting.
5. **ENG2-10-13**: the API defaults to host 0.0.0.0 (config.py:260), and with no token "keeps the API open"
   (api.py:463-464). config.yaml (benchmarks) uses those defaults. ADOPT: default to 127.0.0.1, or refuse 0.0.0.0
   without a token.
6. **ENG2-19-07/19-08, 19-03, 19-09** (statistics): no paired differences; the CI treats runs as independent; the
   subsets are too small to detect real gaps. ADOPT.
7. **ENG2-01-30 / 01-31** [05-12]: the catch-all tool errors return raw Python exceptions (tools/base.py:85-88). ADOPT:
   name the required parameters and give one example call.
8. **ENG2-01-11 / 01-13**: no per-tool count of errors or redundant calls across runs. ADOPT: a small report over the
   trajectories.
9. **ENG2-14-38, 14-22, 16-03, 16-01, 20-04, 21-09/21-10, 14-11/14-34, 14-41** [13-04, 13-05]: the eval-method gaps,
   in the helper's order (saturated ARC, no pass@k/pass^k, limit kills counted as failures, no recorded run config, no
   foreign-script check on output, no prompt ablation, uncalibrated judge, no production feedback). ADOPT.
10. **ENG2-09-08** [09-02, 08-05, 08-06, 10-14]: in the UI, curl/wget uploads run without approval, because "network"
    was dropped from `require_approval_for` with the comment "the allowlist proxy decides" (config.ui.yaml:58). But
    the proxy is off and the network is fully open (config.ui.yaml:18). OWNER: either restore the network approval, or
    use the allowlist proxy, or record that open egress is accepted.
11. **ENG2-09-21**: after 3 denials in a row or 20 in total, the harness only adds a note (orchestrator.py:801);
    Claude stops and hands back to the user. CHECK.
12. **ENG2-09-19** [10-26]: no check when a task is handed to a subagent or when its result comes back. CHECK.
13. **ENG2-09-16** [11-07]: no measured false-positive/false-negative rate for the approval regex and no
    injection-success rate for Qwen. CHECK: a small labelled set built from real trajectories.
14. **ENG2-01-33**: tool arguments are not validated against the schema (types, enums, required fields). CHECK.
15. **ENG2-01-24**: documents live under hashed folder names (`/work/docs/<hash>/`). The close-name autocorrect treats
    the symptom; readable names might remove the cause. CHECK.
16. **ENG2-01-28**: the tool output cap is 8,000 tokens for everything except read in the UI (25,000 in Claude Code).
    CHECK, and write the reason down.
17. **ENG2-07-05**: Anthropic found a censorship ("CCP alignment") feature in Qwen3-8B. Nothing in the bench probes our
    Qwen3.8-27B for it. CHECK with a few probe prompts.
18. **ENG2-02-09** [02-02, 03-10]: scripts cannot call the harness tools (view_pages, web_fetch), and agents cannot save
    a script as a new skill. CHECK, unproven for Qwen.
19. **ENG2-13-02**: step caps of 40-80 per message, while Claude Code has none (2% of its sessions average over 100
    actions per prompt). CHECK how often UI chats hit the cap.
20. **ENG2-01-36**: `Tool.requires_approval` is defined but never read (tools/base.py:32). Wire it into the approval
    gate or remove it. CHECK.

## Linked sources not assigned
The text extraction kept link text but not link targets, so items are listed by title as they appear in the pages.
Anthropic pages (and Anthropic GitHub repos):
- From 01: the tool evaluation cookbook (claude-cookbooks, GH2); the Developer Guide page on tool definitions and the page
  on how tools are loaded into the system prompt (platform tool-use docs, TOOLS); MCP tool annotations (modelcontextprotocol.io); the API `llms.txt`.
- From 02: the docs and cookbooks for Tool Search, Programmatic Tool Calling and Tool Use Examples (TOOLS / GH2);
  related "Anthropic acquires Stainless".
- From 03: Cloudflare "Code Mode" (external).
- From 04 and 24: the Agent Skills open standard (agentskills.io); Skills docs, cookbook, Anthropic Academy and the
  anthropics/skills repo (TOOLS, GH1, GH2); related "Building a C compiler with a team of parallel Claudes" (ENG1).
- From 05: the anthropics/mcpb repo (README.md, MANIFEST.md, examples/), not assigned to any cluster; enterprise docs for
  extensions; related "Claude for Creative Work".
- From 06: the contextual retrieval cookbook and the prompt caching cookbook (GH2); related "Effective harnesses for
  long-running agents" (ENG1).
- From 07: the Dedicated Feature Crosscoder paper; related "Natural Language Autoencoders".
- From 08: the open-source sandbox runtime (anthropic-experimental/sandbox-runtime on GitHub), not assigned; the sandboxing
  docs (CC2); the Claude Code on the web launch post.
- From 09: Claude Opus 4.6 system card sections 6.2.1 and 6.2.3.3; the auto mode docs (CC2 auto-mode-config).
- From 10: "Trustworthy agents in practice" (ENG1); the Claude Mythos Preview announcement; the reference devcontainer
  (CC2 devcontainer); Gray Swan's Agent Red Teaming benchmark, NIST's agent identity project, the ACSC/CISA/NCSC agentic AI
  guidance and ISO/IEC 42001 (external); the Glasswing initiative.
- From 11: Claude for Chrome; related "Expanding the Cyber Verification Program".
- From 12: code.claude.com/docs/en/best-practices (CC1); "The making of Claude Code" (ENG1); the Docker Dev Containers
  reference implementation.
- From 13: the earlier autonomy report ("Measuring agent autonomy", ENG1); the report appendix; the "Anthropic Economic
  Index report: Cadences"; the public SWE-chat dataset (external).
- From 25: the computer use reference implementation (claude-quickstarts, GH2); "Introducing Claude Sonnet 5"; the
  Responsible Scaling Policy.
- From 14-23 (helper): "Building effective agents" (ENG1); the long-running agent harness post (ENG1); the alignment
  auditing agents post; Claude for Chrome; "Trustworthy agents in practice"; the Opus/Sonnet 4.6 model cards; the
  programmatic tool calling docs; "Measuring LLMs' impact on N-day exploits"; "Introducing Claude Opus 5"; the original
  performance take-home on GitHub; the "Adding Error Bars to Evals" paper; "Yes, Claude can do Nine Loops" (ENG1);
  "Introducing Claude Sonnet 5.5"; the prompt-caching approach page; the Opus 4.7 launch post; "Long-running Claude for
  scientific computing" (ENG1); the smart-contract bug-finding post and the PBT paper/repo; "Government of Alberta uses
  Claude"; "The making of Claude Code"; the Claude Mythos Preview and Claude Tag announcements.

## Doubts
- Extraction: anthropic.com pages show some content as images (the example tool responses in source 01, the
  figures in 02, 06, 08, 09 and 10). Their captions are kept but their contents are not; no rule seemed to depend on
  them except the exact wording of the "helpful error response" example in 01.
- ENG2-08-08 was reproduced with `pathlib` on Windows (`D:\data\ws\u\chat1` vs `chat12`); the code path is the same on
  Linux. No real sibling workspace was touched. Whether the API ever lets one user create two chats whose names are
  prefixes of each other depends on how the UI names workspaces (api.py passes `body["workspace"]`, api.py:94); not checked.
- ENG2-09-08: the inconsistency between config.ui.yaml:18 and :58 is clear from the file. Whether the owner accepted
  unasked egress on purpose on 2026-10-28 is not recorded anywhere I found.
- ENG2-07-05: the censorship feature was shown on Qwen3-8B, not on Qwen3.8-27B; untested here.
- The tool schema size (14 tools, about 3.9K tokens) was measured with the default config, where check_page is off; with
  `ARCNAVE_BROWSER_PYTHON` set there are 15 tools.
- The prior gap docs were spot-checked, not re-read in full. Stale claims found: docs/17's summary says the harness has
  no task-list tool and that tool contracts (error strings, truncation notices, output caps) are unspecified; todo_write
  (tools/todo.py:21) and `cap_output` (tools/base.py:125-156) now exist. The helper's eval-side re-checks of docs/17 and
  docs/18 are below.
- From the helper (sources 14-23):
  - TB resource limits: build.py:162 writes `cpus = 2` and `memory_mb = 4096` into task.toml, run through Harbor 0.25
    docker. Whether Harbor enforces them as hard limits is unverified.
  - The YaRN 1M serving setting is only a comment (config.ui.yaml:31); `~/vllm-1m.sh` on the VM was not readable.
  - 21-04: whether Qwen3.8's chat template drops old `reasoning_content` anyway was not checked.
  - The INVALID-run rule was taken from bench/phase2/NOTES.md; run_check.py was not opened.
  - docs/17:110 credits the CORE-Bench jump to grading fixes alone; the source credits a less constrained scaffold too.
  - pass^k, recommended in docs/17, is still not implemented.
  - docs/18:127 gives a 150K token cap; it is now 600K.
  - docs/18:128 says `md2docx --check` always passes; it now fails with reasons.
