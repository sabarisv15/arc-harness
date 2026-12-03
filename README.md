# D:\arc-harness — the Arcnave working folder

The one working folder of Arcnave on this laptop (owner 2026-11-22: one app, one working folder; every change lands
here): the harness the desktop app runs, its bridge, the tools they need, and the apps (`apps/`). `D:\Testing arcnaves`
keeps only the 2026-11-21 jury work (School app, Buildathon deck + film).
Current state is recorded in [STATUS.md](STATUS.md). The project instructions are in [AGENTS.md](AGENTS.md) and [CLAUDE.md](CLAUDE.md).

## What is here

| Path | What |
|---|---|
| `harness/` | Rust harness, tests, build script, desktop settings, skills, and runtime helpers. See [harness/README.md](harness/README.md). |
| `tools/arc-harness/arc-harness.exe` | Local release build used by the app. Git ignores this binary. |
| `bridge/harness_bridge.py` | Python bridge for the classic desktop UI. The local Windows environment lives in `.venv/`. |
| `safety/` | Safety screen rules applied before a chat message reaches the model. |
| `tools/wsl/` | WSL provisioning scripts and the local Ubuntu distro. Git ignores the distro files. |
| `tools/poppler/` | Windows PDF binaries. The WSL setup installs its own PDF, OCR, and Office tools. |
| `data/` | Local chats, uploads, trajectories, and logs. Git ignores this directory. |
| `apps/desktop/` | Windows Electron app and installer build. |
| `apps/android/` | Android app and the VM switch Cloud Run function under `vm-switch/`. |
| `apps/web/` | Shared web UI. The desktop chat is under `apps/web/harness/`. |
| `apps/docs/` | Project docs history (numbered docs 01–27, audits, research, Anthropic rule ledgers) |
| `docs/reference/` | Local rule ledgers and raw references when available. |

## WSL sandbox

The `Ubuntu-24.04` WSL2 distro is stored under `D:\arc-harness\tools\wsl\Ubuntu-24.04`. The harness runs Bash there
through Anthropic's sandbox-runtime (`srt`) as the non-root user `arcnave`. The distro uses WSL init with Windows
interop disabled. The sandbox uses a private writable `/tmp` and fails closed if isolation is unavailable.

With owner approval for downloads and installs, provision the registered distro from PowerShell:

```powershell
wsl.exe -d Ubuntu-24.04 -u root -- bash /mnt/d/arc-harness/tools/wsl/setup-sandbox.sh
wsl.exe -d Ubuntu-24.04 -u root -- bash /mnt/d/arc-harness/tools/wsl/setup-stack.sh
```

The first script sets up isolation, runtimes, and distro configuration. The second provisions Chromium and
Playwright, Python packages, document and media tools, and Rust/Cargo. If a distro configuration change needs a
restart, ask the owner before stopping the distro.

## How it runs

The installed app at `%LOCALAPPDATA%\Programs\Arcnave` reads `local.root` from `%APPDATA%\Arcnave\config.json`.
On this machine it points to `D:\arc-harness`. The app launches the Rust harness on port 47900 with
`harness/config.desktop.yaml` and `data/harness`. The classic UI uses the Python bridge on port 47866 by default
when the local Python runtime and bridge script are available. The desktop settings supply the model endpoint.

Build and test the harness from Git Bash:

```bash
cd /d/arc-harness/harness
./build.sh test
./build.sh build --release
```

Close the desktop app, copy `harness/target/release/arc-harness.exe` to `tools/arc-harness/`, and restart the app.
To ship desktop UI changes, run `npm run dist` from `apps/desktop` and install the NSIS build from its `dist/` directory.

## Git

Local `main` tracks `origin/main` in `sabarisv15/arc-harness`. Commit or push only when the owner asks.
