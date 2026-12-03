// Arcnave harness UI: sign-in, app shell, routing (#/ and #/c/<id>), chat controller (send, stream, stop, edit,
// regenerate, retry, feedback), citations hover card, health banner, keyboard shortcuts, drag and drop.
import { api, streamRun, setCsrf, onSignedOut, TERMINAL } from './api.js';
import { newRun, reduce, runFromEvents, pendingApprovals } from './reducer.js';
import { UserTurn, RunView } from './runview.js';
import { Composer } from './composer.js';
import { Sidebar } from './sidebar.js';
import { Panel } from './panel.js';
import { openMemory, openSettings, openShortcuts, confirmDialog, applyMotion, projectDialog, shareDialog, promptDialog, scheduleDialog } from './dialogs.js';
import { Pages, openPalette } from './pages.js';
import { el, iconBtn, toast, initTooltips, menu, closeMenu, greeting, store, spinner, fmtTokens, fmtDuration } from './util.js';
import { icon, logo, wordmark } from './icons.js';
import { desktop, initDesktop, pickFolder, forgetFolder, folderName, vmSwitch } from './desktop.js';
import { gatherBurst } from './fx.js';
import { mountBrowserPane, toggleBrowserPane, isBrowserPaneOpen } from './browserpane.js';
import { setTheme } from '../../brand/js/theme.js';

const $root = document.getElementById('root');
const S = {
  user: null, threads: [], tid: null, title: '', pinned: false,
  folder: null,                   // the open chat's folder, or the folder a new chat will work in (desktop app)
  projects: [], project: null,    // Claude-style projects; the open chat's project, or the one a new chat goes in
  turns: [],                      // [{kind:'user', view:UserTurn} | {kind:'ai', view:RunView}]
  live: null,                     // {view, run, abort:AbortController, tid}
  stick: true, loadSeq: 0,
  lastTop: 0, autoScrolling: false, dragging: false,   // scroll follow (see the scroller listeners in build())
};
let ui = null;

/* ================================================================== boot */
async function boot() {
  initDesktop();
  applyMotion(); applyZoom();
  initTooltips();
  onSignedOut(() => { if (S.user) { toast('Your session ended. Please sign in again.'); } signOutLocal(); });
  try {
    const me = await api('/api/me');
    setCsrf(me.csrf);
    startApp(me);
  } catch (e) {
    if (e.status === 401) showLogin();
    else showFatal(e);
  }
  // 2026-11-29 audit U1: tell js/boot-guard.js the app is up, so it does not replace the page (HTML spec / MDN error)
  try { window.__arcnaveReady && window.__arcnaveReady(); } catch { /* no guard */ }
}

function showFatal(e) {
  $root.textContent = '';
  const box = el('main', 'login');
  const card = el('div', 'login-card');
  card.append(logo(44, 'rich'), el('h1', 'login-title', 'Cannot reach the harness'),
    el('p', 'login-sub', e.message || 'The server did not answer.'));
  const b = el('button', 'an-btn an-btn--primary an-btn--lg an-btn--block', 'Try again'); b.type = 'button';
  b.addEventListener('click', () => location.reload());
  card.appendChild(b);
  box.appendChild(card);
  $root.appendChild(box);
}

/* ================================================================== sign in */
let localLoginTried = false;
async function tryLocalLogin() {
  // ARCNAVE 2026-11-07 (audit F24): in the desktop app the local bridge has a per-launch password that the app hands
  // to this page (desktop/main.cjs auth:local); sign in with it instead of asking. Anything else shows the form.
  // Tried once per page load, so a 401 after a successful sign-in cannot loop back here.
  const d = window.arcnaveDesktop;
  if (localLoginTried || !d || typeof d.localLogin !== 'function') return false;
  localLoginTried = true;
  try {
    const cred = await d.localLogin();
    if (!cred || !cred.password) return false;
    const r = await api('/api/auth/login', { method: 'POST', body: { login: cred.login, password: cred.password } });
    setCsrf(r.csrf);
    const me = await api('/api/me');
    setCsrf(me.csrf);
    startApp(me);
    return true;
  } catch { return false; }
}

async function showLogin() {
  S.user = null;
  ui = null;
  if (await tryLocalLogin()) return;
  document.title = 'Sign in · Arcnave';
  $root.textContent = '';
  const page = el('main', 'login');
  const card = el('div', 'login-card');
  const brand = el('div', 'login-brand');
  brand.append(logo(48, 'rich'), wordmark('en', 132));
  const h = el('h1', 'login-title', 'Welcome back');
  const sub = el('p', 'login-sub', 'Sign in to your Arcnave workspace.');
  const form = el('form', 'login-form'); form.noValidate = true;
  const f1 = field('Username', 'text', 'username');
  const f2 = field('Password', 'password', 'current-password');
  const eye = iconBtn('eye', 'Show password', { size: 18, cls: 'ib pw-eye' });
  eye.addEventListener('click', () => {
    const show = f2.input.type === 'password';
    f2.input.type = show ? 'text' : 'password';
    eye.replaceChildren(icon(show ? 'eyeOff' : 'eye', { size: 18 }));
    eye.setAttribute('aria-label', show ? 'Hide password' : 'Show password');
    eye.dataset.tip = show ? 'Hide password' : 'Show password';     // the hover tip read "Show password" while shown
  });
  f2.wrap.querySelector('.field-box').appendChild(eye);
  const errEl = el('p', 'an-banner an-banner--err login-err'); errEl.setAttribute('role', 'alert'); errEl.hidden = true;
  const btn = el('button', 'an-btn an-btn--primary an-btn--lg an-btn--block login-btn'); btn.type = 'submit';
  btn.append(el('span', '', 'Sign in'));
  form.append(f1.wrap, f2.wrap, errEl, btn);
  card.append(brand, h, sub, form);
  const foot = el('p', 'login-foot');
  foot.append(icon('lock', { size: 14 }), el('span', '', 'Runs on your own machine. Your chats and files stay here.'));
  page.append(card, foot);
  $root.appendChild(page);
  f1.input.focus();
  form.addEventListener('submit', async (e) => {
    e.preventDefault();
    const login = f1.input.value.trim(), password = f2.input.value;
    errEl.hidden = true;
    if (!login || !password) { errEl.textContent = 'Enter your username and password.'; errEl.hidden = false; (login ? f2 : f1).input.focus(); return; }
    btn.disabled = true; btn.classList.add('busy');
    btn.replaceChildren(spinner(16), el('span', '', 'Signing in…'));
    try {
      const d = await api('/api/auth/login', { method: 'POST', body: { login, password } });
      setCsrf(d.csrf);
      const me = await api('/api/me');
      setCsrf(me.csrf);
      startApp(me);
    } catch (er) {
      errEl.textContent = er.status === 401 ? 'That username and password do not match.' : (er.message || 'Could not sign in.');
      errEl.hidden = false;
      btn.disabled = false; btn.classList.remove('busy');
      btn.replaceChildren(el('span', '', 'Sign in'));
      f2.input.select();
    }
  });
}

function field(label, type, autocomplete) {
  const wrap = el('div', 'an-field');
  const id = 'f-' + autocomplete;
  const l = el('label', 'an-label', label); l.htmlFor = id;
  const box = el('div', 'field-box');
  const input = el('input', 'an-input'); input.id = id; input.type = type; input.autocomplete = autocomplete;
  input.autocapitalize = 'none'; input.spellcheck = false;
  box.appendChild(input);
  wrap.append(l, box);
  return { wrap, input };
}

async function signOut() {
  try { await api('/api/auth/logout', { method: 'POST' }); } catch (e) { /* already gone */ }
  signOutLocal();
}

let appAbort = null;
const appTimers = [];
function addAppInterval(fn, ms) { const id = setInterval(fn, ms); appTimers.push(id); return id; }

function signOutLocal() {
  if (appAbort) { appAbort.abort(); appAbort = null; }
  while (appTimers.length) clearInterval(appTimers.pop());
  if (S.live) { computerUseOff(S.live); S.live.abort.abort(); S.live = null; }
  S.turns.forEach((t) => t.view.destroy && t.view.destroy());
  S.turns = []; S.tid = null;
  lastAiView = null;
  if (follow.raf) { cancelAnimationFrame(follow.raf); follow.raf = 0; follow.v = 0; }
  if (findUi) { try { findUi.close(); } catch { /* gone */ } findUi = null; }
  ui = null;
  history.replaceState(null, '', '#/');
  showLogin();
}

/* ================================================================== shell */
function startApp(me) {
  if (appAbort) appAbort.abort();
  while (appTimers.length) clearInterval(appTimers.pop());
  appAbort = new AbortController();
  const { signal } = appAbort;
  S.user = me;
  $root.textContent = '';
  const shell = el('div', 'shell');
  shell.dataset.sb = innerWidth < 900 ? 'closed' : (store.get('sidebar', 'open'));

  const sidebar = new Sidebar({
    user: me,
    onNew: () => newChat(null),
    onFolder: (p) => newChat(p),
    onProject: (id) => { if (innerWidth < 900) setSidebar(false); location.hash = '#/p/' + id; },
    onNewProject: () => editProject(null),
    onNav: (name) => { location.hash = '#/' + name; },
    onSearch: () => { if (innerWidth < 900) setSidebar(false); openPalette(pageCtx); },
    onEditProject: (id) => editProject(S.projects.find((x) => x.id === id)),
    onDeleteProject: (id) => deleteProject(id),
    onOpenFolder: async () => { const f = await pickFolder(); if (f) { ui.sidebar.render(); newChat(f.path); } },
    onRevealFolder: async (p) => { if (!(desktop && await desktop.revealFolder(p))) toast('Could not open that folder on this computer.'); },
    onForgetFolder: (p) => { forgetFolder(p); ui.sidebar.render(); if (!S.tid && S.folder === p) newChat(null); },
    onCollapse: () => setSidebar(false),
    onExpand: () => setSidebar(true),
    search: async (q) => (await api('/api/threads?q=' + encodeURIComponent(q))).threads,
    onRename: (id, title) => renameThread(id, title),
    projectMoveItems: (tid, cur) => projectMoveItems(tid, cur),
    onShare: (tid) => shareChat(tid),
    onPin: (id, pinned) => pinThread(id, pinned),
    onDelete: (id, title) => deleteThread(id, title),
    onMemory: () => { if (innerWidth < 900) setSidebar(false); openMemory(); },
    onSettings: () => { if (innerWidth < 900) setSidebar(false); openSettings({ onChange: () => {} }); },
    onShortcuts: () => { if (innerWidth < 900) setSidebar(false); openShortcuts(); },
    onSignOut: () => signOut(),
  });
  const scrim = el('div', 'sb-scrim');
  scrim.addEventListener('click', () => setSidebar(false));
  const pages = new Pages(pageCtx);

  const main = el('main', 'main');
  main.id = 'main';
  const top = el('header', 'topbar');
  const openSb = iconBtn('panelLeft', 'Open sidebar', { size: 18, cls: 'ib tb-sb' });
  openSb.addEventListener('click', () => setSidebar(true));
  const newBtn = iconBtn('squarePen', 'New chat', { size: 18, cls: 'ib tb-new' });
  newBtn.addEventListener('click', () => newChat(null));
  const backBtn = iconBtn('arrowLeft', 'Back', { size: 18, cls: 'ib tb-back' });
  backBtn.addEventListener('click', () => (history.length > 1 ? history.back() : newChat(null)));
  // 2026-11-29 owner ("all projects with back symbol proper ah reasoning pani place panu"): a page's way back sits at
  // the start of the window bar, where a chat's back arrow is, so "back" is in one place in every view (Apple HIG,
  // Navigation bars: the back button is at the leading edge of the bar; Material 3 top app bar: the navigation icon
  // comes first). The page's title then starts the page under the bar, with no extra row above it.
  const pageBack = el('a', 'tb-pageback'); pageBack.hidden = true;
  const crumb = el('button', 'tb-crumb'); crumb.type = 'button'; crumb.hidden = true;
  crumb.addEventListener('click', () => { if (S.project) location.hash = '#/p/' + S.project; else if (S.folder) newChat(S.folder); });   // a project's crumb opens its page (its box and chats)
  const titleBtn = el('button', 'tb-title'); titleBtn.type = 'button';
  titleBtn.setAttribute('aria-haspopup', 'menu');
  // Claude's header (owner 2026-11-18): the title carries a chevron and opens the chat's menu (Pin, Rename, folder,
  // Delete); the separate "..." button goes
  titleBtn.addEventListener('click', () => titleMenu(titleBtn));
  titleBtn.dataset.tip = 'Chat options';
  const spacer = el('span', 'tb-spacer');
  // "…" on the right (Perplexity: the chat's details, then Pin / Rename / folder / Delete)
  const moreBtn = iconBtn('more', 'Chat options', { size: 18, cls: 'ib tb-more' });
  moreBtn.setAttribute('aria-haspopup', 'menu');
  moreBtn.addEventListener('click', () => titleMenu());
  // Claude's header (owner 2026-11-18): a row of panel buttons on the right, each opening the right bar at its own
  // view and lit while that view is open; the list icon toggles the bar itself. Only views Arcnave has (no terminal).
  const panelBtn = el('button', 'ib tb-panel'); panelBtn.type = 'button';
  panelBtn.setAttribute('aria-label', 'Details'); panelBtn.dataset.tip = 'Details';
  panelBtn.setAttribute('aria-controls', 'panel');
  panelBtn.append(icon('list', { size: 18 }));
  const panelTab = (tab, ic, label) => {
    const b = el('button', 'ib tb-panel tb-ptab'); b.type = 'button';
    b.setAttribute('aria-label', label); b.dataset.tip = label; b.dataset.tab = tab;
    b.append(icon(ic, { size: 18 }), el('span', 'tb-badge'));
    b.addEventListener('click', () => {
      if (ui.panel.isOpen && ui.panel.tab === tab && !ui.panel.detail) togglePanel(false);
      else openPanelWith({ tab });
    });
    return b;
  };
  const srcBtn = panelTab('sources', 'bookOpen', 'Sources');
  const filesBtn = panelTab('files', 'folder', 'Files');
  const tbGroup = el('div', 'tb-group');
  panelBtn.addEventListener('click', () => {
    // a folded summary card comes back first (wide screens); otherwise the side panel
    // wide: the button shows or hides the summary card beside the chat (owner 2026-11-01: no second, bigger panel
    // with the same Sources / Files); narrow (no room for the card): the side panel
    // 2026-11-18 bug (owner: "right mela irukra collapse icon stale"): this said 960 px, but the card only shows from
    // 1440 px of chat area (harness.css @container main), so between the two the button toggled nothing
    // 2026-11-18: the button opens the Details panel at every width (Claude's right bar); the wide-screen card hides
    // while it is open (comet.css)
    if (ui.panel.isOpen && ui.panel.tab === 'overview' && !ui.panel.detail) { store.set('rightBar', 'closed'); togglePanel(false); }
    else { store.set('rightBar', 'open'); openPanelWith({ tab: 'overview' }); }
  });
  tbGroup.append(panelBtn, srcBtn, filesBtn);
  // the questions of a long chat (ChatGPT's table of contents, 2026-06-08); shown from three questions on
  const tocBtn = iconBtn('messageSquare', 'Questions in this chat', { size: 18 }); tocBtn.classList.add('tb-toc'); tocBtn.hidden = true;
  tocBtn.dataset.tip = 'Questions in this chat';
  tocBtn.addEventListener('click', () => openToc(tocBtn));
  setInterval(() => { tocBtn.hidden = !S.tid || S.turns.filter((t) => t.kind === 'user').length < 3; }, 1000);
  const ghostBtn = iconBtn('ghost', 'Incognito chat', { size: 18, cls: 'ib tb-ghost' });
  ghostBtn.addEventListener('click', () => { location.hash = S.incognito ? '#/' : '#/incognito'; });
  const shareBtn = el('button', 'tb-share'); shareBtn.type = 'button';
  shareBtn.append(icon('share', { size: 16 }), el('span', '', 'Share'));
  shareBtn.addEventListener('click', () => S.tid && shareChat(S.tid));
  // the built-in browser pane beside the chat (Claude desktop's browser pane, ha-16607400), desktop app only
  const webPaneBtn = iconBtn('globe', 'Browser', { size: 18, cls: 'ib tb-panel tb-browser' });
  webPaneBtn.hidden = !desktop;
  webPaneBtn.addEventListener('click', () => toggleBrowserPane());
  document.addEventListener('arcnave:browserpane', (e) => {   // dispatched on document without bubbles: a window listener never heard it
    const on = !!(e.detail && e.detail.open);
    webPaneBtn.classList.toggle('on', on);
    // 2026-11-28 owner ("browser open pana screen mesy ah iruku"): the browser and Details both took the right side and
    // squeezed the chat into a strip. Claude opens its browser "in the side panel next to your task" (ha-16607400:6):
    // one side panel at a time, so opening the browser puts Details away (the rightBar choice is kept) and back.
    if (on && ui.panel && ui.panel.isOpen) { ui.panel.hide(); ui.shell.classList.remove('panel-open'); litPanelBtns(); }
  });
  top.append(openSb, newBtn, backBtn, pageBack, crumb, titleBtn, spacer, tocBtn, ghostBtn, shareBtn, moreBtn, webPaneBtn, tbGroup);
  // the VM switch lives in the window's own bar, next to the window controls, on every page (owner 2026-11-01: it moved
  // into the chat header on chat pages)
  // 2026-11-18 owner: "vm on off button thukiru" (the app's model is a cloud API now): no VM pill in the window bar
  const vmBtn = null;
  if (vmBtn) { const bar = el('div', 'winbar'); bar.appendChild(vmBtn); document.body.appendChild(bar); }

  const banner = el('div', 'banner-slot');
  const scroller = el('div', 'scroller');
  scroller.id = 'scroller';
  const column = el('div', 'column');
  const landing = el('section', 'landing');
  const thread = el('div', 'thread');
  thread.setAttribute('role', 'log');
  thread.setAttribute('aria-label', 'Conversation');
  // the chat and, on wide screens, a summary card on the right (Perplexity desktop: Artifacts / Sources / Usage)
  const body = el('div', 't-body');
  const aside = el('aside', 't-aside'); aside.hidden = true;
  aside.setAttribute('aria-label', 'This chat');
  body.append(thread, aside);
  column.append(landing, body);
  scroller.appendChild(column);
  const jump = el('button', 'jump'); jump.type = 'button'; jump.setAttribute('aria-label', 'Jump to the latest');
  jump.appendChild(icon('arrowDown', { size: 18 }));
  // 2026-11-25 (audit B1, "page break scroll"): the task list and live line no longer stick over the thread. While a
  // run works and the reader has scrolled up, this button says what is happening ("Step 2 of 4 · ...") the way MUI
  // Chat's scroll-to-bottom button carries an unseen count (mui.com/x/react-chat/behavior/scrolling).
  const jumpText = el('span', 'jump-text'); jump.appendChild(jumpText);
  jump.hidden = true;
  jump.addEventListener('click', () => { S.stick = true; scrollToEnd(true); });
  const jumpLabel = () => {
    const live = !jump.hidden && thread.querySelector('.turn-ai.live');
    let t = '';
    // a docked card whose turn left the page (another chat opened) goes with it
    for (const c of [...planDock.children]) if (!c._owner || !c._owner.isConnected) c.remove();
    dockShell.classList.toggle('has-plan', !!planDock.querySelector('.plan-card:not([hidden]):not(.leaving)'));
    if (live) {
      const pl = planDock.firstElementChild ? planDock : live;
      const items = pl.querySelectorAll('.plan-item'), now = pl.querySelector('.plan-item.now .plan-text');
      const done = pl.querySelectorAll('.plan-item.done').length;
      const act = live.querySelector('.act-label');
      t = items.length && now ? `Step ${Math.min(done + 1, items.length)} of ${items.length} · ${now.textContent.trim()}`
        : (act && act.textContent.trim()) || 'Working…';
    }
    if (jumpText.textContent !== t) jumpText.textContent = t;
    jump.classList.toggle('has-text', !!t);
    jump.setAttribute('aria-label', t ? `${t}. Jump to the latest` : 'Jump to the latest');
  };
  addAppInterval(jumpLabel, 600);
  const dock = el('div', 'dock');
  const composer = new Composer({
    onSubmit: (m) => send(m), onStop: () => stop(),
    onFolder: (p) => { S.folder = p; ui.sidebar.setActive(null, p); if (!S.tid) ui.landing.querySelector('.hero-title').textContent = heroText(); },
    signal,
  });
  // the running task list, docked on the composer (RunView.renderTodos moves its card here while the turn works)
  const planDock = el('div', 'plan-dock');
  // 2026-11-26 (owner's Perplexity screenshot, "AI composer ye highlight aana mari"): the tray and the composer sit in
  // one shell that turns into a tinted panel while a task list is up (Perplexity's queued follow-up panel)
  const dockShell = el('div', 'dock-shell');
  dockShell.append(planDock, composer.el);
  dock.append(jump, dockShell);
  composer.loadModels();            // the model picker's rows (harness `models`)
  // 2026-11-28 (owner: "even in auto allow kekuthu"): a mode picked while an answer runs reaches that run at once
  // (Claude Code: the mode selector works during a session, permission-modes.md:166-235); plan waits for the next message
  composer.onPermChange = async (mode) => {
    const live = S.live;
    if (!live || !live.run.id) return;
    try {
      const r = await api(`/api/runs/${live.run.id}/permission_mode`, { method: 'POST', body: { mode } });
      if (r && r.next_message) toast('This mode starts with your next message.');
      else if (r && r.ok && mode === 'auto' && r.mode !== 'auto') toast('Auto runs as Ask here: commands are not isolated in this chat.');
    } catch { /* the run ended meanwhile */ }
  };
  // computer use: Esc anywhere (desktop app) stops the answer, as the in-app Stop does
  try { window.arcnaveDesktop && window.arcnaveDesktop.computerUse && window.arcnaveDesktop.computerUse.onStop(() => stop()); } catch { /* older app */ }
  // 2026-11-29: docked on the right while the agent uses the screen (main.cjs cuDock): the narrow layout, the right bar
  // closed so the chat and its steps fill the panel, and the "using your computer" bar along the bottom (Claude desktop)
  try {
    window.arcnaveDesktop && window.arcnaveDesktop.computerUse && window.arcnaveDesktop.computerUse.onDock
      && window.arcnaveDesktop.computerUse.onDock((on) => {
        document.documentElement.classList.toggle('is-cu-dock', on);
        if (on && ui.panel.isOpen) togglePanel(false);
        if (on && innerWidth < 900) setSidebar(false);
      });
  } catch { /* older app */ }
  // 2026-11-29 audit H4: a background service (harness, bridge, model adapter) that stopped is told, not hidden
  // (Electron crash-reporting tutorial "Reacting to crashes at runtime"; desktop local.cjs supervise() sends local:state)
  try {
    const names = { harness: 'The answer engine', bridge: 'The app service', adapter: 'The model adapter' };
    window.arcnaveDesktop && window.arcnaveDesktop.onLocalState && window.arcnaveDesktop.onLocalState((s) => {
      const who = (s && names[s.name]) || 'A background service';
      if (s && s.state === 'restarted') toast(`${who} stopped and was restarted. A running answer may need Retry.`, { ms: 6000 });
      else if (s && s.state === 'failed') toast(`${who} stopped and could not be restarted. Close and reopen Arcnave.`, { kind: 'error', ms: 15000 });
    });
  } catch { /* older app */ }
  const drop = el('div', 'drop');
  const dropCard = el('div', 'drop-card');
  dropCard.append(icon('upload', { size: 28 }), el('strong', '', 'Drop files to add them'), el('span', '', 'PDF, images, Office and OpenDocument files, EPUB, text and code · up to 30 MB each'));
  drop.appendChild(dropCard);
  drop.hidden = true;
  main.append(top, banner, scroller, pages.el, dock, drop);

  const panel = new Panel({ onClose: () => { store.set('rightBar', 'closed'); togglePanel(false); }, webOn: () => !!(ui.composer && ui.composer.web), overview: (box, go) => renderOverview(box, go), onView: () => { if (ui) litPanelBtns(); } });
  const panelScrim = el('div', 'pn-scrim');
  panelScrim.addEventListener('click', () => togglePanel(false));

  shell.append(sidebar.el, scrim, main, panelScrim, panel.el);
  $root.appendChild(shell);
  sidebar.setRail(shell.dataset.sb === 'closed' && innerWidth >= 900);
  ui = { shell, sidebar, pages, main, top, backBtn, pageBack, moreBtn, crumb, titleBtn, panelBtn, srcBtn, filesBtn, tbGroup, banner, scroller, column, landing, thread, aside, jump, dock, dockShell, planDock, composer, panel, drop, ghostBtn, shareBtn };
  updateTopTools();
  if (desktop) mountBrowserPane(shell);
  // Agent mode (Perplexity: Computer): the home question changes and the glyphs gather into the logo
  composer.onKind = (k) => {
    main.classList.toggle('is-agent', k === 'agent');
    if (S.tid) return;
    landing.querySelector('.hero-title').textContent = heroText();
    if (k === 'agent') gatherBurst(landing, landing.querySelector('.hero-logo'));
  };
  main.classList.toggle('is-agent', composer.kind() === 'agent');

  // Stick to the bottom while an answer streams, the way StackBlitz's use-stick-to-bottom (used by the Vercel AI chat
  // templates) does it: any scroll UP by the reader lets go at once (wheel, touch, keys, scrollbar drag), and only
  // reaching the bottom again sticks. The old rule ("within 80 px of the bottom = stuck") pulled a small trackpad
  // scroll straight back down on the next token, so the reader could not scroll while a chat was answering.
  const letGo = () => {
    if (!S.stick) return;
    S.stick = false;
    ui.jump.hidden = !S.tid || scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight <= 4;   // nothing below: no button
  };
  scroller.addEventListener('wheel', (e) => { if (e.deltaY < 0) letGo(); }, { passive: true });
  scroller.addEventListener('touchmove', () => {
    if (scroller.scrollTop < S.lastTop) letGo();
  }, { passive: true });
  scroller.addEventListener('keydown', (e) => { if (['ArrowUp', 'PageUp', 'Home'].includes(e.key)) letGo(); });
  scroller.addEventListener('pointerdown', (e) => { if (e.target === scroller) S.dragging = true; });   // the scrollbar
  addEventListener('pointerup', () => { S.dragging = false; }, { signal });
  scroller.addEventListener('scroll', () => {
    const top = scroller.scrollTop;
    const gap = scroller.scrollHeight - top - scroller.clientHeight;
    // 2026-11-25 (audit B6): when the finished task list is removed the content gets shorter and the browser clamps
    // scrollTop; that is not the reader scrolling up (use-stick-to-bottom ignores scroll caused by a resize), so the
    // chat kept following and the action row under a finished answer comes into view by itself.
    const shrunk = scroller.scrollHeight < (S.lastHeight || 0) - 1;
    S.lastHeight = scroller.scrollHeight;
    if (top < S.lastTop - 1 && !shrunk && (S.dragging || !S.autoScrolling)) letGo();   // moved up, and not by us
    // back at the bottom: follow again, but only when the reader came DOWN to it (use-stick-to-bottom). 2026-11-19 owner
    // "end scroll bounce aaguthu": a trackpad scroll up from the bottom starts with moves of 1-3 px, still within 4 px
    // of the end, so this line stuck again right after letGo() and the next token pulled the view back down.
    if (gap <= 4 && top >= S.lastTop) S.stick = true;
    S.lastTop = top;
    S.autoScrolling = false;
    ui.jump.hidden = S.stick || !S.tid || gap <= 4;
  }, { passive: true });
  // 2026-11-29 owner (touchpad, "jumping at end in reply end, artifact irukra edathula fast scrolling"): a scroll recorder
  // on the owner's touchpad showed the page following the fingers 1:1, and the only moves of its own came when the
  // thread changed height while stuck to the bottom (a picture iframe settling 525->422 px, the window or a side pane
  // resizing the column: 3558->7059 px), when the spring glided 3,000 px down on its own. use-stick-to-bottom keeps
  // its spring for streamed growth and takes a separate `resize` animation that can be 'instant'; here a height change
  // while no answer streams keeps the bottom at once, and only a streaming answer still glides.
  new ResizeObserver(() => { if (S.stick) scrollToEnd(!S.live); }).observe(thread);

  // "Save as artifact" under a visual: the file goes into this chat's files (ha-13979539:20)
  addEventListener('arcnave:save-visual', async (e) => {
    if (!ui || !S.tid) { toast('Send a message first.'); return; }
    try { const r = await api(`/api/threads/${S.tid}/save`, { method: 'POST', body: e.detail }); toast(`Saved as ${r.path}`); refreshPanel(); openFile(r.path); }
    catch (er) { toast('Could not save: ' + er.message); }
  }, { signal });
  setupDrop(main);
  setupKeys(signal);
  setupHealth(signal);
  buildLanding();
  refreshThreads();
  addEventListener('hashchange', route, { signal });
  // the box's "Web off" chip opens Settings at Capabilities, where the Web switch lives (composer.js renderChips)
  addEventListener('arcnave:settings', (e) => { if (!ui) return; openSettings({ onChange: () => {}, section: (e.detail && e.detail.section) || 'general' }); }, { signal });
  route();
}

