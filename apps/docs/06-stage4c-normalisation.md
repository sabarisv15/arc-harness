# Stage 4c: Question normalisation and Tanglish (2026-10-22/23)

**Goal:** fix the 50% wrongful-refusal rate on student-style questions (Stage 4b) without weakening the relevance gate.

## Design: rewrite as a fallback, not a replacement

```
question ─► detect language (ta | tanglish | en)
         ─► search + rerank + gate with the ORIGINAL question (threshold for its language)
              pass ─► answer as before (formal questions: no change, no extra latency)
              fail and language is ta/tanglish ─► Qwen rewrites into formal written Tamil
                     (temperature 0; technical terms copied, not translated; guarded)
                  ─► search + rerank + gate the REWRITE at its own threshold (−3.0)
                         pass ─► answer; the model sees the student's words plus the formal form
                         fail ─► refuse
```

- **Language detection** (`normalise.detect_language`):
  - Tamil script, including Tamil–English mixes with ≥3 Tamil characters, is `ta`.
  - Latin script containing common Tamil words (enna, eppadi, la, ah…) is `tanglish`.
  - Anything else is `en`.
  - It matches the labels on all 108 eval questions.
- **Tanglish** gets **Tamil** answers.
- **English questions are never rewritten.**
- **Rewrite guard** (`_plausible_rewrite`): the output is discarded if it runs more than 2.5× the question's length plus 40 characters, has more than two sentences, or contains no Tamil.

### Why the rewrite only fixes grammar
The first prompt let the 4B model rewrite freely. It was unsafe:

| Failure | Example |
|---|---|
| Invented terms | காஸ்பேரியன் பட்டை → "(Gastric band)"; apical dominance → அடிப்பகுதி முதன்மைப்படுத்தல் |
| Changed topic | the curie question (en06) → a question about geology |
| **Answered with a fabrication** | "கருந்துளை எவ்வாறு உருவாகிறது?" ("how does a black hole form?") → an embryo explanation ending "…கருந்துளை (blastocyst)". This would have reopened the black-hole hole |

The final prompt changes only wording and grammar and copies technical terms exactly. Its few-shot examples deliberately avoid eval topics.

**Still observed in the final version:**
- English terms are sometimes still translated, usually badly.
- **One rewrite changed the meaning (t03):** "what is it made of?" became "how does it work?", which produced a cited but off-question answer.

## Calibration (retrieve-only, all 108 questions)
- 27 questions failed the first gate and were rewritten.
- Answerable rewrites scored −6.3 to +1.47; 12 of 19 scored ≥ −3.83.
- Unanswerable rewrites scored at most **−4.26** (black hole in Tanglish).
- Formal Tamil questions come back unchanged, so they get no second chance (black hole, neutron star, first PM…).

**Chosen threshold:** `rerank_min.rewrite = −3.0`, a margin of 1.26 below the worst unanswerable. **Caveat:** it was tuned on the same 8 student-style unanswerable questions it is evaluated on.

## Results (3 runs each unless stated; `arcnave compare --dataset`)

### Student-style set (50)

| Metric | Rewrite off | **Rewrite on** |
|---|---|---|
| Correct | 43.7% (40.5–47.6) | **61.1% (59.5–61.9)** |
| Tamil (spoken / mixed) correct | 44.9% | 59.0% |
| Tanglish correct | 30.6% | **61.1%** |
| Casual English correct | 75.0% | 75.0% |
| Wrongly refused | 54.0% | 34.1% |
| **Unanswerable refused** | 100% | **100% (every run)** |
| Answer in a suitable language | 45.2% | 65.9% |
| Answered via the rewrite | 0 | 7–8 per run |
| Latency p50 / p95 | 1.6 s / 9.1 s | 6.3 s / 10.5 s |

The ranges do not overlap, so **the improvement is real**. p50 rises mostly because far fewer questions are refused instantly.

### Held-out set (14)
Unchanged: 90% correct and 100% refusals, both before and after (3 runs each).

### Textbook-style set (44): an apparent regression that turned out to be server state

| Run | Correct | Wrongly refused | Answers with no citation |
|---|---|---|---|
| Rewrite on, servers running for hours (3 runs) | 84.3% (80.6–88.9) | 12.0% | 5, 5, 2. **Runs 1 and 2 hit the identical 5 questions** |
| Rewrite **off**, servers freshly restarted | 88.9% | 2.8% | 1 |
| Rewrite **on**, servers freshly restarted | **88.9%** | **2.8%** | 1 |

- **The drop was not caused by the new code.** No textbook question used the rewrite, and with identical code a server restart removed it.
- **The cause** is a change in the long-running llama-server's behaviour: answers that are correct but carry no citation markers. The prompt cache is a guess, **not verified**.
- **This matters for schools,** where servers run all day. It needs a soak test (Stage 7) and probably a mitigation (see next steps).
- **In the fresh-server run,** the rewrite fired only for 5 unanswerable Tamil questions, and all were still refused.

## Other fixes in this stage
- **JSON log.** `arcnave.jsonl` had about 4,500 plain-text httpx lines breaking its one-JSON-per-line format; httpx and httpcore are now at WARNING.
- **Model client.** `models.chat` accepts a per-call `temperature` (rewrites use 0).
- **Evaluation.** Records `detected_lang`, `rewrite` and `gate_scores` per question, and adds an "answered via rewrite" metric. Tanglish is scored as answerable in either language.

## Remaining problems, in priority order
1. **Missing citations (~1–5 per 44 questions, worse on long-running servers).** Fill missing citations by scoring each sentence against the evidence with the reranker. Unsupported sentences are dropped. This costs about 0.5 s; the alternative is one retry (about 4 s). Also run a soak test.
2. **Tamil sentences carrying English science terms** (calorie, circuit, ethanol, group 18) are still refused. Map English terms to the textbook's own Tamil terms using its glossary pages (pdf 358–359), not model translation.
3. **Meaning drift in rewrites** (t03). Measure across runs; consider requiring the rewrite to keep every Latin-script term from the original.
4. **Latency.** p95 is about 10.5 s on student questions. Batch the claim checks; skip the second rerank when the rewrite equals the original.
5. **Independent validation.** Thresholds were tuned on assistant-written sets. Teacher-written, unseen questions are needed (Stage 5).
