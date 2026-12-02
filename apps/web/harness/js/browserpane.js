// Built-in browser panel (2026-11-28, parity audit C 76-81). Claude's built-in browser opens "in the side panel next
// to your task" and the user watches Claude open sites, read, click and type (support.claude.com ha-16607400:6); links
// in the transcript open in the same panel. In the desktop app the page itself is a native view (apps/desktop/
// browser.cjs, a WebContentsView in its own persistent session); this panel draws the toolbar and tab strip and
// reserves the space, and keeps the native view's bounds on the panel's viewport (ResizeObserver). In a browser
// (no window.arcnaveDesktop.browser) the panel says it is a desktop-app feature.
//
//   import { mountBrowserPane, toggleBrowserPane, openInBrowserPane } from './browserpane.js';
//   mountBrowserPane(document.querySelector('.shell'));   // once; a flex row gets the panel as its last child
//   toggleBrowserPane();                                    // header button
//   openInBrowserPane('https://example.com');               // a link
// Events on document: 'arcnave:browserpane' {detail: {open}} when the panel opens or closes;
// 'arcnave:workflow-saved' {detail: {workflow}} after a recording is saved.
// Record a workflow (2026-11-28 W2; Claude in Chrome "Record a workflow", ha-12012173:85-91: click the record icon,
// perform the steps, stop recording, save it): the Record button in the toolbar, a strip while recording with Stop, then
// a name field with Save / Discard (Electron has no window.prompt).
// No dependencies; styles in ../browserpane.css (load it next to comet.css / premium.css).

const api = () => (window.arcnaveDesktop && window.arcnaveDesktop.browser) || null;

let root = null;        // <aside class="bp">
let view = null;        // the viewport the native view covers
let addr = null;
let tabsEl = null;
let banner = null;
let recBar = null;      // the recording strip (recording / name it / saved)
let recName = null;
let savedMsg = '';      // "Saved ..." shown for a moment after Save
let savedTimer = 0;
let btn = {};
let open = false;
let state = null;
let raf = 0;
let editing = false;    // the address bar keeps what the user is typing
let sent = '';          // the last rect sent (show is called only when it changes)
let dialogMo = null;
let savingRec = false;

const SVG = {
  back: '<path d="M15 18l-6-6 6-6"/>',
  fwd: '<path d="M9 18l6-6-6-6"/>',
  reload: '<path d="M20 11a8 8 0 1 0-2.3 5.7"/><path d="M20 4v7h-7"/>',
  stop: '<path d="M6 6l12 12M18 6L6 18"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  close: '<path d="M6 6l12 12M18 6L6 18"/>',
  globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>',
  rec: '<circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="3.5" fill="currentColor" stroke="none"/>',
  recstop: '<rect x="7" y="7" width="10" height="10" rx="1.5" fill="currentColor" stroke="none"/>',
};
const ico = (n, s = 16) => `<svg width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${SVG[n]}</svg>`;

function h(tag, attrs = {}, html = '') {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === 'class') e.className = v;
    else if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else e.setAttribute(k, v);
  }
  if (html) e.innerHTML = html;
  return e;
}

