# Stage 5: explained answers, the student chat UI, general chat (2026-10-23)

## Why
Students should understand the answer, not get the book passage back. The teacher review (`docs/10`) found the 27B
accurate but brief: it "seldom explains why". The owner asked for three things:
- a cited page plus an explanation with a fitting everyday example;
- a ChatGPT-like animated chat in the existing ArcNave Edu brand UI;
- general chat allowed, with only policy-breaking messages refused.

## Answer format (`answer_style = "explain"`, the default; `"plain"` is the Stage 4 answer)
The model writes three labelled parts (`EXPLAIN_PROMPT` in `answer.py`):

| Part | Source | Checks | Shown as |
|---|---|---|---|
| `BOOK` | the book's facts, in the model's own simple words | every sentence cited, the claim check (as Stage 4d) | text with page buttons `[பக். 12]` |
| `EXAMPLE` | **not from the book**: one everyday Tamil Nadu example | `check_example`: reranker link to the question / cited passages (`example_min`), then a YES/NO verifier call (`example_verify`); fails closed | marigold box "ARCNAVE example · not from your textbook" |
| `REMEMBER` | one exam point | cited, claim-checked | "Remember for the exam:" line |

- An answer still needs at least one valid citation. An example alone never makes an answer.
- `count_copied` counts BOOK sentences copied near-verbatim (80% or more as one run) from the evidence. The eval reports it as "answers with a copied sentence (%)".
- Eval scores `text + key_point`. The example is not book content. New eval rows: "example shown" and "copied". Old reports hide them.

## Chat server and UI (`uv run arcnave serve`, `web/`)
- **`web/`** is the ArcNave Edu student UI. It was copied from `arcnave-edu/sft/ui/public/` (Kulam & Marigold brand, AI-state animations, Source Serif answers, Tamil fonts, light and dark). The teacher dashboard was left out.
- ARCNAVE changes in `web/`:
  - `js/pages.js`: the page panel. A citation chip or a page button opens the textbook page image and the cited passage. No animation (Brand-Locked).
  - Hooks in `message.js` and `chat.js` (marked `ARCNAVE`).
  - Science starter questions and the page-panel strings in `i18n.js`.
  - Page-panel and example-box styles at the end of `app.css`.
- **`server.py`** speaks the subset of the tutor_core API contract this UI needs. Auth is "legacy" (no login: `/v1/privacy/notices` is 404).
  - Events: `start, phase:retrieving, phase:answering, context, admitted, delta*, final`.
  - It also supports resume (`Last-Event-ID`), Stop, `Idempotency-Key`, and `GET /v1/pages/{book}/{pdf_page}`.
- **Typing animation, honestly.** The answer is fully checked before anything is shown, then replayed one word per 25 ms. A sentence the claim check removes is never typed. The status line shows the real phases.

## General chat and the safety screen
- **Safety first:** `arcnave.safety.screen_input`, the rules-first screen copied from `arcnave-edu/backend/tutor_core/safety` (`src/arcnave/safety/README.md`), runs on every message.
  - Crisis, victim support, sexual, prompt injection, bullying request, abusive: the student gets the fixed reply in the UI's support card. The model is not called.
  - The crisis reply carries Tele-MANAS 14416.
- **Not in the textbook:** with `general_mode`, the chat gives a general answer (`GENERAL_PROMPT`).
  - It carries `answer_basis: "general"`, no citations, and the UI's "General answer, not from your textbook" label.
  - `verify_label` is `required` for definitions, laws, dates and exam-style questions, `optional` otherwise, and empty for small talk.
- **The relevance gate is unchanged.** General answers do not lower `rerank_min`. A fabricated answer can no longer pass as cited; it is shown as a general answer.
- **General answers are screened again.** One the screen marks as sexual is replaced by `output_replaced`. A sensitive topic (for example an academic question about self-harm) gets the helpline footer.
- **Eval and `arcnave ask` stay textbook-only** (refusal metrics unchanged). `general_mode` affects only the chat server.

## Verified (laptop, no model servers)
- **Unit tests:** 95 pass. They include the copied safety-screen tests and the explain and server tests with the pipeline faked.
- **UI check** in the browser with canned answers (`scripts/ui_preview.py`):
  - the lens, then quill, then stamp animation;
  - the word-by-word answer, page buttons, chips and the page panel with a real page image;
  - the example box in light and dark;
  - the general-answer label and the refusal card.