/** What the pages and the search palette (js/pages.js) may read and do. */
const pageCtx = {
  threads: () => S.threads,
  projects: () => S.projects,
  go: (hash) => { if (location.hash === hash) route(); else location.hash = hash; },
  search: async (q) => (await api('/api/threads?q=' + encodeURIComponent(q))).threads,
  onNew: () => newChat(null),
  onProject: (id) => { location.hash = '#/p/' + id; },
  // 2026-11-29 owner ("new chat click pana en main layout ku poguthu? project page la ye AI composer kaatanum, keela
  // project chat kaatanumla?"): a new chat in a project starts on the project's own page, whose box is under the name
  // and whose chats are under the box (Claude: "Once your project is set up, you can initiate chats with Claude within
  // the project"; the knowledge base "on the right side of your project's main page", ha-9519177:9-11)
  onNewChatIn: (id) => {
    if (location.hash === '#/p/' + id && ui.pages.name === 'project') { ui.composer.focus(); return; }
    location.hash = '#/p/' + id;
  },
  /** The project page asks for the message box: it is moved into `host` and set up for a new chat in the project. */
  mountProjectComposer: (pid, folder, host) => {
    // the page is drawn again (a file added, starred): the box moves back with what is typed in it, and keeps the focus
    // where it is
    const again = S.boxOn === pid;
    S.boxOn = pid;
    S.project = pid; ui.sidebar.activeProject = pid;
    S.folder = folder || null;
    if (!again) {
      S.incognito = false; ui.composer.incognito = false;
      ui.composer.resetChatOpts();
      ui.composer.setFolder(S.folder);
      ui.composer.setModel(store.get('model', '') || ui.composer.defaultModel, { remember: false });
      restoreDraft('new');
    }
    host.appendChild(ui.composer.el);
    ui.composer.setPlaceholder('landing');
    if (!again) ui.composer.focus();
  },
  /** A page's way back ("All projects"), shown at the start of the window bar (see setPageBack). */
  setPageBack: (label, hash) => setPageBack(label, hash),
  onNewProject: () => editProject(null),
  onEditProject: (id) => editProject(S.projects.find((x) => x.id === id)),
  onMoveChat: (tid, pid) => moveChat(tid, pid),
  projectMoveItems: (tid, cur) => projectMoveItems(tid, cur),
  refreshProjects: () => refreshProjects(),
  refreshThreads: () => refreshThreads(),
  onShare: (tid) => shareChat(tid),
  onSchedule: (s) => scheduleDialog({ schedule: s, models: ui.composer.models, pickFolder: desktop ? pickFolder : null, folderName }),
  openArtifact: (a) => openArtifact(a),
  models: () => ui.composer.models,
  // a recorded workflow runs as a message with the browser tool on (the model reads it with workflow_get)
  onRunWorkflow: (w) => {
    newChat(null);
    ui.composer.tools.browser = w.source === 'chrome' ? 'chrome' : 'pane';
    ui.composer.renderChips();
    ui.composer.setText(`Run my recorded workflow "${w.name}" (id ${w.id}) in the browser: read it with workflow_get, then do its steps. Ask me when a step needs my sign-in or a secret.`);
  },
  promptText: (title, text) => promptDialog({ title, text, multiline: true, ok: 'Add' }),
  onDeleteProject: (id) => deleteProject(id),
  onPin: (id, pinned) => pinThread(id, pinned),
  onDelete: (id, title) => deleteThread(id, title),
  onMemory: () => openMemory(),
  onInstructions: () => openSettings({ onChange: () => {}, section: 'instructions' }),
  // Claude's "Try" on a skill starts a chat with it; here the box gets "/name " (the harness loads a skill named that way)
  onTrySkill: (name) => { newChat(null); ui.composer.input.value = '/' + name + ' '; ui.composer.input.dispatchEvent(new Event('input', { bubbles: true })); ui.composer.focus(); },
  commands: () => commandList(),
};
// 2026-11-29: Settings > Skills (dialogs.js) asks for the same "Try" through an event
window.addEventListener('arcnave:try-skill', (e) => { if (typeof e.detail === 'string' && e.detail) pageCtx.onTrySkill(e.detail); });

/** The command menu's actions (Ctrl+K). Keys shown as in the shortcuts page. */
function commandList() {
  const C = /Mac|iPhone|iPad/.test(navigator.platform) ? '⌘' : 'Ctrl';
  const dark = document.documentElement.dataset.theme === 'dark';
  const list = [
    { ic: 'plus', label: 'New chat', keys: `${C} N`, run: () => newChat(S.folder) },
    { ic: 'ghost', label: 'New incognito chat', keys: '', run: () => { location.hash = '#/incognito'; } },
    { ic: 'calendarClock', label: 'Scheduled tasks', keys: '', run: () => { location.hash = '#/scheduled'; } },
    { ic: 'plug', label: 'Connectors', keys: '', run: () => { location.hash = '#/connectors'; } },
    { ic: 'settings', label: 'Open settings', keys: `${C} ,`, run: () => openSettings({ onChange: () => {} }) },
    { ic: 'keyboard', label: 'Keyboard shortcuts', keys: `${C} /`, run: () => openShortcuts() },
    { ic: 'brain', label: 'Change model or effort', keys: `${C} M`, run: () => ui.composer.togglePicker() },
    { ic: dark ? 'sun' : 'moon', label: dark ? 'Switch to light theme' : 'Switch to dark theme', keys: '', run: () => setThemePref(dark ? 'light' : 'dark') },
    { ic: 'panelLeft', label: 'Show or hide the sidebar', keys: `${C} B`, run: () => setSidebar(ui.shell.dataset.sb !== 'open') },
    { ic: 'scanText', label: 'Larger text', keys: `${C} +`, run: () => stepTextSize(1) },
    { ic: 'scanText', label: 'Smaller text', keys: `${C} −`, run: () => stepTextSize(-1) },
  ];
  if (S.tid) {
    list.splice(1, 0, { ic: 'search', label: 'Find in this chat', keys: `${C} F`, run: () => openFind() });
    list.push({ ic: 'list', label: 'Questions in this chat', keys: '', run: () => openToc() },
      { ic: 'share', label: 'Share this chat', keys: '', run: () => shareChat(S.tid) },
      { ic: 'download', label: 'Export this chat as Markdown', keys: '', run: () => exportChat('md') },
      { ic: 'fileText', label: 'Save this chat as PDF', keys: '', run: () => exportChat('pdf') },
      { ic: 'panelRight', label: 'Show or hide details', keys: `${C} Shift F`, run: () => togglePanel() });
  }
  return list;
}

async function deleteProject(id) {
  const pr = S.projects.find((x) => x.id === id);
  if (!pr || !await confirmDialog({ title: 'Delete project?', text: `“${pr.name}” and its instructions are deleted. Its chats stay, outside any project.` })) return;
  try { await api(`/api/projects/${id}`, { method: 'DELETE' }); } catch (e) { toast('Could not delete the project: ' + e.message); return; }
  if (S.project === id && !S.tid && !ui.pages.name) newChat(null);
  if (ui.pages.name === 'project') location.hash = '#/projects';
  await refreshThreads();
}

/** Claude: "Add to project" / "Move to project" / "Remove from project" in a chat's menu (ha-9519177:48-51). */
function projectMoveItems(tid, cur) {
  const items = S.projects.filter((p) => !p.archived && p.id !== cur).map((p) => ({ label: p.name, icon: 'briefcase', onClick: () => moveChat(tid, p.id) }));
  if (cur && cur !== 'default') items.push('-', { label: 'Remove from project', icon: 'x', onClick: () => moveChat(tid, null) });
  if (!items.length) items.push({ label: 'New project…', icon: 'plus', onClick: () => editProject(null) });
  return items;
}

async function moveChat(tid, pid) {
  try { await api(`/api/threads/${tid}`, { method: 'PATCH', body: { project: pid || 'default' } }); }
  catch (e) { toast('Could not move the chat: ' + e.message); return; }
  const pr = S.projects.find((p) => p.id === pid);
  toast(pr ? `Moved to ${pr.name}` : 'Removed from the project');
  if (S.tid === tid) { S.project = pid; setTitle(S.title, S.pinned); }
  await refreshThreads();
  if (ui.pages.name) ui.pages.refresh();
}

/** Claude: Share makes a snapshot link of the chat as it is now (ha-9547008). Served by this computer. */
async function shareChat(tid) {
  shareDialog({ tid });
}

/** An incognito chat is not kept (ha-11817273:82): leaving it deletes it. */
function dropIncognito(tid) {
  api(`/api/threads/${tid}`, { method: 'DELETE' }).catch(() => {});
}

/** The header's tools: the incognito ghost on a fresh chat outside a project (ha-11817273:21-22), Share in a chat,
 *  the browser pane in the desktop app (ha-16607400). */
