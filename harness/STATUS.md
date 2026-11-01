# STATUS

Live status per batch. Updated after every milestone and pushed on the batch's branch. Times are IST.
Details and resume steps: `HANDOFF_BATCH<N>.md`.

## Batch 1 — budget, limits, output handling (branch `phase2`)

Baselines (never overwritten): ARC v2 judge-off ours 90.0 / Pi 93.0; ARC hard tier v2 re-score 54.9 (v1: 54.2);
TB 2.1 41.6 % (37/89). Gates for every fix: before/after on its re-run set, 30 old eval tasks = 100 %.

| step | time (IST) | result | gate | errors | next step | decision needed |
|---|---|---|---|---|---|---|
| VM start + checks | 18:36 | no startup script / watchdog / shutdown timer; vLLM mtp up | pass | Spot stock-out on 1st try; install_v2.sh had not run (ran it, VM git identity set) | v2 verifiers, phase2 branch | – |
| Push vm-private-day4 | 18:52 | new branch fcc7be8; other remote branches untouched | pass | – | 1a | – |
| 1a tool-output cap (8371da3) | 19:08-20:00 | ARC hard 54.9 -> 57.9, db01 0.667 -> 0.972; TB gcode 0 -> 0 | eval30 100 % pass; kept | – | 1b | – |
| 1b context overflow (93515c4) | 20:01-20:53 | hard 57.9 -> 68.6, db01 1.000, df09 0 -> 0.644 | eval30 100 % pass; kept | Spot preemption 20:16, resumed 20:27 (RESUME=1) | 1c | – |
| 1c weighted budget (32480b5) | 20:55-21:30 | hard 68.6 -> 87.0 (r20 0.982, en05 0.933, df09 0.841) | eval30 100 % pass; kept | – | 1d | – |
| 1d caller deadline (b8b3d6a) | 21:33 | committed; unit tests 31/31 | – | – | TB 39 | – |
| TB 39 first try | 21:34-21:55 | stopped after 6 trials, labelled pre-1c.1 (not used) | – | 1c bug: masking dropped all cache credit (build-pov-ray budget_stop at 850 s of 12000 s) | 1c.1 | stop + restart: user approved |
| 1c.1 cache credit fix (ab5d385) | 21:57-22:15 | credit/vLLM hits 1.07-1.09; hard stop works (40K budget test) | eval30 100 % pass; tests 32/32 | credit 7-9 % high: recorded, no correction (user) | TB 39 once | – |
| TB 39 x 1 run (1c + 1c.1 + 1d) | 22:18 - running | 22/39 at 23:11: 2 pass (compile-compcert, financial-document-processor); no stop by token or wall budget so far | – | crack-7z-hash: fabricated "done" with 0 tool calls (Batch 4) | record flips + first-hook attribution | – |
| Plan C: VM chain armed | 23:33 | tmux 'chain': run_batch1_tail.sh (waits TB, then ARC hard x3 + eval30) -> batch2 -> batch3 -> STATUS -> push+verify; no auto shutdown | dry-run ok | – | chain runs on the VM (laptop not needed) | Batch 2/3 must write ~/chain/run_batch{2,3}_gpu.sh |
| ARC hard x3 on 1c.1 + 1d | after TB (~01:00 [estimate]) | – | hard >= 87.0 within noise; eval30 100 % | – | 1e decision | keep/revert 1d if it regresses |
| 1e background commands | after ARC | not implemented | – | – | only if TB shows command-timeout stops | yes/no |
| Results + push, notify Batch 2, VM stop | end | – | VM TERMINATED verified | – | Batch 2 | – |

## Batch 2 — loop guard, verify_cap, reasoning_stall (branch `batch2`)

Updated 2026-10-27 07:12 IST. Details: `HANDOFF_BATCH2.md`, `bench/phase2/batch2/PROPOSAL.md`.

