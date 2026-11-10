# 21 — Benchmark diagnosis: TB, WorkBuddy, JobBench (2026-11-03)

What ArcNave scored on three benchmarks, where the lost points went (model vs harness vs grading), and what to fix.
Same model everywhere: Qwen3.8-Flash-Next on vLLM. 3 runs per task.

## 1. Scores

| Benchmark | Tasks | ArcNave (mean of 3) | Reference on the same model | Run spread |
|---|---|---|---|---|
| Terminal-Bench 2.1 | 89 | 62.3 passes (70.0%) | Codex CLI 65.3 (73.4%) | ArcNave 59–66, Codex 64–67 |
| WorkBuddy code | 76 | 0.713 | — | 0.700–0.724 |
| WorkBuddy office | 50 | 0.811 | — | 0.798–0.833 |
| JobBench main | 65 | 0.407 | — | 0.375–0.429 |

TB ran the pre-fix harness (no /spill, ask_user offered, web off). WB and JB ran the harness with those four fixes.

TB shape: ArcNave passes 51 tasks 3/3 (Codex 53) and fails 14 tasks 0/3 (8 of them are also 0/3 for Codex). Codex
leads on 21 tasks (+31 passes), ArcNave on 16 (+22); 22 of the 37 differing tasks differ by one pass (noise range).
ArcNave stopped itself at its deadline 21 times (`budget_stop`); Harbor killed Codex at the timeout 49 times.

## 2. Where the lost points went

Method: six read-only diagnosis agents studied the lowest-scoring trial of every task that lost points (TB: every
task ArcNave failed at least once, with the Codex pass for comparison; WB: tasks that lost ≥0.3 reward; JB: all 65
tasks) and classified the primary cause. Categories: **H-bug** harness/adapter bug, **H-gap** a process mistake a
harness mechanism could catch, **M-limit** model knowledge/reasoning, **G-grading** checker/rubric/task issue,
**Noise**. Results: `scratchpad/diag/out/*.json` (per task: trial, evidence, component). One agent per slice, no
second opinion; the H-bugs below were re-checked against code and logs.

| Benchmark | Lost | M-limit | H-gap | H-bug | G-grading | Noise |
|---|---|---|---|---|---|---|
| TB (failed trials, of 267) | 80 | 54 (68%) | 13 (16%) | 4 (5%) | 7 (9%) | 2 |
| WB code (reward units, of 228; tasks ≥0.3 lost) | 63.7 | 33.2 (52%) | 4.5 (7%) | 9.1 (14%) | 16.9 (27%) | 0 |
| WB office (reward units, of 150) | 24.9 | 12.2 (49%) | 4.6 (18%) | 0 | 8.1 (33%) | 0 |
| JB (task-score units, of 65) | 38.5 | 26.8 (70%) | 7.4 (19%) | 1.2 (3%) | 3.1 (8%) | 0.1 |

Primary causes only. H-bug is larger as a secondary cause: web_fetch (below) was a contributing cause in 13 JB tasks.

**Reading it:** about two-thirds of the loss is the model (TB 68%, JB 70%, WB ~50%). Harness-side causes (H-bug +
H-gap) are 21% on TB, 22% on JB, 21–18% on WB. WB has a large grading share (27–33%): hidden names/messages the
instructions never state, and gaps in our own WB converter.

**Upper bound if every harness-side cause were fixed** (not a forecast; fixes rarely recover all of it):
TB +5.7 tasks/run (→ ~68), WB code +0.06, WB office +0.03, JB +0.13 (→ ~0.54).

## 3. Harness bugs (verified)

