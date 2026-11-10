# Stage 4g — Ceiling test: Qwen3.8-27B in the same pipeline (2026-10-23)

## Question
Is the 4B answer model what limits ARCNAVE?

## Method
- **The only change:** the answer model. Qwen3.8-27B UD-Q4_K_XL (unsloth GGUF, 17.6 GB, 4-bit) replaces Qwen3.5-4B Q4_K_M. Retrieval, relevance gate, normalisation, term map, claim check, auto-citation and the prompt are all unchanged.
- **Runs:** 3 rounds on fresh servers × 3 eval sets, on a Colab A100 (notebook `colab/notebooks/03_qwen38_27b_q4.ipynb`).
- **Compared with:** the Stage 4e laptop runs (`s4e-terms`).
- **Why this model:** Qwen3.8-27B is the model Perplexity's Portable Computer ships, in a 4-bit NVFP4 build.
- **Not a laptop candidate:** it needs about 21 GB of GPU memory with our other models; the RTX 4050 has 6 GB.

## Results (mean over 3 runs)

| Set | Metric | 4B (laptop) | 27B (A100) |
|---|---|---|---|
| Textbook (44) | correct | 92.6% | **100%** |
| | ↳ English | 83.3% | **100%** |
| | citation precision | 0.92 | **0.97** |
| | answers the model left uncited | ~2/run | **0** |
| Held-out (14) | correct | 100% | 100% |
| | citation precision | 0.86 | **1.00** |
| Student (50) | correct (scorer) | 71.4% | 68.3% |
| | wrongly refused | 24.6% | 23.8% |
| | answers the model left uncited | ~3/run | **0** |
| All sets | not-in-book refused | 100% | 100% |
| Latency p50 | (different hardware, not comparable) | 7.2 s (RTX 4050) | 3.1 s (A100) |

The 27B gave nearly the same results in every round, with very narrow ranges.

## Per-question reading (student set, where the scorer favoured the 4B)

| Question | What happened | Real loss? |
|---|---|---|
| s01 (bus brakes) | **27B is right and the scorer is wrong.** The 27B answers in written Tamil that the body *continues* moving, which is correct inertia. It is marked wrong only because the term நிலைமம் is missing. The 4B answer says the *external force pushes us forward*, which is wrong physics, and it was marked **correct**. | No |
| s03 (sound in air/water/iron) | 27B gives the right answer with all three speeds; marked wrong on key terms | No |
| t02 (Tanglish, sound in solids) | 27B **refused**: it judged the evidence insufficient although the right page was retrieved. It is over-cautious on Tanglish. | Yes |
| t11 (Tanglish, type 2 diabetes %) | 27B cited p.313 with a vague sentence; the 4B gave the 80–90% figure from p.314 | Yes |

**Gains for the 27B:**
- c02: answered correctly where the 4B refused.
- t12: answered correctly where the 4B got it right only some of the time.
- Textbook set: ta01, ta21, en02 and **en07** (the off-question Raman sentence is gone).

## Findings
1. **A bigger model writes better answers:**
   - every textbook question correct;
   - it always cites by itself, so the Tamil "forgot [n]" habit belongs to the small model;
   - higher citation precision;
   - no off-topic or wrong-physics sentences in the cases we checked.
2. **A bigger model does not fix the student set.** About 24% of student questions are refused by **both** models, because retrieval and the relevance gate fail on informal phrasing before the model is ever called. That is the main limit, and it is on the question/retrieval side.
3. **The scorer is too crude for this comparison.** Key-term matching marked a wrong-physics answer correct (4B, s01) and right answers wrong (27B, s01 and s03). Grading must improve before we trust small differences: teacher review, or the 27B as an offline judge during development only.

## Blind answer-quality rating (all 108 questions)
**Method:**
- For each question, the round-1 answers of both models were shuffled into A/B.
- Four blind raters, acting as Class 10 teachers, scored each answer 1–5 on correctness, completeness, grounding, language and overall, using the textbook text of the expected pages as reference.
- The raters were Claude subagents, not teachers.
- Files: `eval/ratings/2026-10-23-4b-vs-27b/` (ratings, A/B key, scripts, `summary.txt`).

| | 4B | 27B |
|---|---|---|
| Wins / ties | 12 | **44** (52 ties) |
| Correct (1–5) | 4.08 | **4.56** |
| Complete | 4.38 | 4.33 |
| Grounded | 4.26 | **4.69** |
| Language | 4.02 | **4.71** |
| Overall | 3.89 | **4.36** |
| Answers rated 4–5 overall | 77/108 | **95/108** |
| **Answered with a false statement** | **9** | **1** |
| Wrongly refused (answerable) | 10 | 10 |
| Not-in-book questions refused | all | all |

