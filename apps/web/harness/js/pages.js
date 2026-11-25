// Full pages (Projects, Artifacts, Recents, Customize), the search palette and the "Recent artifacts" strip on the
// home page. Laid out as Claude's app shows them (seen live on claude.ai, 2026-11-16): a serif page title with its
// main action on the right, a row of pill tabs with tools on the right, then soft cards (Projects, Customize), a
// thumbnail grid (Artifacts) or hairline rows with the date on the right (Recents). Search is a palette over the page
// with type tabs, a Recents list and an Actions list. Written for Arcnave from what the screens show; our own code,
// logo, colours and fonts.
import { el, iconBtn, fileKind, fmtBytes, menu, debounce } from './util.js';
import { icon } from './icons.js';
import { api } from './api.js';

/** "13m ago", "20h ago", "3 days ago", then "Nov 6" (Claude's Recents and artifact cards). */
export function agoLong(ts) {
  if (!ts) return '';
  const s = Math.max(0, Date.now() / 1000 - ts);
  if (s < 3600) return Math.max(1, Math.round(s / 60)) + 'm ago';
  if (s < 86400) return Math.round(s / 3600) + 'h ago';
  if (s < 8 * 86400) { const d = Math.round(s / 86400); return d + (d === 1 ? ' day ago' : ' days ago'); }
  return new Date(ts * 1000).toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
}

const baseName = (p) => String(p || '').split('/').pop();
const ART_TABS = [['all', 'All'], ['code', 'Pages and code'], ['doc', 'Documents'], ['image', 'Images'], ['sheet', 'Tables']];
const artGroup = (a) => { const k = fileKind(a.path, a.mime || '').kind; return k === 'pdf' || k === 'slides' ? 'doc' : k === 'video' ? 'image' : k; };

/** The picture on an artifact card: the image itself, or a small sheet of paper tinted by file type. */
export function artThumb(a) {
  const k = fileKind(a.path, a.mime || '');
  const box = el('span', 'art-thumb art-thumb-' + k.tint);
  if (k.kind === 'image' && a.url && k.ext !== 'svg') {
    const img = el('img'); img.loading = 'lazy'; img.alt = ''; img.src = a.url;
    img.addEventListener('error', () => { img.remove(); box.appendChild(paper(k)); });
    box.appendChild(img);
  } else box.appendChild(paper(k));
  return box;
}

function paper(k) {
  const p = el('span', 'art-paper');
  p.append(icon(k.icon, { size: 22 }), el('span', 'art-ext', (k.ext || k.label).toUpperCase().slice(0, 5)));
  return p;
}

function artCard(a, ctx) {
  const name = baseName(a.path);
  const card = el('div', 'art2');
  const open = el('button', 'art2-open'); open.type = 'button';
  open.title = `${name} · ${a.thread_title || 'Chat'}`;
  const meta = el('span', 'art2-meta');
  meta.append(el('span', 'art2-name', name), el('span', 'art2-sub', agoLong(a.at)));
  open.append(artThumb(a), meta);
  open.addEventListener('click', () => ctx.go('#/c/' + a.thread_id));
  card.appendChild(open);
  if (a.url) {
    const dl = el('a', 'ib art2-dl'); dl.href = a.url + (a.url.includes('?') ? '&' : '?') + 'download=1'; dl.setAttribute('download', name);
    dl.setAttribute('aria-label', `Download ${name}`); dl.dataset.tip = 'Download';
    dl.appendChild(icon('downloadLine', { size: 16 }));
    card.appendChild(dl);
  }
  return card;
}

let artCache = null;
async function loadArtifacts(fresh) {
  if (!artCache || fresh) artCache = (await api('/api/artifacts')).artifacts || [];
  return artCache;
}

/** Home page: "Recent artifacts", three cards and "View all". Nothing is shown while there are none. */
export async function recentStrip(box, ctx) {
  let rows = [];
  try { rows = await loadArtifacts(true); } catch (e) { rows = []; }
  box.textContent = '';
  if (!rows.length) return;
  const head = el('div', 'strip-head');
  const all = el('a', 'strip-all', 'View all'); all.href = '#/artifacts';
  head.append(el('h2', 'strip-title', 'Recent artifacts'), all);
  const grid = el('div', 'strip-grid');
  for (const a of rows.slice(0, 3)) grid.appendChild(artCard(a, ctx));
  box.append(head, grid);
}

