// Left sidebar, laid out like Claude's app (seen live 2026-11-16): the name on top, nav rows with icons (New, Search,
// Projects, Artifacts, Customize), a collapsible Pinned list (projects and pinned chats) and Recents, the account at
// the bottom. Projects, Artifacts and Customize open as full pages (js/pages.js); Search opens the palette.
import { el, iconBtn, menu, store } from './util.js';
import { icon, logo } from './icons.js';
import { folderName } from './desktop.js';

/** "2m", "3h", "5d" for the hover preview */
function ago(ts) {
  const s = Math.max(0, Date.now() / 1000 - ts);
  return s < 3600 ? Math.max(1, Math.round(s / 60)) + 'm' : s < 86400 ? Math.round(s / 3600) + 'h' : Math.round(s / 86400) + 'd';
}

const RECENTS_PEEK = 30;               // chats listed in the sidebar before "All chats" (the Recents page has them all)

export class Sidebar {
  constructor(h) {
    this.h = h;                      // { onNew, onFolder, onOpenFolder, onRevealFolder, onForgetFolder, onRename, onPin, onDelete,
                                     //   search(q), onMemory, onSettings, onSignOut, onShortcuts, onCollapse, user }
    this.threads = [];
    this.active = null;
    this.activeFolder = null;
    this.sections = store.get('sbSections', { pinned: true, history: true });

    this.el = el('aside', 'sidebar');
    this.el.id = 'sidebar';
    this.el.setAttribute('aria-label', 'Chats');

    // top row, as in Claude's app (seen live 2026-11-16): the sidebar toggle and the name on the left; Back / Forward
    // on the right (the desktop window has no browser bar)
    const top = el('div', 'sb-top');
    // the toggle: the panel icon while open; on the collapsed icon rail it shows the logo and turns into the panel icon
    // on hover (Perplexity in Comet, seen 2026-11-18)
    const collapse = el('button', 'ib sb-toggle'); collapse.type = 'button';
    collapse.setAttribute('aria-label', 'Close sidebar');
    const mark = el('span', 'sb-toggle-logo'); mark.appendChild(logo(22, 'rich'));
    const pic = el('span', 'sb-toggle-icon'); pic.appendChild(icon('panelLeft', { size: 18 }));
    collapse.append(mark, pic);
    collapse.addEventListener('click', () => (this.rail ? h.onExpand() : h.onCollapse()));
    this.toggle = collapse;
    const word = el('a', 'sb-word', 'Arcnave'); word.href = '#/';
    word.addEventListener('click', (e) => { e.preventDefault(); h.onNew(); });
    const sp = el('span', 'sb-top-space');
    const back = iconBtn('arrowLeft', 'Back', { size: 17 });
    back.addEventListener('click', () => history.back());
    const fwd = iconBtn('arrowLeft', 'Forward', { size: 17, cls: 'ib sb-fwd' });
    fwd.addEventListener('click', () => history.forward());
    top.append(collapse, word, sp, back, fwd);

    // nav rows (Claude: New, Search, Projects, Artifacts, Scheduled, Customize; Scheduled since the 2026-11-28 parity pass)
    const nav = el('nav', 'sb-nav');
    const nw = el('button', 'sb-navbtn sb-new'); nw.type = 'button';
    nw.append(icon('plus', { size: 17 }), el('span', '', 'New'), kbd('Ctrl', 'Shift', 'O'));
    nw.addEventListener('click', () => h.onNew());
    nw.dataset.nav = 'new';
    const find = navBtn('search', 'Search');
    find.appendChild(kbd('Ctrl', 'K'));
    find.addEventListener('click', () => h.onSearch());
    this.navBtns = { new: nw };
    nav.append(nw, find);
    // Recents is a page too; on the open sidebar the list below stands for it, so its row shows only on the icon rail
    for (const [key, ic, label] of [['recents', 'clock', 'Recents'], ['projects', 'briefcase', 'Projects'], ['artifacts', 'dashboard', 'Artifacts'], ['scheduled', 'calendarClock', 'Scheduled'], ['customize', 'wrench', 'Customize']]) {
      const b = navBtn(ic, label);
      b.dataset.nav = key;
      if (key === 'recents') b.classList.add('sb-rail-only');
      b.addEventListener('click', () => h.onNav(key));
      this.navBtns[key] = b;
      nav.appendChild(b);
    }
    this.labels = new Map([[nw, 'New chat'], [find, 'Search'], ...Object.entries(this.navBtns).filter(([k]) => k !== 'new').map(([, b]) => [b, b.textContent])]);

    this.list = el('div', 'sb-list');
    this.list.setAttribute('role', 'navigation');
    this.list.addEventListener('keydown', (e) => {
      const rows = [...this.list.querySelectorAll('.sb-row, .sb-folder-row')];
      const i = rows.indexOf(document.activeElement);
      if (i < 0) return;
      if (e.key === 'ArrowDown') { e.preventDefault(); rows[Math.min(i + 1, rows.length - 1)].focus(); }
      if (e.key === 'ArrowUp') { e.preventDefault(); if (i > 0) rows[i - 1].focus(); }
    });

    const foot = el('div', 'sb-foot');
    this.userBtn = el('button', 'sb-user'); this.userBtn.type = 'button';
    this.userBtn.setAttribute('aria-haspopup', 'menu');
    this.userBtn.addEventListener('click', () => this.accountMenu());
    foot.appendChild(this.userBtn);

    this.el.append(top, nav, this.list, foot);
    this.setUser(h.user);
  }

