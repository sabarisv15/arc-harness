// The pages in the sheet: Computer (sessions), Automations (scheduled tasks), Artifacts (files Arcnave made),
// Skills, and a project. Each is rebuilt from the app's data when shown or refreshed.
import { h, icon, spinner, toast, ago, baseName, fmtBytes } from './util.js';
import { menu, dialog, confirmBox, select } from './ui.js';
import { db, skillTitle, skillBlurb, skillIcon } from './state.js';
import { fileKind, isImage, short, UPLOAD_COPY } from './page.js';
import { startedAt } from './main.js';
import * as api from './api.js';

const dayLabel = (t) => {
  if (!t) return 'Earlier';
  const d = new Date(t * 1000), now = new Date();
  const days = Math.round((new Date(now.getFullYear(), now.getMonth(), now.getDate()) - new Date(d.getFullYear(), d.getMonth(), d.getDate())) / 864e5);
  return days <= 0 ? 'Today' : days === 1 ? 'Yesterday' : d.toLocaleDateString(undefined, { weekday: 'long', month: 'long', day: 'numeric' });
};
const every = (s) => s >= 86400 && s % 86400 === 0 ? `Every ${s / 86400 === 1 ? 'day' : s / 86400 + ' days'}` : s >= 3600 && s % 3600 === 0 ? `Every ${s / 3600 === 1 ? 'hour' : s / 3600 + ' hours'}` : `Every ${Math.round(s / 60)} minutes`;

export class Views {
  constructor(app) {
    this.app = app; this.kind = null; this.arg = null;
    this.tab = 'sessions'; this.picked = new Set(); this.artFilter = 'all'; this.artSort = 'new'; this.artQ = ''; this.skillQ = ''; this.files = null;
    this.el = h('section', { class: 'sheet', hidden: true });
  }

  show(kind, arg) { this.kind = kind; this.arg = arg; this.picked.clear(); this.refresh(true); }

  refresh(fresh) {
    if (this.el.hidden || !this.kind) return;
    const scroll = this.el.querySelector('.sheet-scroll'); const top = scroll && !fresh ? scroll.scrollTop : 0;
    ({ automations: () => this.automations(fresh), artifacts: () => this.artifacts(fresh), skills: () => this.skills(), p: () => this.project() })[this.kind]();
    const s2 = this.el.querySelector('.sheet-scroll'); if (s2) s2.scrollTop = top;
  }

  head(title, ...right) { return h('div', { class: 'sheet-head' }, typeof title === 'string' ? h('h1', {}, h('span', { text: title })) : title, h('span', { class: 'grow' }), ...right); }

  // ------------------------------------------------------------ sessions rows (Computer page, a project)
  sessionRows(list, { groups = true } = {}) {
    const a = this.app;
    const row = (s) => {
      const sid = s.id, busy = a.busySet.has(sid), wait = a.waiting.has(sid), sel = this.picked.has(sid);
      const el = h('div', { class: 'row' + (sel ? ' sel' : '') });
      const more = h('button', { class: 'ib sm more', type: 'button', 'aria-label': 'More' }, icon('dots', 17));
      more.addEventListener('click', () => { el.classList.add('menu-open'); menu(more, [...a.chatItems(sid), { sep: true }, { icon: 'trash', label: 'Delete', danger: true, onclick: () => a.deleteChat(sid) }], { align: 'end', onClose: () => el.classList.remove('menu-open') }); });
      const files = (s.files || []).map(String);
      el.append(
        h('button', { class: 'row-check', type: 'button', role: 'checkbox', 'aria-checked': String(sel), 'aria-label': 'Select ' + a.titleOf(sid), onclick: () => { if (sel) this.picked.delete(sid); else this.picked.add(sid); this.refresh(); } },
          wait ? icon('chat', 16) : busy ? spinner(15) : db.unread[sid] ? h('span', { class: 'dot' }) : icon('check', 16), (() => { const b = icon(sel ? 'squareCheck' : 'square', 17); b.classList.add('box'); return b; })()),
        h('button', { class: 'row-open', type: 'button', onclick: () => a.go('#/c/' + sid) }, h('span', { text: a.titleOf(sid) }), wait ? h('span', { class: 'sub', text: '›  Waiting for your response' }) : busy ? h('span', { class: 'sub', text: '›  Active' }) : null),
        files[0] ? h('button', { class: 'filechip', type: 'button', title: files[0], onclick: () => a.go('#/c/' + sid) }, icon(fileKind(files[0])[0], 14), h('span', { text: baseName(files[0]) })) : null,
        files.length > 1 ? h('span', { class: 'filechip', text: '+' + (files.length - 1) }) : null,
        h('span', { class: 'ago', text: startedAt(sid) ? ago(startedAt(sid)) : '' }), more);
      return el;
    };
    if (!groups) return list.map(row);
    const out = [], by = new Map();
    const need = list.filter((s) => a.waiting.has(s.id));
    if (need.length) by.set('Needs attention', need);
    for (const s of list.filter((x) => !a.waiting.has(x.id))) { const k = dayLabel(startedAt(s.id)); if (!by.has(k)) by.set(k, []); by.get(k).push(s); }
    for (const [label, rows] of by) {
      const key = 'grp-' + label, g = h('div', { class: 'group' + (db.closed[key] ? ' closed' : '') });
      g.append(h('button', { class: 'group-head', type: 'button', onclick: () => { db.closed[key] = !db.closed[key]; db.save('closed'); g.classList.toggle('closed'); } }, h('span', { text: label }), icon('chev', 16)), h('div', { class: 'group-body' }, rows.map(row)));
      out.push(g);
    }
    return out;
  }

