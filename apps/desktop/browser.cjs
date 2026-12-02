// Arcnave's built-in browser and the agent's browser broker (2026-11-28, parity audit C 76-90).
//
// Sources (Claude Help Center copies in docs/reference/anthropic-raw/inv/raw/APP):
//   ha-16607400 "Use the built-in browser": a browser in the side panel next to the task; Claude opens sites, reads,
//     clicks and types while the user watches; links in the transcript open in the same panel; sign-ins are kept
//     across sessions; the same capabilities as Claude in Chrome; a "Preferred browser" setting, and when the preferred
//     one is not available Claude says so and uses the other.
//   ha-12902446 "permissions": Claude asks before acting on a site for the first time; "always allow" per site; the
//     approved sites can be listed and revoked; downloading a file and entering sensitive information always ask.
//   ha-12012173 "Claude in Chrome": the same actions in the user's own Chrome through an extension (chrome.tabs,
//     chrome.scripting, chrome.debugger); see apps/chrome-extension. Its "Record a workflow" (:85-91): Record, do the
//     steps, Stop, save it; here the pane records too (recordStart ... recordSave), the extension posts its recording
//     to /ext/workflow, and both land in one store (workflows.cjs) the agent reads (workflows_list, workflow_get).
// Electron documentation used: WebContentsView + BaseWindow.contentView (a page inside the window, positioned with
// setBounds), session.fromPartition('persist:...') (a separate, persistent cookie store), webContents.sendInputEvent /
// insertText / capturePage, and the Electron security checklist (5: handle permission requests from remote content,
// 13/14: limit navigation and new windows; no preload or Node in remote content).
'use strict';
let WebContentsView, session, dialog, app;
try {
  ({ WebContentsView, session, dialog, app } = require('electron'));
} catch {
  // Running in plain Node (unit tests) without Electron installed
}
const http = require('node:http');
const crypto = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');
const PAGE = require('./browser-page.cjs');
const WF = require('./workflows.cjs');

const PARTITION = 'persist:arcnave-browser';
const MAX_W = 1280;                                   // screenshot width cap (the task: max 1280 px wide)
const BROKER_PORT = 47910;
const HANDS_ON = new Set(['screenshot', 'click', 'type', 'key', 'scroll']);   // need a window on screen
const ALL = new Set(['navigate', 'back', 'forward', 'reload', 'screenshot', 'click', 'type', 'key', 'scroll', 'read_page',
  'find', 'get_text', 'tabs_list', 'tab_new', 'tab_select', 'tab_close']);
const REC_WORLD = 1077;                               // the recorder's isolated world (any id but 0 and Electron's 999)
const AGENT_WORLD = 1078;                             // isolated world for agent pageRun/guardFocus (SEC-30)
const RECORDING_NOTE = 'The user is recording a workflow in the built-in browser. Wait until they stop recording, or use Chrome.';
const PASSWORD_NOTE = 'This page asks for a password or other sign-in secret. Never type it: ask the user to sign in '
  + 'themselves in the browser, then continue.';

const readJson = (f, d) => { try { return JSON.parse(fs.readFileSync(f, 'utf8')); } catch { return d; } };
const writeJson = (f, v, opts) => { try { fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(f, JSON.stringify(v, null, 2), opts); } catch { /* best effort */ } };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const withTimeout = (p, ms, msg) => Promise.race([p, new Promise((_, rej) => setTimeout(() => rej(new Error(msg)), ms))]);

/** The site a host belongs to (its registrable domain), so approving www.example.com also covers mail.example.com.
 *  Public Suffix List idea (publicsuffix.org), cut down to the common two-label suffixes (co.uk, gov.in, ...): a full
 *  list would be a new dependency. IP addresses and single-label hosts stay as they are. */
function siteOf(host) {
  const h = String(host || '').toLowerCase().replace(/^\[|\]$/g, '').replace(/\.$/, '');
  if (!h || /^[\d.]+$/.test(h) || h.includes(':')) return h;
  const p = h.split('.');
  if (p.length <= 2) return h;
  const two = p.slice(-2).join('.');
  const n = /^(co|com|net|org|gov|ac|edu|nic|res|ltd|plc|govt|mil|gob|or|ne|go)\.[a-z]{2}$/.test(two) ? 3 : 2;
  return p.slice(-n).join('.');
}

/** Unconditionally block link-local and cloud metadata hosts (SSRF defense-in-depth). */
function isBlockedMetadataHost(hostname) {
  const h = String(hostname || '').toLowerCase().replace(/^\[|\]$/g, '').replace(/\.$/, '');
  if (!h) return false;
  if (h === 'metadata.google.internal' || h === 'metadata.goog') return true;
  if (h === 'fd00:ec2::254') return true;
  if (/^169\.254\./.test(h)) return true;
  if (/^fe[89ab][0-9a-f]:/i.test(h)) return true;
  return false;
}

/** What the user typed in the address bar, or the agent sent, as an http(s) URL; null for anything else (file:,
 *  javascript:, chrome:, link-local/cloud metadata ... are never opened). Words without a dot become a search (searchUrl, %s = the words). */
function toUrl(input, searchUrl) {
  let s = String(input || '').trim();
  if (!s) return null;
  if (/^about:blank$/i.test(s)) return 'about:blank';
  if (/^[a-z][a-z0-9+.-]*:/i.test(s) && !/^(localhost|[\w.-]+):\d+/i.test(s)) {
    try {
      const u = new URL(s);
      if (u.protocol !== 'http:' && u.protocol !== 'https:') return null;
      if (isBlockedMetadataHost(u.hostname)) return null;
      return u.href;
    } catch { return null; }
  }
  if (/\s/.test(s) || (!s.includes('.') && !/^localhost(:\d+)?(\/|$)/i.test(s))) {
    return searchUrl ? String(searchUrl).replace('%s', encodeURIComponent(s)) : null;
  }
  const local = /^(localhost|127\.|\[::1\])/i.test(s);
  try {
    const u = new URL((local ? 'http://' : 'https://') + s);
    if (isBlockedMetadataHost(u.hostname)) return null;
    return u.href;
  } catch { return null; }
}

