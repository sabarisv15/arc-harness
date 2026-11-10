// Arcnave desktop: the harness UI (web/harness) in a native window. The UI talks to its backend over HTTP exactly as it
// does in a browser; this process adds the window, a native folder picker, "show in Explorer/Finder", and the VM switch
// (start the VM + Arcnave on it + the IAP tunnel, or close the tunnel / stop the VM; see vm.cjs).
//
// Backend, first match wins:
//   --mock                   start scripts/harness_mock.py (scripted runs, no model) on 127.0.0.1:8765 (dev only)
//   ARCNAVE_URL=<url>        attach to a running bridge
//   config.json              {"url": "...", "start": [...], "cwd": "...", "vm": {...}}  in the app data folder or desktop/
//   local harness            when the local copy exists (config "local": {"root": ...}, default D:\arcnave):
//                            harness + bridge run here and work in the user's folder (local.cjs, as Claude Code does);
//                            the VM switch tunnels only the model (vm.cjs model mode). config "local": false turns it off.
//   default                  the VM bridge through the tunnel, http://127.0.0.1:8766/harness/ (VM switch on)
// The window only loads the backend's own origin or the bundled start page (CLAUDE.md "Stay offline").
'use strict';
const { app, BrowserWindow, dialog, ipcMain, shell, nativeTheme, Menu, powerSaveBlocker, powerMonitor } = require('electron');
const { spawn } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const { Vm, ping, waitFor } = require('./vm.cjs');
const { serve } = require('./serve.cjs');
const { Local } = require('./local.cjs');

const REPO = path.resolve(__dirname, '..');
const MOCK = process.argv.includes('--mock') && !app.isPackaged;
const BAR_H = 48;                                     // = the window-control row above the sheet (web/harness/harness.css)
const COLORS = {                                      // web/brand/tokens.css: --color-bg / --color-text-2, light + dark
  light: { color: '#ffffff', symbolColor: '#2f3d38' },
  dark: { color: '#151c1a', symbolColor: '#c3cec9' },
  // the same colours under a dialog's backdrop (rgba(10, 20, 18, .45), harness.css .dlg::backdrop), so the window
  // buttons dim with the page instead of standing out
  'light-dim': { color: '#8e9492', symbolColor: '#1e2b27' },
  'dark-dim': { color: '#101816', symbolColor: '#707a77' },
};
const START_PAGE = path.join(__dirname, 'start.html');

let win = null;
let child = null;
let vm = null;
let localHarness = null;                              // local.cjs: harness + bridge on this computer
let local = '';                                       // the local UI server origin (serve.cjs); the window shows local + /harness/
const WEB = app.isPackaged ? path.join(process.resourcesPath, 'web') : path.join(REPO, 'web');
const appUrl = () => local + '/harness/';
const userFile = (n) => path.join(app.getPath('userData'), n);
const readJson = (f, d) => { try { return JSON.parse(fs.readFileSync(f, 'utf8')); } catch { return d; } };
const writeJson = (f, v) => { try { fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(f, JSON.stringify(v, null, 2)); } catch { /* best effort */ } };

function config() { return { ...readJson(path.join(__dirname, 'config.json'), {}), ...readJson(userFile('config.json'), {}) }; }

function backend() {
  if (MOCK) return { url: 'http://127.0.0.1:8765/harness/', start: ['uv', 'run', 'python', 'scripts/harness_mock.py', '8765'], cwd: REPO };
  if (process.env.ARCNAVE_URL) return { url: process.env.ARCNAVE_URL };
  const cfg = config();
  if (cfg.url) return { url: cfg.url, start: cfg.start, cwd: cfg.cwd ? path.resolve(REPO, cfg.cwd) : REPO };
  if (cfg.local !== false && Local.available(cfg.local || {})) {
    const l = cfg.local || {};
    return { url: `http://127.0.0.1:${l.bridgePort || 47866}/harness/`, local: l, vm: { ...(cfg.vm || {}), model: true, modelPort: l.modelPort || 18000 } };
  }
  return { url: `http://127.0.0.1:${(cfg.vm && cfg.vm.port) || 8766}/harness/`, vm: cfg.vm || {} };
}

async function startBackend(b) {
  if (await ping(b.url)) return true;                 // already running: attach
  if (!b.start || !b.start.length) return false;
  child = spawn(b.start[0], b.start.slice(1), { cwd: b.cwd, shell: process.platform === 'win32', windowsHide: true, stdio: 'ignore' });
  child.on('exit', () => { child = null; });
  return waitFor(b.url, 60000);
}

function stopBackend() {
  if (!child) return;
  if (process.platform === 'win32') spawn('taskkill', ['/pid', String(child.pid), '/t', '/f'], { windowsHide: true });
  else child.kill('SIGTERM');
  child = null;
}

