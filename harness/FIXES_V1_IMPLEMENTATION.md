# FIXES_V1_IMPLEMENTATION

Branch `fixes-v1` (laptop, CPU only; no GPU job, VM not started). 13 fixes (L G F H C D E B A M I J K), each behind its own
flag, all default OFF. Date 2026-10-27.

## 1. Base: what was merged

| step | result |
|---|---|
| `git fetch origin` | phase2 = `4d5a4af` ✔ (tip), batch2 = `98d462d` ✔ (tip), batch3 `6ed9a2e` ✔ exists and is an ancestor of the current `origin/batch3` tip `de90f09` (3 later commits: docs / results only). **Merged `6ed9a2e` as you listed, not the newer tip.** |
| `fixes-v1` from `origin/batch2` (98d462d) | done |
| merge `origin/phase2` | phase2 was **not** an ancestor of batch2 (batch2 note says "phase2 ahead by docs/results only"); merged with `--no-ff`. 1 conflict: `STATUS.md` (docs) |
| merge `6ed9a2e` (batch3) | `--no-ff`. 1 conflict: `STATUS.md` (add/add). `harness/config.py` and `tests/test_harness.py` auto-merged |

Conflicts and resolution (both are the per-batch status tables, no code):
1. `STATUS.md` (phase2 merge): batch2 side has the Batch 1 + Batch 2 sections, phase2 side adds "Batch 1 chain results" and three "Chain run" tables. Kept both, nothing rewritten.
2. `STATUS.md` (batch3 merge): add/add of the file head. Kept the Batch 1/2 content, appended the Batch 3 section.

Cross-check against the loose copy in `batch2_2026-10-27.tar.gz` (`bench/phase2/tb/bundle/harness_root/harness/`):
`hooks.py`, `orchestrator.py`, `llm.py` of `origin/batch2` are **byte-identical** to the tar copy (empty diff). Merging phase2 + batch3 changed in `harness/` only `config.py`, `ingest.py`, new `parsers.py`.

## 2. Baseline before any fix (this laptop = Windows)

| run | tests | failures |
|---|---|---|
| `origin/batch2` alone | 38 | 1: `test_context_overflow_recovers` (Windows-only, HANDOFF_BATCH2) |
| `6ed9a2e` (batch3) alone | does not import on Windows (`ImportError` at `harness/sandbox.py` line 16, the v0.1.3 base; batch2 changed that file) | — |
| merged `fixes-v1` before any fix | 43 | the same 1 + `TestParsers.test_off_route_unchanged`, `test_backend_pages_and_fallback` |

The 2 parser failures are **laptop-only**: the tests build a PDF and need poppler's `pdfinfo` (`harness/tools/docs.py:36`); this laptop has xpdf's `pdftotext` and no `pdfinfo`, so the page count is 0 and `route == []`. Not changed ("Linux = reference"). Offline mock benchmark (30 tasks): **20.0 %** (± 14.3), same as batch2's report.

## 3. Tests after the fixes

| run | tests | result |
|---|---|---|
| flags OFF (default) | 89 (43 old + 46 new) | same 3 Windows-only failures, nothing else |
| `ARCNAVE_FIXES_ALL=1` (every fixes flag ON) | 89 | same 3 Windows-only failures |
| offline mock benchmark, flags OFF vs ALL ON | 30 tasks | **20.0 % and 20.0 %, per-task scores and stop labels identical** |

One old assertion was adapted (not "fixed"): `test_neet_pushback_no_loop_and_keeps_answer` counts cumulative steps; M adds one verification pass to the first answer, so the bound is 6 (+1 when M is on). The mock server ignores the L probe in its tool counter.