/* ------------------------------------------------------------------ settings + approved sites (userData/browser.json) */
class Settings {
  constructor(file) {
    this.file = file;
    const d = readJson(file, {});
    this.v = {
      openLinksIn: d.openLinksIn === 'pane' ? 'pane' : 'system',          // E5: today's behaviour is the system browser
      preferredBrowser: d.preferredBrowser === 'chrome' ? 'chrome' : 'pane',
      // what the address bar does with words (Chrome's default engine); the owner may change it
      searchUrl: typeof d.searchUrl === 'string' && /^https:\/\/[^\s]+%s/.test(d.searchUrl) ? d.searchUrl : 'https://www.google.com/search?q=%s',
      sites: d.sites && typeof d.sites === 'object' ? d.sites : {},        // site -> {at, target}: "Always allow"
    };
    this.once = new Set();                                                 // "Allow once": until the app quits
  }
  public() { const { sites, ...rest } = this.v; return { ...rest }; }
  set(p) {
    if (!p || typeof p !== 'object') return this.public();
    if (p.openLinksIn === 'pane' || p.openLinksIn === 'system') this.v.openLinksIn = p.openLinksIn;
    if (p.preferredBrowser === 'pane' || p.preferredBrowser === 'chrome') this.v.preferredBrowser = p.preferredBrowser;
    if (typeof p.searchUrl === 'string' && /^https:\/\/[^\s]+%s/.test(p.searchUrl)) this.v.searchUrl = p.searchUrl;
    this.save();
    return this.public();
  }
  allowed(site) { return !!this.v.sites[site] || this.once.has(site); }
  always(site, target) { this.v.sites[site] = { at: new Date().toISOString(), target }; this.save(); }
  revoke(site) { delete this.v.sites[site]; this.once.delete(site); this.save(); }
  list() { return Object.entries(this.v.sites).map(([site, v]) => ({ site, ...v })); }
  save() { writeJson(this.file, this.v); }
}

/* ------------------------------------------------------------------ the pane (built-in browser) */
class Pane {
  /** opts: {getWin, barH} */
  constructor(opts) {
    this.getWin = opts.getWin;
    this.barH = opts.barH || 48;
    this.settings = opts.settings;
    this.tabs = new Map();                            // id -> {id, view}
    this.active = 0;
    this.nextId = 1;
    this.visible = false;
    this.bounds = null;
    this.busy = 0;                                    // agent actions in flight
    this.takenOver = false;                           // the user pressed Take over
    this.extConnected = () => false;
    this.workflows = opts.workflows || null;          // workflows.cjs store (recordSave)
    this.rec = null;                                  // {nonce, steps, started, stopped} while the user records
    this._ses = null;
    this._t = null;
  }

  /** The pane's own session: persistent (sign-ins are kept, ha-16607400:12), separate from the app's. */
  ses() {
    if (this._ses) return this._ses;
    const s = session.fromPartition(PARTITION);
    // Electron security checklist 5: remote content gets no camera, microphone, location, notifications ...; full
    // screen (videos) and copying are harmless
    const ok = new Set(['fullscreen', 'clipboard-sanitized-write']);
    s.setPermissionRequestHandler((_wc, perm, cb) => cb(ok.has(perm)));
    s.setPermissionCheckHandler((_wc, perm) => ok.has(perm));
    // sites see a normal Chrome (some refuse "Electron/x" user agents); Electron session.setUserAgent
    try { s.setUserAgent(app.userAgentFallback.replace(/\s(Electron|arcnave-desktop|Arcnave)\/\S+/gi, '')); } catch { /* keep default */ }
    // downloads keep Electron's default Save dialog, so the user always decides (ha-12902446:34 "Downloading a file")
    this._ses = s;
    return s;
  }

  isPane(contents) { try { return !!contents && contents.session === this.ses(); } catch { return false; } }

  win() { const w = this.getWin(); return w && !w.isDestroyed() ? w : null; }
  tab(id) { return this.tabs.get(id || this.active) || null; }
  wc(id) { const t = this.tab(id); return t ? t.view.webContents : null; }

  newTab(url, activate = true) {
    const view = new WebContentsView({ webPreferences: { partition: PARTITION, sandbox: true, contextIsolation: true,
      nodeIntegration: false, webSecurity: true, spellcheck: true, backgroundThrottling: false } });
    view.setBackgroundColor('#ffffff');
    const id = this.nextId++;
    const wc = view.webContents;
    this.tabs.set(id, { id, view });
    const emit = () => this.emit();
    for (const ev of ['did-start-loading', 'did-stop-loading', 'did-navigate', 'did-navigate-in-page', 'page-title-updated', 'did-fail-load']) wc.on(ev, emit);
    // recording: every new document of this tab gets the recorder; its steps come back as console lines that start
    // with the recording's nonce (only the isolated world knows it)
    wc.on('dom-ready', () => this.recInject(wc));
    wc.on('console-message', (e, ...old) => this.recMessage(wc, typeof e.message === 'string' ? e.message : old[1]));
    // a link that opens a new window opens a new tab here (http/https only)
    wc.setWindowOpenHandler(({ url: u }) => { if (/^https?:/i.test(u)) this.newTab(u, true); return { action: 'deny' }; });
    // limit navigation (checklist 13): the web only, never file:, chrome:, or a custom protocol handed to the OS
    wc.on('will-navigate', (e, u) => { if (!/^(https?:|about:blank)/i.test(u)) e.preventDefault(); });
    wc.on('will-redirect', (e, u) => { if (!/^https?:/i.test(u)) e.preventDefault(); });
    if (activate) this.select(id);
    if (url && url !== 'about:blank') wc.loadURL(url).catch(() => {});
    this.emit();
    return id;
  }

