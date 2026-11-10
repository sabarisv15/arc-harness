# 20. Harness² on WorkBuddy office: full run (stopped at 35/50)

Run 2026-11-01 19:32 UTC to 2026-11-02 04:55 UTC (01:02-10:25 IST) on the VM `arcnave-train-v3`. Stopped by the owner before the
VM was shut down. Results copied to `h2_pilot/results_wb_full/` (`WB_FULL.md` report, `wb_full.json` state, `wb_full.log`,
`wb_full.py`, `rerun3.sh`, `all_tasks.txt`). Background and the earlier pilot: `docs/19-harness2-adoption-check.md`.

## Setup

| | This run | Harness² paper (arXiv 2610.14224) |
|---|---|---|
| Tasks | WorkBuddy office, 50 tasks (35 finished) | WB office / web / code, JobBench, LAB |
| Executor | our harness + Qwen3.8-27B (VM vLLM, BF16) | OpenCode / Codex + GLM-5, Gemini 3.5 Flash |
| Improver | `claude` CLI, `claude-sonnet-5-5`, VM login = arcnave Team org | Vertex model |
| Budget | k=1, parallel mode: INV + DOM + compose = 3 Claude sessions per task | main results k=1; scaling up to k=5 |
| Selector | k=1 skips it (`trivial pool: single final at k=1`), so the base output is never compared | same at k=1 |
| Reflection + experience library | **off** | **on** (without it: -3.1 points on WB, Table 3) |
| Runs compared | base 3 runs vs adopted harness 3 runs per task | means over 3 shuffled-order runs |
| Score | the task's own pytest checks (passed / total); the upstream LLM-rubric part is left out | pytest + LLM rubric |

Reflection and the library were turned off to save Claude sessions (one more per task) and because the library makes the
tasks of a domain run in order (3 lanes instead of 4 parallel tasks). This was not explained to the owner as a departure from
the paper when the plan was confirmed. The numbers below are therefore **not** the paper's method; they are the cheaper
k=1 variant without harnessing-level recursion.

No usage-limit waits happened (0 in the log).

## Results (32 tasks with a Harness² result)

Mean base **0.803**, mean Harness² **0.824** (+0.021). Better 16, worse 14, equal 2. 19 of 32 differences are within ±0.03,
which is inside the run-to-run noise of 3 runs (base runs of one task spread up to 0.17, e.g. news-event 0.69-0.86).

| Category | Tasks | Base | Harness² |
|---|---|---|---|
| automation-workdir | 6 | 0.788 | 0.833 |
| data-file-ops | 14 | 0.787 | 0.828 |
| doc-ops | 12 | 0.830 | 0.815 |

| Task | Base (mean of 3) | Harness² (mean of 3) | Change | Minutes |
|---|---|---|---|---|
| channel-period-compare-L4-017 | 0.151 | 0.970 | +0.818 | 20 |
| deepep-api-source-anchor-explain | 0.476 | 0.902 | +0.425 | 101 |
| subscription-credit-reconcile-L4-024 | 0.851 | 0.935 | +0.084 | 38 |
| daily-creation-checkpoint-recovery | 0.631 | 0.700 | +0.069 | 63 |
| drug-inventory-split-L2-006 | 0.956 | 1.000 | +0.044 | 15 |
| warranty-recovery-allocation-L5-033 | 0.807 | 0.849 | +0.042 | 51 |
| json-screener-summary-L4-004 | 0.863 | 0.902 | +0.039 | 83 |
| safety-inspection-extract-L4-019 | 0.975 | 1.000 | +0.025 | 26 |
| health-quote-L2-003 | 0.841 | 0.857 | +0.016 | 24 |
| inspection-notice-provenance-L4-032 | 0.865 | 0.880 | +0.015 | 54 |
| html-report-quadrant-ppt | 0.927 | 0.940 | +0.013 | 69 |
| research-factor-table-extract-L3-016 | 0.926 | 0.937 | +0.011 | 66 |
| board-material-update-timeline-excel | 0.851 | 0.860 | +0.009 | 61 |
| invoice-email-archive-manifest | 0.673 | 0.682 | +0.008 | 103 |
| fund-product-table-normalize-L3-017 | 0.906 | 0.913 | +0.007 | 41 |
| calendar-dida-sync-state | 0.820 | 0.826 | +0.006 | 94 |
| procurement-reconcile-L3-015 | 0.762 | 0.762 | 0 | 11 |
| ticket-weekly-L3-010 | 0.933 | 0.933 | 0 (no edit) | 14 |
| api-usage-explain-cli-l3-001 | 0.956 | 0.951 | -0.005 | 34 |
| handbook-notice-insert-L3L4-030 | 0.879 | 0.870 | -0.009 | 58 |
| cloudagent-sdk-doc-validation-report | 0.897 | 0.886 | -0.011 | 64 |
| kline-signal-segments-L4-012 | 0.885 | 0.873 | -0.012 | 85 |
| effective-sop-reconstruction-L5-034 | 0.791 | 0.770 | -0.021 | 47 |
| news-event-multifile-extract-L4-013 | 0.775 | 0.753 | -0.022 | 58 |
| furniture-refinish-L3-016 | 0.956 | 0.933 | -0.022 | 58 |
| cross-week-dashboard-migration | 0.723 | 0.699 | -0.025 | 68 |
| indicator-window-rules-L4-005 | 0.731 | 0.687 | -0.044 | 104 |
| effective-control-state-L5-036 | 0.452 | 0.382 | -0.070 | 88 |
| analyst-forecast-extract-L3-018 | 0.912 | 0.837 | -0.076 | 63 |
| market-daily-brief-a-share-recap | 0.833 | 0.681 | -0.153 | 93 |
| delivery-package-readonly-diff | 0.946 | 0.731 | -0.215 | 88 |
| crypto-backtest-chain-L4-002 | 0.749 | 0.463 | -0.286 | 142 |