| step | time IST | result | gate | errors | next step | decision needed |
|---|---|---|---|---|---|---|
| 1. Evidence + search + proposal | 20:00–≈20:40 | 19 TB stops: 12 false positive, 3 correct, 4 really budget_warn; sources: OpenHands, Gemini CLI | approval: **pass** (2a, 2b, 2c, 2d.1) | — | implement on CPU | — |
| 2. Source lines confirmed | ≈21:00 | OpenHands @ e324989 (4/3, window 20, stop); Gemini @ cd1b45c (full-args key, warn then stop) | **pass** | — | — | — |
| 3. Worktree + branch | 20:55 | `~/arcnave-harness-batch2`, `batch2` @ 32480b5 (Batch 1 1c) | **pass** (Batch 1 folder untouched) | — | — | — |
| 4. Code: 2a, 2b+2c, 2d.1 | 21:08–21:11 | 7820f96, 371a289, 9f66366 | — | NEET pushback test broke → pushback cap kept (9f66366) | — | remove pushback cap too? (kept for now) |
| 5. Unit tests (VM CPU) | 21:11 | 36/36, 3 runs | **pass** | Windows-only failures locally (not on VM) | — | — |
| 6. Offline mock benchmark | 21:12 | 20.0 % before and after; 1 stop-label change | **pass** | — | — | — |
| 7. Replay on recorded runs | ≈21:05 | new detector fires 0/94 TB, 0/199 ARC | **pass** (no false positives) | — | — | — |
| 8. Push `origin/batch2` | ≈21:12 | 9f66366 pushed, no force | **pass** | — | — | — |
| 9. Wait for Batch 1 | 23:11 | Batch 1 TB 39 re-run still running (GPU 100 %), `phase2` @ 34d9618 | waiting | — | merge onto `phase2` | — |
| 10. Merge phase2 into batch2 | 23:33 | 48248a2 = merge of phase2 @ 900c469 (merge, not rebase: no force push); conflicts hooks.py HookState + STATUS.md resolved | unit tests 38/38 ×3 on VM: **pass** | — | chain script | — |
| 10b. GPU chain armed | 23:41 | ~/chain/run_batch2_gpu.sh installed (source a100d54); dry-run OK (unit OK, base OK, report parses Batch 1 tb39); push line added | dry-run: **pass** | — | runs automatically after ~/chain/BATCH1_DONE | — |
| 10c. Owner safety rules | 00:16 | c63c8aa: steps under lib.sh run_watched (vLLM /health, 5 error runs), no vLLM restart, deadline cap, INVALID runs excluded + counted (valid and all-runs), GATE_FAIL file; report tested locally on Batch 1 1c/1c.1 results | local test: **pass**; **VM install: NOT DONE** | gcloud auth expired (non-interactive re-auth impossible) | after `gcloud auth login`: ff worktree, reinstall ~/chain/run_batch2_gpu.sh, dry-run — before batch2 starts (~01:30-02:30) | user: run `gcloud auth login` |
| 11. 30 old eval tasks (chain) | — | waiting for BATCH1_DONE | **100 %** | — | TB subset | — |
| 12. TB subset (15 tasks, 1 run, chain) | — | waiting | no passing task lost beyond ±2; bad-args-after-cut = 0 | — | ARC hard ×3 | — |
| 13. ARC hard ×3 + db01 (chain) | — | waiting | not below Batch 1 hard tier beyond noise | — | report to user (VM: no auto shutdown; 16 h max run stops it ≈12:25) | — |
| 14. Report before/after | — | not started | — | — | wait for user | keep / revert per commit |

### Batch 2 chain results (auto, ~/chain/run_batch2_gpu.sh)

| step | time (IST) | result | gate | errors | next step | decision needed |
|---|---|---|---|---|---|---|
| b2 eval30 | 02:59 | 100.0 % (before 100.0 %) | pass | – | TB subset | – |
| b2 TB subset (15) | 02:59 | pass 4/15 (Batch 1 1, full89 0), finished 15, lost none, bad args after cut 4 | FAIL | phase2 18b2299 ahead by docs/results only, not merged | ARC | – |
| b2 ARC hard x3 + db01 | 02:59 | 89.7 (before 76.7 ± 16.3) | pass | – | report to user | keep / revert per commit (user) |