  select(id) {
    const t = this.tabs.get(id);
    if (!t) return false;
    const w = this.win();
    const old = this.tab();
    if (w && this.visible && old && old !== t) { try { w.contentView.removeChildView(old.view); } catch { /* not attached */ } }
    this.active = id;
    if (w && this.visible) this.attach();
    this.emit();
    return true;
  }

  close(id) {
    const t = this.tabs.get(id || this.active);
    if (!t) return false;
    const w = this.win();
    if (w) { try { w.contentView.removeChildView(t.view); } catch { /* not attached */ } }
    this.tabs.delete(t.id);
    try { t.view.webContents.close(); } catch { /* gone */ }
    if (this.active === t.id) {
      const next = [...this.tabs.keys()].pop();
      this.active = next || 0;
      if (next && w && this.visible) this.attach();
    }
    this.emit();
    return true;
  }

  attach() {
    const w = this.win(), t = this.tab();
    if (!w || !t || !this.bounds) return;
    // addChildView puts it on top (again); the bounds come from the page in CSS px, the window wants DIP
    const z = (() => { try { return w.webContents.getZoomFactor(); } catch { return 1; } })();
    const b = this.bounds;
    t.view.setBounds({ x: Math.round(b.x * z), y: Math.round(b.y * z), width: Math.max(0, Math.round(b.width * z)), height: Math.max(0, Math.round(b.height * z)) });
    w.contentView.addChildView(t.view);
  }

  show(b) {
    if (!b || ![b.x, b.y, b.width, b.height].every(Number.isFinite)) return false;
    this.bounds = { x: b.x, y: b.y, width: b.width, height: b.height };
    if (!this.tabs.size) this.newTab('about:blank', true);
    this.visible = true;
    this.attach();
    this.emit();
    return true;
  }

  hide() {
    const w = this.win(), t = this.tab();
    if (w && t) { try { w.contentView.removeChildView(t.view); } catch { /* not attached */ } }
    this.visible = false;
    this.emit();
    return true;
  }

  /** The user opened a link from the chat (E5) or the agent acts: the panel opens so the user sees it. The page's
   *  browserpane.js answers 'browser:reveal' by opening its panel and calling show(rect); a UI without it (or a
   *  hidden window) gets the right part of the window. */
  async reveal() {
    if (this.visible) return;
    const w = this.win();
    if (!w) return;
    try { w.webContents.send('browser:reveal'); } catch { /* page gone */ }
    for (let i = 0; i < 15 && !this.visible; i++) await sleep(100);
    if (this.visible) return;
    const [cw, ch] = w.getContentSize();
    const x = Math.round(cw * 0.55);
    this.show({ x, y: this.barH, width: cw - x, height: Math.max(0, ch - this.barH) });
  }

  state() {
    const wc = this.wc();
    const h = wc && wc.navigationHistory;
    return {
      visible: this.visible, activeId: this.active,
      url: wc ? wc.getURL() : '', title: wc ? wc.getTitle() : '', loading: wc ? wc.isLoading() : false,
      canGoBack: !!(h && h.canGoBack()), canGoForward: !!(h && h.canGoForward()),
      tabs: [...this.tabs.values()].map((t) => ({ id: t.id, url: t.view.webContents.getURL(), title: t.view.webContents.getTitle(),
        loading: t.view.webContents.isLoading(), active: t.id === this.active })),
      agentActive: this.busy > 0, takenOver: this.takenOver, chromeConnected: !!this.extConnected(),
      recording: this.recordState(),
    };
  }

  emit() {
    clearTimeout(this._t);
    this._t = setTimeout(() => { const w = this.win(); if (w) { try { w.webContents.send('browser:state', this.state()); } catch { /* page gone */ } } }, 40);
  }

  /* ---------------- user controls (preload) ---------------- */
  navigate(input) {
    const url = toUrl(input, this.settings.v.searchUrl);
    if (!url) return false;
    this.recUser({ action: 'navigate', url });
    if (!this.tabs.size) return !!this.newTab(url, true);
    this.wc().loadURL(url).catch(() => {});
    return true;
  }
  openTab(input) {
    const url = input ? toUrl(input, this.settings.v.searchUrl) : 'about:blank';
    if (url) this.recUser({ action: 'tab_new', url: url === 'about:blank' ? '' : url });
    return url ? this.newTab(url, true) : null;
  }
  /** The user picked a tab (the agent's tab_select calls select directly). */
  userSelect(id) {
    const t = this.tabs.get(id);
    if (t && id !== this.active) this.recUser({ action: 'tab_select', url: t.view.webContents.getURL() });
    return this.select(id);
  }
  back() { const wc = this.wc(); if (wc && wc.navigationHistory.canGoBack()) { this.recUser({ action: 'back' }); wc.navigationHistory.goBack(); } return true; }
  forward() { const wc = this.wc(); if (wc && wc.navigationHistory.canGoForward()) { this.recUser({ action: 'forward' }); wc.navigationHistory.goForward(); } return true; }
  reload() { const wc = this.wc(); if (wc) { this.recUser({ action: 'reload', url: wc.getURL() }); wc.reload(); } return true; }
  stop() { const wc = this.wc(); if (wc) wc.stop(); return true; }

