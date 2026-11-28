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
const { app, BrowserWindow, dialog, ipcMain, shell, nativeTheme, Menu, powerSaveBlocker, powerMonitor, protocol, net, globalShortcut } = require('electron');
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
  // 2026-11-26 (owner: "maximize, minimize, close separate ah highlight aaguthu"): these were still the colours of
  // nature.css (#f5f7f2 / #131d18), a theme that was never shipped (index.html does not load it), so the buttons sat
  // on a grey-green block on a white bar. Now the page's real colours: web/harness/comet.css --color-bg and
  // --color-text-2, light (#ffffff / #3b403e) and dark (#1b1b1b / #d4d6d5). Electron titleBarOverlay.color is the
  // colour painted behind the window buttons, so it has to equal the bar under it.
  light: { color: '#ffffff', symbolColor: '#3b403e' },
  dark: { color: '#1b1b1b', symbolColor: '#d4d6d5' },
  // the same colours under a dialog's backdrop (rgba(0, 0, 0, .25), harness.css .dlg::backdrop), so the window
  // buttons dim with the page instead of standing out
  'light-dim': { color: '#bfbfbf', symbolColor: '#2c302e' },
  'dark-dim': { color: '#141414', symbolColor: '#9fa1a0' },
  // the new app (tools\arc-harness\ui\app.css: --bg / --ink2 of the day pond and the night pond)
  // (names kept; since the 2026-11-16 side-bar design these are app.css --bg / --ink2, light and dark)
  'pond-light': { color: '#edf7f1', symbolColor: '#46554c' },
  'pond-dark': { color: '#0f1512', symbolColor: '#b3c0b8' },
};
const START_PAGE = path.join(__dirname, 'start.html');

let win = null;
let child = null;
let vm = null;
let localHarness = null;                              // local.cjs: harness + bridge on this computer
let local = '';                                       // the app's origin: the local UI server (serve.cjs), or the harness (new app)
let appPath = '/harness/';                            // the old UI's page; '/' for the new app
const WEB = app.isPackaged ? path.join(process.resourcesPath, 'web') : path.join(REPO, 'web');
const appUrl = () => local + appPath;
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

// ARCNAVE 2026-11-25 (security audit SA-E1): every window other than the main one (file previews the main window
// opens with "Open in a new tab", which can be agent-written HTML) gets the same navigation limits. The main window's
// own handlers are set in createWindow and attached only to win.webContents, so a child window could navigate
// anywhere: a page whose script set location.href carried data off the machine even with Web off. Electron security
// checklist, items 13 "Disable or limit navigation" and 14 "Disable or limit creation of new windows", attach these
// in app.on('web-contents-created'); item 15: no shell.openExternal for untrusted content, so a child's links are not
// opened in the system browser.
app.on('web-contents-created', (_e, contents) => {
  const isMain = () => !!win && contents === win.webContents;
  const sameOrigin = (url) => { try { return /^https?:/.test(url) && new URL(url).origin === local; } catch { return false; } };
  contents.on('will-navigate', (e, url) => {
    if (isMain() || sameOrigin(url)) return;
    e.preventDefault();
  });
  contents.on('will-frame-navigate', (e) => {
    if (isMain() || e.isMainFrame) return;                       // main frame: will-navigate above
    const u = e.url || '';
    if (u === 'about:srcdoc' || u === 'about:blank') return;
    e.preventDefault();
  });
  // children open no further windows; createWindow replaces this handler on the main window right after
  contents.setWindowOpenHandler(() => ({ action: 'deny' }));
});

ipcMain.handle('folder:exists', (_e, p) => typeof p === 'string' && picked.has(p) && fs.existsSync(p));

// ARCNAVE 2026-11-07 (audit F24): the local bridge's per-launch sign-in (local.cjs), given only to the app's own page
ipcMain.handle('auth:local', (e) => {
  if (!localHarness || !localHarness.password) return null;
  // ARCNAVE 2026-11-25 (security audit SA-E1): only the main window gets the password. A page opened in a child
  // window (an agent-written .html from "Open in a new tab") has the same URL prefix. Electron security checklist,
  // item 17 "Validate the sender of all IPC messages".
  if (!win || e.sender !== win.webContents) return null;
  const u = (e.sender && e.sender.getURL && e.sender.getURL()) || '';
  if (!local || !u.startsWith(local)) return null;
  return { login: 'owner', password: localHarness.password };
});

