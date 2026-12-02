// Arcnave in Chrome: the service worker. It pairs with the Arcnave desktop app's browser broker on this computer
// (apps/desktop/browser.cjs: GET /ext/poll gives the next command, POST /ext/result returns its result) and runs
// the same actions as the app's built-in browser in the user's Chrome.
//
// Method: Claude in Chrome (support.claude.com ha-12012173:52-85): chrome.tabs to open / switch / close tabs, tab
// groups to keep the agent's tabs apart, chrome.scripting to read page text, chrome.debugger (Chrome DevTools Protocol
// Input.dispatchMouseEvent / dispatchKeyEvent / insertText, Page.captureScreenshot) to click, type and take
// screenshots. Keep-alive: Chrome's "extension service worker lifecycle" docs (an extension API call resets the 30 s
// idle timer; chrome.alarms restarts the worker if Chrome stopped it).
// Record a workflow (ha-12012173:85-91, "click the record icon ..., perform the steps, stop recording, save the
// workflow"): the popup's Record / Stop / Save; the recorder (page.js arcPageRecorder) runs in the extension's isolated
// world of the recorded tabs, chrome.webNavigation (a permission Claude in Chrome also asks for, :70) adds the
// navigations the user made from the address bar, back / forward and reload; Save posts the steps to the app
// (POST /ext/workflow), which keeps them with the built-in browser's recordings.
import { arcPageRead, arcPageText, arcPageRefPoint, arcPageFocus, arcPageRecorder } from './page.js';

const MAX_W = 1280;
const PASSWORD_NOTE = 'This page asks for a password or other sign-in secret. Never type it: ask the user to sign in '
  + 'themselves in Chrome, then continue.';
let cfg = null;              // {url, token} from the popup
let looping = false;
let agentTab = null;         // the tab the agent works in
let groupId = null;          // the "Arcnave" tab group
let stoppedByUser = false;   // the user closed Chrome's debugging bar: the agent stops until Resume in the popup
const attached = new Set();
let rec;                     // the recording: undefined = not loaded yet; null = none; {nonce, tabs, windowId, lastTab, steps, started, stopped}
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const setStatus = (s) => chrome.storage.local.set({ status: { text: s, at: Date.now() } });

async function start() {
  await recLoad();
  const st = await chrome.storage.local.get(['pair', 'stopped']);
  cfg = st.pair && validPair(st.pair) ? st.pair : null;
  stoppedByUser = !!st.stopped;
  if (!cfg) { setStatus('Not paired'); return; }
  if (!looping) loop();
}

/** The pairing URL may only be this computer: the token is never sent anywhere else. */
export function validPair(p) {
  try {
    const u = new URL(p.url);
    return u.protocol === 'http:' && ['127.0.0.1', 'localhost', '[::1]'].includes(u.hostname) && !!u.port && /^[0-9a-f]{64}$/.test(p.token);
  } catch { return false; }
}

async function loop() {
  looping = true;
  try {
    while (cfg) {
      await chrome.runtime.getPlatformInfo();          // keeps the worker alive while it waits for commands
      const c = cfg;
      let r;
      try {
        r = await fetch(c.url + '/ext/poll', { headers: { Authorization: 'Bearer ' + c.token }, cache: 'no-store' });
      } catch {
        setStatus('Arcnave is not running on this computer');
        await sleep(5000);
        continue;
      }
      if (r.status === 401) { setStatus('The pairing code is wrong (copy it again from the app)'); await sleep(10000); continue; }
      setStatus(stoppedByUser ? 'Connected, stopped by you' : 'Connected');
      if (r.status !== 200) continue;                   // 204: nothing to do
      const cmd = await r.json().catch(() => null);
      if (!cmd || !cmd.id) continue;
      let result;
      try { result = { ok: true, ...(await run(cmd.action, cmd.args || {})) }; } catch (e) { result = { ok: false, error: String((e && e.message) || e) }; }
      await fetch(c.url + '/ext/result', { method: 'POST', headers: { Authorization: 'Bearer ' + c.token, 'Content-Type': 'application/json' },
        body: JSON.stringify({ id: cmd.id, result }) }).catch(() => {});
    }
  } finally { looping = false; }
}