| # | Bug | Where | Evidence | Still in current harness? |
|---|---|---|---|---|
| B1 | `web_fetch` dead in WB/JB: the harness process has no `httpx`, every call returns "the harness has no httpx" | `harness/tools/web.py` `except ImportError`; WB/JB runtime | 72 JB and 15 WB trials hit it; agents curl-scraped search pages instead; JB tasks needing a public source (CDOT, Europump, CMS rates, UCF handbook) lost rubrics | runtime packaging — check |
| B2 | `/work` is a symlink to `/workspace`; `ls -la /work` / `find /work` show only the link, so the model thinks the workspace is empty | `bench/tb/arcnave_agent_p2.py` `ln -s ... /work` | 171 WB/JB trials saw the bare link; primary cause in 6 WB code tasks (schema_drift 0/3, refund_policy, redirect_validation, text_hashing, validator_cache, ack_after_success) | yes |
| B3 | A text-only reply ends the run: "Now let me run the analysis." accepted as the final answer with the output folder empty | `config.desktop.yaml` `fixes.completion_gate: false` | JB bookkeeping t2 r1, mech-eng-tech t1 r2, web_admin t1 r3 (0–1 of 6 files); TB gpt2-codegolf r1 final answer "undefined", 0 tool calls | yes |
| B4 | Budget note is driven by the token cap, but tokens never stop the run; the model reads "Budget used: N%" and stops early | `harness/prompts.py` BUDGET_NOTE "(steps / time / tokens, whichever is highest)", `soft_budget: true` | JB training_dev t3 r1 stopped at 720/2400 s with no output ("I've hit the task's usage budget"); "Budget is tight" at 25–45% wall time in several JB/TB trials | yes |
| B5 | Sandbox resource limits apply inside benchmark containers: RLIMIT_CPU 300 s, RLIMIT_AS 4 GB, also on background jobs | `harness/sandbox.py` `_limits()`, defaults in `config.py` | TB feal-linear r3: binary killed at 300.2 s; 4 GB MemoryError | yes |
| B6 | Foreground bash timeout (≤600 s) ignores remaining wall time; result/trajectory written only at the end | `tools/shell.py`, `bench/tb/tb_run.py` | TB polyglot-rust-c r1/r2, mcmc r2, qemu-alpine r1: Harbor kill, no record saved | yes |
| B7 | `budget_stop` turns tools off before the final write | orchestrator budget stop | TB chess-best-move r3: correct move on screen, placeholder left in move.txt | yes |
| B8 | Prompt calls the container a "sandboxed workspace" and says changes outside /work need confirm_action; in TB the container *is* the target system | `harness/prompts.py` identity/safety | configure-git-webserver 0/3: built scripts in /work, then killed the web server | yes (TB lane) |
| B9 | TB lane drops the workspace listing | `bench/tb/make_tb_config.py` removes `workspace_files` | path-tracing r2/r3 never saw /app/orig; Codex's first `ls` did | yes |
| — | Already fixed after TB: /spill path, ask_user headless, poppler | | caffe r1, chess r3, write-compressor (/spill); configure-git-webserver r1 (ask_user) | fixed in WB/JB package |

## 4. Behaviour gaps (H-gap) seen repeatedly

| Gap | Examples | Benchmarks |
|---|---|---|
| Stopped early or gave up on an imagined budget | circuit-fibsqrt (1101/3600 s), winning-avg-corewars, schemelike (32/32 tests failing); JB sales_reps t1 dropped a required product | TB, JB |
| Required items/names/columns skipped, no check against the task before finishing | JB court_clerks, licensing_examiners, civil_eng t2 (Option B = $0), reporters (source_log columns), social_science (word limit) | JB |
| Did not look at the task directory first | path-tracing (/app/orig), Kanchi deck (JB r3: never read TASK_INSTRUCTIONS, invented a brief) | TB, JB |
| Destructive or out-of-scope actions approved by headless auto-approve | sanitize-git-repo 0/3 (rewrote all history; r1 tried `git push --force` to a real repo); db-wal-recovery (opened DB before copying WAL) | TB |
| Deliverable depends on the agent's own environment | feal-differential, mailman (pip into system Python; grader's Python lacks it); WB add_support_for_dependencies (global pip broke collection) | TB, WB |
| Output layout not machine-readable | WB channel-period-compare (titles above header row; 2.55 lost), health-quote (notes under table) | WB |
| Values written from memory after tool output was cleared | JB purchasing t2 (cited PO-2024-0103, source says 0145), technical_writers t2 | JB |

## 5. Grading problems found (ours and the benchmarks')

| Issue | Owner | Effect |
|---|---|---|
| Adapter never writes `/workspace/final_answer.md`; 16 WB office graders read the final reply from it | ours (`arcnave_agent_p2.py`) | ~3 checks lost per run in cross-week, monitoring |
| WB converter leaves out `case.yaml` / `instruction.md` from `/workspace` | ours (`wb_convert.py`) | market-daily-brief content never scored; fixed failures in recruiting, monitoring |
| WB converter never writes `pre_injected_agent.patch` | ours (`wb_convert.py`) | −0.2/−0.25 per run in 2 code tasks |
| Skipped tests counted as failures (probable) | ours (`wb_convert.py` REWARD_PY) | etag_header 0.27 in all runs (unconfirmed) |
| Hidden exact names/messages/keys not in the instruction | WB tasks | many code and office tasks |
| Grader crashes / impossible checks (priority-sync, monitoring snapshot, linenos INTERNALERROR, qemu verifier apt 404) | WB/TB tasks | 0 regardless of agent |
| Judge cannot see xlsx charts/images/formatting; rubric factual errors (i5-9500 is Win11-supported; 20,000 vs 17,500 psi) | JobBench | a few rubrics per task |

