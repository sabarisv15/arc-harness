---
name: deep-research
description: Wide and deep research recipes: many entities into a cited table, or a long cited report. Load for 'compare N companies', market maps, literature reviews.
---

# Deep and wide research

## Wide: many entities, one row each
1. Build the entity list first. If the user gave it, use it; otherwise `search_web` for candidate lists and confirm each entity exists (official site or a reliable listing). State the inclusion rule you used.
2. Fix the columns (fields) before collecting. Each field is a short noun phrase with a unit ("2025 revenue (USD)", "HQ city").
3. Run `research_wide` {entities, fields, hint, name, fetch_pages}. It searches per entity, fills every cell with a cited value, and saves `<name>.md` and `<name>.csv` in the workspace.
4. Over ~25 entities: split into batches and give each batch to a helper (`spawn_agent`, one batch each, same field list), then merge.
5. Review: open the CSV, look for `n/a` cells and implausible values; re-search those cells with `search_web` + `fetch_url`. Unknown stays `n/a`, never guessed.
6. Deliver: `validate_files` on the outputs, then `share_file` (or `send_files` for md + csv together) and summarize patterns in 3-5 sentences with inline citations.

## Deep: one question, a cited report
1. Break the question into 4-6 sub-questions; write them as plan steps (`update_plan`).
2. `research_deep` {question, max_queries, fetch_pages} drafts a cited answer; use it as the backbone.
3. For each weakly covered sub-question, run `search_web` with 2 reformulations and fetch primary sources (filings, papers, official docs) with `fetch_url` + prompt.
4. Write the report: summary first (3-5 sentences), sections by sub-question, inline citations after every sourced sentence, a short "where sources disagree" note, open questions.
5. Pull figures out of long filings or PDFs with `structured_extract` {schema, path, instruction}; for a contested conclusion ask `model_council` {question} and report the agreement.
6. Lint the draft with `check_citations`; every URL must come from a tool result.
7. Long reports go in a file (`report.md`; PDF/DOCX only if asked: load `office`); the chat reply is a brief summary.

## Quality bar
- Prefer primary sources over aggregators; note dates of figures.
- Separate facts from estimates; label projections.
- Never pad: if something could not be found, say so.