/** Build the panel inside `container` (default: the app's .shell, else <body>). Safe to call more than once. */
export function mountBrowserPane(container) {
  if (root) return root;
  const host = container || document.querySelector('.shell') || document.body;
  const d = getComputedStyle(host).display;
  root = h('aside', { class: 'bp' + (/flex|grid/.test(d) && host !== document.body ? '' : ' bp-fixed'), 'aria-label': 'Browser', hidden: '' });

  const head = h('div', { class: 'bp-head' });
  tabsEl = h('div', { class: 'bp-tabs', role: 'tablist' });
  btn.newTab = h('button', { class: 'bp-icon', type: 'button', title: 'New tab', 'aria-label': 'New tab', onclick: () => { const b = api(); if (b) b.newTab('').then(() => { addr.focus(); }); } }, ico('plus'));
  btn.close = h('button', { class: 'bp-icon', type: 'button', title: 'Close the browser', 'aria-label': 'Close the browser', onclick: () => toggleBrowserPane(false) }, ico('close'));
  head.append(tabsEl, btn.newTab, btn.close);

  const bar = h('div', { class: 'bp-bar' });
  btn.back = h('button', { class: 'bp-icon', type: 'button', title: 'Back', 'aria-label': 'Back', onclick: () => api() && api().back() }, ico('back'));
  btn.fwd = h('button', { class: 'bp-icon', type: 'button', title: 'Forward', 'aria-label': 'Forward', onclick: () => api() && api().forward() }, ico('fwd'));
  btn.reload = h('button', { class: 'bp-icon', type: 'button', title: 'Reload', 'aria-label': 'Reload', onclick: () => { const b = api(); if (!b) return; if (state && state.loading && b.stop) b.stop(); else b.reload(); } }, ico('reload'));
  const form = h('form', { class: 'bp-addr', onsubmit: (e) => { e.preventDefault(); const v = addr.value.trim(); if (v && api()) { api().navigate(v); editing = false; addr.blur(); } } });
  addr = h('input', { type: 'text', spellcheck: 'false', autocomplete: 'off', 'aria-label': 'Address', placeholder: 'Search or type a web address' });
  addr.addEventListener('focus', () => { editing = true; addr.select(); });
  addr.addEventListener('blur', () => { editing = false; render(); });
  addr.addEventListener('keydown', (e) => { if (!e.isComposing && e.key === 'Escape') { editing = false; addr.blur(); } });
  form.append(h('span', { class: 'bp-addr-ico' }, ico('globe', 14)), addr);
  btn.rec = h('button', { class: 'bp-icon bp-rec-btn', type: 'button', title: 'Record a workflow', 'aria-label': 'Record a workflow', 'aria-pressed': 'false', onclick: () => recordClick() }, ico('rec'));
  bar.append(btn.back, btn.fwd, btn.reload, form, btn.rec);

  // the agent is using the browser: say so, with Take over (the user stops it; ha-16607400:33)
  banner = h('div', { class: 'bp-agent', hidden: '' });
  recBar = h('div', { class: 'bp-recbar', hidden: '', role: 'status' });
  view = h('div', { class: 'bp-view' });

  root.append(head, bar, banner, recBar, view);
  host.append(root);

  const b = api();
  if (!b) {
    view.append(h('div', { class: 'bp-note' }, '<strong>The built-in browser is in the Arcnave desktop app.</strong><span>Open Arcnave on your computer to browse here and let Arcnave use websites for you.</span>'));
    for (const k of ['back', 'fwd', 'reload', 'newTab', 'rec']) btn[k].disabled = true;
    addr.disabled = true;
    return root;
  }
  b.onState((s) => { state = s; render(); });
  b.onReveal(() => toggleBrowserPane(true));
  b.state().then((s) => { if (s) { state = s; render(); } });
  // the native view follows the viewport's box
  new ResizeObserver(sync).observe(view);
  window.addEventListener('resize', sync);
  // a native view is drawn above the page: while a dialog is open the view steps aside, or it would cover the dialog
  dialogMo = new MutationObserver(sync);
  return root;
}

function covered() { return !!document.querySelector('dialog[open]'); }

function sync() {
  if (raf) return;
  raf = requestAnimationFrame(() => {
    raf = 0;
    const b = api();
    if (!b || !root) return;
    if (!open || covered()) { if (sent || (state && state.visible)) { sent = ''; b.hide(); } return; }
    const r = view.getBoundingClientRect();
    if (r.width < 2 || r.height < 2) return;
    const rect = { x: Math.round(r.left), y: Math.round(r.top), width: Math.round(r.width), height: Math.round(r.height) };
    const key = JSON.stringify(rect);
    if (key === sent && state && state.visible) return;
    sent = key;
    b.show(rect);
  });
}

function label(t) {
  if (t.title) return t.title;
  if (!t.url || t.url === 'about:blank') return 'New tab';
  try { return new URL(t.url).hostname; } catch { return t.url; }
}

function render() {
  if (!root || !state) return;
  btn.back.disabled = !state.canGoBack;
  btn.fwd.disabled = !state.canGoForward;
  btn.reload.innerHTML = ico(state.loading ? 'stop' : 'reload');
  btn.reload.title = state.loading ? 'Loading' : 'Reload';
  if (!editing) addr.value = state.url && state.url !== 'about:blank' ? state.url : '';
  // tabs
  tabsEl.textContent = '';
  for (const t of state.tabs || []) {
    const tab = h('div', { class: 'bp-tab' + (t.active ? ' is-active' : '') + (t.loading ? ' is-loading' : ''), role: 'tab', 'aria-selected': String(!!t.active), title: t.url || '' });
    const name = h('button', { class: 'bp-tab-name', type: 'button', onclick: () => api().selectTab(t.id) });
    name.textContent = label(t);
    const x = h('button', { class: 'bp-tab-x', type: 'button', 'aria-label': 'Close tab', title: 'Close tab', onclick: (e) => { e.stopPropagation(); api().closeTab(t.id); } }, ico('close', 12));
    tab.append(name, x);
    tabsEl.append(tab);
  }
  renderRec();
  // agent banner
  if (state.takenOver) {
    banner.hidden = false;
    banner.className = 'bp-agent is-paused';
    banner.innerHTML = '<span>You have taken over. Arcnave will not use this browser.</span>';
    banner.append(h('button', { type: 'button', class: 'bp-chip', onclick: () => api().takeOver(false) }, 'Let Arcnave continue'));
  } else if (state.agentActive) {
    banner.hidden = false;
    banner.className = 'bp-agent';
    banner.innerHTML = '<span class="bp-dot"></span><span>Arcnave is using this browser</span>';
    banner.append(h('button', { type: 'button', class: 'bp-chip', onclick: () => api().takeOver(true) }, 'Take over'));
  } else banner.hidden = true;
  // the banner moves the viewport: the native view follows on the next frame
  sync();
}