  /* ---------------- record a workflow (ha-12012173:85-91) ---------------- */
  recordState() { const r = this.rec; return { on: !!r && !r.stopped, stopped: !!r && !!r.stopped, steps: r ? r.steps.length : 0 }; }

  /** Record: from the page now open (its address is step 1) until recordStop. The agent may not use the pane while the
   *  user records (its clicks would be recorded as the user's). */
  recordStart() {
    if (this.rec && !this.rec.stopped) return this.recordState();
    this.rec = { nonce: 'arcnave-rec-' + crypto.randomBytes(12).toString('hex') + ':', steps: [], started: new Date().toISOString(), stopped: false };
    const wc = this.wc();
    const u = wc ? wc.getURL() : '';
    if (/^https?:/i.test(u)) this.recPush({ action: 'navigate', url: u });
    for (const t of this.tabs.values()) this.recInject(t.view.webContents);
    this.emit();
    return this.recordState();
  }

  /** Stop: the recorders are removed and give back typing not sent yet; the steps wait for a name (recordSave). */
  async recordStop() {
    const r = this.rec;
    if (!r || r.stopped) return this.recordState();
    await sleep(150);                                 // console lines already on their way (the click on Stop blurred the page)
    for (const t of this.tabs.values()) {
      const left = await this.recRun(t.view.webContents, { stop: true });
      for (const s of Array.isArray(left) ? left : []) this.recPush(s);
    }
    r.stopped = true;
    this.emit();
    return this.recordState();
  }

  /** Save the recording under a name -> {ok, workflow} | {ok: false, error}. */
  async recordSave(name) {
    if (!this.rec) return { ok: false, error: 'Nothing is being recorded.' };
    if (!this.rec.stopped) await this.recordStop();
    if (!this.workflows) return { ok: false, error: 'Workflows cannot be saved here.' };
    try {
      const w = this.workflows.add({ name, steps: this.rec.steps, source: 'pane' });
      this.rec = null;
      this.emit();
      return { ok: true, workflow: w };
    } catch (e) { return { ok: false, error: String(e.message || e) }; }
  }

  recordDiscard() {
    const r = this.rec;
    this.rec = null;
    if (r && !r.stopped) for (const t of this.tabs.values()) this.recRun(t.view.webContents, { stop: true });
    this.emit();
    return this.recordState();
  }

  recRun(wc, arg) {
    if (!wc || wc.isDestroyed()) return Promise.resolve(null);
    const code = `(${PAGE.arcPageRecorder.toString()})(${JSON.stringify(arg)})`;
    return withTimeout(wc.executeJavaScriptInIsolatedWorld(REC_WORLD, [{ code }]), 3000, 'timeout').catch(() => null);
  }

  recInject(wc) {
    const r = this.rec;
    if (!r || r.stopped || !wc || wc.isDestroyed() || !/^https?:/i.test(wc.getURL())) return;
    this.recRun(wc, { nonce: r.nonce, via: 'console' });
  }

  recMessage(wc, msg) {
    const r = this.rec;
    if (!r || r.stopped || typeof msg !== 'string' || !msg.startsWith(r.nonce)) return;
    if (this.busy > 0) return;                        // never the agent's own actions
    let s = null;
    try { s = JSON.parse(msg.slice(r.nonce.length)); } catch { return; }
    this.recPush(s);
  }

  /** A step the user made with the pane's own controls (address bar, back, new tab ...). */
  recUser(s) { if (this.rec && !this.rec.stopped && this.busy === 0) this.recPush({ url: (this.wc() && this.wc().getURL()) || '', ...s }); }

  recPush(s) {
    const r = this.rec;
    if (!r || r.steps.length >= 500) return;
    const n = WF.normStep(s);
    if (!n) return;
    const prev = r.steps[r.steps.length - 1];
    if (prev && n.action === 'navigate' && prev.action === 'navigate' && prev.url === n.url) return;
    r.steps.push(n);
    this.emit();
  }
  async clearData() { await this.ses().clearStorageData(); await this.ses().clearCache(); return true; }

  /* ---------------- agent actions (broker) ---------------- */
  async js(wc, fn, arg, ms = 10000) {
    const code = `(${fn.toString()})(${JSON.stringify(arg || {})})`;
    // SEC-30: execute in an isolated world so untrusted page scripts cannot tamper with guardFocus / DOM helpers
    const run = typeof wc.executeJavaScriptInIsolatedWorld === 'function'
      ? wc.executeJavaScriptInIsolatedWorld(AGENT_WORLD, [{ code }], true)
      : wc.executeJavaScript(code, true);
    return withTimeout(run, ms, 'the page did not answer in time');
  }

  /** Wait until a navigation the action started has finished (or 15 s). */
  async settle(wc, ms = 15000) {
    await sleep(150);
    if (!wc.isLoading()) return;
    await withTimeout(new Promise((r) => wc.once('did-stop-loading', r)), ms, 'still loading').catch(() => {});
  }

  async info(wc, extra) {
    const out = { url: wc.getURL(), title: wc.getTitle(), loading: wc.isLoading(), ...extra };
    try { if (await this.js(wc, () => !!document.querySelector('input[type="password"]'), null, 3000)) out.note = PASSWORD_NOTE; } catch { /* page busy */ }
    return out;
  }

  async scale(wc) { return this.js(wc, () => Math.min(1, 1280 / Math.max(1, window.innerWidth)), null, 4000); }

