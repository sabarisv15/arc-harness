// Full pages (Projects, Artifacts, Recents, Customize), the search palette and the "Recent artifacts" strip on the
// home page. Laid out as Claude's app shows them (seen live on claude.ai, 2026-11-16): a serif page title with its
// main action on the right, a row of pill tabs with tools on the right, then soft cards (Projects, Customize), a
// thumbnail grid (Artifacts) or hairline rows with the date on the right (Recents). Search is a palette over the page
// with type tabs, a Recents list and an Actions list. Written for Arcnave from what the screens show; our own code,
// logo, colours and fonts.
import { el, iconBtn, fileKind, fmtBytes, menu, debounce, toast as toastMsg } from './util.js';
import { icon } from './icons.js';
import { api } from './api.js';
import { designSystemDialog } from './dialogs.js';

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
        if (!confirm(`Delete ${name}? The file is removed from its chat's folder.`)) return;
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
      text.append(el('span', 'pg-card-name', pr.name), el('span', 'pg-card-sub', pr.description || (n ? `${n} chat${n > 1 ? 's' : ''}` : 'No chats yet')));
      if (pr.starred && !pr.archived) { const st = icon('star', { size: 13 }); st.classList.add('pg-star'); text.appendChild(st); }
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
    const skHead = el('div', 'pg-sec-row');
    const upZip = el('input'); upZip.type = 'file'; upZip.accept = '.zip,.skill,application/zip'; upZip.hidden = true;
    const addSk = el('button', 'an-btn an-btn--secondary an-btn--sm'); addSk.type = 'button'; addSk.append(icon('plus', { size: 14 }), el('span', '', 'Add skill'));
    addSk.addEventListener('click', () => menu(addSk, [
      { label: 'Upload a skill (.zip)', icon: 'upload', hint: 'A folder with a SKILL.md, zipped', onClick: () => upZip.click() },
      { label: 'Create with Arcnave', icon: 'sparkles', hint: 'Describe it; the skill-creator skill builds it', onClick: () => c.onTrySkill('skill-creator') },
    ], { align: 'end' }));
    upZip.addEventListener('change', async () => {
      const f = upZip.files[0]; upZip.value = '';
      if (!f) return;
      try { await api('/api/skills/install', { method: 'POST', raw: true, body: f, headers: { 'Content-Type': 'application/zip' } }); toastMsg(`${f.name} installed`); this.refresh(); }
      catch (e) { toastMsg('Could not install: ' + e.message); }
    });
    skHead.append(el('h2', 'pg-section', 'Skills'), addSk, upZip);
    // design systems (ha-17153992.txt:61)
    const dsHead = el('div', 'pg-sec-row');
    const addDs = el('button', 'an-btn an-btn--secondary an-btn--sm'); addDs.type = 'button'; addDs.append(icon('plus', { size: 14 }), el('span', '', 'New design system'));
    addDs.addEventListener('click', async () => { if (await designSystemDialog()) this.refresh(); });
    dsHead.append(el('h2', 'pg-section', 'Design systems'), addDs);
    const dsGrid = el('div', 'pg-grid');
    api('/api/design-systems').then((r) => {
      for (const dsr of r.design_systems || []) {
        const card = el('div', 'pg-card');
        const open = el('button', 'pg-card-open'); open.type = 'button';
        const sw = el('span', 'ds-swatch');
        for (const k of ['primary', 'accent', 'surface', 'text']) { const c = el('span'); c.style.background = (dsr.colors || {})[k] || 'transparent'; sw.appendChild(c); }
        const text = el('span', 'pg-card-text');
        text.append(el('span', 'pg-card-name', dsr.name), el('span', 'pg-card-sub', [dsr.default ? 'Default' : '', (dsr.fonts || {}).heading].filter(Boolean).join(' · ') || 'Design system'));
        open.append(sw, text);
        open.addEventListener('click', async () => { if (await designSystemDialog(dsr)) this.refresh(); });
        const del = iconBtn('trash', `Delete ${dsr.name}`, { size: 15 });
        del.addEventListener('click', async () => { if (!confirm(`Delete the design system ${dsr.name}?`)) return; await api(`/api/design-systems/${dsr.id}`, { method: 'DELETE' }); this.refresh(); });
        card.append(open, del);
        dsGrid.appendChild(card);
      }
      if (!(r.design_systems || []).length) dsGrid.appendChild(el('p', 'pg-note', 'None yet. A design system gives pages, dashboards and decks your colours and fonts.'));
    }).catch(() => {});
    body.append(el('h2', 'pg-section', 'Yours'), own, dsHead, dsGrid);   // 2026-11-28 audit: skHead goes right above the skills grid, below Workflows (bug in code: the header sat over the Workflows section)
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
            { label: 'Delete', icon: 'trash', danger: true, onClick: async () => { if (confirm(`Delete the workflow ${w.name}?`)) { await wb.deleteWorkflow(w.id); paintWf(); } } },
          ], { align: 'end' }));
          card.append(tile, text, run, more);
          wfGrid.appendChild(card);
        }
      };
      paintWf();
      body.append(wfHead, wfGrid);
    }
    const skills = el('div', 'pg-grid');
    skills.appendChild(el('p', 'pg-note', 'Loading…'));
    body.append(skHead, skills);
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
        tryBtn.disabled = s.enabled === false;
        if (s.source === 'user') text.appendChild(el('span', 'pg-badge', 'Yours'));
        card.classList.toggle('is-off', s.enabled === false);
        const sw = el('input', 'an-toggle pg-skill-sw'); sw.type = 'checkbox'; sw.checked = s.enabled !== false;
        sw.setAttribute('aria-label', `Use the ${s.name} skill`);
        sw.dataset.tip = 'On: Arcnave can use this skill. Off: it is not loaded in new chats.';
        sw.hidden = s.enabled === undefined;   // an older harness has no switch
        sw.addEventListener('change', async () => {
          try { await api(`/api/skills/${encodeURIComponent(s.name)}/enabled`, { method: 'POST', body: { enabled: sw.checked } }); card.classList.toggle('is-off', !sw.checked); tryBtn.disabled = !sw.checked; }
          catch (e) { sw.checked = !sw.checked; toastMsg(e.message); }
        });
        const more = iconBtn('more', 'Skill options', { size: 16 });
        more.addEventListener('click', () => menu(more, [
          { label: 'View files', icon: 'fileText', onClick: () => this.skillFiles(s.name) },
          ...(s.source === 'user' ? ['-', { label: 'Delete skill', icon: 'trash', danger: true, onClick: async () => {
            if (!confirm(`Delete the ${s.name} skill?`)) return;
            try { await api(`/api/skills/${encodeURIComponent(s.name)}`, { method: 'DELETE' }); this.refresh(); } catch (e) { toastMsg(e.message); }
          } }] : []),
        ], { align: 'end' }));
        card.append(tile, text, sw, tryBtn, more);
        skills.appendChild(card);
      }
    }, (e) => { if (this.name !== 'customize') return; skills.textContent = ''; skills.appendChild(el('p', 'pg-note', 'Could not load the skills: ' + e.message)); });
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
    const back = el('a', 'pg-back'); back.href = '#/projects'; back.append(icon('arrowLeft', { size: 15 }), el('span', '', 'All projects'));
    this.inner.appendChild(back);
    const more = iconBtn('more', 'Project options', { size: 18 });
    more.addEventListener('click', () => menu(more, [
      { label: 'Edit details…', icon: 'pencil', onClick: () => c.onEditProject(pid) },
      { label: pr.starred ? 'Unstar' : 'Star', icon: 'star', onClick: async () => { await api(`/api/projects/${pid}`, { method: 'PATCH', body: { starred: !pr.starred } }); c.refreshProjects(); this.refresh(); } },
      { label: pr.archived ? 'Unarchive' : 'Archive', icon: 'archive', onClick: async () => { await api(`/api/projects/${pid}`, { method: 'PATCH', body: { archived: !pr.archived } }); c.refreshProjects(); this.refresh(); } },
      '-',
      { label: 'Delete project…', icon: 'trash', danger: true, onClick: () => c.onDeleteProject(pid) },
    ], { align: 'end' }));
    const newChat = primaryBtn('New chat', () => c.onNewChatIn(pid));
    if (pr.archived) { newChat.disabled = true; newChat.title = 'Unarchive this project to start new chats in it'; }   // 2026-11-28 audit: the note says unarchive first, but the button still worked (bug in code)
    this.head(pr.name, newChat, more);
    if (pr.description) this.inner.appendChild(el('p', 'pg-desc', pr.description));
    if (pr.archived) this.inner.appendChild(el('p', 'pg-note', 'This project is archived. Unarchive it from ⋯ to start new chats in it.'));
    const cols = el('div', 'pj-cols');
    const left = el('div', 'pj-main'), right = el('aside', 'pj-side');
    cols.append(left, right);
    this.inner.appendChild(cols);
    // chats
    left.appendChild(el('h2', 'pg-section', 'Chats'));
    if (!d.chats.length) left.appendChild(el('p', 'pg-note', 'No chats yet. Start one, or move a chat here from its menu.'));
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
        const text = await c.promptText('Add text content', 'Paste notes, a syllabus or any text the chats should know.');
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
    if (!d.files.length) kn.appendChild(el('p', 'pj-card-text', 'Add files, notes or a syllabus. Every chat in the project can read them.'));
    const fl = el('ul', 'pj-files');
    for (const f of d.files.slice(0, 100)) {
      const li = el('li', 'pj-file');
      li.append(icon(fileKind(f.name, f.mime || '').icon, { size: 15 }), el('span', 'pj-file-name', f.name), el('span', 'pj-file-size', fmtBytes(f.size)));
      if (pr.managed_folder) {
        const x = iconBtn('x', `Remove ${f.name}`, { size: 13 });
        x.addEventListener('click', async () => { try { await api(`/api/projects/${pid}/files/${encodeURIComponent(f.name)}`, { method: 'DELETE' }); this.refresh(); } catch (e) { toastMsg(e.message); } });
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
        { label: 'Delete', icon: 'trash', danger: true, onClick: async () => { if (!confirm(`Delete the scheduled task ${s.name}?`)) return; try { await api(`/api/schedules/${s.id}`, { method: 'DELETE' }); this.refresh(); } catch (e) { toastMsg(e.message); } } },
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
  // address or a local program, turn it off, remove it; ha-11725091 local MCP servers) and plugins
  async connectors() {
    const add = primaryBtn('Add connector', () => this.connectorForm());
    this.head('Connectors', add);
    const body = el('div', 'pg-body');
    this.inner.appendChild(body);
    body.appendChild(el('p', 'pg-desc', 'Connectors give Arcnave tools from other apps and services through MCP. A local connector runs a program on this computer; a remote one is a web address. Each can be turned off for one chat in the + menu.'));
    const list = el('div', 'con-list');
    body.appendChild(list);
    const dirBox = el('div', 'con-dir');
    list.appendChild(el('p', 'pg-note', 'Loading…'));
    const d = await api('/api/connectors').catch((e) => ({ servers: [], error: e.message }));
    if (this.name !== 'connectors') return;
    list.textContent = '';
    if (d.error && !(d.servers || []).length) list.appendChild(el('p', 'pg-note', d.error));
    if (!(d.servers || []).length && !d.error) list.appendChild(emptyState('plug', 'No connectors yet', 'Add one with its address or the command that starts it.', primaryBtn('Add connector', () => this.connectorForm())));
    for (const s of d.servers || []) {
      const row = el('div', 'con-row');
      const t = el('div', 'con-text');
      t.append(el('strong', '', s.name), el('span', 'set-help', s.url || [s.command, ...(s.args || [])].join(' ')));
      // sign-in for remote connectors (OAuth, mcp.md:1055-1258): Sign in when the service asks, Sign out when signed in
      const auth = s.auth || {};
      let authBtn = null;
      if (s.url && (auth.needs_auth || s.status === 'needs_auth' || s.oauth)) {
        authBtn = el('button', 'an-btn an-btn--sm ' + (auth.signed_in ? 'an-btn--secondary' : 'an-btn--primary'), auth.signed_in ? 'Sign out' : 'Sign in');
        authBtn.type = 'button';
        authBtn.addEventListener('click', async () => {
          try {
            if (auth.signed_in) { await api(`/api/connectors/${encodeURIComponent(s.name)}/logout`, { method: 'POST' }); toastMsg('Signed out'); this.refresh(); return; }
            const r = await api(`/api/connectors/${encodeURIComponent(s.name)}/auth/start`, { method: 'POST' });
            window.open(r.authorize_url, '_blank', 'noopener');
            toastMsg('Finish signing in in your browser, then come back.');
            const until = Date.now() + 600000;
            const poll = async () => { if (this.name !== 'connectors' || Date.now() > until) return;
              const d2 = await api('/api/connectors').catch(() => null);
              const row = d2 && (d2.servers || []).find((x) => x.name === s.name);
              if (row && row.auth && row.auth.signed_in) { toastMsg(`${s.name}: signed in`); this.refresh(); } else setTimeout(poll, 2500); };
            setTimeout(poll, 2500);
          } catch (er) { toastMsg(er.message); }
        });
      }
      if (s.error) t.appendChild(el('span', 'con-err', s.error));
      if (auth.needs_auth || s.status === 'needs_auth') t.appendChild(el('span', 'con-err', 'Needs you to sign in'));
      else if ((s.tool_count ?? s.tools) != null) t.appendChild(el('span', 'set-help', `${s.tool_count ?? s.tools} tools${s.scope === 'project' ? ' · from a project folder' : ''}${s.status ? ' · ' + s.status : ''}`));
      const sw = el('input', 'an-toggle'); sw.type = 'checkbox'; sw.checked = s.enabled !== false;
      sw.setAttribute('aria-label', `Use ${s.name}`);
      sw.addEventListener('change', async () => { try { await api(`/api/connectors/${encodeURIComponent(s.name)}/enabled`, { method: 'POST', body: { enabled: sw.checked } }); } catch (e) { sw.checked = !sw.checked; toastMsg(e.message); } });
      const more = iconBtn('more', 'Connector options', { size: 17 });
      more.addEventListener('click', () => menu(more, [
        { label: 'Edit…', icon: 'pencil', onClick: () => this.connectorForm(s) },
        { label: 'Remove', icon: 'trash', danger: true, onClick: async () => { try { await api(`/api/connectors/${encodeURIComponent(s.name)}`, { method: 'DELETE' }); this.refresh(); } catch (e) { toastMsg(e.message); } } },
      ], { align: 'end' }));
      row.append(icon('plug', { size: 18 }), t, ...(authBtn ? [authBtn] : []), sw, more);
      list.appendChild(row);
    }
    // the directory (ha-11176164:6-29): servers named in the docs, added with one click
    const dir = await api('/api/connectors-directory').catch(() => ({ servers: [] }));
    if (this.name === 'connectors' && (dir.servers || []).length) {
      body.appendChild(el('h2', 'pg-section', 'Directory'));
      const have = new Set((d.servers || []).map((x) => x.name));
      for (const c of dir.servers) {
        const row = el('div', 'con-row');
        const t = el('div', 'con-text');
        const name = el('strong', '', c.title || c.name);
        t.append(name, el('span', 'set-help', c.description || c.url));
        if (c.interactive) t.appendChild(el('span', 'pg-badge', 'Interactive'));
        // 2026-11-28 audit: also the harness's own `added` (same address under another name; manage.rs mcp_directory)
        const added = have.has(c.name) || c.added === true;
        const add = el('button', 'an-btn an-btn--sm ' + (added ? 'an-btn--secondary' : 'an-btn--primary'), added ? 'Added' : 'Add');
        add.type = 'button'; add.disabled = added;
        add.addEventListener('click', async () => {
          try {
            await api(`/api/connectors/${encodeURIComponent(c.name)}`, { method: 'PUT', body: { url: c.url, ...(c.transport === 'sse' ? { type: 'sse' } : {}) } });
            toastMsg(c.auth === 'header' ? `${c.title || c.name} added. It needs a token: Edit and add the Authorization header.` : `${c.title || c.name} added. Press Sign in to connect it.`);
            this.refresh();
          } catch (er) { toastMsg(er.message); }
        });
        row.append(icon('plug', { size: 18 }), t, add);
        body.appendChild(row);
      }
    }
    // plugins (Claude Cowork plugins bundle skills, connectors and commands; ha-16761823:34)
    const pl = await api('/api/plugins').catch(() => ({ plugins: [] }));
    if (this.name !== 'connectors' || !(pl.plugins || []).length) return;
    body.appendChild(el('h2', 'pg-section', 'Plugins'));
    for (const p of pl.plugins) {
      const row = el('div', 'con-row');
      const t = el('div', 'con-text'); t.append(el('strong', '', p.name), el('span', 'set-help', p.description || ''));
      const sw = el('input', 'an-toggle'); sw.type = 'checkbox'; sw.checked = p.enabled !== false;
      sw.addEventListener('change', async () => { try { await api(`/api/plugins/${encodeURIComponent(p.name)}/enabled`, { method: 'POST', body: { enabled: sw.checked } }); } catch (e) { sw.checked = !sw.checked; toastMsg(e.message); } });
      row.append(icon('wrench', { size: 18 }), t, sw);
      body.appendChild(row);
    }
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
      try { await api(`/api/connectors/${encodeURIComponent(name.value.trim())}`, { method: 'PUT', body }); d.close(); this.refresh(); }
      catch (er) { toastMsg(er.message); }
    });
    document.body.appendChild(d);
    d.showModal();
    (s ? (kind.value === 'url' ? url : cmd) : name).focus();
  }

  /** A skill's files, read only (Claude: skill details and its files, ha-12512180:82-86). */
  async skillFiles(name) {
    const d = el('dialog', 'dlg dlg-wide');
    const head = el('div', 'dlg-head'); const x = iconBtn('x', 'Close', { size: 18 }); x.addEventListener('click', () => d.close());
    head.append(el('h2', 'dlg-title', name), x);
    const bodyEl = el('div', 'dlg-body sk-files');
    const list = el('ul', 'sk-list'), view = el('pre', 'sk-view');
    bodyEl.append(list, view);
    d.append(head, bodyEl);
    d.addEventListener('close', () => d.remove());
    document.body.appendChild(d); d.showModal();
    let files = [];
    try { files = (await api(`/api/skills/${encodeURIComponent(name)}/files`)).files || []; } catch (e) { view.textContent = e.message; return; }
    const show = async (f) => {
      list.querySelectorAll('button').forEach((b) => b.classList.toggle('on', b.dataset.p === f));
      try { const r = await api(`/api/skills/${encodeURIComponent(name)}/file?path=${encodeURIComponent(f)}`); view.textContent = r.text ?? r.content ?? ''; } catch (e) { view.textContent = e.message; }
    };
    for (const f of files) {
      const p = typeof f === 'string' ? f : f.path;
      const b = el('button', 'sk-file', p); b.type = 'button'; b.dataset.p = p;
      b.addEventListener('click', () => show(p));
      const li = el('li'); li.appendChild(b); list.appendChild(li);
    }
    const first = files.map((f) => (typeof f === 'string' ? f : f.path)).find((p) => /SKILL\.md$/i.test(p)) || (files[0] && (files[0].path || files[0]));
    if (first) show(first);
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
