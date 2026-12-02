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
const { app, BrowserWindow, dialog, ipcMain, shell, nativeTheme, Menu, powerSaveBlocker, powerMonitor, protocol, net, globalShortcut,
  session, Tray, Notification, nativeImage, crashReporter } = require('electron');
const { spawn } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const { Vm, ping, waitFor } = require('./vm.cjs');
const { serve } = require('./serve.cjs');
const { Local, defaultRoot } = require('./local.cjs');
const { Pane, Broker, Settings } = require('./browser.cjs');
const { Workflows } = require('./workflows.cjs');
const { captureRect, copyImage } = require('./capture.cjs');

const REPO = path.resolve(__dirname, '..');
const MOCK = process.argv.includes('--mock') && !app.isPackaged;
// dev runs next to the installed app (test/browser.test.cjs): their own profile folder, UI port and broker port, so
// they never take the installed app's single-instance lock, :47861 or its files. Ignored in the installed app.
const DEV = app.isPackaged ? {} : { userData: process.env.ARCNAVE_DEV_USERDATA, uiPort: Number(process.env.ARCNAVE_DEV_UI_PORT) || 0,
  brokerPort: process.env.ARCNAVE_DEV_BROKER_PORT, hidden: !!process.env.ARCNAVE_DEV_HIDDEN };
