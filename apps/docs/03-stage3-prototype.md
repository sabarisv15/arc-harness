# Stage 3 — One-textbook RAG prototype (2026-10-22)

**Book:** `10th_Science_TM_Text.pdf` (Class 10 Science, Tamil medium, 360 pages).
**Status:** working end to end on the dev laptop. Unit-tested, and smoke-tested with 6 questions. **Not yet evaluated** on a labelled question set (Stage 4).

## Pipeline

```
ingest:  PDF ─► per page: pypdfium2 text ─► defect count ─► normalise ─┬─► (heavily broken) Tesseract tam+eng
                                                                       └─► slug/header parse: unit, printed page
         ─► unit titles (header vote) ─► exercise split (evaluation sections) ─► sentence chunks (never cross pages)
         ─► bge-m3 embeddings (780M) ─► LanceDB: vectors + FTS ;  pages.jsonl (review queue) ;  page JPEGs
ask:     question ─► embed ─► hybrid search (vector + FTS, RRF), lesson content only
         ─► evidence gate (best cosine < 0.50 → refuse, no LLM call)
         ─► Qwen3.5-4B (RTX 4050) with numbered evidence ─► refusal detection ─► citation validation
         ─► answer + [unit · chapter · printed page] citations ;  JSON log per stage (trace id)
```

| Module | Responsibility |
|---|---|
| `tamil.py` | Repair rules (`U+FFFD` inside vowel signs, split/duplicated marks, ZWNJ) and defect counting |
| `pages.py` | Samacheer page structure: InDesign slug, running headers, printed page, unit titles, exercise-section detection |
| `ocr.py` | Tesseract fallback at 300 dpi |
| `chunk.py` | Sentence-aligned chunks, 900 chars with 150 overlap, one page per chunk |
| `store.py` | LanceDB table, FTS index, hybrid retrieval with reciprocal-rank fusion |
| `answer.py` | Evidence gate, prompt, refusal and citation validation |
| `ingest.py`, `cli.py`, `config.py`, `log.py`, `models.py` | Orchestration, CLI, settings, JSON logs, model clients |

## Ingestion results

| Metric | Value |
|---|---|
| Pages | 360: 333 unit, 16 practical, 2 glossary, 8 front matter, 1 author |
| Printed-page mapping | 352/352 content pages via the slug (offset 8) |
| Unit titles | 23/23 recovered from running headers |
| Page routes | 164 clean text, 195 repaired by rules, 1 OCR (p.79, 17 split-sign defects reduced to 0) |
| Symbol-heavy pages (equations, special glyphs) | 6, flagged in `pages.jsonl` |
| Chunks | 1,286. **227 are exercise** chunks, excluded from answer evidence |
| Exercise sections detected | 23/23 units, split mid-page at the evaluation heading |
| Time | 152 s total, of which 121 s is embedding |

## Smoke test, after fixes

| Question | Status | Citation(s) | Check |
|---|---|---|---|
| கதிரியக்கம் மனிதர்களுக்கு என்ன தீங்கு செய்யும்? | answered | p.83 (Unit 6), p.310 (Unit 21) | Blood-cancer claim verified on p.83 |
| நியூட்டனின் இரண்டாம் இயக்க விதியைக் கூறுக. | answered | p.6 (Unit 1) | Matches the textbook definition |
| What is the speed of sound in air? (English question, Tamil book) | answered | p.68–69 (Unit 5) | Correct (330 m/s); includes some filler sentences |
| ஒளிச்சேர்க்கை என்றால் என்ன? | answered | p.177–178 (Unit 12) | Correct |
| இந்தியாவின் முதல் பிரதமர் யார்? | refused | — | Evidence gate, similarity 0.42 |
| Who won the 2022 FIFA World Cup? | refused | — | Evidence gate, similarity 0.37 |

Latency was 4.0–5.9 s per answered question; refusals take about 0.6 s because no LLM call is made.

## Problems found and fixed during Stage 3
1. **Exercises poisoned the evidence.** The first run answered "sound travels faster in air than in solids", taken from a deliberately false *true/false* exercise item (`சரியா, தவறா`). Fix: detect each unit's evaluation section (`மதிப்பீடு` / `சரியான விடையைத் தேர்ந்தெடு` plus a second marker), label those chunks `kind=exercise`, and answer from `kind=content` only.
2. **Tamil answers came back without citations.** Fix: give an example in the system prompt and repeat the citation rule at the end of the user message. Answers with no valid citation are returned as `status=uncited` and must not be shown to students as verified.
3. **Index schema change.** `replace_book` now rebuilds the table when the schema changes and only this book is indexed. Otherwise it stops with instructions.

## Known limitations (for Stage 4)
- **No labelled evaluation yet.** Retrieval hit-rate, citation correctness and refusal accuracy are unmeasured beyond 6 questions.
- **Evidence-gate threshold is a guess.** 0.50 separated these 6 questions, but it needs calibrating on a labelled set.
- **Filler sentences.** The model sometimes adds meta sentences ("No other value is mentioned [1]").
- **Equations.** The 6 symbol-heavy pages are flagged but not yet handled; answers do not show page images yet.
- **OCR word errors.** These remain on OCR'd pages (e.g. `டுசய்தல்`). Such pages are listed in `pages.jsonl` for human review.
- **Tamil keyword search.** The `simple` FTS tokeniser is unvalidated on Tamil.
- **Only one book.** Multi-book filtering (class, subject, medium) exists in the schema but is untested.
