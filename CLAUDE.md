# ARCNAVE — project instructions (working folder D:\arcnave)

ARCNAVE is "The Super Intelligent Library": offline, textbook-grounded learning for Tamil Nadu State Board students
(Classes 8–12, Tamil and English medium), delivered through the Arcnave desktop app and its agent harness.

## Layout
- `D:\arcnave` is the only working copy: `harness/` (agent), `bridge/` (UI API), `safety/`, `tools/`, `data/`, and
  `apps/` (`desktop/` Windows app, `android/` phone app, `web/` the UI both ship, `docs/` project docs history).
  See `README.md`. Current state: `STATUS.md` — keep it rewritten, not appended.
- Sandbox: WSL2 distro `Ubuntu-24.04` in `D:\wsl\arcnave` (setup scripts in `D:\wsl`).
- Everything else (rest of the old app repo `seva1stchallenge`, old iterations, benchmarks, comparisons) is in
  `D:\Testing arcnaves`. Do not put new projects or experiments in `D:\arcnave`; test runs go to `D:\Testing arcnaves`.
- Reference for proven fixes: `docs/reference/anthropic-rules` (rule ledgers) and `docs/reference/anthropic-raw`.

## Commands (PowerShell)
```powershell
cd D:\arcnave\harness; ..\.venv\Scripts\python.exe -m unittest discover -s tests -t .   # harness tests
```
The installed app starts harness (:47900) and bridge (:47866) from here; restart the app to load harness changes.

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