/* ------------------------------------------------------------------ folders the user picked
   The page may only open or reveal a folder the user chose in the native picker (kept in userData/folders.json). */
const picked = new Set();

ipcMain.handle('folder:pick', async () => {
  const r = await dialog.showOpenDialog(win, { title: 'Choose a folder for Arcnave to work in', properties: ['openDirectory', 'createDirectory'] });
  if (r.canceled || !r.filePaths.length) return null;
  const p = r.filePaths[0];
  picked.add(p); writeJson(userFile('folders.json'), [...picked]);
  return { path: p, name: path.basename(p) || p };
});

ipcMain.handle('folder:reveal', async (_e, p) => {
  if (typeof p !== 'string' || !picked.has(p)) return false;
  return (await shell.openPath(p)) === '';
});

ipcMain.handle('folder:exists', (_e, p) => typeof p === 'string' && picked.has(p) && fs.existsSync(p));

// ARCNAVE 2026-11-07 (audit F24): the local bridge's per-launch sign-in (local.cjs), given only to the app's own page
ipcMain.handle('auth:local', (e) => {
  if (!localHarness || !localHarness.password) return null;
  const u = (e.sender && e.sender.getURL && e.sender.getURL()) || '';
  if (!local || !u.startsWith(local)) return null;
  return { login: 'owner', password: localHarness.password };
});

// Settings > General > Keep computer awake: the system does not sleep while the app is open (the screen may)
let awake = -1;
ipcMain.on('power:keep-awake', (_e, on) => {
  if (on && awake < 0) awake = powerSaveBlocker.start('prevent-app-suspension');
  if (!on && awake >= 0) { powerSaveBlocker.stop(awake); awake = -1; }
});
ipcMain.on('theme:set', (_e, t) => {
  if (!win || process.platform === 'darwin') return;
  const c = COLORS[t] || COLORS.light;
  try { win.setTitleBarOverlay({ ...c, height: BAR_H }); } catch { /* not supported */ }
});

/* ------------------------------------------------------------------ VM switch */
ipcMain.handle('vm:status', async () => (vm ? vm.status() : { state: 'none' }));
ipcMain.handle('vm:start', async () => (vm ? vm.start() : { state: 'none' }));
ipcMain.handle('vm:stop', async (_e, mode) => {
  if (!vm) return { state: 'none' };
  if (mode === 'vm') {
    const r = await dialog.showMessageBox(win, {
      type: 'warning', buttons: ['Stop the VM', 'Cancel'], defaultId: 1, cancelId: 1, title: 'Stop the VM?',
      message: 'Stop the VM?', detail: 'Other sessions may be using it (training, tests). Stopped VMs cost nothing; starting again takes a few minutes.',
    });
    if (r.response !== 0) return vm.state;
  }
  return vm.stop(mode === 'vm' ? 'vm' : 'tunnel');
});

function onVmState(s) {
  if (!win || win.isDestroyed()) return;
  win.webContents.send('vm:state', s);
  if (localHarness) return;                            // local harness: the app stays open; the pill shows the model's state
  const onStart = win.webContents.getURL().startsWith('file:');
  if (s.state === 'on' && onStart) win.loadURL(appUrl());
  if (s.state === 'off' && !onStart) win.loadURL(startUrl(appUrl()));        // switched off: back to the start page
}

const startUrl = (url, extra = '') => 'file://' + START_PAGE.replace(/\\/g, '/') + '?url=' + encodeURIComponent(url) + extra;

