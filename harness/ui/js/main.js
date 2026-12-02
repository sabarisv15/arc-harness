// Arcnave, the app shell. A side bar (New chat, Automations, Artifacts, Skills; projects, history),
// a home page with the composer, threads in a sheet, and pages. It talks only to the harness that serves it (js/api.js).
import { h, icon, spinner, store, cleanTask, ago, toast, copyText } from './util.js';
import * as api from './api.js';
import { Page } from './page.js';
import { Composer } from './composer.js';
import { menu, closeMenus, dialog, promptText, confirmBox } from './ui.js';
import { db, newId, contextNote, stripNote, MODEL_NAME } from './state.js';
import { Views } from './views.js';
import { openSettings } from './settings.js';

// a chat = a session with a question in it (not a helper agent's, a scheduled job's or an upload's own session)
const isChat = (s) => !/-sub[a-z]{1,3}\d+$/.test(s.id) && !/^(job-|ingest$)/.test(s.id) && String(s.task || '').trim().length > 0;
/** When a chat was started: this app's ids carry the time; older ones fall back to when it was last opened here. */
export const startedAt = (sid) => { const m = /^c([0-9a-z]{8,9})[0-9a-z]{6}$/.exec(sid); const t = m ? parseInt(m[1], 36) / 1000 : 0; return t > 1.5e9 && t < 4e9 ? t : (db.seen[sid] || 0); };

