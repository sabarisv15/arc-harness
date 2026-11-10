# Qwen3.8-27B on the NEET (UG) 2026 re-exam paper

**Question.** How many of the 180 NEET questions does the 27B answer correctly when it sees each question as it is printed?

**Set-up.** Colab notebook 08 (`scripts/neet_eval.py`), 2026-10-24, A100-SXM4-40GB, `Qwen3.8-27B-UD-Q4_K_XL.gguf` with
its vision projector (`mmproj-F16.gguf`; the one-question vision check passed), 4 slots x 32k, model-card sampling.
The paper is Aakash's "Questions & Answers" PDF for the 21 Jun 2026 re-exam, code 50 (`scripts/neet_extract.py` ->
`data/neet_2026_re/`, not in git): each question is cropped from the page with its answer line painted white and sent as
an image plus the PDF's extracted text. Thinking off (6,144-token cap), then on (24,576). NEET marking: +4 right, -1
wrong, 0 unanswered; Q26 and Q157 are bonus (+4, left out of the accuracy), Q159 accepts (1) or (3).
Results: `arcnave-lab/runs/08_neet_27b_q4/` (report.md, results.jsonl).

## Results

| | marks /720 | right /178 | Physics | Chemistry | Botany | Zoology | figure qs | mean time |
|---|---|---|---|---|---|---|---|---|
| thinking off | **677** | 169 (94.9%) | 42/44 | 41/45 | 44/45 | 42/44 | 23/26 | 48 s |
| thinking on | **685** | 171 (96.1%) | 43/44 | 41/45 | 44/45 | 43/44 | 24/26 | 60 s |

(4 questions in parallel. Physics and Zoology have 44 scored questions: one bonus each.)

- Wrong with thinking off: 12, 33, 51, 60, 116, 137, 173; no answer (hit the 6,144-token cap): 76, 82.
  Wrong with thinking on: 42, 51, 60, 70, 89, 120, 176. Only 51 (rounding to three decimals) and 60 (zero-order
  kinetics) are wrong both times.
- Vision worked: figure questions scored 88-92%, and the replies read reaction schemes (Q46: benzene → acetophenone →
  haloform) and graph options from the image.
- No answer leaked from the input: no extracted text contains "Answer (", and the answer lines are painted out.

## Answer quality (all 360 replies measured, a sample read in full)

| | thinking off | thinking on |
|---|---|---|
| reply the student sees | median 266 words (p90 851): every step written out | median 84 words (p90 134): the working is in the hidden reasoning, the reply is a short clean derivation |
| tokens per question | median 516, p90 1,827 | median 666, p90 2,771 |
| last line exactly `Answer: (k)` | 176/180 | 180/180 |
| visible second-guessing ("wait", "actually", ...) | 16 replies with 5 or more (Q4: 8, while counting pipe nodes) | none |
| ran away | Q76 (27k characters, re-drawing Newman projections), Q82: no answer | none |

- **Right answers are reasoned, not guessed:** the replies read set the problem up, derive the result and match it
  to an option (Q6 average speed with the turning point at t = 3 s; Q1 friction integral; Q46 Friedel-Crafts then
  haloform, read from the reaction scheme in the image). Thinking on gives the better student-facing answer: the same
  steps in a third of the words (Q4: off wrote 4,683 tokens of visible back-and-forth, on wrote 8 clean lines).
- **Wrong answers are stated just as confidently**, with no hint of doubt, and most miss an NCERT convention rather
  than the physics or chemistry: rounding a trailing 5 to the even digit (Q51: 17.014, not 17.015), the rate of
  2A → B counting the factor 2 (Q60: 0.75 min, not 1.5), one Calvin turn fixing one CO₂ (Q116 off: said 6 turns for
  3 glucose; key 18), zona pellucida as the covering at ovulation (Q173 off: chose zona radiata). Q176 (assertion-reason)
  is a judgement call where the model's argument is defensible.

## Every wrong answer and why

14 questions went wrong in at least one mode; only 2 in both. Every reply was read.

| Q | wrong in | model / key | cause |
|---|---|---|---|
| 51 | both | 17.015, 21.024 / 17.014, 21.024 | NCERT rule: a dropped 5 rounds to the even digit |
| 60 | both | 1.5 min / 0.75 min | rate of 2A → B is −½ d[A]/dt: missed the factor 2 |
| 116 | off | 6 turns / 18 | said one Calvin turn makes one G3P (it fixes one CO₂; 6 turns per glucose) |
| 137 | off | proteases / alkaline pH | NCERT says activated "due to the alkaline pH"; the model quoted NCERT wrongly ("by proteolytic enzymes") |
| 173 | off | zona radiata / zona pellucida | NCERT term; reasoned that "covering" means the outermost layer |
| 120 | on | primrose axile, tomato free central / the reverse | wrong NCERT examples, presented as "NCERT lists Lemon, Primrose, China rose" |
| 12 | off | graph (3) / (1) | figure: chose the line extended below the axis |
| 33 | off | E_B < E_C / E_B = E_C | figure: took B to be inside the conductor |
| 42 | on | W₂ > W₁ = W₃ / W₃ > W₂ > W₁ | figure: read the diode directions wrongly |
| 70 | on | R not the explanation / R explains A | assertion-reason judgement; the model's argument is defensible |
| 89 | on | by dipole moment / by H-bonding | "polarity" defined by dipole moment (acetone 2.88 D > ethanol 1.69 D) instead of the key's sense |
| 176 | on | R not the explanation / R explains A | assertion-reason judgement; defensible |
| 76, 82 | off | no answer | still working when the 6,144-token cap stopped it (Q76: 27k characters) |

- **Textbook fact or convention: 6** (51, 60, 116, 137, 173, 120). Twice the model backed its wrong answer with a
  made-up NCERT quote (137, 120): the most dangerous kind for a student, and exactly what ARCNAVE's cited, retrieved
  textbook evidence is for.
- **Reading the figure: 3** (12, 33, 42). The crops are legible (checked by eye); the model misread a detail the other
  mode read right: Q33 off says B is "within the grey shaded region" (it is just outside the sphere), Q42 on missed the
  break in the D₂ branch (open circuit), Q12 off described graph (1) correctly and still picked (3). No question was
  wrong because it was not visible: in the text-only questions every reply restates the question correctly. **Judgement or definition: 3** (70, 89, 176). **Token cap: 2** (76, 82).
- The two modes fail on different questions: a question is wrong in both only twice. Asking twice (off and on) and
  re-checking when the answers disagree would have caught 12 of the 14.

## Caveat: the paper may be in the training data

Qwen3.8-27B was published on 2026-08-05, six weeks after this exam (2026-06-21), when the paper and several
institutes' keys were already online. One reply shows it: on Q42 (thinking off) the model wrote "If the answer key says
(3), then there must be a reason…" and chose (3), the key's answer, which its own working had not reached; with
thinking on it reasoned to (4). So these scores are an upper bound on the model's own problem solving. A fair check:
the same questions with changed numbers and reordered options (scored by recomputing the answer), or a paper set after
the model's release.
