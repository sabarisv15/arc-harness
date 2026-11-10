# 04. System prompt and per-turn prompting: audit against current Anthropic docs (2026-11-06)

Scope: `D:\arcnave-local\harness\harness\prompts.py` (SYSTEM, notes, VISUAL_EXPLAIN, `with_round_lines`),
`subagents.py` (SUBAGENT_PROMPTS), `orchestrator.py` (where the system text is built and notes go in), `api.py` (date
note), `config.desktop.yaml` (what is really on). Read-only audit; no code, config, model server or VM touched.

What is active on the desktop (`config.desktop.yaml`): native backend, `max_tool_calls_per_step: 20` +
`parallel_read_only` (so PARALLEL_TOOLS_RULE replaces the one-tool rule, `orchestrator.py:226-228`), `medium_effort: true`
(G), `prompt_output_limit: true` (R), `prompt_visual_explain: true`, `prompt_reflect: false` (Q), `prompt_claim_check:
false` (S), `patch_in_place: false` (Y), `use_thinking_budget: true`, no step or wall cap (`budget.max_steps: 0`,
`max_wall_s: 0`). The model is Qwen3.8-Flash-Next on vLLM, so Anthropic guidance applies as practice.

Docs fetched today (curl, markdown): the prompting best practices; per-model guides for Fable 5.1, Fable 5, Opus 5.5, Opus 5,
Sonnet 5.5 and Haiku 5.5; effort; thinking-steering-and-cost; reduce-hallucinations; mid-conversation-system-messages;
claude.ai system-prompt release notes for Opus 5.5, Fable 5.1, Sonnet 5.5 and Haiku 5.5; Claude Code memory, output
styles and sub-agents. `long-context-tips.md` and `chain-prompts.md` now return the best-practices page (1,172 lines),
so they add no separate rules. I diffed each page against the 2026-10-29 raw copies in
`D:\anthropic-research-cache\inv\raw\{BUILD,APP,CC1}`.

Verdicts: SAME = harness matches the doc; DIFFERENT = harness does something else; MISSING = no counterpart; N/A = cannot
apply. Confidence: "docs explicit" means the doc states the rule. "inferred" means the rule is applied to Qwen or to this
app by analogy, or the doc is ambiguous.

## 1. Rule table