  bulkBar(list) {
    const a = this.app, ids = [...this.picked];
    const all = h('button', { class: 'chip', type: 'button', 'aria-label': 'Select' }, icon(ids.length ? 'squareCheck' : 'square', 15), icon('chev', 13));
    all.addEventListener('click', () => menu(all, [
      { label: 'All', onclick: () => { list.forEach((s) => this.picked.add(s.id)); this.refresh(); } },
      { label: 'None', onclick: () => { this.picked.clear(); this.refresh(); } },
      { label: 'Read', onclick: () => { this.picked = new Set(list.filter((s) => !db.unread[s.id]).map((s) => s.id)); this.refresh(); } },
      { label: 'Unread', onclick: () => { this.picked = new Set(list.filter((s) => db.unread[s.id]).map((s) => s.id)); this.refresh(); } }]));
    if (!ids.length) return [all];
    return [all, h('span', { class: 'bulk' }, h('span', { class: 'tag', text: ids.length + ' selected' }),
      h('button', { class: 'btn sm', type: 'button', onclick: () => { ids.forEach((id) => { delete db.unread[id]; }); db.save('unread'); this.picked.clear(); a.paintSide(); this.refresh(); } }, 'Mark read'),
      h('button', { class: 'btn sm', type: 'button', onclick: () => { const un = this.tab === 'archived'; ids.forEach((id) => { if (un) delete db.archived[id]; else db.archived[id] = 1; }); db.save('archived'); this.picked.clear(); a.paintSide(); this.refresh(); } }, this.tab === 'archived' ? 'Unarchive' : 'Archive'),
      h('button', { class: 'btn sm', type: 'button', style: 'color:var(--danger)', onclick: async () => { if (!(await confirmBox({ title: 'Delete ' + ids.length + (ids.length > 1 ? ' threads?' : ' thread?'), text: 'They will be removed. Files they made stay on this computer.' }))) return; for (const id of ids) await a.deleteChat(id, true); this.picked.clear(); this.refresh(); toast('Deleted.'); } }, 'Delete'))];
  }

  // ------------------------------------------------------------ a project
  project() {
    const a = this.app, p = db.projects.find((x) => x.id === this.arg);
    if (!p) { this.el.replaceChildren(this.head('Project'), h('p', { class: 'empty-note', text: 'This project is not here.' })); return; }
    const list = p.chats.map((id) => a.sessions.find((s) => s.id === id)).filter(Boolean);
    const more = h('button', { class: 'ib', type: 'button', 'aria-label': 'Project menu', 'data-tip': 'More' }, icon('dots', 18));
    more.addEventListener('click', () => menu(more, [
      { icon: 'pin', label: p.pinned ? 'Unpin' : 'Pin', onclick: () => { p.pinned = !p.pinned; db.save('projects'); a.paintSide(); } },
      { icon: 'pen', label: 'Edit', onclick: () => a.newProject(p) }, { sep: true },
      { icon: 'trash', label: 'Delete', danger: true, onclick: () => a.deleteProject(p) }], { align: 'end' }));
    const dock = h('div', { class: 'page-dock' });
    this.el.replaceChildren(
      this.head(h('h1', {}, icon('folder', 18), h('span', { text: p.name })), more, h('button', { class: 'btn', type: 'button', onclick: () => a.newProject(p) }, icon('pen', 15), 'Edit')),
      h('div', { class: 'sheet-scroll rows' }, h('div', { class: 'wrap', style: 'padding-bottom:6px' },
        h('p', { class: 'lead', text: p.desc || 'No description yet. Add one with Edit: it is given to Arcnave at the start of every chat in this project.' }),
        h('h3', { text: list.length ? 'Threads' : 'No threads in this project yet' }), h('p', { text: list.length ? '' : 'Ask below to start one, or add a thread from its menu.' })),
      ...this.sessionRows(list, { groups: false })), dock);
    a.composer.setPlace('project', { projectId: p.id, name: p.name }); dock.append(a.composer.el);
  }

