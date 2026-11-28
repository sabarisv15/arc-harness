# Harness vs model: where the lost points went (2026-11-26 runs, Rust harness, qwen3.8-flash)

Owner: "harness vs model thapu differentiate panu". Every lost question / task was read from its trajectory digest
(question, tool counts, error signals, final reply, test output) and given ONE primary cause. One reviewer, no second
opinion. Digest scripts and data: `bench\gaia\results\gaia3_results.tgz`, `bench\tb\results\tb_{a,b}_results.tgz`.

Categories: **Model** = knowledge, reasoning, reading or the task is beyond it in the time. **Harness gap** = a process
mistake a harness mechanism could catch. **Harness bug** = the harness did something wrong. **Key / verifier** = the
answer key is wrong, disputed or out of date, or the task's verifier cannot run.

| | Lost | Model | Harness gap | Harness bug | Key / verifier |
|---|---|---|---|---|---|
| GAIA validation (132/165) | 33 | 18 (55%) | 7 (21%) | 0 | 8 (24%) |
| Terminal-Bench 2.1 (61/89) | 28 | 21 (75%) | 4 (14%) | 0 | 3 (11%) |

Upper bound if every harness gap were closed (not a forecast): GAIA 139/165 (84.2%), TB 65/89 (73.0%).
Run 2 (Python harness, 31 lost): model 15, harness gap 5, harness bug 1, environment 4, key 6.

## GAIA: 33 lost
**Harness gap, answer form (6): the right value in the wrong form.**
- 708b99c5 "Its citation count (...)" for "Citations"; e1fc63a2 "17000" where the question asks "how many thousand hours"
  (17); f2feb6a4 address + price for the price. All three were lost the same way in run 2.
- bda648d7 "St. Petersburg" although the question says "without abbreviations"; 0512426f "100 million" for 100000000;
  da52d699 names the right book in the reply but ends without the `FINAL ANSWER:` line. Right in run 2.

**Harness gap, run not bounded (1):** 3da89939 ran 2 h 50 min with no wall limit and was stopped (right in the smoke
after 44 min).