/** Block SSRF targets (loopback, RFC 1918, link-local/metadata, CGNAT, .local/.internal, non-http(s)) (EXT-02). */
export function validateNavigationUrl(raw) {
  if (typeof raw !== 'string' || !raw.trim()) throw new Error('bad address');
  let u;
  try {
    u = new URL(/^[a-z][a-z0-9+.-]*:/i.test(raw) ? raw : 'https://' + raw);
  } catch {
    throw new Error('bad address');
  }
  if (u.protocol !== 'http:' && u.protocol !== 'https:') {
    throw new Error('only http and https addresses can be opened');
  }
  const host = u.hostname.toLowerCase().replace(/^\[|\]$/g, '').replace(/\.$/, '');
  if (!host) throw new Error('bad address');
  if (isBlockedHost(host)) {
    throw new Error('navigation to local, private, or metadata addresses is blocked');
  }
  return u.href;
}

export function isBlockedHost(rawHost) {
  const h = String(rawHost || '').toLowerCase().replace(/^\[|\]$/g, '').replace(/\.$/, '');
  if (!h) return true;
  if (h === 'localhost' || h.endsWith('.localhost') || h.endsWith('.local') || h.endsWith('.internal')
    || h.endsWith('.home.arpa') || h.endsWith('.lan') || h.endsWith('.intranet')
    || h === 'metadata.google.internal' || h === 'metadata.goog') {
    return true;
  }
  // IPv6 loopback / unspecified / link-local / ULA / IPv4-mapped
  if (h.includes(':')) {
    if (h === '::1' || h === '::' || h === '0:0:0:0:0:0:0:1' || h === '0:0:0:0:0:0:0:0') return true;
    if (/^(fe[89ab][0-9a-f]:|fc[0-9a-f]{2}:|fd[0-9a-f]{2}:)/i.test(h)) return true;
    const mapped = h.match(/^::ffff:([0-9.]+|[0-9a-f]{1,4}:[0-9a-f]{1,4})$/i);
    if (mapped) {
      if (mapped[1].includes('.')) return isBlockedIPv4(mapped[1]);
      const [hi, lo] = mapped[1].split(':').map((x) => parseInt(x, 16));
      if (!Number.isNaN(hi) && !Number.isNaN(lo)) {
        return isBlockedIPv4(`${(hi >> 8) & 255}.${hi & 255}.${(lo >> 8) & 255}.${lo & 255}`);
      }
      return true;
    }
    return false;
  }
  if (/^\d+$/.test(h)) return true; // raw integer IP
  if (/^\d{1,3}(\.\d{1,3}){3}$/.test(h)) return isBlockedIPv4(h);
  return false;
}

function isBlockedIPv4(ip) {
  const parts = ip.split('.').map(Number);
  if (parts.length !== 4 || parts.some((n) => !Number.isInteger(n) || n < 0 || n > 255)) return true;
  const [a, b] = parts;
  if (a === 0 || a === 10 || a === 127) return true;                     // 0.0.0.0/8, 10.0.0.0/8, 127.0.0.0/8
  if (a === 169 && b === 254) return true;                               // 169.254.0.0/16 link-local & cloud metadata
  if (a === 172 && b >= 16 && b <= 31) return true;                      // 172.16.0.0/12
  if (a === 192 && b === 168) return true;                               // 192.168.0.0/16
  if (a === 100 && b >= 64 && b <= 127) return true;                     // 100.64.0.0/10 CGNAT
  return false;
}

/** Whether a parsed key event can read/write/alter a sensitive field and must pass guardFocus() (EXT-01). */
export function needsFocusGuard(k) {
  if (!k) return true;
  if (k.text) return true;
  if ((k.mods & 7) !== 0) return true; // Alt/Ctrl/Meta shortcuts (e.g. ctrl+v, ctrl+c, ctrl+x, ctrl+a)
  return k.key === 'Backspace' || k.key === 'Delete' || k.key === 'Insert';
}

