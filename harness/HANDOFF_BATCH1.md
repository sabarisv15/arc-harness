# HANDOFF — Phase 2 / Batch 1 (budget, limits, output handling)

Written 2026-10-26 ~23:15 IST, while the TB 39 run (step 6) is still running. Branch `phase2`, repo `~/arcnave-harness`
on VM `arcnave-train-v3` (asia-south2-a, project arcnave-dev-6711, IAP only). Every number below is labelled
**[verified]** (read from a result file / log / trajectory) or **[estimate]** (my projection). Live progress: `STATUS.md`.

## 1. Goal and scope

Batch 1 fixes the harness *limits* that ended runs before the agent finished (Phase 2 proposals P1, P2, P3, P5 in
`CHECKLIST_RESULTS_PUBLIC.md`, laptop repo):

| id | problem | fix (pattern + source) |
|---|---|---|
| 1a (P3) | big tool output filled the context; token estimate assumed 4 chars/token while Qwen splits every digit (db01 98K real prompt under a "100K estimated" limit) | one cap per tool result (8K tokens), full output spilled to `/spill/...`, head + tail + path shown (Codex `tool_output_token_limit`, Claude Code saved-output, Terminus 2 head/tail); digit-aware estimator fitted on vLLM `/tokenize` |
| 1b (P5) | 100K context + 32K max_tokens > 131,072 window -> vLLM HTTP 400 ended the task | real context size from server `prompt_tokens` + estimates (Pi `calculateContextTokens`); `max_tokens` clamped to window - prompt - 4096; HTTP 400 -> mask -> summarize -> minimal context -> retry (Terminus 2 chain, OpenHands CondensationRequest) |
| 1c (P1) | 600K budget re-counted the whole cached context every step; `budget_warn` removed the tools before the deliverable was written | cached prefix counted at 0.1 (Codex rollout_budget prefill weights), "budget used X%" note every 10% (Codex reminder interval), `budget_warn` keeps tools, only `budget_stop` removes them |
| 1c.1 | bug in 1c: any masking dropped the whole cache credit (build-pov-ray stopped at 850 s of 12000 s) | masking keeps the credit of the unchanged prefix |
| 1d (P2) | fixed 900 s harness wall < task timeout (compile-compcert cut at ~1000 s of 2400 s) | wall budget = caller deadline - max(60 s, 10%) (Harbor `agent.timeout_sec` via task.toml; ARC runner timeout), as Terminus 2 runs under Harbor |
| 1e (P2, optional) | long single commands killed at their timeout | background + poll (Claude Code / Codex unified exec). **Not implemented**; decide after the TB run |

Out of scope (other batches): loop guard / verify_cap / reasoning_stall false stops (Batch 2, P4), ingest (Batch 3),
correctness / fabricated answers (Batch 4), full TB 89 x 2-3 runs and per-request `cached_tokens` (Batch 5).

## 2. Rules the user set (apply to every batch)

- Internet search first; use proven open-harness patterns only (2-4 sources); never invent a fix design.
- One fix = one commit + tag (`phase2-1a` ...); each fix: before/after table on its re-run set, 30 old eval tasks must
  stay at 100 %, keep if improved else `git revert`. No special cases for failing tasks; nothing tuned to TB only.
- Baselines are never overwritten: ARC v2 judge-off **ours 90.0 / Pi 93.0** (53 tasks), TB 2.1 **41.6 % (37/89)**;
  v1 numbers (88.2 / 85.8, hard tier 54.2) stay labelled v1 and are not mixed with v2.
- TB fix-check = the 39 harness-stopped failures, **1 run only**; full 89 x 2-3 runs only in Batch 5; record pass/fail
  per task per run (flips). TB settings as full89: unsafe backend, concurrency 4, 1 attempt.
- No force push; never touch `master`, `vm-private-day4`, `arc-bench-v2-verifiers`, `laptop-wip` on the remote.
- One GPU job at a time; VM stopped (and TERMINATED verified) at the end; no secrets/tokens in chat or files.

