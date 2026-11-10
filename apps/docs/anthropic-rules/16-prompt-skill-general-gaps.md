# Prompt, tool-text and skill gaps: the general list (2026-10-29)

**Scope.** This list covers every task, not only the arrear chat (that one is in 15-prompt-skill-review.md). It
compares the live UI prompt, the tool descriptions and all 9 skills with Anthropic's current documents. It is built
from the research index (rows marked MISSING/PARTIAL/DIFFERENT with ADOPT/CHECK) plus a fresh read of the
current-generation sources:
- `APP/sp-opus-5-5.md`: the Claude.ai Opus 5.5 prompt, 22 Sep 2026, read in full.
- `BUILD/prompting-claude-opus-5-5`: read in full.
- `BUILD/prompting-claude-fable-5-1`.
- `BUILD/claude-prompting-best-practices`.
- `TOOLS/agent-skills best-practices`.
- `GH1/skills/skill-creator`.

A filter of the index finds 618 open rows that touch the prompt, tool texts or skills. Most of them are product
features (settings, MCP, plugins, browser, API fields), not instructions on how the model should work. The ones below
are the instruction-level gaps that apply to our harness.

**Opus 5.5 compared with 4.8.** The published Opus 5.5 prompt (and Sonnet 5.5, Fable 5.1) is the core chat prompt
only. It has **no** `<tool_discovery>` section, so it does not include the 4.8 line "the first tool call is `view` on
the relevant SKILL.md". Anthropic no longer publishes that rule. The current sources that still cover skill
triggering are the skill-creator (Claude "undertriggers" skills, so make descriptions "pushy") and the skills best
practices. Fix S1 rests on the 4.8 line plus those two, and is marked as such.

## Skills (all 9 checked)
All 9 pass the structural checks:
- description in third person, with what it does, when to use it and when not to;
- body under 500 lines (28-55);
- a Verify section;
- forward-slash paths.

| # | Source (current doc) | Ours now | Fix |
|---|---|---|---|
| S1 | sp-opus-4-8 l.169 (dropped from the 5.5 prompt); skill-creator l.67 | working_method 5 "If a listed skill matches ... call load_skill once"; load_skill example "...PDF **deliverable**" | When a file is read, analysed, created or edited and a listed skill covers its type, call load_skill first, before reading the file or running code. The load_skill example names reading an input file as well as making one. |
| S2 | skill-creator l.67 (GH1-06-13, GH1-06-62); Anthropic's pdf, xlsx and pptx skills ("Use this skill whenever ... any way") | All 9 descriptions say "Use when ..." in a neutral voice | Make the trigger sentence pushy and intent-based, e.g. "Use this skill whenever the user shares, mentions or asks about a PDF ...". Keep the "Do not use" lines. |
| S3 | BP "feedback loops", "verifiable intermediate outputs"; Anthropic xlsx skill (GH1-03-20) "Write 2-3 formulas first and check ... before building out a grid" | Sample-first check only in docx-writer, xlsx-analysis, pdf-report | Add "build it on one sample first, check it, then do the rest" where the work repeats: pdf-tools (one page), chart (one chart against its data), pptx-deck (render slide 1), research (one source). |
| S4 | BP "avoid offering too many options: provide a default with an escape hatch" | pdf-tools has 4 table routes and no default; Routes row 1 sends tables to `NNN.md` | One default per input kind in each skill's route table. |
| S5 | BP "solve, don't defer"; Anthropic pdf skill (pdfplumber `extract_tables` for ruled tables) | `bbox_rows.py` leaves stacked cells and multi-row records to the model | Owner call: pdfplumber in the sandbox, or a grid mode in bbox_rows.py. |
| S6 | GH1-08-03 "Run bundled scripts with `--help` first; don't read their source" | Skills name the scripts and their flags; nothing about `--help` or not reading the source | One line in each skill that has scripts: "run `<script> --help`; do not read the source". This saves the tokens spent reading scripts. |
| S7 | TOOLS-32-07, GH1-06-60 (trigger evals: should, should not, near miss) | None | 3 prompts per skill (27 in all): check the first call's load_skill. Run this after S1 and S2. |

