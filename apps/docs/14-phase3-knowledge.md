# Phase 3 — Knowledge: Samacheer + NCERT 8–12, NCERT↔Samacheer map, informal-query retrieval (2026-10-24)

**Status:** in progress. Sections marked _pending_ are filled as the work lands. Nothing here is validated by a
teacher; see "What is not validated".

## 1. Scope

| In | Out |
|---|---|
| Samacheer (board `tn`): Science 8–10, Maths 8–12, Physics / Chemistry / Botany / Bio-Botany / Zoology / Bio-Zoology 11–12, Tamil and English medium | Vocational, commerce, arts, languages, Business Maths, Bio-Chemistry, Micro-Biology, Statistics; `*(1).pdf` download duplicates |
| NCERT (board `ncert`, English): Science 8–10, Maths 8–12, Physics / Chemistry / Biology 11–12 — chapters, appendices, supplements | NCERT prelims (`ps`: front matter), answers (`an`: exercises are not facts); NEET/JEE PYQ bank; model training; backend changes |

Selection and metadata come from folder and file names (`src/arcnave/catalog.py`, tests in `tests/test_catalog.py`):
**69 books, 20,005 PDF pages** — 50 Samacheer volumes and 19 NCERT books (216 chapter PDFs).

Not on disk, so not ingested: Samacheer 11th Chemistry Vol 1 (EM) and 9th Maths (EM). NCERT `_missing.txt` lists
`iecu1`, `iegp1` (the new Class 9 science/maths codes); Class 9 uses `iesc1` and `iemh1` (Ganita Manjari, 8 chapters).

## 2. Ingestion

### Metadata per chunk
`board` (tn | ncert), `class_level`, `subject` (canonical: Science, Maths, Physics, Chemistry, Botany, Bio-Botany,
Zoology, Bio-Zoology, Biology), `subject_group` (science | maths | physics | chemistry | biology), `medium` (ta | en),
`book_id`, `book_label` (e.g. "TN 12 Physics Vol 1 (TM)", "NCERT 11 Physics Part 1"), `unit` (= chapter number),
`chapter` (= chapter title), `printed_page`, `pdf_page`, `kind` (content | exercise), `part`, `route`.
The manifest and `pages.jsonl` also record `pdf_file`, `file_page` and `page_source` (slug | header | offset).

- **Samacheer book ids are unchanged** from Stage 3 (`10th_science_tm_text`), so existing eval sets stay valid.
- **NCERT book ids** are `ncert_<code>` (`ncert_keph1`). An NCERT book is its folder: chapter PDFs in order, then
  appendices; `pdf_page` runs across the whole book, `pdf_file`/`file_page` locate the page in its chapter PDF.

### Page structure: what had to change
The Stage 3 parser read one slug style (`10th_Science_TM_Unit-04.indd 43`). A survey of all 69 books found more
than 30 styles (`UNIT-1(XI-Physics_Vol-1).indd`, `12th_Maths_EM_Vol1_CH 1_Matrices.indd`, `XII U3-P-block.indd`,
`01_7 Matrices and Determinants.indd`, …); with the old parser most books would have produced **no chunks**.

| Change (`src/arcnave/pages.py`) | Why |
|---|---|
| Part from slug keywords (front, contents, answers, glossary, practical, competitive, appendix, author) before the unit number | `Glossary EM`, `Competitive Questions`, `Answers_Combine` are not lessons |
| Unit number from `unit/chapter/ch/U<n>`, then `01_<n> Title`, then a leading number | the 30+ slug styles |
| `Reprint 2026-27` lines removed; page numbers from a bare number line in the first/last lines | NCERT pages |
| `fill_printed_pages`: pages without their own number get pdf index + the offset most pages share (≥ 50 %), recorded as `page_source = offset` | NCERT chapter openers, figure pages |
| `section_units`: units from section numbers (`1.6 Functions`, `Example 1.11`) when < 30 % of pages have a slug | 11th Maths Vol 1 (EM) has no slugs |
| `printed_chapter_no`: NCERT chapter = most common `N` of `N.M` numbers | Part 2 books continue the numbering (`keph201.pdf` is Chapter 8) |
| Running titles: `Unit 1 …`/`அலகு 1 …` prefixes dropped; titles seen in more than one unit ignored (book headers); NCERT: recurring top lines, else the opener's upper-case title | chapter titles for citations and the embedding prefix |
| NCERT exercises: end-of-chapter `EXERCISES` / `Exercises` / `Let us enhance our learning` → rest of chapter; maths `EXERCISE 2.1` / `Figure it Out` → until the next numbered section | exercises are not facts |
| Samacheer exercise markers added: `Choose the correct or the most suitable answer`, `Multiple choice questions`, `பலவுள் தெரிவு`, `பொருத்தமான விடையைத் தேர்ந்தெடு` | 11th/12th and maths evaluation sections |

A dry run over all 69 books (`scripts/ingest_qa.py` → `data/books/ingest_qa.md`: parse + chunk, no OCR, images or
embeddings, ~5 min) then found, before the full ingest:

