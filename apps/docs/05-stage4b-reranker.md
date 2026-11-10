# Stage 4b — Cross-encoder reranker: relevance gate and claim check (2026-10-22)

**Model:** `bge-reranker-v2-m3` (Apache-2.0), FP16 GGUF, served by llama-server `--reranking` on the RTX 4050 (port 8082). On the 780M it was too slow (4.2 s for 20 passages, vs 0.74 s on the 4050).
**Switch:** `ARCNAVE_USE_RERANKER=false` restores the Stage 4 baseline exactly.

## What changed in the pipeline

```
search (hybrid, top 20) ─► rerank(question, passage) ─► keep top 6
   ─► relevance gate: best score < threshold[question language] → refuse, no LLM call
   ─► evidence filter: only passages ≥ threshold go to the model (irrelevant evidence caused the black-hole drift)
   ─► generate ─► claim check: each cited sentence vs its cited passages; score < −3.0 → sentence dropped
```

| Setting | Value | Calibrated from |
|---|---|---|
| `rerank_min.ta` | −1.0 | Formal-set Tamil answerable ≥ +0.71; unanswerable ≤ −2.47 |
| `rerank_min.en` | −3.5 | Cross-lingual pairs score lower: English answerable ≥ −2.70; unanswerable ≤ −5.05 |
| `claim_min` | −3.0 | 133 real answer sentences scored against their cited passage (median +3.9) vs against a passage from another unit (max −2.99) |

**The claim check is only a coarse filter.** It reliably drops mistranslated or off-topic sentences (the en02 "rapid breeding" errors). It does **not** catch a fabricated sentence that shares words with its passage: the black-hole sentence scored −2.3 against the embryo page. It also dropped one correct summary sentence (ta10). The question-level gate is the main defence.

## Results: 3 runs per pipeline, re-scored with corrected labels
Regenerate with: `uv run arcnave compare "baseline=10th_science_tm-*baseline-*.jsonl" "reranker=10th_science_tm-s4b-rerank-r*.jsonl" --dataset eval/datasets/10th_science_tm.jsonl`

### Main set (44 questions, formal style)

| Metric | Baseline | Reranker |
|---|---|---|
| **Correct answers** | 83.3% (80.6–86.1) | **91.7% (88.9–94.4)** |
| Tamil correct | 92.3% | 94.9% |
| **English correct** | 60.0% (every run) | **83.3% (80–90)** |
| Retrieval hit@3 | 97.2% | **100%** |
| Wrongly refused | 9.3% | 4.6% |
| **Unanswerable refused** | 95.8% (one run answered one) | **100% (every run)** |
| Answer in the question's language | 90.7% | 95.4% |
| Citation precision | 0.85 | 0.90 |
| Latency p50 / p95 | 4.8 s / 6.6 s | 6.4 s / **9.2 s** |

The ranges do not overlap: the reranker's worst run beats the baseline's best. **The improvement is real, not noise.**

### Held-out set (14 questions, written before tuning)

| Metric | Baseline | Reranker |
|---|---|---|
| Correct answers | 90% (80–100) | 90% (90–90) |
| **Unanswerable refused** | **75%. The neutron-star question got a fabricated, cited answer in all 3 runs** | **100%** |
| Latency p95 | 6.6 s | 8.4 s |

Answer accuracy does not improve on unseen questions (n=10, so one question equals 10 points). **The safety gain does carry over to unseen data.** h01 (Ohm's law) was refused in all 3 reranker runs because the model wrote no citations. This is consistent, so it is not noise, and still needs investigating.

### Student-style set (50 questions: spoken Tamil, Tanglish, code-mixed, vague, casual English; 1 run each)

| Metric | Baseline | Reranker |
|---|---|---|
| **Correct answers** | 38.1% | **47.6%** |
| Tanglish correct | 16.7% | 41.7% |
| Retrieval hit@3 | 54.8% | **90.5%** |
| **Wrongly refused** | 52.4% | **50.0%** |
| Unanswerable refused | 100% | 100% |

| Style (reranker) | Correct | Refused by the gate | Retrieval hit@3 |
|---|---|---|---|
| Vague / single term (uses textbook vocabulary) | 6/6 | 0 | 6/6 |
| Casual English | 3/4 | 1 | 3/4 |
| Tanglish | 5/12 | 6 | 11/12 |
| Spoken Tamil | 3/10 | 7 | 9/10 |
| Code-mixed Tamil + English | 3/10 | 7 | 9/10 |

**Diagnosis.** 20 of 21 wrongful refusals come from the relevance gate. Retrieval finds the right page, but the cross-encoder scores informal phrasing against formal textbook prose at −3 to −7. That is the same range as unanswerable questions in the formal set. When the gate does let a question through, 20 of 21 answers are correct.

**Conclusion.** Every evaluation set before this one overstated real-world performance, because those questions were written in the textbook's own style. The thresholds are calibrated for formal questions. Lowering them is not an option: it would re-admit the black-hole and neutron-star fabrications.

Two side findings:
- **Tanglish is detected as English** (Latin script), so it gets the English threshold and an English answer.
- **Latency.** The p50 is low for refused questions because no LLM call is made.

## Next steps
1. **Question normalisation (highest priority).** Have Qwen rewrite the student's question into formal textbook Tamil before reranking (e.g. "மலை பக்கத்துல கத்துனா…" → "எதிரொலி என்றால் என்ன?"). Gate on the normalised form. Then re-run all three sets to check that refusals stay at 100%. Risk to test: the rewrite might add knowledge or change the meaning.
2. **Tanglish handling.** Detect Latin-script Tamil and answer in Tamil (or the student's choice).
3. **Latency.** Batch the claim-check sentences into one rerank request.
4. **Investigate h01.** It is consistently uncited under the reranker.
5. **Stage 5 items** (reranker bake-off with Qwen3-Reranker, teacher-reviewed claim labels, a regression suite with fixed seeds, teacher-written unseen questions). These are agreed in principle, not yet scheduled.

## Label fixes applied by re-scoring (both pipelines equally)
- **ta09** now also accepts pdf 57; the section on parallel resistors starts there. Saved runs are re-scored with `arcnave compare --dataset`, so a label fix never favours one configuration.
