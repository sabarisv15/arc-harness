# Arcnave — current status (2026-11-10)

One page, rewritten (not appended) when things change. History: `apps\docs`.

## Where things run
| What | Where | State |
|---|---|---|
| Working folder | `D:\arcnave` (harness, bridge, tools, data, `apps\`) | renamed from `D:\arcnave-local` 2026-11-10; app pointed here |
| Apps | `apps\desktop` (Windows), `apps\android` (phone), `apps\web` (UI both ship), `apps\docs` (history) | moved here from the old app repo 2026-11-10 22:53; Windows app test build from here OK; Android build not run |
| Sandbox | WSL2 `Ubuntu-24.04` in `D:\wsl\arcnave`; bash under `srt` 0.0.82 (seccomp, allow-only proxy) | working; ~1 s per command |
| Desktop app | `C:\Program Files\Arcnave` (2026-11-10 13:43 build); `%APPDATA%\Arcnave\config.json` `local.root = D:\arcnave` | restarted 2026-11-10 ~22:35 from `D:\arcnave`: bridge "model up", harness up. Side check from this folder: bash ran in WSL2, web_search + web_fetch answered, 0 cards |
| Model VM | `arcnave-train-v4`, project `arcnave-train-5959`, zone us-central1-c, SPOT g4-standard-48 + RTX PRO 6000, ~$1.68/h | RUNNING since 2026-11-10 ~13:30 IST. Stop it when not testing |
| Model | `Qwen3.8-Flash-Next` (NVFP4, docker `qwen38-tp1`), 974,592-token window (YaRN) | serving |
| Reach the model | IAP tunnel `127.0.0.1:18000` → VM `:8000` (the app opens it) | — |
| Phone app | source in `apps\android`; VM switch Cloud Run function (link + key in `~\.arcnave\vm_switch.txt`) | deployed; start/stop not tested |
| Billed while idle | VM disk + static IP (~$57/month stopped), bucket `gs://arcnave-train-5959-data` | — |

## Last changes (2026-11-10)
- WSL2 sandbox for bash (Anthropic's `srt`): folder read-write, other drives hidden, network only through the
  allow-only proxy (Web off = none; Web on = pypi/npm/github/nodejs + hosts web_fetch may read). LibreOffice commands
  get `allowAllUnixSockets`. Claude's sandbox libraries + Anthropic skill dependencies installed in `/opt/arcnave`.
- `web_search` tool on self-hosted SearXNG (WSL, 127.0.0.1:8888, started on first search); Claude Code WebSearch
  design; web_fetch may open hosts a search returned.
- Q8 fixes: solve cap after `neet-solver`, "figures not checked" line, "always" keys for heredocs.
- Hardening (59 defects across harness and bridge). Tests: 780 OK, 48 skipped.
- Model comparison on the kvbfedral bank-statement PDF ("consolidate the entries"): Haiku 5.5 correct with a per-row
  balance check; Sonnet 5.5 amounts correct, totals check only; Qwen misread rows and invented a row to force the
  totals; Sarvam (sarvam-105b on Sarvam Vision text) looped and gave no answer. Files in
  `D:\Testing arcnaves\_moved-20261110\D-drive\arcnave-compare\t20_*`.
- Cleanup: everything except this folder and the sandbox moved to `D:\Testing arcnaves` (`_moved-20261110\`);
  Downloads sorted (`Downloads\garbage`); Docker emptied (containers, images, volumes, build cache; disk file
  100 GB → 3.9 GB); old Claude data of other projects deleted; memory trimmed to 22 current notes. GitHub pushed
  (`backend-platform` 48d44d4, `harness-local`). `D:\seva1stchallenge` is an empty folder left only because the
  Claude Code session held it; delete it after closing that session.

## Open items
1. Qwen's scanned-statement accuracy: it computes balances instead of copying them and forces totals. Proposed (not
   done): pdf-tools route requires the printed balance per row + per-row check; separate checker pass (ENG1-01-20).
2. Public benchmarks: Terminal-Bench 2.1 70% (Codex 73.4%), WorkBuddy, JobBench done 2026-11-03; GAIA not set up
   (needs dataset access; web_search now exists).
3. Study pictures: drawing quality, Tamil spelling in answers, more Lab simulations.
4. Stop the VM when not testing.