  setUser(u) {
    this.user = u;
    this.userBtn.textContent = '';
    const av = el('span', 'sb-avatar');
    av.appendChild(icon('user', { size: 16 }));
    const who = el('span', 'sb-who');
    who.append(el('span', 'sb-name', u ? u.name : ''), el('span', 'sb-role', u ? (u.role === 'admin' ? 'Admin · all features' : u.role) : ''));
    this.userBtn.append(av, who);
    this.userBtn.setAttribute('aria-label', `Account: ${u ? u.name : ''}`);
  }

  /** Account menu (Perplexity: the signed-in account with a check; Claude desktop: Settings from the account row), then
   *  Sign out. */
  accountMenu() {
    const u = this.user || {};
    menu(this.userBtn, [
      { label: u.name || 'Account', hint: u.role === 'admin' ? 'Admin · all features' : (u.role || ''), icon: 'user', radio: true, checked: true, onClick: () => {} },   // the signed-in account: menuitemradio (APG Menu, audit U7)
      '-',
      { label: 'Settings', icon: 'settings', kbd: 'Ctrl+,', onClick: () => this.h.onSettings() },
      { label: 'Keyboard shortcuts', icon: 'keyboard', onClick: () => this.h.onShortcuts() },
      '-',
      { label: 'Sign out', icon: 'logOut', onClick: () => this.h.onSignOut() },
    ]);
  }

  focusSearch() { this.h.onSearch(); }

  /** The collapsed icon rail (wide windows) or the full sidebar. On the rail each icon names itself in a tooltip to
   *  its right, the way Perplexity's rail does. */
  setRail(on) {
    this.rail = on;
    this.el.classList.toggle('is-rail', on);
    this.el.toggleAttribute('data-tip-side', on);
    if (on) this.el.dataset.tipSide = 'right';
    this.toggle.setAttribute('aria-label', on ? 'Open sidebar' : 'Close sidebar');
    this.toggle.dataset.tip = on ? 'Open sidebar' : 'Close sidebar';
    for (const [b, label] of this.labels) { if (on) b.dataset.tip = label; else delete b.dataset.tip; }
    if (on) this.userBtn.dataset.tip = 'Account & settings'; else delete this.userBtn.dataset.tip;
    this.hidePreview();
  }

  /** Which nav row is the open page: 'new', 'projects', 'artifacts', 'customize', or null inside a chat. */
  setNav(name) {
    this.nav = name;
    for (const [k, b] of Object.entries(this.navBtns)) { b.classList.toggle('active', k === name); b.toggleAttribute('aria-current', k === name); }
  }

  setThreads(list) { this.threads = list; this.render(); }

  setFileCounts(n) { this.fileCounts = n || {}; this.render(); }

  setProjects(list) { this.projects = list || []; this.render(); }

  upsert(t) {
    const i = this.threads.findIndex((x) => x.id === t.id);
    if (i >= 0) this.threads[i] = { ...this.threads[i], ...t }; else this.threads.unshift(t);
    this.threads.sort((a, b) => b.updated_at - a.updated_at);
    this.render();
  }

  remove(id) { this.threads = this.threads.filter((t) => t.id !== id); this.render(); }

  setActive(id, folder = null) {
    this.active = id;
    this.activeFolder = id ? null : folder;
    this.list.querySelectorAll('.sb-item').forEach((n) => {
      const on = n.dataset.id === id;
      n.classList.toggle('active', on);
      n.querySelector('.sb-row')?.toggleAttribute('aria-current', on);
    });
    this.list.querySelectorAll('.sb-folder').forEach((n) => n.classList.toggle('active', !id && !!this.activeProject && n.dataset.path === 'p:' + this.activeProject));
  }