"Minutes" is the wall time of the whole task (base runs, 3 Claude sessions, test runs, final runs; 4 tasks ran at once).
Agent time per run (Qwen only), on the first 24 tasks: base 10.8 min, Harness² 11.2 min, about the same.

No Harness² result (base only): execution-closeout-reconcile-L4-003-successor 0.663, device-incident-attribution-L5-037 0.676,
contract-extract-L3-014 0.821. Not run: 15 tasks (list in `all_tasks.txt` minus `wb_full.json`).

## What the results say

- **Clear gains only where the base failed the same way every time.** channel-period-compare (0.15 -> 0.97) and
  deepep-api-source-anchor (0.48 -> 0.90): all base runs produced the wrong output form, and the Claude-written skill or
  script fixed it. The paper's guidance matches: repeated failures are strong evidence; one rollout is weak evidence.
- **Most other changes are noise.** Without the two big gains the mean change is about zero.
- **The big losses come from single runs, not the method.**
  - crypto-backtest-chain: one Harness² run hit the 30-minute agent budget (`budget_stop`) while fixing its own
    `write_sheet` bug and wrote no workbook (0.0).
  - delivery-package-readonly-diff: one run wrote its 38K-character report to a path the harness does not track (the
    `/workspace` vs `/workspace/space` mismatch of the file tools) and scored 0.35.
  - Without that one run each, both tasks would be level or better.
- **Small real drops** (effective-control-state, analyst-forecast): the adopted edits seem to narrow coverage, one of the
  regression causes in the paper's Appendix E.6. Not checked item by item. market-daily-brief (-0.153) finished after this
  analysis and was not looked at.
- **Useful by-product: Claude's INV notes found real harness bugs.** These were the file-tool path mismatch and long
  thinking before any code (750 of 1620 s in crypto). Both are reproduced in logs, so they can be fixed by hand under the
  CLAUDE.md rule. Adopting the per-task edits themselves is not supported: the earlier transfer test showed no gain
  (docs/19), and Appendix F says a change that helps one task may not transfer.

## Problems met during the run

1. **"base-failed" from root-owned folders.** Three tasks reused base1 runs from the 2026-11-01 screen whose folders stayed
   owned by root (the overnight pipeline was killed before its `chown`). Harness² writes `agent/h2_deliverables.tmp` inside
   the run folder, got `PermissionError`, and marked the task base-failed without any Claude session. Fixed with
   `sudo chown -R` on the 4 affected folders (indicator-window-rules then ran normally). `rerun3.sh` was waiting to re-run
   the 3 tasks after the main run and was stopped with it. **If a task shows base-failed with real base scores, check the
   folder owner first.**
2. **Slow down after 08:00 IST.** The desktop app's chats used the same vLLM (3 subagents with 45-52K-token image prompts);
   tasks went from about 4 per hour to under 1 per hour.

## Resume

Finished tasks are kept in `runs/wb_full.json` and are skipped on a rerun.

```bash
bash ~/start_live.sh
cd ~/h2_pilot && $(cat PYTHON) -u wb_full.py        # the 15 tasks not run
# then the 3 base-failed tasks (clears their entries and summary.json, runs wb_full.py again):
bash rerun3.sh                                        # waits for WB_FULL_DONE in wb_full.log first
```

To follow the paper instead (recommended before drawing conclusions): reflection + library on, k=1, in a new
`HARNESS2_RUNS_DIR`; about 200 Claude sessions for 50 tasks and 3 lanes (one per category), roughly 9-11 hours.