### Batch 2 results re-scored with the INVALID rule (07:10 IST, results_v2/)

The chain ran the older installed script (c0b24a2: gcloud auth had expired, c63c8aa not installed); harness code is the same.
Re-scored on CPU with run_check.py (valid-only and all-runs). Chain push of 5c6e22f was rejected (non-fast-forward); merged as 2082f1e.

| step | time (IST) | result | gate | errors | next step | decision needed |
|---|---|---|---|---|---|---|
| b2 eval30 | 07:07 | 100.0 % valid (30/30) · 100.0 % all (before 100.0 % valid (30/30) · 100.0 % all) | pass | invalid 0 | TB subset | – |
| b2 TB subset (15) | 07:07 | 4/13 valid · 4/15 all (Batch 1 1/10 valid · 1/15 all, full89 0/7 valid · 0/15 all), finished 15, lost none, bad args after cut 4 | FAIL | – | ARC | – |
| b2 ARC hard x3 + db01 | 07:07 | 89.7 valid (18/18) · 89.7 all (before 76.7 valid (18/18) · 76.7 all) | pass | invalid 0 | report to user | keep / revert per commit (user) |
| b2 GATE_FAIL | 07:10 | TB gate: bad args after a stall cut = 4 (3 at the 32,768 output limit, 1 at 15,518; none at 4096) | **GATE_FAIL** (recorded only) | – | user | keep/revert 2a-2c and 2d.1 |

### Batch 1 chain results (auto, ~/chain/run_batch1_tail.sh)

| step | time (IST) | result | gate | errors | next step | decision needed |
|---|---|---|---|---|---|---|
| TB 39 x 1 run (1c + 1c.1 + 1d) | 22:18-00:39 | 2/31 pass, INVALID 8; first stop: verify_cap 20, none (agent answered) 12, loop_stop 3, budget_stop (wall) 2, budget_stop (steps) 1, budget_stop (tokens) 1 | – | – | ARC hard x3 | – |
| ARC hard x3 + db01 on HEAD | 00:39-01:10 | hard tier 72.0 valid / 72.0 all (1c 87.0); runs 18/18, INVALID 0 | GATE_FAIL | – | eval30 | keep or revert 1d / 1c.1 (owner) |
| 30 old eval tasks on HEAD | 01:10 | 100.0 %, INVALID 0 | pass | – | Batch 2 GPU (chain) | – |

### Chain run 2026-10-27 03:00 IST (~/chain/chain.sh, auto)

| step | time (IST) | result | gate | errors | next step | decision needed |
|---|---|---|---|---|---|---|
| chain batch1 | 01:10 IST | Gates: eval30 100 % (and no INVALID run): PASS; ARC hard tier (valid runs) >= 80.3 (1c 87.0 minus one task-trial): FAIL (72.0) | GATE_FAIL | done  | next stage | owner: keep or revert |
| chain batch2 | 02:59 IST | Batch 2 @ c0b24a2: eval30 100.0% [pass]; TB 4/15 (Batch 1 1, full89 0; lost 0, bad-args-after-cut 4) [FAIL]; ARC 89.7 vs 76.7±16.3 [pass]; gates not all pass (decision: user) | pass | done  | next stage | – |
| chain batch3 | 03:00 IST | see ~/chain/logs/batch3.log | – | FAILED_SMOKE  | next stage | owner: re-run with --retry-failed or fix |

### Chain run 2026-10-27 07:11 IST (~/chain/chain.sh, auto)