## 3. Started — timeline (IST), commits, branches, paths

Timeline [verified from logs / gcloud operations]:
- 18:36 VM start (first try Spot stock-out, second try ok). No startup script, no watchdog, no shutdown timer; only the
  LibreChat docker stack (no GPU). `install_v2.sh` had never run -> ran it (git identity missing on VM, set per repo).
- 18:52 `vm-private-day4` pushed (new branch, fcc7be8). 18:54 vLLM `./serve.sh mtp` up (max_model_len 131072).
- 19:08 1a committed; 19:09-19:45 1a ARC re-run; 19:47 eval30; ~20:00 TB gcode-to-text.
- 20:01 1b committed; ARC re-run; **20:16 Spot preemption** (`compute.instances.preempted`); 20:25 VM back;
  20:27 resumed with `RESUME=1`; ~20:50 done; 20:53 eval30.
- 20:55 1c committed; 20:55-21:30 ARC re-run; 21:30 eval30.
- 21:33 1d committed; 21:34 TB 39 started; 21:55 **stopped** (1c cache-credit bug found); 6 finished trials labelled
  `pre-1c.1`. 21:57 1c.1 committed; 21:59-22:13 cache check + hard-stop check; 22:15 eval30; **22:18 TB 39 restarted**
  (bundle `phase2-0fc7d4e` = 1c + 1c.1 + 1d), running.

Commits on `phase2` (from 0cf6c79):

| sha | tag | what |
|---|---|---|
| 0cf6c79 | | ARC-Bench v2 verifiers installed (install_v2.sh) |
| fcc7be8 | | .gitignore: textbook PDFs, secrets, model weights, root logs/archives |
| 8371da3 | phase2-1a | tool-output cap + /spill + digit-aware token estimate |
| d55a9de | | Phase 2 scripts (rescore, run_arc, TB adapter copy) + 1a results |
| 93515c4 | phase2-1b | real context size, output budget inside window, overflow recovery |
| a10126f | | 1b results, ARC resume flag, TB flip record (tb_runs.csv) |
| 32480b5 | phase2-1c | weighted budget, reminders, budget_warn keeps tools |
| 17a4dae | | 1c results |
| b8b3d6a | phase2-1d | wall budget from caller deadline |
| ab5d385 | phase2-1c.1 | keep prefix-cache credit when masking changes a later message |
| 61aab0b | | TB recorder skips interrupted trials; pre-1c.1 rows |
| 0fc7d4e / 662feeb | | 1c.1 checks (cache credit vs vLLM, low-budget hard stop, eval30) |
| 34d9618 | | bench/phase2/NOTES.md (open items) |

Branches: `phase2` (this work; pushed with this handoff), `batch2` (other session, worktree
`~/arcnave-harness-batch2`, cut from 93515c4). Remote: github.com/sabarisv15/arcnave-harness (private).

VM paths:
- Repo / results: `~/arcnave-harness/bench/phase2/` — `before_arc.json` (v2 re-score of Day 4), `results/<tag>_arc.*`,
  `results/<tag>_eval30.*`, `results/tb_runs.csv` (TB per task per run), `results/cache_check/`, `NOTES.md`.
- TB jobs: `bench/phase2/results/tb_jobs/{1a_tb, pre1c1_tb39, tb39}` (root-owned, read with sudo; gitignored).
- Scripts: `bench/phase2/run_arc.sh`, `rescore_before.py`, `cache_check.sh`, `tb/run_tb.sh`, `tb/arcnave_agent_p2.py`,
  `tb/tb_run.py`, `tb/tb_record.py`, `tb/first_hook.py`, `tb/tb39_tasks.txt`.
- Scratch worktree `~/wt_next` (detached, can be removed); vLLM log `~/arcnave-harness/serve.log`.

## 4. Done — results

ARC-Bench, v2 verifiers, judge off, 3 trials, re-run set = hard tier (dc07, df09, en05, r10, r20) + db01
[verified, `bench/phase2/results/*_arc.json`; "before" = Day-4 runs re-scored with v2, `before_arc.json`]:

| task | before | 1a | 1b | 1c |
|---|---|---|---|---|
| db01 | 0.667 (t0 HTTP 400) | 0.972 | 1.000 | 0.872 |
| dc07 | 0.677 | 0.484 | 0.561 | 0.633 |
| df09 | 0.000 | 0.000 | 0.644 | 0.841 |
| en05 | 0.893 | 0.869 | 0.670 | 0.933 |
| r10 | 0.922 | 0.667 | 1.000 | 0.961 |
| r20 | 0.252 | 0.877 | 0.557 | 0.982 |
| **hard tier (5)** | **54.9** | **57.9** | **68.6** | **87.0** |

First-hook attribution of the 1c zeros/lows [verified, trajectories]: dc07 t2 0.0 = `verify_cap` (Batch 2); df09 t1/t2
`budget_warn` on wall time (881 s / 943 s of 900 s) -> 1d; db01 t1 0.62 = no hook (quality). No 1c run was ended by
the token budget.

30 old eval tasks (1 trial): **100 % after 1a, 1b, 1c, and 1c.1 + 1d** [verified]. Unit tests: 32/32 on HEAD.

TB: 1a gcode-to-text 0 (now 30 steps instead of 15, ended by the old cumulative budget; vision cannot read the
toolpath) [verified]. TB 39 on 1c + 1c.1 + 1d — partial, 22/39 at 23:11 IST [verified, `tb/first_hook.py`]:
2 pass (compile-compcert at 1313 s of its 2400 s deadline; financial-document-processor); first stopping hook of the
20 fails: `verify_cap` 13, `loop_stop` 1, `budget_stop` on **steps** (81 > 80) 1 (large-scale-text-editing), none /
agent answered 6. **No run so far was ended by the token or the wall budget.** crack-7z-hash answered "done, word
honey" after 0 tool calls (fabricated; Batch 4). Not final until all 39 are in.

Checks for 1c.1 [verified, `results/cache_check/summary.txt`]: vLLM prefix caching is on (73 % hit rate since
restart); harness cache credit / vLLM `prefix_cache_hits` = 1.07 (r20), 1.09 (df09) — credit 7-9 % high, recorded,
no correction (owner decision). Hard stop: db01 with a 40K budget -> budget_note x3 -> budget_warn (tools kept) ->
budget_stop (tools removed) -> final, file written, score 1.0.

## 5. Running now

- TB 39 x 1 run on bundle `phase2-0fc7d4e`, tmux session `p2` on the VM, started 22:18 IST. Expected finish
  **00:00-01:00 IST [estimate]** (long-timeout tasks remain: sam-cell-seg 7200 s, video-processing / train-fasttext /
  winning-avg-corewars 3600 s; worst case ~04:30).
- Check: `sudo find ~/arcnave-harness/bench/phase2/results/tb_jobs/tb39 -mindepth 2 -maxdepth 2 -name result.json | wc -l`
  (39 = done), `tmux capture-pane -pt p2 | grep TB_DONE`, per-task: `sudo python3 bench/phase2/tb/first_hook.py
  bench/phase2/results/tb_jobs/tb39`.

## 6. Pending (in order, with gates)

1. TB 39 done -> `python3 bench/phase2/tb/tb_record.py bench/phase2/results/tb_jobs/tb39 1c+1c.1+1d` and
   `--matrix bench/phase2/tb/tb39_tasks.txt`; first-hook attribution table (budget dimension: tokens -> 1c, wall -> 1d).
2. ARC hard x3 + db01 on HEAD (1c.1 + 1d): `bench/phase2/run_arc.sh 1d_arc '^(dc07|df09|en05|r10|r20|db01)_' 3`,
   then eval30. **Gate**: hard tier not below 1c's 87.0 beyond noise (±2 tasks-worth / avg of 3) and eval30 = 100 %;
   else `git revert` 1d (and/or 1c.1) and re-check.