// 2026-11-25 premium phase 5. Quick ask: a system-wide shortcut brings the window up with a new chat ready (Claude
// desktop quick entry, support.claude.com/en/articles/12626668; Electron globalShortcut docs: register after ready,
// returns false when another app owns the accelerator, unregister on quit). Only the main window may set it
// (Electron security checklist 17, as auth:local above).
const QUICK_ASK = 'Control+Alt+Space';
ipcMain.handle('quickask:set', (e, on) => {
  if (!win || e.sender !== win.webContents) return false;
  if (globalShortcut.isRegistered(QUICK_ASK)) globalShortcut.unregister(QUICK_ASK);
  if (!on) return true;
  return globalShortcut.register(QUICK_ASK, () => {
    if (!win) return;
    if (win.isMinimized()) win.restore();
    win.show(); win.focus();
    win.webContents.send('quickask:open');
  });
});
// an answer finished while the window was in the background: flash the taskbar button until it is used
// (Electron BrowserWindow.flashFrame; Windows stops the flash when the window gets focus)
ipcMain.on('win:attention', (e) => {
  if (win && e.sender === win.webContents && !win.isFocused()) win.flashFrame(true);
});

// Settings > General > Keep computer awake: the system does not sleep while the app is open (the screen may)
let awake = -1;
let lastTheme = '';
ipcMain.on('power:keep-awake', (_e, on) => {
  if (on && awake < 0) awake = powerSaveBlocker.start('prevent-app-suspension');
  if (!on && awake >= 0) { powerSaveBlocker.stop(awake); awake = -1; }
});
ipcMain.on('theme:set', (_e, t, pref) => {
  // remember the page's theme for the next launch's first paint (the window opened dark while the app was light)
  const base = String(t || '').replace(/-dim$/, '');
  if ((base === 'light' || base === 'dark') && base !== lastTheme) { lastTheme = base; writeJson(userFile('theme.json'), { theme: base }); }
  if (!win || process.platform === 'darwin') return;
  // 2026-11-18: minimize/maximize showed no hover highlight. Electron 44 paints that highlight in the native theme's
  // caption foreground colour (win_caption_button.cc GetBaseForegroundColor), not from titleBarOverlay: with Windows in
  // dark mode and the app light, it was white at 13 % on a light bar (reproduced; themeSource 'light' fixed it). Electron
  // nativeTheme.themeSource sets the native theme; an explicit app choice wins, "System" hands it back to Windows (it
  // also drives prefers-color-scheme, which the page's System option reads, so it must not stay forced then).
  const src = pref === 'system' ? 'system' : base;
  if ((src === 'system' || src === 'light' || src === 'dark') && nativeTheme.themeSource !== src) nativeTheme.themeSource = src;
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

/* ------------------------------------------------------------------ the new app (2026-11-16)
   The Rust harness serves it (local.cjs), so the window's origin is the harness itself. The harness answers only
   requests that carry its per-launch token; the token is added here, in the main process, to this window's requests
   to the harness and nowhere else, so the page never holds it (Electron security: keep secrets out of the renderer).
   X-User is the name the bridge used, so the same memory and chats are found. */
function useNewApp(l) {
  local = l.harnessOrigin;
  appPath = '/';
  win.webContents.session.webRequest.onBeforeSendHeaders({ urls: [local + '/*'] }, (d, done) => {
    done({ requestHeaders: { ...d.requestHeaders, 'X-Api-Token': l.token, 'X-User': 'owner' } });
  });
}

/* ------------------------------------------------------------------ first paint
   While the harness and bridge start (~2.5 s, 2026-11-18) the window shows the page's own loading screen: the logo in
   the middle on the theme's background (web/harness/index.html .boot + comet.css), so the page takes over without a
   jump. Before, a blank dark window stood there for ~10 s. Pattern: VS Code paints its window in the last theme's
   colours before the workbench loads (it stores them for the next start); Electron's "show the window gracefully"
   (backgroundColor + ready-to-show). */
function splash(bg) {
  let svg = '';
  try { svg = fs.readFileSync(path.join(WEB, 'brand', 'logo.svg'), 'utf8'); } catch { /* no logo: plain background */ }
  const img = svg ? `<img src="data:image/svg+xml;base64,${Buffer.from(svg).toString('base64')}" width="44" height="44" alt="">` : '';
  return 'data:text/html;charset=utf-8,' + encodeURIComponent(`<!doctype html><meta charset="utf-8"><title>Arcnave</title>
<style>html,body{margin:0;height:100%;background:${bg}}body{display:grid;place-items:center}
img{animation:b 1.6s cubic-bezier(.4,0,.2,1) infinite}@keyframes b{0%,100%{opacity:.55;transform:scale(.94)}50%{opacity:1;transform:scale(1)}}
@media (prefers-reduced-motion:reduce){img{animation:none}}</style><body>${img}</body>`);
}

/* ------------------------------------------------------------------ window */
async function createWindow() {
  const b = backend();
  if (b.vm) vm = new Vm(b.vm, onVmState);
  local = (await serve(WEB, new URL(b.url).origin)).origin;
  // 2026-11-26 (owner: "open panum pothe full window la open aagala"): the window's size was saved only while it was
  // not maximized and the maximized state was never saved, so every start came back as a small window. Now the state
  // is kept with the size and restored (the electron-window-state pattern: save bounds + isMaximized, maximize before
  // the first show); with nothing saved yet the window opens maximized.
  const saved = readJson(userFile('window.json'), {});
  const bounds = { width: saved.width > 0 ? saved.width : 1320, height: saved.height > 0 ? saved.height : 860,
    ...(Number.isFinite(saved.x) && Number.isFinite(saved.y) ? { x: saved.x, y: saved.y } : {}) };
  const startMaximized = saved.maximized !== false;
  // the window's first colour, before any page has loaded: the theme the page used last time (userData/theme.json,
  // written by theme:set), else the system's
  lastTheme = readJson(userFile('theme.json'), {}).theme || '';
  const dark = lastTheme ? lastTheme === 'dark' : nativeTheme.shouldUseDarkColors;
  const pond = !!b.local && b.local.ui === 'new';
  const first = pond ? COLORS[dark ? 'pond-dark' : 'pond-light'] : COLORS[dark ? 'dark' : 'light'];
  win = new BrowserWindow({
    ...bounds, minWidth: 720, minHeight: 520, show: false, title: 'Arcnave',
    backgroundColor: first.color,
    titleBarStyle: 'hidden',
    ...(process.platform === 'darwin'
      ? { trafficLightPosition: { x: 16, y: 18 } }
      : { titleBarOverlay: { ...first, height: BAR_H } }),
    // backgroundThrottling off (Electron webPreferences: it also drives the Page Visibility API): Windows occlusion
    // detection marked the front, focused window "hidden" (2026-11-01), requestAnimationFrame stopped, and menus that
    // fade in on the next frame stayed invisible
    webPreferences: { preload: path.join(__dirname, 'preload.cjs'), contextIsolation: true, sandbox: true, nodeIntegration: false, spellcheck: true,
      backgroundThrottling: false },
  });
  // BrowserWindow.maximize() also shows the window, so the first frame the user sees is already full size
  win.once('ready-to-show', () => { if (startMaximized) win.maximize(); win.show(); });
  // the blank page shown while the harness starts (and the start page) must not stay in the window's history: Back at
  // the first chat went to it and left a blank, dead window (owner 2026-11-01)
  win.webContents.on('did-finish-load', () => {
    const u = win.webContents.getURL();
    if (local && u.startsWith(local)) {
      try { win.webContents.navigationHistory.clear(); } catch { try { win.webContents.clearHistory(); } catch { /* old Electron */ } }
    }
  });
  // the size kept is the window's un-maximized one (getNormalBounds), so un-maximizing after a restart gives it back
  const save = () => {
    if (win.isDestroyed() || win.isMinimized()) return;
    writeJson(userFile('window.json'), { ...win.getNormalBounds(), maximized: win.isMaximized() });
  };
  win.on('resize', save); win.on('move', save); win.on('maximize', save); win.on('unmaximize', save);

  // `local` is read when a navigation happens, not now: the new app moves it to the harness's origin (useNewApp)
  const allowed = (url) => url.startsWith('file:') || url.startsWith('data:') || new URL(url).origin === local;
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
    try { same = /^https?:/.test(u) && new URL(u).origin === local; } catch { /* bad URL: blocked */ }
    if (same && !opaque) return;
    e.preventDefault();
  });
  win.webContents.setWindowOpenHandler(({ url }) => {
    if (/^https?:/.test(url) && new URL(url).origin === local) return { action: 'allow' };   // file previews from the backend
    if (/^https?:/.test(url)) shell.openExternal(url);
    return { action: 'deny' };
  });

  if (b.local) {
    win.loadURL(splash(first.color));
    localHarness = new Local(b.local);
    const ok = await localHarness.start();
    if (ok && localHarness.ui === 'new') useNewApp(localHarness);
    win.loadURL(ok ? appUrl() : startUrl(appUrl(), '&novm=1'));
    vm.status().catch(() => {});
    return;
  }
  if (vm) {
    // the VM switch: connected already (a tunnel the owner opened by hand counts) -> the app; else the start page
    win.loadURL((await ping(b.url)) ? appUrl() : startUrl(appUrl()));
    return;
  }
  win.loadURL(splash(first.color));
  const ok = await startBackend(b);
  win.loadURL(ok ? appUrl() : startUrl(appUrl(), '&novm=1'));
}

