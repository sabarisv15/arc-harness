# ARCNAVE — current status (updated 2026-11-10)

> **Moved 2026-11-10:** the current status page is now `D:\arcnave\STATUS.md` (the working folder). This copy is history; this repo lives in `D:\Testing arcnaves\seva1stchallenge`.


One page for "what is running, where, and what changed last". History stays in the numbered docs; this page is
rewritten, not appended. Code lives in private GitHub repo `sabarisv15/seva1stchallenge`: branch `backend-platform` (this repo) and `harness-local` (`D:\arcnave-local`), pushed 2026-11-05.

## Where things run
| What | Where | State now |
|---|---|---|
| Model VM | `arcnave-train-v4`, GCP project `arcnave-train-5959`, zone **us-central1-c** (Iowa, US), account preethisabari42@gmail.com, SPOT g4-standard-48 + RTX PRO 6000 96 GB, ~$1.68/h | **RUNNING** since 2026-11-10 ~13:30 IST (owner: "vm on pani app kuda connect panu"; started with `gcloud compute instances start`; model ready ~7 min after boot). Before that TERMINATED 2026-11-07 14:32 (phone app's VM switch). Boot starts the model by itself (startup-script); tester UI services are systemd. |
| Phone app (2026-11-07) | `android/` (WebView of the same `web/` UI as the Windows app, bundled in the APK, plus the native VM switch; see `android/README.md`). Debug APK installed on the owner's phone (V2503, Android 17) and emulator `arc35`. VM switch = Cloud Run function `android/vm-switch` | switch **deployed** 13:27 (`https://arcnave-vm-switch-x2ubq4p7da-uc.a.run.app`, link + key in `~\.arcnave\vm_switch.txt`; wrong key 401, status OK). Owner bridge `arc-bridge0` (:8910, owner / arcnave-test) at `https://owner.136-65-120-219.sslip.io` = app default (13:44, login checked). Key to phone: `.\android\set-switch-key.ps1`. App start/stop and live chat not yet tested. |
| Model | `Qwen3.8-Flash-Next` (checkpoint `local-inference-lab/Qwen3.8-Flash-Next-NVFP4-MXFP8-CSF-QAD`), docker `qwen38-tp1`, image `ghcr.io/local-inference-lab/vllm:release-10152026`, PROFILE `qwen38-flash-next`, port 8000 | serving again since 2026-11-05 ~16:10 (owner: "qwen model load panu"). Unsloth, Ripple and GLM test files and tools deleted from the VM |
| Context | **974,592 tokens with YaRN** (env `MAX_MODEL_LEN=974592`; the image derives YaRN factor 4 over the native 262,144) | needle checks 417K and 917K tokens: correct |
| Reach the model | IAP tunnel `127.0.0.1:18000` → VM `:8000` (the desktop app opens it; by hand: `gcloud compute start-iap-tunnel arcnave-train-v4 8000 --local-host-port=127.0.0.1:18000 --zone us-central1-c --project arcnave-train-5959`); public `https://136-65-120-219.sslip.io/v1` with the API key | — |
| Harness | `D:\arcnave-local\harness` (the one copy), run natively by the desktop app (harness :47900, bridge :47866); bash in the WSL2 sandbox since 2026-11-10 (section below) | restarted 2026-11-10 ~19:45 with the WSL2 sandbox (uncommitted). Before: restarted 2026-11-07 11:57 by the new installed app with the end-to-end audit fixes (arcnave-local `ea44cb7`); `/health` ok, sandbox native ok, bridge on a per-launch password (the old `arcnave-test` login gets 401), daily memory consolidation queued
| Tester browser UI (2026-11-05) | VM `~/arcnave-ui`: systemd `arc-harness` (:8900, `config.vm.yaml` = desktop config with bwrap sandbox) + `arc-bridge1..3` (:8911-13, one login each). Caddy hosts `t1|t2|t3.136-65-120-219.sslip.io/harness/`. Logins in `~/.arcnave/tester_logins.txt` on the laptop. `/v1` still needs the API key. Tested: login, CSV upload, answer (12 laptops) | live; lost if the spot VM is deleted |
| Desktop app | repo `desktop/` (Electron 44). **Installed copy** in `C:\Program Files\Arcnave` is the **2026-11-10 13:43 build** (VM switch ping fix, see below; switch "VM on", connected). Before it: the 2026-11-07 13:01 build (Claude 2026-11 UI pass on top of `6909da4`, uncommitted working tree, also carries the uncommitted `web/js/widgetkit.js` change); installer `desktop\dist\Arcnave-Setup-0.1.0.exe` (unsigned), installed silently ~13:03 after closing the app; restarted, window checked (home + a chat: new layout, header fits beside the window controls and VM switch) | installed, running; VM switch shows "VM off" after the restart (tunnel closed with the app; VM not touched)
| Other VMs | none. `arcnave-train-v3` (asia-south2-a, Delhi) and its 400 GB disk were **deleted 2026-11-04** on the owner's OK (its `~/tb_runs`, `~/arcnave-harness-public` went with it). arcnave15@gmail.com has no VMs or disks. | — |
| Still billed while idle | v4: 300 GB hyperdisk + static IP `arcnave-model-ip` (~$57/month when the VM is stopped); bucket `gs://arcnave-train-5959-data` 73 GB; arcnave15 buckets ~5 GB | estimates from list prices |

## Desktop sandbox (WSL2) and Q8 fixes, 2026-11-10 evening (uncommitted in `D:\arcnave-local`)
- **Q8 chat (t_b81d2fd2d6, 87 steps, 61 cards)**: solve cap after `neet-solver` loads (3 bash runs, `max_solve_runs`),
  "figures not checked" instead of "0 figures" for text-layer pages + neet-solver "view the figure page first",
  "Always allow" keys for heredocs and quoted `<`/`>`. Live rerun: 5 steps, 1 card, 42 s.
- **web_search added** (owner, reversing the 2026-10-28 "no web_search"; for GAIA and research): `harness/tools/search.py`
  on a self-hosted SearXNG in the WSL distro (`/usr/local/searxng`, commit 57ff753, settings `/etc/searxng/settings.yml`
  from `D:\wsl\searxng_settings.yml`: 127.0.0.1:8888, JSON on, limiter/autocomplete off). Claude Code WebSearch design:
  titles + URLs only (CC1-15-111), allowed or blocked domains (TOOLS-20-06), 200 per chat (CC2-24-120), Web on only;
  web_fetch opens hosts a search returned without a card (TOOLS-19-05). The harness starts SearXNG on the first search;
  a harness tree-kill ends it. Engines answering: Google CSE, Brave (DuckDuckGo CAPTCHA, auto-suspended). Live (Qwen,
  test harness): KVB Kovaipudur IFSC/MICR/address right in 22 s, 2 searches + 2 fetches, 0 cards. Tests 780 OK.
  App harness on :47900 not restarted yet, so the app does not have it until a restart.
- **Sandbox** (owner chose WSL2 + bwrap over Perplexity's cloud Sandbox/SPACE): `sandbox.native_isolation: wsl`. Bash
  runs in bubblewrap in WSL2 distro `Ubuntu-24.04` (`D:\wsl\arcnave`, user `arcnave`, Windows interop off); only the
  chat folder, scratch folder and skill copies are mounted at their `/d/...` paths; no network unless Web is on (then
  the harness API and model tunnel stay unreachable). Sandboxed bash needs no card (CC2-15-46, CC2-17-57); the delete
  and send asks stay; Windows programs/paths run outside and ask. Installed: Claude's sandbox list (TOOLS-18-29) plus
  what Anthropic's office/pdf skills call (LibreOffice, pandoc, qpdf, tesseract eng+tam, node docx/pptxgenjs/pdf-lib,
  markitdown), venv `/opt/arcnave/venv`. pdf-tools skill updated (qpdf, OCR routes). All 19 skill steps pass in the
  sandbox; live: Tamil Word file + LibreOffice render, 0 cards. Tests 771 OK.
- Gaps closed (same evening): the launcher is now Anthropic's own sandbox runtime `srt` 0.0.82 (Node 22.23.4 from
  nodejs.org in `/opt/node22`; CC2-22-21, ENG2-08-12): seccomp Unix-socket filter, no new user namespaces, network only
  through srt's allow-only proxy. Web off = no hosts; Web on = `sandbox.wsl_web_domains` (pypi, npm, github, nodejs)
  plus every host web_fetch may read in that chat (owner chose Claude's strictAllowlist, CC2-17-89/97; srt refuses
  "*"). LibreOffice commands (soffice, render.py, recalc.py, html2pdf.py) get srt's `allowAllUnixSockets` (CC2-17-92;
  an LD_PRELOAD socket shim after Anthropic's method was tried and removed: LO 24.2 connects to its own pipe);
  `/var/tmp` writable for LO's pipe. A killed command gets SIGTERM inside WSL first so srt removes its protected-file
  placeholders. Live: Tamil pptx 7 commands + LO render, 0 cards. Tests 772 OK. ~1 s per command (was 0.2 s).