3. Decide 1e (background long commands): only if TB shows runs ended by a single command timeout. So far none.
4. Write results into `CHECKLIST_RESULTS_PUBLIC.md` (laptop repo, "Phase 2 Batch 1") + STATUS.md; commit + push
   `phase2`.
5. Message the Batch 2 session ("Batch 2 hook analysis and proposal") that Batch 1 is done and the GPU is free.
6. Stop the VM (`gcloud compute instances stop ...`), verify `TERMINATED` — unless Batch 2 needs it right away.

## 7. Decisions

Made by the user: proposals approved (1a-1e, order 1a, 1b, 1c, 1d/1e); stay on Spot after the preemption;
TB fix-check = 39 tasks x 1 run, full 89 x 2-3 in Batch 5; apply 1d before the single TB run; stop TB and restart
after the 1c.1 fix, label the partial run `pre-1c.1`; no cache-credit correction factor now; Batch 5 to use vLLM
`usage.prompt_tokens_details.cached_tokens`; do not change the TB bundle during the run; add the 4 TB tasks
(protein-assembly, video-processing, winning-avg-corewars, write-compressor) to the budget-ended set (they are in the 39).

Still open: 1e yes/no (after TB); whether to keep 1d if ARC hard regresses; Spot vs on-demand for the long Batch 5 runs;
`stopped_by` attribution fix in `orchestrator.py` (label = last intervention) — Batch 2.

## 8. Known issues, risks, not verified

- Cache credit 7-9 % high -> weighted budget understates real compute by ~25-33 % (r20 ~194K vs 143K, df09 ~466-515K
  vs 346K) [verified numbers, recorded in NOTES.md].
- `stopped_by` shows the LAST intervention; use `tb/first_hook.py` for attribution.
- Single TB run per task: flips are expected (build-cython-ext fail -> pass (pre-1c.1) -> fail).
- Not verified: full 53-task ARC with Batch 1 (only the 6-task re-run set); judge-on scores; 1d on ARC (step 2);
  laptop RTX 4050 fit (harness-only changes, no model change); 1e.
- Spot VM: preempted once (20:16 IST); `maxRunDuration` 16 h with STOP on termination (config) [verified config];
  stock-outs on restart are common in asia-south2-a.
- `tb_runs.csv` full89 rows have commit label `baseline-v0.1.3` (set by hand; the root-owned job dir blocked the meta).

## 9. Resume (session died / VM preempted)

```bash
gcloud compute instances describe arcnave-train-v3 --zone asia-south2-a --project arcnave-dev-6711 --format="value(status)"
gcloud compute instances start arcnave-train-v3 --zone asia-south2-a --project arcnave-dev-6711   # retry on stock-out
gcloud compute ssh arcnave-train-v3 --zone asia-south2-a --project arcnave-dev-6711 --tunnel-through-iap
# on the VM
cd ~/arcnave-harness && git status && git log --oneline -3          # expect branch phase2
sudo journalctl -b -u google-startup-scripts | tail -2                # expect "No startup scripts to run"
tmux new -d -s vllm 'source .venv/bin/activate; ./serve.sh mtp 2>&1 | tee serve.log'
curl -s localhost:8000/v1/models                                      # wait until it answers
# ARC re-run interrupted: keep finished runs, run the rest
RESUME=1 bench/phase2/run_arc.sh <tag> '^(dc07|df09|en05|r10|r20|db01)_' 3
# TB interrupted: record finished trials, re-run only the missing tasks under a new tag (same bundle commit)
python3 bench/phase2/tb/tb_record.py bench/phase2/results/tb_jobs/tb39 1c+1c.1+1d
bench/phase2/tb/run_tb.sh tb39b <missing tasks...>
```

## 10. Other sessions

Batch 1 (this) -> Batch 2 (hooks: verify_cap / loop_stop / reasoning_stall / stopped_by label; branch `batch2`, worktree
`~/arcnave-harness-batch2`, CPU only until the GPU is free; it rebases onto final `phase2`) -> Batch 3 (ingest).
Batch 2 asked to be messaged when Batch 1 is finished and the GPU is free.