if (typeof chrome !== 'undefined' && chrome.runtime) {
  chrome.runtime.onInstalled.addListener(() => { chrome.alarms.create('arcnave-keepalive', { periodInMinutes: 0.5 }); start(); });
  chrome.runtime.onStartup.addListener(() => { chrome.alarms.create('arcnave-keepalive', { periodInMinutes: 0.5 }); start(); });
  chrome.alarms.onAlarm.addListener((a) => { if (a.name === 'arcnave-keepalive') start(); });
  chrome.storage.onChanged.addListener((ch, area) => { if (area === 'local' && (ch.pair || ch.stopped)) start(); });
  chrome.tabs.onRemoved.addListener((id) => { attached.delete(id); if (id === agentTab) agentTab = null; });
  chrome.debugger.onDetach.addListener((src, reason) => {
    attached.delete(src.tabId);
    // the user pressed Cancel on "Arcnave started debugging this browser": that is the user taking over
    if (reason === 'canceled_by_user') { stoppedByUser = true; chrome.storage.local.set({ stopped: true }); }
  });
  start();
}

/* ------------------------------------------------------------------ tabs */
async function tabOf(id) { try { return await chrome.tabs.get(id); } catch { return null; } }

/** The agent's tab: the one it opened or chose; else the tab the user is looking at (the work "on the page you're
 *  already on", ha-16607400:19). `create` opens a new tab when there is none. */
async function current(create) {
  if (agentTab != null) { const t = await tabOf(agentTab); if (t) return t; agentTab = null; }
  const [t] = await chrome.tabs.query({ active: true, lastFocusedWindow: true });
  if (t && /^https?:/.test(t.url || '')) { agentTab = t.id; return t; }
  if (!create) return t || null;
  return newTab('about:blank');
}

async function newTab(url) {
  const t = await chrome.tabs.create({ url, active: true });
  agentTab = t.id;
  try {
    const g = groupId != null ? await chrome.tabGroups.get(groupId).then(() => groupId, () => null) : null;
    groupId = await chrome.tabs.group(g != null ? { tabIds: [t.id], groupId: g } : { tabIds: [t.id] });
    if (g == null) await chrome.tabGroups.update(groupId, { title: 'Arcnave', color: 'green' });
  } catch { /* groups not available in this window */ }
  return t;
}

async function waitLoad(tabId, ms = 20000) {
  const end = Date.now() + ms;
  await sleep(200);
  while (Date.now() < end) {
    const t = await tabOf(tabId);
    if (!t || t.status === 'complete') return t;
    await sleep(200);
  }
  return tabOf(tabId);
}

const row = (t) => ({ id: t.id, url: t.url || '', title: t.title || '', loading: t.status === 'loading', active: t.id === agentTab, in_arcnave_group: groupId != null && t.groupId === groupId });

/* ------------------------------------------------------------------ page helpers */
async function inPage(tabId, func, arg) {
  const [r] = await chrome.scripting.executeScript({ target: { tabId }, func, args: [arg || {}] });
  return r && r.result;
}

/** Check whether a tab belongs to Arcnave's active agentTab or tab group (SEC-33). */
export function isOwnedTab(t, curAgentTab = agentTab, curGroupId = groupId) {
  if (!t || typeof t.id !== 'number') return false;
  return t.id === curAgentTab || (curGroupId != null && t.groupId === curGroupId);
}

async function cdp(tabId, method, params) {
  if (stoppedByUser) throw new Error('The user stopped Arcnave in Chrome. Ask them before using Chrome again.');
  // SEC-33: restrict CDP attachment strictly to owned/active http(s) tabs
  const t = await tabOf(tabId);
  if (!t || !isOwnedTab(t)) {
    throw new Error('Refusing debugger attachment to a tab outside Arcnave control.');
  }
  if (t.url && t.url !== 'about:blank' && !/^https?:/i.test(t.url)) {
    throw new Error('Refusing debugger attachment to a non-web tab.');
  }
  if (!attached.has(tabId)) { await chrome.debugger.attach({ tabId }, '1.3'); attached.add(tabId); }
  return chrome.debugger.sendCommand({ tabId }, method, params || {});
}