| step | time (IST) | result | gate | errors | next step | decision needed |
|---|---|---|---|---|---|---|
| chain batch1 | 01:10 IST | Gates: eval30 100 % (and no INVALID run): PASS; ARC hard tier (valid runs) >= 80.3 (1c 87.0 minus one task-trial): FAIL (72.0) | GATE_FAIL | done  | next stage | owner: keep or revert |
| chain batch2 | 02:59 IST | Batch 2 @ c0b24a2: eval30 100.0% [pass]; TB 4/15 (Batch 1 1, full89 0; lost 0, bad-args-after-cut 4) [FAIL]; ARC 89.7 vs 76.7±16.3 [pass]; gates not all pass (decision: user) | GATE_FAIL | done  | next stage | owner: keep or revert |
| chain batch3 | 07:11 IST | see ~/chain/logs/batch3.log | GATE_FAIL | failed  | next stage | owner: re-run with --retry-failed or fix |

### Chain run 2026-10-27 07:22 IST (~/chain/chain.sh, auto)

| step | time (IST) | result | gate | errors | next step | decision needed |
|---|---|---|---|---|---|---|
| chain batch1 | 01:10 IST | Gates: eval30 100 % (and no INVALID run): PASS; ARC hard tier (valid runs) >= 80.3 (1c 87.0 minus one task-trial): FAIL (72.0) | GATE_FAIL | done  | next stage | owner: keep or revert |
| chain batch2 | 02:59 IST | Batch 2 @ c0b24a2: eval30 100.0% [pass]; TB 4/15 (Batch 1 1, full89 0; lost 0, bad-args-after-cut 4) [FAIL]; ARC 89.7 vs 76.7±16.3 [pass]; gates not all pass (decision: user) | GATE_FAIL | done  | next stage | owner: keep or revert |
| chain batch3 | 07:22 IST | Batch 3 ParseBench all-runs (valid-only): baseline 17.1 (18.6) -> best b3_qwen_layout 43.2 (43.7), 1 invalid (gate all-runs >= 55.0: FAIL); qwen_layout 43.2 | GATE_FAIL | done  | next stage | owner: keep or revert |

Each batch keeps its own section and updates it after every milestone (on its own branch: commit + push, never force).
Columns: step · time (IST) · result · gate (pass / fail / n.a.) · errors · next step · decision needed.

## Batch 3: document parsing / ingest (branch `batch3`)