function updateTopTools() {
  if (!ui || !ui.ghostBtn) return;
  const fresh = !S.tid && !ui.pages.name;
  ui.ghostBtn.hidden = !(fresh && !S.project);
  ui.ghostBtn.classList.toggle('on', !!S.incognito);
  ui.ghostBtn.setAttribute('aria-pressed', String(!!S.incognito));
  ui.ghostBtn.dataset.tip = S.incognito ? 'Incognito is on: this chat is not saved. Click to turn it off' : 'Incognito chat (not saved, not remembered)';
  ui.shareBtn.hidden = !S.tid || !!S.incognito;
}

/** An artifact card opens the artifact itself in the right bar (Claude's Artifacts page, ha-17153992:63). */
async function openArtifact(a) {
  if (S.tid !== a.thread_id) {
    history.replaceState(null, '', '#/c/' + a.thread_id);
    await openThread(a.thread_id);
  }
  await openFile(a.path);
}

/* 2026-11-26 (owner: "side bar open close smooth ah ila"). Two causes, both seen on a 40-turn chat: (1) the bar's width
   was a CSS transition, so the whole chat beside it was laid out again on every frame; (2) the icon-rail layout was
   applied on the first frame, while the bar was still wide, so the icons jumped to its middle and slid back.
   Now FLIP (Paul Lewis, "FLIP your animations": First, Last, Invert, Play; web.dev animations guide: animate only
   transform and opacity): the new layout is applied once, then each piece that moved is played from where it was with
   a transform. The bar's edge moves with clip-path: opening reveals the real bar; closing wipes a picture of the open
   bar (a clone, inert) that lies under the rail. Nothing is laid out during the motion. */
let sbSlide = null;
function slideSidebar(open, apply) {
  const sb = ui.sidebar.el;
  if (sbSlide) sbSlide.end();
  if (document.documentElement.dataset.motion === 'reduced' || !sb.animate) { apply(); return; }
  const opt = { duration: 260, easing: 'cubic-bezier(.2, .8, .2, 1)' };
  const box = (e) => (e && e.getClientRects().length ? e.getBoundingClientRect() : null);
  // [what is moved, what is measured]: a sidebar button changes size between the two layouts, so its icon is the anchor
  const pieces = [
    ...[...sb.querySelectorAll('.sb-toggle, .sb-navbtn, .sb-user')].map((b) => [b, b.querySelector('svg') || b]),
    ...[...ui.top.children, ...ui.banner.children, ui.column, ...ui.pages.el.children, ...ui.dock.children].map((e) => [e, e]),
  ];
  const first = pieces.map(([, probe]) => box(probe));
  const w0 = sb.getBoundingClientRect().width;
  let ghost = null;
  if (!open) {
    const list = sb.querySelector('.sb-list');
    ghost = sb.cloneNode(true);
    ghost.removeAttribute('id'); ghost.classList.add('sb-ghost'); ghost.inert = true; ghost.setAttribute('aria-hidden', 'true');
    ghost.style.width = `${w0}px`;
    ui.shell.appendChild(ghost);
    const gl = ghost.querySelector('.sb-list');
    if (list && gl) gl.scrollTop = list.scrollTop;
  }
  // opening: the main area gets narrower at once, and its pieces start to the left of its new edge, where the main
  // area and the scroll box would cut them off. For the time of the motion those boxes reach left by the bar's growth
  // (negative margin, the same padding), so their content stays where the layout puts it and nothing is cut.
  const reach = [];
  if (open) {
    const grow = (parseFloat(getComputedStyle(sb).getPropertyValue('--cm-sb')) || 272) - w0;
    for (const e of [ui.main, ui.top, ui.scroller, ui.pages.el]) {
      const cs = getComputedStyle(e);
      reach.push([e, e.style.marginLeft, e.style.paddingLeft]);
      e.style.marginLeft = `${parseFloat(cs.marginLeft) - grow}px`;
      e.style.paddingLeft = `${parseFloat(cs.paddingLeft) + grow}px`;
    }
  }
  sb.classList.add('is-sliding');
  apply();
  const w1 = sb.getBoundingClientRect().width;            // one layout, here
  const anims = [];
  pieces.forEach(([node, probe], i) => {
    const a = first[i], b = box(probe);
    if (!b) return;
    // only on the rail (Recents): it comes in during the second half, after the icons below it have passed its place
    if (!a) { anims.push(node.animate([{ opacity: 0 }, { opacity: 0, offset: .5 }, { opacity: 1 }], opt)); return; }
    const dx = a.left - b.left, dy = a.top - b.top;
    if (Math.abs(dx) < .5 && Math.abs(dy) < .5) return;
    // composite "add": a piece that is already placed with a transform (the jump button) keeps it
    anims.push(node.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: 'translate(0, 0)' }], { ...opt, composite: 'add' }));
  });
  const gap = Math.abs(w1 - w0);
  if (ghost) anims.push(ghost.animate([{ clipPath: 'inset(0 0 0 0)' }, { clipPath: `inset(0 ${gap}px 0 0)` }], { ...opt, fill: 'forwards' }));
  else anims.push(sb.animate([{ clipPath: `inset(0 ${gap}px 0 0)` }, { clipPath: 'inset(0 0 0 0)' }], opt));
  const me = { end: () => {
    if (sbSlide !== me) return;
    sbSlide = null;
    for (const a of anims) a.cancel();
    if (ghost) ghost.remove();
    for (const [e, ml, pl] of reach) { e.style.marginLeft = ml; e.style.paddingLeft = pl; }
    sb.classList.remove('is-sliding');
  } };
  sbSlide = me;
  Promise.allSettled(anims.map((a) => a.finished)).then(me.end);
}

function setSidebar(open) {
  const wide = innerWidth >= 900;
  const apply = () => {
    ui.shell.dataset.sb = open ? 'open' : 'closed';
    // wide windows keep a 56 px icon rail when the sidebar is closed (Perplexity in Comet); phones close it fully
    ui.sidebar.setRail(!open && wide);
  };
  if (wide && ui.shell.dataset.sb !== (open ? 'open' : 'closed')) slideSidebar(open, apply); else apply();
  if (wide) store.set('sidebar', open ? 'open' : 'closed');
  if (open && innerWidth < 900) ui.sidebar.el.querySelector('.sb-new').focus();
}

function togglePanel(force) {
  const open = force ?? !ui.panel.isOpen;
  if (open && isBrowserPaneOpen()) toggleBrowserPane(false);      // one side panel at a time (see arcnave:browserpane)
  if (open && innerWidth < 1500 && innerWidth >= 900 && ui.shell.dataset.sb === 'open') setSidebar(false);
  if (open) ui.panel.show({}); else ui.panel.hide();
  ui.shell.classList.toggle('panel-open', open);
  litPanelBtns();
  if (!open) ui.composer.focus();
}

function openPanelWith(opts) {
  if (isBrowserPaneOpen()) toggleBrowserPane(false);              // one side panel at a time (see arcnave:browserpane)
  if (innerWidth < 1500 && innerWidth >= 900 && ui.shell.dataset.sb === 'open') setSidebar(false);
  ui.panel.show(opts);
  ui.shell.classList.add('panel-open');
  litPanelBtns();
}

/** A chat opens with the right bar's Details showing (owner 2026-11-18: "oru chat start aana udane by default rightside
 *  bar load aairanum"), on windows wide enough to keep the chat beside it; closing it with its button keeps it closed
 *  for the next chats until it is opened again. */
function autoRightBar() {
  if (innerWidth < 1200 || store.get('rightBar', 'open') !== 'open' || ui.panel.isOpen || isBrowserPaneOpen()) return;
  openPanelWith({ tab: 'overview', focus: false });
}
// 2026-11-25 (audit B8): below 1200 px the right bar becomes an overlay; one that was open beside the chat closed
// itself when the window got narrower instead of covering the chat (it comes back when the window is wide again)
if (typeof matchMedia === 'function') {
  matchMedia('(max-width: 1199px)').addEventListener('change', (e) => {
    if (!ui || !ui.panel) return;
    if (e.matches && ui.panel.isOpen) { ui.panel.hide(); ui.shell.classList.remove('panel-open'); litPanelBtns(); }
    else if (!e.matches && S.tid) autoRightBar();
  });
}

/** Lights the header button of the right bar's open view (Claude: the open panel's icon is highlighted). */
function litPanelBtns() {
  const open = ui.panel.isOpen, tab = open ? (ui.panel.detail ? (ui.panel.detail.type === 'file' ? 'files' : 'sources') : ui.panel.tab) : '';
  for (const [b, t] of [[ui.panelBtn, 'overview'], [ui.srcBtn, 'sources'], [ui.filesBtn, 'files']]) {
    b.classList.toggle('on', open && tab === t);
    b.setAttribute('aria-expanded', String(open && tab === t));
  }
}

/* ================================================================== landing */
// ARCNAVE Claude-style home (owner 2026-11-07): the mark beside a serif greeting by time of day ("Good evening, Owner"),
// the box under it. In a project or folder the greeting names the work instead.
const heroText = () => {
  // incognito (ha-11817273:82): said on the page so it is never mistaken for a saved chat
  if (S.incognito) return 'Incognito chat';
  const pr = S.project && S.projects.find((x) => x.id === S.project);
  const f = pr ? pr.name : S.folder ? folderName(S.folder) : '';
  if (f) return `Let's work on ${f}`;
  const h = new Date().getHours();
  const part = h < 5 ? 'Up late' : h < 12 ? 'Good morning' : h < 17 ? 'Good afternoon' : 'Good evening';
  const name = (S.user && S.user.name || '').trim().split(/\s+/)[0];
  return name ? `${part}, ${name}` : part;
};

function buildLanding() {
  const l = ui.landing;
  l.textContent = '';
  const hero = el('div', 'hero');
  const mark = logo(36, 'rich');
  mark.classList.add('hero-logo');
  hero.append(mark, el('h1', 'hero-title', heroText()));
  l.append(hero, el('div', 'hero-composer'), el('div', 'hero-recent'));
}

function showLanding() {
  ui.main.classList.add('is-landing');
  ui.landing.hidden = false;
  ui.thread.hidden = true;
  ui.aside.hidden = true;
  ui.landing.querySelector('.hero-title').textContent = heroText();
  ui.landing.querySelector('.hero-composer').appendChild(ui.composer.el);
  ui.composer.setPlaceholder('landing');
  ui.jump.hidden = true;
  // no "Recent artifacts" cards on the home page (owner 2026-11-18: "main layout la keela iruka cards ah remove
  // paniru"); Claude's home is the greeting and the box. Artifacts stay one click away in the sidebar.
  const strip = ui.landing.querySelector('.hero-recent');
  if (strip) strip.textContent = '';
}

function showThread() {
  // the box glides from the middle of the home page down to its place under the chat (FLIP: measure First and Last,
  // Invert with a transform, Play it back to none; Paul Lewis, web.dev) instead of jumping (owner 2026-11-18 evening)
  const card = ui.composer.el.querySelector('.composer-card');
  const fromHome = ui.main.classList.contains('is-landing') && !ui.landing.hidden && card && document.documentElement.dataset.motion !== 'reduced';
  const first = fromHome ? card.getBoundingClientRect() : null;
  ui.main.classList.remove('is-landing');
  ui.landing.hidden = true;
  ui.thread.hidden = false;
  ui.dockShell.appendChild(ui.composer.el);
  ui.composer.setPlaceholder('thread');
  if (first && first.width) {
    const last = card.getBoundingClientRect();
    if (last.width) {
      card.animate([
        { transform: `translate(${first.left - last.left}px, ${first.top - last.top}px)`, opacity: 0.85 },
        { transform: 'none', opacity: 1 },
      ], { duration: 460, easing: 'cubic-bezier(.22, 1, .36, 1)' });
    }
  }
}

function setTitle(t, pinned = S.pinned) {
  S.title = t || ''; S.pinned = pinned;
  ui.titleBtn.textContent = '';
  ui.crumb.textContent = '';
  const pr = S.project && S.projects.find((x) => x.id === S.project);
  ui.crumb.hidden = !(S.tid && (S.folder || pr));
  if (!ui.crumb.hidden) {
    if (pr) {
      ui.crumb.append(icon('briefcase', { size: 15 }), el('span', 'tb-crumb-text', pr.name), el('span', 'tb-crumb-sep', '/'));
      ui.crumb.dataset.tip = `${pr.name} · open the project`;
    } else {
      ui.crumb.append(icon('folder', { size: 15 }), el('span', 'tb-crumb-text', folderName(S.folder)), el('span', 'tb-crumb-sep', '/'));
      ui.crumb.dataset.tip = `${S.folder} · new chat in this folder`;
    }
  }
  ui.backBtn.hidden = ui.moreBtn.hidden = !S.tid;
  if (!S.tid) { ui.titleBtn.hidden = true; document.title = 'Arcnave'; return; }
  ui.titleBtn.hidden = false;
  if (pinned) ui.titleBtn.appendChild(icon('pin', { size: 14 }));
  // Claude: a crossed-out memory mark next to the title of a chat started with memory off (ha-11817273:57)
  if (S.incognito) { const g = icon('ghost', { size: 14 }); g.classList.add('tb-mark'); g.setAttribute('aria-label', 'Incognito'); ui.titleBtn.appendChild(g); }
  else if (S.memOff) { const g = icon('eyeOff', { size: 14 }); g.classList.add('tb-mark'); g.setAttribute('aria-label', 'Memory off in this chat'); ui.titleBtn.appendChild(g); }
  // audit B9: while a chat loads its title is not known yet: a quiet placeholder bar, not the words "New chat"
  ui.titleBtn.append(el('span', 'tb-title-text' + (S.loadingTitle && !t ? ' is-loading' : ''), t || (S.loadingTitle ? '' : 'New chat')));
  document.title = (t || 'New chat') + ' · Arcnave';
}

function titleMenu(anchor) {
  if (!S.tid) return;
  const th = S.threads.find((x) => x.id === S.tid) || {};
  const day = (ts) => (ts ? new Date(ts * 1000).toLocaleDateString(undefined, { month: 'long', day: 'numeric', year: 'numeric' }) : '–');
  menu(anchor || ui.moreBtn, [
    { info: { title: S.title || 'New chat', rows: [['Created by', `${S.user.name} (You)`], ['Last updated', day(th.updated_at || th.created_at)],
      ...(S.folder ? [['Folder', folderName(S.folder)]] : [])] } },
    '-',
    { label: S.pinned ? 'Unpin' : 'Pin', icon: 'pin', onClick: () => pinThread(S.tid, !S.pinned) },
    { label: 'Rename', icon: 'pencil', onClick: () => renameInTopbar() },
    ...(!S.incognito ? [{ label: th.project && th.project !== 'default' ? 'Move to project' : 'Add to project', icon: 'briefcase', sub: projectMoveItems(S.tid, th.project) },
      { label: 'Share', icon: 'share', onClick: () => shareChat(S.tid) }] : []),
    ...(desktop && S.folder ? [{ label: desktop.platform === 'darwin' ? 'Show folder in Finder' : 'Show folder in Explorer', icon: 'folderOpen',
      onClick: async () => { if (!await desktop.revealFolder(S.folder)) toast('Could not open that folder on this computer.'); } }] : []),
    '-',
    { label: 'Delete', icon: 'trash', danger: true, onClick: () => deleteThread(S.tid, S.title) },
  ], { align: 'end' });
}

function renameInTopbar() {
  const inp = el('input', 'tb-rename'); inp.value = S.title; inp.setAttribute('aria-label', 'Chat name');
  ui.titleBtn.hidden = true;
  ui.titleBtn.after(inp);
  inp.focus(); inp.select();
  let done = false;
  const fin = (save) => {
    if (done) return; done = true;
    inp.remove(); ui.titleBtn.hidden = false;
    const v = inp.value.trim();
    if (save && v && v !== S.title) renameThread(S.tid, v);
  };
  inp.addEventListener('keydown', (e) => { if (e.isComposing) return; if (e.key === 'Enter') { e.preventDefault(); fin(true); } if (e.key === 'Escape') { e.preventDefault(); fin(false); } });
  inp.addEventListener('blur', () => fin(true));
}

/* ================================================================== threads */
/** Claude-style projects (bridge /api/projects); an older bridge without them leaves the list empty. */
async function refreshProjects() {
  try { S.projects = (await api('/api/projects')).projects || []; } catch (e) { S.projects = []; }
  ui.sidebar.setProjects(S.projects);
  if (ui.pages.name === 'projects') ui.pages.refresh();
}

async function editProject(pr) {
  const v = await projectDialog({ project: pr, pickFolder: desktop ? pickFolder : null, folderName });
  if (!v) return;
  try {
    const saved = await api(pr ? `/api/projects/${pr.id}` : '/api/projects', { method: pr ? 'PATCH' : 'POST', body: v });
    await refreshProjects();
    if (!pr) newChat(saved.folder || null, saved.id);
  } catch (e) { toast('Could not save the project: ' + e.message); }
}

async function refreshThreads() {
  refreshProjects();
  try {
    const d = await api('/api/threads');
    S.threads = d.threads;
    ui.sidebar.setThreads(S.threads);
    ui.sidebar.setActive(S.tid);
    refreshFileCounts();
    if (ui.pages.name === 'recents' || ui.pages.name === 'projects') ui.pages.refresh();
  } catch (e) { if (e.status !== 401) toast('Could not load your chats: ' + e.message); }
}

/** Files made per chat, for the sidebar's files mark (bridge /api/artifacts, the list the Artifacts page shows). */
async function refreshFileCounts() {
  try {
    const d = await api('/api/artifacts');
    const n = {};
    for (const a of d.artifacts || []) if (a.thread_id) n[a.thread_id] = (n[a.thread_id] || 0) + 1;
    ui.sidebar.setFileCounts(n);
  } catch (e) { /* the mark is optional */ }
}

async function renameThread(id, title) {
  try {
    const t = await api(`/api/threads/${id}`, { method: 'PATCH', body: { title } });
    ui.sidebar.upsert(t);
    if (id === S.tid) setTitle(t.title, t.pinned);
  } catch (e) { toast('Could not rename: ' + e.message); ui.sidebar.render(); }
}

async function pinThread(id, pinned) {
  try {
    const t = await api(`/api/threads/${id}`, { method: 'PATCH', body: { pinned } });
    ui.sidebar.upsert(t);
    S.threads = ui.sidebar.threads;
    if (id === S.tid) setTitle(t.title, t.pinned);
    if (ui.pages.name === 'recents') ui.pages.refresh();
    // 2026-11-29 owner ("ethukellam antha black card varuthunu paaru stop panu"): no toast; the screen already shows it (Material 3 snackbars)
  } catch (e) { toast('Could not change the pin: ' + e.message); }
}

async function deleteThread(id, title) {
  const ok = await confirmDialog({ title: 'Delete this chat?', text: `“${title || 'New chat'}” will be removed from your list. Its files stay on the machine.`, confirm: 'Delete' });
  if (!ok) return;
  try {
    await api(`/api/threads/${id}`, { method: 'DELETE' });
    ui.sidebar.remove(id);
    S.threads = S.threads.filter((t) => t.id !== id);
    if (ui.pages.name === 'recents') ui.pages.refresh();
    if (id === S.tid) newChat();
    // 2026-11-29 owner ("ethukellam antha black card varuthunu paaru stop panu"): no toast; the screen already shows it (Material 3 snackbars)
  } catch (e) { toast('Could not delete: ' + e.message); }
}