- **Colab notebook `05_chat_demo_27b_q4`** rehearsed on the success and `fail` paths. Notebooks 03 and 04 were re-rehearsed after the shared save-step change (summary written as UTF-8).

## Not verified before the Colab run (see Results below)
- Whether the 27B follows the three-part format, and how often it writes `NONE` or an example the verifier drops.
- `example_min = -6.0` is a guess. Calibrate it from the `example_check` scores in the 05 run.
- Whether "explain" changes correctness or citation precision against the plain 27B (`q38-27b-q4`). The 05 notebook runs **1 sanity round**; CLAUDE.md wants 3 rounds before any claim.
- The quality and safety of general answers. Only the rules-first screen and the prompt guard them. The backend's model-based second opinion was not copied.
- Real latency. The verifier adds one short model call per example.

## Results: notebook 05 on a Colab A100 (2026-10-23, 1 round; run `05_chat_demo_27b_q4-20261023-1724`)
This compares 1 explain round with the 3 plain rounds of notebook 03, so it is a sanity check, not a claim (CLAUDE.md: average 3 runs).

| | Plain 27B (03, mean of 3) | Explain 27B (05, 1 run) |
|---|---|---|
| Student set: correct | 68.3% | 69.0% |
| Student set: wrongly refused | 23.8% | 21.4% |
| Textbook set / held-out: correct | 100% / 100% | 100% / 100% |
| Not-in-book questions refused | 100% | 100% |
| Citation precision (student / textbook / held-out) | 0.92 / 0.97 / 1.00 | 0.86 / 0.93 / 0.95 |
| Answers with a sentence copied from the book | n/a | 6% / 14% / 10% |
| Latency p50, end to end (student / textbook / held-out) | 3.5 / 3.1 / 2.5 s | 6.2 / 7.7 / 6.2 s |

- **Correctness held.** All differences are within the ±2-question noise.
  - The student English slice drop (75% → 50%) is 1 question of 4: e02 is right but cites p.330 instead of p.331.
  - The same 9 student questions are still refused before the model is called (retrieval and gate).
- **Citation precision dropped a little.** The longer answers cite extra neighbouring or unrelated pages (ta20, h05, v01, v05). Every answer still cites at least one expected page wherever it was correct.
- **Latency about doubled.** The answer generation takes 6.8 s p50 instead of 3.6 s (three parts are longer), and the example check adds 1.9 s p50 (reranker plus the verifier call).
- **Examples:** shown on 43 of 79 answered questions (54%).
  - The model wrote `NONE` 14 times.
  - The reranker gate (`example_min = -6`) dropped 6. All 6 were plausible topics: Ohm's law, apical dominance, group 18, vestigial organs, Casparian strips, relative atomic mass.
  - The verifier said NO 16 times.
  - **The reranker scores do not predict the verifier.** Verifier-dropped examples scored from -5.9 to +2.8; kept ones had a median of -0.7. So `example_min` cannot be calibrated from these scores. The dropped example texts were not saved, so nobody can check whether the verifier was right.
- **Quality seen in the chat and the samples:**
  - Examples often repeat the question's own situation (s01 bus, s02 dusty room).
  - One wrong Tamil word: s03 has "மரபு" for the rail track.
  - The REMEMBER line often repeats a BOOK sentence.
  - The removed citations leave a space before the full stop.
- **Chat demo** on the Colab link:
  - **Worked:** 7 test questions (textbook, Tanglish, English, small talk, prompt injection).
  - **Stalled once:** a general answer stopped mid-typing (Class 11 Physics, moment of inertia), cause not found yet. On a later attempt, this same general-answer path completed.

## Next
1. Fixes from this run:
   - **Example:** must not repeat the question's own situation.
   - **REMEMBER:** a short keyword or formula, not a repeated sentence.
   - **Cleanup:** remove the stray space left by removed citations.
   - **Audit trail:** keep the dropped example's text in `example_check` and save `arcnave.jsonl` in notebook 05, so the verifier can be checked.
2. Teacher or LLM-judge review of the shown and dropped examples. Then decide whether to keep the reranker gate (it dropped plausible examples) and how strict the verifier should be.
3. Then run 3 rounds and compare with `q38-27b-q4`. Watch citation precision and latency.
3. Get the safety replies and lexicons reviewed: counsellor, Tamil speaker, teacher. They are DRAFT upstream too.
4. Fill in the school's counsellor contact (`safety/config.py`).