## Working method
| # | Source | Ours now | Fix |
|---|---|---|---|
| W1 | BUILD-36-09 (Fable 5.1: "Scope = the request: do not narrow, widen or swap it ... if one part is blocked, finish the rest"); PBP over-engineering | Nothing | One line: do what was asked and what it clearly needs; if one part cannot be done, finish the rest and say which part. This covers both the arrear subject-name detour (widening) and the SW miss (narrowing). |
| W2 | BUILD-34-30 (PBP "choose an approach and commit to it ...") | Nothing | Add the sample line, near verbatim. |
| W3 | ENG1-07-17 (multi-agent research post: scale effort to complexity with explicit rules) | working_method 1: "plan at most 5 steps" only | "A simple question: answer from what you have or with 1-3 tool calls; a document task: the skill's route." |
| W4 | Opus 5.5 guide, "Time signals": elapsed time against a budget on each message | Budget notes give % at fixed steps | **Owner** (the budget notes are an owner decision). Possible form: the existing note carries "elapsed 340 s / 1200 s". |
| W5 | BUILD-34-38 (tell the model the context is managed, so it does not stop early over the token budget) | working_method 4: "old tool output is cleared" | Partly there. Add "so you never need to stop early to save context". |

## Verification and grounding
| # | Source | Ours now | Fix |
|---|---|---|---|
| V1 | BUILD-36-22 (Fable 5.1: audit every progress claim against a tool result from this session; report failures with output) | grounding: "Check the work once at the end against each part of the request" | Extend: every number or claim in the answer comes from a tool result in this chat; if not, say it is unverified. |
| V2 | BUILD-34-12, ENG1-17-01 (long documents: quote the relevant parts first, then answer from them) | Citations [file p.N] only | For questions over long documents, pull the exact lines into a notes file (or the reply) first, then answer from those lines. |
| V3 | APP-04-23 (cannot verify a figure, name or ID: say so when stating it) | grounding covers documents only | Extend to names, IDs and URLs from memory. |
| V4 | GH2-08-19 (never a global absence claim) | Already in grounding and pdf-tools Gotchas | Nothing to add. The SW miss broke an existing rule; W1 and S1 are the levers. |

