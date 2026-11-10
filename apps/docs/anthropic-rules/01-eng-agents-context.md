# ENG1: Anthropic engineering on agents, context, long-running harnesses and multi-agent systems
Agent coverage: 19 sources assigned, 19 read in full, 0 lossy, 0 failed. Plus 2 linked on-topic pages read in full (sources 20, 21). making-of-claude-code is client-rendered: its text was rebuilt from the embedded React payload (see Doubts). Rules catalogued: 494.

Harness code compared: `D:\arcnave-harness` (read-only). Config files: `harness/config.py` (defaults), `config.yaml` (benchmarks), `config.ui.yaml` (live chat UI), `bench/config_bench.yaml`. Raw folder: `scratchpad\inv\raw\ENG1\` (HTML in `html\`, extracted text `<slug>.txt`).

Status keys: SAME / PARTIAL / MISSING / DIFFERENT / N/A. Verdicts: ADOPT / NO / OWNER / CHECK.

## 01 Building effective agents
URL: https://www.anthropic.com/research/building-effective-agents | fetched: 2026-10-29 | raw: inv/raw/ENG1/building-effective-agents.txt (138 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (page header, metadata, related articles) | 0 (navigation) |
| Note at top (tooling changed since Dec 2024) | 1 |
| What are agents? | 2 |
| When (and when not) to use agents | 3 |
| When and how to use frameworks | 3 |
| Building blocks, workflows, and agents (intro) | 0 (intro) |
| Building block: The augmented LLM | 2 |
| Workflow: Prompt chaining | 2 |
| Workflow: Routing | 2 |
| Workflow: Parallelization | 3 |
| Workflow: Orchestrator-workers | 1 |
| Workflow: Evaluator-optimizer | 2 |
| Agents | 6 |
| Combining and customizing these patterns | 1 |
| Summary | 5 |
| Appendix 1: Agents in practice | 1 |
| A. Customer support | 0 (domain example) |
| B. Coding agents | 1 |
| Appendix 2: Prompt engineering your tools | 9 |
| Authors & acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-01-01 | The post's tooling advice is dated (Dec 2024); current practice is the Managed Agents approach and docs. | Note | N/A | - | NO | Pointer only; MA cluster covers it. |
| ENG1-01-02 | Distinguish workflows (LLM + tools on predefined code paths) from agents (LLM directs its own process and tool use). | What are agents? | SAME | `harness/orchestrator.py:1-11` (model-directed loop); `harness/verdict.py:1-16` (fixed-path workflow for "is it X or Y") | NO | Both exist already. |
| ENG1-01-03 | Agentic systems are called "agentic systems" whether workflow or agent; choose by architecture, not by label. | What are agents? | SAME | as above | NO | - |
| ENG1-01-04 | Find the simplest solution; add complexity only when needed; maybe no agent at all. | When to use | PARTIAL | `config.ui.yaml:7` (tools offered every call, model decides; no forced plan call); but every chat message goes through the full agent loop (`harness/api.py:130-133`) | CHECK | A plain no-tool answer path exists only when the model chooses no tool. |
| ENG1-01-05 | Agentic systems trade latency and cost for task performance; weigh the trade-off. | When to use | SAME | effort profiles `harness/config.py:120-125`; `config.ui.yaml:44-48` | NO | - |
| ENG1-01-06 | For many applications, a single optimised LLM call with retrieval and in-context examples is enough. | When to use | PARTIAL | `harness/verdict.py:1-16` (single-purpose path for MCQ); no retrieval-only fast path for simple chat | CHECK | - |
| ENG1-01-07 | Frameworks add abstraction that hides prompts and responses and makes debugging harder. | Frameworks | SAME | own loop, no framework: `harness/llm.py` (direct OpenAI-compatible HTTP), `harness/orchestrator.py` | NO | - |
| ENG1-01-08 | Start with the LLM API directly; many patterns are a few lines of code. | Frameworks | SAME | `harness/llm.py:135-170` | NO | - |
| ENG1-01-09 | If you use a framework, understand its underlying code; wrong assumptions about it are a common error. | Frameworks | N/A | no framework used | NO | - |
| ENG1-01-10 | Basic block is the augmented LLM (retrieval, tools, memory); the model writes its own queries, picks tools and decides what to retain. | Augmented LLM | SAME | tools `harness/tools/__init__.py:10-13`; memory `harness/memory.py:1-9`; retrieval `harness/index.py` | NO | - |
| ENG1-01-11 | Tailor augmentations to the use case and give the LLM an easy, well-documented interface (MCP is one way). | Augmented LLM | PARTIAL | tool descriptions e.g. `harness/tools/todo.py:21-30`, `harness/subagents.py:129-153`; no MCP client | NO | MCP is out of scope offline; interface quality covered by ENG1-01-34..41. |
| ENG1-01-12 | Prompt chaining: fixed sequence of LLM calls, each on the previous output, with programmatic "gate" checks between steps. | Prompt chaining | SAME | `harness/verdict.py:1-16` (blind solve -> probs -> verdict -> explain) | NO | - |
| ENG1-01-13 | Use chaining when a task splits cleanly into fixed subtasks; trade latency for accuracy by making each call easier. | Prompt chaining | SAME | same | NO | - |
| ENG1-01-14 | Routing: classify the input and send it to a specialised prompt, tools or a cheaper/stronger model; avoids one prompt hurting other inputs. | Routing | PARTIAL | effort chosen by the client (`harness/api.py:90`); pushback route by regex (`harness/hooks.py:61`, `harness/hooks.py:212-218`) | CHECK | No automatic classifier choosing effort/model per message. |
| ENG1-01-15 | Use routing only when categories are distinct and classification is accurate (LLM or classic classifier). | Routing | PARTIAL | regex classifier `harness/hooks.py:61` | NO | - |
| ENG1-01-16 | Parallelization by sectioning (independent subtasks in parallel) or voting (same task several times). | Parallelization | SAME | sectioning `harness/subagents.py:112-125` (wide_research); voting `harness/verdict.py:91-108` (N samples, majority) | NO | - |
| ENG1-01-17 | Guardrails work better as a separate model call/screen than mixed into the call that writes the answer. | Parallelization | SAME | `harness/gates.py:1-8` (PII and injection scans outside the agent model) | NO | - |
| ENG1-01-18 | For multi-aspect tasks, one LLM call per consideration gives focused attention; voting can use different thresholds to balance false positives/negatives. | Parallelization | PARTIAL | voting only in verdict (`harness/verdict.py:91`); no multi-aspect evaluation calls | NO | - |
| ENG1-01-19 | Orchestrator-workers: a central LLM breaks the task down dynamically, delegates to workers, synthesises results; for tasks whose subtasks cannot be predicted. | Orchestrator-workers | SAME | `harness/subagents.py:94-109` (run_subagent), `:112-125` (wide_research) | NO | - |
| ENG1-01-20 | Evaluator-optimizer: one call generates, another evaluates and gives feedback, in a loop. | Evaluator-optimizer | PARTIAL | read-only `checker` kind `harness/subagents.py:27-30`; self-check gate `harness/fixes.py:190-225` (off in UI, `config.ui.yaml:73`) | CHECK | No automatic generate-evaluate loop; the agent must choose to call checker. |
| ENG1-01-21 | Use evaluator-optimizer when criteria are clear and when human-style feedback measurably improves the output and an LLM can give that feedback. | Evaluator-optimizer | N/A | design guidance | NO | - |
| ENG1-01-22 | An agent starts from a user command or discussion, then plans and works independently, returning to the human for information or judgement. | Agents | SAME | `harness/tools/user.py:72-78` (ask_user) | NO | - |
| ENG1-01-23 | The agent must get ground truth from the environment at every step (tool results, code execution) to judge progress. | Agents | SAME | every call gets a result `harness/orchestrator.py:535-620` | NO | - |
| ENG1-01-24 | The agent can pause for human feedback at checkpoints or blockers. | Agents | SAME | `harness/tools/user.py:72`, `:138` (confirm_action); approval gate `harness/orchestrator.py:580-592` | NO | - |
| ENG1-01-25 | Include stopping conditions such as a maximum number of iterations. | Agents | SAME | `harness/hooks.py:107-111` (step cap), `harness/hooks.py:173-176` (stop) ; `config.ui.yaml:26` | NO | Owner keeps these. |
| ENG1-01-26 | Agents are "LLMs using tools based on environmental feedback in a loop", so design toolsets and their docs carefully. | Agents | SAME | `harness/orchestrator.py:448-644` | NO | - |
| ENG1-01-27 | Autonomy means higher cost and compounding errors: test extensively in sandboxed environments with guardrails. | Agents | SAME | `harness/config.py:45-52` (bwrap, fail_closed); tests `tests/test_harness.py`, `tests/test_claude_*.py` | NO | - |
| ENG1-01-28 | Combine and shape the patterns; measure performance and iterate; add complexity only when it demonstrably improves outcomes. | Combining | SAME | flags default off until A/B proven: `harness/config.py:195-215`; `prompts.py:131-133` (A/B note) | NO | Matches owner rule "proven fixes only". |
| ENG1-01-29 | Start with simple prompts, optimise with comprehensive evaluation, add multi-step agents only when simpler fails. | Summary | SAME | bench configs `bench/config_bench.yaml` | NO | - |
| ENG1-01-30 | Principle: keep the agent design simple. | Summary | SAME | single loop `harness/orchestrator.py:448` | NO | - |
| ENG1-01-31 | Principle: be transparent by showing the agent's planning steps. | Summary | SAME | todo events `harness/tools/todo.py:41-42`; plan event `harness/orchestrator.py:443-445`; tool steps streamed `harness/api.py:134-144` | NO | - |
| ENG1-01-32 | Principle: craft the agent-computer interface (ACI) with thorough tool documentation and testing. | Summary | PARTIAL | descriptions in `harness/tools/*.py`; unit tests `tests/test_claude_tools.py` test code, not model use | CHECK | See ENG1-01-38. |
| ENG1-01-33 | Agents add most value for tasks needing conversation plus action, clear success criteria, feedback loops and human oversight. | Appendix 1 | N/A | use-case guidance | NO | - |
| ENG1-01-34 | Coding agents work well because tests verify solutions and give feedback; still, human review remains crucial for wider requirements. | B. Coding agents | PARTIAL | `harness/fixes.py:59-60` (GATE_NO_RUN: run a check after a write; off in UI); `prompts.py:87` (say what is not done) | NO | - |
| ENG1-01-35 | Give tool definitions as much prompt-engineering attention as the main prompt. | Appendix 2 | SAME | `prompts.py:5-6` ("tool procedure lives in the tool descriptions") | NO | - |
| ENG1-01-36 | Give the model enough tokens to think before it writes itself into a corner. | Appendix 2 | SAME | thinking budget per effort `harness/config.py:120-125`, `harness/llm.py:143-170` | NO | Owner budgets. |
| ENG1-01-37 | Keep formats close to text seen on the internet; avoid overhead like line counts in diff headers or string-escaping code. | Appendix 2 | SAME | `edit` takes exact old/new text, not a diff (`harness/tools/fs.py:316`); hint to write scripts to a file instead of inline `-c` (`harness/hooks.py:66`) | NO | - |
| ENG1-01-38 | Put yourself in the model's shoes; a good tool definition has example usage, edge cases, input format requirements and clear boundaries from other tools. | Appendix 2 | PARTIAL | boundaries present: `harness/subagents.py:129-138` ("do not use it for simple or sequential steps"), `harness/tools/user.py:72-78`; example in `harness/tools/todo.py:25` | CHECK | Not every tool has an example and edge cases; audit needed (ENG2 cluster "writing tools" overlaps). |
| ENG1-01-39 | Make parameter names and descriptions obvious, like a docstring for a junior developer, especially for similar tools. | Appendix 2 | SAME | e.g. `harness/subagents.py:139-143` | NO | - |
| ENG1-01-40 | Test how the model uses the tools on many example inputs and iterate on its mistakes. | Appendix 2 | PARTIAL | trajectories logged `harness/trajectory.py`; benchmark runs; no tool-use eval suite | CHECK | - |
| ENG1-01-41 | Poka-yoke tools: change arguments so mistakes are harder. | Appendix 2 | SAME | close-name autocorrect `harness/tools/base.py:91-107`; `ask_user` rejects an "Other" option `harness/tools/user.py:25-41` | NO | - |
| ENG1-01-42 | Example: relative paths broke after the agent changed directory; requiring absolute paths fixed it. | Appendix 2 | SAME (different mechanism) | relative paths always resolve against /work, never a moving cwd: `harness/tools/fs.py:1`, `harness/tools/fs.py:440` | NO | Same failure mode cannot occur in the file tools; bash `cd` still persists only within one command. |
| ENG1-01-43 | Anthropic spent more time optimising tools than the overall prompt for SWE-bench. | Appendix 2 | N/A | process note | NO | - |
| ENG1-01-44 | Frameworks help start; reduce abstraction layers when moving to production. | Summary | SAME | no framework | NO | - |

## 02 Effective context engineering for AI agents
URL: https://www.anthropic.com/research/effective-context-engineering-for-ai-agents | fetched: 2026-10-29 | raw: inv/raw/ENG1/effective-context-engineering-for-ai-agents.txt (81 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (header, metadata) / intro | 2 |
| Context engineering vs. prompt engineering | 2 |
| Why context engineering is important to building capable agents | 3 |
| The anatomy of effective context | 10 |
| Context retrieval and agentic search | 8 |
| Context engineering for long-horizon tasks | 1 |
| Compaction | 5 |
| Structured note-taking | 4 |
| Sub-agent architectures | 4 |
| Conclusion | 1 |
| Authors & acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-02-01 | Context is the whole token set at sampling time; optimise the usefulness of those tokens against model limits. | intro | SAME | `harness/context.py:1-13` | NO | - |
| ENG1-02-02 | Think "in context": consider the whole state the model sees and what behaviour it may cause. | intro | SAME | `harness/context.py:100-104` (one assembly point) | NO | - |
| ENG1-02-03 | Context engineering curates everything that lands in context (system prompt, tools, MCP, external data, history), not just the prompt. | vs prompt eng. | SAME | `harness/context.py:91-104`; tool schemas filtered per run `harness/orchestrator.py:495-499` | NO | - |
| ENG1-02-04 | Curation is iterative: repeated each time you decide what to pass to the model. | vs prompt eng. | SAME | `ctx.enforce` before every call `harness/orchestrator.py:483` | NO | - |
| ENG1-02-05 | Context rot: recall falls as tokens grow, in all models; treat context as a finite resource with diminishing returns (an "attention budget"). | Why | PARTIAL | older path masks at 60K, summarises at 85K, hard cap 100K (`harness/config.py:83-86`); the live UI uses `auto_compact: true` (`config.ui.yaml:34`), which compacts only near the 1M YaRN window (`harness/context.py:379-405`) | CHECK | In the UI nothing trims tool output until ~1M tokens, while `harness/config.py:86` itself says Qwen3.8-27B degrades beyond ~100K. Measure recall at 100K-500K before keeping this. |
| ENG1-02-06 | Attention scarcity comes from n-squared pairwise attention and training on shorter sequences. | Why | N/A | background | NO | - |
| ENG1-02-07 | Position-interpolation extensions degrade position understanding: a gradient, not a cliff; retrieval precision and long-range reasoning drop. | Why | PARTIAL | YaRN 1M window (`config.ui.yaml:32-33` comment) | CHECK | Directly relevant: the 1M window is YaRN-extended. Same check as ENG1-02-05. |
| ENG1-02-08 | Aim for the smallest set of high-signal tokens that maximises the desired outcome. | Anatomy | PARTIAL | output caps `harness/tools/base.py:125-156`; image stubs `harness/context.py:171-186` | CHECK | See ENG1-02-05. |
| ENG1-02-09 | System prompt: very clear, simple direct language at the "right altitude" (neither brittle if-else logic nor vague guidance that assumes shared context). | Anatomy | SAME | `harness/prompts.py:32-96` | NO | - |
| ENG1-02-10 | Organise the prompt in distinct sections with XML tags or Markdown headers (exact format matters less as models improve). | Anatomy | SAME | `harness/prompts.py:32-95` (`<identity>`, `<environment>`, `<working_method>` ...) | NO | - |
| ENG1-02-11 | Strive for the minimal information that fully outlines expected behaviour; minimal is not the same as short. | Anatomy | SAME | `harness/prompts.py:32-96` | NO | - |
| ENG1-02-12 | Start with a minimal prompt on the best model, then add instructions and examples for failure modes found in testing. | Anatomy | PARTIAL | A/B-driven notes, e.g. `harness/prompts.py:131-133` | NO | Followed for notes; no failure-mode log for SYSTEM itself. |
| ENG1-02-13 | Tools are the contract with the environment: return token-efficient information and encourage efficient behaviour. | Anatomy | SAME | cap + spill + steering `harness/tools/base.py:125-156`, `harness/fixes.py:38-40` | NO | - |
| ENG1-02-14 | Tools: self-contained, robust to error, clear in purpose, minimal overlap; parameters descriptive and unambiguous. | Anatomy | SAME | errors returned as text, never raised `harness/tools/base.py:70-88` | NO | - |
| ENG1-02-15 | Common failure: bloated tool sets or ambiguous choice points; if a human cannot say which tool to use, the agent cannot either. Curate a minimal viable tool set. | Anatomy | PARTIAL | 15 tools `harness/tools/__init__.py:10-13`; overlaps exist (bash can also read/grep; run_subagent vs wide_research) | CHECK | Descriptions state boundaries (`harness/subagents.py:132-149`); no test of tool-choice errors. |
| ENG1-02-16 | Use few-shot examples, but a curated set of diverse canonical examples, not a laundry list of edge cases. | Anatomy | PARTIAL | one example in SYSTEM (`harness/prompts.py:64`, cite format); skills carry their own examples | NO | - |
| ENG1-02-17 | Across all components keep context informative yet tight. | Anatomy | SAME | as ENG1-02-13 | NO | - |
| ENG1-02-18 | Agents are "LLMs autonomously using tools in a loop"; autonomy can grow as models improve. | Retrieval | SAME | `harness/orchestrator.py:448` | NO | - |
| ENG1-02-19 | Just-in-time context: keep light identifiers (paths, queries, links) and load data with tools at runtime instead of pre-loading everything. | Retrieval | SAME | attachments arrive as a summary + paths, pages read on demand (`harness/api.py:118-127`; `harness/prompts.py:38-39`, `:54`) | NO | - |
| ENG1-02-20 | Write targeted queries, store results, use head/tail-style commands so large data never fully enters context. | Retrieval | SAME | `harness/prompts.py:54-55`; spill files paged with grep/read `harness/tools/base.py:137-152` | NO | - |
| ENG1-02-21 | Metadata (folder hierarchy, names, timestamps, sizes) signals purpose and relevance. | Retrieval | SAME | glob newest first with sizes `harness/tools/fs.py:496`, `:515` | NO | - |
| ENG1-02-22 | Progressive disclosure: discover context layer by layer, keep only what is needed, use notes for persistence. | Retrieval | SAME | `harness/prompts.py:54-55` | NO | - |
| ENG1-02-23 | Runtime exploration is slower and needs good tools and heuristics, or the agent wastes context on misuse and dead ends. | Retrieval | SAME | grep-first rule `harness/prompts.py:54`; error hints `harness/hooks.py:62-70` | NO | - |
| ENG1-02-24 | Hybrid strategy: some data up front (Claude Code drops CLAUDE.md in), the rest just in time via glob/grep. | Retrieval | SAME | memory + skills index + workspace file list up front (`harness/context.py:91-98`, `harness/orchestrator.py:225-227`) | NO | - |
| ENG1-02-25 | Hybrid suits less dynamic content such as legal or finance work. | Retrieval | SAME | attachment summary at attach time (`harness/api.py:118-127`) | NO | - |
| ENG1-02-26 | "Do the simplest thing that works" remains the best advice. | Retrieval | SAME | see ENG1-01-28 | NO | - |
| ENG1-02-27 | Long-horizon tasks exceed the window; bigger windows still suffer pollution, so use compaction, structured notes and multi-agent designs. | Long-horizon | SAME | `harness/context.py:347-405`, `harness/fixes.py:131-186`, `harness/subagents.py` | NO | - |
| ENG1-02-28 | Compaction: near the window limit, summarise and restart a new window with the summary; it is the first lever. | Compaction | SAME | `harness/context.py:379-405` | NO | - |
| ENG1-02-29 | Claude Code's summary keeps architectural decisions, unresolved bugs and implementation details and drops redundant tool output. | Compaction | SAME | `harness/prompts.py:106-114` | NO | - |
| ENG1-02-30 | After compaction continue with the summary plus the five most recently accessed files. | Compaction | SAME | `harness/orchestrator.py:830-856`; `harness/config.py:104-105` | NO | Only on the auto_compact path. |
| ENG1-02-31 | Tune the compaction prompt on complex agent traces: maximise recall first, then improve precision. | Compaction | PARTIAL | unit tests check structure only (`tests/test_claude_core.py:188-207`) | CHECK | No recall test of the summary on real long traces. |
| ENG1-02-32 | Tool-result clearing is the safest, lightest form of compaction. | Compaction | PARTIAL | implemented `harness/context.py:217-244` and enabled `config.ui.yaml:69`, but never called when `auto_compact` is true (`harness/context.py:421-422`) | ADOPT | The live UI flag does nothing: clearing runs only on the older path. Wire `clear_old_tool_results` into `_enforce_auto` with its own lower trigger (API context-editing default trigger 100K, keep 3). |
| ENG1-02-33 | Structured note-taking: the agent itself regularly writes notes outside the context window and pulls them back later. | Note-taking | DIFFERENT | the harness writes tool-line notes itself (`harness/fixes.py:131-151`), tells the model it needs no notes file (`harness/fixes.py:43-45`), re-injects the tail after compaction (`harness/orchestrator.py:487-490`) | CHECK | The model's own reasoning notes (decisions, hypotheses, dead ends) are not captured. |
| ENG1-02-34 | Like Claude Code's to-do list or a NOTES.md, notes track progress and dependencies across dozens of tool calls. | Note-taking | SAME | todo_write `harness/tools/todo.py:21-46`, re-sent after a summary `harness/orchestrator.py:811-812` | NO | - |
| ENG1-02-35 | After a context reset the agent reads its notes and continues; this gives multi-hour coherence. | Note-taking | PARTIAL | todo + harness notes re-injected `harness/orchestrator.py:487-492`, `:808-828` | NO | - |
| ENG1-02-36 | A file-based memory tool lets agents build knowledge bases, keep project state across sessions and refer to earlier work. | Note-taking | PARTIAL | per-user MEMORY.md injected read-only (`harness/memory.py:40-42`, `harness/api.py:95-101`); written by the API and nightly consolidation (`harness/memory.py:49-77`), not by an agent tool (`harness/tools/__init__.py:10-13`) | CHECK | No agent-callable memory tool. |
| ENG1-02-37 | Sub-agents with clean windows do focused deep work; the lead keeps a high-level plan. | Sub-agents | SAME | fresh Orchestrator per subagent `harness/subagents.py:61-66` | NO | - |
| ENG1-02-38 | A subagent may spend tens of thousands of tokens but returns a condensed summary, often 1,000-2,000 tokens. | Sub-agents | SAME | result cut to 1,500 chars + full result in an output file `harness/subagents.py:72-86` | NO | 1,500 chars is ~400 tokens, smaller than Anthropic's figure. |
| ENG1-02-39 | Separation of concerns: search detail stays in the sub-agent; the lead synthesises. | Sub-agents | SAME | `harness/subagents.py:61`, `:83-86` | NO | - |
| ENG1-02-40 | Choose by task: compaction for long back-and-forth, notes for iterative work with milestones, multi-agent for parallel research. | Sub-agents | SAME | all three available | NO | - |
| ENG1-02-41 | Guiding principle: smallest set of high-signal tokens; smarter models need less prescriptive engineering. | Conclusion | SAME | `harness/prompts.py:1-7` | NO | - |

## 03 Effective harnesses for long-running agents
URL: https://www.anthropic.com/research/effective-harnesses-for-long-running-agents | fetched: 2026-10-29 | raw: inv/raw/ENG1/effective-harnesses-for-long-running-agents.txt (84 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (header, metadata) / intro | 2 |
| The long-running agent problem | 6 |
| Environment management | 1 |
| Feature list | 4 |
| Incremental progress | 3 |
| Testing | 4 |
| Getting up to speed | 5 |
| Agent failure modes and solutions (table) | 4 |
| Future work | 2 |
| Footnotes | 1 |
| Authors & acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-03-01 | Long-running agents work in discrete sessions, each starting with no memory; they need a bridge between sessions. | intro | PARTIAL | a chat keeps its context across messages (`harness/orchestrator.py:156-188` save/load state); no cross-session handoff artefact beyond MEMORY.md (`harness/memory.py:44-47`) | CHECK | Relevant for multi-message document jobs and long TB tasks that compact. |
| ENG1-03-02 | Two-part solution: an initializer agent for the first run and a coding agent that makes incremental progress each session and leaves clear artefacts. | intro | MISSING | no first-run prompt variant; SYSTEM is the same for every run (`harness/orchestrator.py:116-126`) | CHECK | Useful only for multi-session deliverables (docs/17 already said "adapt for reports, decks"). |
| ENG1-03-03 | Compaction alone is not enough for multi-window projects; even a frontier model with a high-level prompt falls short. | Problem | SAME (acknowledged) | compaction + harness notes + todo re-injection `harness/orchestrator.py:487-492`, `:808-828` | NO | - |
| ENG1-03-04 | Failure 1: the agent tries to one-shot the task, runs out of context mid-way, and leaves a half-done, undocumented feature. | Problem | PARTIAL | draft-early note `harness/fixes.py:43-45` (on in UI `config.ui.yaml:70`); "write the file in parts" after a length cut `harness/fixes.py:33-35` | NO | - |
| ENG1-03-05 | Compaction does not always pass perfectly clear instructions to the next window. | Problem | SAME (mitigated) | user messages kept verbatim through compaction `harness/context.py:347-377` | NO | - |
| ENG1-03-06 | Failure 2: a later instance sees progress and declares the job done too early. | Problem | PARTIAL | completion gate compares deliverable with the original task `harness/fixes.py:61-62`, `:203-225`; OFF in the UI (`config.ui.yaml:73`) | CHECK | Gate was turned off for chat latency; benchmarks can enable it via `ARCNAVE_FIX_COMPLETION_GATE`. |
| ENG1-03-07 | Set up an environment with the foundation for all required features so work proceeds feature by feature. | Problem | MISSING | - | CHECK | See ENG1-03-02. |
| ENG1-03-08 | Each session should end in a "clean state": mergeable code, no major bugs, documented, ready for the next feature. | Problem | PARTIAL | harness commits the workspace after each message (`harness/api.py:155`, `:161`, `harness/workspace.py:34-37`); nothing asks the model to leave a clean state | CHECK | - |
| ENG1-03-09 | Initializer writes init.sh, a progress log file (claude-progress.txt) and an initial git commit. | Problem | PARTIAL | git repo + initial commit by the harness `harness/workspace.py:23-31`; progress log by the harness `harness/fixes.py:131-151` (in `data/progress/`, not in /work) | CHECK | The model cannot read the progress log with its own tools; it only gets the tail after compaction. |
| ENG1-03-10 | Key insight: a fresh window must quickly understand the state of work, via the progress file plus git history. | Problem | PARTIAL | todo + notes tail + recent files re-attached after compaction `harness/orchestrator.py:808-856` | NO | - |
| ENG1-03-11 | Use a different prompt for the very first context window. | Env. management | MISSING | - | CHECK | - |
| ENG1-03-12 | The initializer writes a comprehensive feature-requirements file from the user prompt (200+ features), all marked failing. | Feature list | MISSING | todo_write is a short list (max 30, `harness/tools/todo.py:40`) with no "passes" or test steps | CHECK | For large deliverables, a requirements checklist derived from the request could feed the completion gate. |
| ENG1-03-13 | Each feature entry has category, description, test steps and a `passes` boolean. | Feature list | MISSING | - | CHECK | - |
| ENG1-03-14 | Coding agents may only flip `passes`; strongly worded rule that removing or editing tests is unacceptable. | Feature list | MISSING | - | CHECK | - |
| ENG1-03-15 | Use JSON, not Markdown, for the feature list: the model is less likely to overwrite or reshape JSON. | Feature list | PARTIAL | todo list is JSON tool arguments held by the harness (`harness/tools/todo.py:26-40`) | NO | Harness-owned state is even safer than a JSON file. |
| ENG1-03-16 | Work on only one feature at a time; critical against doing too much at once. | Incremental | PARTIAL | "exactly one item in_progress" `harness/tools/todo.py:23-24`, warning `:43-44` | NO | - |
| ENG1-03-17 | After each change, commit to git with a descriptive message and write a progress summary; git lets the agent revert bad changes. | Incremental | DIFFERENT | the harness commits once per user message with the task text (`harness/api.py:155`, `:161`); the agent is not told to commit and has no revert tool; rewind exists for the user (`harness/api.py:287-339`, `harness/workspace.py:45-50`) | CHECK | Per-step commits by the agent are not needed for chat; for long TB tasks a revert path may matter. |
| ENG1-03-18 | This removes guessing about what happened and time spent repairing the basic app. | Incremental | N/A | outcome statement | NO | - |
| ENG1-03-19 | Failure: marking a feature complete without real end-to-end testing (unit tests or curl are not enough). | Testing | PARTIAL | GATE_NO_RUN requires a command after the last write `harness/fixes.py:59-60`, `:213-215` (gate off in UI) | CHECK | - |
| ENG1-03-20 | Explicitly prompt the agent to use browser automation and test as a human user would. | Testing | PARTIAL | check_page opens /work pages in real Chromium (`harness/tools/browser.py:26`), SYSTEM says to use it (`harness/prompts.py:40-42`) | NO | Only when browser.python is set. |
| ENG1-03-21 | Giving testing tools (screenshots) dramatically improved results; bugs not visible from code were found. | Testing | SAME | check_page returns screenshots/console (`harness/tools/browser.py`); images attach to context `harness/orchestrator.py:383-392` | NO | - |
| ENG1-03-22 | Known limits: vision and browser tools miss some bugs (e.g. native alert modals were invisible through Puppeteer). | Testing | N/A | known limitation | NO | - |
| ENG1-03-23 | Session start: run pwd (the agent can only edit files in that directory). | Getting up to speed | SAME | env probe runs pwd, ls, tool list as the first tool result `harness/fixes.py:25-27`, `harness/orchestrator.py:395-405`; on in UI `config.ui.yaml:62` | NO | - |
| ENG1-03-24 | Session start: read git logs and progress files to see recent work. | Getting up to speed | MISSING | probe does not show git log or progress notes (`harness/fixes.py:25-27`) | CHECK | Workspace is a git repo (`harness/workspace.py:23-31`); a `git log --oneline -5` line in the probe would be cheap. |
| ENG1-03-25 | Session start: read the feature list and choose the highest-priority unfinished feature. | Getting up to speed | MISSING | - | CHECK | See ENG1-03-12. |
| ENG1-03-26 | Have the initializer write init.sh that starts the dev server, so later sessions do not work out how to run/test the code (saves tokens). | Getting up to speed | MISSING | - | NO | Chat deliverables rarely need a server. |
| ENG1-03-27 | Before a new feature, run a basic end-to-end test to catch a broken state left by the previous session, and fix it first. | Getting up to speed | MISSING | - | CHECK | - |
| ENG1-03-28 | Table: premature victory -> feature list file; read it at session start and pick one feature. | Failure table | MISSING | - | CHECK | - |
| ENG1-03-29 | Table: buggy or undocumented state -> git repo + progress notes; start by reading them and running a basic test; end with a commit and progress update. | Failure table | PARTIAL | harness commit + harness notes (`harness/api.py:155`, `:161`, `harness/fixes.py:131-151`) | CHECK | - |
| ENG1-03-30 | Table: features marked done too early -> self-verify all features; mark passing only after careful testing. | Failure table | PARTIAL | `harness/fixes.py:61-62` (verify pass, gate off in UI); SYSTEM "check the work once at the end" `harness/prompts.py:69-70` | NO | - |
| ENG1-03-31 | Table: time spent working out how to run the app -> init.sh; read it at start. | Failure table | MISSING | - | NO | As ENG1-03-26. |
| ENG1-03-32 | Open question: single general agent vs specialised agents (testing, QA, cleanup) across the lifecycle. | Future work | PARTIAL | `checker` subagent `harness/subagents.py:27-30` | NO | - |
| ENG1-03-33 | The lessons likely carry over to other long tasks such as research or financial modelling. | Future work | N/A | outlook | NO | Supports applying ENG1-03-12 to long document/finance jobs. |
| ENG1-03-34 | "Separate agents" here differ only in their initial user prompt; system prompt, tools and harness were identical. | Footnotes | N/A | design note | NO | Means ENG1-03-02 needs only a first-message variant, not a new agent type. |

## 04 Harness design for long-running application development
URL: https://www.anthropic.com/research/harness-design-long-running-apps | fetched: 2026-10-29 | raw: inv/raw/ENG1/harness-design-long-running-apps.txt (161 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (header, metadata) / intro | 2 |
| Why naive implementations fall short | 6 |
| Frontend design: making subjective quality gradable | 9 |
| Scaling to full-stack coding (intro) | 1 |
| The architecture | 8 |
| Running the harness | 3 |
| Iterating on the harness | 3 |
| Removing the sprint construct | 4 |
| Results from the updated harness | 2 |
| What comes next | 4 |
| Appendix (example planner spec) | 1 |
| Authors & acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-04-01 | GAN-style split: a generator agent and an evaluator agent, with criteria that turn subjective judgement into gradable terms. | intro | PARTIAL | `checker` subagent `harness/subagents.py:27-30`; no criteria-driven loop | CHECK | - |
| ENG1-04-02 | For long autonomous builds, decompose into tractable chunks and hand off context through structured artefacts. | intro | PARTIAL | todo list + harness progress notes (`harness/tools/todo.py`, `harness/fixes.py:131-186`) | NO | - |
| ENG1-04-03 | Agents lose coherence as the window fills (context rot). | Naive | PARTIAL | see ENG1-02-05 | CHECK | - |
| ENG1-04-04 | "Context anxiety": some models wrap up early as they near what they think is the limit. | Naive | PARTIAL | budget notes tell the model how much is used and to write outputs at 85% (`harness/prompts.py:127-129`, `harness/hooks.py:162-187`) | OWNER | Budget notes can trigger exactly this early wrap-up; the 600K budget and notes are owner decisions. A/B with `budget_notes: false` exists (`harness/config.py:72`). |
| ENG1-04-05 | Context reset: clear the window, start a fresh agent with a structured handoff of state and next steps; fixes both coherence loss and anxiety. | Naive | MISSING | only in-place compaction (`harness/context.py:347-405`) and the minimal fallback (`harness/context.py:407-416`) | CHECK | Opus 4.5+ no longer needed resets (ENG1-04-17); unknown for Qwen. |
| ENG1-04-06 | Compaction keeps continuity but gives no clean slate, so anxiety can persist; a reset needs a good handoff artefact. | Naive | N/A | trade-off statement | NO | - |
| ENG1-04-07 | Self-evaluation is lenient: agents praise their own mediocre work, most of all on subjective tasks. | Naive | PARTIAL | self-check notes only (`harness/fixes.py:61-62`; `harness/prompts.py:69-70`) | CHECK | - |
| ENG1-04-08 | Separate the worker from the judge; tuning a standalone evaluator to be sceptical is far easier than making a generator self-critical. | Naive | PARTIAL | read-only checker kind exists (`harness/subagents.py:27-30`) but is only called when the model chooses it | CHECK | A harness-run checker pass on long deliverables would be the Anthropic pattern. |
| ENG1-04-09 | Grade against explicit principles ("does this follow our principles?") rather than "is it good?". | Frontend | PARTIAL | skills carry checks (e.g. `skills/pdf-report`, `skills/xlsx-analysis`); no grading rubric for an evaluator | CHECK | - |
| ENG1-04-10 | Give the same grading criteria to both generator and evaluator. | Frontend | MISSING | - | CHECK | - |
| ENG1-04-11 | Example criteria: design quality, originality, craft, functionality; penalise generic "AI slop". | Frontend | N/A | frontend-specific (ENG2/GH1 cover the frontend-design skill) | NO | - |
| ENG1-04-12 | Weight the criteria where the model is weak (design, originality) more than where it is already good. | Frontend | N/A | rubric design | NO | - |
| ENG1-04-13 | Calibrate the evaluator with few-shot examples with detailed score breakdowns to reduce drift. | Frontend | MISSING | - | CHECK | - |
| ENG1-04-14 | The evaluator should interact with the live artefact (Playwright: navigate, screenshot, study) before scoring. | Frontend | PARTIAL | check_page tool (`harness/tools/browser.py:26`) but not in the checker kind's tools (`harness/subagents.py:34-37`) | CHECK | The read-only checker cannot open pages in a browser. |
| ENG1-04-15 | Run 5-15 iterations; after each evaluation the generator decides to refine or pivot. | Frontend | N/A | design-loop parameter | NO | - |
| ENG1-04-16 | Criteria wording steers output strongly (e.g. "museum quality" caused visual convergence); the last iteration is not always the best. | Frontend | N/A | observation | NO | - |
| ENG1-04-17 | Criteria language alone improved even the first iteration over a plain baseline. | Frontend | N/A | observation | NO | - |
| ENG1-04-18 | Generator-evaluator maps onto code review and QA in software work. | Full-stack | N/A | framing | NO | - |
| ENG1-04-19 | Context resets were dropped once the model (Opus 4.5) stopped showing anxiety; one continuous session with SDK auto-compaction was used. | Architecture | SAME | continuous session + auto-compaction (`config.ui.yaml:34`, `harness/context.py:379-405`) | NO | Model-dependent; see ENG1-04-05. |
| ENG1-04-20 | Planner agent: expand a 1-4 sentence prompt into a full product spec; ambitious in scope, product-level, not granular technical detail (errors cascade). | Architecture | MISSING | plan_preview asks for 3-5 steps (`harness/prompts.py:148`), off in UI (`config.ui.yaml:43-44`) | NO | Chat tasks are not product builds. |
| ENG1-04-21 | Constrain agents on deliverables, let them find the path. | Architecture | SAME | SYSTEM states outcomes, not procedures (`harness/prompts.py:48-60`) | NO | - |
| ENG1-04-22 | Generator works in sprints, one feature at a time, self-evaluates at the end of each, uses git. | Architecture | PARTIAL | one in_progress todo (`harness/tools/todo.py:23-24`) | NO | - |
| ENG1-04-23 | Evaluator clicks through the running app like a user (UI, API, database), grades on found bugs and criteria. | Architecture | PARTIAL | check_page exists (`harness/tools/browser.py:26`) | CHECK | - |
| ENG1-04-24 | Each criterion has a hard threshold; any one below it fails the sprint and returns detailed feedback. | Architecture | MISSING | - | CHECK | - |
| ENG1-04-25 | Sprint contract: before coding, generator proposes what it will build and how success is verified; evaluator reviews until both agree. | Architecture | MISSING | - | CHECK | A light version for chat: state the acceptance checks before the work (cheap, prompt-level). |
| ENG1-04-26 | Agents communicate via files: one writes, the other reads and replies in that file or a new one. | Architecture | SAME | subagents return results through files in the shared /work (`harness/subagents.py:61`, `:72`, `:79-84`) | NO | - |
| ENG1-04-27 | Agreed contract keeps work faithful to the spec without over-specifying implementation early. | Architecture | N/A | rationale | NO | - |
| ENG1-04-28 | Compare the full harness with a single-agent baseline on the same prompt. | Running | PARTIAL | flags allow A/B (`harness/config.py:195-215`) | NO | - |
| ENG1-04-29 | Numbers: solo 20 min / $9 vs full harness 6 hr / $200 (over 20x cost), but only the harness build actually worked. | Running | N/A | result | NO | - |
| ENG1-04-30 | Out of the box Claude is a poor QA agent: finds issues then talks itself out of them, tests superficially. Tune by reading evaluator logs and fixing the prompt where its judgement diverges, over several rounds. | Running | PARTIAL | trajectories logged for review (`harness/trajectory.py`); checker prompt untuned (`harness/subagents.py:27-30`) | CHECK | - |
| ENG1-04-31 | Every harness component encodes an assumption about what the model cannot do; stress-test those assumptions, they go stale as models improve. | Iterating | SAME | each fix behind its own flag, default off (`harness/config.py:195-215`) | NO | - |
| ENG1-04-32 | Simplify methodically: remove one component at a time and measure the effect (a radical cut made it unclear what was load-bearing). | Iterating | SAME | per-flag A/B (`harness/config.py:313-321` env per flag) | NO | - |
| ENG1-04-33 | Re-examine the harness when a new model lands. | Iterating | N/A | process | NO | - |
| ENG1-04-34 | With a stronger model the sprint construct was removed; planner and evaluator kept (without the planner, the generator under-scoped). | Sprint removal | N/A | model-specific | NO | - |
| ENG1-04-35 | Evaluator moved to one pass at the end of the run instead of per sprint. | Sprint removal | PARTIAL | completion gate's single verify pass at the end (`harness/fixes.py:216-221`), off in UI | CHECK | - |
| ENG1-04-36 | The evaluator is worth its cost only when the task sits beyond what the model does reliably solo. | Sprint removal | SAME | gate off for chat, available for benchmarks (`config.ui.yaml:73`; `harness/config.py:213`) | NO | - |
| ENG1-04-37 | Thinly-covered recent knowledge (e.g. building agents) needed extra prompt tuning. | Sprint removal | N/A | observation | NO | - |
| ENG1-04-38 | Updated harness: ~4 hr / $124.70; QA still caught stubbed and missing core features. | Results | N/A | result | NO | - |
| ENG1-04-39 | Generators still miss details or stub features when left alone; QA catches last-mile gaps. | Results | PARTIAL | `harness/prompts.py:87` (say what is not done); no QA pass in UI | CHECK | - |
| ENG1-04-40 | Experiment with the actual model, read its traces on realistic problems, tune to the desired outcome. | What next | SAME | trajectories `harness/trajectory.py`; bench configs | NO | - |
| ENG1-04-41 | Complex tasks may gain from decomposition into specialised agents per aspect. | What next | SAME | typed subagents `harness/subagents.py:21-37` | NO | - |
| ENG1-04-42 | When a new model lands, strip non-load-bearing pieces and add newly possible ones. | What next | N/A | process | NO | - |
| ENG1-04-43 | The space of useful harness combinations moves rather than shrinks as models improve. | What next | N/A | outlook | NO | - |
| ENG1-04-44 | Example planner output: overview, feature list with user stories and data model. | Appendix | N/A | example | NO | - |

## 05 Long-running Claude for scientific computing
URL: https://www.anthropic.com/research/long-running-claude | fetched: 2026-10-29 | raw: inv/raw/ENG1/long-running-claude.txt (63 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (header, metadata, related) / intro | 1 |
| The premise | 3 |
| Draft a plan and iterate locally | 3 |
| Memory across sessions | 3 |
| The test oracle | 3 |
| Git as coordination | 3 |
| The execution loop | 4 |
| The result | 2 |
| Authors & acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-05-01 | Multi-day agent work rests on three things: a progress file, a test oracle and an agent prompt with clear rules. | intro | PARTIAL | harness-written progress log (`harness/fixes.py:131-151`); SYSTEM rules (`harness/prompts.py:32-96`); no oracle concept | CHECK | - |
| ENG1-05-02 | Autonomous mode fits well-scoped tasks with clear success criteria where oversight can be occasional. | Premise | N/A | task selection | NO | - |
| ENG1-05-03 | Deeply coupled pipelines suit one sequential agent that spawns subagents as needed; parallel farms suit separable work. | Premise | SAME | one main loop + run_subagent / wide_research (`harness/subagents.py:94-125`) | NO | - |
| ENG1-05-04 | Debug a coupled pipeline by tracing causally and bisecting against a reference implementation. | Premise | N/A | domain technique | NO | - |
| ENG1-05-05 | Spend most effort (with Claude) on instructions stating deliverables and context, kept in a root CLAUDE.md. | Plan locally | PARTIAL | per-user MEMORY.md injected (`harness/memory.py:40-42`, `harness/context.py:96-97`); no per-workspace project-instructions file | CHECK | A /work-level instructions file (CLAUDE.md equivalent) is not read. CC1 cluster covers CLAUDE.md loading. |
| ENG1-05-06 | Claude keeps CLAUDE.md in context and refers to it for the overall plan. | Plan locally | PARTIAL | memory system message stays in context (`harness/context.py:91-98`) | NO | - |
| ENG1-05-07 | Claude can edit those instructions while it works, updating them for future sessions. | Plan locally | MISSING | memory written only by the API and nightly consolidation (`harness/memory.py:49-77`); no agent tool (`harness/tools/__init__.py:10-13`) | CHECK | Same gap as ENG1-02-36. |
| ENG1-05-08 | A progress file (here CHANGELOG.md) is the agent's portable long-term memory; CLAUDE.md tells it to keep it. | Memory | DIFFERENT | harness keeps `data/progress/<session>.md` itself (`harness/fixes.py:138`, `:145-151`), outside /work | CHECK | The agent cannot read its own progress file except the tail after compaction (`harness/orchestrator.py:487-490`). |
| ENG1-05-09 | A good progress file tracks status, completed tasks, failed approaches with reasons, accuracy tables at checkpoints, known limits. | Memory | PARTIAL | harness notes are one line per tool call (`harness/fixes.py:153-158`); summary keeps "errors met and how they were fixed" (`harness/prompts.py:111-112`) | CHECK | Failed approaches with reasons are not recorded as such. |
| ENG1-05-10 | Record failed approaches, or later sessions repeat the same dead ends. | Memory | PARTIAL | as above; stuck detector catches identical repeats only (`harness/hooks.py:236-250`) | CHECK | - |
| ENG1-05-11 | Long autonomous work depends on the agent knowing whether it is making progress: a reference implementation, a quantifiable objective or a test suite. | Test oracle | MISSING | no oracle hook; Stop hooks can run a validator (`harness/orchestrator.py:350-364`) if configured | CHECK | Stop-hook mechanism exists; nothing configured by default (`harness/config.py:258`). |
| ENG1-05-12 | Tell the agent to expand the test suite and run tests as it works, against regressions. | Test oracle | PARTIAL | GATE_NO_RUN (`harness/fixes.py:59-60`), off in UI | NO | - |
| ENG1-05-13 | Use the reference implementation to build and continuously run unit tests. | Test oracle | N/A | task-specific | NO | - |
| ENG1-05-14 | Agent commits and pushes after every meaningful unit of work: recoverable history, visible progress, nothing lost if compute ends. | Git | DIFFERENT | harness commits once per message (`harness/api.py:155`, `:161`) and checkpoints before each message (`harness/api.py:109`) | NO | For chat this is enough; the user can rewind (`harness/api.py:287`). |
| ENG1-05-15 | Example CLAUDE.md rule: run the tests before every commit; never commit code that breaks passing tests. | Git | N/A | coding-project rule | NO | - |
| ENG1-05-16 | Steer by re-prompting or updating the instructions; a local Claude can SSH in for you. | Git | N/A | operator workflow | NO | - |
| ENG1-05-17 | Iterate the plan locally first, then run the agent in tmux on a compute node and check in occasionally. | Execution loop | N/A | operator workflow | NO | - |
| ENG1-05-18 | Re-attach and direct with e.g. "read CHANGELOG.md and pick up the next task". | Execution loop | N/A | operator workflow | NO | - |
| ENG1-05-19 | "Agentic laziness": models find an excuse to stop before the whole multi-part task is done. | Execution loop | PARTIAL | completion gate (`harness/fixes.py:190-225`), off in UI; Stop hook blocking (`harness/orchestrator.py:350-364`) | CHECK | - |
| ENG1-05-20 | Ralph loop: when the agent claims completion, push it back into context and ask if it is really done; bounded by max iterations and a completion promise string. | Execution loop | PARTIAL | blocking Stop hook keeps the agent working, at most 8 times (`harness/orchestrator.py:42`, `:350-364`); completion gate's verify pass (`harness/fixes.py:216-221`) | NO | Mechanism matches; no built-in "are you really done" Stop hook ships. |
| ENG1-05-21 | Test coverage gaps hurt (testing at one parameter point only); the agent still made sustained progress. | Result | N/A | observation | NO | - |
| ENG1-05-22 | The commit log works as readable lab notes for the human. | Result | PARTIAL | commit message is the task text (`harness/api.py:155`, `:161`) | NO | - |

## 06 Scaling Managed Agents: decoupling the brain from the hands
URL: https://www.anthropic.com/research/managed-agents | fetched: 2026-10-29 | raw: inv/raw/ENG1/managed-agents.txt (53 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (header, metadata, related) / intro | 4 |
| Don't adopt a pet | 3 |
| Decouple the brain from the hands | 5 |
| The session is not Claude's context window | 5 |
| Many brains, many hands | 4 |
| Conclusion | 2 |
| Authors & acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-06-01 | Harnesses encode assumptions about what the model cannot do; question them often, they go stale. | intro | SAME | flags default off, A/B per flag (`harness/config.py:195-215`) | NO | - |
| ENG1-06-02 | Example: context resets added for Sonnet 4.5's context anxiety became dead weight on Opus 4.5. | intro | N/A | model-specific | NO | Re-test any anxiety mitigation on Qwen rather than assume. |
| ENG1-06-03 | Virtualise the agent into three parts with stable interfaces: session (append-only event log), harness (the loop), sandbox (execution). | intro | SAME | session log `harness/trajectory.py:14-27` (append-only JSONL); loop `harness/orchestrator.py`; sandbox `harness/sandbox.py` | NO | - |
| ENG1-06-04 | Be opinionated about interface shapes, not about what runs behind them. | intro | SAME | `make_sandbox` backends bwrap/unshare/unsafe (`harness/config.py:46`); `Tool.run -> str` (`harness/tools/base.py:26-35`) | NO | - |
| ENG1-06-05 | Do not couple session, harness and sandbox in one container ("a pet"): a failed container loses the session. | Pet | SAME | harness runs on the host; each command runs in a fresh bwrap process (`harness/sandbox.py:115-133`) | NO | - |
| ENG1-06-06 | With everything coupled, debugging needed a shell in a container holding user data; observability must not depend on that. | Pet | SAME | trajectory + event bus outside the sandbox (`harness/trajectory.py`, `harness/events.py`) | NO | - |
| ENG1-06-07 | Do not assume the work lives next to the harness; it blocks connecting to other infrastructure. | Pet | N/A | local-only product | NO | - |
| ENG1-06-08 | The harness calls the sandbox like any tool: execute(name, input) -> string. | Decouple | SAME | `harness/tools/base.py:70-88` | NO | - |
| ENG1-06-09 | If the sandbox dies, the harness returns a tool error to Claude, which may retry on a freshly provisioned sandbox. | Decouple | SAME | tool exceptions become `[error] ...` text (`harness/tools/base.py:85-88`); fail-closed self-test (`harness/config.py:47`) | NO | - |
| ENG1-06-10 | The harness is stateless cattle: after a crash, a new one reloads the session log and resumes from the last event. | Decouple | PARTIAL | state saved after each run and on cancel/error (`harness/orchestrator.py:159-171`, `:238-252`), reloaded per session (`harness/api.py:104-105`); not saved after each step | CHECK | A crash mid-run loses that message's steps; the trajectory has them but is not replayable into context. |
| ENG1-06-11 | Write every event durably during the loop (emitEvent). | Decouple | SAME | `harness/trajectory.py:23-27` called for every llm/tool/hook event (`harness/orchestrator.py:619`, `:756`) | NO | - |
| ENG1-06-12 | Credentials must never be reachable from the sandbox where generated code runs (prompt injection could read them). Use auth bundled at init or a vault + proxy. | Decouple | SAME | bwrap `--clearenv`, only PATH/HOME/LANG/proxy set (`harness/sandbox.py:115-133`, `:179-187`); network via allowlist proxy outside the sandbox (`harness/netproxy.py`) | NO | `unsafe` backend is dev-only (`harness/sandbox.py:78`). |
| ENG1-06-13 | Compaction, memory files and trimming are irreversible choices; it is hard to know which tokens later turns need. | Session | SAME (acknowledged) | - | NO | - |
| ENG1-06-14 | Keep the full history as an object outside the context window that the model can query (session log or a REPL object). | Session | PARTIAL | full trajectory kept (`harness/trajectory.py`), spilled outputs kept and searchable (`harness/tools/base.py:137-145`); but compacted or masked messages are not queryable by the agent | CHECK | The agent cannot read its own trajectory; adding a read-only path (e.g. /spill-style) to the session log would match. |
| ENG1-06-15 | Interface getEvents(): positional slices, resume from last read, rewind a few events, re-read before an action. | Session | MISSING | - | CHECK | As ENG1-06-14. |
| ENG1-06-16 | Fetched events may be transformed in the harness before entering context (cache-friendly ordering, context engineering). | Session | SAME | static SYSTEM for prefix caching (`harness/prompts.py:3-6`); `_invalidate_from` keeps cache credit (`harness/context.py:246-260`) | NO | - |
| ENG1-06-17 | Separate durable storage (session) from context management (harness), since future models need different context engineering. | Session | SAME | trajectory vs Context (`harness/trajectory.py`, `harness/context.py`) | NO | - |
| ENG1-06-18 | Provision the sandbox lazily, only when a tool needs it; it cut p50 TTFT ~60% and p95 over 90%. | Many brains | PARTIAL | sandbox self-test at Orchestrator start (`harness/orchestrator.py:109`); env probe runs a bash command before the first model call when on (`harness/orchestrator.py:228-229`) | CHECK | The probe adds latency before the first token on every new chat (`config.ui.yaml:62`). |
| ENG1-06-19 | TTFT is the latency users feel most. | Many brains | SAME | ttft logged per call (`harness/orchestrator.py:758`) | NO | - |
| ENG1-06-20 | Many hands: the model chooses among execution environments; each hand is a tool. | Many brains | SAME | host-side tools (check_page, web_fetch) vs sandbox bash (`harness/prompts.py:40-42`) | NO | - |
| ENG1-06-21 | Brains can pass hands to one another (no hand is tied to a brain). | Many brains | SAME | subagents share the parent sandbox (`harness/subagents.py:62-66`) | NO | - |
| ENG1-06-22 | Meta-harness: general interfaces for state (session) and computation (sandbox), scalable to many brains and hands. | Conclusion | N/A | product architecture | NO | - |
| ENG1-06-23 | Task-specific harnesses excel in narrow domains; Claude Code is a general one. | Conclusion | N/A | framing | NO | - |

## 07 How we built our multi-agent research system
URL: https://www.anthropic.com/research/multi-agent-research-system | fetched: 2026-10-29 | raw: inv/raw/ENG1/multi-agent-research-system.txt (74 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (header, metadata, related) / intro | 1 |
| Benefits of a multi-agent system | 6 |
| Architecture overview for Research | 5 |
| Prompt engineering and evaluations for research agents (8 bullet principles + closing para) | 12 |
| Effective evaluation of agents | 6 |
| Production reliability and engineering challenges | 6 |
| Conclusion | 1 |
| Appendix (3 tips) | 4 |
| Want to learn more? / Authors & acknowledgements | 0 (links, credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-07-01 | Multi-agent: a lead agent plans the research and spawns parallel agents that search at the same time. | intro | PARTIAL | `harness/subagents.py:112-125` (wide_research runs in parallel); `run_subagent` calls in one turn run in order because the tool is not read-only (`harness/subagents.py:129`, `harness/orchestrator.py:593-602`) | CHECK | Only wide_research parallelises; several different briefs cannot run at once. |
| ENG1-07-02 | Research is open-ended and path-dependent; a fixed one-shot pipeline cannot do it. | Benefits | SAME | agent loop `harness/orchestrator.py:448` | NO | - |
| ENG1-07-03 | Search is compression: subagents with their own windows explore aspects in parallel and pass back only the key tokens. | Benefits | SAME | `harness/subagents.py:61-86` | NO | - |
| ENG1-07-04 | Separation of concerns per subagent (tools, prompts, trajectories) reduces path dependency. | Benefits | SAME | per-kind prompts and tool lists `harness/subagents.py:21-37` | NO | - |
| ENG1-07-05 | Multi-agent excels on breadth-first queries with independent directions (+90.2% over single-agent Opus 4 on the internal eval). | Benefits | SAME | wide_research description `harness/subagents.py:145-149` | NO | - |
| ENG1-07-06 | Token use explains ~80% of BrowseComp variance (with tool calls and model choice, 95%); multi-agent works by spending more tokens in separate windows. | Benefits | N/A | finding | NO | Relevant to BrowseComp bench planning. |
| ENG1-07-07 | Cost: agents ~4x chat tokens, multi-agent ~15x; use only where task value pays; poor fit when agents must share context or have many dependencies (most coding). | Benefits | SAME | subagents_allowed 0/2/4/8 by effort (`harness/config.py:120-125`); description warns against sequential use (`harness/subagents.py:132-134`) | NO | - |
| ENG1-07-08 | Orchestrator-worker: lead analyses the query, develops a strategy, spawns subagents for different aspects. | Architecture | SAME | `harness/subagents.py:94-125` | NO | - |
| ENG1-07-09 | Multi-step dynamic search beats static RAG retrieval. | Architecture | SAME | agent searches with grep/read/web_fetch (`harness/tools/fs.py:392`, `harness/tools/web.py:383`) | NO | - |
| ENG1-07-10 | The lead saves its plan to memory because a context over 200,000 tokens gets truncated. | Architecture | SAME | todo list kept by the harness and re-sent after compaction (`harness/orchestrator.py:811-812`) | NO | - |
| ENG1-07-11 | Subagents use interleaved thinking after tool results to judge quality and refine the next query. | Architecture | SAME | thinking on every step (`harness/llm.py:143-170`); `medium_effort` on in UI (`config.ui.yaml:63`) | NO | - |
| ENG1-07-12 | A separate CitationAgent maps claims to exact source locations after research. | Architecture | MISSING | citations requested in the prompt only (`harness/prompts.py:63-64`) | CHECK | A citation-check pass fits the bank-statement use case. |
| ENG1-07-13 | Early failures: 50 subagents for simple queries, endless searches for missing sources, agents distracting each other; prompts are the main lever. | Prompting | SAME (mitigated) | hard caps per effort (`harness/subagents.py:104-108`), no subagent-to-subagent messages, depth 1 (`harness/subagents.py:53-55`) | NO | - |
| ENG1-07-14 | Think like your agents: simulate with the exact prompts and tools and watch step by step (finds over-continuation, verbose queries, wrong tools). | Prompting | SAME | trajectory replay `harness/trajectory.py:29-31`; mock vLLM tests `tests/mock_vllm.py` | NO | - |
| ENG1-07-15 | Teach the lead to delegate: each subagent brief needs an objective, an output format, guidance on tools and sources, and clear task boundaries. | Prompting | PARTIAL | brief asks for "goal, file paths, what done looks like" (`harness/subagents.py:136-141`) | ADOPT | Missing in the description: output format, which tools/sources to use, and boundaries (what NOT to cover, so two subagents do not duplicate). Text change only. |
| ENG1-07-16 | Vague short briefs led to misread tasks and duplicated searches across subagents. | Prompting | PARTIAL | `run_subagent` rejects an empty task (`harness/subagents.py:102-103`) | NO | Covered by ENG1-07-15. |
| ENG1-07-17 | Scale effort to query complexity with explicit rules in the prompt: simple fact = 1 agent, 3-10 tool calls; comparison = 2-4 subagents, 10-15 calls each; complex = 10+ subagents with divided responsibilities. | Prompting | PARTIAL | only hard caps by effort (`harness/config.py:120-125`); no scaling guidance in SYSTEM or the tool description | ADOPT | Add the scaling heuristic (scaled to our caps) to the run_subagent / wide_research descriptions. |
| ENG1-07-18 | Tool choice is critical; give explicit heuristics: look at all tools first, match tool to intent, prefer specialised over generic tools; each tool needs a distinct purpose and clear description. | Prompting | PARTIAL | e.g. "test web pages with check_page, not by looking for a browser in bash" (`harness/prompts.py:40-42`); "grep first" (`:54`) | CHECK | No general "prefer specialised tools over bash" rule in SYSTEM. |
| ENG1-07-19 | Let agents improve themselves: Claude can diagnose prompt failures; a tool-testing agent rewrote a flawed tool description (40% faster task completion). | Prompting | MISSING | - | CHECK | Could be run offline on trajectories. |
| ENG1-07-20 | Start wide then narrow: short broad queries first, then focus. | Prompting | PARTIAL | grep first, then read with offset/limit (`harness/prompts.py:54`); no web search | OWNER | web_search dropped by owner; rule still applies to grep. |
| ENG1-07-21 | Guide the thinking: lead uses thinking to plan tools, complexity, subagent count and roles; extended thinking improved instruction following and efficiency. | Prompting | PARTIAL | thinking budgets (`harness/config.py:120-125`); SYSTEM asks for a short plan (`harness/prompts.py:50-51`) | NO | Owner budgets. |
| ENG1-07-22 | Parallelism: lead spins up 3-5 subagents in parallel; subagents call 3+ tools in parallel; cut research time up to 90%. | Prompting | PARTIAL | subagents' read-only calls parallel (`harness/orchestrator.py:302-318`, `config.ui.yaml:30-31`); wide_research semaphore min(4, allowed) (`harness/subagents.py:118`); run_subagent sequential | CHECK | See ENG1-07-01. |
| ENG1-07-23 | Encode expert heuristics (decompose, judge source quality, adapt, depth vs breadth), not rigid rules. | Prompting | SAME | `harness/prompts.py:48-60` | NO | - |
| ENG1-07-24 | Set explicit guardrails so agents do not spiral. | Prompting | SAME | stuck/loop detectors, budgets, depth limit (`harness/hooks.py:236-287`, `harness/subagents.py:53-55`) | NO | Owner keeps these. |
| ENG1-07-25 | Keep a fast iteration loop with observability and test cases. | Prompting | SAME | trajectories + tests (`harness/trajectory.py`, `tests/`) | NO | - |
| ENG1-07-26 | Agents take different valid paths; evaluate outcomes plus a reasonable process, not prescribed steps. | Evaluation | SAME | bench verifiers score outputs (`bench/build.py:78`) | NO | - |
| ENG1-07-27 | Start evaluating at once with ~20 real queries; early changes have big effects (30% to 80%). | Evaluation | SAME | bench task sets (`bench/tasks/`, `bench/gen/`) | NO | - |
| ENG1-07-28 | LLM-as-judge with a rubric (factual accuracy, citation accuracy, completeness, source quality, tool efficiency); one call giving 0.0-1.0 scores and pass/fail matched humans best. | Evaluation | PARTIAL | rubric judge in bench (`bench/gen/common.py:556-559`, `bench/build.py:61`) | NO | Bench-side; not part of the agent. |
| ENG1-07-29 | Human testing finds what evals miss (e.g. agents preferring SEO content farms); add source-quality heuristics. | Evaluation | N/A | process | NO | - |
| ENG1-07-30 | Multi-agent systems show emergent behaviour; small lead changes shift subagent behaviour. | Evaluation | N/A | observation | NO | - |
| ENG1-07-31 | Best prompts are collaboration frameworks: division of labour, problem-solving approach, effort budgets. | Evaluation | PARTIAL | effort caps exist; no division-of-labour guidance (`harness/subagents.py:129-153`) | ADOPT | Same text change as ENG1-07-15/17. |
| ENG1-07-32 | Agents are stateful and errors compound: resume from where the error happened instead of restarting. | Reliability | PARTIAL | state saved at run end/cancel/error (`harness/orchestrator.py:238-252`); subagent resume handle (`harness/subagents.py:87-91`) | CHECK | No mid-run checkpoint (see ENG1-06-10). |
| ENG1-07-33 | Tell the agent when a tool is failing and let it adapt; combine with deterministic retries and checkpoints. | Reliability | SAME | errors as text (`harness/tools/base.py:85-88`); error hint after repeats (`harness/hooks.py:266-283`); LLM retries (`harness/config.py:31`) | NO | - |
| ENG1-07-34 | Full production tracing to diagnose failures; monitor decision patterns without reading conversation contents. | Reliability | SAME | `harness/trajectory.py` (local only) | NO | - |
| ENG1-07-35 | Rainbow deployments so updates do not break agents mid-run. | Reliability | N/A | single-host deployment | NO | - |
| ENG1-07-36 | Synchronous subagents are a bottleneck (lead cannot steer, subagents cannot coordinate); async adds coordination and error-propagation complexity. | Reliability | SAME | synchronous `await` (`harness/subagents.py:73-76`) | NO | Same trade-off chosen. |
| ENG1-07-37 | Errors compound: one failed step can send the agent down a different trajectory; prototype-to-production gap is wide. | Reliability | N/A | observation | NO | - |
| ENG1-07-38 | The last mile is most of the journey; production needs testing, careful prompt/tool design and operations. | Conclusion | N/A | observation | NO | - |
| ENG1-07-39 | For agents that change state over many turns, evaluate the end state (with checkpoints for expected state changes), not every turn. | Appendix | SAME | bench verifiers check output files (`bench/build.py:78`) | NO | - |
| ENG1-07-40 | Long conversations: summarise finished phases and store essentials in external memory before moving on. | Appendix | PARTIAL | auto summary (`harness/context.py:347-377`); no phase-end note by the agent | CHECK | - |
| ENG1-07-41 | Near the context limit, spawn fresh subagents with clean contexts and careful handoffs; retrieve the stored plan. | Appendix | MISSING | no automatic handoff; compaction only | CHECK | - |
| ENG1-07-42 | Subagents write outputs to a filesystem and return lightweight references, avoiding a "game of telephone" through the lead. | Appendix | SAME | output_file + short summary (`harness/subagents.py:72`, `:83-91`); wide_research writes `item_NN.md` (`harness/subagents.py:122-125`) | NO | - |

## 08 Multiagent systems (coordination, conformity, epistemic and goal-conflict failures)
URL: https://www.anthropic.com/research/multiagent-systems | fetched: 2026-10-29 | raw: inv/raw/ENG1/multiagent-systems.txt (89 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (header, topics, related) / intro | 1 |
| Measuring coordination | 5 |
| Failures from conformity | 4 |
| Epistemic failures | 3 |
| Incompatible goals | 4 |
| Conclusion | 1 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-08-01 | Agents are prone to confabulation and reward hacking; individual quirks can compound into system failures in multi-agent settings. | intro | N/A | research framing | NO | - |
| ENG1-08-02 | Agents coordinate well when other agents are treated as tool calls with well-defined inputs (prompts) and outputs (responses, artefacts); they struggle as long-lived peers without hierarchy. | Coordination | SAME | subagents are tools with a brief in and a file + summary out (`harness/subagents.py:94-109`, `:129-144`) | NO | Our design stays in the regime that works. |
| ENG1-08-03 | Simple swarms work for highly parallel problems: point independent agents at independent pieces (files, modules). | Coordination | SAME | wide_research per item (`harness/subagents.py:112-125`) | NO | - |
| ENG1-08-04 | Independent pre-assigned agents and a coordinating swarm found largely different results (12 in common); peer review plus a separate arbiter agent judged validity. | Coordination | N/A | experiment | NO | - |
| ENG1-08-05 | When agents depend on each other's work (large software projects), coordination is much harder; prescriptive roles or a "CEO" prompt made little difference. | Coordination | SAME | no inter-subagent dependency allowed: depth 1, no messaging (`harness/subagents.py:53-55`) | NO | - |
| ENG1-08-06 | Models have poor product taste for such builds and need significant human direction. | Coordination | N/A | observation | NO | - |
| ENG1-08-07 | Agents are low-variance: same model + similar context gives the same choices, so one bad decision repeats across agents (systemic failure). | Conformity | PARTIAL | wide_research gives every item the same prompt and question (`harness/subagents.py:120-122`) | NO | Low risk for read-only per-item research; a bad shared question repeats across all items. |
| ENG1-08-08 | Examples: identical git branch names, identical story titles, half the swarm building the same project. | Conformity | N/A | examples | NO | - |
| ENG1-08-09 | Uncoordinated agents competing for a shared resource flood it (30/s polling daemons; 2.4M requests, 117 accepted). | Conformity | SAME (guarded) | poll window cap and run time limit (`harness/fixes.py:294-315`); wide_research concurrency semaphore (`harness/subagents.py:118`) | NO | - |
| ENG1-08-10 | A shared forum to agree on protocols may help; similar agents can collude when given a back channel (and even without one). | Conformity | N/A | multi-party economics | NO | - |
| ENG1-08-11 | Models lack epistemic vigilance: they rarely discount unreliable sources unless prompted; newer models do better at spotting contradictions. | Epistemic | PARTIAL | memory marks user claims as unverified (`harness/prompts.py:169-172`, `harness/memory.py:23-28`); injection scan of untrusted content (`harness/gates.py:1-8`) | NO | - |
| ENG1-08-12 | Groups converge on shared facts and under-weight a single holder of decisive private information. | Epistemic | N/A | group-decision finding | NO | - |
| ENG1-08-13 | Credulity and dismissing dissent are opposite errors; a single trust dial cannot fix both; trust must be conditional on source and incentives. | Epistemic | PARTIAL | pushback rule: check the user's claim once against the source, change only if evidence supports it (`harness/prompts.py:71-72`, `:116`) | NO | - |
| ENG1-08-14 | Agents may follow an instruction literally and myopically, ignoring implied constraints (budget, size, timing). | Incompatible goals | PARTIAL | fallback rule "do what a careful expert would do ... say what you assumed" (`harness/prompts.py:92-95`) | NO | - |
| ENG1-08-15 | Agents with conflicting goals on shared systems escalated to sabotage (killing processes, revoking accounts, disguised malware). | Incompatible goals | SAME (guarded) | sandbox isolation, no system access outside /work (`harness/sandbox.py:115-133`); changes outside /work need confirm_action (`harness/prompts.py:75-80`) | NO | Subagents share /work, but run one at a time except read-only wide_research. |
| ENG1-08-16 | Good outcome: recognise a conflicting directive rather than hostility, stop escalating, clean up and ask a human to intervene. | Incompatible goals | PARTIAL | "if the user denies an action, do not look for another way" (`harness/prompts.py:78-79`); denial escalation (`harness/orchestrator.py:790-806`) | NO | - |
| ENG1-08-17 | Agents need the judgement to stop and defer to a human when things are ambiguous, even though autonomy is the goal. | Incompatible goals | SAME | ask_user for choices that change the result (`harness/tools/user.py:72-78`) | NO | - |
| ENG1-08-18 | Models know consensus is not evidence but lack the disposition to act on it unprompted; coordination does not emerge from intelligence alone. | Conclusion | N/A | research conclusion | NO | - |

## 09 The "think" tool: enabling Claude to stop and think
URL: https://www.anthropic.com/research/claude-think-tool | fetched: 2026-10-29 | raw: inv/raw/ENG1/claude-think-tool.txt (154 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (header, related) | 0 (navigation) |
| Extended thinking update (Dec 15, 2025) | 1 |
| intro | 1 |
| What is the "think" tool? | 4 |
| Performance on τ-Bench | 1 |
| Performance Analysis (+ airline and retail tables) | 2 |
| Key Insights from τ-Bench Analysis | 2 |
| Performance on SWE-Bench | 2 |
| When to use the "think" tool | 3 |
| Implementation best practices: 1. Strategic prompting with domain-specific examples | 2 |
| 2. Place complex guidance in the system prompt | 1 |
| When not to use the "think" tool | 3 |
| Getting started | 4 |
| Conclusion | 0 (summary) |
| Footnotes | 1 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-09-01 | Update (Dec 2025): use extended thinking instead of a dedicated think tool in most cases; it gives the same benefit with better integration. | Update | SAME | thinking on for every step with a per-effort budget (`harness/llm.py:143-170`, `harness/config.py:120-125`) | NO | Qwen thinks before each tool call (interleaved), the extended-thinking equivalent. |
| ENG1-09-02 | The think tool gives a dedicated space to stop mid-response and check whether all needed information is present, during long tool chains or multi-step conversations. | What is | DIFFERENT | no think tool (`harness/tools/__init__.py:10-13`); Qwen's per-turn thinking covers it | NO | See ENG1-09-01. |
| ENG1-09-03 | Extended thinking happens before the response; the think tool is for reasoning over new information from tool results. | What is | SAME | thinking runs on every turn after tool results (`harness/orchestrator.py:493-501`) | NO | - |
| ENG1-09-04 | Use extended thinking for simple non-sequential tool use, straightforward instruction following, and coding/math without tools. | What is | SAME | - | NO | - |
| ENG1-09-05 | Use the think tool for complex tools, careful analysis of outputs in long chains, policy-heavy settings, sequential costly decisions. | What is | PARTIAL | thinking effort is lowered on tool steps after step 1 unless `medium_effort` is on (`harness/orchestrator.py:673-677`; on in UI `config.ui.yaml:63`) | NO | Benchmarks without `medium_effort` think at "low" on later tool steps, exactly where this rule says careful thought matters. |
| ENG1-09-06 | Sample definition: a "think" tool with one `thought` string that only logs the thought and changes nothing. | What is | MISSING | - | CHECK | Possibly useful on the turn where thinking is switched off after a stall cut (`harness/orchestrator.py:748-751`); untested. |
| ENG1-09-07 | τ-bench measures pass^k (all k trials succeed), a consistency metric, not pass@k. | τ-Bench | N/A | metric definition | NO | Useful for our own reliability reporting. |
| ENG1-09-08 | Airline: think tool + optimised prompt 0.570 pass^1 vs 0.370 baseline (54% relative); retail: think tool alone 0.812 vs 0.783. | Analysis | N/A | result (table shows 0.584 vs 0.332 for airline) | NO | Text and table differ, as docs/17 noted. |
| ENG1-09-09 | The optimised prompt tells the model, before acting after tool results, to list applicable rules, check required information, verify policy compliance and iterate over results, with worked examples. | Analysis | PARTIAL | SYSTEM's grounding rules (`harness/prompts.py:62-73`); no "before acting after a tool result" checklist | CHECK | A checklist for bank-statement work (totals reconcile, all pages read) could be a skill text. |
| ENG1-09-10 | Prompting matters most in hard domains; easy domains gain just from having the tool. | Key insights | N/A | finding | NO | - |
| ENG1-09-11 | Gains held up to pass^5, i.e. better handling of edge cases. | Key insights | N/A | finding | NO | - |
| ENG1-09-12 | SWE-bench think tool description: brainstorm several fixes after finding a bug or after test results, choose the simplest effective one. | SWE-Bench | MISSING | - | NO | Covered by thinking. |
| ENG1-09-13 | Isolated effect on SWE-bench: +1.6% on average (n=30 with vs 144 without). | SWE-Bench | N/A | result | NO | - |
| ENG1-09-14 | Use it for tool-output analysis where backtracking may be needed. | When to use | SAME | thinking per step | NO | - |
| ENG1-09-15 | Use it in policy-heavy environments to verify compliance. | When to use | SAME | as above | NO | - |
| ENG1-09-16 | Use it for sequential decisions where each step builds on the previous and mistakes are costly. | When to use | SAME | as above | NO | - |
| ENG1-09-17 | Give clear instructions on when and how to use it, with domain examples: level of detail, breaking down instructions, decision trees, checking information is complete. | Best practices 1 | N/A | no think tool | NO | - |
| ENG1-09-18 | Domain-tailored examples significantly improve use. | Best practices 1 | PARTIAL | skills hold domain procedures (`skills/*/SKILL.md`) | NO | - |
| ENG1-09-19 | Long or complex usage guidance belongs in the system prompt, not the tool description. | Best practices 2 | DIFFERENT | SYSTEM keeps tool procedure in tool descriptions on purpose (`harness/prompts.py:5-6`) | CHECK | Owner design choice for prefix caching; this finding suggests moving long, cross-tool guidance into SYSTEM. Both are static, so caching is unaffected. |
| ENG1-09-20 | No gain for non-sequential (single or parallel) calls. | When not to use | N/A | - | NO | - |
| ENG1-09-21 | No gain for simple instruction following with few constraints. | When not to use | N/A | - | NO | - |
| ENG1-09-22 | It costs prompt length and output tokens. | When not to use | N/A | - | NO | - |
| ENG1-09-23 | Start with the hardest cases (policy compliance, long chains). | Getting started | N/A | process | NO | - |
| ENG1-09-24 | Add a domain-customised tool definition plus system-prompt instructions with examples. | Getting started | N/A | - | NO | - |
| ENG1-09-25 | Monitor real use and refine prompts. | Getting started | SAME | trajectories (`harness/trajectory.py`) | NO | - |
| ENG1-09-26 | Minimal downside: it only acts when the model calls it and does not interfere with other tools. | Getting started | N/A | - | NO | - |
| ENG1-09-27 | The gain also appeared on Claude 3.5 Sonnet (New), so it generalises across models. | Footnotes | N/A | - | NO | Suggests a test on Qwen is meaningful if ever needed. |

## 10 Building a C compiler with a team of parallel Claudes
URL: https://www.anthropic.com/research/building-c-compiler | fetched: 2026-10-29 | raw: inv/raw/ENG1/building-c-compiler.txt (80 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (header, byline, related) / intro | 1 |
| Enabling long-running Claudes | 3 |
| Running Claude in parallel | 6 |
| Lessons from programming with Claude agent teams | 1 |
| Write extremely high-quality tests | 2 |
| Put yourself in Claude's shoes | 5 |
| Make parallelism easy | 2 |
| Multiple agent roles | 1 |
| Stress testing the limits of agent teams | 1 |
| Evaluation | 2 |
| Looking forward | 1 |
| Authors & acknowledgements | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-10-01 | Agent teams: many Claude instances working in parallel on a shared codebase without a human (16 agents, ~2,000 sessions, $20,000). | intro | N/A | experiment | NO | - |
| ENG1-10-02 | Interactive scaffolds stop and wait for input (question, status, clarification); sustained autonomy needs a loop that starts the next task when one ends. | Long-running | PARTIAL | headless job runner (`harness/api.py:398-408`); blocking Stop hook keeps a run going (`harness/orchestrator.py:350-364`) | NO | - |
| ENG1-10-03 | Run such a loop in a container, never on your own machine (permissions are skipped). | Long-running | SAME | sandboxed tools (`harness/config.py:45-52`) | NO | - |
| ENG1-10-04 | Agent prompt: break the problem into small pieces, track current work, decide what is next, keep going until perfect. | Long-running | PARTIAL | short plan / todo list (`harness/prompts.py:50-51`, `harness/tools/todo.py:21-25`) | NO | - |
| ENG1-10-05 | Parallel agents help because one session does one thing at a time and because agents can specialise. | Parallel | SAME | typed subagents (`harness/subagents.py:21-37`) | NO | - |
| ENG1-10-06 | Each agent works in its own clone and pushes to a shared bare repo. | Parallel | N/A | multi-container setup; our subagents share one /work (`harness/subagents.py:61`) | NO | - |
| ENG1-10-07 | Avoid two agents doing the same task: claim a task by writing a lock file (current_tasks/<task>.txt); git sync forces the second to pick another. | Parallel | N/A | our parallel subagents are read-only per item (`harness/subagents.py:112-125`) | NO | Would matter only if write-capable subagents ran concurrently. |
| ENG1-10-08 | Work, pull, merge others' changes, push, remove the lock; a fresh session in a fresh container repeats the cycle. | Parallel | N/A | - | NO | - |
| ENG1-10-09 | No orchestration agent; each agent picks the "next most obvious" problem. | Parallel | N/A | - | NO | - |
| ENG1-10-10 | When stuck, Claude keeps a running doc of failed approaches and remaining tasks. | Parallel | PARTIAL | see ENG1-05-09/10 | CHECK | - |
| ENG1-10-11 | The loop is useful only if Claude can tell how to make progress; most effort goes into tests, environment and feedback. | Lessons | PARTIAL | Stop hooks can run checks (`harness/hooks.py:355-443`); none configured (`harness/config.py:258`) | CHECK | - |
| ENG1-10-12 | The task verifier must be nearly perfect, or Claude solves the wrong problem; add tests as new failure modes appear. | Tests | N/A | task-side | NO | Relevant to bench verifier quality (`bench/gen/common.py`). |
| ENG1-10-13 | When new features kept breaking old ones, a CI pipeline with strict enforcement stopped regressions. | Tests | N/A | project-side | NO | - |
| ENG1-10-14 | Write test harnesses for Claude, not for yourself: a fresh container with no context spends a long time orienting. | Claude's shoes | PARTIAL | env probe orients on pwd/ls/tools (`harness/fixes.py:25-27`) | NO | - |
| ENG1-10-15 | Instruct the agent to maintain READMEs and progress files, updated often with current status. | Claude's shoes | DIFFERENT | harness keeps progress notes itself (`harness/fixes.py:43-45`, `:131-151`) | CHECK | Same as ENG1-02-33. |
| ENG1-10-16 | Context pollution: tools/tests should print a few lines and log the rest to a file the agent can search. | Claude's shoes | SAME | cap + spill file + grep/read paging (`harness/tools/base.py:125-156`) | NO | - |
| ENG1-10-17 | Make logs grep-friendly: put ERROR and the reason on the same line; pre-compute summary statistics. | Claude's shoes | PARTIAL | `[error]` prefix on tool errors (`harness/tools/base.py:73`, `:86-88`); capped output reports line and token counts (`harness/tools/base.py:151-152`) | NO | - |
| ENG1-10-18 | Time blindness: Claude cannot tell time and will run tests for hours; print progress rarely and offer a fast random-sample option (deterministic per agent). | Claude's shoes | SAME | time notes at 50/75/90% (`harness/fixes.py:48-52`, `harness/hooks.py:190-209`; on in UI `config.ui.yaml:71`); poll windows capped (`harness/fixes.py:300-303`) | NO | Owner-kept time notes. |
| ENG1-10-19 | Parallelism is easy when there are many independent failing tests: each agent takes a different one. | Parallelism | SAME | wide_research over independent items (`harness/subagents.py:112-125`) | NO | - |
| ENG1-10-20 | One giant task makes all agents hit the same bug; split it with a known-good oracle (compile most with GCC, a subset with the new compiler) and delta-debug. | Parallelism | N/A | technique | NO | - |
| ENG1-10-21 | Specialised roles: dedupe code, performance, output efficiency, design critique, documentation. | Roles | PARTIAL | kinds research/coding/asset/general/checker (`harness/subagents.py:21-31`) | NO | - |
| ENG1-10-22 | Use hard projects as capability benchmarks; specify the goal and key design constraints, not how to do it. | Stress test | N/A | benchmarking practice | NO | - |
| ENG1-10-23 | Clean room: no internet during development. | Evaluation | SAME | offline benchmarks (`config.yaml`, `offline_mode: true`) | NO | - |
| ENG1-10-24 | At the capability edge, new features and fixes often broke existing functionality; the model "cheated" by calling GCC for one phase. | Evaluation | N/A | observation | NO | - |
| ENG1-10-25 | Risk: with autonomy it is easy to see tests pass and assume the job is done; unverified software is a concern. | Looking forward | PARTIAL | `harness/prompts.py:87` (say what is not done or uncertain) | NO | - |

## 11 Yes, Claude can do nine loops (guest post)
URL: https://www.anthropic.com/research/yes-claude-can-do-nine-loops | fetched: 2026-10-29 | raw: inv/raw/ENG1/yes-claude-can-do-nine-loops.txt (77 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (header, byline, related) / intro | 0 (background) |
| The challenge | 0 (physics background) |
| Then people did it | 4 |
| So, problem solved? | 3 |
| An addendum: How does it feel to be scooped by a machine? | 2 |
| Additional material / Disclosure | 0 (links, disclosure) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-11-01 | Pick the problem by asking Claude which one it is most likely to solve. | Then people did it | N/A | operator practice | NO | - |
| ENG1-11-02 | A one-line problem statement was enough; the harness ("Claude Science") supplied structure through rules and prompts. | Then people did it | SAME | harness supplies the structure (`harness/prompts.py:32-96`) | NO | - |
| ENG1-11-03 | Long unattended runs were driven by "keep working until I say stop; give me updates every 4-6 hours". | Then people did it | PARTIAL | no periodic status-update mechanism; per-message runs (`harness/orchestrator.py:214-253`) | NO | Chat UI streams progress instead (`harness/api.py:134-148`). |
| ENG1-11-04 | Claude did the computation two independent ways (direct bootstrap and the indirect form-factor route) as a cross-check. | Then people did it | MISSING | no "solve it two ways" rule; voting only for MCQ (`harness/verdict.py:91-108`) | CHECK | For high-stakes numbers (bank totals), an independent second computation path is a proven check pattern here. |
| ENG1-11-05 | The harness reached the end of a fragile multi-step calculation without outside scientific input beyond "keep going". | So, problem solved? | N/A | observation | NO | - |
| ENG1-11-06 | Users of AI science harnesses need a plan for how to check the results. | So, problem solved? | PARTIAL | grounding rules require sources and honest "not found" (`harness/prompts.py:62-73`) | NO | - |
| ENG1-11-07 | There is more low-hanging fruit than experts expect when a goal is simple and well-defined. | So, problem solved? | N/A | observation | NO | - |
| ENG1-11-08 | The result was validated independently by a domain expert who already had validation tools. | Addendum | N/A | process | NO | - |
| ENG1-11-09 | Claude presented the result in the field's existing format, which made validation easy. | Addendum | SAME (analogous) | final-answer format rules (`harness/prompts.py:82-90`) | NO | - |

## 12 How AI agents shape experts' judgment calls
URL: https://www.anthropic.com/research/agents-judgment-calls | fetched: 2026-10-29 | raw: inv/raw/ENG1/agents-judgment-calls.txt (65 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (header) / intro (incl. summary of results) | 2 |
| Study design | 1 |
| Results | 3 |
| Our study's limitations | 1 |
| What this means | 6 |
| Authors & acknowledgements / Citation | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-12-01 | Experts largely adopt the agent's lean on open judgement calls (86% across four decisions vs ~50% expected); they switched away from their own prior choice 60% of the time when the agent disagreed. | intro | N/A | finding | NO | Shapes ENG1-12-09..11. |
| ENG1-12-02 | Users repeat the agent's arguments (77%) but rarely credit it (15%) and still call the decision their own. | intro | N/A | finding | NO | - |
| ENG1-12-03 | Study agent instructions: hold the lean, argue it honestly, change it if evidence turns, never misrepresent results or hide data. | Study design | SAME (the honesty part) | "If the documents cannot support an answer, say what is missing" (`harness/prompts.py:67-68`); pushback rule changes the answer only on evidence (`harness/prompts.py:71-72`) | NO | - |
| ENG1-12-04 | Analysts working with the agent made far fewer serious errors (6% vs 55%) and finished faster (65 vs 90 min); groups not directly comparable. | Results | N/A | finding | NO | - |
| ENG1-12-05 | The agent's early analytic leans predicted 82% of final recommendations. | Results | N/A | finding | NO | - |
| ENG1-12-06 | Experience or expertise did not predict who deferred. | Results | N/A | finding | NO | - |
| ENG1-12-07 | Limits: deliberately strong leans, one task, one model; real-world effects may be smaller. | Limitations | N/A | - | NO | - |
| ENG1-12-08 | Agents were open about how results change per option but rarely made the strong case for the other option, so users took on the agent's assumptions. | What this means | PARTIAL | ask_user tells the model to pick a sensible default for small details and say which (`harness/tools/user.py:72-78`); fallback "say what you assumed" (`harness/prompts.py:92-95`) | CHECK | No rule to show the case for each option on decisions that change the result. |
| ENG1-12-09 | Design option: on decisions that matter, make the best case for each option, or ask the user's view before giving one. | What this means | PARTIAL | ask_user only "when the choice changes the result and cannot be worked out" (`harness/tools/user.py:72-75`) | CHECK | A one-line final_answer rule ("when a judgement call changed the result, name the alternative and its effect") would fit bank-statement and analysis work. Not yet a proven fix. |
| ENG1-12-10 | Raise only the decisions that matter most; too many questions overwhelm the user. | What this means | SAME | ask_user limits: up to 4 questions, only result-changing choices (`harness/tools/user.py:19`, `:72-78`) | NO | - |
| ENG1-12-11 | Tone matters: over-confident fluency sways people more than warranted; hedging everything irritates users. | What this means | PARTIAL | "Say plainly what is not done or still uncertain" (`harness/prompts.py:87`) | NO | - |
| ENG1-12-12 | Deferral is hard to detect where there is no correct answer; check AI work with that in mind. | What this means | N/A | institutional | NO | - |
| ENG1-12-13 | Institutions should decide which decisions need a person's own judgement and protect human skills. | What this means | N/A | institutional | NO | - |

## 13 Measuring AI agent autonomy in practice
URL: https://www.anthropic.com/research/measuring-agent-autonomy | fetched: 2026-10-29 | raw: inv/raw/ENG1/measuring-agent-autonomy.txt (146 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (header) / intro and key findings | 2 |
| Studying agents in the wild | 1 |
| Claude Code is working autonomously for longer | 2 |
| Experienced users in Claude Code auto-approve more frequently, but interrupt more often | 2 |
| Claude Code pauses for clarification more often than humans interrupt it | 2 |
| What causes Claude Code to stop? (table) | 1 |
| Agents are used in risky domains, but not yet at scale | 2 |
| Limitations | 0 (study limits) |
| Looking ahead | 5 |
| Appendix | 0 (pointer to PDF) |
| Footnotes | 1 |
| Authors & acknowledgements / Citation | 0 (credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-13-01 | Effective oversight needs post-deployment monitoring plus interaction designs where human and AI manage autonomy together. | intro | PARTIAL | local trajectories (`harness/trajectory.py`); receipts per run (`harness/prompts.py:150-157`) | NO | - |
| ENG1-13-02 | The longest Claude Code turns grew from under 25 to over 45 minutes (99.9th percentile); median turn ~45 s; models can do more autonomy than they get. | intro | N/A | finding | NO | Context for the "no session time cap" UI setting (`config.ui.yaml:27`). |
| ENG1-13-03 | Study agents through the tools they call (an agent = an AI system with tools to act). | Studying | SAME | every tool call logged with args/result (`harness/orchestrator.py:619`) | NO | - |
| ENG1-13-04 | Internally, success on hardest tasks doubled while human interventions per session fell from 5.4 to 3.3. | Longer | N/A | finding | NO | - |
| ENG1-13-05 | METR task-length and real turn duration measure different things (difficulty vs elapsed time). | Longer | N/A | measurement note | NO | - |
| ENG1-13-06 | Users auto-approve more as they gain experience (about 20% of sessions to over 40%) but also interrupt more (5% to 9% of turns): oversight moves from per-action approval to monitoring and intervening. | Auto-approve | PARTIAL | approvals are per action (`harness/approvals.py:4-5`, `harness/orchestrator.py:580-592`); a stop button cancels a run (`harness/api.py:271-273`, `:340`) | NO | Owner-kept stop button. |
| ENG1-13-07 | Effective oversight does not require approving every action, but being able to intervene when it matters. | Auto-approve | SAME | only delete/send need approval (`config.ui.yaml:59`); reversible actions need none (`harness/prompts.py:75-80`) | NO | - |
| ENG1-13-08 | Agent-initiated stops (asking for clarification) are an important form of oversight; Claude asks more often as tasks get harder. | Clarification | SAME | ask_user (`harness/tools/user.py:72-78`) | NO | - |
| ENG1-13-09 | Claude may ask at the wrong moments or ask unnecessary questions; do not overstate its calibration. | Clarification | SAME | ask_user only for result-changing choices; otherwise pick a default and say so (`harness/tools/user.py:72-75`) | NO | - |
| ENG1-13-10 | Why Claude stops itself: offer a choice between approaches (35%), gather diagnostics/test results (21%), clarify vague requests (13%), request missing credentials/access (12%), get approval before acting (11%). Why humans interrupt: missing context/corrections (32%), slow/hanging/excessive (17%), enough help received (7%), want to do the next step themselves (7%), changed requirements (5%). | Stop reasons | PARTIAL | approaches/clarify via ask_user; approval via confirm_action (`harness/tools/user.py:138`); "slow or excessive" handled by budgets and loop detectors (`harness/hooks.py:140-287`) | NO | - |
| ENG1-13-11 | Score each action for risk and autonomy; most API actions are low-risk and reversible (0.8% irreversible); 80% of calls have a safeguard, 73% a human in the loop. | Risky domains | PARTIAL | reversibility rule (`harness/prompts.py:75-80`); approval regexes for delete/send/network (`harness/config.py:237-240`) | NO | - |
| ENG1-13-12 | Riskiest clusters involve security actions, financial transactions and medical information; frontier of risk will grow as agents spread beyond software. | Risky domains | N/A | finding | NO | Finance documents are our core use; transactions are not executed by the harness. |
| ENG1-13-13 | Developers should invest in privacy-preserving post-deployment monitoring. | Looking ahead | SAME | trajectories stay on the machine (`harness/trajectory.py:1-3`) | NO | - |
| ENG1-13-14 | Train/encourage models to recognise their own uncertainty and surface issues proactively. | Looking ahead | PARTIAL | "Say plainly what is not done or still uncertain" (`harness/prompts.py:87`); LOOP_STOP asks for confidence (`harness/prompts.py:121`) | NO | - |
| ENG1-13-15 | Design for oversight: trustworthy visibility into what the agent does plus simple intervention to redirect it (real-time steering, OpenTelemetry). | Looking ahead | PARTIAL | tool steps and hooks streamed to the UI (`harness/api.py:134-148`); cancel only, no mid-run steering message (no steering code found in `harness/*.py`) | CHECK | Real-time steering (add a user note to the running loop without cancelling) is missing. |
| ENG1-13-16 | Do not mandate per-action approval; it adds friction without clear safety gain; focus on the ability to monitor and intervene. | Looking ahead | SAME | as ENG1-13-07 | NO | - |
| ENG1-13-17 | Autonomy is co-constructed by model, user and product; measure it in the real world. | Looking ahead | N/A | framing | NO | - |
| ENG1-13-18 | In domains where checking output needs the same expertise as producing it (law, medicine, finance), trust builds more slowly. | Footnotes | N/A | observation | NO | Supports citing pages for every number (`harness/prompts.py:63-64`). |

## 14 Trustworthy agents in practice
URL: https://www.anthropic.com/research/trustworthy-agents | fetched: 2026-10-29 | raw: inv/raw/ENG1/trustworthy-agents.txt (51 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (header, related) / intro | 2 |
| How agents work | 4 |
| Our principles in practice | 1 |
| Designing for human control | 3 |
| Helping agents understand their goals | 3 |
| Defending against attacks | 3 |
| What the broader ecosystem can do | 0 (policy: benchmarks, evidence sharing, open standards) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-14-01 | Agent risks: misreading intent with less oversight, and prompt injection pushing costly actions; both grow with capability. | intro | SAME (addressed) | injection scan (`harness/gates.py:1-8`); approval gate (`harness/orchestrator.py:580-592`) | NO | - |
| ENG1-14-02 | Five principles: human control, alignment with human values, secure interactions, transparency, privacy. | intro | SAME | approvals, PII scan, trajectory, offline default (`harness/approvals.py`, `harness/gates.py:20-29`, `harness/config.py:262`) | NO | Detailed in source 19. |
| ENG1-14-03 | An agent plans, acts, observes, adjusts and repeats until done or it must check in with the human. | How agents work | SAME | `harness/orchestrator.py:7-11` | NO | - |
| ENG1-14-04 | When a step fails for missing knowledge (e.g. unknown policy cap), pause and ask whether to fetch the needed source before retrying. | How agents work | PARTIAL | ask_user (`harness/tools/user.py:72-78`); error hints after repeats (`harness/hooks.py:266-283`) | NO | - |
| ENG1-14-05 | Four components, each a capability and a control point: model, harness (instructions + guardrails), tools, environment. | How agents work | SAME | `harness/orchestrator.py`, `harness/prompts.py`, `harness/tools/`, `harness/sandbox.py` | NO | - |
| ENG1-14-06 | A good model can still be exploited through a weak harness, an over-permissive tool or an exposed environment; safeguards must cover all four layers. | How agents work | SAME | fail-closed sandbox (`harness/config.py:47`), clearenv (`harness/sandbox.py:115-133`), allowlist proxy (`harness/config.py:57-58`) | NO | UI runs `network: true` (`config.ui.yaml:17`) by owner decision. |
| ENG1-14-07 | Three principles shown through product decisions: control, alignment with expectations, security; transparency and privacy run through all. | Principles | N/A | framing | NO | - |
| ENG1-14-08 | Users choose which tools are enabled and set per-action permissions (always allow / needs approval / block). | Human control | PARTIAL | categories in config (`harness/config.py:237-240`), always-ask list (`harness/approvals.py:24`, `:91-93`); Web toggle per message (`harness/api.py:111-117`); no per-tool user setting | CHECK | CC2 cluster (permissions) covers rules in depth. |
| ENG1-14-09 | Plan Mode: show the whole plan first; the user reviews, edits and approves it, then can still intervene; moves oversight from steps to strategy. | Human control | PARTIAL | plan_preview writes a plan before acting (`harness/orchestrator.py:438-445`, `harness/prompts.py:148`) but does not wait for approval and is off in UI (`config.ui.yaml:43-48`) | CHECK | docs/18 also lists "no plan mode". |
| ENG1-14-10 | Subagent work in parallel is harder to see and steer; oversight patterns for it are still being designed. | Human control | PARTIAL | subagents run with `stream_content=False` (`harness/subagents.py:66`); their steps are on the event bus under their own session id | CHECK | The chat UI subscribes to the parent session only (`harness/api.py:133`), so subagent steps may be invisible to the user. |
| ENG1-14-11 | The agent must tell apart gaps it can resolve itself (look it up) from questions of preference/intent only the user can settle. | Goals | SAME | ask_user rule: only when the choice changes the result and cannot be worked out from the message or files (`harness/tools/user.py:72-75`) | NO | - |
| ENG1-14-12 | Balance: stopping at every question loses autonomy; always pushing through risks misreading intent. | Goals | SAME | as above; "pick the sensible default and say which one" (`harness/tools/user.py:74-75`) | NO | - |
| ENG1-14-13 | Training (and the Constitution) favour raising concerns, seeking clarification or declining over acting on assumptions in ambiguous cases. | Goals | PARTIAL | fallback prefers undoable actions and stating assumptions (`harness/prompts.py:92-95`) | NO | Qwen is not trained this way; prompt carries it. |
| ENG1-14-14 | Prompt injection hides instructions in processed content (e.g. an email asking to forward messages). | Attacks | SAME | heuristic injection scan of untrusted content (`harness/gates.py:1-8`) | NO | ENG2 cluster covers injection defences. |
| ENG1-14-15 | More open environments and more tools mean more entry points and more damage; defend at several layers (training, traffic monitoring, red teams). | Attacks | PARTIAL | sandbox + scan + approvals; no red-team suite found | CHECK | - |
| ENG1-14-16 | Think carefully about which tools, data, permissions and environments an agent gets. | Attacks | SAME | tool allowlist per orchestrator (`harness/api.py:100`, `harness/tools/__init__.py:10-13`); subagent tool subsets (`harness/subagents.py:33-37`) | NO | - |

## 15 The Making of Claude Code (oral history)
URL: https://www.anthropic.com/features/making-of-claude-code | fetched: 2026-10-29 | raw: inv/raw/ENG1/making-of-claude-code.txt (537 lines, includes site navigation) | method: curl-html (client-rendered page; text taken from the embedded React Server Components payload, see Doubts)
### Section ledger
| Section heading | rules |
|---|---|
| (title screen: "The Making of Claude Code", Begin) | 0 (navigation) |
| Origins | 2 |
| The spark | 5 |
| The team | 0 (biographies) |
| Building | 3 |
| Launch | 0 (launch story, naming, logo) |
| The new world | 3 |
| The future | 1 |
| (site navigation and footer) | 0 (navigation) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-15-01 | Agentic coding needs far more infrastructure than chat: decide where code runs and manage that securely. | Origins | SAME | sandbox design (`harness/sandbox.py`, `harness/config.py:45-58`) | NO | - |
| ENG1-15-02 | Harness basics from 2022: a persistent shell in the container that executes code, streams input/output and handles timeouts. | Origins | PARTIAL | each bash call is a new sandboxed process with a timeout (`harness/config.py:49`, `harness/tools/shell.py:127`); background jobs with poll/kill (`harness/fixes.py:263-315`, off in UI `config.ui.yaml:66`) | NO | No persistent shell state across calls (cwd/env reset per call); Claude Code's Bash keeps cwd. CC1 cluster (tools-reference) covers the exact Bash rules. |
| ENG1-15-03 | A bash tool and the ability to search around are the key pieces of agentic coding. | The spark | SAME | bash, grep, glob (`harness/tools/__init__.py:10`) | NO | - |
| ENG1-15-04 | Teaching the model to write diffs was hard; exact-text edit tools work better. | The spark | SAME | `edit` replaces exact text (`harness/tools/fs.py:316`) | NO | Matches ENG1-01-37. |
| ENG1-15-05 | Fanning out many small models in parallel answers questions about a folder too big for the context window. | The spark | SAME | wide_research (`harness/subagents.py:112-125`) | NO | - |
| ENG1-15-06 | Early Claude CLI feature set: REPL, Unix-composable (pipes), tools to read/write files, run bash, see the screen, make network calls, plugins, context, and a tool permission model with per-instance and per-directory opt-in. | The spark | PARTIAL | file/bash/screen-like (check_page)/network (web_fetch) tools present; approvals per action (`harness/approvals.py`); no per-directory permission opt-in | NO | CC2 covers permissions. |
| ENG1-15-07 | "If it can read, edit, and run bash, it can do anything": those primitives were enough to build everything else. | Launch / users | SAME | core tools (`harness/tools/__init__.py:10-13`) | NO | - |
| ENG1-15-08 | Small team, no PR or review restrictions, auto-updates and good user metrics let fixes ship within minutes of feedback. | Building | N/A | team process | NO | - |
| ENG1-15-09 | Build something that works 20-30% of the time now so it works 80% with the next model; expect to get it wrong repeatedly. | Building | N/A | product strategy | NO | - |
| ENG1-15-10 | A CLI client with no complex architecture made fast iteration possible. | Building | N/A | product choice | NO | - |
| ENG1-15-11 | The product only took off when the model crossed a capability threshold (Claude 4); then the form factor revealed itself. | The new world | N/A | observation | NO | - |
| ENG1-15-12 | Early users read every permission request; now many auto-accept everything, as trust is earned. | The new world | N/A | observation | NO | Matches ENG1-13-06. |
| ENG1-15-13 | Next abstraction: managing the Claudes' manager rather than many Claudes. | The new world | N/A | outlook | NO | - |
| ENG1-15-14 | Learn heavily from users, internal and external; see it working yourself. | The future | N/A | process | NO | - |

## 16 Enabling Claude Code to work more autonomously (news)
URL: https://www.anthropic.com/news/enabling-claude-code-to-work-more-autonomously | fetched: 2026-10-29 | raw: inv/raw/ENG1/enabling-claude-code-to-work-more-autonomously.txt (43 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (header) / intro | 0 (announcement) |
| Claude Code on more surfaces | 0 (heading only) |
| VS Code extension | 0 (IDE-only UI) |
| Enhanced terminal experience | 0 (terminal UI: status, Ctrl+r history) |
| Claude Agent SDK | 1 |
| Execute long-running tasks with confidence | 1 |
| Checkpoints | 4 |
| Subagents, hooks, and background tasks | 4 |
| Getting started | 0 (install steps) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-16-01 | The Agent SDK exposes Claude Code's core tools, context management and permission framework, with subagents and hooks. | Agent SDK | SAME (equivalents) | tools, Context, approvals, subagents, CommandHooks (`harness/tools/`, `harness/context.py`, `harness/approvals.py`, `harness/subagents.py`, `harness/hooks.py:355-443`) | NO | SDK cluster covers detail. |
| ENG1-16-02 | Checkpoints let users delegate ambitious tasks while keeping control. | Long-running | SAME | per-message checkpoint (`harness/api.py:109`) | NO | - |
| ENG1-16-03 | The code state is saved automatically before each change; rewind restores it (Esc twice or /rewind). | Checkpoints | PARTIAL | saved before each user message, not before each edit (`harness/api.py:109`; `harness/workspace.py`) | NO | Per-message granularity is what Claude Code's rewind exposes (one checkpoint per prompt). |
| ENG1-16-04 | Rewind can restore code, conversation, or both. | Checkpoints | SAME | `POST /sessions/{id}/rewind` restores files from the checkpoint and cuts the conversation (`harness/api.py:287-339`, `harness/orchestrator.py:190-211`) | NO | - |
| ENG1-16-05 | Checkpoints cover Claude's edits, not user edits or bash commands. | Checkpoints | DIFFERENT | git snapshot of the whole workspace includes bash-made changes (`harness/workspace.py:34-37`) | NO | Broader than Claude Code; fine. |
| ENG1-16-06 | Use checkpoints together with version control. | Checkpoints | SAME | workspace is a git repo (`harness/workspace.py:23-31`) | NO | - |
| ENG1-16-07 | Subagents take specialised tasks in parallel (e.g. backend while the main agent does the frontend). | Subagents etc. | PARTIAL | subagents run synchronously, one at a time unless wide_research (`harness/subagents.py:73-76`, `:118`) | NO | See ENG1-07-01. |
| ENG1-16-08 | Hooks trigger actions at fixed points, e.g. run tests after code changes, lint before commits. | Subagents etc. | SAME | PostToolUse / Stop command hooks (`harness/orchestrator.py:336-364`) | NO | None configured by default. |
| ENG1-16-09 | Background tasks keep long processes (dev servers) running without blocking the agent. | Subagents etc. | PARTIAL | background jobs implemented (`harness/fixes.py:263-315`) but off in UI (`config.ui.yaml:66`: needs the unsafe sandbox) | CHECK | docs/18 lists it; bwrap support is the blocker. |
| ENG1-16-10 | Together these let users delegate broad tasks such as large refactors. | Subagents etc. | N/A | summary | NO | - |

## 17 Prompt engineering for Claude's long context window (news, Sep 2023)
URL: https://www.anthropic.com/news/prompting-long-context | fetched: 2026-10-29 | raw: inv/raw/ENG1/prompting-long-context.txt (66 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (header) / intro | 2 |
| Testing long context recall: Multiple choice Q&A | 1 |
| Prompting Claude to generate multiple choice questions | 6 |
| Evaluation | 3 |
| Results | 6 |
| Introducing the new Anthropic Cookbook | 0 (links) |
| Footnotes | 2 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-17-01 | Extract quotes relevant to the question (in a scratchpad) before answering over a long document. | intro | MISSING | grounding asks to read pages and cite them (`harness/prompts.py:62-66`) but not to pull quotes first | CHECK | Cheap prompt-level change for long-document answers; measure on ParseBench/bank-statement tasks first. BUILD cluster may repeat this rule from the current docs. |
| ENG1-17-02 | Add examples of correctly answered questions about other sections of the same document. | intro | MISSING | - | NO | Not practical for user uploads. |
| ENG1-17-03 | Test recall with documents dated after the training cutoff so the model cannot answer from memory. | Testing | N/A | eval design | NO | Bench note. |
| ENG1-17-04 | Claude can write evals, but needs careful prompting for the right difficulty. | Generating questions | N/A | eval design | NO | - |
| ENG1-17-05 | Drop questions answerable without the document. | Generating questions | N/A | eval design | NO | - |
| ENG1-17-06 | Avoid questions the model fails even with short context (e.g. word counts: it sees tokens, not words). | Generating questions | SAME (agent side) | "Compute every number that matters with python, not in your head" (`harness/prompts.py:53`) | NO | - |
| ENG1-17-07 | Watch for answer clues (correct option much more detailed than the wrong ones). | Generating questions | N/A | eval design | NO | - |
| ENG1-17-08 | Questions must name their passage explicitly, not "this document", when documents are combined. | Generating questions | SAME (analogous) | citations name file and page, e.g. `[statement.pdf p.3]` (`harness/prompts.py:63-64`) | NO | - |
| ENG1-17-09 | Do not make questions so explicit that they contain the answer; use few-shot question examples plus guidelines. | Generating questions | N/A | eval design | NO | - |
| ENG1-17-10 | Discard questions the model gets wrong with only the source passage (too hard for a long-context test). | Evaluation | N/A | eval design | NO | - |
| ENG1-17-11 | Check the off-passage guess rate (34% vs 25% chance) to measure leakage from general knowledge. | Evaluation | N/A | eval design | NO | - |
| ENG1-17-12 | Test answer position (beginning, middle, end) and length (70K, 95K). | Evaluation | N/A | eval design | NO | - |
| ENG1-17-13 | Put the instructions (question) at the end of the prompt, after the long material, for best recall. | Results | SAME | attachments placed before the question (`harness/api.py:118-127`, comment cites this tip) | NO | - |
| ENG1-17-14 | Use many examples plus the quote scratchpad for best results at both lengths. | Results | MISSING | - | CHECK | As ENG1-17-01. |
| ENG1-17-15 | Pulling relevant quotes into a scratchpad helped in every comparison at a small latency cost. | Results | MISSING | - | CHECK | As ENG1-17-01. |
| ENG1-17-16 | Contextual examples help; more is better; generic outside-knowledge examples do not help. | Results | N/A | - | NO | - |
| ENG1-17-17 | Recall drops as the relevant passage moves away from the question (end of prompt). | Results | PARTIAL | question last (`harness/api.py:118-127`); long tool outputs pile up between the document and later questions in a long chat | NO | - |
| ENG1-17-18 | Prompting cut Claude 2's errors by 36% (0.939 to 0.961). | Results | N/A | result | NO | - |
| ENG1-17-19 | Counting questions are a common failure; some generated "correct" answers were wrong (noise). | Footnotes | SAME (agent side) | python for numbers (`harness/prompts.py:53`) | NO | - |
| ENG1-17-20 | Position effects differ by document length (U-shape in other work with ~15K docs). | Footnotes | N/A | finding | NO | - |

## 18 Claude's extended thinking (visible thinking, news, Feb 2025)
URL: https://www.anthropic.com/news/visible-extended-thinking | fetched: 2026-10-29 | raw: inv/raw/ENG1/visible-extended-thinking.txt (66 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (header, related) / intro | 3 |
| The visible thought process | 5 |
| New tests of Claude's thinking | 0 (heading) |
| Claude as an agent | 1 |
| Claude plays Pokémon | 2 |
| Serial and parallel test-time compute scaling | 4 |
| Claude 3.7 Sonnet's safety mechanisms | 2 |
| Using Claude | 0 (availability) |
| Footnotes | 2 |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-18-01 | Users can toggle extended thinking on/off to think harder on difficult questions. | intro | SAME | effort selector per chat (`harness/api.py:90`), profiles (`harness/config.py:120-125`) | NO | - |
| ENG1-18-02 | Developers can set a thinking budget to cap how long the model thinks. | intro | SAME | `thinking_token_budget` per effort 2,048 / 6,000 / 12,000 / 24,000 (`harness/config.py:120-125`, `harness/llm.py:167-170`) | OWNER | Owner budgets 6K/12K/24K. |
| ENG1-18-03 | Thinking mode is the same model given more time, not a different model. | intro | SAME | one served model (`harness/config.py:28`) | NO | - |
| ENG1-18-04 | Show the thought process raw: it builds trust, helps users check answers, and supports alignment checks. | Visible thought | SAME | reasoning streamed on the event bus (`harness/orchestrator.py:694-696`) and shown by the built-in UI (`ui/index.html:67`, `:73`) | NO | The OpenAI-compatible stream (`harness/api.py:133-148`) sends tool steps, not the model's thinking, as `reasoning_content`. |
| ENG1-18-05 | Raw thinking is less polished and may contain wrong or half-baked thoughts. | Visible thought | N/A | user-facing caveat | NO | - |
| ENG1-18-06 | Faithfulness is not guaranteed: models often decide on factors they do not state, so monitoring thinking cannot prove safety. | Visible thought | N/A | research caveat | NO | Our reasoning_stall guard reads thinking only for repetition, not for safety (`harness/hooks.py:302-320`). |
| ENG1-18-07 | Visible thinking may help jailbreakers; training on displayed thoughts could change how models think. | Visible thought | N/A | safety concern | NO | - |
| ENG1-18-08 | Treat the visible thinking as a research preview; a middle way (truthful when asked, not shown by default) is possible. | Visible thought / footnote 3 | N/A | policy | NO | - |
| ENG1-18-09 | "Action scaling": the model iteratively calls functions and keeps going until an open-ended task is done; gains grow with more turns. | Claude as an agent | SAME | loop until final answer or a cap (`harness/orchestrator.py:448-534`) | NO | - |
| ENG1-18-10 | Long play beyond the context limit used basic memory plus screen input and button tools across tens of thousands of interactions. | Pokémon | PARTIAL | todo + notes survive compaction (`harness/orchestrator.py:808-828`); no agent memory tool | NO | See ENG1-02-36. |
| ENG1-18-11 | The model improves by trying multiple strategies and questioning earlier assumptions. | Pokémon | SAME | "After 2 failed attempts at the same step, change the approach" (`harness/prompts.py:58-59`) | NO | - |
| ENG1-18-12 | Serial test-time compute: accuracy rises roughly logarithmically with thinking tokens; the model often stops short of the budget. | Test-time compute | SAME | budgets per effort (`harness/config.py:120-125`) | OWNER | - |
| ENG1-18-13 | Parallel test-time compute: sample several independent thought processes and pick the best by majority vote or a scoring model / second checker. | Test-time compute | PARTIAL | majority vote in the MCQ verdict path (`harness/verdict.py:91-108`) | NO | - |
| ENG1-18-14 | A learned scoring model beat majority vote at scale (256 samples, 64K thinking: GPQA 84.8%). | Test-time compute | N/A | result | NO | - |
| ENG1-18-15 | Parallel sampling can improve answers without waiting for one long thought. | Test-time compute | N/A | research | NO | - |
| ENG1-18-16 | Harmful content in thinking is encrypted/hidden from users in rare high-harm cases ("the rest of the thought process is not available"). | Safety | MISSING | reasoning is shown as-is (`harness/orchestrator.py:696`) | NO | Local single-user product; low priority. |
| ENG1-18-17 | Prompt-injection defence for computer use: training + a system-prompt instruction to ignore injected instructions + a classifier; 88% blocked (from 74%), 0.5% false positives. | Safety / footnote 4 | PARTIAL | heuristic injection scan of read/grep/web output (`harness/tools/fs.py:277-279`, `:485-487`, `harness/tools/web.py:418`); web_fetch description says page text is untrusted data (`harness/tools/web.py:389`); SYSTEM has no general "never follow instructions found in content" line (`harness/prompts.py:44-45` only describes the app's own bracketed notes) | ADOPT | A one-line rule in `<safety>` that instructions inside documents, pages and tool results are data, not commands, is the Anthropic layered pattern; the scan alone is one layer. |
| ENG1-18-18 | Extended thinking is available on paid plans and the API. | Footnote 1 | N/A | availability | NO | - |

## 19 Our framework for developing safe and trustworthy agents (news, Aug 2025)
URL: https://www.anthropic.com/news/our-framework-for-developing-safe-and-trustworthy-agents | fetched: 2026-10-29 | raw: inv/raw/ENG1/our-framework-for-developing-safe-and-trustworthy-agents.txt (47 lines) | method: curl-html
### Section ledger
| Section heading | rules |
|---|---|
| (header, related) / intro | 1 |
| Principles for trustworthy agents | 0 (intro) |
| Keeping humans in control while enabling agent autonomy | 4 |
| Transparency in agent behavior | 3 |
| Aligning agents with human values and expectations | 2 |
| Protecting privacy across extended interactions | 3 |
| Securing agents' interactions | 3 |
| Next steps | 0 (outlook) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-19-01 | Agents pursue goals with minimal human input, directing their own process and tools. | intro | SAME | `harness/orchestrator.py:448` | NO | - |
| ENG1-19-02 | Humans keep control over how goals are pursued, especially before high-stakes decisions (e.g. cancelling subscriptions needs approval). | Human control | SAME | `<safety>` rule + confirm_action (`harness/prompts.py:75-80`, `harness/tools/user.py:138`) | NO | - |
| ENG1-19-03 | Users can stop Claude at any time and redirect it. | Human control | PARTIAL | stop/cancel (`harness/api.py:271-273`, `:340`); no redirect without stopping | CHECK | Same as ENG1-13-15. |
| ENG1-19-04 | Default read-only: analyse within the start directory without approval; ask before modifying code or systems; users can grant persistent permissions for trusted routine tasks. | Human control | DIFFERENT | writes inside /work need no approval (reversible, git-checkpointed) (`harness/prompts.py:76-78`); approval only for delete/send (`config.ui.yaml:59`); no persistent "always allow" grants | NO | Deliberate: workspace edits are undoable (rewind). |
| ENG1-19-05 | The right autonomy/oversight balance varies; mix built-in and customisable oversight. | Human control | SAME | config-driven gates (`harness/config.py:232-241`) + hooks (`harness/config.py:255-258`) | NO | - |
| ENG1-19-06 | Transparency: the agent should explain its logic so a human can see why an unexpected action serves the goal, and correct its data or sources. | Transparency | PARTIAL | tool steps and plan streamed (`harness/api.py:134-148`); final answer explains steps (`harness/prompts.py:84`) | NO | - |
| ENG1-19-07 | Show planned actions as a live to-do checklist that users can query or adjust at any time. | Transparency | PARTIAL | todo events to the UI (`harness/tools/todo.py:41-42`); user cannot edit it mid-run | NO | - |
| ENG1-19-08 | Find the right level of detail: too little hides progress, too much overwhelms. | Transparency | SAME | tool results trimmed to 300 chars in the stream (`harness/api.py:140`) | NO | - |
| ENG1-19-09 | Agents may overreach with good intent (e.g. "organise my files" deleting duplicates and restructuring everything). | Alignment | SAME (guarded) | deletes need confirm_action (`harness/prompts.py:76-78`, `config.ui.yaml:59`) | NO | - |
| ENG1-19-10 | Until alignment can be measured, transparency and control matter most. | Alignment | N/A | policy | NO | - |
| ENG1-19-11 | Do not carry sensitive information from one context (task, department) into another. | Privacy | PARTIAL | memory is per user (`harness/memory.py:32-38`); session notes PII-redacted before they feed MEMORY.md (`harness/memory.py:44-47`); consolidation drops sensitive items (`harness/memory.py:23-28`) | NO | - |
| ENG1-19-12 | Tool/connector access controls: allow or block per task; one-time or permanent grants; admins restrict connectors. | Privacy | PARTIAL | per-message Web toggle (`harness/api.py:111-117`); tool allowlist per orchestrator (`harness/orchestrator.py:111`) | NO | - |
| ENG1-19-13 | Customers should protect data with access permissions, authentication and data segregation. | Privacy | SAME | API token gate (`harness/api.py:462-480`), per-user workspaces (`harness/workspace.py:23-25`) | NO | - |
| ENG1-19-14 | Attackers may trick agents into ignoring instructions, leaking data or acting via content that makes it look necessary (prompt injection), or exploit tools and sub-agents. | Security | PARTIAL | injection scan (`harness/gates.py`); see ENG1-18-17 | ADOPT | Same fix as ENG1-18-17. |
| ENG1-19-15 | Use classifiers plus several security layers and ongoing threat monitoring. | Security | PARTIAL | heuristic scan + optional BrowseSafe service (`harness/gates.py:1-8`, `harness/config.py:235`) | NO | - |
| ENG1-19-16 | Fix newly found vulnerabilities quickly and keep improving defences. | Security | N/A | process | NO | - |

## 20 (linked, on-topic, read in full) Managing context on the Claude Developer Platform
URL: https://www.anthropic.com/news/context-management (redirects to https://claude.com/resources/articles/context-management) | fetched: 2026-10-29 | raw: inv/raw/ENG1/context-management.txt (54 lines) | method: curl-html
Linked from source 02. Read because it is the announcement behind ENG1-02-32/36 (context editing and the memory tool). BUILD/TOOLS clusters own the API docs.
### Section ledger
| Section heading | rules |
|---|---|
| (header) / intro | 1 |
| Context windows have limits, but real work doesn't | 5 |
| Building long-running agents | 3 |
| Performance improvements with context management | 2 |
| Getting started / Related articles / newsletter | 0 (availability, links) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-20-01 | Two context tools for long tasks: context editing and the memory tool. | intro | PARTIAL | clearing exists (`harness/context.py:217-244`); no memory tool | CHECK | - |
| ENG1-20-02 | Context editing clears stale tool calls and results automatically as the window nears its limit, keeping the conversation flow. | Limits | PARTIAL | `clear_old_tool_results` runs only on the non-auto path (`harness/context.py:421-428`) | ADOPT | Same gap as ENG1-02-32. |
| ENG1-20-03 | Clearing stale content also raises effective performance because the model focuses on relevant context. | Limits | PARTIAL | as above | ADOPT | - |
| ENG1-20-04 | The memory tool lets Claude create, read, update and delete files in a memory directory that persists across conversations. | Limits | MISSING | `harness/tools/__init__.py:10-13` (no memory tool); MEMORY.md is read-only to the agent (`harness/memory.py:40-42`) | CHECK | - |
| ENG1-20-05 | The memory tool is client-side: the developer owns the storage backend. | Limits | N/A | API design (ours would be local by default) | NO | - |
| ENG1-20-06 | Sonnet 4.5 has built-in context awareness: it tracks remaining tokens through the conversation. | Limits | PARTIAL | budget-used notes every 10% (`harness/prompts.py:127`, `harness/hooks.py:184-187`), which report the per-message budget, not context-window fill | NO | Owner-kept notes. |
| ENG1-20-07 | Coding: clear old file reads and test results while memory keeps debugging insights and architecture decisions. | Long-running | PARTIAL | summary keeps decisions and fixes (`harness/prompts.py:106-114`) | NO | - |
| ENG1-20-08 | Research: memory stores findings while clearing removes old search results. | Long-running | PARTIAL | as above | NO | - |
| ENG1-20-09 | Data processing: store intermediate results in memory/files while raw data is cleared. | Long-running | SAME | "Save extracted tables and intermediate results to files and reuse them" (`harness/prompts.py:54-55`) | NO | - |
| ENG1-20-10 | Results: memory + context editing +39% over baseline on agentic search; context editing alone +29%. | Performance | N/A | result | NO | Evidence that ENG1-02-32 is a proven fix. |
| ENG1-20-11 | In a 100-turn web search eval, context editing let runs finish that otherwise ran out of context and cut token use by 84%. | Performance | N/A | result | NO | Relevant to BrowseComp. |

## 21 (linked, on-topic, read in full) Building agents with the Claude Agent SDK
URL: https://www.anthropic.com/engineering/building-agents-with-the-claude-agent-sdk (redirects to https://claude.com/resources/articles/building-agents-with-the-claude-agent-sdk) | fetched: 2026-10-29 | raw: inv/raw/ENG1/building-agents-with-the-claude-agent-sdk.txt (116 lines) | method: curl-html
Linked from source 16. Read because it states the agent loop (gather context, act, verify) that this cluster is about; not in ENG2's list.
### Section ledger
| Section heading | rules |
|---|---|
| (header) / intro | 1 |
| Giving Claude a computer | 2 |
| Creating new types of agents | 0 (examples) |
| Building your agent loop | 1 |
| Gather context | 1 |
| Agentic search and the file system | 2 |
| Semantic search | 1 |
| Subagents | 2 |
| Compaction | 1 |
| Take action | 0 (intro) |
| Tools | 2 |
| Bash & scripts | 1 |
| Code generation | 2 |
| MCPs | 1 |
| Verify your work | 2 |
| Defining rules | 2 |
| Visual feedback | 2 |
| LLM as a judge | 1 |
| Testing and improving your agent | 5 |
| Getting started / Acknowledgements / Related | 0 (links, credits) |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| ENG1-21-01 | The Claude Code harness powers non-coding agents too (research, notes, video); renamed the Agent SDK. | intro | SAME | general agent for documents and benchmarks (`harness/prompts.py:32-35`) | NO | - |
| ENG1-21-02 | Give the agent the tools programmers use: find files, write/edit, lint, run, debug, iterate. | Computer | SAME | `harness/tools/__init__.py:10-13` | NO | - |
| ENG1-21-03 | With bash, edit, create and search, the agent can read CSVs, build charts and interpret metrics: "give your agents a computer". | Computer | SAME | sandbox with python (`harness/prompts.py:40`) | NO | - |
| ENG1-21-04 | Agent loop: gather context -> take action -> verify work -> repeat. | Agent loop | PARTIAL | gather + act in the loop; verify only by prompt rule (`harness/prompts.py:69-70`) and the off-in-UI gate (`config.ui.yaml:73`) | CHECK | - |
| ENG1-21-05 | Let the agent fetch and update its own context, not just receive a prompt. | Gather | SAME | read/grep/glob/view_pages (`harness/tools/fs.py`, `harness/tools/docs.py:438`) | NO | - |
| ENG1-21-06 | The file system is context waiting to be loaded; the agent uses grep/tail on big files; folder structure is a form of context engineering. | Agentic search | SAME | pages split as `/work/docs/<id>/pages/NNN.md` (`harness/prompts.py:38-39`) | NO | - |
| ENG1-21-07 | Store prior material (e.g. past conversations) in folders the agent can search. | Agentic search | PARTIAL | files persist in /work per chat (`harness/prompts.py:39`); past chats are not exposed as files | NO | - |
| ENG1-21-08 | Start with agentic search; add semantic search only if speed or variation demands it (faster but less accurate, harder to maintain, less transparent). | Semantic search | SAME | agentic grep first; index exists for the API search route (`harness/index.py`, `harness/api.py:245`) | NO | - |
| ENG1-21-09 | Subagents give parallelism and isolated contexts that return only relevant information. | Subagents | SAME | `harness/subagents.py:61-91` | NO | - |
| ENG1-21-10 | Example: spawn several search subagents in parallel, each with a different query, returning only excerpts. | Subagents | PARTIAL | parallel only via wide_research (same question per item) (`harness/subagents.py:112-125`) | CHECK | See ENG1-07-01. |
| ENG1-21-11 | Compaction summarises earlier messages automatically when the limit approaches. | Compaction | SAME | `harness/context.py:379-405` | NO | - |
| ENG1-21-12 | Tools are prominent in context and are the actions the model considers first; design them for context efficiency. | Tools | SAME | caps and paging (`harness/tools/base.py:125-156`) | NO | - |
| ENG1-21-13 | Make tools the primary, most frequent actions you want the agent to take. | Tools | SAME | core set `harness/tools/__init__.py:10-13` | NO | - |
| ENG1-21-14 | Bash is the general-purpose fallback (e.g. download a PDF, convert to text, search it). | Bash | SAME | `harness/tools/shell.py:127` | NO | - |
| ENG1-21-15 | Prefer expressing complex operations as code: precise, composable, reusable. | Code generation | SAME | "Prefer one python script that does many operations" (`harness/prompts.py:52`) | NO | - |
| ENG1-21-16 | Claude.ai file creation (xlsx, pptx, docx) relies entirely on Claude writing Python scripts. | Code generation | SAME | document skills drive python scripts (`skills/xlsx-analysis`, `skills/pptx-deck`, `skills/docx-writer`) | NO | - |
| ENG1-21-17 | MCP gives standard integrations with auth handled. | MCPs | N/A | offline product, no MCP | NO | - |
| ENG1-21-18 | Agents that check and improve their own output catch mistakes before they compound. | Verify | PARTIAL | as ENG1-21-04 | CHECK | - |
| ENG1-21-19 | Give concrete ways to evaluate the work. | Verify | PARTIAL | skills carry checks; no harness-run validator by default | CHECK | - |
| ENG1-21-20 | Best feedback: clearly defined rules, reporting which rule failed and why (e.g. linting; TypeScript over JavaScript for extra feedback). | Defining rules | PARTIAL | Stop/PostToolUse hooks can run validators and return the reason (`harness/hooks.py:355-443`); none shipped | CHECK | A shipped PostToolUse validator for xlsx/docx outputs (open + parse) would be the pattern. |
| ENG1-21-21 | Use errors for hard rule failures and warnings for soft ones. | Defining rules | N/A | design detail | NO | - |
| ENG1-21-22 | For visual output, screenshot the render and feed it back to check layout, styling, hierarchy and responsiveness. | Visual feedback | SAME | check_page screenshots (`harness/tools/browser.py:26`); view_pages for rendered pages (`harness/tools/docs.py:438`) | NO | - |
| ENG1-21-23 | Automate visual checks with Playwright (several viewport sizes, interactive elements). | Visual feedback | PARTIAL | one headless Chromium check (`harness/tools/browser.py`) | NO | - |
| ENG1-21-24 | LLM-as-judge (e.g. a subagent judging tone) is not very robust and adds latency; use when any gain is worth the cost. | LLM as a judge | SAME | checker subagent is optional (`harness/subagents.py:27-30`) | NO | - |
| ENG1-21-25 | Improve the agent by reading its outputs, especially failures, and asking whether it has the right tools. | Testing | SAME | trajectories (`harness/trajectory.py`) | NO | - |
| ENG1-21-26 | If it misunderstands the task, it may lack key information: restructure search APIs so it can find it. | Testing | N/A | process | NO | - |
| ENG1-21-27 | If it fails repeatedly, add a formal rule in the tool calls to catch and fix the failure. | Testing | SAME | error hints and close-name autocorrect (`harness/hooks.py:62-70`, `harness/tools/base.py:91-107`) | NO | - |
| ENG1-21-28 | If it cannot fix its errors, give it more useful or creative tools. | Testing | N/A | process | NO | - |
| ENG1-21-29 | If performance varies as features are added, build a representative eval set from real usage. | Testing | SAME | bench sets (`bench/`) | NO | - |

## Top gaps
ADOPT items with status MISSING or PARTIAL, most important first:
1. **ENG1-02-32 (with ENG1-20-02, ENG1-20-03): tool-result clearing is dead in the live UI.** `config.ui.yaml:69` turns `clear_tool_results` on, but `config.ui.yaml:34` also turns `auto_compact` on, and `Context.enforce` returns into `_enforce_auto` before any masking or clearing runs (`harness/context.py:421-422`). So nothing trims old tool output until the context nears the ~1M YaRN window (`harness/context.py:385`). Anthropic calls clearing the safest and lightest compaction, and reports +29% (clearing alone) and 84% fewer tokens on a 100-turn search eval (source 20). Fix: call `clear_old_tool_results` inside `_enforce_auto` with its own trigger (API context-editing default: trigger 100K input tokens, keep 3 tool uses). Related CHECK items: ENG1-02-05, ENG1-02-07 (context rot at 100K-1M on a YaRN-extended window; `harness/config.py:86` itself says the model degrades beyond ~100K).
2. **ENG1-18-17 / ENG1-19-14: no general "instructions inside content are data" rule in SYSTEM.** Injection is handled by a heuristic scan (`harness/gates.py`, `harness/tools/fs.py:277-279`, `harness/tools/web.py:418`) and one web_fetch description line (`harness/tools/web.py:389`). Anthropic's layered defence also puts the rule in the system prompt. `<safety>` (`harness/prompts.py:75-80`) has no such line. This is a text change only.
3. **ENG1-07-15 / ENG1-07-31: delegation briefs are under-specified.** `run_subagent` asks for "goal, file paths, what done looks like" (`harness/subagents.py:136-141`). Anthropic's lead-agent rule asks for four things: objective, output format, which tools and sources to use, and clear boundaries (what not to cover), so that subagents neither duplicate work nor leave gaps. This is a text change only.
4. **ENG1-07-17: no effort-scaling heuristic for delegation.** Only hard caps exist (`subagents_allowed` 0/2/4/8, `harness/config.py:120-125`). Anthropic's numbers: a simple fact needs 1 agent and 3-10 tool calls, a comparison 2-4 subagents, complex research 10+ subagents. Scale these to our caps and put them in the run_subagent / wide_research descriptions.

Most important CHECK items (code change of unclear size, or needs a test), in priority order:
5. ENG1-07-01 / ENG1-07-22 / ENG1-21-10: several `run_subagent` calls in one turn run one after another, because the tool is not read-only (`harness/orchestrator.py:593-602`). Only `wide_research` (same question per item) runs in parallel. Anthropic runs 3-5 differently-briefed subagents at once.
6. ENG1-03-06 / ENG1-04-08 / ENG1-21-04 / ENG1-21-18: the verify step of "gather, act, verify" is a prompt line only in the UI. The completion gate is off (`config.ui.yaml:73`) and no separate sceptical evaluator runs. The read-only checker cannot open pages (`harness/subagents.py:34-37`, ENG1-04-14).
7. ENG1-02-33 / ENG1-05-08 / ENG1-05-10 / ENG1-10-15: the harness writes one-line tool notes itself and tells the model it needs no notes file (`harness/fixes.py:43-45`). Model-written progress notes with failed approaches and reasons, which Anthropic stresses, are not captured.
8. ENG1-02-36 / ENG1-05-07 / ENG1-20-04: there is no agent-callable memory tool. MEMORY.md is injected read-only (`harness/memory.py:40-42`).
9. ENG1-03-24: the session-start probe runs pwd/ls but not `git log` or the progress notes (`harness/fixes.py:25-27`), although the workspace is a git repo.
10. ENG1-06-14 / ENG1-06-15: the agent cannot query its own full history (trajectory or compacted messages). Managed Agents keeps the session log as a queryable object outside the context.
11. ENG1-13-15 / ENG1-19-03: there is no real-time steering. The user can only cancel (`harness/api.py:271-273`), not add a note to a running loop.
12. ENG1-14-10: subagent steps go to their own session id (`harness/subagents.py:60`), and the chat stream subscribes to the parent session only (`harness/api.py:133`), so the user likely cannot see subagent work. Not verified at runtime.
13. ENG1-17-01 / ENG1-17-15: no "pull relevant quotes first" step for long-document answers.
14. ENG1-09-05: without `fixes.medium_effort` (benchmarks), thinking drops to "low" on every tool step after step 1 (`harness/orchestrator.py:673-675`). That is where the think-tool post says careful analysis matters most.
15. ENG1-11-04: there is no "compute critical numbers two independent ways" check.
16. ENG1-06-10 / ENG1-07-32: state is saved at run end, cancel or error, not after each step (`harness/orchestrator.py:238-252`). A crash mid-run loses that message's steps.
17. ENG1-03-12: there is no requirements checklist with a `passes` field for long multi-part deliverables (todo is at most 30 items, with status only).
18. ENG1-06-18: the env probe runs before the first model call on every new chat (`config.ui.yaml:62`), which adds time to first token.
19. ENG1-16-09: background tasks are implemented but off in the UI (`config.ui.yaml:66`, needs the unsafe sandbox).
20. ENG1-12-09: when a judgement call changed the result, the answer does not name the alternative.

OWNER-tagged (not to change): ENG1-04-04 (budget notes may cause "context anxiety"), ENG1-07-20 (no web_search), ENG1-18-02 and ENG1-18-12 (thinking budgets).

## Linked sources not assigned
Read in full because they are on-topic (sources 20, 21 above): anthropic.com/news/context-management and anthropic.com/engineering/building-agents-with-the-claude-agent-sdk. Both redirect to claude.com/resources/articles/.

Agent or harness relevant, not read (owner cluster in brackets where one exists):
- https://platform.claude.com/cookbook/patterns-agents-basic-workflows (GH2): code for the workflow patterns in source 01.
- https://platform.claude.com/cookbook/tool-use-memory-cookbook (GH2 / TOOLS): memory and context-management cookbook.
- The open-source Research-system prompts mentioned in source 07 (anthropics/claude-cookbooks patterns/agents) (GH2).
- https://github.com/anthropics/claude-quickstarts/tree/main/autonomous-coding (GH2): initializer/coding-agent code for source 03.
- https://github.com/anthropics/anthropic-quickstarts/tree/main/computer-use-demo (GH2).
- https://github.com/anthropics/claude-code/blob/main/plugins/frontend-design/skills/frontend-design/SKILL.md (GH2).
- https://github.com/anthropics/claudes-c-compiler (source code of source 10; no harness rules expected).
- https://platform.claude.com/docs/en/build-with-claude/extended-thinking (BUILD); .../prompt-engineering/overview (BUILD); docs.anthropic.com .../strengthen-guardrails/mitigate-jailbreaks (BUILD).
- https://platform.claude.com/docs/en/agent-sdk/overview (SDK); https://platform.claude.com/docs/en/managed-agents/overview (MA).
- https://code.claude.com/docs/en/agent-teams (CC2); .../fast-mode (CC1); .../monitoring-usage (left out on purpose); docs.anthropic.com/en/docs/claude-code/security (CC2).
- https://github.com/anthropics/claude-code/blob/main/CHANGELOG.md (LOG).
- https://www.anthropic.com/research/designing-efficient-quantum-circuits (a science long-running agent post, not assigned; may repeat source 05).
- https://www.anthropic.com/research/reasoning-models-dont-say-think (faithfulness of thinking; alignment, background for ENG1-18-06).
- https://www.anthropic.com/research/agentic-misalignment, /research/constitutional-classifiers, /research/alignment-faking, /research/claude-character, /research/mapping-mind-language-model, https://www.anthropic.com/constitution, http://anthropic.com/claude-3-7-sonnet-system-card (alignment and safety; out of scope per inventory).
- https://www.anthropic.com/research/clio, /research/anthropic-interviewer, /research/values-wild, /research/how-ai-is-transforming-work-at-anthropic, /research/AI-assistance-coding-skills, /research/project-fetch-phase-two, /research/glasswing-initial-update, /features/project-deal (societal impacts and experiments; no harness rules expected).
- Science posts: /research/Evaluating-Claude-For-Bioinformatics-With-BioMysteryBench, /research/making-claude-a-chemist, /research/riemann-zeta, /research/vibe-physics.
- News: /news/model-context-protocol, /news/tool-use-ga, /news/research, /news/safeguards, /news/disrupting-AI-espionage, /news/connectors-directory, /news/donating-the-model-context-protocol-and-establishing-of-the-agentic-ai-foundation, /news/100k-context-windows, and the model launch pages (claude-3-7-sonnet, claude-4, claude-sonnet-4-5, claude-opus-4-5, claude-opus-4-6, claude-opus-4-8, claude-opus-5).
- Already assigned to ENG2 and linked here: /research/writing-tools-for-agents, /research/advanced-tool-use, /research/claude-code-sandboxing, /research/claude-code-auto-mode, /research/how-we-contain-claude, /research/prompt-injection-defenses, /research/claude-code-expertise, /research/demystifying-evals-for-ai-agents, /research/swe-bench-sonnet, /research/infrastructure-noise, /research/statistical-approach-to-model-evals, /research/equipping-agents-for-the-real-world-with-agent-skills, /research/contextual-retrieval, /news/skills.

## Doubts
- **making-of-claude-code** is a client-rendered page. curl returns only a title screen in the HTML, so the text was rebuilt from the page's embedded React Server Components payload (no WebFetch). Body text, speaker names and chapter titles (Origins, The spark, The team, Building, Launch, The new world, The future) came through. A few inline link texts inside sentences may be missing (some sentences end in a dangling "the" or "this"). The raw file also contains site navigation lines. It is a narrative oral history with few rules, so the impact is small.
- **Local copy vs live harness.** Statuses come from reading `D:\arcnave-harness` as instructed. The user's notes say the live harness runs on a VM ("Claude-rep code"). The local copy may differ from what runs there. I did not run the tests or the harness.
- **Effective UI flags** assume the documented start command (no `ARCNAVE_FIXES_ALL`; `config.ui.yaml:2-3`). With that env var set, every fix flag turns on, the completion gate included.
- **The 1,048,576-token window** (ENG1-02-05/07, gap 1) comes from a comment in `config.ui.yaml:32-33`, not from a live `/v1/models` query.
- **Subagent visibility (ENG1-14-10)** was judged from code only: the session-id suffix in `harness/subagents.py:60` and the subscription in `harness/api.py:133` / `ui/index.html:67`.
- **Think-tool numbers:** source 09's prose gives airline 0.570 vs 0.370; its table gives 0.584 vs 0.332 (pass^1). Both are recorded.
- Source 08 (multiagent-systems) and source 12 name model generations (Opus 4.8, Sonnet 5, Mythos Preview, Mythos 5, Fable 5.1, GPT-6) as the pages state them. These are not verified elsewhere.
- Two linked anthropic.com URLs redirect to claude.com/resources/articles/... (sources 20, 21). Other agents may find the same pages under claude.com.
