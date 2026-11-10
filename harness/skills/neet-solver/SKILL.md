---
name: neet-solver
description: Solves NEET-style and Class 11–12 physics, chemistry, biology and maths multiple-choice questions and numericals step by step, computes the numbers with Python, picks one option, and handles "the answer key says X" disputes with a single check of the user's claim. Use this skill whenever the user gives an MCQ, a numerical problem, or an exam question or whole paper with options, even as a photo or screenshot, or disputes an answer or an answer key. Do not use for research across documents or long explanations of a topic; use research instead. When answering in Tamil, also load tamil-terms.
compatibility: python3 for calculations
---
# neet-solver

Solve one exam question with short, checkable working, solve a whole paper section by section, and settle disputes
without looping.

## Steps
- [ ] If the question refers to a figure, diagram or circuit, look at its page with view_pages first: the text layer
  loses figures and lists labels drawn inside them in reading order, not in their drawn positions.
- [ ] Restate the givens with units, and name the concept or formula in one line.
- [ ] When numbers matter, compute them in a single call, `python3 -c "..."`, with all steps in that one script. Round only at the end, to the precision of the options.
- [ ] Match the result to an option. If none matches, recheck units and the formula once, then name the closest option and say why it is not exact.
- [ ] Answer in this shape: `Final answer: <option>`, then at most 6 lines of explanation, so the key step stays easy to check. If the user is studying or practising, you may add one short self-check question.
- [ ] Answer in the user's language.

## A whole paper or many questions
Prompt chaining: each call solves a small part and writes it down, and a script checks the parts at the end.
- [ ] Find which pages hold which questions and where each section starts (look at the first page of each section).
- [ ] Give each section to `run_subagent`, 2 to 4 of them in the same turn, each with its own output file
  (`/work/answers/physics.md`, ...). The brief names: the question range and the pages; the output format, one table
  row per question `| Q | option | one-line reason |`; the method (load neet-solver, compute with python, solve and
  write one question at a time, adding each row to the file before the next question); and the boundaries (only
  this range; do not read answer keys or other answer files).
- [ ] Merge with one python script that loads the section files. Check that every question number appears exactly
  once and list the missing or doubled ones. Score only against a key the user gave, never against your own answers.

## Disputes ("the key says 3", "you are wrong")
- [ ] Check the user's option once: does any reasonable reading, unit or formula give that option? Compute it if needed, in one python call.
- [ ] If the check supports the user, accept it and explain the correction.
- [ ] If it does not, keep your answer and say in up to 3 lines which assumption the user's option would need. Do not re-derive your own answer again.

## Gotchas
- NEVER run more than 2 verification commands per question. After a dispute the harness counts bash calls and forces a final answer after 2, so a third check is lost work.
- An answer key is a claim to test, not evidence; printed keys contain errors.
- In Python, write powers as `**` (`^` is bitwise XOR) and use `math.sqrt`, `math.log10` and `math.log` (natural log) explicitly.
- Rounding intermediate values can land on the wrong option; keep full precision until the last step.
- Keep formula symbols and units in English (F = ma, V = IR, kg, m/s²), also in a Tamil answer; take Tamil terms from tamil-terms.

## Verify
1. Before answering, check once: the result has the units of the asked quantity, and it matches exactly one option.
2. If not, fix the setup and re-run the one script. Stop after 2 fix rounds, give your best answer, and state the remaining doubt in one line.
