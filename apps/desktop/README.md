# Arcnave desktop app (Electron)

The harness UI (`web/harness`) in a native window, with local folders as workspaces. The same web files still serve
the browser; `window.arcnaveDesktop` (from `preload.cjs`) turns on the desktop parts.

```powershell
cd desktop
npm install                 # once: Electron 44.10.1
npm run mock                # demo without a model: starts scripts/harness_mock.py on :8765 (test login owner / arcnave-test)
npm start                   # attach to http://127.0.0.1:8766/harness/ (the VM bridge through the IAP tunnel)
$env:ARCNAVE_URL="http://127.0.0.1:8900/harness/"; npm start   # any other running bridge
```

Installer: `npm run dist` builds `dist/Arcnave-Setup-<version>.exe` (NSIS, electron-builder 26.17.0, icon from
`npm run icon`). The UI files ship inside the app (`resources/web`) and a local server (`serve.cjs`, 127.0.0.1:47861)
sends only `/api/*` to the backend, so the app shows its own UI whatever copy the VM has.
Because of that, a UI change reaches the installed app only through a new installer. Last build: 2026-11-04 22:40
(study-doubt pictures `widget:svg` / `widget:html`, and the `will-frame-navigate` guard in `main.cjs`). The copy in
`C:\Program Files\Arcnave` is still the 2026-11-01 build until it is reinstalled. Only one copy runs at a time
(single-instance lock): a dev `npx electron .` quits at once while the installed app is open.
Debugging: `npx electron . --remote-debugging-port=9333` (DevTools protocol on localhost; used for the sandbox checks).

**Local harness (default when `D:\arcnave-local` exists, `local.cjs`).** The agent works directly in the folder you
pick, the way Claude Code does: the model runs on the VM, the tools run on this laptop. The app starts the harness
(`:47900`, native backend: Git Bash in the folder, no sandbox) and the bridge (`:47866`) from `D:\arcnave-local`, and
the VM switch opens a tunnel to the VM's model only (`127.0.0.1:18000` → VM `:8000`; it starts vLLM if it is down and
leaves the VM's own harness and bridge alone). Without a sandbox the agent asks first, like Claude Code on native
Windows: commands ("Needs your OK": Deny / Always allow in this chat / Approve) and changes to files it did not make in
this chat. Reading, read-only commands (`ls`, `cat`, `grep`, …) and new files do not ask. Nothing is copied, and no
`.git` or skill files are written into your folder. Needs Git for Windows; PDFs use poppler from
`D:\arcnave-local\tools\poppler`. Turn it off with `config.json` `{"local": false}` (then the VM bridge is used as
before); change the folder with `{"local": {"root": "..."}}`.

**VM switch** (`vm.cjs`): with no `url` configured the app works with the VM. When Arcnave is not reachable it shows a
start page with **Turn on**: start the VM (`gcloud compute instances start`), start what is missing on it (nothing if the
bridge answers; harness + bridge if vLLM already serves; else `~/start_live.sh`), open the IAP tunnel to :8766, then load
the app. Top right in the app: **VM on** → *Disconnect* (closes the tunnel, VM keeps running) or *Stop the VM…* (asks
first; the VM is shared). Closing the app closes the tunnel only. Needs `gcloud` signed in (`gcloud auth login`).
Override the VM in `config.json`: `{"vm": {"name", "project", "zone", "account", "user", "port"}}`.

`config.json` (app data folder `%APPDATA%\Arcnave`, or `desktop/`; not in git) can set `{"url": "...", "start": ["cmd", "arg"], "cwd": "."}` to launch a local
backend and then attach to it.

## What the desktop adds
- Own title bar: Windows/Linux window controls over the top bar (`titleBarOverlay`), macOS traffic lights; the top
  bar and the sidebar top drag the window.
- Folders: **Open a folder** (sidebar or the composer's folder chip) opens the native picker. A chat started there
  sends `folder` with its first message, and the sidebar groups chats under their folder. **Show in Explorer/Finder**
  works only for folders picked in the native dialog (`userData/folders.json`).
- The window loads only the backend's own origin; outside links open in the system browser. No cloud calls.

## Not done yet
- Folder chats have no file checkpoints or rewind (a git commit of the whole folder per message would copy it); a
  change you approve cannot be undone from the app.
- Commands run with your user's rights (no sandbox, as Claude Code on native Windows). The Web toggle does not limit
  the network for them.
- The harness's own tests are Linux-oriented and were not run on Windows; the native backend was tested by hand
  (folder chats: read, glob, bash with approval, PDF pages of the Samacheer books).
- The installer is not code-signed, so Windows SmartScreen warns on first run (More info → Run anyway). No `.dmg` yet.