  async act(action, a) {
    if (this.takenOver) throw new Error('The user has taken over the browser. Ask them what to do next before using it again.');
    if (this.rec && !this.rec.stopped && action !== 'tabs_list') throw new Error(RECORDING_NOTE);
    if (action === 'tabs_list') return { tabs: this.state().tabs };
    if (action === 'tab_new') {
      const url = a.url ? toUrl(a.url) : 'about:blank';
      if (a.url && !url) throw new Error('only http and https addresses can be opened');
      await this.reveal();
      const id = this.newTab(url, true);
      await this.settle(this.wc(id));
      return { id, ...(await this.info(this.wc(id))) };
    }
    if (action === 'tab_select') { if (!this.select(Number(a.id))) throw new Error('no tab ' + a.id); return { id: this.active, ...(await this.info(this.wc())) }; }
    if (action === 'tab_close') { if (!this.close(Number(a.id) || this.active)) throw new Error('no tab ' + a.id); return { tabs: this.state().tabs }; }

    await this.reveal();                              // the user sees what the agent does (ha-16607400:6)
    if (!this.tabs.size) this.newTab('about:blank', true);
    const wc = this.wc();
    // the window closed to the tray (E7) or minimised has no display surface: Chromium cannot photograph the page,
    // and typing into it stalled the page itself (measured 2026-11-28, Electron 44: insertText never returned, later
    // scripts got no answer). So only opening and reading pages go on there; the agent is told why.
    const w = this.win();
    if (w && (!w.isVisible() || w.isMinimized()) && HANDS_ON.has(action)) {
      throw new Error('The Arcnave window is closed to the tray or minimised, so the built-in browser can only open and read pages '
        + '(navigate, read_page, find, get_text). Ask the user to open Arcnave to click, type or take screenshots, or use Chrome.');
    }
    switch (action) {
      case 'navigate': {
        const url = toUrl(a.url);
        if (!url) throw new Error('only http and https addresses can be opened');
        // loadURL can wait a long time on a slow site; the page state is reported either way after 30 s
        await withTimeout(wc.loadURL(url), 30000, 'timeout').catch((e) => { if (!/ERR_ABORTED|timeout/.test(String(e))) throw new Error('could not open ' + url + ': ' + (e.message || e)); });
        await this.settle(wc);
        return this.info(wc);
      }
      case 'back': this.back(); await this.settle(wc); return this.info(wc);
      case 'forward': this.forward(); await this.settle(wc); return this.info(wc);
      case 'reload': wc.reload(); await this.settle(wc); return this.info(wc);
      case 'screenshot': {
        const css = await this.js(wc, () => ({ w: window.innerWidth, h: window.innerHeight }), null, 4000);
        const w = this.win();
        // a hidden window (closed to the tray, E7) has no display surface: Chromium cannot draw a new picture of the
        // page (measured 2026-11-28: UnknownVizError), while reading and typing still work
        const hidden = !!w && (!w.isVisible() || w.isMinimized());
        let img = await withTimeout(wc.capturePage(), 8000, 'timeout').catch(() => null);
        if (!img || img.isEmpty()) {
          throw new Error(hidden ? 'The Arcnave window is closed or minimised, so the page cannot be photographed. Use read_page or '
            + 'get_text instead, or ask the user to open Arcnave.' : 'the page could not be captured');
        }
        const tw = Math.min(MAX_W, css.w);
        if (img.getSize().width !== tw) img = img.resize({ width: tw, quality: 'good' });
        const sz = img.getSize();
        return { image_png_b64: img.toPNG().toString('base64'), width: sz.width, height: sz.height, scale: tw / css.w,
          url: wc.getURL(), title: wc.getTitle() };
      }
      case 'click': {
        let x, y;
        if (a.ref != null) {
          const p = await this.js(wc, PAGE.arcPageRefPoint, { ref: a.ref });
          if (p.error) throw new Error(p.error);
          x = p.x; y = p.y;
        } else {
          if (!Number.isFinite(a.x) || !Number.isFinite(a.y)) throw new Error('click needs x and y (screenshot pixels) or a ref');
          const s = await this.scale(wc);
          x = a.x / s; y = a.y / s;
        }
        x = Math.round(x); y = Math.round(y);
        const button = a.button === 'right' || a.button === 'middle' ? a.button : 'left';
        wc.focus();
        wc.sendInputEvent({ type: 'mouseMove', x, y });
        const n = a.double ? 2 : 1;
        for (let i = 1; i <= n; i++) {
          wc.sendInputEvent({ type: 'mouseDown', x, y, button, clickCount: i });
          wc.sendInputEvent({ type: 'mouseUp', x, y, button, clickCount: i });
        }
        await this.settle(wc, 10000);
        return this.info(wc, { clicked: { x, y } });
      }
      case 'type': {
        if (typeof a.text !== 'string' || !a.text) throw new Error('type needs text');
        await this.guardFocus(wc);
        wc.focus();
        const done = await withTimeout(wc.insertText(a.text), 8000, 'timeout').then(() => true, () => false);
        if (!done) throw new Error('typing did not finish; read the page to see what was typed');
        return { typed: a.text.length, url: wc.getURL() };
      }
      case 'key': {
        const combos = parseKeys(a.keys);
        if (!combos.length) throw new Error('key needs keys, like "Enter" or "ctrl+a"');
        if (combos.some((c) => c.char)) await this.guardFocus(wc);
        wc.focus();
        const times = Math.min(100, Math.max(1, Number(a.repeat) || 1));
        for (let r = 0; r < times; r++) {
          for (const c of combos) {
            wc.sendInputEvent({ type: 'keyDown', keyCode: c.key, modifiers: c.mods });
            if (c.char) wc.sendInputEvent({ type: 'char', keyCode: c.char, modifiers: c.mods });
            wc.sendInputEvent({ type: 'keyUp', keyCode: c.key, modifiers: c.mods });
          }
        }
        await this.settle(wc, 10000);
        return this.info(wc);
      }
      case 'scroll': {
        const s = await this.scale(wc);
        const css = await this.js(wc, () => ({ w: window.innerWidth, h: window.innerHeight }), null, 4000);
        const x = Number.isFinite(a.x) ? Math.round(a.x / s) : Math.round(css.w / 2);
        const y = Number.isFinite(a.y) ? Math.round(a.y / s) : Math.round(css.h / 2);
        const dir = String(a.direction || 'down').toLowerCase();
        const ticks = Math.min(20, Math.max(1, Number(a.amount) || 3));
        const d = 100 * ticks;
        // Chromium wheel deltas: negative deltaY moves the page down (content up), as a wheel turned toward the user
        const dx = dir === 'left' ? d : dir === 'right' ? -d : 0;
        const dy = dir === 'up' ? d : dir === 'down' ? -d : 0;
        wc.sendInputEvent({ type: 'mouseMove', x, y });
        wc.sendInputEvent({ type: 'mouseWheel', x, y, deltaX: dx, deltaY: dy, canScroll: true });
        await sleep(350);
        const pos = await this.js(wc, () => ({ x: window.scrollX, y: window.scrollY }), null, 4000);
        return { url: wc.getURL(), scroll_x: Math.round(pos.x * s), scroll_y: Math.round(pos.y * s) };
      }
      case 'read_page': {
        const r = await this.js(wc, PAGE.arcPageRead, { max: a.max, withText: a.text !== false, textMax: a.text_max });
        if (r.password_field) r.note = PASSWORD_NOTE;
        return r;
      }
      case 'find': {
        if (!String(a.query || '').trim()) throw new Error('find needs a query');
        const r = await this.js(wc, PAGE.arcPageRead, { query: a.query, max: Math.min(50, a.max || 20) });
        return { url: r.url, matches: r.elements, scale: r.scale };
      }
      case 'get_text': {
        const r = await this.js(wc, PAGE.arcPageText, { max: a.max });
        if (r.password_field) r.note = PASSWORD_NOTE;
        return r;
      }
      default: throw new Error('unknown action ' + action);
    }
  }