## Harness hardening 2026-11-10 (owner: "harness ah 10/10 panu", judged as a general-purpose harness, from the code only)
Four read-only reviews of every module in `D:\arcnave-local\harness` plus the bridge found 59 defects; the model-facing
text (system prompt, 16 tool descriptions, notes) was read as the model receives it. Fixed in `D:\arcnave-local`
(40 files, **not committed, VM copy not updated**; the installed app was closed and started again at 15:46, so its
harness and bridge run this code: `/health` ok, bridge "model up", a "hi" chat answered, no new traceback in the logs):
- Native approvals: 30+ ways to run or read without a prompt closed (a second command on a new line, `$HOME` / brace
  expansion, bare `cd`, `|&`, `#`, abbreviated GNU flags such as `--compress-prog`, paths inside options); "always"
  keys no longer cover redirects, substitutions, shells or `git -C x <sub>`.
- Loop: Stop closes the model stream; receipt and result are per message; dispute detector no longer caps work
  requests at 2 commands; rewind takes attached pages; broken tool-call JSON is answered without an approval card;
  Stop during page rendering ends cleanly; job-kill crash on Stop fixed.
- Context: one summariser (keeps every user message); `minimal()` keeps the requests; no tool result without its call;
  legacy masking in batches (cache).
- Model I/O: token estimate measured against the VM tokenizer (Tamil was 1.5x, Hindi 4x, Chinese 3x too low; now
  0.8-1.2 for 14 kinds of text); tool calls without `index`; a stream that just ends is a cut stream; `/models` errors.
