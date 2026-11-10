// Left sidebar, laid out like the Perplexity desktop app: a top icon row (collapse, search, back, forward), a "New" row,
// nav (Memory), Folders (local folders the agent works in; chats nest under each, as Claude's desktop app groups
// sessions by folder) and History (the other chats, newest first), each section collapsible; the account at the bottom.
import { el, iconBtn, debounce, menu, store } from './util.js';
import { icon } from './icons.js';
import { desktop, folders, folderName } from './desktop.js';
import { setTheme, getTheme } from '../../brand/js/theme.js';

/** "2m", "3h", "5d" for the hover preview */
function ago(ts) {
  const s = Math.max(0, Date.now() / 1000 - ts);
  return s < 3600 ? Math.max(1, Math.round(s / 60)) + 'm' : s < 86400 ? Math.round(s / 3600) + 'h' : Math.round(s / 86400) + 'd';
}

const FOLDER_PEEK = 5;                 // chats shown under a folder before "Show all"

export class Sidebar {
  constructor(h) {
    this.h = h;                      // { onNew, onFolder, onOpenFolder, onRevealFolder, onForgetFolder, onRename, onPin, onDelete,
                                     //   search(q), onMemory, onSettings, onSignOut, onShortcuts, onCollapse, user }
    this.threads = [];
    this.active = null;
    this.activeFolder = null;
    this.query = '';
    this.results = null;
    this.openFolders = store.get('folderOpen', {});
    this.sections = store.get('sbSections', { folders: true, history: true });
    this.showAll = new Set();

    this.el = el('aside', 'sidebar');
    this.el.id = 'sidebar';
    this.el.setAttribute('aria-label', 'Chats');

    // top icon row
    const top = el('div', 'sb-top');
    const collapse = iconBtn('panelLeft', 'Close sidebar', { size: 18 });
    collapse.addEventListener('click', () => h.onCollapse());
    this.appBtn = iconBtn('menu', 'Menu', { size: 18 });
    this.appBtn.setAttribute('aria-haspopup', 'menu');
    this.appBtn.addEventListener('click', () => this.appMenu());
    const sp = el('span', 'sb-top-space');
    const find = iconBtn('search', 'Search chats (Ctrl+K)', { size: 18 });
    find.addEventListener('click', () => this.focusSearch());
    const back = iconBtn('arrowLeft', 'Back', { size: 18 });
    back.addEventListener('click', () => history.back());
    const fwd = iconBtn('arrowLeft', 'Forward', { size: 18, cls: 'ib sb-fwd' });
    fwd.addEventListener('click', () => history.forward());
    top.append(collapse, this.appBtn, sp, find, back, fwd);

    // search field: hidden until the search icon or Ctrl+K
    this.searchBox = el('label', 'sb-search');
    this.searchBox.hidden = true;
    this.searchBox.appendChild(icon('search', { size: 16 }));
    this.searchInput = el('input');
    this.searchInput.type = 'search'; this.searchInput.placeholder = 'Search chats';
    this.searchInput.setAttribute('aria-label', 'Search chats');
    this.searchBox.appendChild(this.searchInput);
    const run = debounce(async (q) => {
      if (!q) { this.results = null; this.render(); return; }
      try { this.results = await h.search(q); } catch (e) { this.results = []; }
      if (q === this.query) this.render();
    }, 180);
    this.searchInput.addEventListener('input', () => { this.query = this.searchInput.value.trim(); run(this.query); });
    this.searchInput.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') { this.closeSearch(); }
      if (e.key === 'ArrowDown') { e.preventDefault(); this.list.querySelector('.sb-row')?.focus(); }
    });
    this.searchInput.addEventListener('blur', () => { if (!this.searchInput.value) this.closeSearch(); });

    const nav = el('nav', 'sb-nav');
    const nw = el('button', 'sb-navbtn sb-new'); nw.type = 'button';
    nw.append(icon('plus', { size: 17 }), el('span', '', 'New'), kbd('Ctrl', 'Shift', 'O'));
    nw.addEventListener('click', () => h.onNew());
    // Claude's sidebar: New, then Projects, Artifacts and Recents (owner 2026-11-01: no Folders section; Memory stays in ≡)
    const arts = navBtn('dashboard', 'Artifacts');
    arts.addEventListener('click', () => h.onArtifacts());
    nav.append(nw, arts);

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

    this.el.append(top, this.searchBox, nav, this.list, foot);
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

  /** ≡ menu (Perplexity: Help, Feedback, Settings; Appearance and Language as sub-menus with the current value). */
  appMenu() {
    const pref = getTheme();
    const THEMES = [['system', 'System'], ['light', 'Light'], ['dark', 'Dark']];
    menu(this.appBtn, [
      { label: 'Settings', icon: 'settings', kbd: 'Ctrl+,', onClick: () => this.h.onSettings() },
      { label: 'Keyboard shortcuts', icon: 'keyboard', onClick: () => this.h.onShortcuts() },
      { label: 'Memory', icon: 'bookMarked', onClick: () => this.h.onMemory() },
      '-',
      { label: 'Appearance', hint: (THEMES.find(([k]) => k === pref) || THEMES[0])[1], icon: 'sun',
        sub: THEMES.map(([k, l]) => ({ label: l, checked: k === pref, onClick: () => setTheme(k) })) },
    ]);
  }

  /** Account menu (Perplexity: the signed-in account with a check; Claude desktop: Settings from the account row), then
   *  Sign out. */
  accountMenu() {
    const u = this.user || {};
    menu(this.userBtn, [
      { label: u.name || 'Account', hint: u.role === 'admin' ? 'Admin · all features' : (u.role || ''), icon: 'user', checked: true, onClick: () => {} },
      '-',
      { label: 'Settings', icon: 'settings', kbd: 'Ctrl+,', onClick: () => this.h.onSettings() },
      { label: 'Keyboard shortcuts', icon: 'keyboard', onClick: () => this.h.onShortcuts() },
      '-',
      { label: 'Sign out', icon: 'logOut', onClick: () => this.h.onSignOut() },
    ]);
  }

  focusSearch() { this.searchBox.hidden = false; this.searchInput.focus(); this.searchInput.select(); }

  closeSearch() {
    this.searchInput.value = ''; this.query = ''; this.results = null;
    this.searchBox.hidden = true; this.render();
  }

  setThreads(list) { this.threads = list; this.render(); }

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
    this.list.querySelectorAll('.sb-folder').forEach((n) => n.classList.toggle('active', n.dataset.path === this.activeFolder
      || (!id && this.activeProject && n.dataset.path === 'p:' + this.activeProject)));
  }

  render() {
    const focusId = document.activeElement && document.activeElement.closest('.sb-item')?.dataset.id;
    this.list.textContent = '';
    if (this.results) {
      const sec = el('section', 'sb-group');
      sec.appendChild(el('h2', 'sb-section-title sb-static', 'Results'));
      if (!this.results.length) sec.appendChild(el('p', 'sb-empty', `No chats match “${this.query}”`));
      else sec.appendChild(this.ul(this.results));
      this.list.appendChild(sec);
      this.setActive(this.active, this.activeFolder);
      return;
    }

    // Projects (Claude): their chats are listed under them, not under Folders or History
    const projects = this.projects || [];
    const byProject = new Map(projects.map((pr) => [pr.id, []]));
    this.list.appendChild(this.projectSection(projects, byProject));
    // Folders: the ones opened here plus any a chat came from (another device, or a cleared list)
    const byFolder = new Map(folders().map((f) => [f.path, []]));
    const loose = [];
    for (const t of this.threads) {
      if (t.project && byProject.has(t.project)) { byProject.get(t.project).push(t); continue; }
      loose.push(t);                                    // folder chats are in Recents too (the folder shows in the chat)
    }
    const hist = this.section('history', 'Recents');
    if (this.sections.history !== false) {
      if (!loose.length) hist.appendChild(el('p', 'sb-empty', this.threads.length ? 'Every chat is in a project.' : 'No chats yet.'));
      const pinned = loose.filter((t) => t.pinned);
      hist.appendChild(this.ul([...pinned, ...loose.filter((t) => !t.pinned)]));
    }
    this.list.appendChild(hist);
    this.setActive(this.active, this.activeFolder);
    if (focusId) this.list.querySelector(`.sb-item[data-id="${focusId}"] .sb-row`)?.focus({ preventScroll: true });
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

  projectSection(projects, byProject) {
    const add = iconBtn('plus', 'New project', { size: 16, cls: 'ib sb-section-btn' });
    add.addEventListener('click', () => this.h.onNewProject());
    const sec = this.section('projects', 'Projects', [add]);
    if (this.sections.projects === false) return sec;
    if (!projects.length) {
      const b = el('button', 'sb-folder-empty'); b.type = 'button';
      b.append(icon('briefcase', { size: 16 }), el('span', '', 'Create a project'));
      b.addEventListener('click', () => this.h.onNewProject());
      sec.appendChild(b);
      return sec;
    }
    for (const pr of projects) {
      const items = byProject.get(pr.id) || [];
      const key = 'p:' + pr.id;
      const open = this.openFolders[key] === true;
      const box = el('div', 'sb-folder sb-project' + (open ? ' open' : ''));
      box.dataset.path = key;
      const row = el('div', 'sb-folder-head');
      const tw = el('button', 'sb-twist'); tw.type = 'button';
      tw.setAttribute('aria-label', open ? 'Hide chats' : 'Show chats'); tw.setAttribute('aria-expanded', String(open));
      tw.append(el('span', 'sb-tile sb-tile-project', ''), icon(open ? 'chevronDown' : 'chevronRight', { size: 14 }));
      tw.firstChild.appendChild(icon('briefcase', { size: 13 }));
      tw.addEventListener('click', () => { this.openFolders[key] = !open; store.set('folderOpen', this.openFolders); this.render(); });
      const btn = el('button', 'sb-folder-row'); btn.type = 'button';
      btn.title = pr.instructions ? pr.instructions.slice(0, 200) : pr.name;
      btn.appendChild(el('span', 'sb-title', pr.name));
      btn.addEventListener('click', () => this.h.onProject(pr.id));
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
      row.append(tw, btn, more);
      box.appendChild(row);
      if (open) {
        if (!items.length) box.appendChild(el('p', 'sb-empty sb-nested-empty', 'No chats yet'));
        const shown = this.showAll.has(key) ? items : items.slice(0, FOLDER_PEEK);
        if (shown.length) { const ul = this.ul(shown); ul.classList.add('sb-nested'); box.appendChild(ul); }
        if (items.length > shown.length) {
          const all = el('button', 'sb-showall', `Show all ${items.length}`); all.type = 'button';
          all.addEventListener('click', () => { this.showAll.add(key); this.render(); });
          box.appendChild(all);
        }
      }
      sec.appendChild(box);
    }
    return sec;
  }

  folderSection(byFolder) {
    const btns = [];
    if (desktop) {
      const add = iconBtn('plus', 'Open a folder', { size: 16, cls: 'ib sb-section-btn' });
      add.addEventListener('click', () => this.h.onOpenFolder());
      btns.push(add);
    }
    const sec = this.section('folders', 'Folders', btns);
    if (this.sections.folders === false) return sec;
    if (!byFolder.size) {
      const b = el('button', 'sb-folder-empty'); b.type = 'button';
      b.append(icon('folderPlus', { size: 16 }), el('span', '', 'Open a folder to work in'));
      b.addEventListener('click', () => this.h.onOpenFolder());
      sec.appendChild(b);
      return sec;
    }
    for (const [p, items] of byFolder) {
      const open = this.openFolders[p] === true;
      const box = el('div', 'sb-folder' + (open ? ' open' : ''));
      box.dataset.path = p;
      const row = el('div', 'sb-folder-head');
      const tw = el('button', 'sb-twist'); tw.type = 'button';
      tw.setAttribute('aria-label', open ? 'Hide chats' : 'Show chats'); tw.setAttribute('aria-expanded', String(open));
      tw.append(el('span', 'sb-tile', ''), icon(open ? 'chevronDown' : 'chevronRight', { size: 14 }));
      tw.firstChild.appendChild(icon('folder', { size: 13 }));
      tw.addEventListener('click', () => { this.openFolders[p] = !open; store.set('folderOpen', this.openFolders); this.render(); });
      const btn = el('button', 'sb-folder-row'); btn.type = 'button';
      btn.title = p;
      btn.appendChild(el('span', 'sb-title', folderName(p)));
      btn.addEventListener('click', () => this.h.onFolder(p));
      const more = iconBtn('more', 'Folder options', { size: 16, cls: 'ib sb-more' });
      more.setAttribute('aria-haspopup', 'menu');
      more.addEventListener('click', (e) => {
        e.stopPropagation();
        menu(more, [
          { label: 'New chat here', icon: 'squarePen', onClick: () => this.h.onFolder(p) },
          ...(desktop ? [{ label: desktop.platform === 'darwin' ? 'Show in Finder' : 'Show in Explorer', icon: 'externalLink', onClick: () => this.h.onRevealFolder(p) }] : []),
          '-',
          { label: 'Remove from list', icon: 'x', onClick: () => this.h.onForgetFolder(p) },
        ], { align: 'start' });
      });
      row.append(tw, btn, more);
      box.appendChild(row);
      if (open) {
        if (!items.length) box.appendChild(el('p', 'sb-empty sb-nested-empty', 'No chats yet'));
        const shown = this.showAll.has(p) ? items : items.slice(0, FOLDER_PEEK);
        if (shown.length) { const ul = this.ul(shown); ul.classList.add('sb-nested'); box.appendChild(ul); }
        if (items.length > shown.length) {
          const all = el('button', 'sb-showall', `Show all ${items.length}`); all.type = 'button';
          all.addEventListener('click', () => { this.showAll.add(p); this.render(); });
          box.appendChild(all);
        }
      }
      sec.appendChild(box);
    }
    return sec;
  }

  row(t) {
    const li = el('li', 'sb-item'); li.dataset.id = t.id;
    const a = el('a', 'sb-row'); a.href = '#/c/' + t.id;
    a.title = t.title;
    a.appendChild(el('span', 'sb-title', t.title || 'New chat'));
    // Claude Code Projects: the Overview lists threads "Waiting on you" (need your reply or approval) apart from
    // "Working"; here the row says so instead of the plain answering dot (audit 2026-11-07 U04)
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
