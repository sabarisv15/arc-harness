# HANDOFF — Phase 2 Batch 2 (loop guard, verify_cap, reasoning_stall)

Written 2026-10-26 23:20 IST, updated 23:45 IST (merge onto phase2, GPU chain armed) and 00:18 IST 27 Oct (owner safety rules). Labels: **[verified]** = checked by a command or test in this batch; **[estimate]** = my
reading or guess, not measured. Detailed evidence and sources: `bench/phase2/batch2/PROPOSAL.md`. Live progress: `STATUS.md`.

## 1. Goal and scope
- **Goal:** fix the harness hooks that stopped Terminal-Bench 2.1 runs early: `verify_cap` (13 labelled stops),
  `reasoning_stall` (6 labelled), and the loop guard (gcode-to-text false positive, smoke run).
- **In scope (approved: 2a, 2b, 2c, 2d part 1):**
  - 2a: `stopped_by` records the hook that ended the run (it used to record the last hook logged).
  - 2b + 2c: replace the loop guard and `verify_cap` with one stuck detector (OpenHands thresholds, Gemini CLI
    warn-then-stop); one write/edit-only step after a loop stop.
  - 2d.1: the retry after a stall cut keeps the step's `max_tokens` (it was capped at 4096).
- **Out of scope:** 2d part 2 (A/B: stall cut on vs off) — approved for later only; `presence_penalty`; budget and
  wall limits (Batch 1); document parsing (Batch 3); the 4 runs labelled `reasoning_stall` that budget_warn really
  ended (moved to Batch 1's re-run set, acknowledged by that session).

## 2. Rules set by the user
- Only proven patterns found by internet search (primary source checked at the line level); do not invent fixes;
  "no proven pattern found" when there is none.
- Before/after table with per-task stop reason (first-hook attribution).
- 30 old eval tasks must stay at 100 % (regression gate).
- Do not overwrite baseline numbers: ARC judge-off **90.0** / Pi **93.0**, TB 2.1 **41.6 %** (37/89). No special-casing.
- No force push. Do not touch `master` or `vm-private-day4`. Do not merge into them.
- Separate worktree; do not edit Batch 1's folder `~/arcnave-harness` while Batch 1 runs.
- GPU tests only after Batch 1 is done; one GPU job at a time; VM watchdog/shutdown in place; stop the VM when done.
- Batch 3 does not start without the user's approval.

## 3. Started — timeline (IST, 2026-10-26)
| time | event |
|---|---|
| 20:00 | Step 1 started: TB `full89` + `smoke5` job dirs and baseline hook code copied read-only from the VM |
| ≈20:06 | old-hook replay over 89 trajectories (19 harness-stopped failures classified) |
| ≈20:40 [estimate] | proposal written; user approved 2a/2b/2c/2d.1 later (exact time not recorded) |
| 20:55 | worktree `~/arcnave-harness-batch2`, branch `batch2` created; 20:56 moved to Batch 1 `phase2` @ `32480b5` (1c) |
| ≈21:00 | source lines confirmed: OpenHands @ `e324989`, Gemini CLI @ `cd1b45c` |
| ≈21:05 | new-detector replay: TB 94 + ARC 199 trajectories |
| 21:08 | commits `7820f96`, `371a289`; 21:11 `9f66366`; pushed to `origin/batch2` |
| 23:11 | check: Batch 1 still running its TB 39-task re-run (GPU 100 %); Batch 2 GPU tests not started |
| 23:33 | `48248a2`: merged `phase2` @ `900c469` into `batch2` (merge, not rebase: no force push); unit tests 38/38 ×3 on VM |
| 23:41 | `a100d54`: GPU chain script; installed as `~/chain/run_batch2_gpu.sh`; dry-run OK; push line added to `~/chain/push_branches.txt` |
| 00:07 | Batch 1 re-armed the chain with owner safety rules (smoke test, run_watched aborts, INVALID runs, deadline 11:00, GATE_FAIL) |
| 00:16 | `c63c8aa`: script + report follow those rules; report tested locally; **not installed on the VM: gcloud auth expired** |

**Commits on `batch2`** (base `32480b5` = Batch 1 `phase2-1c`; no tags yet for Batch 2):
- `7820f96` — 2a–2c: OpenHands/Gemini stuck detector replaces loop guard and verify_cap; real stop reason.
- `371a289` — 2d.1: stall re-ask keeps the step's output budget.
- `9f66366` — 2b: keep the re-check cap after a user dispute (pushback).
- `defc142` — HANDOFF_BATCH2.md, STATUS.md, `bench/phase2/batch2/` (proposal copy, replay scripts).
- `48248a2` — merge of `phase2` @ `900c469` (1c re-run, 1d deadline, 1c.1 cache credit); conflicts hooks.py HookState, STATUS.md.
- `a100d54` — `bench/phase2/batch2/run_batch2_gpu.sh`, `b2_report.py`, `tb_subset.txt` (15 tasks).
- `c63c8aa` — owner safety rules: run_watched per step, no vLLM restart, deadline cap, INVALID runs (run_check.py), GATE_FAIL.

**Branches:** `batch2` (local worktree on the VM + `origin/batch2` on GitHub). Pushing it also put Batch 1's then-unpushed
`phase2` commits (up to `32480b5`) on GitHub under `batch2` only.

**Paths (VM `arcnave-train-v3`, zone asia-south2-a):**
- worktree: `~/arcnave-harness-batch2` (branch `batch2`)
- Batch 1 (do not edit): `~/arcnave-harness` (branch `phase2`)
- TB evidence used: `~/arcnave-harness-public/bench_public/terminal_bench/jobs/{full89,smoke5}`
- ARC evidence used: `~/arcnave-harness/bench/results_day4/data/trajectories`, `bench/phase2/results/{1a,1b}_arc/data/trajectories`
- mock benchmark outputs: `/tmp/arcnave_eval_mock_b1c.json` (base), `/tmp/arcnave_eval_mock_b2.json` (batch2) — /tmp, not durable

## 4. Done
**Evidence (TB full89, 19 harness-stopped failures, first-hook attribution) [verified by trajectory replay]:**

| bucket | n | tasks |
|---|---|---|
| verify_cap false positive | 12 | caffe-cifar-10, circuit-fibsqrt, financial-document-processor, git-multibranch, large-scale-text-editing, mailman, mcmc-sampling-stan, path-tracing, qemu-startup, query-optimize, torch-pipeline-parallelism, feal-differential-cryptanalysis |
| verify_cap correct stop (real loop) | 3 | build-pov-ray, dna-assembly, sqlite-db-truncate |
| budget_warn (labelled reasoning_stall) | 4 | protein-assembly, video-processing, winning-avg-corewars, write-compressor |
| loop guard false positive (smoke5) | 1 | gcode-to-text |

Also [verified]: 8 of 18 "bad arguments" tool calls in full89 came right after a stall-cut retry capped at 4096 tokens.

**Tests [verified]:**

| check | before (`32480b5`) | after (`9f66366`) |
|---|---|---|
| unit tests (VM CPU) | 30/30 | 36/36, 3 runs in a row |
| offline mock benchmark (30 tasks) | 20.0 % | 20.0 %; only diff: `w03_loop_guard` stop label `verify_cap` → `loop_stop`, score 1.0 both |
| new detector on recorded TB runs (94) | old hooks ended 20 | fires in **0** |
| new detector on recorded ARC runs (199) | old hooks ended 8 (verify_cap 5, loop_stop 3) | fires in **0**; the 3 old loop_stops had all-distinct calls = false positives |

**Not done yet:** the GPU before/after (30 eval, TB subset, ARC hard ×3). No real-model numbers exist for Batch 2.

### 4b. GPU results (chain run 01:10–02:59 IST on batch2 @ c0b24a2; re-scored 07:10 IST with the INVALID rule) [verified]
The chain ran the older installed script (gcloud auth had expired, so c63c8aa was not installed); the harness code it
tested is identical to c63c8aa (that commit changed only the chain scripts). Full tables: `bench/phase2/batch2/results_v2/`.

| check | before | after | gate |
|---|---|---|---|
| eval30 | Batch 1 1d 100 % | **100 %** (30/30 valid) | pass |
| TB subset (15, 1 run) | Batch 1 tb39 1/15 all (1/10 valid); full89 0/15 | **4/15 all (4/13 valid)**; lost 0 | **GATE_FAIL**: bad args after a stall cut = 4 |
| ARC hard ×3 + db01 | Batch 1 1d 76.7 ± 16.3 (18/18 valid) | **89.7** (18/18 valid) | pass |

- TB gained: git-multibranch, large-scale-text-editing, mcmc-sampling-stan (financial-document-processor kept).
- New detector in real runs: 2 `loop_stop` (build-pov-ray, mailman), both identical call + identical output — real loops,
  not false positives. mailman's write/edit step tried `/etc/mailman3/mailman.cfg` (outside /work) → empty final (INVALID).
- ARC: no Batch 2 run first-stopped by a loop/verify hook; Batch 1 1d's three 0-score runs were first-stopped by the old
  `loop_stop` (dc07 t1, df09 t1) and `verify_cap` (df09 t2). Batch 2 df09 t0 = 0 by `budget_stop`.
- Bad args after a stall cut (2d.1 gate): circuit-fibsqrt 1, feal-differential 2, dna-assembly 1. None at 4096 (the old cap
  is gone); 3 at the 32,768 output limit, 1 at 15,518 → output-length overflow in the thinking-off re-ask, the same failure
  full89 had without cuts (4 calls at 32,768). Not fixed (no proposal approved for it); Terminus 2's OutputLengthExceeded
  handling (tell the model, ask for smaller pieces) is the documented pattern if the user wants a proposal.
- Single TB run (±2 tasks noise); ARC 3 trials.

## 5. Running now
- **Batch 2: armed, not running.** `~/chain/chain.sh` (tmux `chain`, written by Batch 1) runs
  `timeout 14400 bash ~/chain/run_batch2_gpu.sh` right after `~/chain/BATCH1_DONE` (Batch 1 estimate 01:30–02:30 IST).
  Steps: preflight → unit tests → eval30 → TB subset (15, 1 run, capped so ARC fits) → ARC hard ×3 + db01 → report +
  STATUS rows + local commit; the chain pushes `batch2` at its end. Exit 3 = no BATCH1_DONE (no GPU work).
  Check: `bash ~/chain/run_batch2_gpu.sh --dry-run`, `bash ~/chain/chain.sh --dry-run`, `~/chain/logs/batch2.log`,
  flags `~/chain/flags/b2_*`, results `~/chain/results/batch2/` (`summary.md`, `report.md`, `gates.json`, `DONE`/`FAILED`).
- Batch 1 (other session) at 23:11 IST: `bench/phase2/tb/run_tb.sh tb39 …` running about 55 min, in tmux session `p2`;
  vLLM in tmux `vllm`. `phase2` head `34d9618` (tags up to `phase2-1d`). Check:
  `gcloud compute ssh arcnave-train-v3 --project arcnave-dev-6711 --zone asia-south2-a --tunnel-through-iap --command "tmux ls; nvidia-smi --query-gpu=utilization.gpu --format=csv; git -C ~/arcnave-harness log --oneline -3"`

## 6. Pending (in order, with gates)
1. **Wait for Batch 1's "done, GPU free" message** (that session promised to message this session).
2. **[done 23:33, 48248a2]** ~~Rebase/merge `batch2` onto final `phase2`~~ — at run time the script re-checks: harness-code
   changes on `phase2` → local merge (conflict → FAILED, no GPU job); docs/results-only → no merge. Original note: Dry run against `34d9618`: 1 conflict in
   `harness/hooks.py` `HookState.__init__` (1d added `deadline_s`); keep both sides. No force push → merge `phase2`
   into `batch2` (or rebase onto a new branch name), then push normally.
   Gate: unit tests 100 % on the VM.
3. **30 old eval tasks** (real model). Gate: **100 %**, else stop and report.
4. **TB subset, 1 run** (user, Plan C): 12 verify_cap false positives (qemu-startup is one of them) + 3 real loops = 15
   tasks, `bench/phase2/batch2/tb_subset.txt`. Before = Batch 1 tb39 (same code minus Batch 2) and full89.
   Gate: no passing task lost beyond noise (±2 tasks; 2 of 5 smoke tasks flipped between runs); `bad arguments after
   stall cut` = 0; per-task stop reasons reported.
5. **ARC hard ×3** (df09 and dc07 had loop_stop / verify_cap). Gate: not below the latest Batch 1 hard-tier number
   beyond noise (Batch 1 commit `17a4dae` message: hard tier 68.6 → 87.0 after 1c; not re-checked by me).
6. Keep/revert per commit: keep if gates pass; otherwise `git revert` the failing commit (no history rewrite).
7. VM: no auto shutdown in the chain (Batch 3 runs after Batch 2); the VM's 16 h max run stops it ≈12:25 IST.
8. Report the before/after table + per-task stop reasons; wait for the user. Do not start Batch 3.

## 7. Decisions
**Made by the user:** approve 2a, 2b, 2c, 2d part 1; 2d A/B later; confirm source lines before implementing; send the
4 budget tasks to Batch 1; start CPU work now in a separate worktree; GPU only after Batch 1; TB subset 1 run.

**Made by me (within the approval), open for the user to overrule:**
- Pushback re-check cap kept (removing it broke the NEET pushback test; TB/ARC have no pushback turns).
- No number normalisation in call keys (both sources compare full arguments).
- 2a–2c in one commit (same loop code); 2d.1 separate.

**Still open:** keep/revert 2a–2c (eval30 pass, TB 1→4, ARC 76.7→89.7) and 2d.1 (TB GATE_FAIL on bad args after cut: now output-limit overflow, not the 4096 cap); 2d part 2 (stall cut on vs off); whether the pushback cap should also go; a proposal for output-length overflow (Terminus 2 pattern).

## 8. Known issues, risks, not verified
- **Not verified:** any effect on real-model scores; the "3–6 of 12 false-positive tasks recovered" figure is an
  **[estimate]** from reading trajectories.
- Real loops now run ~2–3 more steps before the stop **[estimate]** (old cap cut them at 3 identical repeats; new
  thresholds 4 + 1).
- Polling with identical output 4× (e.g. a booting service) can still trigger a warn, then a stop (OpenHands #762 case).
- Replays use results as recorded (max 4,000 chars), so equality beyond 4,000 chars was not checked.
- Locally on Windows `test_context_overflow_recovers` fails and the NEET test is flaky (python3 missing in the unsafe
  sandbox); on the VM (Linux) all pass. Use the VM as the reference.
- VM: Spot, GCE `maxRunDuration` 57,600 s (16 h, then STOP), last start 20:25 IST → auto-stop by ≈12:25 IST 27 Oct
  [verified from instance metadata]. At 23:11 IST no harness watchdog script was running and no shutdown was
  scheduled [verified]; set one before Batch 2 GPU jobs.
- The pushed `batch2` branch contains Batch 1's unpushed `phase2` history up to `32480b5`.
- **Installed copy is stale until re-auth [verified 00:16]:** `~/chain/run_batch2_gpu.sh` on the VM is the `c0b24a2`
  version (calls `ensure_vllm`, no INVALID / deadline / GATE_FAIL). Install `c63c8aa` before the chain reaches batch2:
  `cd ~/arcnave-harness-batch2 && git fetch origin batch2 && git merge --ff-only origin/batch2 && install -m 755 bench/phase2/batch2/run_batch2_gpu.sh ~/chain/run_batch2_gpu.sh && bash ~/chain/run_batch2_gpu.sh --dry-run`
- **INVALID rule vs this batch [verified on full89]:** 8 of the 15 subset tasks were INVALID in full89 ("empty answer":
  verify_cap ended them with an empty final). Batch 1 tb39 likely similar (it reported 8 of 37 runs). Valid-only "before"
  sets are therefore small; the report shows valid-only and all-runs numbers and "lost" both ways.
- **TB long pole:** build-pov-ray has a 12,000 s task timeout; with 1d the harness may use ~10,800 s. The TB step is
  capped at (time left − 3,600 s ARC reserve − 600 s) ≈ 2 h 40 min; if it is cut, unfinished tasks are recorded as missing,
  `b2_tb` = failed, ARC still runs [design]. A later `chain.sh --retry-failed` runs only the missing TB tasks.
- chain.sh read `B2_TIMEOUT` at its start (no `timeouts.env` then) → fixed 14,400 s; the script budgets 14,100 s.
- Harbor runs under sudo: on the TB cap the script stops it by job tag (pkill INT, then KILL) and removes the task containers.
- If `phase2` gains harness code before the run, the script merges locally and the chain pushes that merge (not reviewed by me).

## 9. How to resume
```bash
# laptop: a fresh clone of the branch
git clone -b batch2 https://github.com/sabarisv15/arcnave-harness.git arcnave-harness-batch2
# VM: is the worktree there and up to date?
gcloud compute ssh arcnave-train-v3 --project arcnave-dev-6711 --zone asia-south2-a --tunnel-through-iap \
  --command "git -C ~/arcnave-harness worktree list; cd ~/arcnave-harness-batch2 && git fetch origin && git status -sb"
# VM was preempted / worktree lost: recreate it from GitHub (does not touch ~/arcnave-harness's files)
#   git -C ~/arcnave-harness worktree prune
#   git -C ~/arcnave-harness fetch origin batch2 && git -C ~/arcnave-harness worktree add ~/arcnave-harness-batch2 batch2
# unit tests (CPU only)
#   cd ~/arcnave-harness-batch2 && ~/arcnave-harness/.venv/bin/python -m unittest tests.test_harness
# replay the new detector over recorded trajectories (CPU only)
#   python -I bench/phase2/batch2/replay_stuck.py . /tmp/replay.json "<jobs>/full89/*__*" "<jobs>/smoke5/*__*"
```
If the VM is stopped, starting it is a user decision (cost). After a preemption: start the VM, then
`tmux new -d -s chain "nohup bash ~/chain/chain.sh >> ~/chain/logs/chain.out 2>&1"` (finished steps are skipped via flags;
eval30 re-runs, TB runs only missing tasks, ARC resumes with RESUME=1). Re-install after editing the source:
`install -m 755 ~/arcnave-harness-batch2/bench/phase2/batch2/run_batch2_gpu.sh ~/chain/run_batch2_gpu.sh`.

## 10. Dependencies on other sessions
- **Batch 1** ("Phase 2 budget, limits, output handling") → must finish and free the GPU first; Batch 2 rebases onto
  its final `phase2`. Batch 1 owns the 4 budget-ended tasks and reports budget stops by first hook.
- **Batch 2** (this) → GPU tests, then report; results feed the user's go/no-go.
- **Batch 3** (document parsing, other session) → starts only after the user approves; Batch 2 does not touch it.