if (DEV.userData) app.setPath('userData', path.resolve(DEV.userData));
// 2026-11-29 audit CR: crash dumps of every process, kept on this computer only (app.getPath('crashDumps')), nothing
// sent anywhere (CLAUDE.md "Stay offline"). Electron crashReporter API + crash-reporting tutorial
// (electronjs.org/docs/latest/tutorial/crash-reporting, "Setting up the crash reporter": call start() "as early as
// possible, ideally before app.whenReady()"; "Collecting reports locally": with uploadToServer false "Reports are still
// written to disk"). After the dev userData switch above, so test runs keep their dumps in their own profile.
try { crashReporter.start({ uploadToServer: false }); } catch { /* started already */ }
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
// 2026-11-29 audit T11: the light pair above stayed #ffffff / #3b403e after the 2026-11-29 theme sheet moved the page to
// --color-bg #fafcfb / --color-text-2 #4a595e (web/harness/theme.css), so the window buttons sat on a white block on
// a light-green bar. The colours now come from theme.css itself (the last --color-bg / --color-text-2 of its `:root`
// and `:root[data-theme="dark"]` blocks, as the cascade picks them), dimmed for an open dialog by its backdrop
// (harness.css .dlg::backdrop rgba(0, 0, 0, .25)); the constants above stay as the fallback. Electron BrowserWindow
// docs: titleBarOverlay {color, symbolColor, height} and win.setTitleBarOverlay(options) to change it at run time
// (theme:set below, which the page calls when its theme changes, web/harness/js/desktop.js).
const DIM = 0.25;
let themeColors = null;
function colors() {
  if (themeColors) return themeColors;
  themeColors = { ...COLORS };
  try {
    const css = fs.readFileSync(path.join(WEB, 'harness', 'theme.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
    const last = { light: {}, dark: {} };
    for (const m of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
      const sel = m[1].trim().replace(/\s+/g, '').replace(/'/g, '"');
      const k = sel === ':root' ? 'light' : sel === ':root[data-theme="dark"]' ? 'dark' : '';
      if (!k) continue;
      for (const d of m[2].matchAll(/(--color-bg|--color-text-2)\s*:\s*([^;]+)/g)) last[k][d[1]] = d[2].trim().toLowerCase();
    }
    const hex = (v) => (/^#[0-9a-f]{6}$/.test(v || '') ? v : '');
    const dim = (h) => '#' + [1, 3, 5].map((i) => Math.round(parseInt(h.slice(i, i + 2), 16) * (1 - DIM)).toString(16).padStart(2, '0')).join('');
    for (const k of ['light', 'dark']) {
      const bg = hex(last[k]['--color-bg']), fg = hex(last[k]['--color-text-2']);
      if (!bg || !fg) continue;                       // not a plain colour: keep the fallback pair
      themeColors[k] = { color: bg, symbolColor: fg };
      themeColors[k + '-dim'] = { color: dim(bg), symbolColor: dim(fg) };
    }
  } catch { /* no theme.css: the constants */ }
  return themeColors;
}
const START_PAGE = path.join(__dirname, 'start.html');

let win = null;
let child = null;
let vm = null;
let localHarness = null;                              // local.cjs: harness + bridge on this computer
let pane = null;                                      // browser.cjs: the built-in browser (tabs in a WebContentsView)
let broker = null;                                    // browser.cjs: the agent's HTTP door to the pane and to Chrome
let browserSettings = null;
let workflows = null;                                 // workflows.cjs: recorded workflows (userData/workflows.json)
let quitting = false;                                 // set by Quit / before-quit: the window may close for real
let tray = null;
let uiBusy = false;                                   // the page's own "a run is going" (preload setBusy)
let local = '';                                       // the app's origin: the local UI server (serve.cjs), or the harness (new app)
let appPath = '/harness/';                            // the old UI's page; '/' for the new app
const WEB = app.isPackaged ? path.join(process.resourcesPath, 'web') : path.join(REPO, 'web');
const appUrl = () => local + appPath;
const userFile = (n) => path.join(app.getPath('userData'), n);
const readJson = (f, d) => { try { return JSON.parse(fs.readFileSync(f, 'utf8')); } catch { return d; } };
// dev runs only (DEV.hidden): what the tray and notices would show goes to userData/dev-trace.log instead of the screen
const trace = (...a) => { if (DEV.hidden) { try { fs.appendFileSync(userFile('dev-trace.log'), JSON.stringify(a) + '\n'); } catch { /* no folder */ } } };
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
  // SEC-15: never invoke shell: true when spawning backend processes
  child = spawn(String(b.start[0]), b.start.slice(1).map(String), { cwd: b.cwd, shell: false, windowsHide: true, stdio: 'ignore' });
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

// 2026-11-29 audit U6: folder:*, vm:*, theme:set and power:keep-awake answered any sender. Electron security checklist
// item 17 "Validate the sender of all IPC messages" (electronjs.org/docs/latest/tutorial/security#17-validate-the-sender-
// of-all-ipc-messages): "You should be validating the sender of all IPC messages by default". Same check as auth:local,
// quickask:set and app:busy below: only the main window's own webContents (a child window opened with "Open in a new
// tab" may hold agent-written HTML).
const START_FILE_URL = require('node:url').pathToFileURL(START_PAGE).href;
const fromMain = (e) => {
  if (!win || win.isDestroyed() || !e || e.sender !== win.webContents) return false;
  const f = e.senderFrame, m = win.webContents.mainFrame;
  if (f && m && (f.routingId !== m.routingId || f.processId !== m.processId)) return false;
  const u = (f && f.url) || (e.sender.getURL && e.sender.getURL()) || '';
  if (!u) return false;
  if (u === START_FILE_URL || u.startsWith(START_FILE_URL + '?')) return true;
  try { return !!local && new URL(u).origin === local; } catch { return false; }
};

ipcMain.handle('folder:pick', async (e) => {
  if (!fromMain(e)) return null;
  const r = await dialog.showOpenDialog(win, { title: 'Choose a folder for Arcnave to work in', properties: ['openDirectory', 'createDirectory'] });
  if (r.canceled || !r.filePaths.length) return null;
  const p = r.filePaths[0];
  picked.add(p); writeJson(userFile('folders.json'), [...picked]);
  return { path: p, name: path.basename(p) || p };
});

ipcMain.handle('folder:reveal', async (e, p) => {
  if (!fromMain(e) || typeof p !== 'string' || !picked.has(p)) return false;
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
  // the built-in browser's tabs (browser.cjs) are web pages in their own session with their own limits (http/https
  // only, new windows become tabs); this app-page policy would stop every link in them
  if (pane && pane.isPane(contents)) return;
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
    // 2026-11-28 audit: a PDF opened in a child window ("Open in a new tab") needs the frames of Chromium's built-in PDF
    // viewer too; same allowance as the main window's guard (reproduced there: PDFs black without it), only when the
    // viewer extension itself starts the navigation
    const PDF_EXT = 'chrome-extension://mhjfbmdgcfjbbpaeojofohoefgiehjai';
    if (u.startsWith(PDF_EXT + '/') && e.initiator && e.initiator.origin === PDF_EXT) return;
    e.preventDefault();
  });
  // children open no further windows; createWindow replaces this handler on the main window right after
  contents.setWindowOpenHandler(() => ({ action: 'deny' }));
});

ipcMain.handle('folder:exists', (e, p) => fromMain(e) && typeof p === 'string' && picked.has(p) && fs.existsSync(p));

// ARCNAVE 2026-11-07 (audit F24): the local bridge's per-launch sign-in (local.cjs), given only to the app's own page
ipcMain.handle('auth:local', (e) => {
  if (!localHarness || !localHarness.password) return null;
  // ARCNAVE 2026-11-25 (security audit SA-E1): only the main window gets the password. A page opened in a child
  // window (an agent-written .html from "Open in a new tab") has the same URL prefix. Electron security checklist,
  // item 17 "Validate the sender of all IPC messages".
  if (!fromMain(e)) return null;
  const u = (e.sender && e.sender.getURL && e.sender.getURL()) || '';
  try { if (!local || new URL(u).origin !== local) return null; } catch { return null; }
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

// E7: the page says when one of its answers is running (used when the bridge cannot be asked)
ipcMain.on('app:busy', (e, on) => { if (win && e.sender === win.webContents) uiBusy = !!on; });

// 2026-11-28 (owner: "arcnave computer use pana computer use panuthunu kaatanum"): what Claude Code does while it
// controls the screen (computer-use docs, "Stop at any time" and "Safety"): the first action of a turn shows "Claude is
// using your computer · press Esc to stop"; Esc anywhere aborts and the key press is consumed; a second notice when it
// is done; its own window is excluded from screenshots. Here: a Windows notification, a global Esc while it runs that
// tells the page to stop the answer, and setContentProtection (Electron: SetWindowDisplayAffinity
// WDA_EXCLUDEFROMCAPTURE on Windows) so the agent's screenshots do not show Arcnave's own window.
// 2026-11-29 (owner: "computer use panuchu but app ku return aagala ... app screen la using computer nu soluthu no
// animation"): the agent brought Settings to the front, so the "using your computer" bar inside Arcnave's window was
// covered, and when the answer ended Arcnave stayed behind. Claude Code computer use docs ("Apps are hidden while Claude
// works"): "Your terminal window stays visible and is excluded from screenshots, so you can watch the session" and "When
// Claude finishes the turn, hidden apps are restored"; "Stop at any time": "Claude stops ... and returns control to
// you". Here: while it runs, a small always-on-top pill (pulsing, the current action, Esc to stop, Stop) that never takes
// focus and is left out of screenshots (setContentProtection), and at the end Arcnave's window comes back to the front
// if it was open when computer use started (not when the user had sent it to the tray).
// 2026-11-29 (owner, with a screenshot of Claude desktop during computer use: "computer use panum pothu screen ipadi
// aairanum"): Claude's window does not stay full size behind the apps it drives; it becomes a narrow panel docked on
// the right edge of the screen, kept on top, with the chat (its steps and task list) and a "Claude is using your
// computer · Stop" bar at the bottom, and the rest of the screen is left to the agent. Claude Code computer use docs:
// "Your terminal window stays visible and is excluded from screenshots, so you can watch the session"; "When Claude
// finishes the turn, hidden apps are restored". Here: a window that was open is docked the same way (always on top,
// left out of the agent's screenshots by setContentProtection, never stealing focus from the app being driven) and
// put back where it was (size, place, maximized) when the turn ends; the page gets 'computer:dock' to switch to its
// compact layout. A window the user had sent to the tray stays hidden and the top pill is shown instead.
let computerActive = false;
let cuPill = null;
let cuReturn = false;
let cuDocked = null;                                  // { bounds, maximized } of the window before it was docked
function cuDockRect() {
  const { screen } = require('electron');
  const wa = screen.getDisplayMatching(win.getBounds()).workArea;
  const w = Math.round(Math.min(560, Math.max(420, wa.width * 0.3)));
  return { x: wa.x + wa.width - w - 8, y: wa.y + 8, width: w, height: wa.height - 16 };
}
function cuDock(on) {
  if (!win || win.isDestroyed()) return;
  try {
    if (on) {
      if (cuDocked) return;
      cuDocked = { bounds: win.getNormalBounds ? win.getNormalBounds() : win.getBounds(), maximized: win.isMaximized() };
      if (win.isFullScreen()) win.setFullScreen(false);
      if (win.isMaximized()) win.unmaximize();
      if (win.isMinimized()) win.restore();
      win.setMinimumSize(380, 480);
      win.setBounds(cuDockRect(), true);
      win.setAlwaysOnTop(true, 'floating');
      win.showInactive();
    } else {
      if (!cuDocked) return;
      const prev = cuDocked; cuDocked = null;
      win.setAlwaysOnTop(false);
      win.setMinimumSize(720, 520);
      win.setBounds(prev.bounds, true);
      if (prev.maximized) win.maximize();
    }
    win.webContents.send('computer:dock', on);
  } catch (er) { trace('computer-dock-error', String(er && er.message || er)); }
  trace('computer-dock', on);
}
function computerUseActive(on) {
  if (on === computerActive || !win || win.isDestroyed()) return;
  computerActive = on;
  try { win.setContentProtection(on); } catch { /* older Windows */ }
  if (on) {
    cuReturn = win.isVisible() && !win.isMinimized();
    try {
      globalShortcut.register('Escape', () => { if (win && !win.isDestroyed()) win.webContents.send('computer:stop'); computerUseActive(false); });
    } catch { /* taken by another app: the in-app Stop still works */ }
    if (cuReturn && !DEV.hidden) cuDock(true); else showCuPill();
    notify('Arcnave is using your computer', 'Press Esc to stop.');
  } else {
    try { globalShortcut.unregister('Escape'); } catch { /* not registered */ }
    hideCuPill();
    cuDock(false);
    if (cuReturn) bringBack();
    notify('Arcnave is done using your computer', 'You have the screen back.');
  }
  trace('computer', on);
}
ipcMain.on('computer:active', (e, on) => { if (win && e.sender === win.webContents) computerUseActive(!!on); });
ipcMain.on('computer:action', (e, title) => {
  if (!win || e.sender !== win.webContents || !cuPill || cuPill.isDestroyed()) return;
  const t = String(title || '').slice(0, 120);
  trace('computer-action', t);
  cuPill.webContents.executeJavaScript(`window.setAct && window.setAct(${JSON.stringify(t)})`).catch(() => {});
});

// Electron BrowserWindow docs: moveTop() "moves window to top (z-order) regardless of focus"; Windows may refuse focus
// to a background app (foreground lock), so the window is first put on top for a moment, the usual Electron pattern
function bringBack() {
  if (!win || win.isDestroyed()) return;
  if (win.isMinimized()) win.restore();
  win.show();
  try { win.setAlwaysOnTop(true); win.moveTop(); } catch { /* older Electron */ }
  win.focus();
  setTimeout(() => { try { if (!win.isDestroyed()) win.setAlwaysOnTop(false); } catch { /* closed */ } }, 300);
  trace('computer-return');
}

const CU_PILL_W = 460, CU_PILL_H = 56;
const CU_PILL_HTML = `<!doctype html><meta charset="utf-8"><title>cu</title>
<style>
html,body{margin:0;height:100%;background:transparent;overflow:hidden;font:600 13px "Segoe UI",system-ui,sans-serif;user-select:none}
.p{position:absolute;inset:6px;display:flex;align-items:center;gap:9px;padding:0 6px 0 14px;border-radius:99px;color:#fff;
 background:#9e1f15;box-shadow:0 4px 18px rgba(0,0,0,.28);overflow:hidden;animation:in .26s cubic-bezier(.2,.8,.2,1) both}
.p::before{content:"";position:absolute;inset:0;border-radius:inherit;pointer-events:none;
 background:linear-gradient(100deg,transparent 30%,rgba(255,255,255,.22) 50%,transparent 70%);background-size:250% 100%;animation:sweep 2.4s linear infinite}
.p::after{content:"";position:absolute;inset:0;border-radius:inherit;pointer-events:none;box-shadow:inset 0 0 0 2px rgba(255,255,255,.5);animation:ring 1.6s ease-in-out infinite}
.d{flex:none;width:9px;height:9px;border-radius:50%;background:#fff;box-shadow:0 0 0 0 rgba(255,255,255,.7);animation:pulse 1.4s ease-out infinite}
.t{white-space:nowrap}.a{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-weight:400;opacity:.88}
.h{flex:none;font-weight:400;opacity:.75;white-space:nowrap}
button{flex:none;position:relative;z-index:1;height:30px;padding:0 14px;border:0;border-radius:99px;font:inherit;color:#9e1f15;background:#fff;cursor:pointer}
button:hover{background:#ffe9e7}
@keyframes in{from{opacity:0;transform:translateY(-10px)}}
@keyframes sweep{from{background-position:150% 0}to{background-position:-100% 0}}
@keyframes ring{50%{opacity:.15}}
@keyframes pulse{70%{box-shadow:0 0 0 8px rgba(255,255,255,0)}100%{box-shadow:0 0 0 0 rgba(255,255,255,0)}}
@media (prefers-reduced-motion:reduce){.p,.p::before,.p::after,.d{animation:none}}
</style>
<div class="p" role="status"><span class="d"></span><span class="t">Arcnave is using your computer</span><span class="a" id="a"></span>
<span class="h">Esc to stop</span><button type="button" id="s">Stop</button></div>
<script>window.setAct=function(t){document.getElementById('a').textContent=t?'\\u00b7 '+t:''};
document.getElementById('s').onclick=function(){document.title='stop'};</script>`;

function showCuPill() {
  if (DEV.hidden) { trace('computer-pill', true); return; }       // test runs stay off screen
  if (cuPill && !cuPill.isDestroyed()) return;
  const { screen } = require('electron');
  const wa = screen.getDisplayNearestPoint(screen.getCursorScreenPoint()).workArea;
  cuPill = new BrowserWindow({
    width: CU_PILL_W, height: CU_PILL_H, x: Math.round(wa.x + (wa.width - CU_PILL_W) / 2), y: wa.y + 8,
    frame: false, transparent: true, resizable: false, movable: false, minimizable: false, maximizable: false,
    fullscreenable: false, skipTaskbar: true, focusable: false, alwaysOnTop: true, hasShadow: false, show: false,
    webPreferences: { sandbox: true, contextIsolation: true, nodeIntegration: false, javascript: true },
  });
  try { cuPill.setAlwaysOnTop(true, 'screen-saver'); cuPill.setContentProtection(true); } catch { /* older Windows */ }
  cuPill.webContents.on('will-navigate', (e) => e.preventDefault());
  cuPill.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
  cuPill.webContents.on('page-title-updated', (e, t) => {
    if (t !== 'stop') return;
    if (win && !win.isDestroyed()) win.webContents.send('computer:stop');
    computerUseActive(false);
  });
  cuPill.once('ready-to-show', () => { if (cuPill && !cuPill.isDestroyed()) cuPill.showInactive(); });
  cuPill.on('closed', () => { cuPill = null; });
  cuPill.loadURL('data:text/html;charset=utf-8,' + encodeURIComponent(CU_PILL_HTML));
}
function hideCuPill() {
  trace('computer-pill', false);
  if (cuPill && !cuPill.isDestroyed()) cuPill.destroy();
  cuPill = null;
}

// Settings > General > Keep computer awake: the system does not sleep while the app is open (the screen may)
let awake = -1;
let lastTheme = '';
ipcMain.on('power:keep-awake', (e, on) => {
  if (!fromMain(e)) return;                                   // audit U6 (Electron security checklist 17)
  if (on && awake < 0) awake = powerSaveBlocker.start('prevent-app-suspension');
  if (!on && awake >= 0) { powerSaveBlocker.stop(awake); awake = -1; }
});
ipcMain.on('theme:set', (e, t, pref) => {
  if (!fromMain(e)) return;                                   // audit U6 (Electron security checklist 17)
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
  const c = colors()[t] || colors().light;                      // audit T11: theme.css colours
  try { win.setTitleBarOverlay({ ...c, height: BAR_H }); } catch { /* not supported */ }
});

/* ------------------------------------------------------------------ VM switch */
// audit U6 (Electron security checklist 17): the start page (file://) and the app page both live in the main window
ipcMain.handle('vm:status', async (e) => (fromMain(e) && vm ? vm.status() : { state: 'none' }));
ipcMain.handle('vm:start', async (e) => (fromMain(e) && vm ? vm.start() : { state: 'none' }));
ipcMain.handle('vm:stop', async (e, mode) => {
  if (!fromMain(e) || !vm) return { state: 'none' };
  if (mode === 'vm') {
    const r = await dialog.showMessageBox(win, {
      type: 'warning', buttons: ['Stop the VM', 'Cancel'], defaultId: 1, cancelId: 1, title: 'Stop the VM?',
      message: 'Stop the VM?', detail: 'Other sessions may be using it (training, tests). Stopped VMs cost nothing; starting again takes a few minutes.',
    });
    if (r.response !== 0) return vm.state;
  }
  return vm.stop(mode === 'vm' ? 'vm' : 'tunnel');
});

/* ------------------------------------------------------------------ built-in browser (browser.cjs)
   E1/E2: the page reserves a right-side panel and sends its rect; the tabs are WebContentsViews on top of it.
   Only the main window may drive it (Electron security checklist 17, as auth:local). */
const mainOnly = (fn) => (e, ...a) => (win && e.sender === win.webContents && pane ? fn(...a) : null);
ipcMain.handle('browser:show', mainOnly((b) => pane.show(b)));
ipcMain.handle('browser:hide', mainOnly(() => pane.hide()));
ipcMain.handle('browser:navigate', mainOnly((u) => pane.navigate(u)));
ipcMain.handle('browser:back', mainOnly(() => pane.back()));
ipcMain.handle('browser:forward', mainOnly(() => pane.forward()));
ipcMain.handle('browser:reload', mainOnly(() => pane.reload()));
ipcMain.handle('browser:stop', mainOnly(() => pane.stop()));
ipcMain.handle('browser:state', mainOnly(() => pane.state()));
ipcMain.handle('browser:new-tab', mainOnly((u) => pane.openTab(u)));
ipcMain.handle('browser:select-tab', mainOnly((id) => pane.userSelect(Number(id))));
ipcMain.handle('browser:close-tab', mainOnly((id) => pane.close(Number(id))));
// Take over: the user stops the agent in the browser (ha-16607400:33 "stop the task if something looks off")
ipcMain.handle('browser:take-over', mainOnly((on) => { pane.takenOver = !!on; pane.emit(); return pane.takenOver; }));
ipcMain.handle('browser:clear-data', mainOnly(() => pane.clearData()));
// settings: Open links in (E5), Preferred browser (ha-16607400:21-27), approved sites (ha-12902446:37-41)
ipcMain.handle('browser:get-settings', mainOnly(() => browserSettings.public()));
ipcMain.handle('browser:set-settings', mainOnly((p) => browserSettings.set(p)));
ipcMain.handle('browser:sites', mainOnly(() => browserSettings.list()));
ipcMain.handle('browser:revoke-site', mainOnly((site) => { browserSettings.revoke(String(site || '')); return browserSettings.list(); }));
// E6: what the Chrome extension's popup needs to pair (the extension's own token, not the agent's)
ipcMain.handle('browser:pairing', mainOnly(() => (broker ? broker.pairing() : null)));
// W2 record a workflow (Claude in Chrome, ha-12012173:85-91: Record, do the steps, Stop, save; shortcuts can be
// renamed or deleted :107-112). The recording lives in browser.cjs Pane, the saved ones in workflows.cjs.
ipcMain.handle('browser:record-start', mainOnly(() => pane.recordStart()));
ipcMain.handle('browser:record-stop', mainOnly(() => pane.recordStop()));
ipcMain.handle('browser:record-save', mainOnly((name) => pane.recordSave(String(name || ''))));
ipcMain.handle('browser:record-discard', mainOnly(() => pane.recordDiscard()));
ipcMain.handle('browser:workflows', mainOnly(() => (workflows ? workflows.list() : [])));
ipcMain.handle('browser:workflow', mainOnly((id) => (workflows ? workflows.get(String(id || '')) : null)));
ipcMain.handle('browser:workflow-delete', mainOnly((id) => (workflows ? workflows.remove(String(id || '')) : false)));
ipcMain.handle('browser:workflow-rename', mainOnly((id, name) => (workflows ? workflows.rename(String(id || ''), String(name || '')) : null)));

/* ------------------------------------------------------------------ W1 copy a visual as an image (capture.cjs)
   Only the main window's own page (its top frame, on the app's origin) may photograph the window: a sandboxed visual
   has no preload, and a frame of another origin is refused here too (Electron security checklist 17, validate the
   sender of every IPC message). */
function ownPage(e) {
  if (!win || win.isDestroyed() || e.sender !== win.webContents) return false;
  const f = e.senderFrame, m = win.webContents.mainFrame;
  if (!f || !m || f.routingId !== m.routingId || f.processId !== m.processId) return false;
  try { return !!local && new URL(f.url).origin === local; } catch { return false; }
}
const capRect = (r) => (r && typeof r === 'object' ? { x: +r.x, y: +r.y, width: +r.width, height: +r.height } : null);
ipcMain.handle('capture:clipboard', async (e, rect) => {
  if (!ownPage(e)) return { ok: false, error: 'not allowed' };
  try {
    const c = await captureRect(win, capRect(rect));
    await copyImage(c.image);
    return { ok: true, width: c.width, height: c.height };
  } catch (err) { return { ok: false, error: String(err.message || err) }; }
});
ipcMain.handle('capture:png', async (e, rect) => {
  if (!ownPage(e)) return { ok: false, error: 'not allowed' };
  try {
    const c = await captureRect(win, capRect(rect));
    return { ok: true, dataUrl: c.image.toDataURL(), width: c.width, height: c.height };
  } catch (err) { return { ok: false, error: String(err.message || err) }; }
});

/** E5: a web link the user clicked in the app opens in the pane or in the system browser (Settings: Open links in). */
function openLink(url) {
  if (browserSettings && browserSettings.v.openLinksIn === 'pane' && pane) {
    pane.reveal().then(() => pane.newTab(url, true));
    return;
  }
  shell.openExternal(url);
}

function startBrowser(b) {
  browserSettings = new Settings(userFile('browser.json'));
  // the page hears about a workflow the Chrome extension saved (or a rename / delete) at once
  workflows = new Workflows(userFile('workflows.json'), (list) => { if (win && !win.isDestroyed()) { try { win.webContents.send('browser:workflows', list); } catch { /* page gone */ } } });
  pane = new Pane({ getWin: () => win, barH: BAR_H, settings: browserSettings, workflows });
  // the broker file sits in the harness's data folder (ARCNAVE_DATA_DIR), where the harness looks for it; without the
  // local harness, in the app's own folder
  const file = b.local ? path.join(Local.dataDir(b.local), 'harness', 'browser-broker.json') : userFile('browser-broker.json');
  broker = new Broker({ pane, settings: browserSettings, file, getWin: () => win, workflows,
    port: DEV.brokerPort !== undefined ? Number(DEV.brokerPort) : undefined });
  return broker.start().catch(() => null);
}

/* ------------------------------------------------------------------ keep working in the background (E7)
   Closing the window while an answer is still running hides it to the tray instead of quitting, and a notice says
   so; when the run ends, a second notice. Nothing running: the window closes as before. Sources: Claude "Step away
   while Claude works ... tasks that use files or apps on your computer need Claude Desktop open" (ha-16761823:10,
   ha-13345190:17); the done / needs-input notice (ha-13345190:28). Electron Tray + Notification (main process). */
async function runningNow() {
  if (!win || win.isDestroyed()) return false;
  // the bridge knows (GET /api/threads, "running"); the page's session cookie is in this window's session and the
  // app's UI server proxies /api to the bridge, so the same request works for the local bridge and the VM bridge
  if (local && !(localHarness && localHarness.ui === 'new')) {
    try {
      const [c] = await win.webContents.session.cookies.get({ url: local, name: 'arc_session' });
      if (c) {
        // Node's http, not net.fetch: Chromium's fetch drops a hand-set Cookie header (a forbidden header name)
        const rows = await new Promise((resolve) => {
          const rq = require('node:http').get(local + '/api/threads', { headers: { Cookie: 'arc_session=' + c.value }, timeout: 3000 }, (r) => {
            let t = ''; r.on('data', (d) => { t += d; });
            r.on('end', () => { try { resolve(r.statusCode === 200 ? JSON.parse(t).threads || [] : null); } catch { resolve(null); } });
          });
          rq.on('timeout', () => rq.destroy());
          rq.on('error', () => resolve(null));
        });
        if (rows) return rows.some((t) => t.running) || uiBusy;
      }
    } catch { /* bridge not answering: the page's word */ }
  }
  return uiBusy;
}

function trayIcon() {
  for (const f of [path.join(__dirname, 'build', 'icon.png'), path.join(__dirname, 'assets', 'icon.png')]) {
    const i = nativeImage.createFromPath(f);
    if (!i.isEmpty()) return i.resize({ width: 16, height: 16, quality: 'best' });
  }
  return nativeImage.createEmpty();
}

function openFromTray() {
  if (!win || win.isDestroyed()) return;
  win.show(); if (win.isMinimized()) win.restore(); win.focus();
  if (tray) { tray.destroy(); tray = null; }
}

function notify(title, body) {
  trace('notify', title);
  if (DEV.hidden || !Notification.isSupported()) return;
  const n = new Notification({ title, body });
  n.on('click', openFromTray);
  n.show();
}

function toTray() {
  win.hide();
  trace('tray');
  if (!tray && !DEV.hidden) {
    const icon = trayIcon();
    tray = new Tray(icon);
    // no PNG next to the app (the installer may leave build/ out): the exe's own icon
    if (icon.isEmpty()) app.getFileIcon(process.execPath, { size: 'small' }).then((i) => { if (tray) tray.setImage(i); }, () => {});
    tray.setToolTip('Arcnave is still working');
    tray.setContextMenu(Menu.buildFromTemplate([
      { label: 'Open Arcnave', click: openFromTray },
      { type: 'separator' },
      { label: 'Quit', click: () => { quitting = true; app.quit(); } },
    ]));
    tray.on('click', openFromTray);
  }
  notify('Arcnave is still working', 'It will notify you when done.');
  const t = setInterval(async () => {
    if (!win || win.isDestroyed() || quitting) return clearInterval(t);
    if (win.isVisible()) return clearInterval(t);                 // the user opened it again: the page shows the end
    if (await runningNow()) return;
    clearInterval(t);
    if (tray) tray.setToolTip('Arcnave: done');
    notify('Arcnave finished', 'Your task is done. Click to open it.');
  }, 4000);
}

/* ------------------------------------------------------------------ permissions of the app's own page (E8)
   Microphone (voice dictation) for the main window's own page only; notifications and copy as before; full screen
   and pointer lock for the main window's frames; everything else is refused. Electron security checklist 5 and
   session.setPermissionRequestHandler / setPermissionCheckHandler docs (the check handler drives
   Notification.permission and enumerateDevices, so it must agree with the request handler). */
function appPermission(wc, perm, url, media, mainFrame) {
  const own = (() => { try { return !!local && new URL(url).origin === local; } catch { return false; } })();
  const mainWin = !!win && !win.isDestroyed() && wc === win.webContents;
  if (perm === 'media') return mainWin && own && mainFrame !== false && media.length > 0 && media.every((m) => m === 'audio' || m === 'unknown');
  if (['notifications', 'clipboard-sanitized-write', 'clipboard-read', 'persistent-storage'].includes(perm)) return own;
  if (perm === 'fullscreen' || perm === 'pointerLock') return mainWin;
  return false;
}
function appPermissions() {
  const s = session.defaultSession;
  s.setPermissionRequestHandler((wc, perm, cb, d) => cb(appPermission(wc, perm, (d && (d.requestingUrl || d.securityOrigin)) || (wc && wc.getURL()) || '',
    (d && d.mediaTypes) || [], d ? d.isMainFrame : true)));
  s.setPermissionCheckHandler((wc, perm, origin, d) => appPermission(wc, perm, (d && d.requestingUrl) || origin || '',
    perm === 'media' ? [(d && d.mediaType) || 'unknown'] : [], d ? d.isMainFrame : true));
}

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
  local = (await serve(WEB, new URL(b.url).origin, DEV.uiPort || undefined)).origin;
  await startBrowser(b);                              // before the harness starts, so its broker file is there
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
  const first = pond ? COLORS[dark ? 'pond-dark' : 'pond-light'] : colors()[dark ? 'dark' : 'light'];   // audit T11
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
    // 2026-11-29 audit X8: the app version for the page's About dialog (preload.cjs arcnaveDesktop.version). Electron
    // webPreferences.additionalArguments: "appended to process.argv in the renderer process ... Useful for passing
    // small bits of data down to renderer process preload scripts" (the sandboxed preload has no app module).
    webPreferences: { preload: path.join(__dirname, 'preload.cjs'), contextIsolation: true, sandbox: true, nodeIntegration: false, spellcheck: true,
      backgroundThrottling: false, additionalArguments: ['--arcnave-version=' + app.getVersion()] },
  });
  // BrowserWindow.maximize() also shows the window, so the first frame the user sees is already full size
  win.once('ready-to-show', () => {
    if (DEV.hidden) { trace('hwnd', win.getNativeWindowHandle().readBigUInt64LE(0).toString()); return; }   // test runs stay off screen
    if (startMaximized) win.maximize(); win.show();
  });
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
    if (cuDocked) return;              // docked for computer use (cuDock): the user's own size is the one kept
    writeJson(userFile('window.json'), { ...win.getNormalBounds(), maximized: win.isMaximized() });
  };
  win.on('resize', save); win.on('move', save); win.on('maximize', save); win.on('unmaximize', save);
  // E7: closing while an answer runs hides to the tray (see toTray). The check is async, so the close is held first.
  let closeOk = false;
  win.on('close', (e) => {
    trace('close', { quitting, closeOk });
    if (quitting || closeOk) return;
    e.preventDefault();
    runningNow().then((busy) => {
      if (!win || win.isDestroyed()) return;
      if (busy && !quitting) { toTray(); return; }
      closeOk = true; win.close();
    }, () => { closeOk = true; win.close(); });
  });
  win.on('session-end', () => { quitting = true; });          // Windows sign-out / shutdown: never hold it

  // SEC-29: restrict main-window navigation strictly to the local app origin or bundled start.html
  const allowed = (url) => {
    if (url === START_FILE_URL || url.startsWith(START_FILE_URL + '?')) return true;
    try { return !!local && new URL(url).origin === local; } catch { return false; }
  };
  // stay on the backend's origin; http(s) links the user clicks open in the system browser
  win.webContents.on('will-navigate', (e, url) => {
    if (allowed(url)) return;
    e.preventDefault();
    if (/^https?:/.test(url)) openLink(url);                     // E5: pane or system browser
  });
  // ARCNAVE 2026-11-04: subframes. will-navigate covers only the main frame, so a model-written interactive picture
  // (web/js/sandbox.js, sandboxed srcdoc iframe) could load any website into itself (reproduced: location.href to
  // example.com loaded; its CSP blocks fetch, not its own navigation). Electron security checklist, "Limit navigation":
  // a sandboxed (opaque-origin) frame may only load its srcdoc; other subframes (the PDF preview) only the backend.
  win.webContents.on('will-frame-navigate', (e) => {
    if (e.isMainFrame) return;                                    // will-navigate above handles the main frame
    const u = e.url || '';
    if (u === 'about:srcdoc' || u === 'about:blank') return;
    // 2026-11-28: the PDF preview went black (toolbar only). Chromium's built-in PDF viewer, which Electron ships as the
    // component extension mhjfbmdgcfjbbpaeojofohoefgiehjai, loads each PDF into frames of its own; this guard blocked
    // them (reproduced in Electron 44 with this handler: 3/3 PDFs black, all 3 shown without it). Allowed only when
    // the PDF viewer itself starts that navigation; a page still cannot send a frame to any other address.
    const PDF_EXT = 'chrome-extension://mhjfbmdgcfjbbpaeojofohoefgiehjai';
    if (u.startsWith(PDF_EXT + '/') && e.initiator && e.initiator.origin === PDF_EXT) return;
    const opaque = (e.frame && e.frame.origin === 'null') || (e.initiator && e.initiator.origin === 'null');
    let same = false;
    // 2026-11-28 audit: the Office "As it looks" preview is a blob: PDF the app page made; a blob URL's origin is the
    // origin of the page that created it (URL standard / MDN URL.origin: blob:http://x/... -> http://x), so an app-made
    // blob counts as same-origin, and one made by an opaque sandboxed frame (origin "null") does not
    try { same = (/^https?:/.test(u) || u.startsWith('blob:')) && new URL(u).origin === local; } catch { /* bad URL: blocked */ }
    if (same && !opaque) return;
    e.preventDefault();
  });
  win.webContents.setWindowOpenHandler(({ url }) => {
    try {
      if (/^https?:/.test(url) && new URL(url).origin === local) return { action: 'allow' };   // file previews from the backend
    } catch { return { action: 'deny' }; }
    if (/^https?:/.test(url)) openLink(url);                     // E5: pane or system browser
    return { action: 'deny' };
  });

  if (b.local) {
    win.loadURL(splash(first.color));
    // audit H4: a sidecar that restarted or gave up is told to the page (preload onLocalState) and logged by local.cjs
    localHarness = new Local(b.local, { onState: (s) => {
      trace('sidecar', s);
      if (win && !win.isDestroyed()) { try { win.webContents.send('local:state', s); } catch { /* page gone */ } }
    } });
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
  const dir = path.join(l.root || defaultRoot(), 'tools', 'vendor', 'three');
  if (!fs.existsSync(dir)) return;
  const PRE = { 'cdn.jsdelivr.net': '/npm/three@', 'unpkg.com': '/three@' };
  const TYPES = { '.js': 'text/javascript', '.mjs': 'text/javascript', '.json': 'application/json', '.wasm': 'application/wasm',
    '.png': 'image/png', '.jpg': 'image/jpeg', '.hdr': 'application/octet-stream', '.glb': 'model/gltf-binary', '.ttf': 'font/ttf' };
  protocol.handle('https', async (req) => {
    try {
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
    } catch { /* malformed URL: fall through */ }
    return net.fetch(req, { bypassCustomProtocolHandlers: true });
  });
}

/* ------------------------------------------------------------------ crashed processes (2026-11-29 audit CR)
   Electron crash-reporting tutorial, "Reacting to crashes at runtime" (electronjs.org/docs/latest/tutorial/
   crash-reporting): listen for render-process-gone and child-process-gone in the main process, log reason and exit
   code, skip clean-exit, reload the window while a counter is at most 3 and lower the counter 60 s after each crash
   ("don't retry forever"). The log is userData/crash.log; the dumps are in app.getPath('crashDumps') (crashReporter at
   the top). Only the main window is reloaded: the built-in browser's tabs (browser.cjs) and child windows are logged. */
function logGone(kind, d) {
  try { fs.appendFileSync(userFile('crash.log'), JSON.stringify({ at: new Date().toISOString(), kind, ...d }) + '\n'); } catch { /* no folder */ }
  trace('gone', kind, d);
}
const pageOf = (wc) => { try { const u = new URL(wc.getURL()); return u.protocol === 'data:' ? 'data:' : u.origin + u.pathname; } catch { return ''; } };
let rendererCrashes = 0;
app.on('render-process-gone', (_e, contents, d) => {
  const main = !!win && !win.isDestroyed() && contents === win.webContents;
  logGone('renderer', { reason: d.reason, exitCode: d.exitCode, main, page: pageOf(contents) });
  if (d.reason === 'clean-exit' || !main) return;
  rendererCrashes += 1;
  setTimeout(() => { rendererCrashes = Math.max(0, rendererCrashes - 1); }, 60000);
  if (rendererCrashes <= 3) contents.reload();
  else logGone('renderer', { gaveUp: true, crashes: rendererCrashes });
});
app.on('child-process-gone', (_e, d) => {
  if (d.reason === 'clean-exit') return;
  logGone('child', { type: d.type, reason: d.reason, exitCode: d.exitCode, name: d.name, serviceName: d.serviceName });
});

app.setName('Arcnave');
if (!app.requestSingleInstanceLock()) app.quit();
else {
  for (const p of readJson(path.join(app.getPath('userData'), 'folders.json'), [])) picked.add(p);
  app.on('second-instance', () => { if (win) { if (win.isMinimized()) win.restore(); win.show(); win.focus(); if (tray) { tray.destroy(); tray = null; } } });
  app.whenReady().then(() => {
    // Windows shows a toast from the renderer's Notification API only for an app with an AppUserModelID (Electron
    // notifications docs); it must match the installer's appId (package.json "in.arcnave.desktop")
    if (process.platform === 'win32') app.setAppUserModelId('in.arcnave.desktop');
    if (process.platform !== 'darwin') Menu.setApplicationMenu(null);
    powerMonitor.on('resume', () => { if (vm) vm.wake(); });   // after sleep the tunnel is usually dead
    vendorThree();
    appPermissions();
    createWindow();
  });
  // closing the app closes the tunnel only; the VM keeps running (it is shared)
  const quit = () => { try { globalShortcut.unregisterAll(); } catch (e) {} if (broker) broker.stop(); stopBackend(); if (localHarness) localHarness.stop(); if (vm) vm.dispose(); };
  app.on('window-all-closed', () => { quit(); app.quit(); });
  app.on('before-quit', () => { quitting = true; quit(); });
}
