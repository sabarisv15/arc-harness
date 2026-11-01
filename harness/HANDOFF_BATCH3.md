# HANDOFF — Phase 2 Batch 3 (document parsing / ingest)

Written 2026-10-26 23:2x IST. Branch `batch3`, cut from `master` = `f059683` (`baseline-v0.1.3`). Only docs are
committed here; no harness code was changed. Labels used below: **[verified]** = read from a file, log, checkpoint
or API in this session; **[source]** = taken from a linked web page and not re-run by us; **[my estimate]** = my own
calculation or guess, not measured.

The full proposal, with every source link, is `PHASE2_BATCH3_STEP1_PROPOSAL.md` on this branch (revision 2).
Live status lines are in `STATUS.md` (Batch 3 section).

---

## 1. Goal and scope

**Goal.** Raise document-parsing quality (ParseBench, plus real Tamil, scanned, table and chart documents) with an
offline, open-source parser pipeline that fits two targets:
- (a) the G4 VM (RTX PRO 6000, 96 GB, CUDA) that serves Qwen3.8-27B NVFP4 on vLLM;
- (b) a local 32 GB unified-memory device without CUDA that runs the post-trained model as Q4.

**In scope:**
- Step 1, done: evidence, internet search for proven patterns, and the proposal.
- Step 2 and later, not started:
  - make `harness/ingest.py` take a pluggable parser backend behind a config flag that is OFF by default;
  - add a ParseBench adapter in `bench_public/` that also emits `layout_pages`;
  - run the per-dimension ParseBench tests and the real-world tests.

**Out of scope:**
- the agent loop and hooks (Batches 1 and 2);
- relevance-gate thresholds;
- proprietary or cloud parsing APIs;
- AGPL parsers (PyMuPDF / PyMuPDF4LLM, the KDL family);
- pre-parsing the Samacheer books on G4 to ship them (rejected by the user, §7);
- Batch 4.

## 2. Rules the user set