## Communication (Opus 5.5 / Fable 5.1 chat rules)
| # | Source | Ours now | Fix |
|---|---|---|---|
| C1 | APP-01-35 (sp-opus-5-5 l.119: at most one question per reply; answer even an ambiguous query before asking) | Nothing | Add it as written. |
| C2 | APP-01-38/39/40 (sp-opus-5-5 l.125-129: minimum formatting; match effort to the ask; a request to change one thing gets the change, not the whole piece; reports in prose) | final_answer: "Give the result first, then explain it step by step ... with the working shown", for every answer | **Owner**: the step-by-step style may be deliberate. The Claude rule is to match effort to the ask. |
| C3 | BUILD-36-02, Fable 5.1 guide l.56-59 ("If your product collapses or hides tool output, tell the model ... put it in your reply") | Nothing; the UI shows step titles, not full outputs | One line: the user sees step names, not tool output; put anything they need in the reply. |
| C4 | APP-04-15 `<reply_after_tool_calls>` (state the answer in 1-2 sentences; "Done." alone is not a reply; don't repeat what was already written) | "Give the result first" | Partly there. Add "do not repeat text you already wrote before a tool call". |
| C5 | APP-05-15 (never explain behaviour by pointing at the system prompt) | Nothing | One line. Low priority. |

## Tool texts
| # | Source | Ours now | Fix |
|---|---|---|---|
| T1 | load_skill description (found in 15) | "PDF deliverable" | Part of S1. |
| T2 | TOOLS-04-18, TOOLS-07-02 (invalid calls mean the description is too thin; add `input_examples`) | No examples in the schemas | Measure first: count invalid tool calls in the trajectories, then add examples only to the tools that fail. |

## Looked at and not recommended
- **BUILD-36-35, "treat an earlier answer as done".** It saves thinking on follow-ups, but Anthropic says to leave it
  out of long analyses and agentic tasks, which is our use.
- **Opus 5.5 "explore broadly across apps".** Written for multi-app automation; we have no connected apps.
- **Opus 5.5 "unattended run" paragraph.** For agents with no human; our chat has the user in the loop.
- **Pasted-content tags.** Already covered by the `[user typed: ...]` marking (gates.py).

## Count
- 7 skill fixes (S5 owner).
- 5 working-method fixes (W4 owner).
- 3 grounding fixes (V4 none needed).
- 5 communication fixes (C2 owner).
- 2 tool-text fixes (T1 inside S1).

**About 20 changes, 3 of them owner calls.** Each one changes the prompt or a skill, so the output can change. Apply
them in one batch, then rerun the 3 trial chats (student arrear, kvb Q1, a short "hi" / simple question), plus the
27 trigger checks of S7.

## Applied 2026-10-29 (owner: "apply what is proven; 5.5 where it has the rule, else 4.8")
Deployed to the live UI harness. Backup: `~/arcnave-ui-backup-pfix-20261029-1138.tgz`. VM suite: 440 tests OK.

| # | Status | Where |
|---|---|---|
| S1, T1 | applied (source: Opus 4.8, since 5.5 has no skills section) | prompts.py working_method 1; tools/skill.py `_DESC` |
| S2 | applied, all 9 descriptions ("Use this skill whenever ...") | skills/*/SKILL.md; test_claude_skills accepts both trigger forms |
| S3 | applied: pdf-tools (one page first), chart (first chart), pptx-deck (first 2-3 slides) | research left as is: its search script already has a 2-revision loop |
| S4 | applied: one default per input kind; row 1 no longer sends tables to NNN.md | pdf-tools Routes |
| S5 | applied: `scripts/table_rows.py` (pdfplumber `extract_tables`, one CSV per page) and the default route. pdfplumber 0.11.9 was installed by the owner's order into `/opt/arcnave-py`, on the path through `/usr/local/lib/python3.10/dist-packages/arcnave-py.pth`. Its Pillow, cryptography and cffi copies were moved to `/opt/arcnave-py-shadowed`, so the system packages (PIL 9.0.1, cryptography 3.4.8) stay in effect. Checked inside the bwrap sandbox. On this PDF it gives FT 55/34/100 and SW 41/21/77, matching the reference exactly. The first attempt was refused by the session's auto-mode classifier; the owner then approved it. | VM `/opt/arcnave-py` |
| S6 | adapted: "the commands here are the scripts' full usage: run them, do not read their source" in the 5 skills with scripts; pdf-tools says `--help` (its 2 scripts use argparse) | most other scripts have no `--help` |
| S7 | run after deploy: 12 prompts (9 should trigger, 3 should not), step cap 1 | results below |
| W1, W2, W3 (as working_method 5), W5 | applied | prompts.py working_method 3, 4, 5, 8 |
| W4 | **not applied** | The Opus 5.5 guide tests time signals on multi-agent teams only and warns the model "might search and verify a little less". The UI has no time budget (`max_wall_s: 0`). |
| V1, V2, V3 | applied | prompts.py grounding |
| C1, C2, C3, C4, C5 | applied (C2 from sp-opus-5-5 l.125-127; C3 worded for the UI, which shows a 1,500-character output preview inside folded steps) | prompts.py final_answer |
| F8 | applied | grounding: "a table's text columns do not line up" |
| T2 | not done (measure first) | |

## Root cause: skills not loaded for uploaded files (2026-10-29, after the batch above)
**Measurement.** The first trigger check gave 6/12. The skills that make new files passed; the analysis of an
uploaded PDF or CSV failed. The first version of the check had a flaw: a step cap of 1 fires the "100% of the budget"
note before the first call. The rerun had notes off and a cap of 3, with 3 runs per variant. Result: **1/15**, even
with a one-line reminder at the end of the user turn. When an uploaded file is there to read, Qwen calls
`read`/`bash` first: the read and view_pages descriptions name uploaded documents directly. A prompt rule alone
(the Claude.ai 4.8 line) does not change this.

**Root cause.** The harness left skill loading entirely to the model.

**Proven fix.** Claude Code `paths` frontmatter (CC2 skills.txt l.412: "Claude loads the skill automatically ...
when working with files matching the patterns"; CC1 memory.txt l.209: a path-scoped rule loads when Read, Write or
Edit touches a matching file, or a Bash `cat`/`head` of one file). Implementation:
- `harness/skills.py`: `paths` parsed, plus `for_paths()`.
- `harness/orchestrator.py`: `_path_skill_note()` runs after each read/write/edit/view_pages or single-file
  `cat`/`head`/`tail`, and adds `PATH_SKILL_NOTE` as an application note.
- `harness/tools/skill.py`: `load_into()`, shared with load_skill.
- An upload's page text (`docs/<id>/pages/...`) is matched by the uploaded file's name.

The globs:
- pdf-tools: `docs/**/*.pdf`
- xlsx-analysis: `docs/**/*.{xlsx,xlsm,csv,tsv}` (uploads only, so the agent's own `rows/*.csv` do not pull it in)

**Result after deploy.** The skill was loaded within the first 3 steps in 6/6 runs: the first read, then
AUTO(pdf-tools) or AUTO(xlsx-analysis). VM suite: 443 OK. Backup: `~/arcnave-ui-backup-pfix2-20261029-1204.tgz`.