  render() {
    const focusId = document.activeElement && document.activeElement.closest('.sb-item')?.dataset.id;
    this.list.textContent = '';
    // Pinned (Claude: projects and pinned chats, each with its icon), then Recents (plain titles, newest first)
    // starred projects only, never archived ones (Claude: star a project to keep it in the sidebar, ha-9519177:38-47)
    const projects = (this.projects || []).filter((p) => !p.archived && p.starred !== false);
    const pinnedChats = this.threads.filter((t) => t.pinned);
    if (projects.length || pinnedChats.length) {
      const pin = this.section('pinned', 'Pinned');
      if (this.sections.pinned !== false) {
        const ul = el('ul', 'sb-ul');
        for (const pr of projects) ul.appendChild(this.projectRow(pr));
        for (const t of pinnedChats) ul.appendChild(this.row(t, 'messageSquare'));
        pin.appendChild(ul);
      }
      this.list.appendChild(pin);
    }
    const rest = this.threads.filter((t) => !t.pinned);
    const hist = this.section('history', 'Recents');
    if (this.sections.history !== false) {
      if (!rest.length) hist.appendChild(el('p', 'sb-empty', this.threads.length ? 'Every chat is pinned.' : 'No chats yet.'));
      hist.appendChild(this.ul(rest.slice(0, RECENTS_PEEK)));
      if (rest.length > RECENTS_PEEK) {
        const all = el('a', 'sb-showall sb-allchats', 'All chats'); all.href = '#/recents';
        hist.appendChild(all);
      }
    }
    this.list.appendChild(hist);
    this.setActive(this.active, this.activeFolder);
    if (focusId) this.list.querySelector(`.sb-item[data-id="${focusId}"] .sb-row`)?.focus({ preventScroll: true });
  }

  /** A project in the Pinned list: opens a new chat in it; its menu edits or deletes it. */
  projectRow(pr) {
    const li = el('li', 'sb-item sb-folder'); li.dataset.path = 'p:' + pr.id;
    const b = el('button', 'sb-row sb-project-row'); b.type = 'button';
    b.append(icon('briefcase', { size: 16 }), el('span', 'sb-title', pr.name));
    b.addEventListener('click', () => this.h.onProject(pr.id));
    const more = iconBtn('more', 'Project options', { size: 16, cls: 'ib sb-more' });
    more.setAttribute('aria-haspopup', 'menu');
    more.addEventListener('click', (e) => {
      e.stopPropagation();
      menu(more, [
        { label: 'New chat in project', icon: 'squarePen', onClick: () => this.h.onProject(pr.id) },
        { label: 'Edit project…', icon: 'pencil', onClick: () => this.h.onEditProject(pr.id) },
        '-',
        { label: 'Delete project…', icon: 'trash', danger: true, onClick: () => this.h.onDeleteProject(pr.id) },
      ], { align: 'start' });
    });
    li.append(b, more);
    return li;
  }

  /** A collapsible section: "Name ⌄" (click toggles) with optional buttons on the right. */
  section(key, name, buttons = []) {
    const sec = el('section', 'sb-group sb-' + key);
    const head = el('div', 'sb-section');
    const t = el('button', 'sb-section-title'); t.type = 'button';
    const open = this.sections[key] !== false;
    t.setAttribute('aria-expanded', String(open));
    t.append(el('span', '', name), icon(open ? 'chevronDown' : 'chevronRight', { size: 14 }));
    t.addEventListener('click', () => { this.sections[key] = !open; store.set('sbSections', this.sections); this.render(); });
    head.append(t, ...buttons);
    sec.appendChild(head);
    return sec;
  }

  ul(items) {
    const ul = el('ul', 'sb-ul');
    for (const t of items) ul.appendChild(this.row(t));
    return ul;
  }