**Key wrong, disputed or out of date (8):** 7dd30055 (key 1.456 Å for "nearest picometer"; 1.46 is right),
ded28325 (key has the typo "Ploybius"), 9f41b083 (one figure label says "Nuclear"; key 0), c365c1c7 (Quincy = the
former Braintree), f0f46385 (Timor-Leste joined ASEAN in 2025), bec74516 (ORCID pages changed), ecbc4f94 (one image
since deleted from Commons), 72e110e7 (BASE's live index is not the 2020 one).

**Model (18):**
- reasoning or calculation (10): 4d51c4bf (missed "back of the house"), 0bb3b44a (read 50 as 5), 14569e28,
  c526d8d6, c3a79cfe (skipped two stations), e29834fd (said no Survivor winner won twice), 72c06643, b2c257e0,
  8d46b8d6, 5f982798.
- wrong page or source (3): 2dfc4c37, 8131e2c0, 384d0dd8 (this reply is also written in Chinese).
- misread the question (3): 624cbf11 (gave the headstone itself, not the one in the background), 983bba7c
  (counted humans as animals), 0a3cd321 (kept Venezuela after calling its figures an artifact).
- image / video content (2): 9318445f, 00d579ea.

Against run 2 on the same 164 questions: 122 right in both, 19 wrong in both, 12 right then and wrong now, 10 wrong
then and right now. Of the 12 new losses 7 are model, 3 answer form, 2 key.

## Terminal-Bench 2.1: 28 lost
**Verifier cannot run (3), 0 whatever the agent does:** qemu-alpine-ssh, qemu-startup (the test script's
`apt-get install curl` gets 404 from Debian bullseye-security), polyglot-rust-c (apt in that image: no gpgv,
"repository is not signed"). All three agents were also unfinished at the time limit.

**Harness gap (4):**
- thinking not bounded (3): adaptive-rejection-sampler (the first call thought for 750 of 870 s before the stall
  detector cut it; 2 tool calls in the whole run), schemelike-metacircular-eval (calls of 1,020 s and 609 s,
  34,770 and 26,365 thinking tokens, of 2,328 s), model-extraction-relu-logits (one call 499 of 870 s).
  The Model Studio rows (template dashscope) send no thinking budget.
- destructive step (1): db-wal-recovery opened the database before copying the WAL and lost it (same as 2026-11-03).

**Model (21):**
- finished, tests fail (12): bn-fit-modify, extract-elf, extract-moves-from-video, filter-js-from-html,
  install-windows-3.11, largest-eigenval, mcmc-sampling-stan, mteb-retrieve (took "5th highest" as the best match),
  protein-assembly, pypi-server, raman-fitting, train-fasttext (accuracy just under 0.62).
- out of time with normal call lengths (9): chess-best-move (finds one of the two mates, 3 of 3 runs),
  gcode-to-text, gpt2-codegolf, make-doom-for-mips, make-mips-interpreter, path-tracing-reverse, pytorch-model-cli,
  query-optimize (its verifier then timed out), tune-mjcf.

## Harness-side factors that are not a primary cause above
- Time: 15 of the 28 failed TB trials ended at the time limit (budget stop or Harbor kill); 7 of the 61 passes did.
- Long single calls: 6 of 28 failed trials had one model call of 25% of the deadline or more; 3 of 61 passes.
- The one save step after a budget stop was refused twice by "read the file before you write it" (chess-best-move,
  query-optimize's status file); neither changed the outcome.
- polyglot-rust-c spent 795 of 870 s in two thinking calls (23,050 and 13,178 tokens) and wrote nothing.
- GAIA tool crash record: `read /tmp/red.png` (bwrap gives each command its own /tmp).

## Harness-gap fixes tried on the lost items (2026-11-26, 11:01-11:40 UTC, bench configs only)
Each fix adapts a documented Claude practice; each was re-run only on the items it targets plus controls, one run
each. One run per item does not separate a fix from run-to-run variation; where the trajectory shows the fix acting,
that is said.

| gap | fix (source) | re-run | what the trajectories show |
|---|---|---|---|
| GAIA answer form (6) | Stop hook `gaia/gaia_stop_hook.py`: no `FINAL ANSWER:` line -> back to work; form judge, 3 votes, all must object (Claude Code hooks: Stop hook exit 2; prompt-hook `{"ok": ...}` pattern) | 5 of 6 right; 7 of 7 controls right | hook blocked 2 of 14: 0512426f "100 million" -> "100000000" (right), 708b99c5 "Citation count — the YOLO ... 50183" -> "Number of citations" (key "Citations", scored wrong). e1fc63a2, bda648d7, f2feb6a4, da52d699 were right at the first stop: variation, not the hook. No right answer blocked. |
| GAIA run with no limit (1) | `budget.max_steps: 200`, `budget.max_wall_s: 7200` (Claude Code `--max-turns`, Agent SDK `max_turns`) | 3da89939 wrong (8, 29, 22, 20, 8, 26; key has 1 for the fourth) | ended by itself after 1,008 s; the limits were not reached, so not exercised |
| TB thinking not bounded (3) | `llm.max_thinking_tokens: 16000` -> Model Studio `thinking_budget` (Claude Code MAX_THINKING_TOKENS; Anthropic extended thinking: 16,000 for complex tasks, above 32K risks timeouts) | 1 of 3 pass (model-extraction-relu-logits); controls: regex-log pass, write-compressor FAIL (passed in the full run) | cap holds in all 5 trials (max 16,000 tokens, longest call 285 s; before 34,770 tokens, 1,020 s). adaptive-rejection-sampler: finished at 647 of 870 s, 3 of 9 tests fail, last reply "I need to make ars_find_initial pick ..." with no tool call (`announce_retry` did not match). schemelike: 121K thinking tokens in 24 calls, 6 at the cap, budget stop at 2,317 s, 0 of 63. write-compressor: 64K thinking tokens in 8 calls (14,244 / 15,825 / 7,346 / 16,000 / 6,748), budget stop before data.comp was written; the full run's pass had one 21,687-token call and 39K in all. |
| TB destructive step (1) | none found that fits ("consider whether an action can be undone" is already in the prompt) | not re-run | - |

Net on the re-run items: GAIA 7/14 -> 12/14 (1 by the hook for certain); TB 2/5 -> 2/5. The thinking cap is not
shown to help: it bounds one call, not the sum, and a task can still spend its time in several calls just under the cap.
