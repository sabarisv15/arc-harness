# Brief for every research agent (read all of it before starting)

Goal: build a complete, line-by-line catalogue of **every rule Anthropic documents** for how Claude, Claude Code, the Claude
apps (claude.ai, Cowork) and the Agent SDK / Managed Agents work, covering skills, tools, system prompts, harness behaviour
and settings, and how the agent is told to work. Then compare each rule with our harness at `D:\arcnave-harness`. The owner
calls this "military discipline": nothing skipped and no guessing. Next time we must not be able to say "we missed it".

## Rule 1: read every line
- Download each assigned source **in full** with curl. Do not use WebFetch for content: it summarises with a small model and
  drops lines. Use it only if curl fails, and then mark the source `LOSSY`.
  - code.claude.com and platform.claude.com: the URLs already end in `.md` and return raw markdown.
  - anthropic.com and support.claude.com: curl the HTML, then extract the text with Python's stdlib `html.parser`.
    Keep the headings and list items.
  - GitHub: use `https://raw.githubusercontent.com/anthropics/<repo>/main/<path>`, or `gh api`.
- Save every raw source to `C:\Users\HAI\AppData\Local\Temp\claude\D--seva1stchallenge\b45322f9-4920-4082-a398-77fcb56746f2\scratchpad\inv\raw\<your-cluster>\<slug>.txt`.
- Go through each source **section by section**. Every heading of the source appears in your file's *Section ledger*, with
  the number of rules taken from it. A section with no rule is still listed, with the reason ("marketing", "UI-only screenshot
  steps", ...).
- A "rule" is anything that states a behaviour, instruction, default, number or limit, a guideline for how the agent should
  work, a prompt wording pattern, a failure mode with its fix, or a verification step. When unsure, include it.
- Where a page links to another Anthropic page that is not in your assignment, list it under *Linked sources not assigned*.
  Do not read it unless it is clearly part of your topic.

## Rule 2: compare with our harness
Our harness is a general agent: a chat UI, document work (PDF bank statements, xlsx, docx, pptx, web pages) and
benchmarks (Terminal-Bench 2.1, ParseBench, BrowseComp, ARC). It runs locally on vLLM with Qwen3.8-27B, not Claude.
- Code: `D:\arcnave-harness\harness\*.py` and `harness\tools\*.py`. Key files: `orchestrator.py` (agent loop), `context.py`
  (context and compaction), `prompts.py` (system prompt), `tools\*` (tools), `skills.py` and `skills\*\SKILL.md` (skills),
  `subagents.py`, `hooks.py`, `approvals.py`, `gates.py`, `sandbox.py`, `fixes.py`, `repetition.py`, `memory.py`,
  `ingest.py`, `api.py` (UI API), `llm.py`.
- Settings: `harness\config.py` (defaults), `config.yaml`, `config.ui.yaml` (live chat UI), `bench\config_bench.yaml`.
- Tests: `tests\`.
- Earlier gap work, to re-check rather than trust: `D:\seva1stchallenge\docs\17-anthropic-prompts-skills-tools-harness.md`,
  `docs\18-claude-replication-gaps.md`, and `research_notes\Anthropic prompts skills tools harness\*.md`.
- For each rule, open the code and give the status with `file:line` evidence:
  - `SAME`: the harness does it.
  - `PARTIAL`: some of it; say what is missing.
  - `MISSING`
  - `DIFFERENT`: the harness deliberately does otherwise; name the owner decision or the reason.
  - `N/A`: give a concrete reason, e.g. "IDE-only UI", "Claude API billing", "cloud-only admin".
    Do not use N/A just because the harness runs Qwen. Map the Claude behaviour to the harness equivalent instead.
- Then the adoption verdict:
  - `ADOPT`: proven and applies to our use.
  - `NO`: N/A.
  - `OWNER`: it conflicts with an owner decision.
  - `CHECK`: a code change of unclear size, or needs a test.
- Owner decisions, never to be changed by us:
  - 600K tokens per message.
  - Thinking budgets 6K/12K/24K.
  - `reasoning_stall`, the stuck/loop detectors and the stop button.
  - web_search dropped: web_fetch plus the Web toggle only.
  - Proven fixes only, never invented.

## Copyright
Paraphrase every rule in your own words. Any quote is under 15 words, in quotation marks, and rare. Never paste
paragraphs. Numbers, limits, names and settings keys are facts: give them exactly.

## Output: one markdown file, path given in your assignment, in this shape
```
# <Cluster title>
Agent coverage: N sources assigned, N read in full, N lossy, N failed (with the error).

## <Source title>
URL: ... | fetched: 2026-10-29 | raw: inv/raw/<cluster>/<slug>.txt (<lines> lines) | method: curl-md/curl-html/gh
### Section ledger
| Section heading | rules |
### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
```
- IDs: `<cluster>-<source#>-<n>`, e.g. `ENG1-03-17`.
- End the file with:
  - **Top gaps**: the ADOPT + MISSING/PARTIAL items, most important first, each with its rule ID.
  - **Linked sources not assigned**.
  - **Doubts**: anything you could not verify.
- Write the file progressively: append each source when you finish it, so nothing is lost if you run out of context.
- Your final reply to the lead is short: the counts, the top 10 gaps by ID, and the unassigned linked sources.
  The file holds the detail.
- Do not edit anything in `D:\arcnave-harness` and do not commit. You only read, plus write your one output file and the
  raw files.
