# ARCNAVE — project instructions (working folder D:\arcnave)

ARCNAVE is "The Super Intelligent Library": offline, textbook-grounded learning for Tamil Nadu State Board students
(Classes 8–12, Tamil and English medium), delivered through the Arcnave desktop app and its agent harness.

## Layout
- `D:\arcnave` is the only working folder, and every change lands here (owner 2026-11-22: "oru app oru working
  folder"): `harness/` (the Rust agent harness: source + the files it reads at run time; see `harness/README.md`),
  `bridge/` (UI API, Python), `safety/`, `tools/` (`tools/arc-harness/arc-harness.exe` is what the app runs), `data/`,
  and `apps/` (`desktop/` Windows app, `android/` phone app, `web/` the UI both ship, `docs/` project docs history).
  See `README.md`. Current state: `STATUS.md` — keep it rewritten, not appended.
- The Python harness was removed on 2026-11-22; Rust is the only harness. Do not bring Python harness code back.
- Sandbox: WSL2 distro `Ubuntu-24.04` in `D:\wsl\arcnave` (setup scripts in `D:\wsl`).
- `D:\Testing arcnaves` now holds only the 2026-11-21 jury work (`arcnave-google-submission` School app,
  `startup-buildathon-2026` deck + film). Throwaway test runs may go there; nothing the app needs may live there.
- Reference for proven fixes: `docs/reference/anthropic-rules` (rule ledgers) and `docs/reference/anthropic-raw`.

## Commands (PowerShell)
```powershell
cd D:\arcnave\harness; & "C:\Program Files\Git\bin\bash.exe" ./build.sh test              # harness tests
cd D:\arcnave\harness; & "C:\Program Files\Git\bin\bash.exe" ./build.sh build --release   # then copy to tools\arc-harness
```
The installed app starts the harness (:47900, `tools\arc-harness\arc-harness.exe`) and bridge (:47866) from here;
copy a new build there with the app closed, then restart the app.

## Rules
- **Answers cite evidence.** Textbook answers cite retrieved chunks; uncited output is flagged, never shown as verified.
- **Label what is not from the book** (everyday examples, general answers).
- **Screen first.** Every chat message goes through the safety screen before any model call.
- **Exercises are not facts.** End-of-unit exercises are never answer evidence.
- **Stay offline.** Nothing calls cloud APIs at runtime except while the user has Web on (web_fetch, web_search).
  Owner's exception (2026-11-12): the desktop app's answer model may be a hosted API the owner chose — now DeepSeek
  V4.1 Flash on Alibaba Model Studio (`config.desktop.yaml`, template `dashscope`). Nothing else goes to the cloud.
- **No new heavy dependencies.** PyMuPDF is AGPL; do not add it.
- **Test informal phrasing too** (spoken Tamil, Tanglish, code-mixed).
- **No unverified claims.** Do not claim a feature works until it has been tested.
- **Proven fixes only, never invented.** Every fix adapts a documented practice of a named product (Claude first, then
  Perplexity or a standard tool) or fixes a bug reproduced from logs. Write it yourself from the documentation; do not
  copy proprietary code. Each proposed fix names its source. If no proven method exists, say so and ask. A change that
  opens a new path brings the proven guidance for that path in the same change.
- **Downloads and installs need the owner's OK. Never stop the shared VM without asking.** Commit or push only when
  asked.
