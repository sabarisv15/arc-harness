# Prompt and pdf-tools skill review (student arrear chat, 2026-10-29)

**Trigger.** Chat t_a562a5eeff hit budget_stop at 982 s and gave a wrong answer: ECE FT 20 of 49 students with
arrears, where the correct answer is 34 of 55. The ECE SW list was never finished.

**Reference run.** The lead redid the task from the same PDF:
- Method: one page's text and image, then a position-based parser with one CSV per page, then consolidation.
- Result: identical to the owner-verified run t_bc68066f47, cell by cell (FT 100 arrear cells, SW 77).
- Result files: the session scratchpad, `arrear_me/` (private; not in the repo).

**Material reviewed.**
- **Ours:** the live system prompt (`harness/prompts.py` SYSTEM as the UI renders it), the [Attached] note, the
  `load_skill` / `read` / `view_pages` / `bash` tool descriptions, `skills/pdf-tools/SKILL.md` and its
  `scripts/bbox_rows.py`. The live dump was taken with `scratchpad/dump_prompt.py`.
- **Raw Anthropic sources (local cache `D:\anthropic-research-cache\inv\raw`):**
  - `TOOLS/agents-and-tools_agent-skills_best-practices.txt` (BP)
  - `APP/sp-opus-4-8.md` (the Claude.ai system prompt, Opus 4.8)
  - `GH1/src/skills/pdf/SKILL.md` (Anthropic's own PDF skill)
  - `GH1/src/skills/skill-creator/SKILL.md`
  - `BUILD/...claude-prompting-best-practices.txt` (PBP)
  - `BUILD/...prompting-claude-fable-5.txt`

## What the model did, against what the sources say

| # | Failure in t_a562a5eeff (trajectory evidence) | Anthropic source | Our prompt or skill today | Gap |
|---|---|---|---|---|
| 1 | Never called `load_skill`, so the per-page CSV and bbox routes it needed were never seen. The earlier perfect run did not load it either. | Claude.ai sp-opus-4-8 l.169: "the task involves creating, editing, or analyzing a file, the first tool call is `view` on the relevant SKILL.md ... before viewing the user's file, and before running any code." | SYSTEM working_method 5: "If a listed skill matches the task, call load_skill once before you start". The `load_skill` description gives "for example a Word, Excel, PowerPoint or PDF **deliverable**", which reads as output files only. | The wording is softer than Claude's, and the example steers away from analysing an input file. |
| 2 | Same as 1 (the trigger). | skill-creator SKILL.md l.67: Claude tends to "undertrigger" skills, so make the descriptions "a little bit pushy". Anthropic pdf skill: "Use this skill whenever the user wants to do anything with PDF files ... If the user mentions a .pdf file ... use this skill." | pdf-tools: "Use when the user shares a PDF and wants text, numbers or tables from it, ..." | Less assertive than Anthropic's own PDF skill. |
| 3 | 152-616 s: mapped subject numbers to subject names from summary pages 014-016 and 022-026. The user did not ask for this; the final answer still mixes subject names with "Col Y". | PBP "Avoid over-engineering. Only make changes that are directly requested or clearly necessary ... Don't add features ... beyond what was asked." Fable-5 guide: the model "can gather context and deliberate beyond what the task needs". | Nothing in SYSTEM about scope. | Missing. |
| 4 | Switched method three times: layout column probing, then parse_arrear.py, then parse_md.py (reading-order text for a table), then final_arrear.py, plus 4 patches. 77K thinking tokens; calls of 60-75 s. | PBP "Overthinking and excessive thoroughness": "choose an approach and commit to it. Avoid revisiting decisions unless you encounter new information that directly contradicts your reasoning." | Nothing. | Missing. (Prompt text only; the thinking budgets are an owner decision and stay.) |
| 5 | Wrote full-document parsers and ran them on all pages before checking one page against its image. Names came out one row off, then 0 students, then SW 0 students. | BP "Implement feedback loops: run validator, fix errors, repeat". BP "Create verifiable intermediate outputs": "analyze, create plan file, validate plan, execute, verify". | pdf-tools Verify step 3 compares rows with the page image only **after** extraction. The CSV route has no "one page first" step. | The check comes too late to catch a wrong parser. |
| 6 | Two of the parser rewrites came from choosing between many routes (2-space split, fixed character positions, bbox lines, `--bounds` grid, .md text). | BP "Avoid offering too many options": provide a default with an escape hatch. | pdf-tools Routes row 1: "Read `pages/NNN.md` first"; tables have 4 alternative routes. The attach note lists NNN.md first and layout.txt later. | No single default for a ruled table; row 1 points at the wrong file for tables. |
| 7 | A ruled grid table with stacked cells ("Absent" above "RA" in one cell) and multi-row records (one student over several semester rows and across pages). The parser lost the name-to-row alignment. | BP "Solve, don't defer": scripts handle the hard cases. BP "Provide utility scripts": more reliable than generated code. The Anthropic pdf skill uses `pdfplumber` `extract_tables` for ruled tables (cells come back whole). | `bbox_rows.py` gives visual lines; joining a stacked cell and carrying a record across rows and pages is left to the model. Gotcha l.41 covers wrapped rows for statements only. | The script defers the hard part to the model. pdfplumber is not in the sandbox. |
| 8 | Grounding sends every table to images: "or the page is a scan or a table, look at that page with view_pages". | PBP: "Replace blanket defaults with more targeted instructions"; CC1-08-15: use images when text would be unclear. | prompts.py:65 | Minor here (2 view_pages calls). Wording only; no source found for "or a table". |

**No gap found:**
- Description in third person; SKILL.md under 500 lines (55); forward-slash paths; packages listed under compatibility.
- Data kept in files, never in script source (the student run followed this).
- Absence and disagreeing-figures rules; parallel read-only calls (on in the UI).

## Fixes (each adapts the named source; nothing invented)

| Fix | Change | Source | Risk |
|---|---|---|---|
| F1 | SYSTEM working_method 5 becomes: "When the task reads, analyses, creates or edits a file and a listed skill covers that file type, your first tool call is load_skill for it, before reading the file or running code." `load_skill` description example: "for example reading or analysing a PDF, Excel or Word file, or making one". | Claude.ai sp-opus-4-8 l.169 (APP-05-30) | Adds one call (about 1.5K tokens of skill text) to every file task. |
| F2 | pdf-tools description gets a pushier trigger: "Use this skill whenever the user shares or mentions a PDF and wants anything from it (text, numbers, tables, lists, totals), or wants pages split, extracted or merged." | skill-creator l.67; Anthropic pdf skill description | The description grows by about 100 characters. |
| F3 | SYSTEM working_method gets a scope line: "Do what was asked and what it clearly needs; don't add extra work (extra lookups, columns or reports) beyond the request." | PBP avoid over-engineering; Fable-5 guide | Low. |
| F4 | SYSTEM working_method gets: "Choose an approach and commit to it. Change it only when a result contradicts it; if you are weighing two, pick one and see it through." | PBP overthinking (sample prompt, near verbatim) | Low. The thinking budgets are unchanged. |
| F5 | pdf-tools Steps, table route: "Parse ONE page first, write its CSV and compare it with that page's image (view_pages). Fix the parser until it matches, then run all pages." | BP feedback loops; BP verifiable intermediate outputs | Adds one view_pages call per task. |
| F6 | pdf-tools Routes: one default per table kind. "Ruled table or grid of cells: bbox route (default). Plain aligned columns: `-layout`." Row 1 becomes "Uploaded document: grep `pages/NNN.md` to find pages; read tables from `NNN.layout.txt` or bbox". | BP avoid too many options | Low. |
| F7 (owner) | One of: (a) add `pdfplumber` to the sandbox image and make its `extract_tables` the default route for ruled tables, as in Anthropic's pdf skill; or (b) extend `bbox_rows.py` with a grid mode that joins stacked words in a cell and carries a record across rows and pages. | Anthropic pdf skill; BP "solve, don't defer" | (a) changes the sandbox image. (b) is new script code. Both need the owner's call. |
| F8 | prompts.py:65: "or the page is a table" becomes "or a table's text columns do not line up". | PBP targeted instructions | Low. |

**Test plan after applying:**
- Run the same arrear prompt 3 times. Check that the first tool call is `load_skill(pdf-tools)`, the answer matches
  the reference (FT 34/55/100, SW 21/41/77), and the time and tokens per run.
- Add 3 trigger checks (TOOLS-32-07): a PDF table question (should load pdf-tools), "hi" (should not), and a docx
  edit (should load docx-writer).