const app = {
  view: 'home', sid: null, sessions: [], health: null, busySet: new Set(), waiting: new Set(), incognito: false,

  // ------------------------------------------------------------ build
  start() {
    const root = document.getElementById('app');
    this.page = new Page(this);
    this.composer = new Composer(this);
    this.views = new Views(this);

    const tb = (ic, label, tip, fn) => h('button', { class: 'ib', type: 'button', 'aria-label': label, 'data-tip': tip, onclick: fn }, icon(ic, 18));
    this.menuBtn = tb('menu', 'Menu', 'Menu', () => this.mainMenu(this.menuBtn));
    this.menuBtn2 = tb('menu', 'Menu', 'Menu', () => this.mainMenu(this.menuBtn2));
    this.backBtns = []; this.fwdBtns = [];
    const back = () => { const b = tb('left', 'Back', 'Back|Ctrl + [', () => this.back()); this.backBtns.push(b); return b; };
    const fwd = () => { const b = tb('right', 'Forward', 'Forward|Ctrl + ]', () => history.forward()); this.fwdBtns.push(b); return b; };
    const sideTop = h('div', { class: 'side-top' },
      tb('panel', 'Hide sidebar', 'Hide sidebar|Ctrl + .', () => this.toggleSide()), this.menuBtn, h('span', { class: 'grow' }),
      tb('search', 'Search chats', 'Search chats|Ctrl + E', () => this.palette()), back(), fwd());

    const nav = (id, ic, label, hash, kbd) => { const b = h('button', { class: 'nav-item', type: 'button', 'data-nav': id, onclick: () => this.go(hash) }, icon(ic, 18), h('span', { text: label }), kbd ? h('kbd', { text: kbd }) : null); return b; };
    this.navEl = h('nav', { class: 'nav', 'aria-label': 'Main' },
      nav('home', 'newChat', 'New chat', '#/', 'Ctrl+N'), nav('automations', 'calendar', 'Automations', '#/automations'),
      nav('artifacts', 'artifacts', 'Artifacts', '#/artifacts'), nav('skills', 'plug', 'Skills', '#/skills'));
    this.sideScroll = h('div', { class: 'side-scroll' });
    this.acctName = h('b', { text: 'This computer' });
    this.acctSub = h('small', { text: 'Checking the model…' });
    this.acct = h('button', { class: 'acct', type: 'button', onclick: () => this.acctMenu() }, icon('user', 18), h('span', {}, this.acctName, this.acctSub));
    this.side = h('aside', { class: 'side', 'aria-label': 'Sidebar' }, sideTop, this.navEl, h('div', { class: 'side-rule' }), this.sideScroll, this.acct);

    this.incogBtn = tb('ghost', 'Incognito', 'Incognito|Memory is not used or added to for this chat  ·  Ctrl + ;', () => this.setIncognito(!this.incognito));
    this.incogBtn.classList.add('home-only');
    this.mainTop = h('div', { class: 'main-top' },
      h('span', { class: 'mini' }, tb('panel', 'Show sidebar', 'Show sidebar|Ctrl + .', () => this.toggleSide()), this.menuBtn2, back(), fwd(), tb('plus', 'New', 'New|Ctrl + N', () => this.go('#/'))),
      h('span', { class: 'grow' }), this.incogBtn);

    this.homeMark = h('div', { class: 'home-mark' });
    this.homeTitle = h('h1', {});
    this.homeSlot = h('div', { style: 'width:100%' });
    this.home = h('section', { class: 'home' }, h('div', { class: 'home-inner' }, this.homeMark, this.homeTitle, this.homeSlot));
    this.stage = h('div', { class: 'stage' }, this.home, this.page.el, this.views.el);
    this.main = h('main', { class: 'main' }, this.mainTop, this.stage);
    root.replaceChildren(this.side, this.main);
    if (store.get('sideOff', false) || innerWidth <= 820) root.classList.add('side-off');
    this.root = root;

    this.tips();
    // a focus ring is for the keyboard: it shows after Tab, not after a click
    document.addEventListener('keydown', (e) => { if (e.key === 'Tab') document.documentElement.classList.add('kbd'); }, true);
    document.addEventListener('pointerdown', () => document.documentElement.classList.remove('kbd'), true);
    addEventListener('hashchange', () => this.route());
    document.addEventListener('keydown', (e) => this.keys(e));
    addEventListener('dragover', (e) => { if ([...(e.dataTransfer?.types || [])].includes('Files')) e.preventDefault(); });
    addEventListener('drop', (e) => { const fs = [...(e.dataTransfer?.files || [])]; if (fs.length) { e.preventDefault(); this.composer.addFiles(fs); } });
    matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => { if (db.prefs.theme === 'system') this.applyTheme(); });
    this.depth = 0;
    this.route(true);
    this.paintSide();
    this.loadSessions();
    this.checkHealth();
    setInterval(() => { if (!document.hidden) { this.checkHealth(); this.loadSessions(); } }, 60000);
    if (window.arcnaveDesktop && db.prefs.awake) { try { window.arcnaveDesktop.setKeepAwake(true); } catch (e) { /* older shell */ } }
  },

  // ------------------------------------------------------------ places
  go(hashPath) { if (location.hash === hashPath || (hashPath === '#/' && !location.hash)) this.route(); else location.hash = hashPath; },
  back() { if (history.length > 1 && (location.hash || '#/') !== '#/') history.back(); else this.go('#/'); },

  route(first) {
    // pages cross-fade (View Transitions); the first paint and a hidden window switch at once
    if (!first && document.startViewTransition && !document.hidden && !matchMedia('(prefers-reduced-motion: reduce)').matches) {
      const vt = document.startViewTransition(() => this.routeNow());
      vt.ready.catch(() => {}); vt.finished.catch(() => {});
    } else this.routeNow();
  },

  routeNow() {
    closeMenus();
    const hash = location.hash || '#/';
    let m;
    if ((m = hash.match(/^#\/c\/([\w.-]+)$/))) {
      const sid = m[1];
      const same = this.view === 'page' && this.sid === sid;
      this.sid = sid; this.show('page');
      if (!same) this.page.open(sid);
      if (db.unread[sid]) { delete db.unread[sid]; db.save('unread'); }
      db.seen[sid] = db.seen[sid] || Date.now() / 1000; db.save('seen');
      this.composer.setPlace('thread', { sid });
      this.composer.setBusy(this.busySet.has(sid));
    } else if ((m = hash.match(/^#\/(automations|artifacts|skills|p)(?:\/(.+))?$/))) {
      this.sid = null; this.page.clear(); this.page.sid = null;
      let param = null;
      if (m[2]) { try { param = decodeURIComponent(m[2]); } catch { param = m[2]; } }
      this.show(m[1]); this.views.show(m[1], param);
      this.composer.setBusy(false);
    } else {
      this.sid = null; this.page.clear(); this.page.sid = null;
      this.show('home'); this.composer.setPlace('home'); this.composer.setBusy(false); this.paintHome();
    }
    this.paintSide();
    if (innerWidth <= 820) this.root.classList.add('side-off');
  },

  show(view) {
    this.view = view;
    const home = view === 'home', page = view === 'page';
    this.home.hidden = !home; this.page.el.hidden = !page; this.views.el.hidden = home || page;
    this.main.classList.toggle('has-sheet', !home);
    if (home) this.homeSlot.append(this.composer.el);
    else if (page) this.page.dock.append(this.composer.el);
    document.title = page ? this.titleOf(this.sid) + ' · Arcnave' : home ? 'Arcnave' : ({ automations: 'Automations', artifacts: 'Artifacts', skills: 'Skills', p: 'Project' })[view] + ' · Arcnave';
    for (const b of this.navEl.children) b.classList.toggle('on', b.dataset.nav === view);
    if (home || page) setTimeout(() => this.composer.focus(), 30);
  },

  paintHome() {
    if (!this.homeMark.firstChild) this.homeMark.append(h('img', { src: '/static/img/logo.svg', alt: '' }));
    this.homeTitle.textContent = this.incognito ? 'Incognito: memory is off for this chat' : 'How can I help you today?';
  },

  setIncognito(on) {
    this.incognito = on; this.incogBtn.classList.toggle('icog', on);
    toast(on ? 'Incognito on: this chat does not use or add to memory.' : 'Incognito off.');
    if (this.view === 'home') this.paintHome();
  },

  toggleSide() { const off = this.root.classList.toggle('side-off'); store.set('sideOff', off); },

  // ------------------------------------------------------------ sending
  uploadSid() { if (this.view === 'page' && this.sid) return this.sid; if (!this.pendingSid) this.pendingSid = newId(); return this.pendingSid; },

  /** Send a message. opts: {text, atts, sid}. A new chat is made when there is no sid. Returns false when not sent. */
  send({ text, atts = [], sid = null }) {
    const c = this.composer;
    if (!navigator.onLine && c.web) { toast('You are offline. Turn Web off or reconnect.'); return false; }
    const isNew = !sid;
    if (isNew) { sid = this.pendingSid || newId(); this.pendingSid = null; }
    const project = isNew ? db.projects.find((p) => p.id === c.project) : db.projectOf(sid);
    let sendText = text;
    const first = isNew || (this.view === 'page' && this.sid === sid && this.page.turns.length === 0);
    if (first && project) sendText = contextNote('Project', project.name, project.desc) + sendText;
    const body = { session_id: sid, workspace: sid, web: c.web, effort: c.effort, attachments: atts.map((a) => a.hash), messages: [{ role: 'user', content: sendText }] };
    if (c.skills.size) body.skills = [...c.skills];
    if (this.incognito || !db.prefs.memory) body.memory = false;
    const folder = isNew ? c.folder : db.folders[sid];
    if (folder) body.folder = folder.path;

    if (!isNew && this.view === 'page' && this.sid === sid && this.page.busy) {            // goes into the running task
      this.page.noteQueued(text);
      api.startRun(body).then(() => { if (db.prefs.sendNow) api.send('POST', `/sessions/${encodeURIComponent(sid)}/send_now`).catch(() => {}); },
        (e) => { toast(e.message || 'Could not add that.'); c.setText(text); });
      return true;
    }
    if (isNew) {
      if (!this.incognito) {
        db.titles[sid] = db.titles[sid] || text.slice(0, 90);
        if (folder) db.folders[sid] = folder;
        if (project && !project.chats.includes(sid)) project.chats.unshift(sid);
        db.seen[sid] = Date.now() / 1000;
        db.save('titles', 'folders', 'projects', 'seen');
      }
      this.sid = sid;
      this.page.startNew(sid);
      history.pushState(null, '', '#/c/' + sid); this.depth++;
      this.show('page');
      c.setPlace('thread', { sid });
      this.sessions.unshift({ id: sid, task: text, final: '', files: [], fresh: true });
      this.paintSide();
    }
    const turn = this.page.addUserTurn(text, atts);
    this.onBusy(sid, true);
    api.startRun(body, { onRunError: (m) => this.page.sid === sid && this.page.failTurn(turn, 'The run stopped because of an error: ' + m) }).catch((e) => {
      if (this.page.sid !== sid) return;
      this.page.refuse(turn, e.type === 'screen_unavailable' ? 'This message was not sent: the safety check is not running, and Arcnave does not answer without it.'
        : e.type === 'bad_folder' ? 'Arcnave cannot work in that folder on this computer: ' + e.message : (e.message || 'Arcnave could not take this message.'));
    });
    return true;
  },

  onBusy(sid, busy) {
    if (busy) this.busySet.add(sid); else { this.busySet.delete(sid); this.waiting.delete(sid); }
    if (this.sid === sid) this.composer.setBusy(busy);
    if (!busy) {
      this.loadSessions();
      if (document.hidden || this.sid !== sid) {
        if (this.sid !== sid) { db.unread[sid] = 1; db.save('unread'); }
        if (db.prefs.notify && 'Notification' in window && Notification.permission === 'granted') { try { new Notification('Arcnave finished', { body: this.titleOf(sid) }); } catch (e) { /* not allowed here */ } }
      }
    }
    this.paintSide();
  },

  onWaiting(sid, on) {
    if (on) this.waiting.add(sid); else this.waiting.delete(sid);
    this.paintSide();
    if (on && (document.hidden || this.sid !== sid)) toast(this.titleOf(sid) + ' — needs your answer');
  },

  // ------------------------------------------------------------ chats
  titleOf(sid) {
    if (db.titles[sid]) return db.titles[sid];
    const s = this.sessions.find((x) => x.id === sid);
    if (!s) return 'New thread';
    const c = cleanTask(stripNote(s.task));
    return stripNote(c.text).split('\n')[0].slice(0, 90) || (c.atts[0] ? 'About ' + c.atts[0] : 'New thread');
  },

  async loadSessions() {
    try {
      const list = ((await api.get('/sessions')).sessions || []).filter(isChat);
      const known = new Set(list.map((s) => s.id));
      this.sessions = [...this.sessions.filter((s) => s.fresh && !known.has(s.id)), ...list];
    } catch (e) { return; }
    this.paintSide();
    if (this.view !== 'home' && this.view !== 'page') this.views.refresh();
    if (this.view === 'page') { document.title = this.titleOf(this.sid) + ' · Arcnave'; }
  },

  chats() { return this.sessions.filter((s) => !db.archived[s.id]); },

  /** The menu rows every chat has (side bar, thread, sessions page). */
  chatItems(sid) {
    const pinned = !!db.pins[sid], proj = db.projectOf(sid);
    return [
      { icon: 'pin', label: pinned ? 'Unpin' : 'Pin', onclick: () => { if (pinned) delete db.pins[sid]; else db.pins[sid] = Date.now(); db.save('pins'); this.paintSide(); this.views.refresh(); } },
      { icon: 'plus', label: proj ? 'Move to project' : 'Add to project', submenu: () => [
        ...db.projects.map((p) => ({ icon: 'folder', label: p.name, checked: proj === p, onclick: () => this.setProject(sid, proj === p ? null : p.id) })),
        db.projects.length ? { sep: true } : null,
        { icon: 'folderPlus', label: 'New project', onclick: async () => { const p = await this.newProject(); if (p) this.setProject(sid, p.id); } }] },
      { icon: 'mail', label: db.unread[sid] ? 'Mark as read' : 'Mark as unread', onclick: () => { if (db.unread[sid]) delete db.unread[sid]; else db.unread[sid] = 1; db.save('unread'); this.paintSide(); this.views.refresh(); } },
      { icon: 'pen', label: 'Rename', onclick: async () => { const v = await promptText({ title: 'Rename', value: this.titleOf(sid), ok: 'Rename' }); if (v) { db.titles[sid] = v; db.save('titles'); this.paintSide(); this.views.refresh(); if (this.sid === sid) this.page.paintHeadBar(); } } },
      { icon: 'archive', label: db.archived[sid] ? 'Unarchive' : 'Archive', onclick: () => { if (db.archived[sid]) delete db.archived[sid]; else db.archived[sid] = 1; db.save('archived'); this.paintSide(); this.views.refresh(); } },
    ];
  },

  setProject(sid, pid) {
    for (const p of db.projects) p.chats = p.chats.filter((c) => c !== sid);
    const p = db.projects.find((x) => x.id === pid);
    if (p) { p.chats.unshift(sid); toast('Added to ' + p.name); }
    db.save('projects'); this.paintSide(); this.views.refresh();
  },

  async deleteChat(sid, quiet) {
    if (!quiet && !(await confirmBox({ title: 'Delete this thread?', text: '“' + this.titleOf(sid) + '” will be removed. Files it made stay on this computer.' }))) return false;
    try { await api.send('DELETE', '/sessions/' + encodeURIComponent(sid)); }
    catch (e) { if (e.status !== 404) { toast(e.status === 409 ? 'This chat is still answering. Stop it first.' : 'Could not delete it: ' + e.message); return false; } }
    db.forget(sid);
    this.sessions = this.sessions.filter((s) => s.id !== sid);
    this.paintSide(); this.views.refresh();
    if (this.sid === sid) this.go('#/');
    if (!quiet) toast('Deleted.');
    return true;
  },

  // ------------------------------------------------------------ projects
  newProject(existing) {
    return new Promise((res) => {
      let done = false;
      const name = h('input', { class: 'field', type: 'text', placeholder: 'Name this project', maxlength: '80', value: existing ? existing.name : '' });
      const desc = h('textarea', { class: 'field', placeholder: 'Describe what this project is for', maxlength: '1000' }); desc.value = existing ? existing.desc || '' : '';
      const count = h('small', { style: 'display:block;text-align:right;color:var(--ink2);margin-top:4px', text: desc.value.length + ' / 1000' });
      desc.addEventListener('input', () => { count.textContent = desc.value.length + ' / 1000'; });
      const ok = h('button', { class: 'btn dark', type: 'button', disabled: !name.value.trim() }, existing ? 'Save' : 'Create');
      name.addEventListener('input', () => { ok.disabled = !name.value.trim(); });
      const finish = (v) => { if (done) return; done = true; d.close(); res(v); };
      const save = () => {
        if (!name.value.trim()) return;
        const p = existing || { id: newId('p'), chats: [], t: Date.now() };
        p.name = name.value.trim(); p.desc = desc.value.trim();
        if (!existing) db.projects.unshift(p);
        db.save('projects'); this.paintSide(); this.views.refresh(); finish(p);
      };
      ok.addEventListener('click', save);
      name.addEventListener('keydown', (e) => { if (e.key === 'Enter') save(); });
      const d = dialog({ title: existing ? 'Edit project' : 'Create a new project', onClose: () => { if (!done) { done = true; res(null); } },
        body: [h('p', { class: 'dlg-text', text: 'Projects keep related sessions and instructions together: the description is given to Arcnave at the start of every chat in the project.' }),
          h('label', { class: 'field-label', text: 'Title' }), name, h('label', { class: 'field-label' }, 'Description ', h('small', { text: '(optional)' })), desc, count],
        foot: [h('button', { class: 'btn ghost', type: 'button', onclick: () => finish(null) }, 'Cancel'), ok] });
    });
  },

  async deleteProject(p) {
    if (!(await confirmBox({ title: 'Delete this project?', text: '“' + p.name + '” will be removed. Its threads are kept in History.' }))) return;
    db.projects = db.projects.filter((x) => x !== p); db.save('projects'); this.paintSide();
    if (location.hash === '#/p/' + p.id) this.go('#/'); else this.views.refresh();
  },

  // ------------------------------------------------------------ the side bar's lists
  section(key, label, { add, addTip, filter, rows, empty }) {
    const closed = !!db.closed[key];
    const sec = h('section', { class: 'sec' + (closed ? ' closed' : '') });
    const fb = filter ? h('button', { class: 'ib', type: 'button', 'aria-label': label + ' options', 'data-tip': 'Options' }, icon('filter', 17)) : null;
    if (fb) fb.addEventListener('click', () => menu(fb, filter()));
    sec.append(h('div', { class: 'sec-head' },
      h('button', { class: 'sec-toggle', type: 'button', 'aria-expanded': String(!closed), onclick: () => { db.closed[key] = !db.closed[key]; db.save('closed'); this.paintSide(); } }, label, icon('chev', 15)),
      h('span', { class: 'grow' }),
      add ? h('button', { class: 'ib', type: 'button', 'aria-label': addTip, 'data-tip': addTip, onclick: add }, icon('plus', 17)) : null, fb),
      h('div', { class: 'sec-body' }, rows.length ? rows : h('p', { class: 'sec-empty', text: empty })));
    return sec;
  },

  item({ on, lead, title, sub, end, open, items, peek }) {
    const el = h('div', { class: 'item' + (on ? ' on' : '') });
    const more = h('button', { class: 'ib sm more', type: 'button', 'aria-label': 'More for ' + title }, icon('dots', 17));
    more.addEventListener('click', (e) => { e.stopPropagation(); this.hidePeek(); el.classList.add('menu-open'); menu(more, items(), { onClose: () => el.classList.remove('menu-open') }); });
    el.append(h('button', { class: 'item-open', type: 'button', onclick: open }, lead || null,
      h('span', { class: 'item-text' }, h('span', { class: 'item-title', text: title }), sub ? h('span', { class: 'item-sub', text: sub }) : null)),
      end ? h('span', { class: 'item-end' }, end) : null, more);
    if (peek) { el.addEventListener('pointerenter', () => this.showPeek(el, peek)); el.addEventListener('pointerleave', () => this.hidePeek()); }
    return el;
  },

  showPeek(el, data) {
    clearTimeout(this.peekTimer);
    this.peekTimer = setTimeout(() => {
      this.hidePeek();
      if (!el.isConnected || el.classList.contains('menu-open')) return;
      const r = el.getBoundingClientRect(), d = data();
      this.peekEl = h('div', { class: 'peek' }, h('div', { class: 'peek-top' }, icon(d.icon, 14), h('span', { text: d.kind }), d.when ? ago(d.when).replace(' ago', '') : ''), h('b', { text: d.title }), d.text ? h('p', { text: d.text }) : null);
      document.body.append(this.peekEl);
      this.peekEl.style.left = Math.min(r.right + 2, innerWidth - 372) + 'px';
      this.peekEl.style.top = Math.max(8, Math.min(r.top - 8, innerHeight - this.peekEl.offsetHeight - 8)) + 'px';
    }, 450);
  },
  hidePeek() { clearTimeout(this.peekTimer); if (this.peekEl) { this.peekEl.remove(); this.peekEl = null; } },

  chatRow(s) {
    const sid = s.id, busy = this.busySet.has(sid), wait = this.waiting.has(sid);
    return this.item({
      on: sid === this.sid, title: this.titleOf(sid), sub: wait ? 'Waiting for your response' : busy ? 'Active' : '',
      lead: db.pins[sid] ? icon('pin', 14) : null,
      end: wait ? icon('chat', 16) : busy ? spinner(15) : db.unread[sid] ? h('span', { class: 'dot' }) : null,
      open: () => this.go('#/c/' + sid),
      items: () => [...this.chatItems(sid), { sep: true }, { icon: 'trash', label: 'Delete', danger: true, onclick: () => this.deleteChat(sid) }],
      peek: () => ({ icon: 'chat', kind: 'Chat', when: startedAt(sid), title: this.titleOf(sid), text: String(s.final || '').replace(/[#*_`>|]/g, '').replace(/\s+/g, ' ').slice(0, 220) }),
    });
  },

  paintSide() {
    if (!this.sideScroll) return;
    const top = this.sideScroll.scrollTop;
    const projs = db.projects.filter((p) => !db.prefs.projPinnedOnly || p.pinned);
    const projRows = projs.map((p) => this.item({
      on: location.hash === '#/p/' + p.id, title: p.name, lead: icon(p.pinned ? 'pin' : 'project', 17), end: p.chats.length ? h('small', { style: 'font-size:12px', text: String(p.chats.length) }) : null,
      open: () => this.go('#/p/' + p.id),
      items: () => [
        { icon: 'pin', label: p.pinned ? 'Unpin' : 'Pin', onclick: () => { p.pinned = !p.pinned; db.save('projects'); this.paintSide(); } },
        { icon: 'pen', label: 'Edit', onclick: () => this.newProject(p) },
        { sep: true }, { icon: 'trash', label: 'Delete', danger: true, onclick: () => this.deleteProject(p) }],
    }));
    const chats = this.chats();
    const pinned = chats.filter((s) => db.pins[s.id]).sort((a, b) => db.pins[b.id] - db.pins[a.id]);
    const rest = chats.filter((s) => !db.pins[s.id]);
    const live = (s) => (this.waiting.has(s.id) ? 2 : this.busySet.has(s.id) ? 1 : 0);
    rest.sort((a, b) => live(b) - live(a));
    this.sideScroll.replaceChildren(
      this.section('projects', 'Projects', { add: () => this.newProject().then((p) => p && this.go('#/p/' + p.id)), addTip: 'New project', rows: projRows, empty: 'No projects',
        filter: () => [{ label: 'Show pinned projects only', checked: !!db.prefs.projPinnedOnly, onclick: () => { db.pref('projPinnedOnly', true); this.paintSide(); } }, { label: 'Show all projects', checked: !db.prefs.projPinnedOnly, onclick: () => { db.pref('projPinnedOnly', false); this.paintSide(); } }] }),
      this.section('history', 'Chats', { rows: [...pinned, ...rest].slice(0, 60).map((s) => this.chatRow(s)), empty: 'No chats yet' }));
    this.sideScroll.scrollTop = top;
  },

  // ------------------------------------------------------------ menus: the main one, the account
  mainMenu(anchor) {
    const th = db.prefs.theme;
    menu(anchor, [
      { icon: 'help', label: 'About Arcnave', onclick: () => this.openSettings('about') },
      { icon: 'keyboard', label: 'Keyboard shortcuts', onclick: () => this.openSettings('keys') },
      { icon: 'gear', label: 'Settings', kbd: 'Ctrl + ,', onclick: () => this.openSettings() },
      { sep: true },
      { icon: 'brain', label: 'Memory', onclick: () => this.openSettings('memory') },
      { icon: 'books', label: 'Library', onclick: () => this.openSettings('library') },
      { sep: true },
      { icon: th === 'dark' ? 'moon' : th === 'light' ? 'sun' : 'screen', label: 'Appearance', sub: th === 'dark' ? 'Dark' : th === 'light' ? 'Light' : 'System', subWidth: 250, submenu: [
        { icon: 'sun', label: 'Light', checked: th === 'light', onclick: () => this.setTheme('light') },
        { icon: 'moon', label: 'Dark', checked: th === 'dark', onclick: () => this.setTheme('dark') },
        { icon: 'screen', label: 'System', checked: th === 'system', onclick: () => this.setTheme('system') }] },
    ], { width: 270 });
  },

  acctMenu() {
    const hl = this.health;
    menu(this.acct, [
      { icon: 'user', label: 'This computer', sub: 'Everything stays on this device', checked: true },
      { sep: true },
      { icon: 'spark', label: MODEL_NAME, sub: hl ? (hl.ok ? 'Ready' : 'Not answering') : 'The harness is not answering', onclick: () => this.openSettings('model') },
      { icon: 'brain', label: 'Memory', onclick: () => this.openSettings('memory') },
      { icon: 'gear', label: 'Settings', onclick: () => this.openSettings() },
    ], { side: 'above', width: 262 });
  },

  openSettings(tab) { openSettings(this, tab); },

  async checkHealth() {
    try {
      const d = await api.get('/health');
      this.health = d;
      this.acct.dataset.state = d.ok ? 'ok' : 'down';
      this.acctSub.textContent = d.ok ? MODEL_NAME + ' is ready' : MODEL_NAME + ' is not answering';
    } catch (e) { this.health = null; this.acct.dataset.state = 'down'; this.acctSub.textContent = 'Harness is not answering'; }
    this.composer.paint();
    if (!this.healthChecked) { this.healthChecked = true; if (this.view !== 'home' && this.view !== 'page') this.views.refresh(); }
  },

  // ------------------------------------------------------------ search palette (Ctrl+E)
  palette() {
    if (this.palEl) return;
    const input = h('input', { type: 'text', placeholder: 'Search chats or type a command', 'aria-label': 'Search chats' });
    const list = h('div', { class: 'pal-list' });
    let rows = [], sel = 0;
    const close = () => { this.palEl.remove(); this.palEl = null; };
    const mark = (text, q) => { if (!q) return [text]; const i = text.toLowerCase().indexOf(q); return i < 0 ? [text] : [text.slice(0, i), h('mark', { text: text.slice(i, i + q.length) }), text.slice(i + q.length)]; };
    const draw = () => {
      const q = input.value.trim().toLowerCase();
      const cmds = [
        { icon: 'newChat', label: 'New chat', run: () => { this.go('#/'); if (q) this.composer.setText(input.value.trim()); } },
        { icon: 'project', label: 'Create a new project', run: () => this.newProject().then((p) => p && this.go('#/p/' + p.id)) },
        { icon: 'gear', label: 'Open settings', run: () => this.openSettings() },
      ].filter((c) => !q || c.label.toLowerCase().includes(q));
      const res = this.sessions.filter((s) => !q || (this.titleOf(s.id) + ' ' + (s.final || '')).toLowerCase().includes(q)).slice(0, 30).map((s) => {
        const fin = String(s.final || '').replace(/\s+/g, ' '); const i = q ? fin.toLowerCase().indexOf(q) : -1;
        return { title: this.titleOf(s.id), snip: i >= 0 ? '… ' + fin.slice(Math.max(0, i - 40), i + 90) : '', when: startedAt(s.id), run: () => this.go('#/c/' + s.id) };
      });
      rows = [...(q ? [] : cmds), ...res, ...(q ? cmds : [])];
      if (sel >= rows.length) sel = 0;
      const out = [];
      const add = (r, i) => { const b = h('button', { class: 'pal-item' + (i === sel ? ' on' : ''), type: 'button', onclick: () => { close(); r.run(); } },
        r.icon ? icon(r.icon, 17) : null, h('div', {}, h('b', {}, ...mark(r.label || r.title, r.label ? '' : q)), r.snip ? h('small', {}, ...mark(r.snip, q)) : null),
        r.when ? h('small', { class: 'kind', text: ago(r.when) }) : null, r.kind ? h('span', { class: 'kind', text: r.kind }) : null);
        b.addEventListener('pointermove', () => { if (sel !== i) { sel = i; draw(); } }); out.push(b); };
      if (!q && cmds.length) { out.push(h('div', { class: 'pal-head', text: 'Commands' })); cmds.forEach((r) => add(r, rows.indexOf(r))); }
      if (res.length) { out.push(h('div', { class: 'pal-head', text: 'Results' })); res.forEach((r) => add(r, rows.indexOf(r))); }
      if (q && cmds.length) { out.push(h('div', { class: 'pal-head', text: 'Commands' })); cmds.forEach((r) => add(r, rows.indexOf(r))); }
      if (!rows.length) out.push(h('div', { class: 'pal-head', text: 'Nothing matches.' }));
      list.replaceChildren(...out);
      list.querySelector('.on')?.scrollIntoView({ block: 'nearest' });
    };
    input.addEventListener('input', () => { sel = 0; draw(); });
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); close(); }
      else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); sel = (sel + (e.key === 'ArrowDown' ? 1 : rows.length - 1)) % Math.max(1, rows.length); draw(); }
      else if (e.key === 'Enter') { e.preventDefault(); const r = rows[sel]; if (r) { close(); r.run(); } }
    });
    this.palEl = h('div', { class: 'pal', onpointerdown: (e) => { if (e.target === this.palEl) close(); } }, h('div', { class: 'pal-card' }, h('div', { class: 'pal-in' }, icon('search', 18), input), list));
    document.body.append(this.palEl);
    draw(); input.focus();
  },

  // ------------------------------------------------------------ pictures large; a node in a dialog
  lightbox(list, i = 0) {
    let zoom = 1;
    const img = h('img', { alt: '' });
    const name = h('span', { class: 'btn sm', style: 'pointer-events:none' });
    const zb = h('button', { class: 'btn sm', type: 'button' });
    zb.addEventListener('click', () => menu(zb, [50, 100, 150, 200].map((z) => ({ label: z + '%', checked: zoom === z / 100, onclick: () => { zoom = z / 100; set(); } })), { align: 'end' }));
    const dl = h('a', { class: 'ib round', 'aria-label': 'Download', 'data-tip': 'Download' }, icon('down', 16));
    const strip = h('div', { class: 'light-strip' });
    const close = () => { box.remove(); document.removeEventListener('keydown', onKey, true); };
    const set = () => {
      const it = list[i]; img.src = it.src; img.style.transform = `scale(${zoom})`; name.textContent = it.name; zb.replaceChildren(Math.round(zoom * 100) + '%', icon('chev', 13));
      dl.href = it.dl || it.src; dl.download = it.name;
      strip.replaceChildren(...(list.length > 1 ? list.map((x, j) => h('button', { type: 'button', class: j === i ? 'on' : '', 'aria-label': x.name, onclick: () => { i = j; set(); } }, h('img', { src: x.src, alt: '' }))) : []));
    };
    const step = (d) => { i = (i + d + list.length) % list.length; set(); };
    const onKey = (e) => { if (e.key === 'Escape') { e.stopPropagation(); close(); } else if (e.key === 'ArrowRight') step(1); else if (e.key === 'ArrowLeft') step(-1); };
    const box = h('div', { class: 'light', role: 'dialog', 'aria-label': 'Image', onpointerdown: (e) => { if (e.target === box || e.target.classList.contains('light-stage')) close(); } },
      h('div', { class: 'light-top' }, zb, dl, h('button', { class: 'ib round', type: 'button', 'aria-label': 'Close', onclick: close }, icon('x', 16))),
      h('div', { class: 'light-stage' },
        list.length > 1 ? h('button', { class: 'ib round', type: 'button', 'aria-label': 'Previous', onclick: () => step(-1) }, icon('chevL', 16)) : null, img,
        list.length > 1 ? h('button', { class: 'ib round', type: 'button', 'aria-label': 'Next', onclick: () => step(1) }, icon('chevR', 16)) : null),
      h('div', { style: 'margin-top:10px' }, name), strip);
    document.addEventListener('keydown', onKey, true);
    document.body.append(box); set();
  },

  showNode(title, node) { dialog({ title, body: node, cls: 'settings' }); },

  // ------------------------------------------------------------ tooltips: data-tip="Label|second line"
  tips() {
    let tip = null, timer = 0, cur = null;
    const hide = () => { clearTimeout(timer); if (tip) { tip.remove(); tip = null; } cur = null; };
    document.addEventListener('pointerover', (e) => {
      const el = e.target.closest?.('[data-tip]');
      if (el === cur) return;
      hide(); if (!el || e.pointerType === 'touch') return;
      cur = el;
      timer = setTimeout(() => {
        if (!el.isConnected) return;
        const [a, b] = el.dataset.tip.split('|');
        tip = h('div', { class: 'tip', role: 'tooltip' }, a, b ? h('small', { text: b }) : null);
        document.body.append(tip);
        const r = el.getBoundingClientRect();
        let y = r.bottom + 8; if (y + tip.offsetHeight > innerHeight - 6) y = r.top - tip.offsetHeight - 8;
        tip.style.left = Math.max(6, Math.min(r.left + r.width / 2 - tip.offsetWidth / 2, innerWidth - tip.offsetWidth - 6)) + 'px';
        tip.style.top = y + 'px';
      }, 500);
    });
    document.addEventListener('pointerdown', hide, true);
    document.addEventListener('click', hide, true);
    document.addEventListener('keydown', hide, true);
    document.addEventListener('pointermove', (e) => { if (cur && (!cur.isConnected || !cur.contains(e.target))) hide(); }, true);
    document.addEventListener('pointerleave', hide);
    addEventListener('scroll', hide, true);
    addEventListener('blur', hide);
  },

  // ------------------------------------------------------------ theme, keys
  setTheme(t) { db.pref('theme', t); this.applyTheme(); },
  applyTheme() {
    const pref = db.prefs.theme;
    const dark = pref === 'dark' || (pref === 'system' && matchMedia('(prefers-color-scheme: dark)').matches);
    document.documentElement.dataset.theme = dark ? 'dark' : 'light';
    if (window.arcnaveDesktop) { try { window.arcnaveDesktop.setTheme(dark ? 'pond-dark' : 'pond-light'); } catch (e) { /* older shell */ } }
  },

  stepSession(d) {
    const list = this.chats(); if (!list.length) return;
    const i = list.findIndex((s) => s.id === this.sid);
    const next = list[Math.max(0, Math.min(list.length - 1, i < 0 ? 0 : i + d))];
    if (next) this.go('#/c/' + next.id);
  },

  keys(e) {
    if (e.isComposing) return;
    const mod = e.ctrlKey || e.metaKey, k = e.key.toLowerCase();
    if (document.querySelector('.dlg, .light') || this.palEl) return;
    if (!mod) { if (e.key === '/' && !/^(INPUT|TEXTAREA)$/.test(document.activeElement?.tagName || '') && (this.view === 'home' || this.view === 'page')) { e.preventDefault(); this.composer.focus(); } return; }
    const hit = (fn) => { e.preventDefault(); fn(); };
    if (e.shiftKey) return;
    if (k === 'n') hit(() => this.go('#/'));
    else if (k === 'k') hit(() => { if (this.view !== 'home' && this.view !== 'page') this.go('#/'); setTimeout(() => this.composer.focus(), 40); });
    else if (k === ';') hit(() => this.setIncognito(!this.incognito));
    else if (k === ',') hit(() => this.openSettings());
    else if (k === 'e') hit(() => this.palette());
    else if (k === '.') hit(() => this.toggleSide());
    else if (k === '[') hit(() => this.back());
    else if (k === ']') hit(() => history.forward());
    else if (e.key === 'ArrowUp') hit(() => this.stepSession(-1));
    else if (e.key === 'ArrowDown') hit(() => this.stepSession(1));
  },
};

addEventListener('popstate', () => { app.poppedBack = true; setTimeout(() => { app.poppedBack = false; }, 0); });
app.start();
if (new URLSearchParams(location.search).has('debug')) window.arcnaveApp = app;   // /?debug : the app object, for testing from the console
void copyText;