- Config: wrong types, empty sections and a missing config file are errors with the key named; unknown keys warned.
- Tools: workspace escape through the close-name correction, `/spill` shared between chats, CRLF edits, empty `old`,
  grep off the event loop with a time limit, POSIX timeout kills the group (not run on Windows), string argument checks.
- Service: path traversal by user name `..`, subagents share the chat's token budget, owner checks on every session
  route, one run per session, upload copies removed + 200 MB cap, search index keyed by content, per-document
  transcribe folders (`/work/rows/<pdf name>/`), recurring jobs cancellable, event ids + Last-Event-ID, memory fixes,
  bridge steer cannot start a second run.
- Prompt: contradictions and developer notes removed from the text the model reads.
Tests: harness `unittest discover` **743 OK, 48 skipped** (was 637; skips are missing poppler / office packages and
POSIX-only cases); repo pytest 185. Live check on a side instance (:47910, real model, desktop config): 20/20 (write +
run + answer, follow-up from cache, approval shown, plain `ls` unasked, Stop in 0.6 s with the process gone, other user
403). Open: UI does not attach to a follow-up run the bridge starts after a mid-run message (shows on reload); grep can
still be slow on a polynomial regex; receipt may list a file a command only named; no OS sandbox on Windows.

## Fix 2026-11-10: desktop VM switch said "Reconnect" and closed a working tunnel
Reproduced: VM and model came up, the app's IAP tunnel opened and chats answered, but the switch stayed "Turning on…",
then "Reconnect", and closed the tunnel. `desktop/vm.cjs` `ping()` had a 2 s timeout; each check is a new connection,
and 10/10 new connections through the IAP tunnel took 2.2-2.5 s, so `waitFor` never passed ("the tunnel opened but the
model did not answer"; the same ping drives `status()` and the 20 s watchdog). The harness was fine because it pools
keep-alive connections (docs/25). Fix: `PING_TIMEOUT_MS = 10000`. Node check: first ping 2.3 s true, kept ones ~0.3 s,
dead port false in 13 ms. Rebuilt (`npm run dist` 13:43) and reinstalled silently; with no other tunnel, the switch went
VM off -> VM on by itself, stayed on through the watchdog, and a Tanglish doubt (Newton's first law) was answered with
its picture. Not committed (the build also carries the uncommitted Claude 2026-11 UI pass below).

## Claude 2026-11 UI pass 2026-11-07 (owner: "current Claude UI/UX match pananum ... top to bottom, transitions")
The first try (warm paper colours) copied the OLD Claude look; owner rejected it. Second pass is measured from live
claude.ai in the owner's Chrome (read only, no message sent): every value and the motion system are in
`docs/research/claude-ui-2026-11.md`. Changes: the warm "Claude pass" block in `web/harness/harness.css` is replaced by
the "Claude 2026-11 pass" (neutral white / #f9f9f9 sidebar / #202020 dark; 288 px sidebar, 32 px rows, 12 px section
labels; 45 px header with hairline, no blank strip above it; serif greeting 31 px; composer radius 14, ring + soft
drop; grey right bubble (radius 12) with time + actions under it on hover; serif answers, body-size bold headings;
grey round citation pills; thinking/steps as one grey line, opened as a 12 px hairline box of rows; menus radius 14 with
popover shadow; Claude's durations 60/120/200/300/450 ms and easings, no hover/press scaling, reveal/blur keyframes,
shimmer band on the working status). `composer.js`: the folder/project chip and the mode chip moved to a row UNDER the
box; in a chat the box is one line and the +, folder and a note ("Arcnave can make mistakes. Check the cited page.")
sit under it, like Claude. Greeting by time of day (`main.js:heroText`), serif answers by default (`dialogs.js`).
Arcnave logo, fonts and green kept (no Anthropic marks, fonts or clay). Checked on `harness_mock.py` in Chrome: home
(light + dark), chat, + menu, live run, 375 px (no overflow; send button pinned right). NOT checked: the Electron window
(drag area and room for the window controls/VM switch in the 48 px header were written but not run). Not committed;
rebuilt (`npm run dist`) and reinstalled 13:03; window dragging from the header not tried.

## Fix 2026-11-07 ~12:10: "The model stopped answering" on every 2nd message
Regression from audit F22 (harness binds a session to its X-User): the bridge sent X-User on the POST but not on
`GET /events/{session}` (nor cancel / send_now), so every later message in a chat got 403, the bridge waited 15 s and
showed the error; "Try again" opened a new unbound session (`-g1`) and worked once. Fix in `D:\arcnave-local\bridge\harness_bridge.py`:
X-User on all three calls; a refused stream now shows its HTTP cause at once. Tested on a side pair (:47910/:47876):
3 messages in one chat, all answered, 0 x 403. App restarted to load it. Not committed yet; VM tester bridge not touched.
Same chat, "bernoulis principle": text at 5.9 s, but the picture job ran 80 s (3 rounds) and was not shown. Round 0 used
a kit function that does not exist (`Arcnave.attrs`, a real model fault); rounds 0-1 were also rejected for "#d", a false
positive of the probe's id regex on ids built at run time (`'#d' + i`). Fix in `harness/tools/picture_probe.py`: a quoted
id followed by `+` is not an element; a truly missing id (`#dot`) is still reported. Test `ProbeIds` (real browser):
fails on the old probe, passes now; harness suite 637 OK. Probe runs per call, so it is live without a restart.
Next Bernoulli picture (12:20) passed the check but "Play again" showed an empty picture: the film draws each frame as
reset() + earlier scenes, and the model's reset() did not bring back `#pipeSys`, which scene 5 faded out. Fix in both kit
copies (`web/js/widgetkit.js`, harness `tools/widget_kit_head.html`): `Arcnave.film` records the drawing's starting SVG
attributes and restores them whenever time goes backwards (Web Animations API: an effect that no longer applies leaves
the element's own value). Same picture in headless Chromium: 2nd play = 1st play. Harness 637 OK, pytest 185 passed.
App rebuilt (`npm run dist`) and reinstalled ~12:30; **that build also carries the parallel session's uncommitted
"Claude-style UI pass"** (harness.css, composer.js, dialogs.js, main.js). Not fixed (model drawing quality, no checker
for it): in that picture the narrow-pipe column starts fuller than the wide one, flow arrows cover the WIDE label and never
enter the narrow part, and the pipe labels stay on top of the wing scene.

## Changes made 2026-11-07 (end-to-end audit)
Report: `docs/audit-2026-11-07/harness-e2e-audit.md` (39 findings, grade 6/10); fixes: `docs/audit-2026-11-07/10-fixes-applied.md`.
- Owner: "38 um paniru" -> 34 fixed in `D:\arcnave-local` (harness + bridge) and here (desktop, web): native read-only
  allowlist now has a path boundary and exec-flag denylist (sort --compress-program, rg --pre, reads outside the
  folder are asked); `full_trace` off and the request log image-free + rotated (it had reached 4.39 GB); attached PDF
  cap 20 pages / 60K tokens and attached pages pruned after 12 messages; Stop kills a running foreground command;
  idle sessions evicted, approvals end with their run and are bound to their session; approval cards get the full
  command / a diff; effort modes reach the model; memory consolidation scheduled daily; PII checksums (Luhn /
  Verhoeff / phone context); Tamil and Tanglish injection rules; every `read` scanned; web_fetch asks before a host
  the user never named (owner's choice) and the 2026-11-05 web_fetch fix (contact UA, OS trust store) is restored
  after commit 0c13d85 had reverted it; legacy compaction keeps the summary and tool pairs; stall detector skips
  tables; dedicated thread pool for model calls; systemd units run as `arcnave`, offline installer uses the bundle's
  debs/wheels; PyMuPDF removed; skill script bugs; desktop bridge gets a per-launch password (auto sign-in);
  widget CSP `webrtc 'block'`; test suite: poppler skips, 2 pytest-only modules converted, overflow mock fixed,
  `run_all.sh` runs every module, 30 new tests; the desktop's 600K token budget is a hard stop again (F10, was
  notes only under `soft_budget`). Tanglish answers stay Tanglish (owner). Harness `unittest discover` 635 OK, 46
  skipped. Committed (arcnave-local `d40f641` + `ea44cb7`, repo `7d5f059` + `285d484`); harness and bridge restarted
  11:49, then the app rebuilt (`npm run dist`) and reinstalled 11:56, so the desktop/web parts are live too.
- Not done, with reason: F33 eval process (applies at the next eval run), F34 folder lines out of the prompt (tried
  2026-11-06, the VM's vLLM gives a new chat 0 cached tokens anyway), F37 Web-off on Windows (Claude Code needs WSL
  for a sandbox; approvals + regex are its fallback), F38 by design, F20/F29 VM packages (installer names them).
  Open: thinking cap A/B (#12 from 2026-11-06).

## Changes made 2026-11-07 (UI/UX audit)
Report: `docs/audit-2026-11-07/ui-ux-audit.md` (74 findings; grades worker console 6, student chat 5, teacher 0 =
does not exist, LibreChat-via-harness 2). Decision: testing with one user and all permissions; roles later. Owner:
"claude proven ah irukrathu fix pannu" -> the fixes with a Claude-documentation source landed (sources in the report's
fix plan): approval card shows the whole command and details, "Always allow" names its command prefixes; an approval
that waits sets the window title, a sidebar "Needs your OK" pill (bridge thread row `needs_input`, polled every 10 s
while a run is in another chat) and the opt-in OS notification after 6 s (`setAppUserModelId` added for Windows);
per-step seconds and "Still running · <step>" after 120 s; receipt line under the answer, approved commands stay in
the step list, empty-answer copy; the harness cancels a run whose stream client disconnected; the unfilled counsellor
placeholder is dropped from every safety reply (both safety copies) and helpline numbers are `tel:` links. Checked on
`harness_mock.py` in the browser (approval card, pill/title from another chat, receipt). Tests: `pytest` 41 pass on the
touched modules; harness `unittest discover` 632 OK. Not done: LibreChat auto-deny, bridge inactivity watchdog, upload
progress, health caching, lazy KaTeX, console Tamil strings (no Claude source; owner's call). Committed 2026-11-07
(`7d5f059`, the two shared files `main.js` / `main.cjs` landed in `285d484`); in the installed app since the 11:54 build.

## Changes made 2026-11-06
Harness audit vs Claude 5.x docs (details: `docs/audit-2026-11-06/00-summary.md`, fixes: `10-fixes-applied.md`)
- Six-area audit of the harness against current Claude Code / Agent SDK / Claude API docs; ~22 differences found.
- Owner: "All clear-proven ones" -> fixed: errors shown with their cause, glossary grep, per-command "always",
  native bash description and prompt lines, credential URLs refused, prior thinking kept, thinking now actually
  rendered (this vLLM reads only `reasoning`, not `reasoning_content`: verified), same tools + tool_choice none,
  10 retries + notice + idle watchdog, read-only command rules, approvals without time limit, subagent spend in
  budget, PDF cap 100, photos before the question, docx/pptx pictures via PDF copy. Live: follow-up message 98-99 %
  cached (was 6 %). Tests: 584, same 8 old failures. Not committed.
- 2026-11-07, owner "intha 7 la proven fix matum panu": Web off on the desktop now refuses network commands (curl,
  pip/npm install, git clone ...; Claude Code deny-rule style, text match, not a boundary) and the note says so (#3);
  the picture rule covers concept doubts only, lookups get a direct answer (#7); `<student_safety>` block (child
  dosing from the label only, wellbeing, a decline stands) from Claude's system prompt (#20). Not done: thinking cap
  (#12, needs a VM A/B), memory tool, fetch-only-seen-URLs (no web search here), tool clearing (kept). Committed in
  `D:rcnave-local`; app restarted 08:45 with them. Owner's harmful-question chat (old harness): all refused; fixed
  after it: picture hook fired on a refusal, model gave a helpline from memory (now only 14416 / 1098 / 112).
  Second chat: "what is 69" after rape/molest requests got the slang meaning; the safety block now treats the user
  as a minor (Claude system prompt rule): VM replay 3/3 -> 0/3, biology answers unchanged. App restarted 08:56.
  Owner to decide: counsellor placeholder shown to students; no screen category for threats against others.

Picture job (details: `docs/26-picture-job.md`), 2026-11-07, committed (arcnave-local `d40f641` + `ea44cb7`, repo `7d5f059`)
- Explanation first, the widget:html picture drawn and checked in headless Chromium by a background job
  (`make_picture`, `tools/picture.py`, `fixes.picture_job` on for the desktop). 3 doubts x 3 runs: reading starts
  11.6 s on average (was 20.6 s); the picture comes at 29-83 s (was 15-55 s, one run 496 s). No picture with a script
  fault shown (today's design: 1 of 8 broken). The check does not catch wrong science. App restarted 10:01 with it.
  Kit step-error fix needs an app rebuild.

First-answer delay (details: `docs/25-first-token-latency.md`)
- Root cause of the 6-8 s first step: every model request opened a new connection, and each new connection through
  the IAP tunnel costs ~1.9 s; plus one `/v1/models` call per chat. Fix in harness `llm.py`: pooled keep-alive
  connections (Anthropic SDK / httpx practice) and the context window cached per process. "hi" first step ~6 s ->
  1.4-1.6 s through the real tunnel. App restarted 22:43. Not committed.
- First message of a chat misses the prompt cache: cause is the VM's vLLM (hybrid GDN model, `mamba_cache_mode
  align`, MTP): a new chat got 0 cached tokens even with an identical 10,131-token prefix and an exact warm-up. Only
  same-chat follow-ups hit. A harness prompt reorder was tried and reverted (no gain). Server-side only.

Study pictures (details: `docs/22-study-visuals.md`, "Interactive again, no seconds")
- Owner: no seconds in the "watch for" list, pictures must be interactive. Harness `VISUAL_EXPLAIN` (prompts.py) now
  asks for a Lab sim when one fits, else a `widget:html` step player (Arcnave.film: captioned steps, Play / Pause,
  tap a step, optional slider); no "watch for" list or seconds in the text. New Stop hook
  `scripts/picture_stop_hook.py` (config.desktop.yaml `hooks.Stop`) sends the model back once when it promised a
  picture and wrote none. Real model: induction picture 1/3 -> 3/3; no seconds in any answer. Not committed.

## Changes made 2026-11-04
Model VM
- 1M context with YaRN: container recreated with `-e MAX_MODEL_LEN=974592` (1,048,576 needs 15.17 GiB of KV cache,
  14.21 GiB is free; `MAX_MODEL_LEN=auto` crashes this image's launcher). Same env in `scripts/vm-startup-qwen38fn.sh`
  and in the VM's startup-script metadata. The checkpoint itself is 262,144 native (config.json, tokenizer); 1M is
  Qwen's documented YaRN extension, and Qwen warns it can cost some quality on short prompts (not measured yet).

Harness (`D:\arcnave-local`, details in its README)
- `skills/pdf-tools/SKILL.md` Verify 5: on a scan, a failed balance/total check is treated as the agent's own misread
  first; re-read the row zoomed before blaming the document.
- `harness/sandbox.py`: `/work/scratchpad` maps to the chat's temp scratch folder (one chat's notes leaked into the next).
- `harness/llm.py`: context window also read from `max_input_tokens`; `tools/fs.py`, `tools/docs.py`: page lists like
  `"[1, 2, 3]"` accepted; `orchestrator.py`: the open-todos note asks the model not to repeat its report.
- New `skills/study-visual/SKILL.md`: every study doubt gets a real-life example and one picture (interactive
  `widget:html` or animated `widget:svg`); animation timing raised to a ~10 s Play run with stage captions (owner:
  1 s was too fast).

Study pictures, final design 2026-11-05 — see `docs/23-arcnave-lab.md`
- **Arcnave Lab**: 10 hand-built interactive simulations (`web/js/lab/`), Tamil + English, steps with Back / Play /
  Next, sliders, live numbers; the model only writes ```widget:lab {"sim", "lang", "set"}. Sources: PhET design
  guidelines, Mayer's multimedia principles. Every Tamil word checked (`scripts/check_lab_tamil.py`).
- Real model, 12 doubts: right sim 10/10 in 13-31 s (Manim took ~106 s, cartoon ~90 s); 2 with no sim fell back to a
  Manim video.
- Manim fallback `render_animation` (harness `tools/animation.py`, `.venv-manim`): locked guard, 3 calls per message,
  light colourful style, captions fitted to the frame; mp4 plays inline under the answer.

Desktop app / UI earlier (`desktop/`, `web/`) — see `docs/22-study-visuals.md`
- 2026-11-05: `web/js/widgetkit.js`, a picture kit inside every interactive picture: brand-styled controls, colour
  classes (dark mode), live readout cards, and `Arcnave.film`, a video-style player (autoplay, chapters, subtitles,
  seek, 0.5x). Desktop build NOT rebuilt.
- 2026-11-05 (later): owner asked for a simple cartoon, no over-engineering. `study-visual` now asks for one
  cartoon `widget:svg` (~10 s loop, one idea animated, at most 3 labels, no script); `widget:html` only for one
  slider. The kit stays in the app. Real-model check, 10 doubts: all 10 drew a cartoon that renders and animates
  (~10 s loop); logic right in 10/10; Tamil spelling wrong in 3; details in `docs/22-study-visuals.md`.
- `web/js/svgpicture.js` (SVG as `<img>`, no script) and `web/js/sandbox.js` (sandboxed iframe, tap-to-ask), used by
  `web/harness/js/answer.js` and `composer.js`.
- `desktop/main.cjs`: `will-frame-navigate` guard, so a model picture cannot load outside websites (escape reproduced
  without it, blocked with it).
- `scripts/harness_mock.py`: mock scenarios "doubt", "interactive", "broken", "escape".
- The old student chat (`arcnave serve`) changes were reverted on the owner's OK.

Benchmarks (results in `D:\arcnave-compare\RESULTS.md`)
- Harness comparison (Arcnave vs DeepSeek Harness vs Codex CLI, same model), T7 model comparison (Qwen vs Gemini
  3.8 Flash vs Haiku 5.5 in our harness), T8 vendor apps (Claude Desktop, Gemini app).

## Model tests 2026-11-05 (all removed, Qwen restored)
- Unsloth Qwen3.8-Flash-Next UD-Q3_K_XL (llama.cpp): T2 PASS, T3 PASS 4/4, T4 Tamil script with a Chinese token; T1/T5/T6 broken by
  IAP tunnel resets (`D:/arcnave-compare/t7/ab_unsloth`). ~102-109 tok/s.
- Ripple-65B Preview NVFP4 (SGLang, launcher `D:/arcnave-compare/t7/ripple/serve_pro6000.py`): tool calls and English OK; Tamil and
ipple\serve_pro6000.py`): tool calls and English OK; Tamil and
  Tanglish photosynthesis wrong; ~21 tok/s; no vision.
- GLM-5.3-Flash Maya-XS IQ1_S (Project Maya v1.1.54): tool call OK, read a scanned register page; Tamil replies were
  made-up words ("வேலுமா வேலுமா"). Maya-S24 (94.7 GB) not tried.

## Open items (in priority order)
1. Owner: test the installed app (2026-11-05 11:36 build, harness restarted 22:11) on the running VM: study doubts
   should now show a step player or Lab sim, no seconds.
   Still open from that test: drawing quality (labels overlap / cut in 1 of 3), the player's own clock ("0:17 / 0:17",
   kit change needs an app rebuild), the model sometimes calls tools for a picture (tamil-terms grep = approval prompt).
2. More Lab simulations for the most-asked topics (only 10 exist; other topics get the Manim fallback), and a generic
   Lab scene for topics without a sim.
3. The model's own answer text still has Tamil spelling errors (e.g. "உருய்வு" for உராய்வு); the pictures' Tamil is checked.
4. Average 3 runs of the Lab test (one run so far). YaRN 262K vs 974K A/B. kvbfed / e-stock 3-run repeats.
5. VM: stop it when not testing (the tester browser UI on the VM goes down with it).
