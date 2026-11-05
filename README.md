# arcnave-local: the harness on this laptop (desktop app)

The Arcnave desktop app (`D:\seva1stchallenge\desktop`, `local.cjs`) starts these two processes, so the agent works
directly in the folder the user picks, the way Claude Code does (model elsewhere, tools here):

- `harness/`: copy of the live VM harness `~/arcnave-ui/harness` (2026-11-01, first commit) with the native backend
  (`config.desktop.yaml`, port 47900). Changes are marked `ARCNAVE-DESKTOP`:
  - `harness/sandbox.py`: backend `native`. Git Bash in the folder, no sandbox; real paths;
    `python3` shim; UTF-8 output; skill copies outside the folder.
  - `harness/orchestrator.py`: the native `<environment>` line, approvals (commands; changes to files the agent did
    not make), "Always allow in this chat", commands naming `/work` returned unrun, `/work` paths shown relative.
  - `harness/api.py` + `harness/workspace.py`: `folder` in the request makes the chat work in that folder (no git).
  - `harness/approvals.py`: the "always" answer; `harness/tools/skill.py`, `harness/skills.py`: skill paths.
  - 2026-11-02, from the E-waste stock register chats (not yet on the VM copy):
    - Scanned-page rotation (`harness/ingest.py` `upright_rotation`, used by ingest and `tools/docs.py`
      `page_rotation`): Qwen3.8 answered 90 for 22 of 26 pages that needed 270, so the agent read them upside down and
      misread models and amounts (projector Rs 12,423 became "Rs 12.42 lakh"). olmOCR `pipeline.py` loop: turn by the
      answer, ask again, add the corrections until the page is upright (max 4 asks; an upright page is one call). All 38
      pages right on the live model. Manifests get `rotate_method: 2`; older auto-rotated uploads are re-ingested once.
      Tesseract OSD was tried and gave no answer on the handwriting.
    - Fix Z `scan_check` (`harness/fixes.py`, `orchestrator._scan_note`, on in `config.desktop.yaml`): one note per
      message on a final answer when pages `transcribe_pages` could not read cleanly were never looked at, or when the
      answer claims image verification while some transcribed pages were never seen. The tools record per PDF which
      pages were OCR only, unclear, or looked at (`scan_pages`, saved with the chat). Sources: BUILD-36-22, BUILD-25-07,
      Claude Code Stop hook, Harness² plugin rule. Tests: `tests/test_fix_scan_check.py`, `tests/test_claude_pages.py`.
    - The full suite has 8 failures in `tests/test_harness.py` (ingest, parsers, overflow) that were there before these
      changes.
- `bridge/harness_bridge.py`: copy of the VM bridge (port 47866) with Claude-style projects (`/api/projects`: name,
  instructions added to the first message of each chat session, optional folder) and `folder` on chats (thread, run body, Files panel
  lists only the files the chat made or changed) and `allow_always` passed to the UI.
- `safety/`: copy of `~/arcnave-ui/safety` (the screen runs before every model call, as on the VM).
- `tools/poppler/`: poppler 26.09.0 for Windows (github.com/oschwartz10612/poppler-windows, Release-26.09.0-0.zip,
  sha256 7a6f256a0ddf7536182246a5733331bf4677cbcc34f4663774947ad34556c8d0), put on the harness's PATH by the app.
- `tools/libreoffice/`: LibreOffice 26.2.6 ("still" branch), extracted from the official
  `LibreOffice_26.2.6_Win_x86-64.msi` (sha256 f9877032fd908beb9c0ddf06df4af5c2e85f419c42e14876c4cce5aae5fb2660, signed by
  The Document Foundation) with `msiexec /a` (no system install). The VM sandbox has it as a system package; here
  `harness/sandbox.py` sets `LIBREOFFICE_PROGRAM` for the skill scripts and puts `soffice`/`libreoffice` shims for bash
  in the shim folder. Its `program` folder is never put on PATH: it holds its own `python.exe`.
