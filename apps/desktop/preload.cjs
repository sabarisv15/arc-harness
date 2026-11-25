// The only bridge between the page and the desktop process. The UI checks for window.arcnaveDesktop and falls back to
// browser behaviour when it is missing, so the same web/harness files serve both the browser and the app.
'use strict';
const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('arcnaveDesktop', {
  platform: process.platform,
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
  // VM switch: state = 'none' (no VM backend) | 'off' | 'starting' | 'on' | 'stopping' | 'error', step = what is happening
  vm: {
    status: () => ipcRenderer.invoke('vm:status'),
    start: () => ipcRenderer.invoke('vm:start'),
    stop: (mode) => ipcRenderer.invoke('vm:stop', mode),            // 'tunnel' (default) | 'vm' (asks first)
    onState: (cb) => { const f = (_e, s) => cb(s); ipcRenderer.on('vm:state', f); return () => ipcRenderer.removeListener('vm:state', f); },
  },
});
