// The only bridge between the page and the desktop process. The UI checks for window.arcnaveDesktop and falls back to
// browser behaviour when it is missing, so the same web/harness files serve both the browser and the app.
'use strict';
const { contextBridge, ipcRenderer } = require('electron');

// 2026-11-29 audit X8: the app version (main.cjs app.getVersion(), passed with webPreferences.additionalArguments,
// Electron's documented way to hand small data to a sandboxed preload); a plain string, '' when it is missing
const ARG = '--arcnave-version=';
const VERSION = ((process.argv || []).find((a) => typeof a === 'string' && a.startsWith(ARG)) || '').slice(ARG.length);

contextBridge.exposeInMainWorld('arcnaveDesktop', {
  platform: process.platform,
  version: VERSION,                                               // e.g. '0.1.0' (package.json "version")
  // 2026-11-29 audit H4: the harness, bridge or model adapter stopped and was restarted, or stopped too often and was
  // left off: s = {name: 'harness'|'bridge'|'adapter', state: 'restarted'|'failed', code, signal}
  onLocalState: (cb) => { const f = (_e, s) => cb(s); ipcRenderer.on('local:state', f); return () => ipcRenderer.removeListener('local:state', f); },
  pickFolder: () => ipcRenderer.invoke('folder:pick'),            // -> {path, name} | null
  revealFolder: (p) => ipcRenderer.invoke('folder:reveal', p),    // only folders picked above
  folderExists: (p) => ipcRenderer.invoke('folder:exists', p),
  setTheme: (t, pref) => ipcRenderer.send('theme:set', t, pref),  // title bar buttons follow the app theme; pref = light|dark|system
  setKeepAwake: (on) => ipcRenderer.send('power:keep-awake', !!on), // Settings > General > Keep computer awake
  localLogin: () => ipcRenderer.invoke('auth:local'),              // {login, password} of the local bridge, else null
  // 2026-11-25 premium phase 5: quick-ask global shortcut (Ctrl+Alt+Space) and taskbar flash when an answer is ready
  setQuickAsk: (on) => ipcRenderer.invoke('quickask:set', !!on),   // -> true when the shortcut is registered (or turned off)
  onQuickAsk: (cb) => { const f = () => cb(); ipcRenderer.on('quickask:open', f); return () => ipcRenderer.removeListener('quickask:open', f); },
  attention: () => ipcRenderer.send('win:attention'),
  // 2026-11-28 E7: the page says whether one of its answers is still running, so closing the window hides it to the
  // tray instead of quitting (main.cjs runningNow asks the bridge first; this is the fallback)
  setBusy: (on) => ipcRenderer.send('app:busy', !!on),
  // 2026-11-28: computer use is on screen (Claude Code computer use: "Claude is using your computer · press Esc to
  // stop", Esc anywhere stops it, a second notice when done, its own window left out of screenshots)
  computerUse: {
    start: () => ipcRenderer.send('computer:active', true),
    end: () => ipcRenderer.send('computer:active', false),
    // 2026-11-29: the current action, shown on the always-on-top pill (main.cjs showCuPill)
    action: (title) => ipcRenderer.send('computer:action', String(title || '')),
    onStop: (cb) => { const f = () => cb(); ipcRenderer.on('computer:stop', f); return () => ipcRenderer.removeListener('computer:stop', f); },
    // 2026-11-29: the window is docked on the right while the agent uses the screen (main.cjs cuDock); true / false
    onDock: (cb) => { const f = (_e, on) => cb(!!on); ipcRenderer.on('computer:dock', f); return () => ipcRenderer.removeListener('computer:dock', f); },
  },
  // 2026-11-28 E1/E5/E6: the built-in browser (main.cjs + browser.cjs). The page reserves a panel and sends its rect
  // (CSS px of this window) with show(); the native view is drawn there. state = {visible, url, title, loading,
  // canGoBack, canGoForward, activeId, tabs: [{id, url, title, loading, active}], agentActive, takenOver, chromeConnected}
  browser: {
    show: (rect) => ipcRenderer.invoke('browser:show', rect && { x: +rect.x, y: +rect.y, width: +rect.width, height: +rect.height }),
    hide: () => ipcRenderer.invoke('browser:hide'),
    navigate: (url) => ipcRenderer.invoke('browser:navigate', String(url || '')),
    back: () => ipcRenderer.invoke('browser:back'),
    forward: () => ipcRenderer.invoke('browser:forward'),
    reload: () => ipcRenderer.invoke('browser:reload'),
    stop: () => ipcRenderer.invoke('browser:stop'),
    state: () => ipcRenderer.invoke('browser:state'),
    tabs: () => ipcRenderer.invoke('browser:state').then((s) => (s ? s.tabs : [])),
    newTab: (url) => ipcRenderer.invoke('browser:new-tab', url ? String(url) : ''),   // -> tab id
    selectTab: (id) => ipcRenderer.invoke('browser:select-tab', Number(id)),
    closeTab: (id) => ipcRenderer.invoke('browser:close-tab', Number(id)),
    takeOver: (on) => ipcRenderer.invoke('browser:take-over', !!on),               // true = the agent may not act
    clearData: () => ipcRenderer.invoke('browser:clear-data'),                     // sign out of every site in the pane
    // {openLinksIn: 'system'|'pane', preferredBrowser: 'pane'|'chrome', searchUrl}
    getSettings: () => ipcRenderer.invoke('browser:get-settings'),
    setSettings: (p) => ipcRenderer.invoke('browser:set-settings', p && typeof p === 'object' ? { ...p } : {}),
    sites: () => ipcRenderer.invoke('browser:sites'),                              // [{site, at, target}] "Always allow"
    revokeSite: (site) => ipcRenderer.invoke('browser:revoke-site', String(site || '')),
    pairingInfo: () => ipcRenderer.invoke('browser:pairing'),                      // {url, token, connected} for the Chrome extension
    onState: (cb) => { const f = (_e, s) => cb(s); ipcRenderer.on('browser:state', f); return () => ipcRenderer.removeListener('browser:state', f); },
    // the agent (or a link, Open links in = pane) needs the panel: open it and call show(rect)
    onReveal: (cb) => { const f = () => cb(); ipcRenderer.on('browser:reveal', f); return () => ipcRenderer.removeListener('browser:reveal', f); },
    // W2 record a workflow (Claude in Chrome "Record a workflow"): Record -> the user's clicks, typing (never secrets),
    // keys and page changes in the pane become steps; Stop; Save with a name. state.recording = {on, stopped, steps}.
    recordStart: () => ipcRenderer.invoke('browser:record-start'),                 // -> {on, stopped, steps}
    recordStop: () => ipcRenderer.invoke('browser:record-stop'),                   // -> {on: false, stopped: true, steps}
    recordSave: (name) => ipcRenderer.invoke('browser:record-save', String(name || '')),   // -> {ok, workflow} | {ok: false, error}
    recordDiscard: () => ipcRenderer.invoke('browser:record-discard'),
    // saved workflows (pane and Chrome): [{id, name, created, source: 'pane'|'chrome', steps (count), start_url}]
    workflows: () => ipcRenderer.invoke('browser:workflows'),
    // {id, name, created, source, steps: [{action, url, target?: {role, name, selector, tag?, text?, sensitive?}, text?, desc}]}
    workflow: (id) => ipcRenderer.invoke('browser:workflow', String(id || '')),
    deleteWorkflow: (id) => ipcRenderer.invoke('browser:workflow-delete', String(id || '')),          // -> true | false
    renameWorkflow: (id, name) => ipcRenderer.invoke('browser:workflow-rename', String(id || ''), String(name || '')),   // -> workflow | null
    onWorkflows: (cb) => { const f = (_e, list) => cb(list); ipcRenderer.on('browser:workflows', f); return () => ipcRenderer.removeListener('browser:workflows', f); },
  },
  // W1 "Copy as image" / "Download as PNG" for a visual (ha-13979539:18-20): rect = getBoundingClientRect() of the
  // visual in this page (CSS px); clamped to the window. -> {ok, width, height} (device px) | {ok: false, error}
  captureToClipboard: (rect) => ipcRenderer.invoke('capture:clipboard', rect && { x: +rect.x, y: +rect.y, width: +rect.width, height: +rect.height }),
  // -> {ok, dataUrl: 'data:image/png;base64,...', width, height} | {ok: false, error}
  capturePng: (rect) => ipcRenderer.invoke('capture:png', rect && { x: +rect.x, y: +rect.y, width: +rect.width, height: +rect.height }),
  // VM switch: state = 'none' (no VM backend) | 'off' | 'starting' | 'on' | 'stopping' | 'error', step = what is happening
  vm: {
    status: () => ipcRenderer.invoke('vm:status'),
    start: () => ipcRenderer.invoke('vm:start'),
    stop: (mode) => ipcRenderer.invoke('vm:stop', mode),            // 'tunnel' (default) | 'vm' (asks first)
    onState: (cb) => { const f = (_e, s) => cb(s); ipcRenderer.on('vm:state', f); return () => ipcRenderer.removeListener('vm:state', f); },
  },
});
