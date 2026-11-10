# D:\arcnave — the Arcnave working folder

The one working copy of Arcnave on this laptop: the harness the desktop app runs, its bridge, the tools they need, and
the apps (`apps/`). Everything else (old iterations, the rest of the old app repo, benchmarks, comparisons) lives in
`D:\Testing arcnaves`.
Current state: `STATUS.md`. Rules for Claude Code sessions here: `CLAUDE.md`.

## What is here
| Path | What |
|---|---|
| `harness/` | The agent harness (Python). `harness/harness/` code, `skills/`, `tests/`, `config.desktop.yaml` (the app's config) |
| `bridge/harness_bridge.py` | The UI API the app's pages call (port 47866) |
| `safety/` | Rules-first safety screen, run before every model call |
| `.venv/` | Python 3.12 for harness and bridge; `.venv-browser/` Playwright for `check_page` / pictures |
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
and starts two processes from here: the harness (`harness.api`, port 47900, config `harness\config.desktop.yaml`,
data `data\harness`) and the bridge (port 47866). The model is Qwen3.8-Flash-Next on the GCP VM, reached through the
app's IAP tunnel `127.0.0.1:18000`.

By hand (the app normally does this):

```powershell
cd D:\arcnave\harness
$env:PYTHONUTF8="1"; $env:ARCNAVE_CONFIG="D:\arcnave\harness\config.desktop.yaml"; $env:ARCNAVE_DATA_DIR="D:\arcnave\data\harness"; $env:ARCNAVE_API_TOKEN="<token>"
..\.venv\Scripts\python.exe -m harness.api
```

Tests: `cd D:\arcnave\harness; ..\.venv\Scripts\python.exe -m unittest discover -s tests -t .`

## Git
This folder is a git repo: branch `master` pushes to `harness-local` of the private GitHub repo
`sabarisv15/seva1stchallenge`. `apps/` was moved here on 2026-11-10 from branch `backend-platform` of the same repo
(local copy `D:\Testing arcnaves\seva1stchallenge`, which keeps their git history and the rest of that repo).
