# Stage 4d: Auto-citation (2026-10-23)

**Problem (Stage 4c).** The model often writes correct, grounded answers without any `[n]` markers. The rule "no citation, no answer" turned these into refusals. This happened 1–2 times per 44 questions on fresh servers and up to 5 on long-running ones.

**Change.** `answer.check_claims` now verifies every sentence with the cross-encoder:
- **Cited sentence:** kept only if its cited passages score ≥ `claim_min` (−3.0). This is unchanged.
- **Uncited sentence (new):** cited to its best-scoring retrieved passage if that passage scores ≥ −3.0; otherwise **dropped**.
- **Short fragments:** sentences under 20 characters (e.g. "அவை:", "they are:") make no checkable claim and are kept as-is.
- **Refusal:** an answer is still refused if no cited sentence survives.
- **Switch:** `ARCNAVE_AUTO_CITE=false` restores the Stage 4c behaviour.
- **Logging:** each answer records `auto_cited` (number of sentences) and `raw_uncited` (the model gave no citation at all). That allows a **paired counterfactual**: the same generations scored as if auto-citation were off, which removes the model's sampling noise from the comparison.

## Method
- **3 rounds**, with all model servers **restarted before each round**; each round ran all three sets.
- **Compared against** Stage 4c (3 runs, servers not restarted) and against the paired counterfactual in the same runs. The paired counterfactual is the cleaner measure.

## Results (3 runs each)

| Set | Stage 4c | Stage 4d, without auto-citation (paired) | **Stage 4d** | Paired gain |
|---|---|---|---|---|
| Textbook-style (44) | 84.3% (80.6–88.9) | 87.0% | **90.7% (86.1–94.4)** | +3.7 |
| Held-out (14) | 90.0% | 93.3% | **100% (every run)** | +6.7 |
| Student-style (50) | 61.1% (59.5–61.9) | 58.7% (54.8–64.3) | **65.9% (64.3–66.7)** | +7.2 |

| Other metrics | Textbook | Held-out | Student |
|---|---|---|---|
| Wrongly refused, before → after | 12.0% → **0.9%** | 10% → **0%** | 34.1% → 29.4% |
| **Unanswerable refused** | **100%** | **100%** | **100%** |
| Answer in a suitable language | 99.1% | 100% | 70.6% |
| Latency p95 | 9.1 s | 9.3 s | 10.7 s (≈ unchanged) |

- **Safety held:** 60 of 60 refusal tests passed (20 unanswerable questions × 3 rounds).
- **18 answers rescued** across the 9 runs (the model gave no citation; auto-citation saved them). 16 were correct; the other 2 are below.
- **h01 is fixed.** The held-out Ohm's-law question, refused in every Stage 4b/4c run because it had no citations, was rescued in 2 of 3 runs.
- **Student scores are now stable** across runs (64.3–66.7%). The model's own citation rate varies a lot: 1 to 6 uncited answers per student run.
- **Server restarts help on their own.** Stage 4d without auto-citation (87.0%) is above Stage 4c on long-running servers (84.3%), which is consistent with the Stage 4c diagnosis.

### The 2 imperfect rescues
- **s03 is a scoring artefact.** The answer gives the speeds in iron, water and air correctly, but lacks the key term "திட" (solid).
- **en07 (Tyndall effect, round 1) is genuinely partly wrong.** The answer adds that the scattered light "contains new frequencies". That describes the **Raman effect**, in the next paragraph on the same page (p.27). Auto-citation cited it to p.27 because the page really does say it.

**Limitation:** auto-citation confirms that *a passage contains* the claim. It does not confirm that the claim *answers the question*. This is the same blind spot as the cited-sentence claim check. A sentence-vs-question relevance check is a possible future refinement; the question-level gate remains the main defence.

## Where ARCNAVE stands (10th Science TM, fresh servers)

| Question style | Correct | Unanswerable refused |
|---|---|---|
| Textbook-style | ~91% | 100% |
| Held-out (unseen, formal) | 100% | 100% |
| Student-style (spoken Tamil / Tanglish / mixed) | ~66% | 100% |

## Next
1. **Tamil sentences carrying English science terms** (calorie, circuit, ethanol, group 18) are now the largest cause of student-set refusals: 29% of answerable questions, mostly gate refusals. Map the terms using the textbook's own glossary (pdf 358–359), not model translation.
2. **Meaning drift in rewrites** (t03) and **off-question sentences** (en07). Consider a sentence-vs-question relevance check.
3. **Soak test** long-running servers (Stage 7). Auto-citation masks the symptom, but the cause is not understood.
4. **Teacher review** of all datasets, plus teacher-written unseen questions (Stage 5).