/* ------------------------------------------------------------------ window */
async function createWindow() {
  const b = backend();
  if (b.vm) vm = new Vm(b.vm, onVmState);
  local = (await serve(WEB, new URL(b.url).origin)).origin;
  const bounds = readJson(userFile('window.json'), { width: 1320, height: 860 });
  const dark = nativeTheme.shouldUseDarkColors;
  win = new BrowserWindow({
    ...bounds, minWidth: 720, minHeight: 520, show: false, title: 'Arcnave',
    backgroundColor: dark ? COLORS.dark.color : COLORS.light.color,
    titleBarStyle: 'hidden',
    ...(process.platform === 'darwin'
      ? { trafficLightPosition: { x: 16, y: 18 } }
      : { titleBarOverlay: { ...(dark ? COLORS.dark : COLORS.light), height: BAR_H } }),
    // backgroundThrottling off (Electron webPreferences: it also drives the Page Visibility API): Windows occlusion
    // detection marked the front, focused window "hidden" (2026-11-01), requestAnimationFrame stopped, and menus that
    // fade in on the next frame stayed invisible
    webPreferences: { preload: path.join(__dirname, 'preload.cjs'), contextIsolation: true, sandbox: true, nodeIntegration: false, spellcheck: true,
      backgroundThrottling: false },
  });
  win.once('ready-to-show', () => win.show());
  // the blank page shown while the harness starts (and the start page) must not stay in the window's history: Back at
  // the first chat went to it and left a blank, dead window (owner 2026-11-01)
  win.webContents.on('did-finish-load', () => {
    const u = win.webContents.getURL();
    if (local && u.startsWith(local)) {
      try { win.webContents.navigationHistory.clear(); } catch { try { win.webContents.clearHistory(); } catch { /* old Electron */ } }
    }
  });
  const save = () => { if (!win.isMaximized() && !win.isMinimized()) writeJson(userFile('window.json'), win.getBounds()); };
  win.on('resize', save); win.on('move', save);

  const origin = local;
  const allowed = (url) => url.startsWith('file:') || url.startsWith('data:') || new URL(url).origin === origin;
  // stay on the backend's origin; http(s) links the user clicks open in the system browser
  win.webContents.on('will-navigate', (e, url) => {
    if (allowed(url)) return;
    e.preventDefault();
    if (/^https?:/.test(url)) shell.openExternal(url);
  });
  // ARCNAVE 2026-11-04: subframes. will-navigate covers only the main frame, so a model-written interactive picture
  // (web/js/sandbox.js, sandboxed srcdoc iframe) could load any website into itself (reproduced: location.href to
  // example.com loaded; its CSP blocks fetch, not its own navigation). Electron security checklist, "Limit navigation":
  // a sandboxed (opaque-origin) frame may only load its srcdoc; other subframes (the PDF preview) only the backend.
  win.webContents.on('will-frame-navigate', (e) => {
    if (e.isMainFrame) return;                                    // will-navigate above handles the main frame
    const u = e.url || '';
    if (u === 'about:srcdoc' || u === 'about:blank') return;
    const opaque = (e.frame && e.frame.origin === 'null') || (e.initiator && e.initiator.origin === 'null');
    let same = false;
    try { same = /^https?:/.test(u) && new URL(u).origin === origin; } catch { /* bad URL: blocked */ }
    if (same && !opaque) return;
    e.preventDefault();
  });
  win.webContents.setWindowOpenHandler(({ url }) => {
    if (/^https?:/.test(url) && new URL(url).origin === origin) return { action: 'allow' };   // file previews from the backend
    if (/^https?:/.test(url)) shell.openExternal(url);
    return { action: 'deny' };
  });

  if (b.local) {
    win.loadURL('data:text/html;charset=utf-8,' + encodeURIComponent(`<body style="margin:0;background:${dark ? COLORS.dark.color : COLORS.light.color}"></body>`));
    localHarness = new Local(b.local);
    const ok = await localHarness.start();
    win.loadURL(ok ? appUrl() : startUrl(appUrl(), '&novm=1'));
    vm.status().catch(() => {});
    return;
  }
  if (vm) {
    // the VM switch: connected already (a tunnel the owner opened by hand counts) -> the app; else the start page
    win.loadURL((await ping(b.url)) ? appUrl() : startUrl(appUrl()));
    return;
  }
  win.loadURL('data:text/html;charset=utf-8,' + encodeURIComponent(`<body style="margin:0;background:${dark ? COLORS.dark.color : COLORS.light.color}"></body>`));
  const ok = await startBackend(b);
  win.loadURL(ok ? appUrl() : startUrl(appUrl(), '&novm=1'));
}

app.setName('Arcnave');
if (!app.requestSingleInstanceLock()) app.quit();
else {
  for (const p of readJson(path.join(app.getPath('userData'), 'folders.json'), [])) picked.add(p);
  app.on('second-instance', () => { if (win) { if (win.isMinimized()) win.restore(); win.focus(); } });
  app.whenReady().then(() => {
    // Windows shows a toast from the renderer's Notification API only for an app with an AppUserModelID (Electron
    // notifications docs); it must match the installer's appId (package.json "in.arcnave.desktop")
    if (process.platform === 'win32') app.setAppUserModelId('in.arcnave.desktop');
    if (process.platform !== 'darwin') Menu.setApplicationMenu(null);
    powerMonitor.on('resume', () => { if (vm) vm.wake(); });   // after sleep the tunnel is usually dead
    createWindow();
  });
  // closing the app closes the tunnel only; the VM keeps running (it is shared)
  const quit = () => { stopBackend(); if (localHarness) localHarness.stop(); if (vm) vm.dispose(); };
  app.on('window-all-closed', () => { quit(); app.quit(); });
  app.on('before-quit', quit);
}