**False statements in 4B answers.** All of these passed the relevance gate and the claim check:

| Question | False statement |
|---|---|
| h08 | "I/V is the resistance R" (it is 1/R) |
| t04 | 1 kgf defined as the force giving 1 kg an acceleration of 1 m/s² (that is 1 N) |
| ta14 | relative *atomic* mass defined with a molecule's mass |
| ta13 | "Chadwick found the mass concentrated at the centre" (that was Rutherford) |
| en07 | Tyndall light has "new frequencies" (that is Raman scattering) |
| s01 | "external force pushes us forward" |
| v02 | Casparian strips "help water reach xylem" |
| e02 | rainwater harvesting works by "preventing seepage" (it allows seepage) |
| en02 | wrong list of breeding methods |

**The 27B's one partial error:** t11 lists Type 1 causes under Type 2.

**Shared wrong refusals:** 9 student questions are refused by **both** models although the answer is on the expected page: s07, s09, t05, t08, c03, c05, c08, c09, e01. On top of that, the 4B alone refused c02 and the 27B alone refused t02.

**Conclusions:**
- **The 4B states something false in about 8% of answers**, and the claim check does not catch it, because it tests whether a sentence is *related* to the cited text, not whether it is *true*. This is the most serious quality issue found so far. **The relevance-only claim check is not enough.**
- The 27B is clearly better on correctness, grounding and language.
- **Both models fail the same 9 student questions before answering**, which is a retrieval and gate problem.

## Teacher review (all 108 questions, by Claude in the main session, blind)
**Method:**
- The same A/B order as the subagent rating, so the review was blind.
- Every answer was scored 1–5 on correct, complete, grounded, language and **intelligence**: does the answer show understanding (explains why/how, links concepts) or just copy text?
- **Marks out of 100** are weighted: correct 40%, complete 20%, grounded 15%, language 10%, intelligence 15%.
- Files: `eval/ratings/2026-10-23-teacher-review/`.

| | 4B | 27B |
|---|---|---|
| Marks: all 108 questions | 83.5 (A) | **89.2 (A)** |
| Marks: student / textbook / held-out | 75.0 / 90.7 / 91.1 | **81.3 / 95.6 / 97.5** |
| Marks: the 77 questions both models answered | 86.7 | **94.7** |
| Wins / ties | 20 | **39** (49 ties) |
| Correct · grounded · language (1–5) | 4.17 · 4.44 · 3.98 | **4.56 · 4.78 · 4.69** |
| Intelligence (1–5) | 3.67 | 3.76 |
| Answers showing deep understanding (5) | **27** | 13 |
| Weak or no understanding (≤2) | 19 | 12 |
| Answers with a factual problem (not a refusal) | 14 | 3 |

**Agreement with the four subagent raters:**
- same winner on 94 of 108 questions;
- opposite winners on only one (c04);
- the **same 30 answers** flagged as wrong or false.

**Intelligence: two different styles**

| | 4B | 27B |
|---|---|---|
| Style | explains more: reasons, mechanisms, extra context | precise and brief: answers exactly what was asked |
| Strength | more answers show deep understanding | far fewer errors; cleaner textbook Tamil |
| Weakness | the extra sentences are also where the errors and repetition come from | its answers seldom explain why (only 2 "deep" answers on the textbook set) |

**For students, the 27B's accuracy matters more than the 4B's extra explanation:** a wrong explanation teaches the wrong thing.

## Decisions and next steps
- The laptop keeps the 4B; the 27B does not fit.
- **Next work targets the student-set refusals** (retrieval and gate for spoken Tamil and Tanglish), not the model.
- **Better grading:** add a stricter correctness check, for example the 27B as an offline judge on Colab, with doubtful cases sent to teacher review in Stage 5.
- **Possible small-model upgrades to test on the laptop's 6 GB:**
  - Qwen3.5-4B at Q6/Q8;
  - a prompt rule to answer in written Tamil;
  - a Tamil citation example in the prompt.
- **Planned: thinking on (Stage 4h).** All runs above had thinking **off** (`enable_thinking: false`, hard-coded until now).
  - New settings: `llm_thinking` (default off) and `llm_thinking_budget` (2048 tokens, added to the answer budget). Only the answer step thinks; the question rewrite never does.
  - Notebook `colab/notebooks/04_qwen38_27b_q4_think.ipynb`: the same 27B Q4 on an A100 with thinking on, compared with the thinking-off run above (`q38-27b-q4`). It also reports empty answers (reasoning used up the budget) and reasoning length.
  - Hypothesis: fewer false or partial statements (t11) and no over-cautious Tanglish refusal (t02). Not yet run.