  /** Never type into a password / payment / one-time-code field (ha-12902446:35 and the prohibited list :56). */
  async guardFocus(wc) {
    const f = await this.js(wc, PAGE.arcPageFocus, null, 4000).catch(() => ({ sensitive: false }));
    if (f.sensitive) throw new Error('The focused field is a password, payment or one-time-code field. Arcnave never types these: ask the user to type it themselves.');
  }
}

/** "Enter", "ctrl+a", "shift+Tab Tab Enter" -> [{key, mods, char}] for sendInputEvent (Electron accelerator key names). */
const KEYS = { enter: 'Enter', return: 'Enter', tab: 'Tab', esc: 'Escape', escape: 'Escape', backspace: 'Backspace', delete: 'Delete',
  del: 'Delete', space: 'Space', up: 'Up', arrowup: 'Up', down: 'Down', arrowdown: 'Down', left: 'Left', arrowleft: 'Left',
  right: 'Right', arrowright: 'Right', home: 'Home', end: 'End', pageup: 'PageUp', pagedown: 'PageDown', insert: 'Insert' };
const MODS = { ctrl: 'control', control: 'control', shift: 'shift', alt: 'alt', meta: 'meta', cmd: 'meta', command: 'meta', win: 'meta', super: 'meta' };
function parseKeys(s) {
  const out = [];
  for (const combo of String(s || '').trim().split(/\s+/).filter(Boolean)) {
    const parts = combo.split('+').filter(Boolean);
    const mods = [];
    let key = '';
    for (const p of parts) { const m = MODS[p.toLowerCase()]; if (m && parts.length > 1) mods.push(m); else key = p; }
    if (!key) continue;
    const named = KEYS[key.toLowerCase()] || (/^f([1-9]|1[0-2])$/i.test(key) ? key.toUpperCase() : '');
    const plain = !mods.some((m) => m !== 'shift');
    let char = '';
    if (named === 'Enter' && plain) char = '\r';
    else if (named === 'Space' && plain) char = ' ';
    else if (!named && key.length === 1 && plain) char = mods.includes('shift') ? key.toUpperCase() : key;
    if (!named && key.length !== 1) continue;            // unknown key name
    out.push({ key: named || key, mods, char });
  }
  return out;
}

/* ------------------------------------------------------------------ the broker (agent -> pane / Chrome) */
class Broker {
  /** opts: {pane, settings, file, port?, ask?(site, action, target) -> 'once'|'always'|'deny', getWin, workflows?} */
  constructor(opts) {
    this.pane = opts.pane;
    this.settings = opts.settings;
    this.workflows = opts.workflows || null;
    this.file = opts.file;
    this.port0 = Number.isInteger(opts.port) ? opts.port : BROKER_PORT;   // 0 = any free port
    this.getWin = opts.getWin || (() => null);
    this.askFn = opts.ask || ((site, action, target) => this.dialogAsk(site, action, target));
    this.token = crypto.randomBytes(32).toString('hex');      // the agent (harness) side: POST /browser
    this.extToken = crypto.randomBytes(32).toString('hex');   // the Chrome extension: /ext/*
    this.queue = [];                                          // commands waiting for the extension
    this.waiters = [];                                        // extension long-polls waiting for a command
    this.pending = new Map();                                 // id -> {resolve, reject, timer}
    this.lastPoll = 0;
    this.asking = new Map();                                  // site -> pending dialog promise
    this.dlg = Promise.resolve();                             // one dialog at a time
    this.pane.extConnected = () => this.extConnected();
  }

  extConnected() { return this.waiters.length > 0 || Date.now() - this.lastPoll < 35000; }