Replay (`bench/fixes_v1/replay_fixes.py`, all flags ON, CPU): **156 recorded trajectories** that exist on this laptop (Batch 1 + Batch 2 archives: ARC 1a/1b/1c/1d/b2 + TB jobs). **New stops: 0.** Stuck detector fires in 4 runs: 2 `loop_stop` (build-pov-ray, mailman) equal the recorded `loop_stop`; 2 are `loop_warn` only (crack-7z-hash, qemu-startup), at the step where the recording ended by `verify_cap`. A would remove the stop on tokens alone in 3 recorded budget stops. H fires on recorded reasoning in 0 of 152 runs that have a state file. M would have rejected **77** recorded agent finals once (cost: one extra step, not a stop).
**Not the 94 TB + 199 ARC you named:** those sets (TB full89 + smoke5, ARC day-4) are on the VM only, not in any archive here, and the VM was not to be started. Needs your OK to run it there later.

## 4. Event / owner / priority table, as built

| event | owner | notes |
|---|---|---|
| task start | **L** probe (`Orchestrator._probe`) | once per session; not an agent tool use (not counted by M, stuck detector, steps) |
| request config | **G** (`_llm_call`) | one `reasoning_effort` value; replaces the low-on-tool-steps override |
| `finish_reason=length` | **F** only | no tool call executed; stall guard and H do not act (their log is deferred until the response is known) |
| reasoning stream | one guard (`reasoning_stall`) | triggers: 5-gram (existing) or **H** `repeat50x10`; same cut, same 2d.1 re-ask; trigger named in the hook record |
| tool call | **C** background (`bash` background / poll / kill) | polls skip `before_tool` and, while the job runs, the stuck detector |
| tool output | cap + spill + **D** | D only appends steering text |
| context >= summarize trigger | **E** then summarize | summarize only if still over |
| final answer | **M** | agent-initiated finals only |
| budget / time | **A** notes | 50 / 75 % non-blocking, 90 % blocking |
| run end | `_kill_jobs` | all C jobs killed, orphans recorded (`bg_cleanup`) |

Priority (max ONE blocking note per step, `NoteArbiter`): `length_recovery (1) > reasoning_stall (2) > loop_warn/loop_stop (3) > completion_gate (4) > time_90 (5)`. Lower ones wait up to 2 steps. Notes that carry a control (`loop_stop` finalize) are never delayed. Non-blocking (A 50/75, budget notes, D steering, error hints) bypass it. The arbiter is always on but with all flags off it only ever holds the stuck note, so behaviour is unchanged (tests above).
Counter isolation as built: F recovery turns, M rejections clear `last_reasoning_windows` (not a stall) and run no tool (not a stuck repeat); polls of a running job are not fed to `after_tool` or `before_tool`; E uses `Context._invalidate_from` (same cache-credit handling as masking).
Rules 6-9: M never runs at `budget_stop` (deadline, steps cap) or `verify_cap`; after `loop_stop` only check (1); A, B, M apply when `lane == "worker"` only (teacher/tutor/student unchanged); C only when `sandbox.backend == "unsafe"` (bwrap runs one process per call: `bash(background=true)` returns a clean `[error]`, no mounts added, fail-closed untouched); M after the 90 % note allows 1 rejection.
Qwen rule: every intervention is a note that `Context.build` emits and `llm.normalize_messages` sends as a **user** turn. Request body for one step with all flags ON: `bench/fixes_v1/request_body_all_flags.json` (one `system` message at index 0, one `reasoning_effort`, tools incl. probe pair in history; asserted in `TestAllFlagsRequestBody`).

## 5. Per fix

Flag env: `ARCNAVE_FIX_<NAME>=1` (config keys under `fixes:` / `ingest:`). Source lines are short fragments; links are the pages I opened.