## 6. What to fix, in order

Ranked by points at stake and effort. Bugs B1–B9 are reproduced from logs (allowed source under the project rule).
Behaviour-gap fixes still need a documented source before implementation; none is chosen here.

| Rank | Change | Fixes | At stake | Source |
|---|---|---|---|---|
| 1 | Install `httpx` in the harness runtime; test web_fetch in the bench lane | B1 | JB web-dependent rubrics (13 tasks contributing), some WB | bug from logs |
| 2 | Make `/work` a real directory or bind mount (or address `/workspace` directly) | B2 | 6 WB code tasks primary (~9 reward units) | bug from logs |
| 3 | Budget note: show only the limits that actually stop the run (wall time, steps) | B4 | JB early stops, TB early give-ups | bug from logs |
| 4 | Turn the completion gate on for headless runs (reject text-only finals that announce more work / empty output) | B3 | JB 0-output trials, TB gpt2 | bug from logs; gate already in fixes-v1 |
| 5 | Benchmark lane: no RLIMIT CPU/AS in task containers; bash timeout ≤ remaining wall time; write result/trajectory incrementally; allow one final write after budget_stop | B5–B7 | TB feal, polyglot, mcmc, chess | bug from logs |
| 6 | TB lane prompt: say the container is the target system; restore the workspace listing | B8, B9 | configure-git-webserver, path-tracing | bug from logs |
| 7 | Fix our WB adapter/converter: write `final_answer.md`, copy `case.yaml`/`instruction.md`, write the pre-injection patch, check skipped-test scoring | grading | WB office/code checks | bug from logs (grading, not agent) |
| 8 | Requirement check before final (task checklist vs outputs), read task folder first, no destructive history rewrites without the task asking, keep installs in the project env, tabular output shape | H-gap table | JB ~7.4 units, TB ~13 trials, WB office layout | **needs a documented source** |

After 1–7: re-run TB (fixed harness) and the WB/JB tasks named above; 3 runs, compare means (±2–3 TB tasks is noise).

## 7. Product fixes made (2026-11-03, `D:\arcnave-local\harness`, not committed)

Only bugs that also live in the desktop app (owner's "category 1"); benchmark-setup bugs (B2, B5, B8, B9, B6's
end-only result write) and our WB grading wrapper are left for a separate change.

| Bug | Change | Source |
|---|---|---|
| B1 | `httpx>=0.27` declared in `pyproject.toml`, `requirements.txt`, `install.sh`, `Dockerfile` (was installed only by chance on the laptop) | bug from logs |
| B4 | `hooks.py`: in soft-budget mode the "Budget used" reminder counts steps and time only and says so; tokens keep their one-time soft note | bug from logs |
| B3 | `orchestrator.py`: a final reply whose last sentence announces a tool action ("Now let me run ...") is sent back with a note, at most 2 times since the last tool call (`fixes.announce_retry`, default on) | Claude Code CC1-21-5 (docs/anthropic-rules/03-cc-core.md); log evidence: JB bookkeeping t2 r1, mech-eng-tech t1 r2, web_admin t1 r3 |
| B6 | `tools/shell.py`: a foreground bash wait is capped at the remaining wall time, as polls already were | bug from logs |
| B7 | `orchestrator.py` + `prompts.py`: the first budget stop leaves one write/edit-only step to save a result, then ends the run (same pattern as the loop stop) | bug from logs |

Behaviour gaps, only where a documented rule exists (`docs/anthropic-rules`, both rows were marked ADOPT):

| Gap | Change | Source |
|---|---|---|
| Ends with task-list items still open | `orchestrator.py` `open_todo_note`: a text-only final with open items on a task list written in this message, and no blocker or question stated, gets a note naming the items; at most 2 per message (`fixes.open_todo_check`, default on) | BUILD-36-30 |
| Stops early out of budget worry | `prompts.py` working method 8: "Be persistent and finish the task: the run ends only at its time or step limit ... do not wrap up early out of concern for context or budget" | BUILD-34-38 |

Gaps left without a change: requirement self-check and task-folder exploration (rules exist, but they ride on the
completion gate and env probe the owner turned off: owner's call); destructive actions (rule already in `<safety>`;
the TB failure came from headless auto-approve, a bench setting); "tests verify, they do not define" (BUILD-34-53,
marked CHECK: test on a TB subset first); installs into the project env and spreadsheet layout (no documented rule).

Tests: `tests/test_fix_bench_20261103.py` (13 pass). Full suite under `D:\arcnave-local\.venv`: 555 tests, the same 8
fail as before these changes (VLM ingest, parsers, context-overflow; not touched here).
Not yet run on the model: needs a smoke run before any benchmark re-run.
