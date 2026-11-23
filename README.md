# D:\arcnave — the Arcnave working folder

The one working folder of Arcnave on this laptop (owner 2026-11-22: one app, one working folder; every change lands
here): the harness the desktop app runs, its bridge, the tools they need, and the apps (`apps/`). `D:\Testing arcnaves`
keeps only the 2026-11-21 jury work (School app, Buildathon deck + film).
Current state: `STATUS.md`. Rules for Claude Code sessions here: `CLAUDE.md`.

## What is here
| Path | What |
|---|---|
| `harness/` | The agent harness (Rust): `src/`, `tests/`, `build.sh`, and its run-time files (`config.desktop.yaml` = the app's config, `skills/`, helper scripts). See `harness/README.md`. The Python harness was removed 2026-11-22 |
| `tools/arc-harness/arc-harness.exe` | The built harness the app runs (copied from `harness/target/release`) |
| `bridge/harness_bridge.py` | The UI API the app's pages call (port 47866) |
| `safety/` | Rules-first safety screen, run before every model call |
| `.venv/` | Python 3.12 for the bridge and the picture stop hook; `.venv-browser/` Playwright for `check_page` / pictures |
| `tools/poppler/`, `tools/libreoffice/` | Windows PDF tools and LibreOffice (picture extraction at upload) |
| `data/` | Chats, uploads, trajectories, logs (`harness.log`, `bridge.log`). Not in git |
| `apps/desktop/` | Windows app (Electron). Build: `cd apps\desktop; npm run dist` → `dist\Arcnave-Setup-0.1.0.exe`; ships `apps/web` |
| `apps/android/` | Phone app (`app/`, Gradle; ships `apps/web`) and the VM switch Cloud Run function (`vm-switch/`) |
| `apps/web/` | The UI both apps ship (`web/harness` = the chat UI) |
| `apps/docs/` | Project docs history (numbered docs 01–27, audits, research, Anthropic rule ledgers) |
| `docs/reference/` | Anthropic rule ledgers (`anthropic-rules/`) and the raw docs they cite (`anthropic-raw/inv/raw`). Check these before any web search for a "proven fix" |

Sandbox: WSL2 distro `Ubuntu-24.04` stored in `D:\wsl\arcnave` (setup scripts in `D:\wsl`). Bash runs there under
Anthropic's sandbox runtime `srt`; SearXNG for `web_search` is installed in the same distro.

## How it runs
The installed app (`C:\Program Files\Arcnave`) reads `local.root = D:\arcnave` from `%APPDATA%\Arcnave\config.json`
and starts two processes from here: the harness (`tools\arc-harness\arc-harness.exe serve`, port 47900,
`ARCNAVE_ROOT=harness`, config `harness\config.desktop.yaml`, data `data\harness`) and the bridge (port 47866). The
model URL comes from `local.modelUrl` in that config.json.

Build and test the harness (Git Bash): `cd /d/arcnave/harness && ./build.sh test && ./build.sh build --release`, then
copy `target/release/arc-harness.exe` to `tools/arc-harness/` with the app closed and restart the app.

## Git
This folder is a git repo: branch `master` pushes to `harness-local` of the private GitHub repo
`sabarisv15/seva1stchallenge`. `apps/` was moved here on 2026-11-10 from branch `backend-platform` of the same repo
(its history is on GitHub; the local copy was deleted 2026-11-22). The Rust harness source came from
`sabarisv15/arc-harness` (last commit 2026-11-20) plus its uncommitted changes; it is part of this repo now.
