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
- `bridge/harness_bridge.py`: copy of the VM bridge (port 47866) with Claude-style projects (`/api/projects`: name,
  instructions added to the first message of each chat session, optional folder) and `folder` on chats (thread, run body, Files panel
  lists only the files the chat made or changed) and `allow_always` passed to the UI.
- `safety/`: copy of `~/arcnave-ui/safety` (the screen runs before every model call, as on the VM).
- `tools/poppler/`: poppler 26.09.0 for Windows (github.com/oschwartz10612/poppler-windows, Release-26.09.0-0.zip,
  sha256 7a6f256a0ddf7536182246a5733331bf4677cbcc34f4663774947ad34556c8d0), put on the harness's PATH by the app.
- `.venv/`: Python 3.12 with starlette, uvicorn, pyyaml, sse-starlette, python-multipart, httpx, fastapi.
- `data/`: chats, harness state, logs (`harness.log`, `bridge.log`). Not in git.

The model is the VM's vLLM through the app's tunnel (`127.0.0.1:18000` → VM `:8000`).

Run by hand (the app normally does this):

```powershell
cd D:\arcnave-local\harness
$env:PYTHONUTF8="1"; $env:ARCNAVE_CONFIG="D:\arcnave-local\harness\config.desktop.yaml"; $env:ARCNAVE_DATA_DIR="D:\arcnave-local\data\harness"; $env:ARCNAVE_API_TOKEN="<token>"
..\.venv\Scripts\python.exe -m harness.api
```