function tabsRow(tabs, current, onPick) {
  const row = el('div', 'pg-tabs'); row.setAttribute('role', 'tablist');
  for (const [key, label] of tabs) {
    const b = el('button', 'pg-tab' + (key === current ? ' on' : ''), label); b.type = 'button';
    b.setAttribute('role', 'tab'); b.setAttribute('aria-selected', String(key === current));
    b.addEventListener('click', () => onPick(key));
    row.appendChild(b);
  }
  return row;
}

function primaryBtn(label, onClick) {
  const b = el('button', 'pg-primary', label); b.type = 'button';
  b.addEventListener('click', onClick);
  return b;
}

function emptyState(ic, title, text, action) {
  const box = el('div', 'pg-empty');
  box.append(icon(ic, { size: 28 }), el('h2', 'pg-empty-title', title), el('p', 'pg-empty-text', text));
  if (action) box.appendChild(action);
  return box;
}

export class Pages {
  constructor(ctx) {
    this.ctx = ctx;                  // { threads(), projects(), go(hash), onNew(), onProject(id), onNewProject(), onEditProject(id),
                                     //   onDeleteProject(id), onPin(id, pinned), onDelete(id, title), onTrySkill(name), onMemory(), onInstructions() }
    this.name = null;
    this.tab = { artifacts: 'all', recents: 'all' };
    this.q = { artifacts: '', recents: '' };
    this.el = el('section', 'pg');
    this.el.hidden = true;
    this.el.tabIndex = -1;
  }

  show(name) {
    const same = this.name === name;
    const top = same ? this.el.scrollTop : 0;
    this.name = name;
    this.el.hidden = false;
    this.el.textContent = '';
    this.inner = el('div', 'pg-in');
    this.el.appendChild(this.inner);
    this[name]();
    this.el.scrollTop = top;
    if (!same) this.el.focus({ preventScroll: true });
  }

  hide() { this.name = null; this.el.hidden = true; this.el.textContent = ''; }

  /** The lists changed (a chat was renamed, a run made a file): draw the open page again. */
  refresh() { if (this.name) this.show(this.name); }

  head(title, ...actions) {
    const h = el('header', 'pg-head');
    const acts = el('div', 'pg-acts');
    acts.append(...actions.filter(Boolean));
    h.append(el('h1', 'pg-title', title), acts);
    this.inner.appendChild(h);
  }

  /** Tabs on the left; on the right a search button that opens a field in place (Claude's page tools). */
  bar(page, tabs, placeholder) {
    const bar = el('div', 'pg-bar');
    const tools = el('div', 'pg-tools');
    const field = el('label', 'pg-find');
    const input = el('input'); input.type = 'search'; input.placeholder = placeholder; input.setAttribute('aria-label', placeholder);
    input.value = this.q[page];
    field.append(icon('search', { size: 15 }), input);
    field.hidden = !this.q[page];
    const find = iconBtn('search', placeholder, { size: 17 });
    find.addEventListener('click', () => { field.hidden = false; find.hidden = true; input.focus(); });
    find.hidden = !field.hidden;
    const run = debounce(() => { this.q[page] = input.value.trim(); this.fill(); }, 120);
    input.addEventListener('input', run);
    input.addEventListener('keydown', (e) => { if (e.key === 'Escape') { input.value = ''; this.q[page] = ''; field.hidden = true; find.hidden = false; this.fill(); find.focus(); } });
    input.addEventListener('blur', () => { if (!input.value) { field.hidden = true; find.hidden = false; } });
    tools.append(field, find);
    bar.append(tabs ? tabsRow(tabs, this.tab[page], (k) => { this.tab[page] = k; this.show(page); }) : el('span'), tools);
    this.inner.appendChild(bar);
    this.body = el('div', 'pg-body');
    this.inner.appendChild(this.body);
  }