/** three.js kept on this machine (<root>\tools\vendor\three, npm three@0.170.0, MIT). A page the agent made imports
 *  it from jsdelivr or unpkg; the app answers those requests from the local copy, so a 3D page works offline and with
 *  Web off (owner 2026-11-18 "three.js offline ah vendor pannu"). Electron's protocol.handle docs pattern: intercept
 *  https, answer the matching paths, pass everything else on with net.fetch(bypassCustomProtocolHandlers). */
function vendorThree() {
  const l = config().local || {};
  const dir = path.join(l.root || 'D:/arcnave', 'tools', 'vendor', 'three');
  if (!fs.existsSync(dir)) return;
  const PRE = { 'cdn.jsdelivr.net': '/npm/three@', 'unpkg.com': '/three@' };
  const TYPES = { '.js': 'text/javascript', '.mjs': 'text/javascript', '.json': 'application/json', '.wasm': 'application/wasm',
    '.png': 'image/png', '.jpg': 'image/jpeg', '.hdr': 'application/octet-stream', '.glb': 'model/gltf-binary', '.ttf': 'font/ttf' };
  protocol.handle('https', async (req) => {
    const u = new URL(req.url);
    const pre = PRE[u.hostname];
    if (pre && u.pathname.startsWith(pre)) {
      const rest = decodeURIComponent(u.pathname.slice(pre.length)).split('/').slice(1).join('/') || 'build/three.module.js';
      const f = path.resolve(dir, rest);
      if (f.startsWith(dir + path.sep) && fs.existsSync(f) && fs.statSync(f).isFile()) {
        return new Response(fs.readFileSync(f), { headers: { 'content-type': TYPES[path.extname(f).toLowerCase()] || 'application/octet-stream',
          'access-control-allow-origin': '*', 'cache-control': 'max-age=86400' } });
      }
    }
    return net.fetch(req, { bypassCustomProtocolHandlers: true });
  });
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
    vendorThree();
    createWindow();
  });
  // closing the app closes the tunnel only; the VM keeps running (it is shared)
  const quit = () => { try { globalShortcut.unregisterAll(); } catch (e) {} stopBackend(); if (localHarness) localHarness.stop(); if (vm) vm.dispose(); };
  app.on('window-all-closed', () => { quit(); app.quit(); });
  app.on('before-quit', quit);
}