- Commands are stopped as a whole process tree on Windows (`taskkill /T /F`, as Claude Code's tree-kill does):
  `terminate()` ended only bash.exe and left its children running.
- `.venv/`: Python 3.12 with starlette, uvicorn, pyyaml, sse-starlette, python-multipart, httpx, fastapi.
- `data/`: chats, harness state, logs (`harness.log`, `bridge.log`). Not in git.
- 2026-11-04 `skills/pdf-tools/SKILL.md` Verify 5 (+ Gotchas cross-ref): on a scanned page a failed balance/total check
  is treated as the agent's own misread first; re-read the row cropped/zoomed and claim a document error only when the
  re-read printed figures disagree; stamp-covered figures are uncertain. Sources: Claude vision docs (BUILD-26-17: misreads
  on rotated/low-quality images), Anthropic "Reduce hallucinations" (BUILD-37-03 retract claims without support,
  BUILD-37-01 say what could not be read). Trigger: kvbfederal T6 2026-11-04, the agent read a skewed row's 28,000 as
  8,000 and the stamped grand total wrongly, then reported both as bank errors (D:/arcnave-compare/RESULTS.md).
- 2026-11-04 (T7 model comparison, bugs reproduced from its trajectories; test `tests/test_fix_t7_20261104.py`):
  `harness/llm.py` context_window also reads `max_input_tokens` (Anthropic Models API field), so a server without
  vLLM's `max_model_len` no longer falls back to 131,072 (Gemini/Haiku compacted at ~98K); `tools/fs.py` + `tools/docs.py`
  page parsers accept "[1, 2, 3, 4]" as a string (Haiku's read failed on "[1"); `orchestrator.py` OPEN_TODO_NOTE now says
  the reply was already shown: tick finished items and answer in one or two sentences without repeating the report
  (APP-04-15; Gemini re-sent its whole T6 report after the open-todos note). The 17 failing tests in the full suite fail the
  same way without these edits (system Python lacks starlette etc.).
- 2026-11-04 new `skills/study-visual/SKILL.md` (owner: every study doubt gets a real-life example and an animated or
  interactive picture; desktop app only). The answer carries one ```widget:html (sandboxed iframe, `web/js/sandbox.js`)
  or ```widget:svg (shown as an image, `web/js/svgpicture.js`) fence. Sources: Claude's custom visuals in chat and the
  inline-visual rules Claude is given (arcnave repo `docs/22-study-visuals.md`). Timing (owner, same day: 1 s was too
  fast): a Play run lasts about 10 s in 2-4 captioned stages; slider changes animate over 2-3 s. Real-model check
  (Flash-Next): the bus picture followed the 10 s rule exactly; a dipole picture had no animation and showed p ten times
  too small, so picture numbers are not yet checked against the answer.
- 2026-11-05 `skills/study-visual` simplified on the owner's word ("cartoon animation, konjam smart, no over
  engineering"): default is one cartoon `widget:svg` that animates the one hidden idea in a ~10 s loop, at most 3
  labels, no script; `widget:html` only for one slider on a numbers relation. The film storyboard is no longer asked for.
- 2026-11-05 study pictures: `skills/study-visual` now puts an Arcnave Lab simulation first (```widget:lab, 10
  checked sims in the arcnave repo `web/js/lab/`, sources PhET + Mayer), a Manim video when no sim fits, svg last.
  New locked tool `render_animation` (`harness/tools/animation.py`, runner `manim_run.py`, guard `manim_guard.py`,
  venv `D:/arcnave-local/.venv-manim`, config `manim.python`): AST allowlist, reduced builtins, 120 s, 3 calls per
  message (`orchestrator.py` resets the count), light style, captions fitted, frames back to the model; bridge
  serves mp4. Tests: `tests/test_render_animation.py`. Details: arcnave repo `docs/23-arcnave-lab.md`.

The model (2026-11-04): Qwen3.8-Flash-Next on VM `arcnave-train-v4` (us-central1-c), served with a 974,592-token
window through YaRN (`MAX_MODEL_LEN=974592` on docker `qwen38-tp1`); the harness reads the window from `/v1/models`.

The model is the VM's vLLM through the app's tunnel (`127.0.0.1:18000` → VM `:8000`).

Run by hand (the app normally does this):

```powershell
cd D:\arcnave-local\harness
$env:PYTHONUTF8="1"; $env:ARCNAVE_CONFIG="D:\arcnave-local\harness\config.desktop.yaml"; $env:ARCNAVE_DATA_DIR="D:\arcnave-local\data\harness"; $env:ARCNAVE_API_TOKEN="<token>"
..\.venv\Scripts\python.exe -m harness.api
```