  // ------------------------------------------------------------------ Projects
  projects() {
    const c = this.ctx;
    this.head('Projects', primaryBtn('New project', () => c.onNewProject()));
    const list = c.projects();
    const body = el('div', 'pg-body');
    this.inner.appendChild(body);
    if (!list.length) {
      body.appendChild(emptyState('briefcase', 'Keep related work together',
        'A project has its own instructions and, in the desktop app, its own folder. Chats you start in it follow both.',
        primaryBtn('New project', () => c.onNewProject())));
      return;
    }
    const grid = el('div', 'pg-grid');
    for (const pr of list) {
      const n = c.threads().filter((t) => t.project === pr.id).length;
      const card = el('div', 'pg-card');
      const open = el('button', 'pg-card-open'); open.type = 'button';
      const tile = el('span', 'pg-tile'); tile.appendChild(icon('briefcase', { size: 17 }));
      const text = el('span', 'pg-card-text');
      text.append(el('span', 'pg-card-name', pr.name), el('span', 'pg-card-sub', n ? `${n} chat${n > 1 ? 's' : ''}` : 'No chats yet'));
      open.append(tile, text);
      open.addEventListener('click', () => c.onProject(pr.id));
      const more = iconBtn('more', 'Project options', { size: 17, cls: 'ib pg-card-more' });
      more.setAttribute('aria-haspopup', 'menu');
      more.addEventListener('click', () => menu(more, [
        { label: 'New chat in project', icon: 'squarePen', onClick: () => c.onProject(pr.id) },
        { label: 'Edit project…', icon: 'pencil', onClick: () => c.onEditProject(pr.id) },
        '-',
        { label: 'Delete project…', icon: 'trash', danger: true, onClick: () => c.onDeleteProject(pr.id) },
      ], { align: 'end' }));
      card.append(open, more);
      grid.appendChild(card);
    }
    body.appendChild(grid);
  }

  // ------------------------------------------------------------------ Artifacts
  artifacts() {
    this.head('Artifacts');
    this.bar('artifacts', ART_TABS, 'Search artifacts');
    this.body.appendChild(el('p', 'pg-note', 'Loading…'));
    this.fill = async () => {
      let rows = [];
      try { rows = await loadArtifacts(); } catch (e) { this.body.textContent = ''; this.body.appendChild(el('p', 'pg-note', 'Could not load: ' + e.message)); return; }
      if (this.name !== 'artifacts') return;
      const tab = this.tab.artifacts, q = this.q.artifacts.toLowerCase();
      const shown = rows.filter((a) => (tab === 'all' || artGroup(a) === tab) && (!q || (baseName(a.path) + ' ' + (a.thread_title || '')).toLowerCase().includes(q)));
      this.body.textContent = '';
      if (!rows.length) {
        this.body.appendChild(emptyState('dashboard', 'Things Arcnave makes for you',
          'Reports, pages, charts, sheets and documents made in your chats are kept here.', primaryBtn('New chat', () => this.ctx.onNew())));
        return;
      }
      if (!shown.length) { this.body.appendChild(el('p', 'pg-note', q ? `No artifact matches “${this.q.artifacts}”.` : 'Nothing of this kind yet.')); return; }
      const grid = el('div', 'art2-grid');
      for (const a of shown) grid.appendChild(artCard(a, this.ctx));
      this.body.appendChild(grid);
    };
    artCache = null;
    this.fill();
  }

  // ------------------------------------------------------------------ Recents
  recents() {
    const c = this.ctx;
    this.head('Recents', primaryBtn('New chat', () => c.onNew()));
    this.bar('recents', [['all', 'Active'], ['pinned', 'Pinned']], 'Search chats');
    this.fill = () => {
      const tab = this.tab.recents, q = this.q.recents.toLowerCase();
      const all = c.threads();
      const shown = all.filter((t) => (tab === 'all' || t.pinned) && (!q || (t.title || '').toLowerCase().includes(q)));
      this.body.textContent = '';
      if (!all.length) { this.body.appendChild(emptyState('messageSquare', 'No chats yet', 'Start one and it will be listed here.', primaryBtn('New chat', () => c.onNew()))); return; }
      if (!shown.length) { this.body.appendChild(el('p', 'pg-note', q ? `No chat matches “${this.q.recents}”.` : 'No pinned chats. Pin one from its menu.')); return; }
      const ul = el('ul', 'pg-rows');
      for (const t of shown) {
        const li = el('li', 'pg-row');
        const a = el('a', 'pg-row-open'); a.href = '#/c/' + t.id;
        const title = el('span', 'pg-row-title', t.title || 'New chat');
        a.appendChild(title);
        if (t.needs_input) a.appendChild(el('span', 'sb-needs', 'Needs your OK'));
        else if (t.running) a.appendChild(el('span', 'pg-row-live', 'Working'));
        a.appendChild(el('span', 'pg-row-date', agoLong(t.updated_at)));
        const more = iconBtn('more', 'Chat options', { size: 17, cls: 'ib pg-row-more' });
        more.setAttribute('aria-haspopup', 'menu');
        more.addEventListener('click', () => menu(more, [
          { label: t.pinned ? 'Unpin' : 'Pin', icon: 'pin', onClick: () => c.onPin(t.id, !t.pinned) },
          '-',
          { label: 'Delete', icon: 'trash', danger: true, onClick: () => c.onDelete(t.id, t.title) },
        ], { align: 'end' }));
        li.append(a, more);
        ul.appendChild(li);
      }
      this.body.appendChild(ul);
    };
    this.fill();
  }