async function scaleOf(tabId) {
  const v = await inPage(tabId, () => ({ w: window.innerWidth, h: window.innerHeight }));
  return { s: Math.min(1, MAX_W / Math.max(1, v.w)), w: v.w, h: v.h };
}

async function info(tab, extra) {
  const t = (await tabOf(tab.id)) || tab;
  const out = { id: t.id, url: t.url || '', title: t.title || '', loading: t.status === 'loading', ...extra };
  try { if (await inPage(t.id, () => !!document.querySelector('input[type="password"]'))) out.note = PASSWORD_NOTE; } catch { /* not scriptable */ }
  return out;
}

/** Fail-closed focus guard across all frames (EXT-01): blocks sensitive fields, cross-origin iframes, and script errors. */
async function guardFocus(tabId) {
  let frames;
  try {
    frames = await chrome.scripting.executeScript({ target: { tabId, allFrames: true }, func: arcPageFocus });
  } catch {
    throw new Error('Cannot verify focused element safety on this page. Refusing to send input.');
  }
  if (!Array.isArray(frames) || !frames.length) {
    throw new Error('Cannot verify focused element safety on this page. Refusing to send input.');
  }
  for (const fr of frames) {
    const f = fr && fr.result;
    if (!f || f.sensitive) {
      throw new Error('The focused field is a password, payment or one-time-code field. Arcnave never types these: ask the user to type it themselves.');
    }
  }
  const top = frames.find((fr) => fr.frameId === 0) || frames[0];
  const topTag = top && top.result && String(top.result.tag || '').toLowerCase();
  if (topTag === 'iframe' || topTag === 'frame') {
    throw new Error('Focus is inside an embedded frame. Arcnave refuses to type into iframes to protect sensitive fields.');
  }
}

function b64(buf) {
  const b = new Uint8Array(buf);
  let s = '';
  for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode.apply(null, b.subarray(i, i + 0x8000));
  return btoa(s);
}

/* keys: "Enter", "ctrl+a", "shift+Tab Tab" -> CDP Input.dispatchKeyEvent (modifiers: Alt 1, Ctrl 2, Meta 4, Shift 8) */
const NAMED = { enter: ['Enter', 'Enter', 13, '\r'], return: ['Enter', 'Enter', 13, '\r'], tab: ['Tab', 'Tab', 9], esc: ['Escape', 'Escape', 27],
  escape: ['Escape', 'Escape', 27], backspace: ['Backspace', 'Backspace', 8], delete: ['Delete', 'Delete', 46], del: ['Delete', 'Delete', 46],
  space: [' ', 'Space', 32, ' '], up: ['ArrowUp', 'ArrowUp', 38], arrowup: ['ArrowUp', 'ArrowUp', 38], down: ['ArrowDown', 'ArrowDown', 40],
  arrowdown: ['ArrowDown', 'ArrowDown', 40], left: ['ArrowLeft', 'ArrowLeft', 37], arrowleft: ['ArrowLeft', 'ArrowLeft', 37],
  right: ['ArrowRight', 'ArrowRight', 39], arrowright: ['ArrowRight', 'ArrowRight', 39], home: ['Home', 'Home', 36], end: ['End', 'End', 35],
  pageup: ['PageUp', 'PageUp', 33], pagedown: ['PageDown', 'PageDown', 34], insert: ['Insert', 'Insert', 45] };