  row(t, ic = null) {
    const li = el('li', 'sb-item'); li.dataset.id = t.id;
    const a = el('a', 'sb-row'); a.href = '#/c/' + t.id;
    if (ic) a.appendChild(icon(ic, { size: 16 }));
    a.appendChild(el('span', 'sb-title', t.title || 'New chat'));
    // Claude Code Projects: the Overview lists threads "Waiting on you" (need your reply or approval) apart from
    // "Working"; here the row says so instead of the plain answering dot (audit 2026-11-07 U04)
    // what is in the chat at a glance (Claude's sidebar marks chats with artifacts): the files it made, its project
    const nf = (this.fileCounts || {})[t.id];
    if (nf && !t.running && !t.needs_input) {
      const m = el('span', 'sb-files'); m.append(icon('file', { size: 14 }), el('span', '', String(nf)));
      m.setAttribute('aria-label', `${nf} file${nf > 1 ? 's' : ''}`); a.appendChild(m);
    }
    const pr = t.project && (this.projects || []).find((x) => x.id === t.project);
    if (pr && !t.running && !t.needs_input) a.appendChild(el('span', 'sb-proj-tag', pr.name));
    if (t.needs_input) a.appendChild(el('span', 'sb-needs', 'Needs your OK'));
    else if (t.running) { const s = el('span', 'sb-live'); s.setAttribute('aria-label', 'answering'); a.appendChild(s); }
    li.appendChild(a);
    // hover preview beside the sidebar (Perplexity: mode, age, the whole title)
    let tm = 0;
    a.addEventListener('mouseenter', () => { tm = setTimeout(() => this.preview(a, t), 450); });
    a.addEventListener('mouseleave', () => { clearTimeout(tm); this.hidePreview(); });
    a.addEventListener('click', () => { clearTimeout(tm); this.hidePreview(); });
    const more = iconBtn('more', 'Chat options', { size: 16, cls: 'ib sb-more' });
    more.setAttribute('aria-haspopup', 'menu');
    more.addEventListener('click', (e) => {
      e.preventDefault(); e.stopPropagation();
      menu(more, [
        { label: 'Rename', icon: 'pencil', onClick: () => this.rename(li, t) },
        { label: t.pinned ? 'Unpin' : 'Pin', icon: 'pin', onClick: () => this.h.onPin(t.id, !t.pinned) },
        // Claude: Add to project / Move to project from a chat's menu (ha-9519177:49)
        ...(this.h.projectMoveItems ? [{ label: t.project && t.project !== 'default' ? 'Move to project' : 'Add to project', icon: 'briefcase', sub: this.h.projectMoveItems(t.id, t.project) }] : []),
        ...(this.h.onShare ? [{ label: 'Share', icon: 'share', onClick: () => this.h.onShare(t.id) }] : []),
        '-',
        { label: 'Delete', icon: 'trash', danger: true, onClick: () => this.h.onDelete(t.id, t.title) },
      ], { align: 'start' });
    });
    li.appendChild(more);
    return li;
  }

  preview(anchor, t) {
    this.hidePreview();
    const c = el('div', 'sb-peek');
    c.setAttribute('role', 'tooltip');
    const head = el('div', 'sb-peek-head');
    head.append(icon(t.folder ? 'folder' : 'messageSquare', { size: 13 }), el('span', '', t.folder ? folderName(t.folder) : 'Chat'),
      el('span', 'sb-peek-age', t.running ? 'answering' : ago(t.updated_at)));
    c.append(head, el('div', 'sb-peek-title', t.title || 'New chat'));
    document.body.appendChild(c);
    const r = anchor.getBoundingClientRect(), sb = this.el.getBoundingClientRect();
    c.style.left = Math.round(sb.right - 8) + 'px';
    c.style.top = Math.round(Math.min(r.top - 6, innerHeight - c.offsetHeight - 8)) + 'px';
    this.peek = c;
  }

  hidePreview() { if (this.peek) { this.peek.remove(); this.peek = null; } }

  rename(li, t) {
    const a = li.querySelector('.sb-row');
    const inp = el('input', 'sb-rename');
    inp.value = t.title; inp.setAttribute('aria-label', 'Chat name');
    a.replaceWith(inp);
    li.classList.add('renaming');
    inp.focus(); inp.select();
    let done = false;
    const finish = (save) => {
      if (done) return; done = true;
      const v = inp.value.trim();
      li.classList.remove('renaming');
      if (save && v && v !== t.title) this.h.onRename(t.id, v); else this.render();
    };
    inp.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); finish(true); } if (e.key === 'Escape') finish(false); });
    inp.addEventListener('blur', () => finish(true));
  }
}

function navBtn(ic, label) {
  const b = el('button', 'sb-navbtn'); b.type = 'button';
  b.append(icon(ic, { size: 17 }), el('span', '', label));
  return b;
}

export function kbd(...keys) {
  const k = el('span', 'kbd');
  const mac = /Mac|iPhone|iPad/.test(navigator.platform);
  k.textContent = keys.map((x) => (mac ? ({ Ctrl: '⌘', Shift: '⇧', Alt: '⌥' })[x] || x : x)).join(mac ? '' : '+');
  k.setAttribute('aria-hidden', 'true');
  return k;
}
