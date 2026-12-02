// Full pages (Projects, Artifacts, Recents, Customize), the search palette and the "Recent artifacts" strip on the
// home page. Laid out as Claude's app shows them (seen live on claude.ai, 2026-11-16): a serif page title with its
// main action on the right, a row of pill tabs with tools on the right, then soft cards (Projects, Customize), a
// thumbnail grid (Artifacts) or hairline rows with the date on the right (Recents). Search is a palette over the page
// with type tabs, a Recents list and an Actions list. Written for Arcnave from what the screens show; our own code,
// logo, colours and fonts.
import { el, iconBtn, fileKind, fmtBytes, menu, debounce, toast as toastMsg, safeHttpUrl } from './util.js';
import { icon } from './icons.js';
import { api } from './api.js';
import { confirmDialog } from './dialogs.js';   // 2026-11-29 audit X6: the app's alert dialog for deletes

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

function artCard(a, ctx, onChange) {
  const name = a.title || baseName(a.path);
  const card = el('div', 'art2' + (a.pinned ? ' is-pinned' : ''));
  const open = el('button', 'art2-open'); open.type = 'button';
  open.title = `${name} · ${a.thread_title || 'Chat'}`;
  const meta = el('span', 'art2-meta');
  meta.append(el('span', 'art2-name', name), el('span', 'art2-sub', `${agoLong(a.at)}${a.versions > 1 ? ` · ${a.versions} versions` : ''}`));
  open.append(artThumb(a), meta);
  if (a.pinned) { const pin = icon('pin', { size: 13 }); pin.classList.add('art2-pin'); open.appendChild(pin); }
  open.addEventListener('click', () => (ctx.openArtifact ? ctx.openArtifact(a) : ctx.go('#/c/' + a.thread_id)));
  card.appendChild(open);
  if (onChange) {
    const more = iconBtn('more', 'Artifact options', { size: 16, cls: 'ib art2-more' });
    more.addEventListener('click', (e) => { e.stopPropagation(); menu(more, [
      { label: 'Open chat', icon: 'messageSquare', onClick: () => ctx.go('#/c/' + a.thread_id) },
      { label: a.pinned ? 'Unpin' : 'Pin', icon: 'pin', onClick: async () => { await api('/api/artifacts', { method: 'PATCH', body: { thread_id: a.thread_id, path: a.path, pinned: !a.pinned } }); onChange(); } },
      { label: 'Rename…', icon: 'pencil', onClick: async () => {
        const t = prompt('Name for this artifact', name);
        if (t == null) return;
        await api('/api/artifacts', { method: 'PATCH', body: { thread_id: a.thread_id, path: a.path, title: t } }); onChange();
      } },
      '-',
      { label: 'Delete', icon: 'trash', danger: true, onClick: async () => {
        if (!await confirmDialog({ title: `Delete ${name}?`, text: "The file is removed from its chat's folder." })) return;   // audit X6 (APG Alert Dialog)
        try { await api(`/api/artifacts?thread_id=${encodeURIComponent(a.thread_id)}&path=${encodeURIComponent(a.path)}`, { method: 'DELETE' }); onChange(); } catch (er) { toastMsg(er.message); }
      } },
    ], { align: 'end' }); });
    card.appendChild(more);
  }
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

/** A connector's mark: its service's icon on a tinted tile (Gmail, Google Drive, GitHub), a plug for the rest. */
const CON_MARKS = { gmail: ['mail', 'terracotta'], 'google-drive': ['hardDrive', 'sky'], github: ['github', 'ink'], plugin: ['wrench', 'jamun'] };
function conMark(name) {
  const [ic, tint] = CON_MARKS[name] || ['plug', 'green'];
  const m = el('span', `con-mark con-mark-${tint}`); m.setAttribute('aria-hidden', 'true');
  m.appendChild(icon(ic, { size: 18 }));
  return m;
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

  show(name, arg) {
    const same = this.name === name && this.arg === arg;
    this.arg = arg;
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
  refresh() { if (this.name) this.show(this.name, this.arg); }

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
    input.addEventListener('keydown', (e) => { if (!e.isComposing && e.key === 'Escape') { input.value = ''; this.q[page] = ''; field.hidden = true; find.hidden = false; this.fill(); find.focus(); } });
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
    const arch = list.filter((p) => p.archived);
    const live = list.filter((p) => !p.archived).sort((a, b) => (b.starred ? 1 : 0) - (a.starred ? 1 : 0));
    const drawn = this.showArchived ? arch : live;
    if (arch.length) {
      const t = el('button', 'pg-link', this.showArchived ? 'Show active projects' : `Archived (${arch.length})`); t.type = 'button';
      t.addEventListener('click', () => { this.showArchived = !this.showArchived; this.refresh(); });
      body.appendChild(t);
    }
    for (const pr of drawn) {
      const n = c.threads().filter((t) => t.project === pr.id).length;
      const card = el('div', 'pg-card');
      const open = el('button', 'pg-card-open'); open.type = 'button';
      const tile = el('span', 'pg-tile'); tile.appendChild(icon('briefcase', { size: 17 }));
      const text = el('span', 'pg-card-text');
      // 2026-11-29 owner ("project la bookmark star symbol thapa place aairuku"): the star sat on a third line under
      // "No chats yet"; it marks the project, so it goes right after the name, on the name's line (Claude's starred
      // project shows its star beside the name)
      const nameRow = el('span', 'pg-card-namerow');
      nameRow.appendChild(el('span', 'pg-card-name', pr.name));
      if (pr.starred && !pr.archived) {
        const st = icon('star', { size: 13 }); st.classList.add('pg-star');
        st.setAttribute('role', 'img'); st.setAttribute('aria-label', 'Starred');
        nameRow.appendChild(st);
      }
      text.append(nameRow, el('span', 'pg-card-sub', pr.description || (n ? `${n} chat${n > 1 ? 's' : ''}` : 'No chats yet')));
      open.append(tile, text);
      open.addEventListener('click', () => c.onProject(pr.id));
      const more = iconBtn('more', 'Project options', { size: 17, cls: 'ib pg-card-more' });
      more.setAttribute('aria-haspopup', 'menu');
      more.addEventListener('click', () => menu(more, [
        { label: 'New chat in project', icon: 'squarePen', onClick: () => c.onNewChatIn(pr.id) },
        { label: 'Edit project…', icon: 'pencil', onClick: () => c.onEditProject(pr.id) },
        { label: pr.starred ? 'Unstar' : 'Star', icon: 'star', onClick: async () => { await api(`/api/projects/${pr.id}`, { method: 'PATCH', body: { starred: !pr.starred } }); c.refreshProjects(); } },
        { label: pr.archived ? 'Unarchive' : 'Archive', icon: 'archive', onClick: async () => { await api(`/api/projects/${pr.id}`, { method: 'PATCH', body: { archived: !pr.archived } }); c.refreshProjects(); } },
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
      for (const a of shown) grid.appendChild(artCard(a, this.ctx, () => { artCache = null; this.fill(); }));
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
          { label: t.project && t.project !== 'default' ? 'Move to project' : 'Add to project', icon: 'briefcase', sub: c.projectMoveItems(t.id, t.project) },
          { label: 'Share', icon: 'share', onClick: () => c.onShare(t.id) },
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
    own.append(link('calendarClock', 'Scheduled tasks', 'Tasks Arcnave runs on its own on a schedule', () => c.go('#/scheduled')),
      link('plug', 'Connectors', 'Tools from other apps and services (MCP)', () => c.go('#/connectors')));
    // 2026-11-29 owner: "design system option vendam" and "skills visibility settings kula kondu po customize la vendam":
    // Customize keeps what is yours (instructions, memory, scheduled tasks, connectors) and recorded workflows; skills
    // are turned on and off in Settings > Skills (dialogs.js), and there are no design systems.
    body.append(el('h2', 'pg-section', 'Yours'), own);
    // recorded browser workflows (Claude in Chrome: record a workflow, then ask Claude to run it; ha-12012173:85-112)
    const wb = window.arcnaveDesktop && window.arcnaveDesktop.browser;
    if (wb && wb.workflows) {
      const wfHead = el('div', 'pg-sec-row');
      wfHead.append(el('h2', 'pg-section', 'Workflows'));
      const wfGrid = el('div', 'pg-grid');
      const paintWf = async () => {
        let rows = [];
        try { rows = await wb.workflows(); } catch { rows = []; }
        wfGrid.textContent = '';
        if (!rows.length) { wfGrid.appendChild(el('p', 'pg-note', 'None yet. In the Arcnave browser or the Chrome extension, press Record, do the steps, then Stop and name it.')); return; }
        for (const w of rows) {
          const card = el('div', 'pg-card');
          const tile = el('span', 'pg-tile'); tile.appendChild(icon('play', { size: 16 }));
          const text = el('span', 'pg-card-text');
          text.append(el('span', 'pg-card-name', w.name), el('span', 'pg-card-sub', `${w.steps} steps · ${w.source === 'chrome' ? 'Chrome' : 'Arcnave browser'}${w.start_url ? ' · ' + w.start_url : ''}`));
          const run = el('button', 'pg-try'); run.type = 'button'; run.append(icon('play', { size: 13 }), el('span', '', 'Run'));
          run.addEventListener('click', () => c.onRunWorkflow && c.onRunWorkflow(w));
          const more = iconBtn('more', 'Workflow options', { size: 16 });
          more.addEventListener('click', () => menu(more, [
            { label: 'Rename…', icon: 'pencil', onClick: async () => { const n = prompt('Name', w.name); if (n) { await wb.renameWorkflow(w.id, n); paintWf(); } } },
            { label: 'Delete', icon: 'trash', danger: true, onClick: async () => { if (await confirmDialog({ title: `Delete the workflow ${w.name}?`, text: 'Its recorded steps are removed.' })) { await wb.deleteWorkflow(w.id); paintWf(); } } },   // audit X6
          ], { align: 'end' }));
          card.append(tile, text, run, more);
          wfGrid.appendChild(card);
        }
      };
      paintWf();
      body.append(wfHead, wfGrid);
    }
  }

  // ------------------------------------------------------------------ one project (Claude's project page: its chats on the
  // left, instructions and knowledge files on the right, a box to start a chat in it; ha-9519177:11-21)
  async project() {
    const c = this.ctx, pid = this.arg;
    this.inner.appendChild(el('p', 'pg-note', 'Loading…'));
    let d;
    try { d = await api(`/api/projects/${pid}`); } catch (e) { this.inner.textContent = ''; this.inner.appendChild(emptyState('briefcase', 'This project is not here', e.message)); return; }
    if (this.name !== 'project' || this.arg !== pid) return;
    this.inner.textContent = '';
    const pr = d.project;
    // the way back is in the window bar, where a chat's back arrow is (main.js setPageBack)
    if (c.setPageBack) c.setPageBack('All projects', '#/projects');
    const more = iconBtn('more', 'Project options', { size: 18 });
    more.addEventListener('click', () => menu(more, [
      { label: 'Edit details…', icon: 'pencil', onClick: () => c.onEditProject(pid) },
      { label: pr.starred ? 'Unstar' : 'Star', icon: 'star', onClick: async () => { await api(`/api/projects/${pid}`, { method: 'PATCH', body: { starred: !pr.starred } }); c.refreshProjects(); this.refresh(); } },
      { label: pr.archived ? 'Unarchive' : 'Archive', icon: 'archive', onClick: async () => { await api(`/api/projects/${pid}`, { method: 'PATCH', body: { archived: !pr.archived } }); c.refreshProjects(); this.refresh(); } },
      '-',
      { label: 'Delete project…', icon: 'trash', danger: true, onClick: () => c.onDeleteProject(pid) },
    ], { align: 'end' }));
    // 2026-11-29 owner: no "New chat" button; the project's own message box is on this page (main.js onNewChatIn)
    this.head(pr.name, more);
    if (pr.description) this.inner.appendChild(el('p', 'pg-desc', pr.description));
    if (pr.archived) this.inner.appendChild(el('p', 'pg-note', 'This project is archived. Unarchive it from ⋯ to start new chats in it.'));
    const cols = el('div', 'pj-cols');
    const left = el('div', 'pj-main'), right = el('aside', 'pj-side');
    cols.append(left, right);
    this.inner.appendChild(cols);
    // the box: a message sent here starts a chat in the project (2026-11-28 audit: never in an archived project)
    if (!pr.archived && c.mountProjectComposer) {
      const box = el('div', 'pj-composer hero-composer');   // the home page's box styles (comet.css .hero-composer)
      left.appendChild(box);
      c.mountProjectComposer(pid, pr.folder || null, box);
    }
    // chats, under the box
    left.appendChild(el('h2', 'pg-section', 'Chats'));
    if (!d.chats.length) left.appendChild(el('p', 'pg-note', 'No chats yet. Ask something in the box above to start one, or move a chat here from its menu.'));
    const ul = el('ul', 'pg-rows');
    for (const t of d.chats) {
      const li = el('li', 'pg-row');
      const a = el('a', 'pg-row-open'); a.href = '#/c/' + t.id;
      a.append(el('span', 'pg-row-title', t.title || 'New chat'));
      if (t.running) a.appendChild(el('span', 'pg-row-live', 'Working'));
      a.appendChild(el('span', 'pg-row-date', agoLong(t.updated_at)));
      const m = iconBtn('more', 'Chat options', { size: 17, cls: 'ib pg-row-more' });
      m.addEventListener('click', () => menu(m, [
        { label: 'Move to project', icon: 'briefcase', sub: c.projectMoveItems(t.id, pid) },
        '-',
        { label: 'Delete', icon: 'trash', danger: true, onClick: () => c.onDelete(t.id, t.title) },
      ], { align: 'end' }));
      li.append(a, m);
      ul.appendChild(li);
    }
    left.appendChild(ul);
    // instructions
    const ins = el('section', 'pj-card');
    const insHead = el('div', 'pj-card-head');
    const insEdit = iconBtn('pencil', 'Edit instructions', { size: 15 });
    insEdit.addEventListener('click', () => c.onEditProject(pid));
    insHead.append(el('h3', '', 'Instructions'), insEdit);
    ins.append(insHead, el('p', 'pj-card-text', pr.instructions ? pr.instructions.slice(0, 400) : 'Tell Arcnave how to work in this project.'));
    // knowledge
    const kn = el('section', 'pj-card');
    const knHead = el('div', 'pj-card-head');
    const addF = iconBtn('plus', 'Add files or text', { size: 16 });
    const picker = el('input'); picker.type = 'file'; picker.multiple = true; picker.hidden = true;
    addF.addEventListener('click', () => menu(addF, [
      { label: 'Upload files', icon: 'upload', onClick: () => picker.click() },
      { label: 'Add text content', icon: 'fileText', onClick: async () => {
        const text = await c.promptText('Add text content', 'Paste notes or any text the chats should know.');
        if (!text) return;
        try { await api(`/api/projects/${pid}/text`, { method: 'POST', body: { title: 'Notes ' + new Date().toISOString().slice(0, 10), text } }); this.refresh(); } catch (e) { toastMsg(e.message); }
      } },
    ], { align: 'end' }));
    picker.addEventListener('change', async () => {
      for (const f of [...picker.files]) {
        try { await api(`/api/projects/${pid}/files`, { method: 'POST', raw: true, body: f, headers: { 'X-Filename': encodeURIComponent(f.name), 'Content-Type': 'application/octet-stream' } }); }
        catch (e) { toastMsg(`${f.name}: ${e.message}`); }
      }
      picker.value = ''; this.refresh(); c.refreshProjects();
    });
    knHead.append(el('h3', '', 'Files'), addF, picker);
    kn.appendChild(knHead);
    if (pr.folder && !pr.managed_folder) kn.appendChild(el('p', 'pj-card-text', 'Folder: ' + pr.folder));
    if (!d.files.length) kn.appendChild(el('p', 'pj-card-text', 'Add files or notes. Every chat in the project can read them.'));
    const fl = el('ul', 'pj-files');
    for (const f of d.files.slice(0, 100)) {
      const li = el('li', 'pj-file');
      li.append(icon(fileKind(f.name, f.mime || '').icon, { size: 15 }), el('span', 'pj-file-name', f.name), el('span', 'pj-file-size', fmtBytes(f.size)));
      if (pr.managed_folder) {
        const x = iconBtn('x', `Remove ${f.name}`, { size: 13 });
        x.addEventListener('click', async () => { if (!await confirmDialog({ title: `Remove ${f.name}?`, text: 'This file will be removed from the project knowledge.' })) return; try { await api(`/api/projects/${pid}/files/${encodeURIComponent(f.name)}`, { method: 'DELETE' }); this.refresh(); } catch (e) { toastMsg(e.message); } });
        li.appendChild(x);
      }
      fl.appendChild(li);
    }
    kn.appendChild(fl);
    const mem = el('section', 'pj-card');
    mem.append(el('h3', '', 'Memory'), el('p', 'pj-card-text', pr.account_memory
      ? 'This project keeps its own memory and also uses your account memory.'
      : 'This project keeps its own memory, apart from your account memory.'));
    right.append(ins, kn, mem);
  }

  // ------------------------------------------------------------------ Scheduled (ha-13854387: all tasks, upcoming and past
  // runs, pause / resume, run now, edit, delete)
  async scheduled() {
    const c = this.ctx;
    const add = primaryBtn('New task', async () => { if (await c.onSchedule(null)) this.refresh(); });
    this.head('Scheduled', add);
    const body = el('div', 'pg-body');
    this.inner.appendChild(body);
    body.appendChild(el('p', 'pg-note', 'Loading…'));
    let rows = [];
    try { rows = (await api('/api/schedules')).schedules || []; } catch (e) { body.textContent = ''; body.appendChild(el('p', 'pg-note', 'Could not load: ' + e.message)); return; }
    if (this.name !== 'scheduled') return;
    body.textContent = '';
    if (!rows.length) {
      body.appendChild(emptyState('calendarClock', 'Let Arcnave work on a schedule',
        'Describe a task once — a morning brief, a weekly summary of a folder, news on a topic — and it runs on its own as a new chat. Tasks run while the app is open.',
        primaryBtn('New task', async () => { if (await c.onSchedule(null)) this.refresh(); })));
      return;
    }
    const cadText = (s) => {
      const t = s.time || '09:00';
      return { hourly: `Every hour at :${t.split(':')[1]}`, daily: `Every day at ${t}`, weekdays: `Weekdays at ${t}`,
        weekly: `Every ${['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'][s.weekday || 0]} at ${t}`, manual: 'Only when you run it' }[s.cadence] || s.cadence;
    };
    for (const s of rows) {
      const card = el('div', 'sch-card' + (s.paused ? ' is-paused' : ''));
      const head = el('div', 'sch-head');
      const title = el('div', 'sch-title');
      title.append(el('strong', '', s.name), el('span', 'sch-sub', `${cadText(s)}${s.paused ? ' · paused' : s.next_at ? ' · next ' + new Date(s.next_at * 1000).toLocaleString(undefined, { weekday: 'short', hour: 'numeric', minute: '2-digit' }) : ''}`));
      const acts = el('div', 'sch-acts');
      const run = el('button', 'an-btn an-btn--secondary an-btn--sm'); run.type = 'button'; run.append(icon('play', { size: 13 }), el('span', '', 'Run now'));
      run.addEventListener('click', async () => { try { const r = await api(`/api/schedules/${s.id}/run`, { method: 'POST' }); c.refreshThreads(); location.hash = '#/c/' + r.thread_id; } catch (e) { toastMsg(e.message); } });
      const pause = el('button', 'an-btn an-btn--secondary an-btn--sm'); pause.type = 'button'; pause.append(icon(s.paused ? 'play' : 'pause', { size: 13 }), el('span', '', s.paused ? 'Resume' : 'Pause'));
      // 2026-11-28 audit: Pause/Delete failures now show a toast like Run now; Delete asks first like the other deletes on these pages
      pause.addEventListener('click', async () => { try { await api(`/api/schedules/${s.id}`, { method: 'PATCH', body: { paused: !s.paused } }); this.refresh(); } catch (e) { toastMsg(e.message); } });
      const more = iconBtn('more', 'Task options', { size: 17 });
      more.addEventListener('click', () => menu(more, [
        { label: 'Edit…', icon: 'pencil', onClick: async () => { if (await c.onSchedule(s)) this.refresh(); } },
        '-',
        { label: 'Delete', icon: 'trash', danger: true, onClick: async () => { if (!await confirmDialog({ title: `Delete the scheduled task ${s.name}?`, text: 'It will not run again.' })) return; /* audit X6 */ try { await api(`/api/schedules/${s.id}`, { method: 'DELETE' }); this.refresh(); } catch (e) { toastMsg(e.message); } } },
      ], { align: 'end' }));
      acts.append(run, pause, more);
      head.append(icon('calendarClock', { size: 18 }), title, acts);
      card.append(head, el('p', 'sch-prompt', s.prompt.slice(0, 240)));
      if (s.runs && s.runs.length) {
        const ul = el('ul', 'sch-runs');
        for (const r of s.runs.slice(0, 5)) {
          const li = el('li');
          const a = el('a', '', new Date(r.at * 1000).toLocaleString(undefined, { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }));
          a.href = '#/c/' + r.thread_id;
          li.append(icon('history', { size: 13 }), a);
          ul.appendChild(li);
        }
        card.append(el('div', 'sch-runs-head', 'Past runs'), ul);
      }
      body.appendChild(card);
    }
  }

  // ------------------------------------------------------------------ Connectors (ha-11176164: add a custom connector by
  // address or a local program, turn it off, remove it; ha-11725091 local MCP servers) and plugins.
  // 2026-11-29 owner ("connector page paru oru premium UI mari ila ... gmail, gdrive, github nu 3 connector matum pothum"):
  // the directory is Gmail, Google Drive and GitHub (harness manage.rs MCP_DIRECTORY) as three cards with their own mark;
  // "Connect" asks only for what that service needs (Google: the OAuth client ID and secret, then sign-in starts; GitHub:
  // a token). The user's connectors are rows under it; a custom one is still added by address or command.
  async connectors() {
    const custom = el('button', 'an-btn an-btn--secondary con-custom'); custom.type = 'button';
    custom.append(icon('plus', { size: 15 }), el('span', '', 'Custom connector'));
    custom.addEventListener('click', () => this.connectorForm());
    this.head('Connectors', custom);
    const body = el('div', 'pg-body con-page');
    this.inner.appendChild(body);
    body.appendChild(el('p', 'pg-desc', 'Let Arcnave read and act in your email, files and code. Each connector can be turned off for one chat from the + menu.'));
    const avail = el('section', 'con-sec');
    const mine = el('section', 'con-sec');
    body.append(avail, mine);
    avail.appendChild(el('p', 'pg-note', 'Loading…'));
    const [d, dir] = await Promise.all([
      api('/api/connectors').catch((e) => ({ servers: [], error: e.message })),
      api('/api/connectors-directory').catch(() => ({ servers: [] })),
    ]);
    if (this.name !== 'connectors') return;
    avail.textContent = '';
    const servers = d.servers || [];
    // ---- the directory: one card per service
    if ((dir.servers || []).length) {
      avail.appendChild(el('h2', 'pg-section', 'Connect your apps'));
      const grid = el('div', 'con-grid');
      for (const c of dir.servers) {
        const added = servers.some((x) => x.name === c.name) || c.added === true;
        const card = el('div', 'con-card' + (added ? ' is-added' : ''));
        const top = el('div', 'con-card-top');
        top.append(conMark(c.name), el('span', 'con-card-name', c.title || c.name));
        if (added) { const ok = el('span', 'con-card-on'); ok.append(icon('check', { size: 13 }), el('span', '', 'Added')); top.appendChild(ok); }
        card.append(top, el('p', 'con-card-desc', c.description || ''));
        const foot = el('div', 'con-card-foot');
        foot.appendChild(el('span', 'con-card-how', c.auth === 'oauth_client' ? 'Google sign-in' : c.auth === 'header' ? 'Access token' : 'Sign in'));
        if (!added) {
          const go = el('button', 'an-btn an-btn--sm an-btn--primary', 'Connect'); go.type = 'button';
          go.addEventListener('click', () => this.connectService(c, dir.redirect_uri || ''));
          foot.appendChild(go);
        }
        card.appendChild(foot);
        grid.appendChild(card);
      }
      avail.appendChild(grid);
    }
    // ---- the user's connectors
    if (d.error && !servers.length) mine.appendChild(el('p', 'pg-note', d.error));
    if (servers.length) {
      mine.appendChild(el('h2', 'pg-section', 'Your connectors'));
      const list = el('div', 'con-list');
      mine.appendChild(list);
      for (const s of servers) list.appendChild(this.connectorRow(s, dir.servers || []));
    }
    // plugins (Claude Cowork plugins bundle skills, connectors and commands; ha-16761823:34)
    const pl = await api('/api/plugins').catch(() => ({ plugins: [] }));
    if (this.name !== 'connectors' || !(pl.plugins || []).length) return;
    const ps = el('section', 'con-sec');
    ps.appendChild(el('h2', 'pg-section', 'Plugins'));
    const plist = el('div', 'con-list');
    for (const p of pl.plugins) {
      const row = el('div', 'con-row');
      const t = el('div', 'con-text'); t.append(el('strong', '', p.name), el('span', 'set-help', p.description || ''));
      const sw = el('input', 'an-toggle'); sw.type = 'checkbox'; sw.checked = p.enabled !== false;
      sw.setAttribute('aria-label', `Use ${p.name}`);
      sw.addEventListener('change', async () => { try { await api(`/api/plugins/${encodeURIComponent(p.name)}/enabled`, { method: 'POST', body: { enabled: sw.checked } }); } catch (e) { sw.checked = !sw.checked; toastMsg(e.message); } });
      row.append(conMark('plugin'), t, sw);
      plist.appendChild(row);
    }
    ps.appendChild(plist);
    body.appendChild(ps);
  }

  /** One of the user's connectors: its mark, name, state line, Sign in when the service asks, the switch and a menu. */
  connectorRow(s, dir) {
    const row = el('div', 'con-row');
    const known = dir.find((c) => c.name === s.name || (s.url && c.url === s.url));
    const t = el('div', 'con-text');
    t.append(el('strong', '', known ? known.title : s.name));
    const auth = s.auth || {};
    const state = el('span', 'con-state');
    const needs = auth.needs_auth || s.status === 'needs_auth';
    const n = s.tool_count ?? s.tools;
    if (s.error && !needs) { state.classList.add('is-err'); state.textContent = s.error; }
    else if (needs) { state.classList.add('is-warn'); state.textContent = 'Needs you to sign in'; }
    else if (auth.signed_in) state.textContent = n ? `Signed in · ${n} tools` : 'Signed in · ready in your next chat';
    else state.textContent = n != null && n !== 0 ? `${n} tools${s.scope === 'project' ? ' · from a project folder' : ''}` : (s.url || [s.command, ...(s.args || [])].join(' '));
    t.appendChild(state);
    let authBtn = null;
    if (s.url && (needs || s.oauth)) {
      authBtn = el('button', 'an-btn an-btn--sm ' + (auth.signed_in ? 'an-btn--secondary' : 'an-btn--primary'), auth.signed_in ? 'Sign out' : 'Sign in');
      authBtn.type = 'button';
      authBtn.addEventListener('click', async () => {
        try {
          if (auth.signed_in) { await api(`/api/connectors/${encodeURIComponent(s.name)}/logout`, { method: 'POST' }); toastMsg('Signed out'); this.refresh(); return; }
          await this.signIn(s.name);
        } catch (er) { toastMsg(er.message); }
      });
    }
    const sw = el('input', 'an-toggle'); sw.type = 'checkbox'; sw.checked = s.enabled !== false;
    sw.setAttribute('aria-label', `Use ${s.name}`);
    sw.addEventListener('change', async () => { try { await api(`/api/connectors/${encodeURIComponent(s.name)}/enabled`, { method: 'POST', body: { enabled: sw.checked } }); } catch (e) { sw.checked = !sw.checked; toastMsg(e.message); } });
    const more = iconBtn('more', 'Connector options', { size: 17 });
    more.setAttribute('aria-haspopup', 'menu');
    more.addEventListener('click', () => menu(more, [
      { label: 'Edit…', icon: 'pencil', onClick: () => (known ? this.connectService(known, '', s) : this.connectorForm(s)) },
      { label: 'Remove', icon: 'trash', danger: true, onClick: async () => { if (!await confirmDialog({ title: `Remove ${s.name}?`, text: 'This connector will be disconnected and removed.' })) return; try { await api(`/api/connectors/${encodeURIComponent(s.name)}`, { method: 'DELETE' }); this.refresh(); } catch (e) { toastMsg(e.message); } } },
    ], { align: 'end' }));
    row.append(conMark(known ? known.name : 'custom'), t, ...(authBtn ? [authBtn] : []), sw, more);
    return row;
  }

  /** OAuth sign-in in the browser (mcp.md:1055-1258), then the page follows until it is done. */
  async signIn(name) {
    const r = await api(`/api/connectors/${encodeURIComponent(name)}/auth/start`, { method: 'POST' });
    const authUrl = safeHttpUrl(r.authorize_url);
    if (!authUrl) { toastMsg('Invalid authorization URL.'); return; }
    window.open(authUrl, '_blank', 'noopener,noreferrer');
    toastMsg('Finish signing in in your browser, then come back.');
    const until = Date.now() + 600000;
    const poll = async () => {
      if (this.name !== 'connectors' || Date.now() > until) return;
      const d2 = await api('/api/connectors').catch(() => null);
      const row = d2 && (d2.servers || []).find((x) => x.name === name);
      if (row && row.auth && row.auth.signed_in) { toastMsg(`${name}: signed in`); this.refresh(); } else setTimeout(poll, 2500);
    };
    setTimeout(poll, 2500);
  }

  /** Connect a directory service: Google asks for the OAuth client (Google Workspace MCP guide: your own OAuth client ID
   *  and secret, no dynamic registration), GitHub for a token (mcp.md:1004-1009). `s` = the saved connector, to edit. */
  connectService(c, redirect, s = null) {
    const google = c.auth === 'oauth_client';
    const d = el('dialog', 'dlg con-dlg');
    const f = el('form', 'pj-form con-form');
    const head = el('div', 'con-dlg-head');
    head.append(conMark(c.name), el('h2', 'dlg-title', `${s ? 'Edit' : 'Connect'} ${c.title || c.name}`));
    const lab = (t, input, help) => { const w = el('label', 'pj-field'); w.append(el('span', 'pj-label', t), input); if (help) w.appendChild(el('span', 'pj-help', help)); return w; };
    const steps = el('ol', 'con-steps');
    const link = (text, href) => { const a = el('a', 'con-link', text); a.href = href; a.target = '_blank'; a.rel = 'noopener'; return a; };
    const fields = [];
    if (google) {
      const li1 = el('li'); li1.append('In Google Cloud, turn on the ', el('strong', '', c.title), ' API and its MCP service. ', link('Google’s guide', c.setup_url || 'https://developers.google.com/workspace/guides/configure-mcp-servers'));
      const li2 = el('li'); li2.append('Create an OAuth client (Web application) and add this redirect URI:');
      const uri = el('div', 'con-copy');
      const code = el('code', '', redirect || '(open the Connectors page again to see it)');
      const cp = iconBtn('copy', 'Copy the redirect URI', { size: 15 });
      cp.addEventListener('click', async () => { try { await navigator.clipboard.writeText(redirect); toastMsg('Copied'); } catch { toastMsg('Could not copy'); } });
      uri.append(code, cp);
      li2.appendChild(uri);
      const li3 = el('li', '', 'Paste its client ID and secret here. Arcnave then opens Google to sign in.');
      steps.append(li1, li2, li3);
      const id = el('input', 'an-input'); id.placeholder = '1234…apps.googleusercontent.com'; id.required = true; id.autocomplete = 'off';
      id.value = (s && s.oauth_client_id) || '';
      const sec = el('input', 'an-input'); sec.type = 'password'; sec.placeholder = s ? 'Saved: type it again to change it' : 'GOCSPX-…'; sec.required = !s; sec.autocomplete = 'off';
      fields.push(lab('Client ID', id), lab('Client secret', sec, 'Kept only on this computer, with the sign-in; never in a settings file.'));
      f.addEventListener('submit', async (e) => {
        e.preventDefault();
        if (yes.disabled) return;
        yes.disabled = true;
        const body = { url: c.url, oauth: { clientId: id.value.trim() } };
        if (sec.value.trim()) body.client_secret = sec.value.trim();
        try {
          await api(`/api/connectors/${encodeURIComponent(c.name)}`, { method: 'PUT', body });
          d.close(); this.refresh();
          await this.signIn(c.name);
        } catch (er) { toastMsg(er.message); yes.disabled = false; }
      });
    } else {
      const li1 = el('li'); li1.append('Create a personal access token on GitHub. ', link('Open GitHub tokens', c.setup_url || 'https://github.com/settings/personal-access-tokens'));
      const li2 = el('li', '', 'Give it the repositories and permissions Arcnave may use, then paste it here.');
      steps.append(li1, li2);
      const tok = el('input', 'an-input'); tok.type = 'password'; tok.placeholder = s ? 'Saved: type it again to change it' : 'github_pat_…'; tok.required = true; tok.autocomplete = 'off';
      fields.push(lab('Access token', tok, 'Sent only to GitHub, as the Authorization header.'));
      f.addEventListener('submit', async (e) => {
        e.preventDefault();
        if (yes.disabled) return;
        yes.disabled = true;
        try {
          await api(`/api/connectors/${encodeURIComponent(c.name)}`, { method: 'PUT', body: { url: c.url, headers: { Authorization: `Bearer ${tok.value.trim()}` } } });
          d.close(); this.refresh(); toastMsg(`${c.title} connected. It is ready in your next chat.`);
        } catch (er) { toastMsg(er.message); yes.disabled = false; }
      });
    }
    const bar = el('div', 'dlg-bar');
    const no = el('button', 'an-btn an-btn--secondary', 'Cancel'); no.type = 'button';
    const yes = el('button', 'an-btn an-btn--primary', google ? 'Save and sign in' : 'Connect'); yes.type = 'submit';
    bar.append(no, yes);
    f.append(head, el('p', 'con-dlg-desc', c.description || ''), steps, ...fields, bar);
    d.appendChild(f);
    no.addEventListener('click', () => d.close());
    d.addEventListener('close', () => d.remove());
    document.body.appendChild(d);
    d.showModal();
    const first = f.querySelector('input'); if (first) first.focus();
  }

  connectorForm(s = null) {
    const d = el('dialog', 'dlg');
    const f = el('form', 'pj-form');
    const h = el('h2', 'dlg-title', s ? `Edit ${s.name}` : 'Add a connector');
    const lab = (t, input, help) => { const w = el('label', 'pj-field'); w.append(el('span', 'pj-label', t), input); if (help) w.appendChild(el('span', 'pj-help', help)); return w; };
    const name = el('input', 'an-input'); name.value = s ? s.name : ''; name.placeholder = 'e.g. github'; name.pattern = '[A-Za-z0-9_-]{1,40}'; name.required = true; name.disabled = !!s;
    const kind = el('select', 'an-input'); for (const [k, l] of [['url', 'Remote (web address)'], ['command', 'Local program']]) { const o = el('option', '', l); o.value = k; kind.appendChild(o); }
    kind.value = s && s.command ? 'command' : 'url';
    const url = el('input', 'an-input'); url.placeholder = 'https://example.com/mcp'; url.value = (s && s.url) || '';
    const cmd = el('input', 'an-input'); cmd.placeholder = 'npx -y @modelcontextprotocol/server-filesystem C:\\Notes'; cmd.value = s && s.command ? [s.command, ...(s.args || [])].join(' ') : '';
    const hdr = el('input', 'an-input'); hdr.placeholder = 'Authorization: Bearer … (optional)';
    const savedKeys = s ? (s.command ? s.env_keys : s.header_keys) || [] : [];   // names only: the harness never sends values back
    if (s && !s.command && savedKeys.length) hdr.placeholder = `${savedKeys.join(', ')}: saved — type it again to change it`;
    const urlRow = lab('Address', url, 'The server’s MCP address (Streamable HTTP).'), cmdRow = lab('Command', cmd, 'The program and its arguments. It runs on this computer when a chat starts.'), hdrRow = lab('Header', hdr);
    const sync = () => { urlRow.hidden = hdrRow.hidden = kind.value !== 'url'; cmdRow.hidden = kind.value !== 'command'; };
    kind.addEventListener('change', sync); sync();
    const bar = el('div', 'dlg-bar');
    const no = el('button', 'an-btn an-btn--secondary', 'Cancel'); no.type = 'button';
    const yes = el('button', 'an-btn an-btn--primary', 'Save'); yes.type = 'submit';
    bar.append(no, yes);
    f.append(h, lab('Name', name), lab('Kind', kind), urlRow, hdrRow, cmdRow, bar);
    d.appendChild(f);
    no.addEventListener('click', () => d.close());
    d.addEventListener('close', () => d.remove());
    f.addEventListener('submit', async (e) => {
      e.preventDefault();
      // 2026-11-28 audit: the harness replaces the whole entry (mcp.rs put_user_server), so an Edit that changed nothing sent
      // a partial entry and dropped the saved header/env/type (bug in code). Nothing changed: nothing is sent; a change on a
      // server with saved headers/env asks first, since their values cannot be read back to send them unchanged.
      const before = s ? (s.command ? [s.command, ...(s.args || [])].join(' ') : (s.url || '')) : null;
      if (s && kind.value === (s.command ? 'command' : 'url') && (kind.value === 'url' ? url.value.trim() : cmd.value.trim()) === before && !hdr.value.trim()) { d.close(); return; }
      // the harness keeps a saved header / env / type the edit leaves out (mcp.rs put_user_server, 2026-11-28)
      let body;
      if (kind.value === 'url') {
        body = { url: url.value.trim(), ...(s && (s.type || s.transport) === 'sse' ? { type: 'sse' } : {}) };
        const m = /^([^:]+):\s*(.+)$/.exec(hdr.value.trim()); if (m) body.headers = { [m[1].trim()]: m[2].trim() };
      } else {
        const parts = cmd.value.trim().match(/"[^"]*"|\S+/g) || [];
        body = { command: (parts[0] || '').replace(/^"|"$/g, ''), args: parts.slice(1).map((x) => x.replace(/^"|"$/g, '')) };
      }
      if (yes.disabled) return;
      yes.disabled = true;
      try { await api(`/api/connectors/${encodeURIComponent(name.value.trim())}`, { method: 'PUT', body }); d.close(); this.refresh(); }
      catch (er) { toastMsg(er.message); yes.disabled = false; }
    });
    document.body.appendChild(d);
    d.showModal();
    (s ? (kind.value === 'url' ? url : cmd) : name).focus();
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
    if (tab === 'all' || tab === 'artifacts') for (const a of arts.filter((r) => !ql || baseName(r.path).toLowerCase().includes(ql)).slice(0, q || tab === 'artifacts' ? 30 : 4)) out.push({ sec: 'Artifacts', ic: fileKind(a.path, a.mime || '').icon, label: baseName(a.path), sub: a.thread_title || '', right: agoLong(a.at), run: () => { d.close(); if (ctx.openArtifact) ctx.openArtifact(a); else ctx.go('#/c/' + a.thread_id); } });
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
    if (e.isComposing) return;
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