  // ------------------------------------------------------------------ Customize
  customize() {
    const c = this.ctx;
    this.head('Customize');
    const body = el('div', 'pg-body');
    this.inner.appendChild(body);
    const own = el('div', 'pg-grid');
    const link = (ic, name, sub, onClick) => {
      const card = el('div', 'pg-card');
      const open = el('button', 'pg-card-open'); open.type = 'button';
      const tile = el('span', 'pg-tile'); tile.appendChild(icon(ic, { size: 17 }));
      const text = el('span', 'pg-card-text');
      text.append(el('span', 'pg-card-name', name), el('span', 'pg-card-sub', sub));
      open.append(tile, text);
      open.addEventListener('click', onClick);
      card.appendChild(open);
      return card;
    };
    own.append(link('pencil', 'Instructions', 'How Arcnave should answer you, in every chat', () => c.onInstructions()),
      link('bookMarked', 'Memory', 'What Arcnave remembers about you and your work', () => c.onMemory()));
    body.append(el('h2', 'pg-section', 'Yours'), own, el('h2', 'pg-section', 'Skills'));
    const skills = el('div', 'pg-grid');
    skills.appendChild(el('p', 'pg-note', 'Loading…'));
    body.appendChild(skills);
    api('/api/skills').then((d) => {
      if (this.name !== 'customize') return;
      skills.textContent = '';
      const rows = d.skills || [];
      if (!rows.length) { skills.appendChild(el('p', 'pg-note', 'No skills are installed.')); return; }
      for (const s of rows) {
        const card = el('div', 'pg-card pg-skill');
        const tile = el('span', 'pg-tile'); tile.appendChild(icon('wrench', { size: 17 }));
        const text = el('span', 'pg-card-text');
        // nature theme 2026-11-25: a readable name ('skill-creator' -> 'Skill creator', 'pdf' -> 'PDF'); the id still runs it
        const nice = /^(pdf|docx|pptx|xlsx)$/.test(s.name) ? s.name.toUpperCase() : s.name.replace(/[-_]+/g, ' ').replace(/^./, (m) => m.toUpperCase());
        text.append(el('span', 'pg-card-name', nice), el('span', 'pg-card-sub pg-clamp', s.description || 'A skill Arcnave can load when a task needs it.'));
        if (s.description) text.dataset.tip = s.description;   // the app's own tooltip, not the OS one
        const tryBtn = el('button', 'pg-try'); tryBtn.type = 'button';
        tryBtn.append(icon('messageSquare', { size: 14 }), el('span', '', 'Try'));
        tryBtn.setAttribute('aria-label', `Try the ${s.name} skill in a new chat`);
        tryBtn.addEventListener('click', () => c.onTrySkill(s.name));
        card.append(tile, text, tryBtn);
        skills.appendChild(card);
      }
    }, (e) => { if (this.name !== 'customize') return; skills.textContent = ''; skills.appendChild(el('p', 'pg-note', 'Could not load the skills: ' + e.message)); });
  }
}

/* ------------------------------------------------------------------ search palette (Ctrl+K, or Search in the sidebar) */
const PAL_TABS = [['all', 'All'], ['chats', 'Chats'], ['artifacts', 'Artifacts'], ['projects', 'Projects']];

