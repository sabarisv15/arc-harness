# Harness audit vs current Claude 5.x documentation (2026-11-06)

Owner: "ithu matum ilama total harness um oru audit panu vs current 5x claude harness documentation kuda".
Scope: `D:\arcnave-local\harness` (desktop config `config.desktop.yaml`, native Windows backend) and the bridge,
against today's official docs (platform.claude.com, code.claude.com, anthropics/skills). Six read-only area audits:

| File | Area |
|---|---|
| [01-context-caching-thinking.md](01-context-caching-thinking.md) | context window, prompt cache, thinking, compaction, images in history |
| [02-agent-loop-control.md](02-agent-loop-control.md) | loop, stop/budgets, retries, approvals, hooks, subagents, steering |
| [03-tools.md](03-tools.md) | tool definitions, bash/read/edit/grep, sandbox and network, tool_choice |
| [04-prompting.md](04-prompting.md) | system prompt, notes, effort/thinking steering, picture rule, safety lines |
| [05-files-pdf-skills.md](05-files-pdf-skills.md) | uploads, PDF/vision, skills |
| [06-memory-web-safety-client.md](06-memory-web-safety-client.md) | memory, web fetch, gates, model client, what the user sees |

Nothing was changed in the harness by this audit. Model server and VM not touched.
Verified by reading the code myself (file:line checked 2026-11-06): items marked **V** below. The others are as the
area audit reports them (code read, not reproduced live).

## 1. What already matches 5.x (no change)
- Static system prompt inside a chat; date / Web / files notes only in the newest turn; effort and thinking settings
  constant inside a chat (measured: 0 changes in the request log); whole in-turn thinking kept.
- Tool-result clearing = Claude API context-editing defaults (100K trigger, keep 3, clear_at_least 10K).
- Old images stubbed in batches (Claude Code practice); only the trigger value (40) is lower than Claude's.
- Compaction near the window with user messages kept (Claude Code ~967K; harness window - 33K).
- Transient budget/time/stop notes behave like turn-scoped system messages; other notes are stored.
- PDF pages before the question; keep-alive connection pool (added today).
- Platform tool-use pages unchanged since 10-29 in substance; Anthropic pdf/docx/xlsx/pptx skills byte-identical.

## 2. Differences, ranked by impact on users