/* ---------------- record a workflow ---------------- */
const recState = () => (state && state.recording) || { on: false, stopped: false, steps: 0 };

function recordClick() {
  const b = api();
  if (!b) return;
  const r = recState();
  if (r.on) b.recordStop();
  else if (!r.stopped) { savedMsg = ''; b.recordStart(); }
}

function defaultName() {
  const t = state && (state.tabs || []).find((x) => x.active);
  const d = new Date();
  const when = d.toLocaleDateString(undefined, { day: 'numeric', month: 'short' }) + ' ' + d.toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' });
  return ((t && t.title) ? t.title.slice(0, 60) + ' ' : 'Workflow ') + when;
}

async function recordSave() {
  const b = api();
  if (!b || savingRec) return;
  savingRec = true;
  try {
    const name = (recName && recName.value.trim()) || defaultName();
    const r = await b.recordSave(name);
    if (r && r.ok) {
      savedMsg = `Saved "${r.workflow.name}" (${r.workflow.steps.length} steps). Ask Arcnave to run it any time.`;
      document.dispatchEvent(new CustomEvent('arcnave:workflow-saved', { detail: { workflow: r.workflow } }));
    } else savedMsg = (r && r.error) || 'The workflow could not be saved.';
    clearTimeout(savedTimer);
    savedTimer = setTimeout(() => { savedMsg = ''; renderRec(); }, 4000);
    recName = null;
    renderRec();
  } finally {
    savingRec = false;
  }
}

function renderRec() {
  if (!recBar || !btn.rec) return;
  const r = recState();
  btn.rec.innerHTML = ico(r.on ? 'recstop' : 'rec');
  btn.rec.classList.toggle('is-on', r.on);
  btn.rec.setAttribute('aria-pressed', String(r.on));
  btn.rec.title = r.on ? 'Stop recording' : 'Record a workflow';
  btn.rec.setAttribute('aria-label', btn.rec.title);
  btn.rec.disabled = r.stopped;
  const was = recBar.dataset.mode || '';
  const mode = r.on ? 'on' : r.stopped ? 'name' : savedMsg ? 'saved' : '';
  recBar.hidden = !mode;
  recBar.dataset.mode = mode;
  if (mode === 'on') {
    recBar.className = 'bp-recbar is-on';
    const n = r.steps === 1 ? '1 step' : r.steps + ' steps';
    if (was !== 'on') {
      recBar.textContent = '';
      recBar.append(h('span', { class: 'bp-recdot' }), h('span', { class: 'bp-rectext' }),
        h('button', { type: 'button', class: 'bp-chip', onclick: () => api() && api().recordStop() }, 'Stop'));
    }
    recBar.querySelector('.bp-rectext').textContent = `Recording your steps: ${n}. Passwords and card numbers are never recorded.`;
  } else if (mode === 'name') {
    if (was !== 'name') {
      recBar.className = 'bp-recbar is-name';
      recBar.textContent = '';
      const f = h('form', { class: 'bp-recform', onsubmit: (e) => { e.preventDefault(); recordSave(); } });
      recName = h('input', { type: 'text', maxlength: '100', 'aria-label': 'Workflow name', placeholder: 'Name this workflow', spellcheck: 'false' });
      recName.value = defaultName();
      f.append(recName, h('button', { type: 'submit', class: 'bp-chip is-primary' }, 'Save'),
        h('button', { type: 'button', class: 'bp-chip', onclick: () => { recName = null; api() && api().recordDiscard(); } }, 'Discard'));
      recBar.append(f);
      setTimeout(() => { if (recName) { recName.focus(); recName.select(); } }, 0);
    }
  } else if (mode === 'saved') {
    recBar.className = 'bp-recbar';
    recBar.textContent = savedMsg;
  } else recBar.textContent = '';
  if (was !== mode) sync();             // the strip moved the viewport: the native view follows
}

/** Open or close the panel (force = true / false), toggles without an argument. Returns the new state. */
export function toggleBrowserPane(force) {
  if (!root) mountBrowserPane();
  open = typeof force === 'boolean' ? force : !open;
  root.hidden = !open;
  document.documentElement.classList.toggle('bp-open', open);
  document.dispatchEvent(new CustomEvent('arcnave:browserpane', { detail: { open } }));
  const b = api();
  if (b) {
    if (open) {
      if (dialogMo) dialogMo.observe(document.body, { subtree: true, attributes: true, attributeFilter: ['open'] });
      sync();
      b.state().then((s) => { if (s && !(s.tabs || []).length) b.newTab('').then(() => addr && addr.focus()); });
    } else {
      if (dialogMo) dialogMo.disconnect();
      sent = '';
      b.hide();
    }
  }
  return open;
}

export const isBrowserPaneOpen = () => open;

/** Open `url` in a new tab of the panel (opens the panel). Outside the desktop app: a normal new browser tab. */
export function openInBrowserPane(url) {
  const b = api();
  if (!b) { window.open(url, '_blank', 'noopener'); return; }
  toggleBrowserPane(true);
  b.newTab(String(url));
}
