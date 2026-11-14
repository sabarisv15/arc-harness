# Arcnave — current status (2026-11-14)

One page, rewritten (not appended) when things change. History: `apps\docs`.

## Where things run
| What | Where | State |
|---|---|---|
| Working folder | `D:\arcnave` (harness, bridge, tools, data, `apps\`) | git `master` → GitHub `harness-local` (a10f6a1 pushed 2026-11-14: GAIA run fixes) |
| Apps | `apps\desktop` (Windows), `apps\android` (phone), `apps\web` (UI both ship), `apps\docs` (history) | moved here 2026-11-10; Android build not run since the move |
| Sandbox | WSL2 `Ubuntu-24.04` in `D:\wsl\arcnave`; bash under `srt` 0.0.82 (seccomp, allow-only proxy) | working; ~1 s per command |
| Desktop app | `C:\Program Files\Arcnave` (2026-11-11 00:25 build, installed 00:27); `%APPDATA%\Arcnave\config.json` `local.root = D:\arcnave` | started 00:27: local mode, bridge "model up", harness up, tunnel 200 |
| Model VM | `arcnave-model-v6`, project `arcnave-model-1112` (account sabarisv06@gmail.com, new promotional credit), zone us-central1-b, SPOT g4-standard-48 + RTX PRO 6000, 16 h max run, ~₹164/h | made 2026-11-12 from snapshot `arcnave-model-v5-snap` (v5 in us-west4-a stocked out on start; v5 + its IP 34.186.8.100 still exist, stopped). Old `arcnave-train-v4` / `arcnave-train-5959`: billing closed |
| Benchmark VM | `arcnave-bench-1`, us-central1-b, e2-standard-8 (CPU, ~₹23/h running), 48 GB disk; harness from a10f6a1 with bwrap + SearXNG; GAIA scripts in `~` (copies in `D:\Testing arcnaves\gaia-run2-20261113`) | stopped 2026-11-14; run scripts power it off when done |
| Model | `Qwen3.8-27B` (official `Qwen/Qwen3.8-27B` bf16 @1d4bf0f2, docker `qwen38-27b`, `~/run27b.sh`, 262,144 window) + DFlash2 draft `z-lab/Qwen3.8-27B-DFlash2` (7 tokens, lossless). Decode at 1 user: English 72, Tamil 51–57, math 145 tok/s (MTP was 37/48/53). Startup script starts it on boot. Flash-Next container `qwen38-tp1` kept, stopped | serving 2026-11-12; app chat tested |
| App's answer model (since 2026-11-12 21:45) | **Qwen 4 Max Preview** (`qwen4-max-preview`) on Alibaba Model Studio **Token Plan, Singapore** (`https://token-plan.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1`), owner's Token Plan key in `~\.arcnave\qwencloud_api_key`; harness template `dashscope` with the qwen4 page's rules (effort low/medium/xhigh, earlier thinking kept, no sampling values). Preview ends 2026-11-25 24:00 UTC+8, then the model is retired. Checked through the harness: Tanglish answer 24 s, file tool loop 17 s. Needs config.json `local.modelUrl` = that URL (owner edits). The Token Plan key does not work on the DeepSeek pay-as-you-go endpoint; DeepSeek switch-back is in config comments | working (harness); app after config.json |
| First-message time | App reaches the model over the HTTPS link (config.json `local.modelUrl` + `modelKeyFile`; app rebuilt and reinstalled 15:35). First token: 3.6 s (IAP tunnel) → 1.6 s. The rest is writing the answer (~36 tok/s on a Tamil greeting) | measured 2026-11-12. Harness tests 811 OK, 29 skipped (2026-11-14, run from Git Bash; from PowerShell 14 bash tests fail because `sh` is not on PATH) |
| Reach the model | IAP tunnel `127.0.0.1:18000` → VM `:8000` (the app opens it) | — |
| Phone app | source in `apps\android`; VM switch Cloud Run function (link + key in `~\.arcnave\vm_switch.txt`) | deployed; start/stop not tested |
| Billed while idle | new VM's 300 GB disk + static IP (on the new credit) | old project's disk + bucket `gs://arcnave-train-5959-data` will be removed by Google (billing closed) |
| Cost watch | Running ~₹203/h (us-west4 SPOT: 48 cores + 180 GB + RTX PRO 6000), stopped ~₹4.6/h (disk + IP). Budget ₹26,000 (~$300) gross before credits, emails at 10/25/50/75/90/100% + forecast 100%. Task "Arcnave VM cost watch" every 30 min: notification once the VM runs ≥ 4 h (`~\.arcnave\vm-cost-watch.ps1`, log next to it) | set up 2026-11-12 |
| Public model link | `https://34-45-250-171.sslip.io/v1` (v6 static IP `arcnave-model-ip`, us-central1; Caddy + key `~\.arcnave\model_api_key`). The app's VM switch still opens the IAP tunnel for its status pill. v5's IP 34.186.8.100 (us-west4) still reserved | Phone app / vm-switch still point at the old VM |

## GAIA benchmark (2026-11-12 to 11-14) — details `apps\docs\28-gaia-runs.md`
- qwen3.8-flash (Token Plan SG) on the harness, 16 at once: validation **126/165 → 134/165 (81.2%)** after fixes;
  **test 301 on the public leaderboard: 73.75%** (L1 86.0, L2 73.6, L3 51.0), rank 648 of 4,188, as "Arc harness" /
  arcnave (HF sabarisv15). Test is the honest number (validation answers are public since 2023).
- Run-2 validation failures: 15 model, 5 answer form, 1 harness bug (fixed), 4 blocked sites, 6 bad answer keys.
- Fixed and pushed (a10f6a1, each with a named source): web_search says when engines are down; SearXNG with more
  engines (`D:\wsl\searxng_settings.yml`, distro updated); bwrap runs bash; pip in bwrap; pypdf/pdfplumber in install.sh;
  images over 2 MB re-encoded and a refused image dropped + re-sent (Claude Code CC1-21-25/26; 872bfbb1 3/3 correct);
  web_fetch waits a short 429 Retry-After once. The installed app loads these on its next start.
- Not done: answer-form check (few-shot + self-check gate) and Anthropic's advisor pattern (second cloud model) wait
  for the owner.

## Skills (2026-11-12, owner: "copyright illaina Anthropic skills apadiye word by word")
- `harness\skills` now holds 10 Anthropic skills **byte-identical** to anthropics/skills commit 2c5958e (each has an
  Apache 2.0 LICENSE.txt; all 19 there are Apache now, including docx/pdf/pptx/xlsx, which our old cache called
  "Proprietary"): docx, pdf, pptx, xlsx, frontend-design, skill-creator, theme-factory, discernment-nudge,
  canvas-design, algorithmic-art. Full verbatim copy: `docs\reference\anthropic-raw\skills-repo-2c5958e`.
- Not copied: doc-coauthoring (no licence file, no repo licence); academy-guide, brand-guidelines, claude-api,
  internal-comms, mcp-builder, slack-gif-creator (Anthropic/Claude/Slack products); web-artifacts-builder and
  webapp-testing (need claude.ai artifacts / Playwright in the sandbox).
- Retired: pdf-tools, pdf-report, docx-writer, pptx-deck, xlsx-analysis and their tests →
  `D:\Testing arcnaves\retired-skills-2026-11-12`. Kept (ArcNave only): chart, neet-solver, research, tamil-terms.
- Loader: the whole skill folder is copied to the sandbox; upload globs in `<skill>\.arcnave-paths`; srt lifts the
  Unix-socket filter for Anthropic's `scripts/office/soffice.py`, `recalc.py`, `thumbnail.py`, `accept_changes.py`.
- npm `docx`, `pptxgenjs`, `react-icons`, `sharp` (+ react, react-dom) installed globally in the distro (owner OK
  2026-11-12); NODE_PATH already set. Through srt: node builds .docx/.pptx, Anthropic's soffice.py docx→PDF, recalc.py,
  thumbnail.py all work. `load_skill` adds a line mapping Claude tool names (view/Read, subagents, present_files) to ours.
  Lost with pdf-tools: its scanned-page and `[Attached pages]` guidance (E-waste register fix).
- System prompt (owner: "same meaning, different words"): new `<behavior>` block in `harness/prompts.py` = every section
  of Claude's claude.ai Opus 5.5 prompt in our own words and order (product info → knowledge cutoff), examples replaced
  by our own; only untrue facts changed (identity Arcnave, "Bad answer" button, Web switch, app notes). Student/State
  Board facts stay in `<student_safety>` (trimmed to what Claude's wellbeing section lacks). Prompt ~9K tokens.
- Tools, matched to Claude Code's tools reference: grep gained `type`, `multiline`, path globs with `**` and braces;
  glob braces + null-byte error; read shows .ipynb as cells with outputs; cat/head/tail/sed -n/grep of one file in bash
  counts as a read for edit (cat whole file: also for write); write no longer says "write Markdown and convert".
  Already matching: bash timeouts/background/sleep/exit-1, read/edit/write rules, web_fetch/web_search, subagents.
  Known difference kept: bash starts every command in the folder (= Claude Code's MAINTAIN_PROJECT_WORKING_DIR mode).
- Tests 779 OK, 29 skipped (Git Bash). Live with DeepSeek (script, test folder `D:\Testing arcnaves\live-20261112`):
  Tanglish "photosynthesis Word doc" → load_skill docx + tamil-terms, docx-js in srt, render check, valid file; identity
  and cutoff question answered as Claude's prompt says. The installed app still runs the old code until restarted.

- 2026-11-12 18:30 bug: the app opened from the Start menu called the VM tunnel with model deepseek-v4.1-flash (HTTP
  404). Cause: Claude desktop is MSIX, so the 15:58 `%APPDATA%\Arcnave\config.json` edit went to Claude's private copy;
  the real file did not exist. Owner copied it into place (checked: real file has local.modelUrl); the app opened
  from the Start menu then answered on Qwen Cloud.
- Web-on note (`harness/api.py` WEB_ON_NOTE_WSL): with the WSL sandbox it now names the hosts bash can reach
  (sandbox.wsl_web_domains) and points to web_fetch / check_page for others; before it said "the sandbox has
  internet" and the model retried three CDNs (chat t_0e8c3139f4). Loads on the next app start.
- HTML files as pages (Claude artifacts: Preview / Code): the file panel shows an agent-made .html in a sandboxed
  srcdoc frame with a CSP (`apps/web/js/sandbox.js` pageSrcdoc; srcdoc because the desktop app lets sandboxed frames
  load nothing else). With Web on, scripts/styles/fonts may come from Claude's artifact CDN list (cdnjs, jsdelivr npm,
  unpkg, Tailwind CDN, jQuery CDN, Google Fonts); fetch/XHR stay blocked. "Open in a new tab" uses the bridge's
  `/api/threads/{id}/view/` route (CSP `sandbox` header). Checked in a browser on a test bridge: three.js cube, p5 art,
  Tailwind page render with Web on; Web off blocks them; page cannot read cookies, storage or /api. Not yet checked in
  the installed app (needs restart).

## Last changes (2026-11-10/11)
- UI round (owner: "old school, breaks and overlaps, chat not smooth, can't scroll while it answers"), Claude app as
  the reference (`apps\docs\research\claude-ui-2026-11.md`):
  - Scroll while answering: follow rule of StackBlitz's use-stick-to-bottom (any scroll up lets go, only the bottom
    sticks again). Live test on a streaming 16K-char answer: a 60 px wheel scroll stayed put while 2,229 px streamed in;
    the jump button brought it back. The steps box no longer has its own inner scroll.
  - Streaming: only the changed Markdown block re-renders (Vercel AI SDK memoized-blocks pattern).
  - Chat load: the bridge joins a finished run's token deltas (`coalesce_deltas`): one chat 1,647 KB / 16,025 events
    → 160 KB / 154 events. Test `harness/tests/test_fix_ui_20261110.py`.
  - `harness.css`: 2,204 → 1,560 lines by removing declarations a later rule overrode (computed styles checked
    identical before/after on 30 screen × width × theme cases), then one 2026-11-10 section: chat column centred at full
    width (summary card only in the right gutter at ≥1440 px), short questions no longer wrap, file cards as a grid with
    whole-picture thumbnails (2 per row on phones), picture/simulation cards, lighter sidebar rows.
  - Bugs fixed: side panel kept another chat's file after switching chats; download icon pushed out of file cards.
  - Tests 782 OK, 50 skipped. Checked in headless Chromium on a test copy of the chats; not yet seen in the installed app.
- 2026-11-10: WSL2 sandbox, `web_search` on SearXNG, Q8 fixes, hardening; apps moved into `D:\arcnave\apps`; model
  comparison on the kvbfedral statement (Haiku correct, Qwen invents a row; files in
  `D:\Testing arcnaves\_moved-20261110\D-drive\arcnave-compare\t20_*`).
- App start once took the old "start Arcnave on the VM" mode (23:20, cause not found); a restart fixed it.

## Open items
1. Owner to check the new UI in the installed app (scroll while answering, file cards, pictures).
2. Qwen's scanned-statement accuracy: it computes balances instead of copying them and forces totals. Proposed (not
   done): require the printed balance per row + per-row check (was planned for pdf-tools, now retired); separate
   checker pass (ENG1-01-20).
3. Public benchmarks: Terminal-Bench 2.1 70% (Codex 73.4%), WorkBuddy, JobBench done 2026-11-03; GAIA test 73.75%
   (2026-11-14). Owner to choose the next harness step: answer-form check or advisor A/B (both need a 165 rerun).
4. Study pictures: drawing quality, Tamil spelling in answers, more Lab simulations.
5. `backend-platform` push (folders removed) — owner to choose reset / revert / leave.
6. `arcnave-bench-1` stopped 2026-11-14 (disk billed while stopped). VMs stopped 2026-11-12 22:40 (owner): arcnave-model-v6 (was serving Qwen3.8-Flash-Next, qwen38-tp1) and v5. The app
   does not need them (Qwen 4 Max API). Start v6 again for: the switch-back after 2026-11-25, 27B post-training, or
   benchmark/eval reruns on a fixed open model (model load + autotune ~15 min).