- Propose only patterns proven in an internet source. Do not invent fixes; if there is no proven pattern, say "no proven pattern found".
- Every change gets a before/after table.
- The 30-eval regression must pass at 100% before anything is kept.
- Never overwrite the baseline numbers: **ARC 90.0 / Pi 93.0, TB 41.6** (and ParseBench arcnave-100 **18.6**).
- No force push. Never touch the `master` or `vm-private-day4` branches.
- Keep VM hours to the minimum, and stop the VM when done (only on the user's instruction; it is a SPOT VM).
- Only one GPU job at a time on the VM.
- Batch 3 Step 1 itself was read-only on the VM: no code edits, no GPU job, no commit there.
- Do not start Batch 4. Wait for approval.
- No secrets, tokens, keys or personal data in any file.

## 3. Started: timeline, commits, branches, paths

| time (IST, 2026-10-26) | event |
|---|---|
| 21:50 | Step 1 brief received: search and proposal only, VM read-only |
| ~21:52 | Copied the ParseBench outputs from the VM read-only (`tar` over `gcloud compute ssh`) to a local scratchpad |
| ~22:05 | Proposal revision 1 written (per-dimension evidence, candidates, routing, test plan) |
| 22:12 | New requirement: local 32 GB Q4 target, pluggable backend, real memory footprints |
| 22:18 | Proposal revision 2 written (§6: profiles, the "7 GB" breakdown, 32 GB budget) |
| 23:11 | Handoff and STATUS requested; the user's decisions received (§7) |
| 23:2x | `batch3` branch created from `master` f059683; HANDOFF_BATCH3.md, STATUS.md and the proposal committed and pushed (normal push) |

**Commits and tags:**
- `f059683` (master, tagged `baseline-v0.1.3` on the VM): v0.1.3 Day-3 fixes. This is the base; it is unchanged.
- The `batch3` tip (see `git log -1 origin/batch3`): docs only, i.e. this handoff, `STATUS.md` and the proposal.
- No tags were created by Batch 3.

**Branches:**
- `batch3`: this work.
- Not touched: `master`, `vm-private-day4`, `batch2`, `laptop-wip`, `arc-bench-v2-verifiers`.

**VM paths that were read (VM `arcnave-train-v3`, zone `asia-south2-a`; read-only, nothing written there):**
- `~/arcnave-harness-public/bench_public/parsebench/`: `out_arcnave/arcnave_ingest/<category>/_evaluation_report.{json,md}`,
  `*.result.json`, `data_arcnave100/` (manifest and rules), `tokens.jsonl`, `arcnave_pb.py`, `pb_summary.py`, `out_pypdf/`
- `~/arcnave-harness-public/harness/ingest.py`, `config.yaml`, `harness/config.py` (at the baseline-v0.1.3 checkout)
- `~/arcnave-harness-public/.venv-pb/lib/python3.12/site-packages/parse_bench/` (parse-bench 1.0.4: layout adapter, qwen provider, pipeline list)
- `~/.cache/huggingface/hub/models--Inferact--Qwen3.8-27B-NVFP4/snapshots/6128240e…/` (`config.json`, safetensors headers)
- the vLLM start log line `Available KV cache memory` (start at 03:14 UTC)

## 4. Done: results

Step 1 changed nothing, so there is no "after" yet. The **before** below is the frozen baseline; the target columns are
official leaderboard numbers **[source]**
([leaderboard.csv](https://github.com/run-llama/ParseBench/blob/main/leaderboard.csv), full 2,078 pages, 2026-10-23),
not our runs.

| ParseBench dimension | before: Arcnave ingest, arcnave-100 **[verified]** | after | Nemotron-3.5-Parse **[source]** | PaddleOCR-VL-1.6 **[source]** | Qwen3.8-27B, no thinking / thinking **[source]** |
|---|---|---|---|---|---|
| Tables | 0.0 | not run | 84.67 | 67.77 | 84.52 / 66.82 |
| Charts | 0.0 | not run | 64.40 | 54.24 | 16.59 / 69.17 |
| Content faithfulness | 80.3 | not run | 87.96 | 82.71 | 86.57 / 88.28 |
| Semantic formatting | 4.1 | not run | 68.28 | 54.64 | 55.29 / 59.77 |
| Visual grounding | 8.8 (18/20 pages error) | not run | 70.67 | 77.8 | 58.53 / 64.56 |
| **Overall** | **18.6** | not run | **75.20** (triple pass) | 67.43 | 60.30 / 69.72 |

**First-hook attribution:** not applicable. Batch 3 is ingest, not a hook. Every failure traces to the ingest route (§8).

**Tests:** none run. No code was changed, so pytest, the 30-eval regression, TB and ARC were not run by Batch 3.

**Other verified facts from Step 1:**
- The served Qwen3.8-27B NVFP4 has vision: `Qwen3_5ForConditionalGeneration` with a `vision_config`,
  `language_model_only=False`, and `model.visual*` kept BF16. The 11 VLM-route pages in the run got image answers.
- Qwen's real weights on GPU are 24.57 GiB (vision 0.86). Its vLLM KV pool is 57.25 GiB (1,490,437 tokens); the
  CUDA graph pool is 0.25 GiB. The free 6.84 GiB on the GPU is an effect of `--gpu-memory-utilization 0.90`, not what Qwen needs.
- KV per token (16 of 64 layers are full attention): 64 KiB at f16 and 34 KiB at q8_0. The linear-attention state is
  0.15 GiB per sequence **[verified from config, computed]**.
- Real weight sizes (Hugging Face safetensors headers) **[verified]**:
  - Nemotron: 0.631B, stored FP32 = 2.35 GiB, i.e. 1.18 GiB at BF16.
  - PaddleOCR-VL-1.6: 0.959B BF16 = 1.79 GiB, plus PP-DocLayoutV2 at 0.20 GB.
  - MinerU2.5-Pro: 1.156B BF16 = 2.15 GiB.

## 5. Running now

**Update 2026-10-27 00:0x IST (Plan C): Batch 3 GPU work is ARMED in the VM job chain.**

- `~/chain/chain.sh` runs in tmux `chain` (armed by the Batch 1 session). Order: Batch 1 tail → Batch 2 → **`~/chain/run_batch3_gpu.sh`** → push.
- Batch 3 is not running yet; it waits for GPU idle. The dry run printed ARMED: 16/16 checks ok.
- Timing: if Batch 1 ends ~02:30 and Batch 2 uses its whole 4 h, Batch 3 starts by ~06:30 IST. Its worst case is 225 min **[my estimate]** against an internal 10:30 IST deadline (chain cap 10:40, owner global deadline 11:00 IST). Arms that do not fit are skipped, lowest priority first.
- Results go to `~/chain/results/batch3/`:
  - `summary.md`: the per-dimension table; its last line is the one-line summary;
  - `arms.jsonl`;
  - `servers/*.json`: measured side-server VRAM;
  - `DONE` or `FAILED`.
- Logs: `~/chain/logs/batch3.log`, plus `~/chain/results/batch3/logs/<arm>.log`.
- After every arm, a STATUS.md row is committed on `batch3` and pushed (normal push). The chain pushes again at the end and verifies with `ls-remote`.

Check it:

```bash
bash ~/chain/chain.sh --dry-run
```

```bash
bash ~/chain/run_batch3_gpu.sh --dry-run
```

```bash
tail ~/chain/logs/chain.log
```

The section below is the original Step 1 state.

**Batch 3 had nothing running at Step 1.** No GPU job, no tmux session, no poller.

At about 23:00 IST the VM GPU was at 100% utilisation, with 90,885 / 97,887 MiB used by the Qwen vLLM process
**[verified, nvidia-smi]**. That load belongs to Batch 1/2; see their handoffs for the job names, ETA and logs.

Check the GPU state without changing anything:

```bash
gcloud compute ssh arcnave-train-v3 --project arcnave-dev-6711 --zone asia-south2-a --tunnel-through-iap --command 'nvidia-smi; tmux ls'
```

## 6. Pending, in order, with gates

**Plan C status (2026-10-27).**

**P1 is done**, as commit `4bf4374` (`harness/parsers.py`, plus flag `ingest.parser_backend: off`). Results on VM CPU:
- unit tests: 26/26 three times (master 21/21);
- mock regression: 20.0% vs 20.0%, 0 per-task differences;
- byte-identical ingest with the flag off: 101 documents (99 arcnave-100 + 2 Tamil units), 431 file hashes, 0 differences, with both the text and VLM routes exercised.

**P3 and P5 are armed in the chain.** Arms, in priority order:
1. `b3_nemotron_double`, then `triple` (region union), then `single`: the harness `NemotronBackend` through the model repo's `DocumentParser`, scored with its reference ParseBench adapter.
2. `b3_qwen_layout`: parse-bench's own Qwen3.8 layout provider on :8000.
3. `b3_hybrid`: Nemotron double pass, with chart-flagged pages sent to Qwen thinking. This is **my design**.
4. `b3_paddle`: the PaddleOCR-VL-1.6 pipeline through the harness backend and parse-bench's Paddle conversion.

How it runs:
- Side servers use venv `~/venvs/parse` (vLLM 0.31.0 + Nemotron plugin) on :8100 / :8101.
- `gpu_memory_utilization` is min(0.06, (free − 768 MiB)/total), with a floor of 3.5 GiB. On 2026-10-27 00:00 the Qwen process had grown to 91.9 GiB and left 5.3 GiB free, giving util 0.046.
- Qwen's serve config is never changed. The pre-agreed 0.85 option is **not** used by the script.
- Clients use `~/venvs/parse-client` (the exact parse-bench 1.0.4 freeze, the nemotron client, and PaddlePaddle 3.2.2 CPU + PaddleOCR 3.7.0).
- Gate: best overall ≥ 55.
- The Tamil real-world arm is skipped until the user's documents arrive.

Code for the chain is in `bench/batch3/chain/` on this branch (a copy of `~/chain/run_batch3_gpu.sh` and `~/chain/batch3/*`).

Prerequisites before any GPU step: Batch 2 is finished and merged or parked, and the GPU is free (`nvidia-smi` shows no
other job). One GPU job at a time.

| # | step | GPU? | keep if | revert if |
|---|---|---|---|---|
| P1 | `ParserBackend` interface in `harness/ingest.py`, with config flag `ingest.parser_backend: off` as the default; backends `nemotron`, `paddleocr_vl`, `mineru`, `qwen_self`; fallback = today's route | no | with the flag OFF, ingest output is **byte-identical** to the baseline on arcnave-100 (hash of the page `.md` files), pytest passes, and the **30-eval regression is 100%** | any diff with the flag OFF, or any regression failure |
| P2 | ParseBench adapter in `bench_public/parsebench/` emits `layout_pages` (bboxes, classes, order) | no | unit check: the parse-bench layout adapter accepts it (no "not LayoutOutput" errors) | — |
| P3 | Nemotron-3.5-Parse in a **separate venv and vLLM process** (plugin `>=0.25,<0.33`; VM runs 0.31.0), `gpu_memory_utilization ≈ 0.06`; ParseBench arcnave-100, single / double / triple pass | yes | it starts and fits next to Qwen; per-dimension table recorded | it does not fit → P4 |
| P4 | Only if P3 does not fit: Qwen `--gpu-memory-utilization 0.90 → 0.85` (frees about 4.8 GiB) | yes | the 30-eval regression is 100% at 0.85, and ARC/TB are not below baseline beyond noise | any regression failure → back to 0.90, use the PaddleOCR-VL backup |
| P5 | PaddleOCR-VL-1.6 (backup) on ParseBench arcnave-100 (parse-bench built-in `paddleocr_vl_1_6_vllm`) | yes | per-dimension table recorded | — |
| P6 | Winner: 3 runs on arcnave-100 (mean) plus 1 full 2,078-page run | yes | the overall mean improves on 18.6; proposed gate ≥ 55 (**not yet approved**, §7) | — |
| P7 | Real-world test: Tamil key-fact Q&A documents (**the user provides them**), plus scanned, table and chart pages; flag ON vs OFF | yes | Tamil key-fact accuracy **not worse** than today's ingest; tables and charts improve | Tamil worse → that backend does not get the Tamil/scanned route |
| P8 | Local profile, on the laptop: PaddleOCR-VL-1.6 GGUF through llama.cpp Vulkan/CPU, and MinerU (optional) ONNX/llama.cpp. Quality only; laptop speed is not the device's speed. | laptop | quality close to the G4 numbers | — |
| P9 | Post-trained Q4 Qwen with its mmproj (`qwen_self`) on ParseBench and Tamil; checks whether post-training hurt vision | GPU or laptop | recorded | — |
| P10 | On the real device (once it is known): PaddleOCR-VL-1.6 **6-bit MLX**, peak memory, s/page, sequential load | device | fits 32 GB with Option B (sequential) | — |

Turning the flag ON for students is a separate decision after P6 and P7. The flag stays OFF until then.

## 7. Decisions

**Made by the user (2026-10-26 23:11 IST):**
1. **Nemotron-3.5-Parse is PRIMARY** for the G4/CUDA profile.
2. **PaddleOCR-VL-1.6 is the BACKUP**, as the **6-bit MLX** build for the local profile.
3. **MinerU2.5-Pro** is an **optional** local-profile backend.
4. **Chandra-ocr-2 is excluded** (weights are modified OpenRAIL-M with a USD 2M cap).
5. `ingest.py` becomes pluggable, behind a config flag that is **OFF by default**.
6. **Qwen at 0.85 is allowed**, on condition the 30-eval regression passes at 100%.
7. **Do not pre-parse the Samacheer books on G4 to ship them.**
8. **The user will provide the Tamil key-fact Q&A documents** for the real-world test.

**Still open:**
- the exact target device: chip, memory bandwidth, OS (assumptions D1–D5 in proposal §6.4);
- the adoption gates, e.g. ParseBench ≥ 55 mean of 3 (proposal §5.2, not yet approved);
- whether the Tamil key-fact Q&A replaces the hand-transcribed CER gold, or is added to it;
- a legal look at the OpenMDW-1.1 licence (OSI review was pending as of Aug 2026 **[source]**);
- go-ahead to start Step 2 (P1) once Batch 2 is done.

## 8. Known issues, risks, and what is NOT verified

**Issues found in the baseline ingest [verified from outputs]:**
- **Tables:** cell text is present but the structure is lost; 0/20 table pages contain any table markup
  (e.g. `222876fb_page22`).
- **Charts:** charts never reach the VLM, because their text layer has more than 200 characters; 0/20 contain a table.
  4/20 chart pages have glyph-fragmented pdftotext output (`Fi` / `gur` / `e3.Mont`…).
- **Visual grounding:** the adapter emits no `layout_pages`, so 18/20 layout pages error. Part of this is measurement:
  without `layout_pages` no parser can score.
- **Formatting:** no bold, heading or italic markup survives; 2/39 text pages have any markup, both from the VLM route.
- **Text pages:** multi-column reading order breaks, and handwriting is skipped wherever a text layer exists. The VLM
  renders at `page_dpi: 110`.
- **The "7 GB" figure** was misleading: it is an effect of vLLM preallocation (§4).

**Risks:**
- The Nemotron GPU fit is not measured.
- OpenMDW is not yet OSI-approved.
- Larger HTML-table pages raise the agent's token use per page (interacts with Batch 1's budget hook).
- The leaderboard's Qwen numbers are FP8, while we serve NVFP4 and will ship Q4.
- Text-only post-training may harm vision.
- PaddleOCR-VL on Apple is verified on M4 only, and the pipeline still needs PaddlePaddle on CPU.
- The **6-bit MLX** PaddleOCR-VL-1.6 exists only as a community port: `translate-studio/PaddleOCR-VL-1.6-6bit`, 0.896 GB,
  124 downloads. There is no mlx-community 6-bit; it has 4-bit (0.70 GB) and 5-bit (0.80 GB) builds **[verified, HF API]**.

**NOT verified:**
- every **[my estimate]** in the proposal: Nemotron needing 2.5–3.5 GiB on G4; 2–5 pages/s on G4; Qwen at 10–20 s/page;
  local decode at 7–16 tok/s; 1–5 min/page for local `qwen_self`; ParseBench 60–75 after the change; llama.cpp compute
  buffers; OS at 6 GiB;
- the community Nemotron MLX / ONNX / GGUF ports;
- MinerU's Tamil quality;
- Nemotron's Tamil numbers, which are vendor-reported, not textbook scans;
- that the KV log line from the 03:14 UTC start matches the current process (restarted at 14:55 with the same flags,
  **assumed** to be the same);
- the official ParseBench numbers, which were not re-run by us.

## 9. How to resume

**Plan C (VM chain).** Batch 3 is idempotent. Finished arms keep `~/chain/flags/b3_<arm>.done`, and parse-bench reuses finished results.

After a pre-emption, start the VM, then resume the chain:

```bash
tmux new -d -s chain "nohup bash ~/chain/chain.sh >> ~/chain/logs/chain.out 2>&1"
```

Re-run only Batch 3 after a failure:

```bash
bash ~/chain/chain.sh --retry-failed
```

Or run it directly:

```bash
timeout 14400 bash ~/chain/run_batch3_gpu.sh
```

To redo one arm, delete its flag first:

```bash
rm ~/chain/flags/b3_<arm>.*
```

Rebuild the environment if the venvs are lost (it reuses the uv cache):

```bash
bash ~/chain/batch3/setup_venvs.sh
```

### Original Step 1 instructions

Nothing of Batch 3 runs on the VM, so a pre-emption loses nothing.

```bash
git clone -b batch3 https://github.com/sabarisv15/arcnave-harness.git arcnave-harness-batch3
```

Then read `HANDOFF_BATCH3.md`, `STATUS.md` and `PHASE2_BATCH3_STEP1_PROPOSAL.md`.

Re-fetch the evidence read-only, if needed:

```bash
gcloud compute ssh arcnave-train-v3 --project arcnave-dev-6711 --zone asia-south2-a --tunnel-through-iap --command 'cd ~/arcnave-harness-public/bench_public/parsebench && tar czf - out_arcnave data_arcnave100 arcnave_pb.py pb_summary.py tokens.jsonl' > pb.tgz
```

```bash
curl -sL https://raw.githubusercontent.com/run-llama/ParseBench/main/leaderboard.csv -o leaderboard.csv
```

If the SPOT VM was pre-empted and the user wants it back, the user starts it; Batch 3 does not start or stop it:

```bash
gcloud compute instances start arcnave-train-v3 --project arcnave-dev-6711 --zone asia-south2-a
```

Steps P1 and later begin from `batch3` (or from `batch2` once that is merged; rebase rather than force push, see §10).

## 10. Dependencies on other sessions

Batch 1 (budget) is done, then Batch 2 (loop guard / verify_cap / stall), then Batch 3 (ingest).
- Batch 3 GPU steps (P3–P7, P9) wait until Batch 2's GPU runs are finished; one GPU job at a time.
- P1 (code) touches `harness/ingest.py` and `harness/config.py`. Batch 2 touches `harness/config.py`, `hooks.py`,
  `orchestrator.py` and `prompts.py`, so `config.py` is shared. Base P1 on the Batch 2 tip after Batch 2 is merged, or
  merge without force push.
- `STATUS.md` exists on several batch branches. Each batch owns only its own section, so a merge conflict there is
  resolved by keeping every section.
- The 30-eval regression and ARC/TB baselines are owned by the Batch 1/2 harness runs; Batch 3 reuses them as gates.