  start() {
    this.server = http.createServer((req, res) => this.handle(req, res).catch((e) => this.json(res, 500, { ok: false, error: String(e.message || e) })));
    this.server.requestTimeout = 0;                           // long polls and approval dialogs take a while
    this.server.headersTimeout = 20000;
    return new Promise((resolve) => {
      const done = () => {
        this.port = this.server.address().port;
        writeJson(this.file, { port: this.port, token: this.token, pid: process.pid, url: `http://127.0.0.1:${this.port}` }, { mode: 0o600 });
        resolve(this.port);
      };
      this.server.once('error', () => { this.server.removeAllListeners('error'); this.server.listen(0, '127.0.0.1', done); });
      this.server.listen(this.port0, '127.0.0.1', done);
    });
  }

  stop() {
    try { if (readJson(this.file, {}).pid === process.pid) fs.unlinkSync(this.file); } catch { /* gone */ }
    try { this.server && this.server.close(); } catch { /* closed */ }
    for (const w of this.waiters) { try { w.res.writeHead(204); w.res.end(); } catch { /* gone */ } }
    this.waiters = [];
  }

  pairing() { return { url: `http://127.0.0.1:${this.port}`, token: this.extToken, connected: this.extConnected() }; }

  json(res, code, v) {
    if (res.headersSent) return;
    const b = Buffer.from(JSON.stringify(v));
    // no Access-Control-Allow-Origin: a web page can never read an answer (the extension does not need CORS)
    res.writeHead(code, { 'Content-Type': 'application/json', 'Content-Length': b.length, 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff' });
    res.end(b);
  }

  authed(req, token) {
    const m = /^Bearer\s+(\S+)$/i.exec(req.headers.authorization || '');
    if (!m) return false;
    const a = Buffer.from(m[1]), b = Buffer.from(token);
    return a.length === b.length && crypto.timingSafeEqual(a, b);     // constant-time compare (Node crypto docs)
  }

  body(req, limit) {
    return new Promise((resolve, reject) => {
      let n = 0; const parts = [];
      req.on('data', (c) => { n += c.length; if (n > limit) { reject(new Error('request too large')); req.destroy(); } else parts.push(c); });
      req.on('end', () => { try { resolve(parts.length ? JSON.parse(Buffer.concat(parts).toString('utf8')) : {}); } catch { reject(new Error('the body is not JSON')); } });
      req.on('error', reject);
    });
  }

  async handle(req, res) {
    // DNS rebinding: only requests addressed to this machine by IP or localhost (the bridge does the same check)
    const host = String(req.headers.host || '').toLowerCase().replace(/:\d+$/, '');
    if (!['127.0.0.1', 'localhost', '[::1]'].includes(host)) return this.json(res, 403, { ok: false, error: 'forbidden' });
    const p = new URL(req.url, 'http://x').pathname;
    if (p === '/browser' && req.method === 'POST') {
      if (!this.authed(req, this.token)) return this.json(res, 401, { ok: false, error: 'bad or missing token' });
      const b = await this.body(req, 2 << 20);
      return this.json(res, 200, await this.run(b));
    }
    if (p === '/ext/poll' && req.method === 'GET') {
      if (!this.authed(req, this.extToken)) return this.json(res, 401, { ok: false, error: 'bad or missing token' });
      this.lastPoll = Date.now();
      this.pane.emit();
      const cmd = this.queue.shift();
      if (cmd) return this.json(res, 200, cmd);
      const w = { res, timer: setTimeout(() => { this.waiters = this.waiters.filter((x) => x !== w); this.lastPoll = Date.now(); res.writeHead(204); res.end(); }, 20000) };
      res.on('close', () => { clearTimeout(w.timer); this.waiters = this.waiters.filter((x) => x !== w); });
      this.waiters.push(w);
      return undefined;
    }
    // the extension's "Record a workflow": its recording, saved in the same store as the pane's
    if (p === '/ext/workflow' && req.method === 'POST') {
      if (!this.authed(req, this.extToken)) return this.json(res, 401, { ok: false, error: 'bad or missing token' });
      this.lastPoll = Date.now();
      const b = await this.body(req, 4 << 20);
      if (!this.workflows) return this.json(res, 503, { ok: false, error: 'workflows are not available' });
      try {
        const w = this.workflows.add({ name: b.name, steps: b.steps, source: 'chrome' });
        return this.json(res, 200, { ok: true, workflow: { id: w.id, name: w.name, steps: w.steps.length } });
      } catch (e) { return this.json(res, 400, { ok: false, error: String(e.message || e) }); }
    }
    if (p === '/ext/result' && req.method === 'POST') {
      if (!this.authed(req, this.extToken)) return this.json(res, 401, { ok: false, error: 'bad or missing token' });
      this.lastPoll = Date.now();
      const b = await this.body(req, 40 << 20);
      const w = this.pending.get(b.id);
      if (w) { clearTimeout(w.timer); this.pending.delete(b.id); w.resolve(b.result || { ok: false, error: 'empty result' }); }
      return this.json(res, 200, { ok: true });
    }
    return this.json(res, 404, { ok: false, error: 'not found' });
  }

  /** Send one command to the Chrome extension and wait for its result. */
  ext(action, args, ms = 60000) {
    const id = crypto.randomBytes(8).toString('hex');
    const cmd = { id, action, args: args || {} };
    return new Promise((resolve) => {
      const timer = setTimeout(() => { this.pending.delete(id); this.queue = this.queue.filter((c) => c.id !== id); resolve({ ok: false, error: 'the Chrome extension did not answer in time' }); }, ms);
      this.pending.set(id, { resolve, timer });
      const w = this.waiters.shift();
      if (w) { clearTimeout(w.timer); this.json(w.res, 200, cmd); } else this.queue.push(cmd);
    });
  }

  /** POST /browser body -> reply. */
  async run(b) {
    const action = String((b && b.action) || '');
    // recorded workflows: one store for both browsers, so the target does not matter and no site is touched
    if (action === 'workflows_list' || action === 'workflow_get') return this.workflowAct(action, b || {});
    if (!ALL.has(action)) return { ok: false, error: 'unknown action "' + action + '"; one of ' + [...ALL, 'workflows_list', 'workflow_get'].join(', ') };
    let target = b.target;
    let note = '';
    if (target !== 'pane' && target !== 'chrome') {
      // no target named: the preferred browser; when it is not there, say so and use the other (ha-16607400:27)
      target = this.settings.v.preferredBrowser;
      if (target === 'chrome' && !this.extConnected()) { target = 'pane'; note = 'Chrome is not connected, so the built-in browser was used.'; }
    }
    if (target === 'chrome' && !this.extConnected()) return { ok: false, error: 'Chrome extension not connected' };
    const args = { ...b };
    const auto = args.auto === true;
    delete args.action; delete args.target; delete args.auto;
    try {
      // 2026-11-28: the chat's Auto mode (sent by the harness) works like Claude's "Automatically approve": no site
      // prompt (ha-12902446:5-21); Ask still asks the first time for each site
      const gate = auto ? '' : await this.gate(target, action, args);
      if (gate) return { ok: false, error: gate };
      const r = target === 'pane' ? await this.paneAct(action, args) : await this.chromeAct(action, args);
      if (r && r.ok === false) return r;
      return { ok: true, target, ...(note ? { note } : {}), ...r };
    } catch (e) {
      return { ok: false, target, error: String((e && e.message) || e) };
    }
  }

  workflowAct(action, b) {
    if (!this.workflows) return { ok: false, error: 'no recorded workflows on this computer' };
    if (action === 'workflows_list') return { ok: true, workflows: this.workflows.list() };
    const w = this.workflows.get(b.id);
    if (!w) return { ok: false, error: 'no workflow ' + JSON.stringify(String(b.id || '')) + '; workflows_list gives the ids' };
    return { ok: true, workflow: w,
      note: 'Steps the user recorded. Repeat them with the browser actions, reading each page first (pages change); a step '
        + 'whose text is "' + WF.SECRET + '" is one the user must do themselves.' };
  }

  async paneAct(action, args) {
    this.pane.busy++; this.pane.emit();
    try { return await this.pane.act(action, args); } finally { this.pane.busy--; this.pane.emit(); }
  }

  async chromeAct(action, args) {
    const r = await this.ext(action, args, action === 'navigate' ? 45000 : 30000);
    if (r && r.ok === false) return r;
    const out = { ...(r || {}) };
    delete out.ok;
    if (out.password_field && !out.note) out.note = PASSWORD_NOTE;
    return out;
  }

  /** Site approval (ha-12902446:28-31; ha-16607400:30): the first time the agent goes to or acts on a site, the user
   *  chooses Allow once (until the app quits) / Always allow (saved) / Don't allow. Returns an error text or ''. */
  async gate(target, action, args) {
    if (['tabs_list', 'tab_select', 'tab_close'].includes(action)) return '';
    let url = '';
    if (action === 'navigate' || action === 'tab_new') {
      if (action === 'tab_new' && !args.url) return '';
      url = toUrl(args.url) || '';
      if (!url) return 'only http and https addresses can be opened';
    } else if (target === 'pane') {
      const wc = this.pane.wc();
      url = wc ? wc.getURL() : '';
    } else {
      const r = await this.ext('current_url', {}, 15000);
      if (r && r.ok === false) return r.error;
      url = (r && r.url) || '';
    }
    let host = '';
    try { const u = new URL(url); if (u.protocol === 'http:' || u.protocol === 'https:') host = u.hostname; } catch { /* about:blank */ }
    if (!host) return '';
    const site = siteOf(host);
    if (this.settings.allowed(site)) return '';
    if (!this.asking.has(site)) {
      const p = this.dlg.then(() => (this.settings.allowed(site) ? 'once' : this.askFn(site, action, target)));
      this.dlg = p.catch(() => {});
      this.asking.set(site, p);
      p.finally(() => this.asking.delete(site));
    }
    const choice = await this.asking.get(site);
    if (choice === 'always') { this.settings.always(site, target); return ''; }
    if (choice === 'once') { this.settings.once.add(site); return ''; }
    return `the user did not allow ${site}`;
  }

  async dialogAsk(site, action, target) {
    const w = this.getWin();
    const where = target === 'chrome' ? 'in your Chrome browser' : 'in the built-in browser';
    const opts = {
      type: 'question', buttons: ['Allow once', 'Always allow', "Don't allow"], defaultId: 0, cancelId: 2, noLink: true,
      title: 'Site access', message: `Allow Arcnave to use ${site}?`,
      detail: `The agent wants to ${action === 'navigate' || action === 'tab_new' ? 'open' : 'act on'} ${site} ${where}.\n\n`
        + 'Allow once: until Arcnave is closed. Always allow: remembered (you can remove it in Settings).\n'
        + 'Arcnave never types passwords or payment details for you.',
    };
    if (w && !w.isVisible()) { try { w.flashFrame(true); } catch { /* no taskbar */ } }
    const r = w && w.isVisible() ? await dialog.showMessageBox(w, opts) : await dialog.showMessageBox(opts);
    return ['once', 'always', 'deny'][r.response] || 'deny';
  }
}

module.exports = { Pane, Broker, Settings, siteOf, toUrl, parseKeys, PARTITION, BROKER_PORT };