| step | time (IST) | result | gate | errors | next step | decision needed |
|---|---|---|---|---|---|---|
| Step 1a: evidence (ParseBench outputs read-only from the VM) | 2026-10-26 21:52 | per-dimension baseline arcnave-100: Tables 0.0, Charts 0.0, Content 80.3, Formatting 4.1, Grounding 8.8, **overall 18.6** (unchanged) | n.a. | none | search | — |
| Step 1b: search and proposal rev 1 | 2026-10-26 ~22:05 | candidates with sources; Nemotron-3.5-Parse 75.20 is the top open-weight parser that is not AGPL [source] | n.a. | none | user review | parser choice |
| Step 1c: proposal rev 2 (local 32 GB profile) | 2026-10-26 22:18 | pluggable backend; real weights: Nemotron 1.18 GiB BF16, PaddleOCR-VL-1.6 1.79 GiB, MinerU 2.15 GiB; G4 "7 GB" = vLLM KV preallocation (Qwen weights 24.6 GiB, KV pool 57.25 GiB) | n.a. | none | user decisions | device details |
| Step 1d: user decisions recorded | 2026-10-26 23:11 | Nemotron primary (G4); PaddleOCR-VL-1.6 6-bit MLX backup (local); MinerU optional; Chandra excluded; flag OFF by default; Qwen 0.85 allowed with 30-eval regression; no Samacheer pre-parse ship; user provides Tamil key-fact Q&A | n.a. | none | handoff | gates (≥ 55?), device, OpenMDW legal check |
| Step 1e: handoff and STATUS committed, `batch3` pushed | 2026-10-26 23:2x | docs only; no code, no GPU job, VM untouched | n.a. | none | wait for Batch 2 to finish and the GPU to be free, then P1 (pluggable `ingest.py`, flag OFF) | go-ahead for Step 2 |
| P1: pluggable ingest.py (flag off) | 2026-10-26 23:44 | 4bf4374: unit 26/26 ×3 (master 21/21); mock regression 20.0% vs 20.0%, 0 task diffs; byte-identical 101 docs / 431 hashes, 0 diffs | pass | none | arm GPU chain | — |
| Plan C: parser venvs + models | 2026-10-26 23:40 | ~/venvs/parse (vLLM 0.31.0 + Nemotron plugin), ~/venvs/parse-client (parse-bench 1.0.4 freeze + PaddleOCR 3.7.0 CPU); Nemotron @62cb1e4, PaddleOCR-VL-1.6 @c5630ab; disk 136 GB free | pass | none | dry run | — |
| Plan C: run_batch3_gpu.sh dry run | 2026-10-27 00:00 | ARMED, 16/16 checks; worst case 225 min (my estimate), every arm fits if Batch 3 starts by 08:25 IST; side util 0.046 (GPU free 5.3 GiB) | pass | first dry run: layout adapter + summary bug, fixed | chain runs after Batch 2 | gate ≥ 55 approved?; Tamil docs (user) |
| Plan C: chain rules update (Batch 1 message) | 2026-10-27 00:12 | deadline 10:30 IST (chain cap 10:40, global 11:00); 5 consecutive failed parses abort an arm; INVALID runs counted, valid-only and all-runs scores (baseline 18.6 valid-only = 17.1 all-runs); GATE_FAIL file; ~/chain/smoke_batch3.sh (setup + CPU plumbing + 2 known-good Qwen table pages); dry run ARMED | pass | Qwen smoke pages not run yet (GPU busy with TB); plumbing checked against the harness mock server | chain runs smoke then batch3 after Batch 2 | gate ≥ 55 on all-runs ok? |
| Batch 3 arm qwen_layout (chain) | 10-27 07:10 |  | failed | rc 1, missing reports 5 | next arm | — |
| Batch 3 GPU chain finished | 10-27 07:11 |  | FAIL (≥ 55) | see ~/chain/logs/batch3.log | user review; Tamil key-fact arm when docs arrive | keep Nemotron primary? adopt flag ON later? |
| Batch 3 arm nemotron_double (chain) | 10-27 07:16 | Batch 3 ParseBench: no arm produced a full score (gate: FAIL); see ~/chain/logs/batch3.log | failed | rc 3, missing reports 5 | next arm | — |
| Batch 3 arm nemotron_triple (chain) | 10-27 07:16 | Batch 3 ParseBench: no arm produced a full score (gate: FAIL); see ~/chain/logs/batch3.log | failed | rc 3, missing reports 5 | next arm | — |
| Batch 3 arm nemotron_single (chain) | 10-27 07:16 | Batch 3 ParseBench: no arm produced a full score (gate: FAIL); see ~/chain/logs/batch3.log | failed | rc 3, missing reports 5 | next arm | — |
| Batch 3 arm qwen_layout (chain) | 10-27 07:20 | Batch 3 ParseBench all-runs (valid-only): baseline 17.1 (18.6) -> best b3_qwen_layout 43.2 (43.7), 1 invalid (gate all-runs >= 55.0: FAIL); qwen_layout 43.2 | done | rc 0, missing reports 0 | next arm | — |
| Batch 3 arm paddle (chain) | 10-27 07:21 | Batch 3 ParseBench all-runs (valid-only): baseline 17.1 (18.6) -> best b3_qwen_layout 43.2 (43.7), 1 invalid (gate all-runs >= 55.0: FAIL); qwen_layout 43.2 | failed | rc 3, missing reports 5 | next arm | — |
| Batch 3 GPU chain finished | 10-27 07:22 | Batch 3 ParseBench all-runs (valid-only): baseline 17.1 (18.6) -> best b3_qwen_layout 43.2 (43.7), 1 invalid (gate all-runs >= 55.0: FAIL); qwen_layout 43.2 | FAIL (≥ 55) | see ~/chain/logs/batch3.log | user review; Tamil key-fact arm when docs arrive | keep Nemotron primary? adopt flag ON later? |