export function openPalette(ctx) {
  if (document.querySelector('dialog.pal[open]')) return;
  const d = el('dialog', 'pal');
  d.setAttribute('aria-label', 'Search');
  const top = el('div', 'pal-top');
  const input = el('input', 'pal-input'); input.type = 'search'; input.placeholder = 'Search'; input.setAttribute('aria-label', 'Search chats, artifacts and projects');
  const x = iconBtn('x', 'Close', { size: 17 });
  x.addEventListener('click', () => d.close());
  top.append(input, x);
  let tab = 'all', q = '', found = null, arts = [], active = 0, seq = 0;
  const tabsBox = el('div', 'pal-tabs');
  const list = el('div', 'pal-list'); list.setAttribute('role', 'listbox');
  const foot = el('div', 'pal-foot');
  const hint = (label, key) => { const s = el('span', 'pal-hint'); s.append(el('span', '', label), el('kbd', 'pal-key', key)); return s; };
  foot.append(hint('Close', 'Esc'), hint('Move', '↑ ↓'), hint('Open', '↵'));
  d.append(top, tabsBox, list, foot);

  const go = (hash) => { d.close(); ctx.go(hash); };
  const items = () => {
    const out = [];
    const ql = q.toLowerCase();
    const threads = found || ctx.threads();
    if (tab === 'all' || tab === 'chats') for (const t of threads.slice(0, q ? 30 : 8)) out.push({ sec: q ? 'Chats' : 'Recents', ic: 'messageSquare', label: t.title || 'New chat', sub: '', right: agoLong(t.updated_at), run: () => go('#/c/' + t.id) });
    if (tab === 'all' || tab === 'artifacts') for (const a of arts.filter((r) => !ql || baseName(r.path).toLowerCase().includes(ql)).slice(0, q || tab === 'artifacts' ? 30 : 4)) out.push({ sec: 'Artifacts', ic: fileKind(a.path, a.mime || '').icon, label: baseName(a.path), sub: a.thread_title || '', right: agoLong(a.at), run: () => go('#/c/' + a.thread_id) });
    if (tab === 'all' || tab === 'projects') for (const p of ctx.projects().filter((r) => !ql || r.name.toLowerCase().includes(ql))) out.push({ sec: 'Projects', ic: 'briefcase', label: p.name, sub: 'Project', right: '', run: () => { d.close(); ctx.onProject(p.id); } });
    // 2026-11-25 (premium plan phase 4): Ctrl+K is also the command menu, as ChatGPT desktop's (Ctrl+K / Ctrl+Shift+P,
    // learn.chatgpt.com/docs/reference/commands): app actions are listed and found by name next to the chats
    if (tab === 'all') {
      const cmds = ctx.commands ? ctx.commands() : [{ ic: 'plus', label: 'New chat', keys: '', run: () => ctx.onNew() }];
      for (const c of cmds.filter((c) => !ql || c.label.toLowerCase().includes(ql)).slice(0, q ? 8 : 6)) {
        out.push({ sec: 'Actions', ic: c.ic, label: c.label, sub: '', right: c.keys || '', run: () => { d.close(); c.run(); } });
      }
    }
    return out;
  };
  let rows = [];
  const paint = () => {
    tabsBox.textContent = '';
    tabsBox.appendChild(tabsRow(PAL_TABS, tab, (k) => { tab = k; active = 0; paint(); input.focus(); }));
    rows = items();
    active = Math.max(0, Math.min(active, rows.length - 1));
    list.textContent = '';
    if (!rows.length) { list.appendChild(el('p', 'pal-none', q ? `Nothing matches “${q}”.` : 'Nothing here yet.')); return; }
    let sec = '';
    rows.forEach((r, i) => {
      if (r.sec !== sec) { sec = r.sec; list.appendChild(el('div', 'pal-sec', sec)); }
      const b = el('button', 'pal-row' + (i === active ? ' on' : '')); b.type = 'button';
      b.setAttribute('role', 'option'); b.setAttribute('aria-selected', String(i === active));
      const text = el('span', 'pal-label', r.label);
      b.append(icon(r.ic, { size: 16 }), text);
      if (r.sub) b.appendChild(el('span', 'pal-sub', '· ' + r.sub));
      b.append(el('span', 'pal-grow'), el('span', 'pal-right', r.right));
      b.addEventListener('click', r.run);
      b.addEventListener('mousemove', () => { if (active !== i) { active = i; mark(); } });
      list.appendChild(b);
    });
  };
  const mark = () => [...list.querySelectorAll('.pal-row')].forEach((b, i) => { b.classList.toggle('on', i === active); b.setAttribute('aria-selected', String(i === active)); });
  const search = debounce(async () => {
    const mine = ++seq;
    if (!q) { found = null; paint(); return; }
    let res = [];
    try { res = await ctx.search(q); } catch (e) { res = ctx.threads().filter((t) => (t.title || '').toLowerCase().includes(q.toLowerCase())); }
    if (mine !== seq) return;
    found = res; active = 0; paint();
  }, 160);
  input.addEventListener('input', () => { q = input.value.trim(); active = 0; if (!q) { found = null; paint(); } search(); });
  d.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (!rows.length) return;
      active = (active + (e.key === 'ArrowDown' ? 1 : -1) + rows.length) % rows.length;
      mark();
      list.querySelectorAll('.pal-row')[active]?.scrollIntoView({ block: 'nearest' });
    } else if (e.key === 'Enter' && rows[active]) { e.preventDefault(); rows[active].run(); }
  });
  d.addEventListener('click', (e) => { if (e.target === d) d.close(); });
  d.addEventListener('close', () => d.remove());
  document.body.appendChild(d);
  d.showModal();
  paint();
  input.focus();
  loadArtifacts(true).then((r) => { arts = r; if (d.open) paint(); }, () => {});
}