| fix | flag | source (what I followed) | files |
|---|---|---|---|
| **L** | `fixes.env_probe` | [Anthropic harness post](https://www.anthropic.com/engineering/effective-harnesses-for-long-running-agents): "Run `pwd`…", "Read the git logs and progress files". Our bwrap PATH bug. Probe = `pwd`, `ls`, `command -v` of 21 tools, `PATH`. | `sandbox.py`, `fixes.py`, `orchestrator.py` |
| **G** | `fixes.medium_effort` | OpenAI GPT-5 guide: "the default is `medium`, but you should scale up or down". **Perplexity local-first blog: primary page not found** (only press copies), not quoted. | `orchestrator.py` |
| **F** | `fixes.truncation_guard` | [handling-stop-reasons](https://platform.claude.com/docs/en/build-with-claude/handling-stop-reasons): truncated tool_use is incomplete, do not use it; claude-code issue 85983: "Output token limit hit. Resume directly…", "(3 recovery rounds)". | `orchestrator.py`, `fixes.py` |
| **H** | `fixes.repetition_trigger` | Gemini CLI `loopDetectionService.ts`: `CONTENT_LOOP_THRESHOLD = 10`, `CONTENT_CHUNK_SIZE = 50`, `MAX_HISTORY_LENGTH = 5000`, average gap <= 5 chunks, <= 5 distinct periods, off inside ``` blocks, tracking reset on list / table / heading / quote / divider. Ported line by line (read from the raw file; PR #8231 page does not contain it). | `repetition.py`, `hooks.py`, `orchestrator.py` |
| **C** | `fixes.background_exec` (+ `background_poll_max_s=300`) | [Claude Code docs](https://code.claude.com/docs/en/interactive-mode): background command "returns a background task ID", tasks cleaned up at exit. Codex config reference: `background_terminal_max_timeout` default `300000` ms for empty `write_stdin` polls. | `tools/shell.py`, `tools/base.py`, `sandbox.py`, `fixes.py`, `orchestrator.py` |
| **D** | `fixes.spill_steering` | [writing-tools-for-agents](https://www.anthropic.com/engineering/writing-tools-for-agents): "steer agents with helpful instructions" when truncating. | `tools/base.py`, `fixes.py` |
| **E** | `fixes.clear_tool_results` (+ `clear_keep=3`, `clear_at_least_tokens=0`, `clear_exclude_tools=[]`) | [context-editing](https://platform.claude.com/docs/en/build-with-claude/context-editing): `clear_tool_uses`, defaults trigger 100,000 input tokens, `keep` 3 tool uses, `clear_at_least` None, `exclude_tools` None, `clear_tool_inputs` false; oldest results first, placeholder text. | `context.py` |
| **B** | `fixes.progress_draft` | Anthropic harness post: progress file ("claude-progress.txt"), feature file written up front. Notes live in `<data_dir>/progress/<session>.md` (harness state, outside `/work`). | `orchestrator.py`, `fixes.py` |
| **A** | `fixes.soft_budget` | [LangChain harness post](https://www.langchain.com/blog/improving-deep-agents-with-harness-engineering): "We inject time budget warnings…". Percent base = `hstate.max_wall_s` (caller deadline minus margin = the 1d deadline). | `hooks.py`, `orchestrator.py`, `fixes.py` |
| **M** | `fixes.completion_gate` (+ `gate_max_rejections=2`, `_late=1`) | Anthropic harness post: "Only mark features as passing after careful testing"; LangChain `PreCompletionChecklistMiddleware`: "reminds it to run a verification pass against the Task spec". Evidence for check (3) comes from a harness-side log (last N = `clear_keep` tool results + progress notes), not from the model context. | `fixes.py`, `orchestrator.py` |
| **I** | `ingest.parser_prompt_c2` | ParseBench paper (arXiv 2604.08538v3) App. C.2, Qwen 3 VL layout prompt, read in fragments (5 numbered lines). | `parsers.py` |
| **J** | `ingest.parser_runaway_guard` (+ `parser_max_tokens=8000`, `parser_thinking=false`) | reuses `repetition.py`; stream; length or repetition = runaway; one retry without thinking. | `parsers.py` |
| **K** | `ingest.parser_format_lines` | appended after I's prompt (or the repo prompt when I is off). | `parsers.py` |

Tests per fix (all pass flag ON and OFF): L 3, G 2, F 4 (incl. pair F + stall/H), H 4, C 6 (incl. pairs C + stuck, C on bwrap), D 1, E 4 (incl. pair E + M evidence in M), B 2, A 4, M 7 (incl. pairs A + M, M after loop stop, M at hard stops, E + M), arbiter 4, parser I/J/K 4, all-flags request body 1. File: `tests/test_fixes_v1.py`. Pair tests G + old low override and B workspace purity are in TestG / TestB.

## 6. Not in source / needs your decision

1. **Per-fix commits and tags: not done.** The fixes share one orchestrator loop and the arbiter, so they landed as 2 commits (code, tests + docs) and one tag `fixes-v1-impl`. I can split them hunk by hunk if you want 13 commits.
2. **Base:** `origin/batch3` has moved on (`de90f09`, docs/results only). Merged `6ed9a2e` as written.
3. **G:** the Perplexity "medium reasoning" page was not found; G rests on the OpenAI guide alone. G also forces `medium` on the `light` (low) and `ultra` (xhigh) profiles, because you said every step.
4. **F:** the source text differs from yours (it adds "no apology, no recap…, pick up mid-thought"); I used the source text plus your "(e.g. write the file in parts / append)". "3 recovery rounds" appears only in a maintainer's reproduction; I count consecutive length responses (reset by a normal one), not rounds per run. The truncated assistant **text** stays in context (its tool calls are dropped); the issue complains the model gets no interrupted thought otherwise.
5. **H:** applied to every streamed reasoning delta (token-sized, Gemini feeds content events). The upstream reset on list / heading / table chunks fires often in reasoning text, so H misses loops inside lists (a limit, not measured). False-positive rate on recorded reasoning: 0 / 152 (texts truncated to 4000 chars).
6. **C:** Claude Code's tool names for background output / kill are not in the page I read; used `bash(poll=, kill=)`. Poll default wait 10 s, max 300 s, never past the run's time limit. Job output goes to `<data_dir>/jobs/<session>/` (outside `/work`).
7. **D:** you asked for "grep / sed -n on <path>". `/spill` is not mounted in the sandbox, so `sed -n` in bash would fail; the text points to the `grep` and `read(offset, limit)` tools (same effect).
8. **E:** "the existing 100K compaction": the code has masking at 60K, summarize at 85K, hard cut at 100K. E is built at the **summarize trigger (85K)**. Say if you meant the 100K hard cut.
9. **B / A / M wording** of the instruction and notes is mine (sources give ideas, not text). B: the model does not read the notes file itself; the harness re-sends the last 15 lines after a clear or summary.
10. **M:** (a) skipped when the user is disputing (`pushback_active`): the verdict flow already verifies, found by the all-flags run (it added a step to the NEET test). (b) Check (3) counts as one of the 2 rejections. (c) Check (1) also rejects answers that never needed a tool (pure Q&A) once; worker lane only. (d) Cost: +1 step per run (77 of 156 recorded finals in the replay).
11. **I:** line separators and the apostrophe in the paper text are not recoverable from my read; the JSON element keys are not stated in C.2, parsing accepts `bbox`/`bbox_2d`, `category`/`label`, `text`. **I, J, K change only `qwen_self`** (Nemotron and Paddle are external servers). The ParseBench adapter `bench_public/parsebench/arcnave_pb.py` is not in this repo (only in the backup), so the flags are **not wired there**.
12. **J:** with thinking off (the default) the retry has nothing to switch off: a runaway page then falls back to the default route. The detector also watches content; a table of identical cells could look like a loop (not measured).
13. **K:** wording is mine.
14. **Replay:** 156 trajectories, not 94 + 199 (see §3).
15. **Windows-only failures** (left alone): `test_context_overflow_recovers`, `test_off_route_unchanged`, `test_backend_pages_and_fallback`. The "flaky NEET test" did not fail in any of my runs.

## 7. Repro

```
python -m unittest tests.test_harness tests.test_fixes_v1                      # flags off
ARCNAVE_FIXES_ALL=1 python -m unittest tests.test_harness tests.test_fixes_v1  # all on
python -m eval.runner --mock --trials 1 --out /tmp/mock.json                  # add ARCNAVE_FIXES_ALL=1 for all on
python -I bench/fixes_v1/replay_fixes.py . out.json "<job dirs>/*"
```