  // ------------------------------------------------------------ automations: tasks the harness runs on a schedule
  async automations(fresh) {
    const a = this.app;
    const body = h('div', { class: 'sheet-scroll' });
    this.el.replaceChildren(this.head('Automations', h('button', { class: 'btn dark', type: 'button', onclick: () => this.newAutomation() }, icon('plus', 16), 'Create')), body);
    const ideas = [
      ['books', 'Daily revision quiz', 'Every day: make a 10-question quiz from the notes in my library and save it as quiz.md', 86400],
      ['note', 'Weekly summary', 'Every week: summarise the files changed in this workspace and save summary.md', 604800],
      ['clock', 'Reminder note', 'Once: write a short checklist for tomorrow and save it as checklist.md', 0]];
    const hero = h('div', { class: 'hero' }, h('div', { class: 'hero-icons' }, h('i', {}, icon('clock', 20)), h('i', {}, icon('list', 20)), h('i', {}, icon('calendar', 20))),
      h('h2', { text: 'Let Arcnave do it on a schedule' }), h('p', { text: 'Run a task on a schedule. Arcnave works on it by itself and keeps the result in a new chat.' }),
      h('button', { class: 'btn dark', type: 'button', onclick: () => this.newAutomation() }, icon('plus', 16), 'Create'));
    const suggest = h('div', { class: 'wrap', style: 'max-width:820px' }, h('h3', { text: 'Suggested for you' }), h('p', { text: 'A start you can change before saving.' }),
      h('div', { class: 'cards' }, ideas.map(([ic, t, d, ev]) => h('button', { class: 'pcard dashed', type: 'button', onclick: () => this.newAutomation(d.replace(/^[^:]+: /, ''), ev) }, icon(ic, 18), h('b', { style: 'margin-top:8px', text: t }), h('p', { text: d })))));
    body.append(hero, suggest);
    let jobs = [];
    try { jobs = (await api.get('/tasks')).jobs || []; } catch (e) { body.prepend(h('p', { class: 'ans-note bad', style: 'margin:14px', text: 'The task list could not be read: ' + e.message })); return; }
    if (this.kind !== 'automations') return;
    jobs = jobs.filter((j) => j.kind === 'agent_task');
    if (!jobs.length) return;
    const names = db.prefs.jobNames || {};
    const rows = jobs.map((j) => {
      const live = j.status === 'pending' || j.status === 'running';
      const st = h('span', { class: 'tag ' + (j.status === 'done' ? 'ok' : j.status === 'failed' ? 'bad' : ''), text: j.status });
      return h('div', { class: 'row' }, icon('calendar', 17),
        h('div', { class: 'row-open' }, h('span', { text: names[j.series || j.id] || names[j.id] || 'Scheduled task' }),
          h('span', { class: 'sub', text: (Number(j.every_s) ? every(Number(j.every_s)) : 'Once') + (j.run_at && live ? ' · next ' + new Date(Number(j.run_at) * 1000).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' }) : '') + (j.error ? ' · ' + short(j.error, 80) : '') })),
        st, live ? h('button', { class: 'btn sm', type: 'button', onclick: async () => { try { await api.send('POST', '/tasks/' + encodeURIComponent(j.id) + '/cancel'); toast('Cancelled.'); this.refresh(); } catch (e) { toast('Could not cancel: ' + e.message); } } }, 'Cancel') : null);
    });
    hero.remove(); suggest.remove();
    body.append(h('div', { class: 'filters' }, h('span', { class: 'tag', text: jobs.length + (jobs.length > 1 ? ' tasks' : ' task') }), h('span', { class: 'grow' }),
      h('button', { class: 'ib round', type: 'button', 'aria-label': 'Refresh', 'data-tip': 'Refresh', onclick: () => this.refresh() }, icon('reply', 16))), h('div', { class: 'rows' }, rows), suggest);
    void fresh; void a;
  }

  newAutomation(text = '', everyS = 86400) {
    const task = h('textarea', { class: 'field', placeholder: 'What should Arcnave do? e.g. “Make a 10-question quiz from my notes and save it as quiz.md”' }); task.value = text;
    const name = h('input', { class: 'field', type: 'text', placeholder: 'Name', maxlength: '60', value: text ? short(text, 40) : '' });
    let rep = everyS ? String(everyS) : '0';
    const when = h('input', { class: 'field', type: 'datetime-local' });
    const t0 = new Date(Date.now() + 5 * 60000 - new Date().getTimezoneOffset() * 60000); when.value = t0.toISOString().slice(0, 16);
    const sel = select(rep, [['0', 'Once'], ['3600', 'Every hour'], ['21600', 'Every 6 hours'], ['86400', 'Every day'], ['604800', 'Every week']], (v) => { rep = v; });
    const save = async () => {
      const t = task.value.trim(); if (!t) { task.focus(); return; }
      const at = new Date(when.value).getTime() / 1000;
      const body = { kind: 'agent_task', payload: { task: t, workspace: 'auto-' + Date.now().toString(36) }, run_at: Number.isFinite(at) ? at : null, every_s: Number(rep) || null };
      try {
        const r = await api.send('POST', '/tasks', body);
        const names = db.prefs.jobNames || {}; names[r.id] = name.value.trim() || short(t, 40); db.pref('jobNames', names);
        d.close(); toast('Automation created.'); this.refresh(true);
      } catch (e) { toast('Could not create it: ' + e.message); }
    };
    const d = dialog({ title: 'Create an automation',
      body: [h('p', { class: 'dlg-text', text: 'Nobody is watching when it runs, so an action that needs your OK is refused instead of waiting. It works in its own folder and keeps its result in a session named job-…' }),
        h('label', { class: 'field-label', text: 'Name' }), name, h('label', { class: 'field-label', text: 'What should it do?' }), task,
        h('label', { class: 'field-label', text: 'First run' }), when, h('div', { class: 'set-row' }, h('div', {}, h('b', { text: 'Repeat' }), h('small', { text: 'How often it runs after the first time' })), sel)],
      foot: [h('button', { class: 'btn ghost', type: 'button', onclick: () => d.close() }, 'Cancel'), h('button', { class: 'btn dark', type: 'button', onclick: save }, 'Create')] });
  }

  // ------------------------------------------------------------ artifacts: every file Arcnave made, across chats
  async artifacts(fresh) {
    const a = this.app;
    const view = db.prefs.artView;
    const body = h('div', { class: 'sheet-scroll' });
    const find = h('input', { class: 'field', type: 'search', placeholder: 'Search artifacts', 'aria-label': 'Search artifacts', style: 'width:240px;height:36px', hidden: !this.artQ, value: this.artQ });
    find.addEventListener('input', () => { this.artQ = find.value; draw(); });
    const vb = (id, ic, label) => h('button', { class: 'ib boxed' + (view === id ? ' on' : ''), type: 'button', 'aria-label': label, 'data-tip': label, onclick: () => { db.pref('artView', id); this.refresh(); } }, icon(ic, 16));
    const chip = (id, label) => h('button', { class: 'chip' + (this.artFilter === id ? ' on' : ''), type: 'button', onclick: () => { this.artFilter = id; this.refresh(); } }, label);
    const sb = h('button', { class: 'ib round', type: 'button', 'aria-label': 'Sort', 'data-tip': 'Sort' }, icon('filter', 16));
    sb.addEventListener('click', () => menu(sb, [['new', 'Newest first'], ['old', 'Oldest first'], ['name', 'Name'], ['size', 'Largest first']].map(([id, l]) => ({ label: l, checked: this.artSort === id, onclick: () => { this.artSort = id; this.refresh(); } })), { align: 'end' }));
    this.el.replaceChildren(
      this.head(h('h1', {}, h('span', { text: 'Artifacts' }), h('span', { class: 'sub', style: 'font-weight:400', text: 'Files Arcnave creates for you' })), find,
        h('button', { class: 'ib boxed', type: 'button', 'aria-label': 'Search artifacts', 'data-tip': 'Search', onclick: () => { find.hidden = !find.hidden; if (!find.hidden) find.focus(); else { find.value = ''; this.artQ = ''; draw(); } } }, icon('search', 16)),
        vb('grid', 'grid', 'Grid'), vb('list', 'rows', 'List')),
      h('div', { class: 'filters' }, chip('all', 'All'), chip('Document', 'Documents'), chip('Image', 'Images'), chip('App', 'Apps'), chip('Spreadsheet', 'Spreadsheets'), chip('Presentation', 'Presentations'), chip('Code', 'Code'), h('span', { class: 'grow' }), sb), body);
    const open = async (f) => {
      if (isImage(f.path)) {
        const imgs = shown.filter((x) => isImage(x.path));
        a.lightbox(imgs.map((x) => ({ src: api.fileUrl(x.sid, x.path), name: baseName(x.path), dl: api.fileUrl(x.sid, x.path, true) })), imgs.indexOf(f));
      } else {
        a.sid = f.sid; a.show('page');
        history.replaceState(null, '', '#/c/' + f.sid);
        await a.page.open(f.sid);
        if (a.page.sid === f.sid) a.page.openFile(f);
      }
    };
    let shown = [];
    const draw = () => {
      const q = this.artQ.trim().toLowerCase();
      shown = (this.files || []).filter((f) => (this.artFilter === 'all' || fileKind(f.path)[1] === this.artFilter) && (!q || f.path.toLowerCase().includes(q)));
      shown.sort(this.artSort === 'name' ? (x, y) => baseName(x.path).localeCompare(baseName(y.path)) : this.artSort === 'size' ? (x, y) => y.size - x.size : this.artSort === 'old' ? (x, y) => x.mtime - y.mtime : (x, y) => y.mtime - x.mtime);
      if (!this.files) { body.replaceChildren(h('p', { class: 'empty-note' }, spinner(20))); return; }
      if (!shown.length) { body.replaceChildren(h('p', { class: 'empty-note', text: this.files.length ? 'Nothing matches.' : 'No artifacts yet. Files Arcnave writes in a chat appear here.' })); return; }
      const by = new Map();
      for (const f of shown) { const k = this.artSort === 'new' || this.artSort === 'old' ? new Date(f.mtime * 1000).toLocaleDateString(undefined, { month: 'long', year: 'numeric' }) : 'All files'; if (!by.has(k)) by.set(k, []); by.get(k).push(f); }
      const out = [];
      for (const [label, fs] of by) {
        const g = h('div', { class: 'group' });
        g.append(h('button', { class: 'group-head', type: 'button', onclick: () => g.classList.toggle('closed') }, h('span', { text: label }), icon('chev', 16)),
          h('div', { class: 'group-body' }, view === 'grid'
            ? h('div', { class: 'grid' }, fs.map((f) => h('button', { class: 'tile', type: 'button', title: f.path + ' · ' + a.titleOf(f.sid), onclick: () => open(f) },
              h('div', { class: 'tile-pic' }, isImage(f.path) ? h('img', { src: api.fileUrl(f.sid, f.path), alt: '', loading: 'lazy' }) : icon(fileKind(f.path)[0], 30)),
              h('div', { class: 'tile-name' }, icon(fileKind(f.path)[0], 16), h('span', { text: baseName(f.path) })))))
            : fs.map((f) => h('button', { class: 'lrow', type: 'button', title: a.titleOf(f.sid), onclick: () => open(f) }, icon(fileKind(f.path)[0], 16), h('span', { class: 'kind', text: fileKind(f.path)[1] }), h('span', { text: baseName(f.path) }), h('span', { class: 'ago', text: fmtBytes(f.size) + ' · ' + ago(f.mtime) })))));
        out.push(g);
      }
      body.replaceChildren(...out);
    };
    draw();
    if (this.files && !fresh) return;
    const withFiles = a.sessions.filter((s) => (s.files || []).length).slice(0, 40);
    const all = [];
    await Promise.all(withFiles.map(async (s) => { try { const d = await api.get('/files?workspace=' + encodeURIComponent(s.id)); for (const f of d.files || []) if (!UPLOAD_COPY.test(f.path)) all.push({ ...f, sid: s.id }); } catch (e) { /* a chat without a folder */ } }));
    this.files = all;
    if (this.kind === 'artifacts') draw();
  }

  // ------------------------------------------------------------ skills
  skills() {
    const a = this.app, names = (a.health && a.health.skills) || [];
    if (this.arg) return this.skillDetail(this.arg, names);
    const grid = h('div', { class: 'cards' });
    const draw = () => {
      const q = this.skillQ.trim().toLowerCase();
      const shown = names.filter((n) => !q || (n + ' ' + skillTitle(n) + ' ' + skillBlurb(n)).toLowerCase().includes(q));
      grid.replaceChildren(...(shown.length ? shown.map((n) => {
        const on = a.composer.skills.has(n);
        const card = h('div', { class: 'pcard', role: 'button', tabindex: '0', onclick: (e) => { if (!e.target.closest('.ib')) a.go('#/skills/' + encodeURIComponent(n)); } },
          h('i', {}, icon(skillIcon(n), 18)), h('b', { text: skillTitle(n) }), h('p', { text: skillBlurb(n) }), h('small', { text: on ? 'In use for your next message' : '/' + n }),
          h('button', { class: 'ib sm' + (on ? ' icog' : ''), type: 'button', 'aria-label': (on ? 'Stop using ' : 'Use ') + n, 'data-tip': on ? 'Remove from next message' : 'Use in next message', onclick: () => { a.composer.toggleSkill(n); draw(); } }, icon(on ? 'check' : 'plus', 16)));
        card.addEventListener('keydown', (e) => { if (e.key === 'Enter') a.go('#/skills/' + encodeURIComponent(n)); });
        return card;
      }) : [!a.healthChecked ? h('p', { class: 'empty-note' }, spinner(20)) : h('p', { class: 'empty-note', text: names.length ? 'No skill matches.' : a.health ? 'No skills are installed.' : 'The harness is not answering, so the skills cannot be listed.' })]));
    };
    const find = h('input', { class: 'field', type: 'search', placeholder: 'Search skills', 'aria-label': 'Search skills', value: this.skillQ });
    find.addEventListener('input', () => { this.skillQ = find.value; draw(); });
    this.el.replaceChildren(h('div', { class: 'sheet-scroll' }, h('div', { class: 'wrap' },
      h('div', { class: 'proj-head' }, h('div', { class: 'grow' }, h('h2', { text: 'Skills' }), h('p', { class: 'lead', text: 'Ready-made ways of working that Arcnave can use' })),
        h('span', { class: 'tag', style: 'margin-top:8px', text: a.healthChecked ? names.length + ' installed' : 'Loading' })),
      h('div', { class: 'search-field' }, icon('search', 17), find),
      h('h3', { text: 'Installed' }), h('p', { text: 'These came with Arcnave and work offline.' }), grid)));
    draw();
  }

  skillDetail(name, names) {
    const a = this.app, has = names.includes(name), on = a.composer.skills.has(name);
    this.el.replaceChildren(h('div', { class: 'sheet-scroll' }, h('div', { class: 'wrap' },
      h('div', { class: 'crumbs' }, h('button', { type: 'button', onclick: () => a.go('#/skills') }, 'Skills'), icon('chevR', 14), h('b', { text: name })),
      h('div', { class: 'detail-icon' }, icon(skillIcon(name), 28)),
      h('div', { class: 'proj-head' }, h('div', { class: 'grow' }, h('h2', { text: skillTitle(name) }), h('p', { class: 'lead', text: has ? skillBlurb(name) : 'This skill is not installed.' }), h('span', { class: 'tag', text: has ? 'Installed · works offline' : 'Not installed' })),
        has ? h('button', { class: 'btn dark', type: 'button', onclick: () => { if (!on) a.composer.toggleSkill(name); a.go('#/'); } }, icon('plus', 16), 'Use in a new chat') : null,
        has ? h('button', { class: 'btn', type: 'button', onclick: () => { a.composer.toggleSkill(name); this.refresh(); } }, on ? 'Remove from next message' : 'Add to next message') : null),
      h('h3', { text: 'Overview' }), h('div', { class: 'set-rule' }),
      h('p', { text: 'A skill is a set of instructions and helper files. Arcnave picks one up by itself when a task needs it; add it to a message to use it for sure.' }),
      h('p', { text: 'You can also call it in a message by typing /' + name + ' at the start.' }))));
  }
}