/* ================================================================== routing */
function route() {
  const m = location.hash.match(/^#\/c\/([\w-]+)/);
  closeMenu(); hideCite();
  if (innerWidth < 900) setSidebar(false);
  const pg = location.hash.match(/^#\/(projects|artifacts|recents|customize|scheduled|connectors)$/);
  const pj = location.hash.match(/^#\/p\/([\w-]+)/);
  if (m) openThread(m[1]); else if (pj) openPage('project', pj[1]); else if (pg) openPage(pg[1]);
  else openNew(null, null, { incognito: location.hash === '#/incognito' });
}

/** A full page in the main area (Projects, Artifacts, Recents, Customize) instead of a chat. */
function openPage(name, arg) {
  if (S.incognito && S.tid) dropIncognito(S.tid);
  S.incognito = false; ui.main.classList.remove('is-incognito');
  detach();
  S.tid = null; S.loadSeq++;
  S.folder = null; S.project = null; ui.sidebar.activeProject = null;
  setTitle('');
  ui.panel.setSources([]); ui.panel.setFiles(null, []);
  updatePanelBadge();
  if (ui.panel.isOpen) { ui.panel.hide(); ui.shell.classList.remove('panel-open'); litPanelBtns(); }
  ui.main.classList.remove('is-landing');
  ui.main.classList.add('is-page');
  ui.jump.hidden = true; ui.aside.hidden = true;
  ui.sidebar.setActive(null);
  ui.sidebar.setNav(name === 'recents' ? null : name);
  document.title = name[0].toUpperCase() + name.slice(1) + ' · Arcnave';
  setPageBack(null);
  S.boxOn = null;   // detach() above kept the box's draft; the project page puts it back (mountProjectComposer)
  ui.pages.show(name, arg);
  updateTopTools();
}

function leavePage() {
  setPageBack(null); S.boxOn = null;
  if (!ui.pages.name) return;
  ui.pages.hide();
  ui.main.classList.remove('is-page');
}

/** Shows (label + hash) or hides (null) the page's back link in the window bar (pageCtx.setPageBack). */
function setPageBack(label, hash) {
  const b = ui.pageBack;
  b.textContent = '';
  b.hidden = !label;
  ui.main.classList.toggle('has-pageback', !!label);
  if (!label) return;
  b.href = hash;
  b.append(icon('arrowLeft', { size: 16 }), el('span', '', label));
}

function newChat(folder = null, project = null) {
  // synchronous (no hashchange round trip), so the box has focus before the next key press
  if (location.hash !== '#/' && location.hash !== '') history.pushState(null, '', '#/');
  closeMenu(); hideCite();
  if (innerWidth < 900) setSidebar(false);
  openNew(folder, project);
}

// unsent drafts per chat ('new' = the new-chat page), kept while the app is open (Claude apps: a draft stays with its chat)
const drafts = new Map();

function detach() {
  if (S.live) { computerUseOff(S.live); S.live.abort.abort(); S.live = null; }
  S.turns.forEach((t) => t.view.destroy && t.view.destroy());
  S.turns = [];
  lastAiView = null;
  if (follow.raf) { cancelAnimationFrame(follow.raf); follow.raf = 0; follow.v = 0; }
  if (findUi) { try { findUi.close(); } catch { /* gone */ } findUi = null; }
  // 2026-11-28 audit: reading aloud stops with the chat it belongs to (MDN SpeechSynthesis.cancel)
  if ('speechSynthesis' in window) speechSynthesis.cancel();
  ui.thread.textContent = '';
  ui.composer.setBusy(false);
  // leaving the chat: Ctrl+Enter messages not sent yet go back into its draft (Enter ones are already with the run)
  const later = S.pending.filter((x) => x.tid === S.tid && x.kind === 'later').map((x) => x.payload.text);
  S.pending = S.pending.filter((x) => x.tid !== S.tid);
  if (later.length) ui.composer.input.value = [ui.composer.input.value, ...later].filter((s) => s.trim()).join('\n\n');
  const d = ui.composer.takeDraft();
  if (d.text.trim() || d.atts.length) drafts.set(S.tid || 'new', d); else drafts.delete(S.tid || 'new');
}

function restoreDraft(key) {
  ui.composer.putDraft(drafts.get(key));
  drafts.delete(key);
}

function openNew(folder = null, project = null, { incognito = false } = {}) {
  leavePage();
  if (S.incognito && S.tid) dropIncognito(S.tid);
  S.incognito = !!incognito && !project;
  ui.main.classList.toggle('is-incognito', S.incognito);
  ui.composer.incognito = S.incognito;
  ui.composer.resetChatOpts();
  ui.sidebar.setNav(project ? null : 'new');
  detach();
  S.tid = null; S.loadSeq++;
  S.folder = folder;
  S.project = project; ui.sidebar.activeProject = project;
  if (ui.landing.querySelector('.hero-title')) ui.landing.querySelector('.hero-title').textContent = S.incognito ? 'Incognito chat' : heroText();
  ui.composer.setFolder(folder);
  ui.composer.setModel(store.get('model', '') || ui.composer.defaultModel, { remember: false });
  restoreDraft('new');
  ui.sidebar.setActive(null, folder);
  setTitle('');
  ui.panel.setSources([]); ui.panel.setFiles(null, []);
  updatePanelBadge();
  togglePanel(false);
  showLanding();
  updateTopTools();
  ui.composer.focus();
}

async function openThread(id, { force = false } = {}) {
  if (!force && S.tid === id && S.turns.length) return;   // force: load it again (audit X2, re-attach to a running answer)
  leavePage();
  if (S.incognito && S.tid && S.tid !== id) dropIncognito(S.tid);   // leaving an incognito chat ends it
  S.incognito = false; ui.main.classList.remove('is-incognito');
  ui.sidebar.setNav(null);
  detach();
  S.tid = id;
  const seq = ++S.loadSeq;
  ui.sidebar.setActive(id);
  autoRightBar();
  const known = S.threads.find((t) => t.id === id);
  S.folder = known?.folder || null;
  S.project = known && S.projects.some((x) => x.id === known.project) ? known.project : null;
  ui.composer.setFolder(S.folder, { locked: true });
  restoreDraft(id);
  showThread();
  S.loadingTitle = !known?.title;
  setTitle(known?.title || '');
  S.loadingTitle = false;
  ui.thread.appendChild(skeleton());
  let d;
  try { d = await api(`/api/threads/${id}`); }
  catch (e) {
    if (seq !== S.loadSeq) return;
    ui.thread.textContent = '';
    ui.thread.appendChild(notFound(e));
    return;
  }
  if (seq !== S.loadSeq) return;
  ui.thread.textContent = '';
  S.folder = d.thread.folder || null;
  ui.composer.setFolder(S.folder, { locked: true });
  if (d.thread.model) ui.composer.setModel(d.thread.model, { remember: false });
  S.memOff = d.thread.memory === false;
  S.incognito = !!d.thread.incognito; ui.main.classList.toggle('is-incognito', S.incognito);
  ui.composer.incognito = S.incognito;
  ui.composer.resetChatOpts({ memory: !S.memOff });
  setTitle(d.thread.title, d.thread.pinned);
  updateTopTools();
  const showThinking = store.get('showThinking', false);
  for (const m of d.messages) {
    if (m.role === 'user') addUser(m);
    else {
      const run = m.run ? runFromEvents(m.run.events, { mode: m.run.mode }) : legacyRun(m);
      // 2026-12-03 (chats t_70961a02c4, t_151b5a6822): a run the bridge saved as lost after a restart (status "lost",
      // message error RUN_LOST) has no terminal event, so it was rebuilt as running and showed "Working 1324m" with the
      // clock still counting. A saved answer is never live: close it at its last event with the saved error.
      if (run.status === 'running') {
        const evs = (m.run && m.run.events) || [];
        const ts = (evs.length && evs[evs.length - 1].ts) || m.created_at || Date.now() / 1000;
        reduce(run, { event: 'error', ts, code: m.error || 'RUN_LOST', retryable: true,
          message: 'This answer was lost: the server restarted while it was running. Send the message again.' });
      }
      run.answerMsgId = m.id;
      const v = addAi(run, { live: false, showThinking });
      if (m.rating) v.rating = m.rating;
      if (m.versions && m.versions.length) v.versions = m.versions;
      if (m.rating || v.versions) { v.actionsEl.dataset.sig = ''; v.renderActions(); }   // drawn before these were set
    }
  }
  if (d.live_run) {
    const lr = d.live_run;
    const run = runFromEvents(lr.events, { mode: lr.mode });
    const v = addAi(run, { live: true, showThinking });
    v.shown = run.answer.length;
    attach(v, run, { runId: lr.id, lastSeq: run.lastSeq });
  }
  refreshPanel();
  S.stick = true;
  scrollToEnd(true);
  requestAnimationFrame(() => scrollToEnd(true));
  ui.composer.focus();
}

function legacyRun(m) {
  const r = newRun();
  r.status = 'done'; r.answer = m.text || ''; r.endedAt = r.startedAt;
  return r;
}

function skeleton() {
  const s = el('div', 'thread-skel');
  s.append(el('div', 'an-skeleton sk-user'), el('div', 'an-skeleton sk-line'), el('div', 'an-skeleton sk-line'), el('div', 'an-skeleton sk-line short'));
  return s;
}

function notFound(e) {
  const d = el('div', 'empty-state');
  d.append(icon('messageSquare', { size: 28 }), el('h2', '', e.status === 404 ? 'This chat is not here' : 'Could not open this chat'),
    el('p', '', e.status === 404 ? 'It may have been deleted.' : e.message));
  const b = el('button', 'an-btn an-btn--primary', 'Start a new chat'); b.type = 'button';
  b.addEventListener('click', () => newChat());
  d.appendChild(b);
  return d;
}

/* ================================================================== turns */
const turnCtx = {
  isBusy: () => !!S.live,
  onEdit: (turn, text) => editFrom(turn, text),
  // Claude's question row: Retry asks again (owner screenshot 2026-11-28); the answer after it becomes an earlier version
  onRetry: (turn) => {
    if (S.live) { toast('Wait for this answer to finish, or stop it first.'); return; }
    const i = S.turns.findIndex((t) => t.view === turn);
    const next = S.turns[i + 1];
    // 2026-11-28 audit: regenerate deletes every later message in the bridge, so only the last question uses it; an
    // earlier one goes through the edit path, which keeps the old turns as a branch (Claude: each edit/retry is a
    // version < k/N >, ha-16761823:56; bridge edit_of)
    const lastUser = [...S.turns].reverse().find((t) => t.kind === 'user');
    if (lastUser && lastUser.view === turn && next && next.kind === 'ai' && next.view.run.answerMsgId) regenerate(next.view);
    else editFrom(turn, turn.msg.text);
  },
  onBranch: async (turn, index) => {
    if (S.live) { toast('Wait for this answer to finish, or stop it first.'); return; }
    const b = turn.msg.branch;
    if (!b) return;
    try { await api(`/api/threads/${S.tid}/branches/${encodeURIComponent(b.slot)}`, { method: 'POST', body: { index } }); }
    catch (e) { toast('Could not switch: ' + e.message); return; }
    const id = S.tid; S.tid = null; await openThread(id);
  },
  onSendNow: (turn) => sendNow(turn),
  onUnqueue: (turn, edit) => {
    const item = S.pending.find((x) => x.uv === turn && x.kind === 'later');
    if (!item) return;
    dropPending(item, true);
    if (edit) { const box = ui.composer.input; box.value = item.payload.text + (box.value.trim() ? '\n\n' + box.value : ''); box.dispatchEvent(new Event('input', { bubbles: true })); ui.composer.focus(); }
    // 2026-11-29 owner ("ethukellam antha black card varuthunu paaru stop panu"): no toast; the screen already shows it (Material 3 snackbars)
  },
};

function addUser(msg) {
  const v = new UserTurn(msg, turnCtx);
  // date line only after a real pause (Perplexity shows it between turns far apart, never on the first one)
  const prev = [...S.turns].reverse().find((t) => t.kind === 'user');
  const at = (m) => m.created_at || Date.now() / 1000;
  v.showDate = !!prev && at(msg) - at(prev.view.msg) >= 30 * 60;
  v.render();
  S.turns.push({ kind: 'user', view: v });
  ui.thread.appendChild(v.el);
  return v;
}

/** The sent words fly from the message box up into their bubble (FLIP: the bubble starts where the text was typed
 *  and eases into place; Paul Lewis, web.dev "FLIP your animations"; iMessage's send). Owner 2026-11-18 evening:
 *  "out of the box think panu, animations la surprise panu". */
function flyFromComposer(uv, from) {
  if (!from || !from.width || document.documentElement.dataset.motion === 'reduced') return;
  const b = uv.el.querySelector('.bubble');
  if (!b) return;
  uv.el.classList.remove('enter');                     // the flight is its entrance
  const to = b.getBoundingClientRect();
  if (!to.width) return;
  const dx = from.left + 6 - to.left, dy = from.top - 4 - to.top;
  b.animate([
    { transform: `translate(${dx}px, ${dy}px) scale(.94)`, opacity: 0.35, filter: 'blur(1.5px)' },
    { transform: 'translate(0, -6px) scale(1.015)', opacity: 1, filter: 'blur(0)', offset: 0.78 },
    { transform: 'none', opacity: 1, filter: 'blur(0)' },
  ], { duration: 620, easing: 'cubic-bezier(.2, .9, .25, 1)' });
}

function aiCtx(live, showThinking) {
  return {
    live, showThinking,
    isLast: (view) => lastAi() === view,   // 2026-11-29 audit U3: from the end, not a filter of every turn
    onCite: (view, n, anchor, how) => onCite(view, n, anchor, how),
    openSource: (s, view) => { ui.panel.setSources(view.run.sources); openPanelWith(s ? { source: s } : { tab: 'sources' }); },
    openFile: (path) => openFile(path),
    showSources: (view) => showSources(view),
    onApprove: (view, a, payload) => approve(view, a, payload),
    onRegenerate: (view) => regenerate(view),
    onExport: (kind, view) => exportChat(kind, view),
    onRetry: (view) => retry(view),
    threadId: () => S.tid,
    // an app's ui/message: sent as the user's message (MCP Apps spec: the host adds it to the conversation)
    onAppMessage: (text) => { if (S.live) { toast('Arcnave is still answering; the app message was not sent.'); return; } send({ text, mode: ui.composer.mode, attachments: [] }); },
    // a full chat: a new chat in the same folder / project, with a short note of this one in the box (ha-11647753:33)
    onNewChat: (r) => {
      const q = S.turns.filter((t) => t.kind === 'user').map((t) => t.view.msg.text).slice(-3).join(' / ').slice(0, 400);
      // 2026-11-28 audit: the title is read before newChat() clears it (bug in code), and nothing is carried out of an
      // incognito chat (ha-11817273:82: an incognito chat is not kept)
      const proj = S.project, fold = S.folder, title = S.title, incog = !!S.incognito;
      newChat(fold, proj);
      if (incog) return;
      ui.composer.setText(`Continuing from the chat "${title || 'earlier'}" (it ran out of room). The last questions were: ${q}

`);
    },
    onFeedback: (view, rating, btn) => feedback(view, rating, btn),
    openMemory: () => openMemory(),
    onGrow: () => { if (S.stick) scrollToEnd(); },
    // 2026-11-26 (owner: "task run aagrathu AI composer la uplift aana mari stick paniru, chat la kaata vendam"): the
    // live task list docks on top of the composer, as Claude Code keeps its todo list pinned above the input box
    planDock: () => (live && ui && ui.planDock) || null,
  };
}

function addAi(run, { live, showThinking }) {
  const v = new RunView(run, aiCtx(live, showThinking));
  S.turns.push({ kind: 'ai', view: v });
  ui.thread.appendChild(v.el);
  refreshLastFlags();
  return v;
}

// 2026-11-29 audit U3 (bug in code): this redrew the actions row of every answer each time an answer was added, so
// opening a chat of n answers did n x n redraws. Only the answer that stops being the last and the one that becomes it
// change (renderActions' sig already covers the rest), so only those two are redrawn; same rows as before.
let lastAiView = null;
function lastAi() {
  for (let i = S.turns.length - 1; i >= 0; i--) if (S.turns[i].kind === 'ai') return S.turns[i].view;
  return null;
}
function refreshLastFlags() {
  const cur = lastAi();
  if (cur === lastAiView) return;
  const prev = lastAiView;
  lastAiView = cur;
  for (const v of [prev, cur]) if (v && v.el.isConnected) { v.actionsEl.dataset.sig = ''; v.renderActions(); }
}

function removeTurnsFrom(index) {
  const gone = S.turns.splice(index);
  gone.forEach((t) => { t.view.destroy && t.view.destroy(); t.view.el.remove(); });
  refreshLastFlags();
}

function scrollToEnd(force) {
  const s = ui.scroller;
  if (!(force || S.stick)) return;
  const end = s.scrollHeight - s.clientHeight;
  if (Math.abs(s.scrollTop - end) < 1) return;
  // a chat opened or a message sent jumps straight to the end; while an answer grows the view glides after it
  if (force || document.documentElement.dataset.motion === 'reduced') {
    cancelAnimationFrame(follow.raf); follow.raf = 0; follow.v = 0;
    S.autoScrolling = true;            // the scroll event this causes is ours, not the reader's
    s.scrollTop = end;
    S.lastTop = s.scrollTop;
    return;
  }
  if (!follow.raf) follow.raf = requestAnimationFrame(followStep);
}

/* 2026-11-18 evening (owner: "transitions scrolling elam smooth ah irukanum"): following a streaming answer moved the
   view in jumps, one per new block. use-stick-to-bottom (StackBlitz, the Vercel AI chat templates) follows with a
   spring by default: velocity = (damping * velocity + stiffness * distance) / mass, with damping 0.7, stiffness 0.05,
   mass 1.25, each frame, until the bottom is reached; scrolling up by the reader still lets go at once (S.stick). */
const follow = { raf: 0, v: 0 };
function followStep() {
  follow.raf = 0;
  const s = ui.scroller;
  if (!S.stick) { follow.v = 0; return; }
  const end = s.scrollHeight - s.clientHeight, gap = end - s.scrollTop;
  if (gap < 1) { follow.v = 0; return; }
  follow.v = (0.7 * follow.v + 0.05 * gap) / 1.25;
  S.autoScrolling = true;
  s.scrollTop = Math.min(end, s.scrollTop + Math.max(1, follow.v));
  S.lastTop = s.scrollTop;
  follow.raf = requestAnimationFrame(followStep);
}

/** The question just sent moves to the top of the chat and its answer grows in the room under it; earlier replies
 *  scroll away above (owner 2026-11-18: "puthu reply kudutha automatic ah replies top ku poirnum", as Claude and
 *  ChatGPT do). The answer's turn gets the height of the view so the question can sit at the top; the chat then stops
 *  following the bottom, so a long answer is read from its start (the jump button takes you down). */
function pinToTop(uv, view) {
  const s = ui.scroller;
  for (const t of S.turns) if (t.view && t.view !== view && t.view.el) t.view.el.style.minHeight = '';
  const roomFor = () => Math.max(0, s.clientHeight - uv.el.offsetHeight - 48 - (ui.dock ? ui.dock.offsetHeight : 0));
  view.el.style.minHeight = roomFor() + 'px';
  S.stick = false;
  requestAnimationFrame(() => {
    const top = uv.el.getBoundingClientRect().top - s.getBoundingClientRect().top + s.scrollTop - 16;
    S.autoScrolling = true;
    s.scrollTo({ top: Math.max(0, top), behavior: matchMedia('(prefers-reduced-motion: reduce)').matches && document.documentElement.dataset.motion === 'reduced' ? 'auto' : 'smooth' });
    S.lastTop = top;
    // the turn fills the view, so its bottom is where the question sits at the top; following the bottom from here
    // keeps the newest text, the task list and the live line in view once the turn outgrows the screen, and the
    // question scrolls away above (owner 2026-11-18: "task scroll aaga kudathu", Claude Code follows the work)
    S.stick = true;
  });
}

/* ================================================================== sending */
function send({ text, mode, attachments, web = ui.composer.web, folder = null, later = false, ...opts }, extra = {}) {
  if (S.live && S.tid && S.live.tid === S.tid && !extra.edit_of) {
    return later ? queueLater({ text, mode, attachments, web, folder, ...opts }) : steer({ text, mode, attachments, web });
  }
  if (S.live) { toast('Wait for this answer to finish, or stop it first.'); return false; }
  // 2026-11-29 audit X3: no navigator.onLine block here or in steer(). The bridge and harness are on 127.0.0.1 and a
  // local model answers with no network; MDN navigator.onLine: false only means no network connection at all, and true
  // cannot be taken to mean internet access, so it says nothing about whether this answer can run. A real failure
  // still shows its error (api.js NETWORK / the run's error event).
  const first = !S.tid;
  const from = ui.composer.input.getBoundingClientRect();   // where the words are typed, before the box moves
  if (first) { leavePage(); showThread(); }   // the project page's box sends from the page (pageCtx.mountProjectComposer)
  const userMsg = { id: null, text, attachments: attachments || [] };
  const uv = addUser(userMsg);
  uv.el.classList.add('enter');
  flyFromComposer(uv, from);
  const run = newRun({ mode });
  const view = addAi(run, { live: true, showThinking: store.get('showThinking', false) });
  pinToTop(uv, view);
  // the folder is fixed when the chat is made; later messages in the chat do not send it
  if (first) { S.folder = folder; ui.composer.setFolder(folder, { locked: true }); }
  // 2026-11-28 parity: the + menu's switches (thinking, Research, permission mode, computer, browser, connectors) go
  // with each message; memory and incognito only when the chat starts (ha-11817273:44-61, 82)
  const o = { thinking: ui.composer.thinking, permission_mode: ui.composer.perm, ...opts };
  const body = { text, mode, web, model: ui.composer.model, attachments: (attachments || []).map((a) => a.hash), ...(first && folder ? { folder } : {}),
    ...(first && S.project ? { project: S.project } : {}),
    thinking: o.thinking, permission_mode: o.permission_mode, research: !!o.research, computer_use: !!o.computer_use,
    browser: o.browser || '', mcp_off: o.mcp_off || [], design: o.design || '', output: o.output || '',
    ...(first ? { memory: o.memory !== false, incognito: !!S.incognito } : {}), ...extra };
  attach(view, run, { path: `/api/threads/${S.tid || 'new'}/runs`, body, userTurn: uv, first });
  return true;
}

// A message typed while the chat is answering joins the running task (Claude Code: queued, seen at the next step);
// the bridge screens it and hands it to the harness session. Shown at once; put back in the box if refused.
// Claude desktop while it answers: Enter sends (the model gets it at its next step, "Send now" gives it at once);
// Ctrl+Enter queues it for after the answer. S.pending holds those bubbles until they are delivered or sent.
S.pending = [];

function steer({ text, mode, attachments, web }, uv = null) {
  if (!uv) {
    uv = addUser({ id: null, text, attachments: attachments || [], pending: 'next' });
    uv.el.classList.add('enter');
    S.stick = true; scrollToEnd(true);
  }
  const item = { uv, kind: 'next', tid: S.tid, payload: { text, mode, attachments, web } };
  S.pending.push(item);
  return api(`/api/threads/${S.tid}/runs`, { method: 'POST', body: { text, mode, web, model: ui.composer.model, attachments: (attachments || []).map((a) => a.hash) } })
    .then((r) => { uv.msg.id = r && r.user_msg_id; uv.msg.pending = uv.msg.pending && 'next'; uv.render(); return true; })
    .catch((e) => {
      dropPending(item, true);
      const cur = ui.composer.takeDraft();
      ui.composer.putDraft({
        text: [text, cur.text].filter((s) => s && s.trim()).join('\n\n'),
        atts: [...(attachments || []), ...(cur.atts || [])],
      });
      toast(e.message || 'Could not send.');
      return false;
    });
}

function queueLater(payload) {
  const uv = addUser({ id: null, text: payload.text, attachments: payload.attachments || [], pending: 'later' });
  uv.el.classList.add('enter');
  S.stick = true; scrollToEnd(true);
  S.pending.push({ uv, kind: 'later', tid: S.tid, payload });
  return true;
}

function dropPending(item, removeBubble) {
  S.pending = S.pending.filter((x) => x !== item);
  if (removeBubble) {
    const i = S.turns.findIndex((t) => t.view === item.uv);
    if (i >= 0) S.turns.splice(i, 1);
    item.uv.el.remove();
  } else { delete item.uv.msg.pending; delete item.uv.msg.sending; item.uv.render(); }
}

async function sendNow(uv) {
  const item = S.pending.find((x) => x.uv === uv);
  if (!item) return;
  const live = S.live && S.live.tid === item.tid ? S.live : null;
  if (!live) {                                   // the answer has ended: send it as a normal message
    dropPending(item, true);
    send(item.payload);
    return;
  }
  uv.msg.sending = true; uv.render();
  if (item.kind === 'later') {                   // join the running task first, then ask for it at once
    S.pending = S.pending.filter((x) => x !== item);
    uv.msg.pending = 'next';
    if (!(await steer(item.payload, uv))) return;
  }
  try {
    const r = await api(`/api/runs/${live.run.id}/send_now`, { method: 'POST' });
    if (!r || !r.ok) { uv.msg.sending = false; uv.render(); toast('It will reach the model at its next step.'); }
  } catch (e) { uv.msg.sending = false; uv.render(); toast(e.message || 'Could not send now.'); }
}

// the model has a queued message (bridge event message.delivered): the oldest "next" bubble of that chat is done
function delivered(tid) {
  const item = S.pending.find((x) => x.tid === tid && x.kind === 'next');
  if (!item) return;
  dropPending(item, false);
  // the answer now covers this message too: the bubble goes above that answer (where a reload shows it, since the
  // bridge saved it before the answer), not below it where it looks unanswered (2026-11-02 owner)
  const live = S.live && S.live.tid === tid ? S.live : null;
  if (!live) return;
  const ui_ = S.turns.findIndex((t) => t.view === item.uv), ai = S.turns.findIndex((t) => t.view === live.view);
  if (ui_ < 0 || ai < 0 || ui_ < ai) return;
  const [turn] = S.turns.splice(ui_, 1);
  S.turns.splice(ai, 0, turn);
  live.view.el.before(item.uv.el);
}

// the answer has ended (finished or stopped): what was sent with Enter is in it; the first Ctrl+Enter one goes next
// (Claude Code: after Esc or the end of the turn, queued messages are sent; CC1-01-46, CC1-13-18)
function afterAnswer(tid) {
  S.pending.filter((x) => x.tid === tid && x.kind === 'next').forEach((x) => dropPending(x, false));
  const next = S.pending.find((x) => x.tid === tid && x.kind === 'later');
  if (next && tid === S.tid) { dropPending(next, true); setTimeout(() => send(next.payload), 0); }
}

function attach(view, run, { path, body, runId, lastSeq, userTurn, first }) {
  const abort = new AbortController();
  const live = { view, run, abort, tid: S.tid, cancelRequested: false };
  S.live = live;
  try { window.arcnaveDesktop && window.arcnaveDesktop.setBusy && window.arcnaveDesktop.setBusy(true); } catch { /* older app */ }
  ui.composer.setBusy(true);
  view.el.setAttribute('aria-busy', 'true');
  announce('Arcnave is answering.');
  refreshLastFlags();
  const tidAtStart = S.tid;
  streamRun({
    path, body, runId, lastSeq, signal: abort.signal,
    onReconnect: () => { if (S.live === live) view.setConn('reconnecting'); },
    onConnected: () => { if (S.live === live) view.setConn(null); },
    onEvent: (ev) => {
      if (S.live !== live) return 'stop';
      reduce(run, ev);
      if (ev.event === 'run.started') {
        if (live.cancelRequested && ev.run_id) {
          api(`/api/runs/${ev.run_id}/cancel`, { method: 'POST' }).catch(() => {});
        }
        if (userTurn && ev.user_msg_id) { userTurn.msg.id = ev.user_msg_id; userTurn.render(); }
        if (!S.tid || first) {
          S.tid = ev.thread_id; live.tid = ev.thread_id;
          if (location.hash !== '#/c/' + ev.thread_id) history.replaceState(null, '', '#/c/' + ev.thread_id);
          ui.sidebar.upsert({ id: ev.thread_id, title: 'New chat', updated_at: Date.now() / 1000, pinned: false, running: true, folder: S.folder, project: S.project || 'default' });
          ui.sidebar.setActive(ev.thread_id);
          setTitle('New chat', false);
          autoRightBar();
        } else ui.sidebar.upsert({ id: S.tid, updated_at: Date.now() / 1000, running: true });
      }
      if (ev.event === 'thread.title') { ui.sidebar.upsert({ id: live.tid, title: ev.title }); if (live.tid === S.tid) setTitle(ev.title); }
      if (ev.event === 'approval.requested') approvalWaiting(live.tid, ev);
      if ((ev.event === 'approval.resolved' && pendingApprovals(run).length === 0) || TERMINAL.has(ev.event)) approvalCleared(live.tid);
      if (ev.event === 'message.delivered') delivered(live.tid);
      if (ev.event === 'computer.action') computerUseOn(live, ev);
      // the harness left plan mode after the user approved the plan: the permission chip follows (permission-modes.md)
      if (ev.event === 'permission.mode' && live.tid === S.tid && ev.mode) { ui.composer.perm = ev.mode; ui.composer.renderPerm(); }
      if (ev.event === 'artifact') {
        // Claude: "An artifact opens in its own window beside the chat" (Help Center, Work with artifacts; ledger
        // APP-21-13). A page or picture the model made opens in the right bar's preview as it arrives (owner 2026-11-28
        // "claude mari venum": the Faraday animation stayed a small card). Live runs only, never when an old chat loads;
        // the message box keeps the focus.
        if (live.tid === S.tid && /\.(html?|svg)$/i.test(ev.path || '')) openFileQuiet(ev.path);
        else refreshPanel();
      }
      if (ev.event === 'artifact.removed' && live.tid === S.tid) refreshPanel();
      // the chat's files, the attached ones included, as soon as the chat exists and after each step (owner
      // 2026-11-18 "files la na onu attach paniruken but files la 0 nu kaatuthu")
      if ((ev.event === 'run.started' || ev.event === 'step.finished') && live.tid === S.tid) refreshPanelSoon();
      if (/^(plan|todos|step\.|source|usage)/.test(ev.event) && live.tid === S.tid) asideSoon();
      // streamed words count into Tokens used as they arrive; the Details panel redraws at most once a second for them
      else if (/delta$/.test(ev.event) && live.tid === S.tid && Date.now() - (live.ovAt || 0) > 1000) { live.ovAt = Date.now(); asideSoon(); }
      if (ev.event === 'source' && ui.panel.isOpen) ui.panel.setSources(run.sources);
      // 2026-11-29 owner: no toast for every memory save; the step list shows the memory step, Settings > Memory lists it
      view.update();
    },
  }).then((term) => {
    if (S.live === live) finishLive(live, term);
  }).catch((e) => {
    if (e.name === 'AbortError') return;                       // detached (new chat, other thread, sign out)
    if (S.live !== live) return;
    // 2026-11-29 audit X2: the bridge says this chat already has a run going (409 THREAD_BUSY: Retry or Regenerate after
    // the stream was lost, or another window). Instead of an error, open the chat again from the bridge: its
    // GET /api/threads/{id} returns that run as live_run and openThread attaches to it with Last-Event-ID, the resume
    // the stream already uses (HTML spec, Server-sent events). The question goes back in the box, as before.
    if (e.code === 'THREAD_BUSY' && tidAtStart && tidAtStart === S.tid) {
      try { window.arcnaveDesktop && window.arcnaveDesktop.setBusy && window.arcnaveDesktop.setBusy(false); } catch { /* older app */ }
      if (userTurn && userTurn.msg.text) ui.composer.setText(userTurn.msg.text);
      toast('This chat is still answering. Showing that answer.');
      openThread(tidAtStart, { force: true });
      return;
    }
    if (e.code === 'THREAD_BUSY') {
      toast('This chat is still answering in another tab.');
    }
    if (!run.id && userTurn && e.status && e.status < 500 && e.code !== 'NETWORK') {
      // rejected before the run started: put the text and attachments back in the box without overwriting any new draft
      const i = S.turns.findIndex((t) => t.view === userTurn);
      if (i >= 0) removeTurnsFrom(i);
      const cur = ui.composer.takeDraft();
      ui.composer.putDraft({
        text: [userTurn.msg.text || '', cur.text].filter((s) => s && s.trim()).join('\n\n'),
        atts: [...(userTurn.msg.attachments || []), ...(cur.atts || [])],
      });
      if (e.code !== 'THREAD_BUSY') toast(e.message || 'Could not send.');
      try { window.arcnaveDesktop && window.arcnaveDesktop.setBusy && window.arcnaveDesktop.setBusy(false); } catch { /* older app */ }
      S.live = null; ui.composer.setBusy(false);
      // sent from a project's page: back to that page, the text in its box (detach keeps it, mountProjectComposer puts it back)
      if (!S.turns.length && !tidAtStart && S.project && location.hash === '#/p/' + S.project) { route(); return; }
      if (!S.turns.length && !tidAtStart) { ui.composer.setFolder(S.folder); showLanding(); }
      return;
    }
    reduce(run, { event: 'error', code: e.code, message: e.message, retryable: e.retryable, ts: Date.now() / 1000 });
    view.setConn(null);
    finishLive(live, null);
  });
}

/** 2026-11-28: while the agent controls the screen the app says so (Claude Code computer use: "Claude is using your
 *  computer · press Esc to stop", a notice when done): a bar at the top of the chat with Stop, and in the desktop app a
 *  Windows notification, a global Esc and Arcnave's window left out of the agent's screenshots (main.cjs). */
function computerUseOn(live, ev) {
  if (!live.cuBar) {
    const bar = el('div', 'cu-bar'); bar.setAttribute('role', 'status');
    const dot = el('span', 'cu-dot');
    const txt = el('span', 'cu-text', 'Arcnave is using your computer');
    const act = el('span', 'cu-act', '');
    const hint = el('span', 'cu-hint', window.arcnaveDesktop ? 'Esc to stop' : '');
    const btn = el('button', 'cu-stop', 'Stop'); btn.type = 'button';
    btn.addEventListener('click', () => stop());
    bar.append(dot, txt, act, hint, btn);
    document.body.appendChild(bar);
    live.cuBar = bar;
    try { window.arcnaveDesktop && window.arcnaveDesktop.computerUse && window.arcnaveDesktop.computerUse.start(); } catch { /* older app */ }
  }
  const a = live.cuBar.querySelector('.cu-act');
  if (a) a.textContent = ev.title ? '· ' + ev.title : '';
  // 2026-11-29: the same action on the desktop app's always-on-top pill, seen while other apps cover Arcnave (main.cjs)
  try { window.arcnaveDesktop && window.arcnaveDesktop.computerUse && window.arcnaveDesktop.computerUse.action
    && window.arcnaveDesktop.computerUse.action(ev.title || ''); } catch { /* older app */ }
}
function computerUseOff(live) {
  if (!live.cuBar) return;
  live.cuBar.remove(); live.cuBar = null;
  try { window.arcnaveDesktop && window.arcnaveDesktop.computerUse && window.arcnaveDesktop.computerUse.end(); } catch { /* older app */ }
}

function finishLive(live, term) {
  S.live = null;
  computerUseOff(live);
  try { window.arcnaveDesktop && window.arcnaveDesktop.setBusy && window.arcnaveDesktop.setBusy(false); } catch { /* older app */ }
  updateTopTools();
  ui.composer.setBusy(false);
  live.view.el.removeAttribute('aria-busy');
  // screen readers hear that the answer is done (a third-party audit of claude.ai found completion was not announced:
  // dev.to/wiscer/screen-reader-experience-analysis-on-claudeai-433a; WAI-ARIA status role)
  if (live.tid === S.tid) announce(term && term.event === 'run.completed' ? 'Answer ready.' : term && term.event === 'run.cancelled' ? 'Stopped.' : 'Answer ended.');
  live.view.setConn(null);
  live.view.update();
  if (live.tid) ui.sidebar.upsert({ id: live.tid, running: false, needs_input: false, updated_at: Date.now() / 1000 });
  refreshLastFlags();
  refreshPanel();
  // voice mode reads the finished answer aloud
  if (term && term.event === 'run.completed' && live.tid === S.tid) dispatchEvent(new CustomEvent('arcnave:answer', { detail: { text: live.view.run.answer } }));
  if (term && term.event === 'run.completed' && document.hidden) {
    document.title = '✓ ' + (S.title || 'Answer ready') + ' · Arcnave';
    // the taskbar button flashes until the window is used (Electron BrowserWindow.flashFrame)
    if (desktop && desktop.attention) desktop.attention();
  }
  // Settings > Permissions > Notifications: off / in background / always (ChatGPT desktop, learn.chatgpt.com/docs/notifications)
  if (term && term.event === 'run.completed' && (document.hidden || !document.hasFocus() || store.get('notifyWhen', '') === 'always')) {
    notify('Answer ready', S.title || 'Arcnave finished your answer.', { always: true });
  }
  // W009-29: also notify when the run hits an error or is blocked and needs the user (not while they are viewing it;
  // a waiting approval notifies through approvalWaiting)
  if (term && (term.event === 'error' || term.event === 'run.blocked') && (document.hidden || !document.hasFocus())) {
    notify(term.event === 'error' ? 'Arcnave hit an error' : 'Arcnave needs your input',
      term.event === 'error' ? String(term.message || S.title || 'The answer stopped with an error.').slice(0, 120)
        : (S.title || 'Your message was not answered; open the chat to see why.'));
  }
  if (live.tid === S.tid && !document.querySelector('dialog[open]') && (!document.activeElement || document.activeElement === document.body || ui.thread.contains(document.activeElement))) {
    ui.composer.focus();
  }
  afterAnswer(live.tid);
}

/** OS notification, only when the user turned it on in Settings and the browser granted it. */
function notify(title, body) {
  const when = store.get('notifyWhen', store.get('notify', false) ? 'background' : 'off');
  if (when === 'off' || !('Notification' in window) || Notification.permission !== 'granted') return;
  if (when === 'background' && !document.hidden && document.hasFocus()) return;
  try {
    const n = new Notification(title, { body, silent: false });
    n.onclick = () => { window.focus(); n.close(); };
  } catch (e) { /* no notification support */ }
}

/* An approval that waits must not be missed (audit 2026-11-07 U04). Claude Code fires its `permission_prompt`
   notification when "Claude needs you to approve a tool use … and the prompt has waited about six seconds" (hooks guide),
   and Projects marks such threads "Waiting on you" with a dot on the Overview button (claude-projects docs). Here: the
   window title, the sidebar pill, and the opt-in OS notification after the same six seconds, unless answered by then. */
const approvalTimers = new Map();
function approvalWaiting(tid, ev) {
  if (!tid) return;
  ui.sidebar.upsert({ id: tid, needs_input: true });
  const what = ev.kind === 'question' ? 'Question for you' : 'Needs your OK';
  if (document.hidden || tid !== S.tid) document.title = '⚠ ' + what + ' · Arcnave';
  clearTimeout(approvalTimers.get(tid));
  approvalTimers.set(tid, setTimeout(() => {
    approvalTimers.delete(tid);
    const t = S.threads.find((x) => x.id === tid) || ui.sidebar.threads.find((x) => x.id === tid);
    if (document.hidden || tid !== S.tid) notify(what, (ev.action || '').slice(0, 120) || 'Arcnave is waiting for your answer.');
    else if (!t || t.needs_input) { /* on screen: the card itself is the notice */ }
  }, 6000));
}
function approvalCleared(tid) {
  if (!tid) return;
  clearTimeout(approvalTimers.get(tid)); approvalTimers.delete(tid);
  ui.sidebar.upsert({ id: tid, needs_input: false });
  if (document.title.startsWith('⚠ ')) document.title = (S.tid ? (S.title || 'New chat') : 'Arcnave') + (S.tid ? ' · Arcnave' : '');
}

/* A run the user walked away from (another chat open) is not streamed here, so the sidebar asks the bridge: while any
   thread is running and not the open one, re-read the list every 10 s and raise the same notice when one starts
   waiting (the bridge's thread row carries `needs_input`). */
function setupRunWatch() {
  const seen = new Set();
  addAppInterval(async () => {
    if (!ui) return;
    // the sidebar's list is the live one (attach/finishLive upsert `running` there; S.threads is the last server read)
    const away = (ui.sidebar.threads || S.threads).some((t) => (t.running || t.needs_input) && t.id !== S.tid);
    if (!away) return;
    try {
      const d = await api('/api/threads');
      if (!ui) return;
      S.threads = d.threads;
      ui.sidebar.setThreads(S.threads);
      ui.sidebar.setActive(S.tid);
    } catch (e) { return; }
    for (const t of S.threads) {
      if (t.needs_input && t.id !== S.tid && !seen.has(t.id)) { seen.add(t.id); approvalWaiting(t.id, { kind: 'confirm', action: t.title || '' }); }
      if (!t.needs_input) seen.delete(t.id);
    }
  }, 10000);
}

async function stop() {
  const live = S.live;
  if (!live) return;
  live.cancelRequested = true;
  if (!live.run.id) { live.abort.abort(); reduce(live.run, { event: 'run.cancelled', ts: Date.now() / 1000 }); finishLive(live, null); return; }
  ui.composer.stop.disabled = true;
  try { await api(`/api/runs/${live.run.id}/cancel`, { method: 'POST' }); }
  catch (e) { toast('Could not stop: ' + e.message); }
  finally { if (ui) ui.composer.stop.disabled = false; }
}

async function approve(view, a, payload) {
  try { await api(`/api/runs/${view.run.id}/approvals/${a.id}`, { method: 'POST', body: payload }); }
  catch (e) { toast('Could not send your answer: ' + e.message); throw e; }
}

function regenerate(view) {
  if (S.live) return;
  const i = S.turns.findIndex((t) => t.view === view);
  const msgId = view.run.answerMsgId;
  if (!msgId) { retry(view); return; }
  removeTurnsFrom(i);
  const run = newRun({ mode: view.run.mode });
  const v = addAi(run, { live: true, showThinking: store.get('showThinking', false) });
  // the bridge keeps the same list; 2026-11-28 audit: and only its last 10 (bridge `del vers[:-10]`)
  v.versions = [...(view.versions || []), { id: msgId, text: view.run.answer }].slice(-10);
  S.stick = true; scrollToEnd(true);
  attach(v, run, { path: `/api/threads/${S.tid}/runs`, body: { regenerate_of: msgId, mode: ui.composer.mode, web: ui.composer.web, model: ui.composer.model } });
}

function retry(view) {
  if (S.live) return;
  const i = S.turns.findIndex((t) => t.view === view);
  const u = S.turns.slice(0, i).reverse().find((t) => t.kind === 'user');
  if (!u) return;
  editFrom(u.view, u.view.msg.text, view.run.mode);
}

function editFrom(userTurn, text, mode) {
  if (S.live) { toast('Wait for this answer to finish, or stop it first.'); return; }
  const i = S.turns.findIndex((t) => t.view === userTurn);
  const msg = userTurn.msg;
  removeTurnsFrom(i);
  const ok = send({ text, mode: mode || ui.composer.mode, attachments: msg.attachments || [] }, msg.id ? { edit_of: msg.id } : {});
  // the new question is the newest version of this message: < n/n > shows at once (the bridge keeps the old path)
  if (ok && msg.id) {
    // 2026-11-28 audit: the bridge keeps at most 10 branches per message (`if len(b["alts"]) > 10`), so the count stops there
    const count = Math.min(10, ((msg.branch && msg.branch.count) || 1) + 1);
    const nu = [...S.turns].reverse().find((t) => t.kind === 'user');
    if (nu) { nu.view.msg.branch = { slot: (msg.branch && msg.branch.slot) || msg.slot || msg.id, count, index: count - 1 }; nu.view.render(); }
  }
}

async function feedback(view, rating, btn) {
  const id = view.run.answerMsgId;
  const prev = view.rating;
  view.rating = rating; view.update();
  if (!id) return;
  try {
    await api(`/api/messages/${id}/feedback`, { method: 'POST', body: { rating, thread_id: S.tid } });
    if (rating === 'down') {
      menu(btn, [
        { label: 'Wrong or made up', onClick: () => reason(id, 'wrong') },
        { label: 'Did not do what I asked', onClick: () => reason(id, 'off_task') },
        { label: 'Too slow or too long', onClick: () => reason(id, 'slow_long') },
        { label: 'Something else', onClick: () => reason(id, 'other') },
        '-',
        { label: 'Tell us more…', icon: 'pencil', onClick: async () => {
          const text = await promptDialog({ title: 'What went wrong?', placeholder: 'What was wrong with this answer, and what would have been better?', ok: 'Send', multiline: true });
          if (text) reason(id, 'other', text);
        } },
      ], { cls: 'menu-reasons' });
    }   /* 2026-11-29 owner ("ethukellam antha black card varuthunu paaru stop panu"): no toast; the screen already shows it (Material 3 snackbars) */
  } catch (e) {
    view.rating = prev; view.update();
    toast('Could not save feedback: ' + e.message);
  }
}

async function reason(id, r, comment = '') {
  try { await api(`/api/messages/${id}/feedback`, { method: 'POST', body: { rating: 'down', reason: r, comment } }); }   /* 2026-11-29 owner ("ethukellam antha black card varuthunu paaru stop panu"): no toast; the screen already shows it (Material 3 snackbars) */
  catch (e) { toast(e.message); }
}

/* ================================================================== panel data */
async function refreshPanel() {
  const ai = S.turns.filter((t) => t.kind === 'ai');
  const last = ai[ai.length - 1];
  ui.panel.setSources(last ? last.view.run.sources : []);
  if (!S.tid) { ui.panel.setFiles(null, []); updatePanelBadge(); return; }
  const tid = S.tid;
  try {
    const d = await api(`/api/threads/${tid}/files`);
    if (tid === S.tid) ui.panel.setFiles(tid, d.files);
  } catch (e) { /* keep the old list */ }
  updatePanelBadge();
}

let panelTimer = 0;
function refreshPanelSoon() { clearTimeout(panelTimer); panelTimer = setTimeout(refreshPanel, 400); }

function updatePanelBadge() {
  const n = ui.panel.files.length;
  const b = ui.filesBtn.querySelector('.tb-badge');
  b.textContent = n ? String(n) : '';
  b.hidden = !n;
  const runs = S.turns.filter((t) => t.kind === 'ai').map((t) => t.view.run);
  const ns = new Set(runs.flatMap((r) => r.sources.map((x) => x.doc + '|' + x.page))).size;
  const bs = ui.srcBtn.querySelector('.tb-badge');
  bs.textContent = ns ? String(ns) : ''; bs.hidden = !ns;
  ui.panelBtn.hidden = false;      // always there in a chat: it brings the folded summary card back (CSS hides it on the home page)
  renderAside();
}

/** Summary card beside the chat, laid out like Perplexity's: one card, each section opens in place (Files lists the
 *  files; Sources splits into Library / Your files / Web, each opening to its passages; Usage lists tokens per answer).
 *  "»" folds the whole card away. */
const asideOpen = new Set(store.get('asideOpen', ['progress', 'agents']));   // Perplexity opens Agents and Progress
const HINTS = {
  files: 'Files the agent makes will appear here.',
  sources: 'Cited passages from the library, your files and the web will appear here.',
  usage: 'Tokens and time for each answer will appear here.',
};
// 2026-11-29 audit X4: "Library", not "Books" (general-purpose app, owner decision); web sources said "Books" (bug in code)
const kindLabel = (k) => (k === 'upload' ? 'Your files' : k === 'web' ? 'Web' : 'Library');
const kindIcon = (k) => (k === 'upload' ? 'fileText' : k === 'web' ? 'globe' : 'bookOpen');

function renderAside() {
  const a = ui.aside;
  a.textContent = '';
  const runs = S.turns.filter((t) => t.kind === 'ai').map((t) => t.view.run);
  const files = ui.panel.files;
  const seen = new Set(), sources = [];
  for (const r of runs) for (const s of r.sources) { const k = s.doc + '|' + s.page; if (!seen.has(k)) { seen.add(k); sources.push(s); } }
  const used = runs.filter((r) => r.usage);
  a.hidden = !S.tid;                                  // always there in a chat (Perplexity), empty sections say what will come
  ui.shell.classList.toggle('aside-folded', store.get('asideFolded', false));
  if (a.hidden) return;
  const toggle = (key) => { if (asideOpen.has(key)) asideOpen.delete(key); else asideOpen.add(key); store.set('asideOpen', [...asideOpen]); renderAside(); };

  const fold = iconBtn('chevronsRight', 'Hide this panel', { size: 16, cls: 'ib t-fold' });
  fold.addEventListener('click', () => { store.set('asideFolded', true); renderAside(); });
  const card = el('div', 't-card');
  const section = (key, label, value, extra, body) => {
    const hint = HINTS[key];
    if (!body) body = (box) => box.appendChild(el('p', 't-hint', hint));
    const open = asideOpen.has(key);
    const b = el('button', 't-row' + (open ? ' open' : '')); b.type = 'button';
    b.setAttribute('aria-expanded', String(!!open));
    b.append(el('span', 't-row-label', label), ...(extra ? [extra] : []), el('span', 't-row-value', value), icon(open ? 'chevronDown' : 'chevronRight', { size: 15 }));
    b.addEventListener('click', () => toggle(key));
    card.appendChild(b);
    if (open) { const box = el('div', 't-sec'); body(box); card.appendChild(box); }
  };

  // Agents and Progress come first, as in Perplexity: the sub-agents the harness ran, and the newest plan as a checklist.
  // Plan items are ticked only when the run has finished: the harness does not say which step finished which item.
  const agents = runs.flatMap((r) => Object.values(r.steps).filter((s) => /subagent|wide_research/.test(s.tool || '')));
  if (agents.length) section('agents', 'Agents', String(agents.length), null, (box) => {
    for (const s of agents) {
      const r = el('div', 't-agent');
      const st = s.status === 'running' ? 'Running' : s.status === 'failed' ? 'Failed' : 'Completed';
      r.append(icon('agent', { size: 16 }), el('span', 't-agent-text'));
      r.lastChild.append(el('span', 't-item-title', s.title), el('span', 't-agent-state t-' + st.toLowerCase(), st));
      box.appendChild(r);
    }
  });
  // Progress = the agent's task list (todo_write, as Claude Code shows its todos): each item ticks as the agent marks it
  // done. Without one, the list items of the agent's plan, ticked when the answer is done.
  const todoRun = [...runs].reverse().find((r) => r.todos && r.todos.length);
  const planned = todoRun ? null : [...runs].reverse().find((r) => r.plan && r.plan.steps && r.plan.steps.length);
  if (todoRun) section('progress', 'Progress', `${todoRun.todos.filter((t) => t.status === 'completed').length}/${todoRun.todos.length}`, null, (box) => {
    const running = todoRun.status === 'running';
    for (const t of todoRun.todos) {
      const st = t.status === 'completed' || todoRun.status === 'done' ? 'done' : t.status === 'in_progress' && running ? 'now' : 'todo';
      const r = el('div', 't-step t-todo ' + st);
      r.append(st === 'done' ? icon('check', { size: 15 }) : st === 'now' ? spinner(14) : el('span', 't-todo-dot'),
        el('span', '', t.content.replace(/\*\*|__|`/g, '')));
      box.appendChild(r);
    }
  });
  else if (planned) section('progress', 'Progress', '', null, (box) => {
    const done = planned.status === 'done';
    for (const p of planned.plan.steps) {
      const r = el('div', 't-step' + (done ? ' done' : ''));
      // plan steps are {n, text} (reducer parsePlan) or plain strings from the harness
      const text = typeof p === 'string' ? p : (p && (p.text || p.title)) || '';
      // the step is plain text here: drop the list number and markdown marks (**bold**, `code`)
      const plain = text.replace(/^\s*\d+[.)]\s*/, '').replace(/\*\*|__|`/g, '');
      r.append(icon(done ? 'check' : 'chevronRight', { size: 15 }), el('span', '', plain));
      box.appendChild(r);
    }
  });

  section('files', 'Files', files.length ? String(files.length) : '', null, files.length ? (box) => {
    for (const f of files) {
      const r = el('button', 't-item'); r.type = 'button';
      r.append(icon('fileText', { size: 15 }), el('span', 't-item-title', f.path));
      r.addEventListener('click', () => openPanelWith({ file: f.path }));
      box.appendChild(r);
    }
  } : null);

  const kinds = [...new Set(sources.map((s) => s.kind))];
  const stack = el('span', 't-row-kinds');
  for (const k of kinds.slice(0, 3)) { const d = el('span', 'src-kind src-kind-' + k); d.appendChild(icon(kindIcon(k), { size: 11 })); stack.appendChild(d); }
  section('sources', 'Sources', sources.length ? String(sources.length) : '', sources.length ? stack : null, sources.length ? (box) => {
    for (const k of kinds) {
      const list = sources.filter((s) => s.kind === k);
      const key = 'sources:' + k, open = asideOpen.has(key);
      const g = el('button', 't-group' + (open ? ' open' : '')); g.type = 'button';
      g.append(icon(kindIcon(k), { size: 15 }), el('span', 't-row-label', kindLabel(k)), el('span', 't-row-value', String(list.length)),
        icon(open ? 'chevronDown' : 'chevronRight', { size: 15 }));
      g.addEventListener('click', () => toggle(key));
      box.appendChild(g);
      if (!open) continue;
      for (const s of list) {
        const r = el('button', 't-src'); r.type = 'button';
        const meta = el('span', 't-src-meta');
        meta.append(el('span', '', s.doc), el('span', 't-src-page', `p. ${s.page}`));
        r.append(meta, el('span', 't-src-title', s.snippet || s.doc));
        r.addEventListener('click', () => { ui.panel.setSources(sources); openPanelWith({ source: s }); });
        box.appendChild(r);
      }
    }
  } : null);

  const total = used.reduce((n, r) => n + (r.usage.prompt_tokens || 0) + (r.usage.completion_tokens || 0), 0);
  section('usage', 'Usage', used.length ? fmtTokens(total) + ' tokens' : '', null, used.length ? (box) => {
    used.forEach((r, i) => {
      const row = el('div', 't-use');
      row.append(el('span', '', `Answer ${i + 1}`), el('span', 't-row-value',
        `${fmtTokens(r.usage.prompt_tokens)} in · ${fmtTokens(r.usage.completion_tokens)} out` + (r.endedAt ? ` · ${Math.max(1, Math.round(r.endedAt - r.startedAt))} s` : '')));
      box.appendChild(row);
    });
  } : null);
  a.append(fold, card);
}

/** The Details panel (owner 2026-11-18, against Claude's right bar: "organised, meaningful information"): what this
 *  chat runs on and what it holds, one row each, label left, value right; Sources and Files open as lists. Only facts
 *  the app has: the context fill is not shown because the harness does not report it per call. */
function renderOverview(box, go) {
  const runs = S.turns.filter((t) => t.kind === 'ai').map((t) => t.view.run);
  const files = ui.panel.files;
  const seen = new Set(), sources = [];
  for (const r of runs) for (const s of r.sources) { const k = s.doc + '|' + s.page; if (!seen.has(k)) { seen.add(k); sources.push(s); } }
  ui.panel.sources = sources;
  // 2026-11-28 owner ("right side bar romba old school ah iruku, trendy and modern ah maathu"): the numbers lead as
  // three tiles (context ring, tokens, time), the chat's lists sit in one rounded card with icon chips, and the
  // environment (folder, project, web) is a row of small chips at the bottom. Same facts as before, nothing invented.
  // data-key: the panel keeps a node across redraws only for the same key, so a kept row keeps the right click handler
  const group = (title) => {
    const g = el('section', 'ov-group'); g.dataset.key = 'g:' + (title || '');
    if (title) g.appendChild(el('div', 'ov-title', title));
    const card = el('div', 'ov-card'); card.dataset.key = 'c:' + (title || '');
    g.appendChild(card); box.appendChild(g); return card;
  };
  const row = (g, ic, label, value, onClick, extra) => {
    // is-empty: "None" / "0" / "—" rows are dimmed so the real values stand out (nature theme 2026-11-25)
    const r = el(onClick ? 'button' : 'div', 'ov-row' + (onClick ? ' is-link' : '') + (/^(None|0|—|Off)$/.test(String(value)) ? ' is-empty' : ''));
    r.dataset.key = 'r:' + label;
    if (onClick) { r.type = 'button'; r.addEventListener('click', onClick); }
    const chip = el('span', 'ov-ic'); chip.appendChild(icon(ic, { size: 15 }));
    r.append(chip, el('span', 'ov-label', label));
    if (extra) r.appendChild(extra);
    r.appendChild(el('span', 'ov-value', value));
    if (onClick) r.appendChild(icon('chevronRight', { size: 15 }));
    g.appendChild(r);
    return r;
  };

  // ---- the numbers: context, tokens, time
  const used = runs.filter((r) => r.usage);
  // new tokens only: every model call re-sends the whole chat, and the cached part of it is not new work (owner
  // 2026-11-18 "oru image ku 392K tokens en?": 14 calls of 18-36K, 90% cache hits). Context = the last call's size,
  // as Claude's context meter shows it. The bridge sends running totals after every model call (2026-11-18 evening);
  // Context is Claude Code's /context meter, Tokens opens to its /cost split. A streaming call counts as ~4 chars/token.
  const sum = (k) => used.reduce((n, r) => n + (r.usage[k] || 0), 0);
  const cached = sum('cached_tokens'), input = Math.max(0, sum('prompt_tokens') - cached);
  const streaming = runs.reduce((n, r) => n + (r.status === 'running' ? Math.round((r.streamChars || 0) / 4) : 0), 0);
  const output = sum('completion_tokens') + streaming;
  const total = input + output;
  const last = used.length ? used[used.length - 1].usage : null;
  const live = runs.some((x) => x.status === 'running');
  // the answer in progress counts too (owner 2026-11-18: "time working stuck aairuchu" while a run went on)
  const secs = runs.reduce((n, r) => n + (r.startedAt ? Math.max(0, (r.endedAt || (r.status === 'running' ? Date.now() / 1000 : r.startedAt)) - r.startedAt) : 0), 0);
  const ctx = last && last.context_tokens ? last.context_tokens : 0;
  const win = last && last.context_window ? last.context_window : 0;
  const pct = win ? Math.min(1, ctx / win) : 0;
  const stats = el('div', 'ov-stats'); stats.dataset.key = 'stats';
  const tile = (key, label, value, sub, extra, onClick) => {
    const t = el(onClick ? 'button' : 'div', 'ov-stat' + (onClick ? ' is-link' : '') + (value === '—' ? ' is-empty' : ''));
    t.dataset.key = 's:' + key;
    if (onClick) { t.type = 'button'; t.addEventListener('click', onClick); }
    const top = el('div', 'ov-stat-top'); top.append(el('span', 'ov-stat-label', label));
    if (extra) top.appendChild(extra);
    t.append(top, el('div', 'ov-stat-value', value));
    t.appendChild(el('div', 'ov-stat-sub', sub || ' '));
    stats.appendChild(t);
    return t;
  };
  const ring = el('span', 'ov-ring ov-ring--lg');
  ring.style.setProperty('--p', String(Math.round(pct * 1000) / 10));
  ring.classList.toggle('is-high', pct >= 0.8);
  if (ctx && win) ring.dataset.tip = `${Math.round(pct * 1000) / 10}% of the model's ${fmtTokens(win)} window`;
  tile('ctx', 'Context', ctx ? fmtTokens(ctx) : '—', ctx && win ? `of ${fmtTokens(win)}` : '', ctx && win ? ring : null);
  const split = el('ul', 'ov-split'); split.hidden = !ovTokensOpen || !total; split.dataset.key = 'split';
  for (const [k, v] of [['New input', input], ['Read from cache', cached], ['Output', output]]) {
    const li = el('li'); li.append(el('span', '', k), el('span', 'ov-split-v', fmtTokens(v))); split.appendChild(li);
  }
  const tokTile = tile('tok', 'Tokens', total ? fmtTokens(total) : '—', total ? (ovTokensOpen ? 'Hide split' : 'See split') : '',
    live ? el('span', 'ov-pulse') : null,
    total ? () => {
      ovTokensOpen = !ovTokensOpen; tokTile.classList.toggle('open', ovTokensOpen);
      // the tile may have been drawn into the redraw's scratch box and moved into the panel: look it up from the tile
      const sp = (tokTile.closest('.pn-body') || box).querySelector('.ov-split'); if (sp) sp.hidden = !ovTokensOpen;
      const sub = tokTile.querySelector('.ov-stat-sub'); if (sub) sub.textContent = ovTokensOpen ? 'Hide split' : 'See split';
    } : null);
  tokTile.classList.toggle('open', ovTokensOpen);
  tokTile.classList.toggle('is-live', live);
  tile('time', 'Time', secs ? fmtDuration(Math.round(secs)) : '—', runs.length ? `${runs.length} answer${runs.length === 1 ? '' : 's'}` : '');
  box.appendChild(stats);
  box.appendChild(split);

  // ---- what this chat holds
  const work = group('This chat');
  const todoRun = [...runs].reverse().find((r) => r.todos && r.todos.length);
  if (todoRun) {
    const finished = todoRun.status !== 'running';
    const done = finished ? todoRun.todos.length : todoRun.todos.filter((t) => t.status === 'completed').length;
    const list = el('ol', 'plan-list ov-plan'); list.hidden = !ovPlanOpen; list.dataset.key = 'plan';
    // no item marked in_progress while the run works: the first unfinished one is in hand (as the docked list shows)
    let nowIdx = todoRun.todos.findIndex((t) => t.status === 'in_progress');
    if (nowIdx < 0) nowIdx = todoRun.todos.findIndex((t) => t.status !== 'completed');
    // 2026-11-28 UI audit: one name and one number with the docked list (runview.js renderTodos: step k of n while
    // it works, n/n when it ends).
    const n = todoRun.todos.length;
    const shown = finished ? n : nowIdx >= 0 ? nowIdx + 1 : Math.min(done + 1, n);
    const bar = el('span', 'ov-bar'); bar.style.setProperty('--p', String(Math.round((finished ? 1 : done / n) * 100)));
    const r = row(work, 'list', 'Tasks', `${shown}/${n}`, () => { ovPlanOpen = !ovPlanOpen; r.classList.toggle('open', ovPlanOpen); list.hidden = !ovPlanOpen; }, bar);
    r.classList.toggle('open', ovPlanOpen);
    for (const [i, t] of todoRun.todos.entries()) {
      const st = t.status === 'completed' || finished ? 'done' : i === nowIdx ? 'now' : 'todo';
      const li = el('li', 'plan-item ' + st), mark = el('span', 'plan-mark');
      if (st === 'done') mark.appendChild(icon('check', { size: 13 })); else if (st === 'now') mark.appendChild(spinner(14));
      li.append(mark, el('span', 'plan-text', t.content.replace(/\*\*|__|`/g, '')));
      list.appendChild(li);
    }
    work.appendChild(list);
  }
  // 2026-11-19 owner ("claude la right side bar la kaatum enena agents ena work nu with stop option"): each helper agent
  // with what it does now, its tool uses, tokens and time, and a Stop for a running one. Adapts the Agent SDK's
  // task_started / task_progress and stop_task (SDK-30-299, SDK-30-300, SDK-32-38, SDK-32-153).
  const helpers = runs.flatMap((r) => Object.values(r.agents || {}).map((a) => ({ a, r })));
  if (helpers.length) {
    const nLive = helpers.filter(({ a }) => a.status === 'running').length;
    const list = el('div', 'ov-agents'); list.hidden = !ovAgentsOpen; list.dataset.key = 'agents';
    const pulse = nLive ? el('span', 'ov-pulse') : null;
    const r = row(work, 'users', 'Agents', nLive ? `${nLive} running` : String(helpers.length),
      () => { ovAgentsOpen = !ovAgentsOpen; r.classList.toggle('open', ovAgentsOpen); list.hidden = !ovAgentsOpen; }, pulse);
    r.classList.toggle('open', ovAgentsOpen);
    r.classList.toggle('is-live', !!nLive);
    for (const { a, r: run } of helpers) list.appendChild(agentCard(a, run));
    work.appendChild(list);
  } else {
    const agents = runs.flatMap((r) => Object.values(r.steps).filter((s) => /subagent|wide_research/.test(s.tool || '')));
    if (agents.length) row(work, 'users', 'Agents', String(agents.length), null);
  }
  row(work, 'bookOpen', 'Sources', String(sources.length), () => go('sources'));
  row(work, 'fileText', 'Files', String(files.length), () => go('files'));

  // ---- where it runs: small chips
  const envG = el('section', 'ov-group ov-env'); envG.dataset.key = 'g:env';
  envG.appendChild(el('div', 'ov-title', 'Environment'));
  const chips = el('div', 'ov-chips'); chips.dataset.key = 'chips';
  const chip = (key, ic, text, on, onClick, extra) => {
    const c = el(onClick ? 'button' : 'span', 'ov-chip' + (on ? ' is-on' : ''));
    c.dataset.key = 'e:' + key;
    if (onClick) { c.type = 'button'; c.addEventListener('click', onClick); }
    if (extra) c.appendChild(extra); else c.appendChild(icon(ic, { size: 13 }));
    c.appendChild(el('span', '', text));
    chips.appendChild(c);
  };
  const vm = document.querySelector('.tb-vm');
  if (vm && !vm.hidden) chip('vm', 'globe', vm.querySelector('.tb-vm-label')?.textContent || 'Model server', vm.dataset.state === 'on', () => vm.click(), el('span', 'ov-dot ov-' + (vm.dataset.state || 'none')));
  chip('folder', 'folder', S.folder ? folderName(S.folder) : 'No folder', !!S.folder);
  const pr = S.project && S.projects.find((x) => x.id === S.project);
  chip('project', 'briefcase', pr ? pr.name : 'No project', !!pr);
  const webOn = !!(ui.composer && ui.composer.web);
  chip('web', 'search', webOn ? 'Web on' : 'Web off', webOn);
  envG.appendChild(chips);
  box.appendChild(envG);
}

let ovTokensOpen = false;
let ovAgentsOpen = true;
let ovPlanOpen = false;          // the redraw keeps an opened Plan open
const ovAgentOpen = new Set();     // helper cards showing their full brief


function agentName(a) {
  // the Agent tool's 3-5 word description names the agent (SDK-32-181); older runs fall back to the brief's first line
  if (a.description) return a.description;
  const t = String(a.task || '').replace(/[*_`#>]/g, '').split(/\n|(?<=[.!?])\s/)[0].trim();
  return t ? (t.length > 64 ? t.slice(0, 63) + '…' : t) : `${a.kind[0].toUpperCase()}${a.kind.slice(1)} helper`;
}

const AGENT_END = { done: 'Done', partial: 'Stopped at its step limit · partial result', stopped: 'Stopped by you',
  error: 'Stopped by an error', cancelled: 'Stopped with the answer' };

function agentCard(a, run) {
  const now = Date.now() / 1000, running = a.status === 'running';
  const open = ovAgentOpen.has(a.id);
  const c = el('div', `ag-card ag-${a.status}` + (open ? ' open' : '') + (a.stopping ? ' is-stopping' : ''));
  c.dataset.key = 'a:' + a.id;
  // the panel keeps this node across redraws (panel.js keyed reconciliation), so the entrance plays once
  if (now - a.start < 0.7) c.classList.add('is-new');
  const ended = !running && a.end && now - a.end < 0.7;
  c.setAttribute('role', 'button'); c.tabIndex = 0;
  const toggle = () => { if (ovAgentOpen.has(a.id)) ovAgentOpen.delete(a.id); else ovAgentOpen.add(a.id); asideSoon(); };
  c.addEventListener('click', toggle);
  c.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); toggle(); } });
  const mark = el('span', 'ag-mark');
  if (running) mark.appendChild(spinner(13));
  else if (a.status === 'done') mark.appendChild(icon('check', { size: 11 }));
  else mark.appendChild(el('span', 'ag-mark-sq'));
  const head = el('div', 'ag-head');
  // compact (owner 2026-11-19 "chinnatha crisp ah vei too large vendam"): two lines, the kind in the tooltip
  const secs = Math.max(0, Math.round((a.end || now) - a.start));
  const name = el('span', 'ag-name', agentName(a)); name.title = `${a.kind} helper`;
  head.append(mark, name, el('span', 'ag-time', fmtDuration(secs)));
  if (running && run.status === 'running') {
    const b = el('button', 'ag-stop'); b.type = 'button'; b.dataset.key = 'stop:' + a.id;
    b.dataset.tip = 'Stop this agent'; b.setAttribute('aria-label', 'Stop ' + agentName(a));
    b.disabled = !!a.stopping;
    b.appendChild(el('span', 'ag-stop-sq'));
    b.addEventListener('click', (e) => { e.stopPropagation(); stopAgent(a, run); });
    head.appendChild(b);
  }
  const line = el('div', 'ag-line');
  const act = el('span', 'ag-act' + (running ? ' is-live' : ''), running ? (a.stopping ? 'Stopping…' : a.activity || 'Working') : AGENT_END[a.status] || 'Finished');
  line.append(act, el('span', 'ag-meta', `${a.tools} tool${a.tools === 1 ? '' : 's'} · ${fmtTokens(a.tokens || 0)}`));
  if (ended) c.classList.add('just-ended');
  c.append(head, line);
  if (open) c.appendChild(el('div', 'ag-task', a.task || ''));
  return c;
}

async function stopAgent(a, run) {
  if (a.stopping || !run.id) return;
  a.stopping = true; asideSoon();
  let ok = false;
  try { const r = await api(`/api/runs/${run.id}/agents/${encodeURIComponent(a.id)}/stop`, { method: 'POST' }); ok = !!(r && r.ok); }
  catch (e) { ok = false; }
  if (!ok && a.status === 'running') { a.stopping = false; toast('Could not stop this agent; it may have just finished.'); asideSoon(); }
}
// while an answer is live the Details numbers (time working, tokens) move once a second; the panel keeps unchanged rows
setInterval(() => { try { if (S.live && ui && ui.panel.isOpen) asideSoon(); } catch (e) { /* before boot */ } }, 1000);
let asideRaf = 0;
function asideSoon() { if (!asideRaf) asideRaf = requestAnimationFrame(() => { asideRaf = 0; renderAside(); if (ui.panel.isOpen && ui.panel.tab === 'overview' && !ui.panel.detail) ui.panel.render(); }); }

/** Opens the summary card at its Sources section (the "N sources" chip under an answer). */
function showSources(view) {
  if (ui.main.clientWidth >= 960 && !ui.aside.hidden) {
    store.set('asideFolded', false); asideOpen.add('sources');
    for (const s of view.run.sources) asideOpen.add('sources:' + s.kind);
    store.set('asideOpen', [...asideOpen]); renderAside();
  } else { ui.panel.setSources(view.run.sources); openPanelWith({ tab: 'sources' }); }
}

async function openFile(path) {
  if (!ui.panel.files.some((f) => f.path === path)) await refreshPanel();
  openPanelWith({ file: path });
}

/** openFile for a file that arrived during a run: the list is fetched fresh (the file is new) and the focus stays put. */
async function openFileQuiet(path) {
  const tid = S.tid;
  await refreshPanel();
  // 2026-11-28 audit: a file the user has open in the panel is not replaced by a newly made one (the list still updates;
  // WCAG 2.2 SC 3.2.5 Change on Request: context changes only on the user's request). The same file reopens to show its new version.
  const d = ui.panel.isOpen && ui.panel.detail;
  if (d && d.type === 'file' && d.f && d.f.path !== path) return;
  if (tid === S.tid) openPanelWith({ file: path, focus: false });
}

/* ================================================================== citation hover card */
let citeCard = null, citeHide = 0, citeFor = null;
function onCite(view, n, anchor, how) {
  const s = view.run.sources.find((x) => x.n === n);
  if (!s) return;
  if (how === 'click') { hideCite(); ui.panel.setSources(view.run.sources); openPanelWith({ source: s }); return; }
  clearTimeout(citeHide);
  if (!citeCard) {
    citeCard = el('div', 'cite-card');
    citeCard.setAttribute('role', 'tooltip');
    citeCard.addEventListener('pointerenter', () => clearTimeout(citeHide));
    citeCard.addEventListener('pointerleave', () => { citeHide = setTimeout(hideCite, 180); });
    document.body.appendChild(citeCard);
  }
  citeFor = anchor;
  citeCard.textContent = '';
  const head = el('div', 'cc-head');
  const kind = el('span', 'cc-kind');
  kind.append(icon(s.kind === 'upload' ? 'fileText' : s.kind === 'web' ? 'globe' : 'bookOpen', { size: 13 }), el('span', '', s.kind === 'upload' ? 'Your file' : s.kind === 'web' ? 'Web' : 'Library'));   // audit X4: neutral label
  head.append(el('span', 'cc-n', String(s.n)), kind);
  const doc = el('div', 'cc-doc', `${s.doc} · p. ${s.page}`);
  const snip = el('p', 'cc-snip', s.snippet);
  const open = el('button', 'cc-open'); open.type = 'button';
  open.append(el('span', '', 'Open page'), icon('chevronRight', { size: 14 }));
  open.addEventListener('click', () => { hideCite(); ui.panel.setSources(view.run.sources); openPanelWith({ source: s }); });
  citeCard.append(head, doc, snip, open);
  const r = anchor.getBoundingClientRect();
  citeCard.classList.add('in');
  const w = citeCard.offsetWidth, h = citeCard.offsetHeight;
  let x = r.left + r.width / 2 - w / 2; x = Math.max(12, Math.min(x, innerWidth - w - 12));
  let y = r.bottom + 8; if (y + h > innerHeight - 12) y = r.top - h - 8;
  citeCard.style.left = Math.round(x) + 'px'; citeCard.style.top = Math.round(y) + 'px';
  anchor.addEventListener('pointerleave', () => { citeHide = setTimeout(hideCite, 220); }, { once: true });
}
function hideCite() { if (citeCard) citeCard.classList.remove('in'); citeFor = null; }

/* ================================================================== drag and drop */
function setupDrop(main) {
  let depth = 0;
  const hasFiles = (e) => [...(e.dataTransfer?.types || [])].includes('Files');
  main.addEventListener('dragenter', (e) => { if (!hasFiles(e)) return; e.preventDefault(); depth++; ui.drop.hidden = false; });
  main.addEventListener('dragover', (e) => { if (hasFiles(e)) e.preventDefault(); });
  main.addEventListener('dragleave', () => { depth = Math.max(0, depth - 1); if (!depth) ui.drop.hidden = true; });
  main.addEventListener('drop', (e) => {
    if (!hasFiles(e)) return;
    e.preventDefault(); depth = 0; ui.drop.hidden = true;
    ui.composer.addFiles([...e.dataTransfer.files]);
  });
}

/** Select words in an answer -> "Ask about this" puts them in the message box as a quote (Claude: selected text shows
 *  a Reply tooltip and becomes a quote in the composer, support.claude.com/en/articles/12138966 release notes;
 *  Perplexity: highlight text to open a side chat). */
let quoteBtn = null;
function setupQuote() {
  quoteBtn = el('button', 'quote-ask'); quoteBtn.type = 'button'; quoteBtn.hidden = true;
  quoteBtn.append(icon('messageSquare', { size: 14 }), el('span', '', 'Ask about this'));
  document.body.appendChild(quoteBtn);
  let text = '';
  quoteBtn.addEventListener('mousedown', (e) => e.preventDefault());   // keep the selection
  quoteBtn.addEventListener('click', () => {
    const quote = text.split('\n').map((l) => '> ' + l).join('\n');
    const box = ui.composer.input, cur = box.value.trim();
    box.value = quote + '\n\n' + cur;
    box.dispatchEvent(new Event('input', { bubbles: true }));
    quoteBtn.hidden = true; getSelection().removeAllRanges();
    ui.composer.focus(); box.setSelectionRange(box.value.length, box.value.length);
  });
  const place = () => {
    const sel = getSelection();
    const t = sel && !sel.isCollapsed ? sel.toString().trim() : '';
    const node = t && sel.anchorNode && (sel.anchorNode.nodeType === 1 ? sel.anchorNode : sel.anchorNode.parentElement);
    if (!t || t.length > 2000 || !node || !node.closest('.turn-ai .answer, .turn-ai .tl-say-md')) { quoteBtn.hidden = true; return; }
    text = t;
    const r = sel.getRangeAt(0).getBoundingClientRect();
    quoteBtn.hidden = false;
    const w = quoteBtn.offsetWidth;
    quoteBtn.style.left = Math.round(Math.max(8, Math.min(innerWidth - w - 8, r.left + r.width / 2 - w / 2))) + 'px';
    quoteBtn.style.top = Math.round(r.top > 60 ? r.top - 42 : r.bottom + 8) + 'px';
  };
  document.addEventListener('mouseup', () => setTimeout(place, 0));
  document.addEventListener('keyup', (e) => { if (e.shiftKey) place(); });
  document.addEventListener('selectionchange', () => { const s = getSelection(); if (!s || s.isCollapsed) quoteBtn.hidden = true; });
  addEventListener('scroll', () => { quoteBtn.hidden = true; }, true);
}

/** One polite live region for short status words (role=status), read once by screen readers. */
let srLive = null;
function announce(text) {
  if (!srLive) { srLive = el('div', 'sr-only'); srLive.setAttribute('role', 'status'); srLive.setAttribute('aria-live', 'polite'); document.body.appendChild(srLive); }
  srLive.textContent = '';
  setTimeout(() => { srLive.textContent = text; }, 60);
}

/* ================================================================== phase 4: theme, text size, find, questions, export */
function setThemePref(p) { setTheme(p); }   /* 2026-11-29 owner ("ethukellam antha black card varuthunu paaru stop panu"): no toast; the screen already shows it (Material 3 snackbars) */

/** Ctrl + / − / 0: the whole app's size, as ChatGPT desktop's font-size keys (learn.chatgpt.com/docs/reference/commands). */
const ZOOMS = [0.8, 0.9, 1, 1.1, 1.2, 1.35];
function applyZoom() {
  const z = store.get('uiZoom', 1);
  document.documentElement.style.zoom = z === 1 ? '' : String(z);
}
function stepTextSize(d) {
  const cur = store.get('uiZoom', 1);
  let i = ZOOMS.indexOf(cur); if (i < 0) i = 2;
  const z = d === 0 ? 1 : ZOOMS[Math.max(0, Math.min(ZOOMS.length - 1, i + d))];
  store.set('uiZoom', z); applyZoom();
  toast(`Size ${Math.round(z * 100)}%`, { ms: 1200 });
}

/** Ctrl+F: find in this chat (ChatGPT, 2026-02-13: Ctrl+F finds text in the chat, Ctrl+G the next match). Matches are
 *  painted with the CSS Custom Highlight API (MDN), so the answer's DOM is not touched. */
let findUi = null;
function openFind() {
  if (!S.tid || !ui) return;
  if (findUi) { findUi.input.focus(); findUi.input.select(); return; }
  const bar = el('div', 'findbar'); bar.setAttribute('role', 'search');
  const input = el('input', 'findbar-input'); input.type = 'text'; input.placeholder = 'Find in chat'; input.setAttribute('aria-label', 'Find in this chat');
  const count = el('span', 'findbar-count'); count.setAttribute('aria-live', 'polite');
  const prev = iconBtn('chevronLeft', 'Previous match', { size: 16 }), next = iconBtn('chevronRight', 'Next match', { size: 16 }), x = iconBtn('x', 'Close find', { size: 16 });
  prev.querySelector('svg').style.transform = 'rotate(90deg)'; next.querySelector('svg').style.transform = 'rotate(90deg)';
  bar.append(icon('search', { size: 15 }), input, count, prev, next, x);
  ui.main.appendChild(bar);
  let ranges = [], at = 0;
  const hl = typeof CSS !== 'undefined' && CSS.highlights;
  const paint = () => {
    if (!hl) return;
    CSS.highlights.set('arc-find', new Highlight(...ranges));
    if (ranges[at]) CSS.highlights.set('arc-find-now', new Highlight(ranges[at])); else CSS.highlights.delete('arc-find-now');
  };
  const show = () => {
    count.textContent = input.value ? (ranges.length ? `${at + 1} of ${ranges.length}` : 'No matches') : '';
    paint();
    const r = ranges[at]; if (!r) return;
    const box = r.getBoundingClientRect(), sb = ui.scroller.getBoundingClientRect();
    if (box.top < sb.top + 60 || box.bottom > sb.bottom - 140) { S.stick = false; ui.scroller.scrollTop += box.top - sb.top - sb.height / 3; }
  };
  const run = () => {
    ranges = []; at = 0;
    const q = input.value.trim().toLowerCase();
    if (q.length) {
      const w = document.createTreeWalker(ui.thread, NodeFilter.SHOW_TEXT, { acceptNode: (n) => n.parentElement && n.parentElement.closest('.ai-actions, .u-actions, button, .menu') ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT });
      while (w.nextNode()) {
        const n = w.currentNode, t = n.textContent.toLowerCase();
        for (let i = t.indexOf(q); i >= 0 && ranges.length < 999; i = t.indexOf(q, i + q.length)) {
          const r = new Range(); r.setStart(n, i); r.setEnd(n, i + q.length); ranges.push(r);
        }
      }
    }
    show();
  };
  const step = (d) => { if (!ranges.length) return; at = (at + d + ranges.length) % ranges.length; show(); };
  const close = () => { if (hl) { CSS.highlights.delete('arc-find'); CSS.highlights.delete('arc-find-now'); } bar.remove(); findUi = null; ui.composer.focus(); };
  input.addEventListener('input', debounceFind(run));
  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') { e.preventDefault(); step(e.shiftKey ? -1 : 1); }
    else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); close(); }
  });
  prev.addEventListener('click', () => step(-1)); next.addEventListener('click', () => step(1)); x.addEventListener('click', close);
  findUi = { input, step, close };
  input.focus();
}
function debounceFind(fn) { let t = 0; return () => { clearTimeout(t); t = setTimeout(fn, 120); }; }

/** The questions of a long chat in one list (ChatGPT, 2026-06-08: a table of contents for long conversations). */
function openToc(anchor) {
  const qs = S.turns.filter((t) => t.kind === 'user' && t.view && t.view.el);
  if (!qs.length) return;
  const items = qs.map((t, i) => {
    const text = ((t.view.msg && t.view.msg.text) || t.view.el.textContent || '').replace(/\s+/g, ' ').trim();
    return { label: (text.length > 70 ? text.slice(0, 68) + '…' : text) || 'Question ' + (i + 1), icon: 'messageSquare',
      onClick: () => { S.stick = false; const s = ui.scroller; s.scrollTo({ top: t.view.el.getBoundingClientRect().top - s.getBoundingClientRect().top + s.scrollTop - 16, behavior: 'smooth' }); } };
  });
  menu(anchor || ui.titleBtn, [{ info: { title: `${qs.length} question${qs.length === 1 ? '' : 's'} in this chat`, rows: [] } }, ...items], { cls: 'toc-menu' });
}

/** The chat as Markdown or PDF (Perplexity: export a thread as PDF / Markdown / DOCX, help-center article 10354769). */
function chatMarkdown(onlyRun) {
  const out = [];
  if (!onlyRun) out.push(`# ${S.title || 'Arcnave chat'}`, '');
  for (const t of S.turns) {
    if (!t.view) continue;
    if (onlyRun && t.view !== onlyRun) continue;
    if (t.kind === 'user') out.push('**You:** ' + (((t.view.msg && t.view.msg.text) || '').trim()), '');
    else if (t.view.run) {
      // 2026-11-28 audit: the version shown with < k/N > is the one saved (bug in code: always the newest)
      out.push((onlyRun ? '' : '**Arcnave:**\n\n') + ((t.view.shownText ? t.view.shownText() : t.view.run.answer) || '').trim(), '');
      const src = t.view.run.sources || [];
      if (src.length) {
        out.push('Sources:');
        src.forEach((s, i) => {
          const label = s.doc || s.title || s.path || s.url || '';
          const page = s.page ? ` (p. ${s.page})` : '';
          out.push(`${i + 1}. ${label}${page}${s.url && s.url !== label ? ' — ' + s.url : ''}`);
        });
        out.push('');
      }
    }
  }
  return out.join('\n');
}
function safeName(s) { return (s || 'arcnave-chat').replace(/[\\/:*?"<>|]+/g, ' ').trim().slice(0, 80) || 'arcnave-chat'; }
function exportChat(kind, onlyRun) {
  if (kind === 'md') {
    const blob = new Blob([chatMarkdown(onlyRun)], { type: 'text/markdown;charset=utf-8' });
    const a = el('a'); a.href = URL.createObjectURL(blob); a.download = safeName(S.title) + '.md';
    document.body.appendChild(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 4000);
    return;
  }
  // PDF: the rendered chat (answers, tables, maths) in a print-only frame; the system dialog offers "Save as PDF"
  const f = el('iframe', 'print-frame'); f.setAttribute('aria-hidden', 'true');
  document.body.appendChild(f);
  const links = [...document.querySelectorAll('link[rel="stylesheet"]')].map((l) => `<link rel="stylesheet" href="${l.href}">`).join('');
  const body = onlyRun ? onlyRun.el.outerHTML : ui.thread.innerHTML;
  f.srcdoc = `<!doctype html><html data-theme="light"><head><meta charset="utf-8"><title>${safeName(S.title)}</title>${links}
    <style>body{background:#fff;padding:24px 32px}.ai-actions,.u-actions,.jump,.act-head,.plan-card,button{display:none!important}
    .turn{max-width:760px;margin:0 auto 18px}</style></head><body><h1 style="font:600 22px/1.3 var(--font-ui)">${(S.title || 'Arcnave chat').replace(/</g, '&lt;')}</h1>${body}</body></html>`;
  f.addEventListener('load', () => { setTimeout(() => { try { f.contentWindow.focus(); f.contentWindow.print(); } catch (e) { toast('Could not open printing: ' + e.message); } setTimeout(() => f.remove(), 60000); }, 300); }, { once: true });
}

/* ================================================================== keyboard */
function setupKeys(signal) {
  setupQuote();
  document.addEventListener('keydown', (e) => {
    if (!ui || e.isComposing) return;
    const mod = e.ctrlKey || e.metaKey;
    const k = e.key.toLowerCase();
    const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement?.tagName) || document.activeElement?.isContentEditable;
    // Ctrl+F / Ctrl+G work while the find bar has focus too (ChatGPT: Ctrl+F find, Ctrl+G next match)
    if (mod && !e.shiftKey && k === 'f' && S.tid) { e.preventDefault(); openFind(); return; }
    if (mod && k === 'g' && findUi) { e.preventDefault(); findUi.step(e.shiftKey ? -1 : 1); return; }
    if (document.querySelector('dialog[open]')) return;
    // 2026-11-25 phase 4 (learn.chatgpt.com/docs/reference/commands): Ctrl+N new chat, Ctrl+B sidebar, Ctrl +/-/0 size
    if (mod && !e.shiftKey && !e.altKey && k === 'n') { e.preventDefault(); newChat(S.folder); }
    else if (mod && !e.shiftKey && k === 'b') { e.preventDefault(); setSidebar(ui.shell.dataset.sb !== 'open'); }
    else if (mod && (e.key === '=' || e.key === '+')) { e.preventDefault(); stepTextSize(1); }
    else if (mod && (e.key === '-' || e.key === '_')) { e.preventDefault(); stepTextSize(-1); }
    else if (mod && e.key === '0') { e.preventDefault(); stepTextSize(0); }
    else if (mod && e.shiftKey && k === 'o') { e.preventDefault(); newChat(S.folder); }
    // listed in Settings > Keyboard shortcuts since 2026-11-16 but had no handler (found 2026-11-25)
    else if (mod && e.shiftKey && k === 'c' && !(getSelection() && String(getSelection()))) {
      const ai = S.turns.filter((t) => t.kind === 'ai' && t.view.run && (t.view.shownText ? t.view.shownText() : t.view.run.answer));
      if (ai.length) {
        const last = ai[ai.length - 1].view;
        const txt = last.shownText ? last.shownText() : last.run.answer;
        e.preventDefault();
        navigator.clipboard.writeText(txt).then(() => toast('Copied the last answer'), () => toast('Could not copy'));
      }
    }
    else if (mod && !e.shiftKey && k === 'k') { e.preventDefault(); openPalette(pageCtx); }
    else if (mod && !e.shiftKey && e.key === ',') { e.preventDefault(); openSettings({ onChange: () => {} }); }
    // 2026-11-25: Ctrl+M opens the model and effort picker; Ctrl+1..5 pick the effort (Low, Medium, High, Very high, Max)
    else if (mod && !e.shiftKey && k === 'm') { e.preventDefault(); ui.composer.togglePicker(); }
    else if (mod && !e.shiftKey && /^[1-5]$/.test(e.key)) { e.preventDefault(); ui.composer.setMode(['quick', 'think', 'deep', 'xhigh', 'max'][+e.key - 1]); ui.composer.focus(); }
    else if (mod && e.shiftKey && k === 's') { e.preventDefault(); setSidebar(ui.shell.dataset.sb !== 'open'); }
    else if (mod && e.shiftKey && k === 'f') { e.preventDefault(); if (S.tid) togglePanel(); }
    else if (mod && k === '/') { e.preventDefault(); openShortcuts(); }
    else if (e.key === 'Escape') {
      if (document.querySelector('.menu')) return;
      if (findUi) { e.preventDefault(); findUi.close(); return; }
      if (citeFor) { hideCite(); return; }
      if (isBrowserPaneOpen()) { e.preventDefault(); toggleBrowserPane(false); return; }
      if (ui.panel.isOpen && innerWidth < 1200) { e.preventDefault(); togglePanel(false); return; }
      if (ui.shell.dataset.sb === 'open' && innerWidth < 900) { e.preventDefault(); setSidebar(false); return; }
      if (S.live && !typing) { e.preventDefault(); stop(); }
    } else if (e.key === '/' && !typing && !mod) { e.preventDefault(); ui.composer.focus(); }
  }, { signal });
  // crossing the 900 px line: phones close the drawer; back on a wide screen the saved choice returns
  let small = innerWidth < 900;
  addEventListener('resize', () => {
    hideCite();
    if (!ui || (innerWidth < 900) === small) return;
    small = innerWidth < 900;
    ui.shell.dataset.sb = small ? 'closed' : store.get('sidebar', 'open');
    ui.sidebar.setRail(!small && ui.shell.dataset.sb === 'closed');
  }, { signal });
  // quick ask from the system-wide shortcut (desktop.js): a new chat with the box focused, unless one is being typed
  document.addEventListener('arcnave:quickask', () => {
    if (!ui || !S.user) return;
    if (!ui.composer.input.value.trim()) newChat(S.folder);
    setTimeout(() => ui && ui.composer.focus(), 60);
  }, { signal });
  document.addEventListener('visibilitychange', () => { if (!document.hidden && S.tid) document.title = (S.title || 'New chat') + ' · Arcnave'; }, { signal });
}

// Android BackHandler / hardware back bridge: closes the topmost overlay cleanly and returns true if handled.
window.__arcnaveBack = () => {
  const openDialogs = [...document.querySelectorAll('dialog[open]')];
  if (openDialogs.length) { openDialogs[openDialogs.length - 1].close(); return true; }
  if (document.querySelector('.menu')) { closeMenu(); return true; }
  if (findUi) { findUi.close(); return true; }
  if (citeFor) { hideCite(); return true; }
  if (isBrowserPaneOpen()) { toggleBrowserPane(false); return true; }
  if (ui && ui.panel && ui.panel.isOpen && innerWidth < 1200) { togglePanel(false); return true; }
  if (ui && ui.shell && ui.shell.dataset.sb === 'open' && innerWidth < 900) { setSidebar(false); return true; }
  return false;
};

/* ================================================================== health */
function setupHealth(signal) {
  let state = 'ok';
  const show = (kind, text, retry) => {
    if (!ui) return;
    ui.banner.textContent = '';
    if (!kind) return;
    const b = el('div', 'banner banner-' + kind);
    b.setAttribute('role', 'status');
    b.append(icon(kind === 'offline' ? 'wifiOff' : 'alert', { size: 16 }), el('span', '', text));
    if (retry) { const r = el('button', 'banner-btn', 'Check again'); r.type = 'button'; r.addEventListener('click', check); b.appendChild(r); }
    ui.banner.appendChild(b);
  };
  // one failed check is not an outage: the bridge's health call times out while the model is busy with a long answer
  // (seen 2026-11-01 in the desktop app mid-run), so the banner needs two failures in a row, and none while answering
  let misses = 0;
  const check = async () => {
    if (!ui) return;
    // 2026-11-29 audit X3: no network no longer stops the check: the bridge is on this computer and its health call
    // says whether the chosen model answers (MDN navigator.onLine: false only means no network connection)
    const offline = !navigator.onLine;
    let bad = null;
    try {
      // the model the message box will use (owner 2026-11-28: Qwen 3.8 Flash picked, the banner still spoke of the
      // default VM row that was down); the banner names it and says what can be done
      const id = ui.composer.model || '';
      const h = await api('/api/health' + (id ? '?model=' + encodeURIComponent(id) : ''));
      if (!ui) return;
      const row = id && ui.composer.modelRow ? ui.composer.modelRow(id) : null;
      if (h.model !== 'up') bad = ['warn', row && row.label
        ? `${row.label} is not answering. Pick another model, or try again when it is back.`
        : 'The model server is not answering. New messages will fail until it is back.'];
    } catch (e) { bad = ['warn', 'Cannot reach the harness right now.']; }
    if (!ui) return;
    if (!bad && offline) { misses = 0; state = 'offline'; show('offline', 'No network connection. Models on this computer still answer; web search and hosted models need the network.'); return; }
    if (!bad) { misses = 0; state = 'ok';   /* the offline banner going away says it (no toast, 2026-11-29 owner) */ show(null); return; }
    misses++;
    if (misses < 2 || S.live) { setTimeout(check, 5000); return; }
    state = 'down'; show(bad[0], bad[1], true);
  };
  check();
  addAppInterval(() => { if (!document.hidden) check(); }, 30000);
  // another model picked: check that one now instead of waiting for the next round
  document.addEventListener('arcnave:model', () => { misses = 1; check(); }, { signal });
  addEventListener('online', check, { signal });
  addEventListener('offline', check, { signal });
  addEventListener('focus', () => { if (state !== 'ok') check(); }, { signal });
  setupRunWatch();
}

boot();
