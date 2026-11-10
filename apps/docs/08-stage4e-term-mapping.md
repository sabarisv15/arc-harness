# Stage 4e — Book-grounded English → Tamil term mapping (2026-10-23)

**Problem (Stage 4d).** About 29% of student-style questions were still refused. Most of them were Tamil sentences carrying English science words ("calorie-க்கும்…", "factory-ல ethanol…"). The Tamil-medium textbook uses Tamil terms, so the relevance gate scored these questions low. Stage 4c showed that letting the model translate terms is unsafe (it invented "Gastric band").

**Change.** Terms come **only from the books**. `arcnave terms <book_id>` writes `data/books/<id>/terms.json`; it is not in git and can be rebuilt. Sources, in increasing priority:

| Source | Terms (10th Science TM) |
|---|---|
| Inline "Tamil (English)" pairs in lesson text, with the Tamil side trimmed to the English term's length and abbreviations skipped | 137 |
| In-chapter "Tamil - English" lists | 76 |
| Section headings paired by number with the **English-medium edition** ("1.2 INERTIA" ↔ "1.2 நிலைமம்"); 477 headings paired, short ones kept | 370 |
| Tamil-medium glossary pages, **OCR'd** because their text layer is fragmented | 92 |
| English-medium glossary pages ("Apical dominance - நுனி ஆதிக்கம்"), clean text layer | 106 |
| **Total after merging** | **580** |

- **Cleaning:** `clean_tamil` keeps only Tamil words (it drops "CH3CH2OH") and rejects fragmented text ("்ச உறுப்பு க ள்").
- **Pipeline:** only in the Stage 4c fallback, i.e. when a Tamil-script or Tanglish question fails the gate. The rewrite gets English terms replaced in the textbook's own style, e.g. `எத்தனால் (ethanol)`, longest match first. Formal questions are unaffected.
- **Switch:** `ARCNAVE_MAP_TERMS=false` turns it off.
- **Logging:** answers record `mapped_terms`.

## Coverage, and its limit
The mapping covers concept terms such as inertia, Ohm's law, Doppler effect, photosynthesis, nuclear fusion, apical dominance, ethanol and vestigial organs.

It does **not** cover the everyday English words students actually mixed in: calorie, circuit, current, resistance, radiation, pollen grain, Casparian strip, neuron. Tamil-medium textbooks rarely print the English word, so **no book source contains them.** None of the unanswerable topics (black hole, neutron star, quantum, supernova, machine learning) is in the map either, so mapping cannot turn them into book topics.

**Retrieve-only check (108 questions):** mapping changed 2 questions.
- **c04 (ethanol):** rewrite score −5.44 → **+0.12**, so it now passes the gate.
- **t10 (apical dominance):** −2.54 → −1.79; it already passed, but the model now sees the book's term.
- **No unanswerable question passed.**

## Results (3 rounds, model servers restarted before each round)

| Set | Stage 4d | **Stage 4e** | Notes |
|---|---|---|---|
| **Student-style (50)** | 65.9% (64.3–66.7) | **71.4% (69.0–73.8)** | Ranges don't overlap. The 2 mapped questions were correct in **all 3 rounds** |
| ↳ Tanglish | 63.9% | 72.2% | |
| ↳ Spoken / mixed Tamil | 65.4% | 70.5% | |
| ↳ Wrongly refused | 29.4% | 24.6% | |
| Textbook-style (44) | 90.7% | 92.6% | Mapping never triggered; the change is run-to-run variation |
| Held-out (14) | 100% | 100% | Mapping never triggered |
| **Refusal tests** | 60/60 | **60/60** | |
| Latency p95: textbook / held-out / student | 9.1 / 9.3 / 10.7 s | 9.4 / 9.3 / 11.6 s | Student p95 rises because more questions get a full answer instead of a fast refusal |

Medians rose by about 0.4–0.7 s on all sets, including the two where mapping never ran. That points to run-to-run or server variation rather than this feature (unverified).

## Where ARCNAVE stands (10th Science TM)

| Question style | Correct | Unanswerable refused |
|---|---|---|
| Textbook-style | ~93% | 100% |
| Held-out (unseen, formal) | 100% | 100% |
| Student-style | **~71%** (from 44% before Stage 4c) | 100% |

## Next
1. **Common English terms need another source.** Options:
   - a short teacher-made list (calorie → கலோரி, circuit → மின்சுற்று, …), quick to review;
   - the term maps of other Samacheer books, once they are ingested (Stage 7).
   - Model translation stays excluded.
2. **The remaining student failures:**
   - spoken Tamil the rewrite cannot rescue (s07, s09);
   - rewrite meaning drift (t03);
   - an off-question sentence passed by the claim check (en07).
3. **Soak test of long-running servers,** with and without `--no-cache-prompt`, to find the cause of the uncited-answer drift. The options are listed in the conversation and in the Stage 5 plan.
4. **Teacher review and teacher-written unseen questions** (Stage 5). Every threshold so far is tuned on sets written by the assistant.