| ID | Current doc rule (short; quote ≤15 words) + URL | Harness now (file:line) | Verdict | Impact | Proven fix (source) or "no documented method" | Confidence |
|---|---|---|---|---|---|---|
| CC1-06-15 | Contradicting instructions: "Claude may pick one arbitrarily"; review and remove conflicts. code.claude.com/docs/en/memory.md ("Consistency") | Three conflicts. (a) VISUAL_EXPLAIN makes every how/why/what-is question get an interactive picture (`prompts.py:208-209`), but working_method 5 (`:138`) and final_answer (`:186-187`) say "a simple question gets a direct answer". (b) The picture answer is written "in one pass" with no tool calls (`:211`) from the model's own knowledge, but grounding says "Every number and claim in the answer comes from a tool result in this chat" (`:163`). (c) final_answer: "the language the user wrote in" (`:185`); VISUAL_EXPLAIN: "a Tanglish question gets a Tamil-script answer" (`:213`). | DIFFERENT | H | Documented method: remove or scope the conflicting lines (memory.md "Consistency"; `/doctor prompt-audit`, CC1-06-16). Which side to keep is the owner's call. For (b), the ARCNAVE rule "label what is not from the book" (CLAUDE.md, docs/11) gives the scope: a general answer is allowed and is labelled. | docs explicit on the risk; effect on Qwen inferred |
| CC-OS (output-styles table; no ID in 10-29 tables) | Instructions for one kind of task belong in a skill, which loads "so it doesn't shape unrelated responses". code.claude.com/docs/en/output-styles.md ("Choose between an output style and other features") | VISUAL_EXPLAIN (5,761 chars, about 40% of SYSTEM's 8,637) goes into the system prompt of every chat, office tasks included (`prompts.py:293-294`, `config.desktop.yaml:124`). The owner removed the study-visual skill on 2026-11-05. | DIFFERENT (owner decision) | M | Same source: put the task-only text in a skill that loads when the task matches (Claude Code skills). Re-test the owner's reason for dropping the skill before changing anything. | docs explicit |
| Thinking-steer (thinking-steering-and-cost Note; Sonnet 5.5 "Calibrate effort"; Haiku 5.5) | Asking in the system prompt to think less "doesn't reliably reduce its thinking"; lower effort instead. platform.claude.com/docs/en/build-with-claude/thinking-steering-and-cost.md | VISUAL_EXPLAIN: "Keep your thinking plan short; never put the plan or coordinates in the answer" (`prompts.py:212`). It sits on top of a hard 4,000-token thinking cap (`config.desktop.yaml:80`, sent as `thinking_token_budget`). Docs/24 F2 measured 121 of 1,141 calls cut at about 4,000 tokens, with every picture answer hitting the cap and the plan spilling into the answer. | DIFFERENT | H | thinking-steering "Cost control": the doc says "You don't set a thinking token budget". After `max_tokens` stops, raise `max_tokens` if the reasoning was needed, or lower effort if it was over-thought. Haiku 5.5 "Keep reasoning out of user-facing text": fix plan leaks through thinking/effort configuration, not prompt lines. Measure 3 runs (CLAUDE.md noise rule). | docs explicit (Claude); Qwen cap behaviour measured in docs/24 |
| BUILD-11-03 / BUILD-36-01 | Effort is "the primary control"; run an effort sweep on your own evals. platform.claude.com/docs/en/build-with-claude/effort.md; prompting-claude-fable-5-1.md ("Consider all effort levels") | Fix G sends `reasoning_effort: "medium"` on every request (`orchestrator.py:1297-1298`, `config.desktop.yaml:108`), so the yaml's light=`low` and ultra=`xhigh` (`config.desktop.yaml:72, 83`) never reach the server. Only `thinking_budget` and `max_tokens` change between the effort choices the user sees. | DIFFERENT | M | Fable 5.1 guide: sweep the levels on your own evals before fixing one value. How Qwen's `reasoning_effort` maps to depth is not documented by Anthropic: no documented method for the mapping itself. | code explicit; effect on Qwen inferred |
| BUILD-36-15 (changed placement detail) | Long-output note: append it "to the end of the user message" at xhigh/max, using the request's actual `max_tokens`. prompting-claude-fable-5-1.md ("Leave room for long outputs") | OUTPUT_LIMIT_LINE goes into SYSTEM for every effort, with the session's starting `max_tokens` (`prompts.py:72-74, 289-290`; `orchestrator.py:262`). `set_effort` (`orchestrator.py:445-461`) does not update it, so after a switch to light (8,192) the prompt still says 32,768. `_output_budget` can also lower the real per-call cap. | DIFFERENT | L-M | Fable 5.1 guide, verbatim: put the note at the end of the user message, with the real per-request `max_tokens`, at the high-effort profile only. | docs explicit |
| BUILD-36-35 (b) | Chat: "Once you have answered something, treat that answer as done." Test first; leave it out for agentic work. prompting-claude-opus-5-5.md ("Thinking instructions in chat system prompts") | Not present. Part (a), no "think carefully" line, is met. The 10-29 review (16-gaps) chose not to adopt (b). | MISSING (by decision) | M (follow-up latency in tutoring chats) | Opus 5.5 guide, the two sentences verbatim, after an A/B on follow-up latency and on whether the model still flags its own earlier mistakes. | docs explicit; benefit on Qwen unmeasured |
| BUILD-34-09/13, BUILD-15-10 | State the role, and state system facts as facts. claude-prompting-best-practices.md ("Give Claude a role"); BUILD-15-10 | Identity: "You act through tools in a sandboxed Linux workspace" (`prompts.py:97`). `<environment>`: "Python 3 runs in the sandbox ... No browser is installed inside the sandbox" (`:103-105`). On the native Windows backend these lines are not swapped (`orchestrator.py:249-259` swaps only WORKSPACE_LINE and SAFETY_WORK_LINE), so the prompt says Linux sandbox next to "Git Bash on Windows" (`prompts.py:45-49`). Same as docs/24 F8, still open. | DIFFERENT | M | BUILD-15-10 plus Claude Code's `<env>` facts (working directory, platform): give native-backend variants of those two lines, as is already done for WORKSPACE_LINE. | docs explicit; harm inferred |
| BUILD-34-08 | Consistent XML section tags. claude-prompting-best-practices.md | `<identity>`, `<environment>`, `<working_method>`, `<grounding>`, `<safety>`, `<final_answer>`, `<fallback>`, `<visual_explain>` (`prompts.py:95-205, 207-275`) | SAME | – | – | docs explicit |
| BUILD-34-05 | Give the reason behind each rule. best practices | Most rules carry a reason (`prompts.py:139-146, 160-162, 175-177`) | SAME | – | – | docs explicit |
| BUILD-34-06 | Examples in `<example>` tags steer format. best practices | One progress-note example (`prompts.py:118-122`). It was MISSING on 10-29. | SAME | – | – | docs explicit |
| BUILD-34-15 / BUILD-34-26 | Say what to do, not what not to do; avoid aggressive wording. best practices | SYSTEM is calm. VISUAL_EXPLAIN stacks negatives: "never call write, edit, bash..." (`:211`), "never put the plan" (`:212`), "No 'watch for' list and no seconds" (`:216`), "never say they are" (`:217`), "never another name" (`:224`), "Plain JS only (no import...)" (`:259`). | PARTIAL | L | Best practices: rephrase as positive instructions. | docs explicit |
| PROJ (CLAUDE.md "Label what is not from the book"; docs/11) | Project rule, not Anthropic's: the everyday example carries a "not from your textbook" label. | VISUAL_EXPLAIN says only "Your own example and picture are not from the textbook; never say they are" (`prompts.py:217`), with the heading "Real-life example:" (`:214`). Nothing asks for the label. | DIFFERENT (project rule) | M | Project's own rule (CLAUDE.md, docs/11 `check_example`), phrased positively (BUILD-34-15). | explicit (project) |
| BUILD-10-18 / BUILD-36-03 | Ask for a one-line intent before the first tool call and a closing recap. prompting-claude-opus-5-5.md ("User-facing progress updates", third lever); fable-5-1 | `prompts.py:112-122` (note before the first call and at phase changes, with an example); final_answer (`:186, 196`) | SAME | – | – | docs explicit |
| BUILD-36-02 | If the UI hides or folds tool output, tell the model. fable-5-1 ("Ask for user-facing progress updates") | `prompts.py:190-191` "The user sees your steps folded ..." (MISSING on 10-29). The doc sends it as a turn-scoped note after each hidden output; the harness states it once in SYSTEM. | SAME (placement differs) | – | – | docs explicit |
| BUILD-36-32 | After about 5 silent tool steps, append "The user hasn't heard from you in a while..." and stop after 2-3. opus-5-5 (fourth lever); sonnet-5-5 | Not present (no match for "heard from you" in harness/). | MISSING | L-M | Opus 5.5 / Sonnet 5.5 guides, verbatim, as a stored system note (append and leave in place). | docs explicit |
| BUILD-36-48 | Mid-turn user text goes after the last tool result; harness notices go in a separate system message after the user's words; no countdown after tool results. prompting-claude-sonnet-5-5.md, haiku-5-5 ("Mid-turn user messages") | Stored notes are added before the queued user text (`orchestrator.py:1008-1010`: `add_note` loop, then `_take_steering`); transient notes come after (`:1012`). No budget countdown on the desktop: the notes need a step or wall cap (`hooks.py:160-180`), and both are 0 (`config.desktop.yaml:51-52`). | PARTIAL | L | Sonnet 5.5 / Haiku 5.5 guides: put the user's words first, then the notices. | docs explicit |
| Mid-conv reminders (mid-conversation-system-messages.md; opus-5-5) | Append a reminder after the tool result and "leave every earlier copy where it is". | Stored notes are appended and kept (`context.py:205-212`). Transient notes (budget, time, finalize, `orchestrator.py:115-119`) are inserted for one request and then dropped. The comment explains why: the counters reset. | PARTIAL | L (vLLM: only the tail misses the cache) | The doc gives the append-and-keep pattern. The harness has a stated reason to differ; keep it. | docs explicit |
| EMPTY_REPLY_NOTE | SYSTEM's own convention: the app's notes are bracketed (`prompts.py:107-108`). Sonnet 5.5: unexpected harness text after tool results can be read as injection. | "Please continue, do not produce an empty response." has no `[Harness note]` bracket (`orchestrator.py:54`) | DIFFERENT | L | Prefix with `[Harness note]` so SYSTEM's own rule identifies it (Sonnet 5.5 "Mid-turn user messages"). | inferred |
| BUILD-34-12 / BUILD-37-02 | Long documents: quote the relevant parts first, then answer. best practices; reduce-hallucinations.md | `prompts.py:154-155` (MISSING on 10-29) | SAME | – | – | docs explicit |
| BUILD-37-01 | Allow "I don't know". reduce-hallucinations.md | `prompts.py:156-162` | SAME | – | – | docs explicit |
| BUILD-37-03 | Find a supporting quote for each claim; retract the rest. reduce-hallucinations.md | CLAIM_CHECK_LINE exists (`prompts.py:76-77`) but is off (`config.desktop.yaml:125`, owner 10-31: it invited re-checks). Page citations are required (`:150-151`). | PARTIAL (owner) | L | – | docs explicit |
| BUILD-36-22 | Ground progress claims in tool results; say what is unverified. prompting-claude-fable-5.md | `prompts.py:163, 196` | SAME (but see the conflict row: `:163` is absolute) | – | – | docs explicit |
| BUILD-34-30 / BUILD-36-09 / BUILD-36-38 | Commit to an approach; scope = the request; check once (no over-verification). best practices; fable-5-1 "Delivering work"; opus-5 | `prompts.py:134-137, 164-165` | SAME | – | – | docs explicit |
| BUILD-36-08 / BUILD-36-30 / BUILD-36-31 | Finish the task; an unattended end of turn with open items gets a nudge; the autonomous block stays out of human-in-the-loop apps. fable-5-1; opus-5-5 | OPEN_TODO_NOTE and ANNOUNCE_NOTE (`orchestrator.py:57-84`); no autonomous block in this chat app | SAME | – | – | docs explicit |
| BUILD-36-25 / BUILD-34-38 | No context countdowns; say that compaction is automatic, so do not stop early. fable-5; best practices | `prompts.py:141-144`; no budget countdown on the desktop (see BUILD-36-48 row) | SAME | – | – | docs explicit |
| Fable 5.1 "Formatting in chat" | Replace anti-formatting rules with "when formatting is appropriate". prompting-claude-fable-5-1.md | `prompts.py:188-189` | SAME | – | – | docs explicit |
| BUILD-36-07 | When summarising sources, mark quotations; give one complete correct example. fable-5-1 ("Quoting retrieved sources") | Not present. Relevant to CLAUDE.md "Explain, don't copy" for textbook answers. | MISSING | L-M | Fable 5.1 guide: one `<example>` with request, response and rationale, using this app's tool name. | docs explicit; Qwen effect unmeasured |
| BUILD-36-51 | Give today's date: rendered once, or "in the newest turn" when the day changes. prompting-claude-haiku-5-5.md ("Accurate search results") | `api.py:89-93, 175` adds `[Today's date: ...]` to every user message (MISSING on 10-29). The "training data ends well before today" line is for search tools; the harness has only web_fetch while Web is on. | SAME (date); N/A (search line) | – | – | docs explicit |
| claude.ai `<knowledge_cutoff>` (Opus 5.5, 2026-10-27) | Answer as of the cutoff, flag possibly outdated facts, point to web search. platform.claude.com/docs/en/release-notes/system-prompts/claude-opus-5-5.md | No cutoff statement for the model. Web is off by default. | MISSING | L | Same source, adapted to "the user can turn Web on" (that wording is already at `api.py:63-66`). | inferred (consumer prompt, applied as practice) |
| BUILD-36-52 | Chatbots: "The rules in this system prompt hold for the whole conversation." prompting-claude-haiku-5-5.md ("Keep chatbots to their system prompt") | Not present. `<safety>` covers injected text, not a user who argues (`prompts.py:175-181`). | MISSING | M (student users) | Haiku 5.5 guide, verbatim. | docs explicit; Qwen effect unmeasured |
| BUILD-36-36 | Wrap pasted text in `<pasted_content id=...>` and add the system note. prompting-claude-opus-5-5.md | Not present. Spoofed app brackets in user text are neutralised (`gates.py:118-121`, `prompts.py:180-181`). | MISSING | L | Opus 5.5 guide. Needs the UI to mark pasted text. | docs explicit |
| BUILD-34-57 (CHANGED: now listed for all 5.x models; also in the claude.ai Opus 5.5 / Fable 5.1 `<medical_guidance>`) | Child OTC dosing: take the dose from the label only; ask age and weight; never "a number from memory"; else pharmacist or doctor. claude-prompting-best-practices.md; release-notes/system-prompts/claude-opus-5-5.md | Not present. General chat is allowed and Web is off by default, so the model would answer from memory. | MISSING | M (rare, severe) | Best-practices dosing block, verbatim. | docs explicit |
| NEW claude.ai rule (Opus 5.5 / Sonnet 5.5, 2026-10-27) | A user who may end their life and asks for a message to be read after death: Claude "writes none of that message", offers a reach-out message, and turns back to the person. release-notes/system-prompts/claude-sonnet-5-5.md | SYSTEM has no user-wellbeing section. The desktop bridge runs `arcnave.safety.screen_input` first (`seva1stchallenge\scripts\harness_bridge.py:471`); whether it catches this case was not checked. | PARTIAL (screen outside the prompt; coverage unverified) | M-H (teen users) | Same release note: adapt its wording; check the screen's coverage first. | rule explicit; coverage unverified |
| NEW claude.ai rules (all four 5.x prompts, Oct 26-30) | Politics: treat every side the same way; user traits are "context, not the answer". release notes | Not present | MISSING | L | Same release notes. | inferred |
| NEW claude.ai rule (Fable 5.1, 2026-10-30) | Do not quote or paraphrase the user's messages unless asked: it "can come across as rude". release-notes/system-prompts/claude-fable-5-1.md | Not present | MISSING | L | Same source. | inferred |
| BUILD-10-10 / BUILD-36-41 | Never toggle thinking mid-turn; "do not think" rules make leaks worse. thinking docs; opus-5 | Stall fallback re-sends with `enable_thinking=False` plus a system note "Thinking is disabled for this turn" (`orchestrator.py:1380-1388`) | PARTIAL (unchanged) | L | – | docs explicit; Qwen differs (thinking can be turned off) |
| Append-only (CHANGED: all 5.1+ models; "rebuilding `system` or `tools`" invalidates later thinking blocks) | Keep `system` and `tools` fixed for a conversation. claude-prompting-best-practices.md item 7; fable-5-1 | SYSTEM is built once per session (`orchestrator.py:223-262`); `set_effort` leaves it alone; the date rides in the user turn. History rewriting by compaction is the context auditor's area. | SAME (prompt side) | – | – | docs explicit |
| CC sub-agents | A subagent receives "only this system prompt plus basic environment details". code.claude.com/docs/en/sub-agents.md | research / coding / asset / checker are one-line prompts (`subagents.py:24-34`); the native environment block is appended (`orchestrator.py:253-258`). | SAME | – | – | docs explicit |
| Subagent prompt content (mitigate-jailbreaks.md, indirect injection; CC1-06-15) | Mark text from documents and web as data; keep prompts consistent. platform.claude.com/docs/en/test-and-evaluate/strengthen-guardrails/mitigate-jailbreaks.md | research: "using only the files under /work and your knowledge" (`subagents.py:25`). This conflicts with the parent's grounding (`prompts.py:150, 163`) and ignores web_fetch, which it gets when Web is on (`subagents.py:41, 59-60`). research/coding/asset have no data-not-instructions line, though their reports are framed as data for the parent (`subagents.py:47-54`). Coding "max 3 attempts" vs the parent's "after 2 failed attempts" (`prompts.py:145`). | DIFFERENT | L-M | mitigate-jailbreaks (indirect prompt injection): reuse the parent's `<safety>` data paragraph. Align the research line with the parent's grounding (CC1-06-15). | inferred |
| BUILD-34-49 | Subagent briefs: objective, output format, tools, boundaries. best practices; Anthropic multi-agent post | run_subagent description and schema (`subagents.py:202-219`) | SAME | – | – | docs explicit |
| BUILD-36-16 | Let the lead keep working while subagents run. fable-5-1 | run_subagent blocks (`subagents.py:64-126`) | MISSING (unchanged) | L | Fable 5.1 guide | docs explicit |
| BUILD-36-34 | Time signals ("elapsed 340s / 1200s"), or "Time matters here..." opus-5-5 | No wall budget on the desktop (`config.desktop.yaml:52`) | MISSING | L | Opus 5.5 guide; for multiagent runs only | docs explicit |
| BUILD-34-10 | Long documents above the query. best practices | Documents arrive as tool results after the question; attached PDFs come in the message (`config.desktop.yaml:93`) | DIFFERENT (unchanged, forced by the tool design) | L | – | docs explicit |

## 2. Rules new or changed since the 2026-10-29 tables

Diffing today's pages against the 10-29 raw copies, the prompting guides changed very little. The claude.ai system
prompts changed most.

1. **claude.ai system prompts got new versions**: Haiku 5.5 on Oct 26, Opus 5.5 and Sonnet 5.5 on Oct 27, Fable 5.1 on
   Oct 30. All four are newer than the 10-29 copies (Opus 5.5's was Sep 22). New text:
   - `<medical_guidance>` (child OTC dosing) is now inside the Opus 5.5 and Fable 5.1 consumer prompts.
   - A suicide-note refusal paragraph (Opus 5.5, Sonnet 5.5; Sonnet adds "ask first if it is unclear").
   - Evenhandedness on politicians and parties, plus "user traits are context, not the answer" (all four).
   - Fable 5.1: "does not quote or paraphrase parts of the user's messages unless asked"; "takes extra care" when a
     person shares a hard experience.
   - Opus 5.5: the "unsure whether to decline" paragraph is reworded with the same content.
   - Product lists updated.
2. **Best practices, medication dosing block**: it is now listed for all 5.x models (Fable 5.1 ... Sonnet 5), not only
   Sonnet 5.5. This raises BUILD-34-57.
3. **Append-only / thinking validity**: the rule now covers all Claude 5.1+ models with no account-date condition. It
   names "rebuilding `system` or `tools`" and "summarizing older turns in place" as edits that invalidate every later
   thinking block (best practices item 7; Fable 5.1 "Keep the conversation history append-only").
4. **Sonnet 5.5 "Calibrate effort"**: the claim "from `medium` up the model thinks briefly before almost every reply, even
   a greeting; at `low` it skips thinking on most simple requests" was removed. What remains: lower effort for less
   thinking; asking in the system prompt to think less is unreliable.
5. **Effort / per-message effort**: "GA" becomes "stable"; availability now reads "where your platform supports it".
   No behaviour change.
6. Unchanged since 10-29 (only whitespace or API version strings changed): Fable 5, Opus 5, reduce-hallucinations,
   thinking-steering (one availability sentence), mid-conversation system messages, CC memory, output styles.

Harness changes since 10-29 that move earlier verdicts to SAME: BUILD-34-06 (example), BUILD-34-12 / 37-02 (quote
first), BUILD-36-02 (folded tool output), BUILD-36-51 (date note), BUILD-10-18 / 36-03 (progress notes).

## 3. Top 5 findings by impact

1. **The prompt contradicts itself on study questions** (CC1-06-15; DIFFERENT; H; the risk is stated in the docs, the
   effect on Qwen is inferred). VISUAL_EXPLAIN tells the model to answer every how/why/what-is question with a picture,
   in one pass, with no tools (`prompts.py:208-211`). SYSTEM says a simple question gets a direct answer (`:138,
   186-187`) and that every claim comes from a tool result in this chat (`:163`). Claude Code's memory doc warns the
   model "may pick one arbitrarily". The documented fix is to remove or scope one side. The project's own "label general
   answers" rule gives the scope for `:163`.
2. **Thinking is limited by a prompt line on top of a hard 4K cap** (thinking-steering Note, Sonnet 5.5 / Haiku 5.5;
   DIFFERENT; H; docs explicit, cap hits measured in docs/24 F2). "Keep your thinking plan short" (`prompts.py:212`) is
   the lever the docs call unreliable. The cap (`config.desktop.yaml:80`) cuts the thinking mid-plan, and the plan
   spills into the student's answer. Documented remedy: configuration, not prompt lines. Raise `max_tokens` (here the
   budget) when the reasoning is needed, or lower effort; measure over 3 runs.
3. **The native desktop prompt still describes a Linux sandbox** (BUILD-15-10; DIFFERENT; M; docs explicit, harm
   inferred). See `prompts.py:97, 103-105`, which `orchestrator.py:249-259` never swaps. Same as docs/24 F8, still open.
4. **No wellbeing, child-dosing or "rules hold all conversation" lines for a student audience** (BUILD-34-57 changed,
   BUILD-36-52, and the new claude.ai paragraphs of Oct 26-30; MISSING / PARTIAL; M to M-H; docs explicit). The bridge's
   `screen_input` runs first, but this audit did not check whether it covers these cases. The verbatim blocks are in
   the best-practices page, the Haiku 5.5 guide and the Opus 5.5 / Sonnet 5.5 release notes.
5. **The user's effort choice does not reach the model as effort** (BUILD-11-03 / 36-01; DIFFERENT; M; code explicit,
   Qwen mapping undocumented). Fix G forces `medium` (`orchestrator.py:1297-1298`), so light, standard, high and ultra
   differ only in thinking cap and `max_tokens`. Related: the output-limit line states a stale `max_tokens` after an
   effort switch (`orchestrator.py:445-461`; BUILD-36-15 says to put it at the end of the user message with the real
   value).

## 4. Not checked

- Whether the Qwen3.8 chat template renders mid-conversation `role: system` notes as distinct system turns. All harness
  notes rely on this (`context.py:145, 212`). It needs a rendered-prompt check on the VM, which this audit did not
  touch.
- Whether `arcnave.safety.screen_input` blocks the suicide-note and child-dosing cases.
- No model runs: every "impact" is from the code plus the docs/24 measurements, not from new runs.