const MODBIT = { alt: 1, ctrl: 2, control: 2, meta: 4, cmd: 4, command: 4, win: 4, super: 4, shift: 8 };
function parseKeys(s) {
  const out = [];
  for (const combo of String(s || '').trim().split(/\s+/).filter(Boolean)) {
    const parts = combo.split('+').filter(Boolean);
    let mods = 0, k = '';
    for (const p of parts) { const m = MODBIT[p.toLowerCase()]; if (m && parts.length > 1) mods |= m; else k = p; }
    if (!k) continue;
    let d = NAMED[k.toLowerCase()];
    if (!d && /^f([1-9]|1[0-2])$/i.test(k)) { const n = Number(k.slice(1)); d = ['F' + n, 'F' + n, 111 + n]; }
    if (!d && k.length === 1) {
      const up = k.toUpperCase();
      const key = mods & 8 ? up : k;
      d = [key, /[a-z]/i.test(k) ? 'Key' + up : /\d/.test(k) ? 'Digit' + k : '', up.charCodeAt(0), key];
    }
    if (!d) continue;
    const plain = (mods & 7) === 0;
    out.push({ key: d[0], code: d[1], vk: d[2], text: plain && d[3] ? d[3] : '', mods });
  }
  return out;
}

/* ------------------------------------------------------------------ actions (same names as the built-in browser) */
async function run(action, a) {
  if (stoppedByUser && action !== 'current_url' && action !== 'tabs_list') {
    throw new Error('The user stopped Arcnave in Chrome. Ask them before using Chrome again.');
  }
  // while the user records, the agent waits: its clicks would be recorded as the user's
  if ((await recLoad()) && !rec.stopped && action !== 'current_url' && action !== 'tabs_list') {
    throw new Error('The user is recording a workflow in Chrome. Wait until they stop recording, or use the built-in browser.');
  }
  switch (action) {
    case 'current_url': { const t = await current(false); return { url: (t && t.url) || '' }; }
    case 'tabs_list': {
      const all = await chrome.tabs.query({});
      const [front] = await chrome.tabs.query({ active: true, lastFocusedWindow: true });
      const mine = all.filter((t) => t.id === agentTab || (groupId != null && t.groupId === groupId) || (front && t.id === front.id));
      return { tabs: mine.map((t) => ({ ...row(t), user_front_tab: !!front && t.id === front.id })) };
    }
    case 'tab_new': {
      const targetUrl = a.url ? validateNavigationUrl(a.url) : 'about:blank';
      const t = await newTab(targetUrl);
      return info(await waitLoad(t.id) || t);
    }
    case 'tab_select': {
      const t = await tabOf(Number(a.id));
      if (!t) throw new Error('no tab ' + a.id);
      const [front] = await chrome.tabs.query({ active: true, lastFocusedWindow: true });
      const allowed = isOwnedTab(t) || (front && t.id === front.id && /^https?:/i.test(t.url || ''));
      if (!allowed) throw new Error('tab ' + a.id + ' is not managed by Arcnave');
      await chrome.tabs.update(t.id, { active: true });
      agentTab = t.id;
      return info(t);
    }
    case 'tab_close': {
      const id = Number(a.id) || agentTab;
      const t = await tabOf(id);
      if (!t) throw new Error('no tab ' + a.id);
      if (!isOwnedTab(t)) throw new Error('tab ' + id + ' is not managed by Arcnave');
      await chrome.tabs.remove(id);
      if (id === agentTab) agentTab = null;
      return { closed: id };
    }
  }
  const tab = await current(action === 'navigate');
  if (!tab) throw new Error('no tab to work in: open one with tab_new or navigate');
  const id = tab.id;
  switch (action) {
    case 'navigate': {
      const url = validateNavigationUrl(a.url);
      await chrome.tabs.update(id, { url, active: true });
      return info(await waitLoad(id) || tab);
    }
    case 'back': await chrome.tabs.goBack(id).catch(() => {}); return info(await waitLoad(id) || tab);
    case 'forward': await chrome.tabs.goForward(id).catch(() => {}); return info(await waitLoad(id) || tab);
    case 'reload': await chrome.tabs.reload(id); return info(await waitLoad(id) || tab);
    case 'screenshot': {
      await chrome.tabs.update(id, { active: true });             // a background tab is not painted
      const v = await scaleOf(id);
      const shot = await cdp(id, 'Page.captureScreenshot', { format: 'png' });
      const bmp = await createImageBitmap(await (await fetch('data:image/png;base64,' + shot.data)).blob());
      const tw = Math.round(v.w * v.s);
      const th = Math.round(bmp.height * tw / bmp.width);
      const c = new OffscreenCanvas(tw, th);
      c.getContext('2d').drawImage(bmp, 0, 0, tw, th);
      const png = await (await c.convertToBlob({ type: 'image/png' })).arrayBuffer();
      const t = await tabOf(id);
      return { image_png_b64: b64(png), width: tw, height: th, scale: v.s, url: (t && t.url) || '', title: (t && t.title) || '' };
    }
    case 'click': {
      let x, y;
      if (a.ref != null) {
        const p = await inPage(id, arcPageRefPoint, { ref: a.ref });
        if (!p || p.error) throw new Error((p && p.error) || 'no such ref');
        x = p.x; y = p.y;
      } else {
        if (!Number.isFinite(a.x) || !Number.isFinite(a.y)) throw new Error('click needs x and y (screenshot pixels) or a ref');
        const v = await scaleOf(id);
        x = a.x / v.s; y = a.y / v.s;
      }
      const button = a.button === 'right' || a.button === 'middle' ? a.button : 'left';
      await cdp(id, 'Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
      for (let i = 1; i <= (a.double ? 2 : 1); i++) {
        await cdp(id, 'Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button, clickCount: i });
        await cdp(id, 'Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button, clickCount: i });
      }
      return info(await waitLoad(id, 10000) || tab, { clicked: { x: Math.round(x), y: Math.round(y) } });
    }
    case 'type': {
      if (typeof a.text !== 'string' || !a.text) throw new Error('type needs text');
      await guardFocus(id);
      await cdp(id, 'Input.insertText', { text: a.text });
      return { typed: a.text.length, url: tab.url || '' };
    }
    case 'key': {
      const keys = parseKeys(a.keys);
      if (!keys.length) throw new Error('key needs keys, like "Enter" or "ctrl+a"');
      if (keys.some(needsFocusGuard)) await guardFocus(id);
      const times = Math.min(100, Math.max(1, Number(a.repeat) || 1));
      for (let r = 0; r < times; r++) {
        for (const k of keys) {
          const base = { key: k.key, code: k.code, windowsVirtualKeyCode: k.vk, nativeVirtualKeyCode: k.vk, modifiers: k.mods };
          await cdp(id, 'Input.dispatchKeyEvent', { ...base, type: k.text ? 'keyDown' : 'rawKeyDown', ...(k.text ? { text: k.text, unmodifiedText: k.text } : {}) });
          await cdp(id, 'Input.dispatchKeyEvent', { ...base, type: 'keyUp' });
        }
      }
      return info(await waitLoad(id, 10000) || tab);
    }
    case 'scroll': {
      const v = await scaleOf(id);
      const x = Number.isFinite(a.x) ? a.x / v.s : v.w / 2;
      const y = Number.isFinite(a.y) ? a.y / v.s : v.h / 2;
      const d = 100 * Math.min(20, Math.max(1, Number(a.amount) || 3));
      const dir = String(a.direction || 'down').toLowerCase();
      // CDP wheel deltas follow the DOM: positive deltaY scrolls down
      await cdp(id, 'Input.dispatchMouseEvent', { type: 'mouseWheel', x, y, deltaX: dir === 'right' ? d : dir === 'left' ? -d : 0, deltaY: dir === 'down' ? d : dir === 'up' ? -d : 0 });
      await sleep(350);
      const pos = await inPage(id, () => ({ x: window.scrollX, y: window.scrollY }));
      return { url: tab.url || '', scroll_x: Math.round(pos.x * v.s), scroll_y: Math.round(pos.y * v.s) };
    }
    case 'read_page': {
      const r = await inPage(id, arcPageRead, { max: a.max, withText: a.text !== false, textMax: a.text_max });
      if (r && r.password_field) r.note = PASSWORD_NOTE;
      return r;
    }
    case 'find': {
      if (!String(a.query || '').trim()) throw new Error('find needs a query');
      const r = await inPage(id, arcPageRead, { query: a.query, max: Math.min(50, a.max || 20) });
      return { url: r.url, matches: r.elements, scale: r.scale };
    }
    case 'get_text': {
      const r = await inPage(id, arcPageText, { max: a.max });
      if (r && r.password_field) r.note = PASSWORD_NOTE;
      return r;
    }
    default: throw new Error('unknown action ' + action);
  }
}

/* ------------------------------------------------------------------ record a workflow */
const REC_MAX = 500;
const webUrl = (u) => (/^https?:/i.test(u || '') ? u : '');

async function recLoad() {
  if (rec === undefined) { const s = await chrome.storage.local.get('rec'); if (rec === undefined) rec = s.rec || null; }
  return rec;
}
async function recKeep() {
  await chrome.storage.local.set({ rec: rec || null });
  chrome.action.setBadgeText({ text: rec && !rec.stopped ? 'REC' : '' }).catch(() => {});
  chrome.action.setBadgeBackgroundColor({ color: '#b3261e' }).catch(() => {});
}
const recState = () => ({ recording: !!rec && !rec.stopped, stopped: !!rec && !!rec.stopped, steps: rec ? rec.steps.length : 0,
  last: rec && rec.steps.length ? rec.steps[rec.steps.length - 1].action : '' });
const recOn = (tabId) => !!rec && !rec.stopped && rec.tabs.includes(tabId);

function recPush(step) {
  if (!rec || rec.steps.length >= REC_MAX || !step || typeof step.action !== 'string') return;
  const prev = rec.steps[rec.steps.length - 1];
  if (prev && step.action === 'navigate' && prev.action === 'navigate' && prev.url === step.url) return;
  rec.steps.push(step);
  recKeep();
}

async function recInject(tabId) {
  if (!recOn(tabId)) return;
  try { await chrome.scripting.executeScript({ target: { tabId }, func: arcPageRecorder, args: [{ nonce: rec.nonce, via: 'chrome' }] }); } catch { /* chrome:// or the Web Store: not scriptable */ }
}

async function recStart(tabId) {
  await recLoad();
  if (rec && !rec.stopped) return recState();
  const t = tabId ? await tabOf(tabId) : (await chrome.tabs.query({ active: true, lastFocusedWindow: true }))[0];
  if (!t || !/^https?:/.test(t.url || '')) throw new Error('Open the web page the workflow starts on, then press Record.');
  const nonce = Array.from(crypto.getRandomValues(new Uint8Array(12)), (b) => b.toString(16).padStart(2, '0')).join('');
  rec = { nonce, tabs: [t.id], windowId: t.windowId, lastTab: t.id, steps: [{ action: 'navigate', url: t.url }], started: new Date().toISOString(), stopped: false };
  await recKeep();
  await recInject(t.id);
  return recState();
}

async function recStop() {
  await recLoad();
  if (!rec || rec.stopped) return recState();
  await sleep(150);                                   // steps already on their way from the page
  for (const id of rec.tabs) {
    try {
      const [r] = await chrome.scripting.executeScript({ target: { tabId: id }, func: arcPageRecorder, args: [{ stop: true }] });
      for (const s of (r && Array.isArray(r.result) ? r.result : [])) recPush(s);
    } catch { /* tab gone or not scriptable */ }
  }
  rec.stopped = true;
  await recKeep();
  return recState();
}

async function recSave(name) {
  await recLoad();
  if (!rec) throw new Error('Nothing is being recorded.');
  if (!rec.stopped) await recStop();
  if (!cfg) { const st = await chrome.storage.local.get('pair'); cfg = st.pair && validPair(st.pair) ? st.pair : null; }
  if (!cfg) throw new Error('Pair with the Arcnave app first. The recording is kept here until then.');
  let r;
  try {
    r = await fetch(cfg.url + '/ext/workflow', { method: 'POST', headers: { Authorization: 'Bearer ' + cfg.token, 'Content-Type': 'application/json' },
      body: JSON.stringify({ name: String(name || '').slice(0, 100), steps: rec.steps }) });
  } catch { throw new Error('Arcnave is not running on this computer. Open it and press Save again.'); }
  const j = await r.json().catch(() => ({}));
  if (!r.ok || !j.ok) throw new Error(j.error || 'The app did not save it (' + r.status + ').');
  rec = null;
  await recKeep();
  return { ...recState(), saved: j.workflow };
}

async function recDiscard() {
  await recLoad();
  if (rec && !rec.stopped) for (const id of rec.tabs) chrome.scripting.executeScript({ target: { tabId: id }, func: arcPageRecorder, args: [{ stop: true }] }).catch(() => {});
  rec = null;
  await recKeep();
  return recState();
}

if (typeof chrome !== 'undefined' && chrome.runtime) {
  // navigations the user made outside the page: address bar, bookmarks, back / forward, reload (link clicks and form
  // submits are already the click / key step that caused them)
  chrome.webNavigation.onCommitted.addListener(async (d) => {
    if (d.frameId !== 0 || !(await recLoad()) || !recOn(d.tabId)) return;
    const q = d.transitionQualifiers || [];
    if (q.includes('forward_back')) recPush({ action: 'navigate', url: d.url });
    else if (d.transitionType === 'reload') recPush({ action: 'reload', url: d.url });
    else if (['typed', 'generated', 'auto_bookmark', 'keyword', 'start_page'].includes(d.transitionType) || q.includes('from_address_bar')) recPush({ action: 'navigate', url: d.url });
  });
  chrome.webNavigation.onDOMContentLoaded.addListener(async (d) => { if (d.frameId === 0 && (await recLoad()) && recOn(d.tabId)) recInject(d.tabId); });
  // a tab the user opens in the recorded window (or from a recorded tab) is recorded too
  chrome.tabs.onCreated.addListener(async (t) => {
    if (!(await recLoad()) || rec.stopped || !(rec.tabs.includes(t.openerTabId) || t.windowId === rec.windowId)) return;
    rec.tabs.push(t.id);
    recPush({ action: 'tab_new', url: webUrl(t.pendingUrl || t.url) });
  });
  chrome.tabs.onActivated.addListener(async ({ tabId }) => {
    if (!(await recLoad()) || !recOn(tabId) || tabId === rec.lastTab) return;
    rec.lastTab = tabId;
    const t = await tabOf(tabId);
    recPush({ action: 'tab_select', url: webUrl(t && t.url) });
  });

  chrome.runtime.onMessage.addListener((m, sender, reply) => {
    if (!m || typeof m.type !== 'string') return false;
    // the popup's "Let Arcnave use Chrome again" (after the user cancelled Chrome's debugging bar)
    if (m.type === 'resume') { stoppedByUser = false; chrome.storage.local.set({ stopped: false }); reply({ ok: true }); return false; }
    // a step from the recorder in a recorded tab (content scripts only reach the extension's own pages and this worker)
    if (m.type === 'arcnave-rec') {
      recLoad().then(() => {
        if (sender.id === chrome.runtime.id && sender.tab && sender.frameId === 0 && recOn(sender.tab.id) && m.nonce === rec.nonce) recPush(m.step);
      });
      return false;
    }
    // Record / Stop / Save / Discard / state: only from the extension's own pages (the popup), never from a web page
    const own = sender.id === chrome.runtime.id && typeof sender.url === 'string' && sender.url.startsWith(chrome.runtime.getURL(''));
    if (!own || !m.type.startsWith('rec-')) return false;
    const job = m.type === 'rec-start' ? recStart(Number(m.tabId) || 0) : m.type === 'rec-stop' ? recStop() : m.type === 'rec-save' ? recSave(m.name)
      : m.type === 'rec-discard' ? recDiscard() : recLoad().then(recState);
    job.then((v) => reply({ ok: true, ...v }), (e) => reply({ ok: false, error: String((e && e.message) || e), ...recState() }));
    return true;                                        // the reply comes later
  });
}
