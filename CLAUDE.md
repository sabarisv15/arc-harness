# ARCNAVE — project instructions (working folder D:\arc-harness)

ARCNAVE is "The Super Intelligent Library": offline, textbook-grounded learning for Tamil Nadu State Board students
(Classes 8–12, Tamil and English medium), delivered through the Arcnave desktop app and its agent harness.

## Layout
- `D:\arc-harness` is the only working folder, and every change lands here (owner 2026-11-22: "oru app oru working
  folder"): `harness/` (the Rust agent harness: source + the files it reads at run time; see `harness/README.md`),
  `bridge/` (UI API, Python), `safety/`, `tools/` (`tools/arc-harness/arc-harness.exe` is what the app runs), `data/`,
  and `apps/` (`desktop/` Windows app, `android/` phone app, `web/` the UI both ship, `docs/` project docs history).
  See `README.md`. Current state: `STATUS.md` — keep it rewritten, not appended.
- The Python harness was removed on 2026-11-22; Rust is the only harness. Do not bring Python harness code back.
- The classic desktop UI uses the Python bridge in `bridge/harness_bridge.py`. Its Windows Python environment is `.venv`.
- WSL2 sandbox: `Ubuntu-24.04` lives in `D:\arc-harness\tools\wsl\Ubuntu-24.04`. It runs the sandbox as the non-root
  user `arcnave` with WSL init, Windows interop disabled, and sandbox-runtime. See the setup commands in `README.md`.
- `D:\Testing arcnaves` now holds only the 2026-11-21 jury work (`arcnave-google-submission` School app,
  `startup-buildathon-2026` deck + film). Throwaway test runs may go there; nothing the app needs may live there.
- Use the rule ledgers in `docs/reference/anthropic-rules` and raw sources in `docs/reference/anthropic-raw` when those
  local reference files are available. Project history is in `apps/docs`.

## Commands (PowerShell)
```powershell
cd D:\arc-harness\harness; & "C:\Program Files\Git\bin\bash.exe" ./build.sh test              # harness tests
cd D:\arc-harness\harness; & "C:\Program Files\Git\bin\bash.exe" ./build.sh build --release   # then copy to tools\arc-harness
```
The installed desktop app uses `local.root = D:\arc-harness` in `%APPDATA%\Arcnave\config.json`. It starts the Rust
harness from `tools/arc-harness/arc-harness.exe` on port 47900 and the classic UI bridge on port 47866. Replace the
local harness build with the app closed, then restart the app.

## Rules
- **Answers cite evidence.** Textbook answers cite retrieved chunks; uncited output is flagged, never shown as verified.
- **Label what is not from the book** (everyday examples, general answers).
- **Screen first.** Every chat message goes through the safety screen before any model call.
- **Exercises are not facts.** End-of-unit exercises are never answer evidence.
- **Stay offline.** Web tools (`web_fetch` and `web_search`) may call cloud APIs only while the user has Web on.
  The desktop answer model may use the hosted provider chosen by the owner. Read the active model configuration
  from `harness/config.desktop.yaml` and the installed app's local settings.
- **No new heavy dependencies.** PyMuPDF is approved for the WSL sandbox virtual environment per the setup guide.
- **Test informal phrasing too** (spoken Tamil, Tanglish, code-mixed).
- **No unverified claims.** Do not claim a feature works until it has been tested.
- **Proven fixes only, never invented.** Every fix adapts a documented practice of a named product (Codex first, then
  Perplexity or a standard tool) or fixes a bug reproduced from logs. Write it yourself from the documentation; do not
  copy proprietary code. Each proposed fix names its source. If no proven method exists, say so and ask. A change that
  opens a new path brings the proven guidance for that path in the same change.
- **Downloads and installs need the owner's OK. Never stop the shared VM without asking.** Commit or push only when
  asked.