| # | Finding | Verdict | Impact | Documented fix (source) | Conf. | V |
|---|---|---|---|---|---|---|
| 1 | A model / tunnel error reaches the user as "(The agent finished without writing an answer...)": harness puts the error only in the receipt (`orchestrator.py:509-535`), bridge ignores receipt text (`harness_bridge.py:454-455, 636`) | DIFFERENT | H | Name the cause in the error message (code.claude.com/docs/en/errors) | explicit | V |
| 2 | Tamil glossary unreachable on the desktop: `grep` tool limited to the chat folder (`fs.py:418-426`), bash `a\|b` grep asks approval | DIFFERENT | H | Allow the skill-copies folder; skill `allowed-tools` pre-approval (Claude Code skills docs) | explicit | V |
| 3 | Web off is not offline on native: note says no internet (`api.py:63-66`), Git Bash runs unrestricted (`sandbox.py:258-263`) | DIFFERENT | H | State the fact, or enforce (sandboxing / PreToolUse hook); no documented OS-level method on Windows | explicit | V |
| 4 | "Always" on one bash prompt allows every later bash command in the chat (`approvals.py:64-69, 141-142`) | DIFFERENT | H/M | Claude Code saves "don't ask again" per command prefix (permissions docs) | explicit | V |
| 5 | Bash tool description says "workdir /work" on native (`shell.py:29,38-41`; `_schema` rewrites only for `unsafe`) | DIFFERENT | H | Describe the real environment (BUILD-15-10 / tools docs) | explicit | V |
| 6 | `web_fetch` fetches any URL the model writes (`web.py:392-405`) | MISSING | H | Claude web fetch: only URLs already in the conversation; refuse credential-like URLs (web-fetch-tool docs) | explicit | V |
| 7 | System prompt conflict: picture rule (one pass, no tools, every how/why question) vs SYSTEM (simple question = direct answer; claims from tool results) (`prompts.py:208-212` vs `138, 163, 186-187`) | DIFFERENT | H | Remove or scope one side (Claude Code memory docs: conflicting rules, model picks one) | explicit | |
| 8 | Old turns' thinking dropped at every new message (`context.py:176-191`) | DIFFERENT | M | 5.x keeps all prior thinking (thinking docs, "preservation by model") | explicit | V |
| 9 | Steering (a message typed mid-run) also drops the CURRENT loop's thinking (`orchestrator.py:420-427` -> `context.add_user`) | DIFFERENT | M-H | Append without dropping (tool loop = one assistant turn; thinking docs) | explicit | V |
| 10 | Forced final / write-only step changes the tools list (`orchestrator.py:1014-1018`) | DIFFERENT | M | Keep tools, send `tool_choice: "none"` (preserved-thinking edit table); check vLLM flag first | explicit; vLLM inferred | V |
| 11 | Model client: 2 retries / ~3 s, no Retry-After, no idle watchdog (600 s socket timeout), resend after text already streamed, no "retrying" notice to the user (`llm.py`) | DIFFERENT | M-H | Claude Code: 10 retries with backoff to 32 s, retry banner, 300 s stream watchdog, no retry after a completed block (errors docs) | explicit | V (retries) |
| 12 | 4,000-token thinking cap + "keep your thinking plan short" (`config.desktop.yaml:80`, `prompts.py:212`) | DIFFERENT | H (measured in docs/24 F2) | 5.x: control depth with effort, large max_tokens; prompt lines are unreliable (effort, thinking-steering docs) | explicit for Claude; Qwen inferred | |
| 13 | Bash read-only classifier: no quote-aware split; `uniq a b`, `sort -o`, `tree -o`, `date -s`, `cd` outside, `<`, UNC paths pass as read-only; `/work` text refused (`orchestrator.py:1547-1566, 582-592`) | DIFFERENT | M | Claude Code read-only command rules (permissions docs) | explicit | |
| 14 | Approval / question times out as "denied" after 600 s (`approvals.py:59, 134-137`) | DIFFERENT | M | Approval can stay pending (SDK user-input docs) | explicit | |
| 15 | Subagent spend not counted in the parent's budget (`subagents.py:87-98`) | DIFFERENT | M | Budget cap covers subagents (SDK docs) | explicit | V |
| 16 | PDF attach cap 600 pages on a <1M window (`config.desktop.yaml:93`) | DIFFERENT | M | 100 pages for windows under 1M (pdf-support docs) | explicit | V |
| 17 | Uploaded photos not attached before the question (only PDFs, `orchestrator.py:787`) | DIFFERENT | M-H | Images before text (vision docs) | explicit | |
| 18 | Pictures inside Word / PowerPoint uploads never seen (`ingest.py:495-501`) | DIFFERENT | M | Convert to PDF first (Files API docs) | explicit | |
| 19 | Desktop system prompt still describes a Linux sandbox in places (`prompts.py:97, 103-105`) | DIFFERENT | M | State real environment facts (BUILD-15-10) | explicit | |
| 20 | Student-safety lines missing (child dosing, wellbeing, "rules hold for the whole conversation") | MISSING | M | 5.x system-prompt paragraphs (release-notes/system-prompts); bridge `screen_input` coverage not checked | explicit | |
| 21 | Memory: no memory tool ("remember X" not saved); MEMORY.md cut at 2,000 chars silently; PII scan not on consolidation / egress | MISSING | M | Memory tool docs | explicit | |
| 22 | User-picked effort never reaches the model (fix G forces `medium`, `orchestrator.py:1297-1298`) | DIFFERENT | M | effort docs; Qwen mapping undocumented | code explicit | |
| 23 | Smaller: stop does not close the vLLM stream; subagent reports cut to 1,500 chars; calls past 20/step dropped without a result; compaction summary call cold + thinking off; post-compaction files inside a `[Harness note]`; no skill evals; research skill describes old view_pages; encrypted PDF reported as damaged | various | L-M | see area files | | |

## 3. New or changed in the docs since 10-29 (that matter here)
- 5.x thinking: prior turns kept on all 5.x models; integrations must be append-only; an edit table lists what is
  invalid (changing tools, clearing earlier tool results, adding/removing text in earlier turns) and its replacement.
- Message threads (2026-11-02), mid-conversation system messages, inline tool changes (Claude API only).
- Claude Code: retry banner with countdown, numbered stream watchdogs, per-command "don't ask again", continue-after-
  interruption pattern; task tracking off by default for unknown models.
- Web fetch: prior-context URL rule, credential-in-URL refusal, `url_sources`; rewritten prompt-injection page.
- Vision: >20-image per-image limit 2,000 -> 3,000 px (harness 2,000 px still complies).
- claude.ai system prompts: new paragraphs (child dosing, suicide-note refusal, political evenhandedness).

## 4. Owner decisions needed (no single documented answer)
- #3 Web off on the desktop: state the fact to the model, or enforce (and how).
- #7 Which side of the prompt conflict wins (picture rule vs direct answer / tool-grounded claims).
- #12 Thinking cap: raise or replace with effort (needs the 3-run A/B).
- Tool-result clearing at 100K (Claude API default) vs Claude Code (compaction only); image trigger 40 vs request limit.