| QA finding | Fix |
|---|---|
| **0–3 % exercise chunks** in most 11th/12th Biology, Chemistry, Tamil-medium Physics and Tamil Maths books, and NCERT Class 9 Science: their evaluation sections (deliberately false statements, MCQ options) would have become evidence | A heading line `Evaluation` / `மதிப்பீடு` / `பயிற்சி வினாக்கள்` on its own is a strong marker (inline "மதிப்பீடு" in a sentence and "தன் மதிப்பீடு" self-check boxes are not); Tamil markers tolerate the doubled consonant of broken text layers (`தேர்ந்ததெடுத்து`) and `விடையினைத் / ஏற்புடைய`; NCERT `Revise, Reflect, Refine`, `End-of-Chapter Exercises`, `Exercise Set N.M`. After the fix these books have 5–21 % exercise chunks |
| 11th Bio-Botany (TM): 222 of 360 pages have no slug → dropped as "other" | `section_units` now runs for every Samacheer book: an unslugged page keeps the previous page's unit unless its section numbers move on (356/360 content pages after the fix) |
| Biology and Chemistry 11/12: running headers carry only the page number → no chapter titles | `toc_titles`: titles from the contents page ("2 Plant Kingdom 33"). Still untitled: 11th Zoology and Bio-Zoology (both media; contents page in another layout) and a few single units |
| NCERT Part 2 chapter numbers | see `printed_chapter_no` above |

Known leftovers: Samacheer Maths "பயிற்சி N.M / EXERCISE N.M" problem sets stay `content` (practice problems, not false
statements; only the MCQ section is marked); NCERT Class 8 Maths (`hegp1`) marks ~49 % as exercise because its
"Figure it Out" sets run to the next numbered section and its sections are unnumbered (safe, but loses recall).

**Check:** re-parsing 10th Science TM with the new parser gives the same part, unit and printed page on all 360 pages
and the same 23 unit titles as Stage 3.

### Timing test and estimate (2026-10-24, laptop: bge-m3 on the Radeon 780M, Vulkan)

| Book | Pages | OCR pages | Chunks (exercise) | Read + parse | Embed | Index | Total | s/page |
|---|---|---|---|---|---|---|---|---|
| `10th_science_tm_text` (TN, Tamil) | 360 | 1 | 1,286 (227) | 41.7 s | 117.3 s | 0.8 s | 160.0 s | 0.44 |
| `ncert_keph1` (NCERT 11 Physics Part 1) | 159 | 0 | 609 | 17.1 s | 57.8 s | 0.7 s | 75.7 s | 0.48 |
| `12th_physics_vol_1_tamil_medium_text` (TN, Tamil) | 352 | 0 | 1,020 (66) | 24.4 s | 96.5 s | 0.7 s | 121.8 s | 0.35 |

- Embedding dominates (~10.7 chunks/s); OCR was nearly absent in these books.
- **Estimate for all 69 books (20,005 pages): ~2.3 h** at 0.41 s/page. Unknowns that could add time: books with
  broken Tamil text layers (Tesseract at 300 dpi takes several seconds per page) and the FTS rebuild after each book
  as the table grows. Even at 3× it stays far below 24 h, so the whole selected set is ingested, in the order
  10th → 11th → 12th science, then maths, then 8th/9th.
- The `ncert_keph1` row above was the first run: its exercise detection fired on the chapter outline box
  ("… Summary, Points to ponder, Exercises") on each chapter's first page and marked 503/609 chunks as exercises.
  Fixed (the outline on a chapter's first page is ignored) and the book re-ingested in the full run.

### Ingested books
_pending (table from `data/books/*/manifest.json`: book, pages, OCR pages, chunks, exercise chunks, units, time)_

Run: `uv run arcnave ingest --corpus` (resumable: a book whose manifest has the same file hash is skipped;
`--only '<glob>'`, `--limit N`, `--dry-run`). One line per book is appended to `data/books/ingest_log.jsonl`.

## 3. NCERT taxonomy (`data/taxonomy/topics.json`)
_pending_

## 4. Samacheer → NCERT map (`data/taxonomy/samacheer_map.json`, `REVIEW.md`)
_pending_

## 5. Retrieval for informal and Tanglish questions
### Baseline (before any Phase 3 change; retrieve-only, 3 runs, fresh model servers)

| Set | answerable passing the gate | wrongly refused at the gate | unanswerable refused | hit@3 |
|---|---|---|---|---|
| Textbook (44) | 100 % | 0 % | 100 % | 100 % |
| Held-out (14) | 100 % | 0 % | 100 % | 100 % |
| **Student (50)** | 76.2 % | **23.8 % (10/42), identical in all 3 runs** | 100 % | 92.9 % |

Reports: `eval/reports/*-p3-before-r{1,2,3}-*`. The student-set figure matches the ~24 % of docs/10 for both the 4B
and the 27B: the refusals happen at the gate, before any model writes.

### Diagnosis
_pending_

### Fix and results
_pending_

## 6. Term and formula sheets
_pending_

## 7. `textbook_search` contract
_pending_

## 8. Evals
_pending_

## 9. What is not validated
_pending_
