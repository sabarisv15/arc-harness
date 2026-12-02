// The composer: one element that moves between the home page, a thread's dock and a project page. Text, attachments,
// Web, thinking level, and a short + menu (files, a folder to work in, skills, a project).
import { h, icon, toast, fmtBytes, baseName } from './util.js';
import { menu } from './ui.js';
import { db, EFFORTS, effortName, skillTitle, skillIcon, MODEL_NAME } from './state.js';
import * as api from './api.js';

const MAX_FILES = 12, MAX_MB = 100;
const EFFORT_NOTE = { light: 'Quick answers', standard: 'Balanced', high: 'More steps and checking', ultra: 'Longest, for hard work' };

export class Composer {
  constructor(app) {
    this.app = app;
    this.web = db.prefs.web; this.effort = db.prefs.effort;
    this.folder = null; this.skills = new Set(); this.project = null; this.atts = []; this.place = 'home'; this.ctx = {}; this.busy = false;

    this.chips = h('div', { class: 'cmp-chips', hidden: true });
    this.input = h('textarea', { class: 'cmp-input', rows: '1', 'aria-label': 'Message', enterkeyhint: 'send' });
    this.file = h('input', { type: 'file', multiple: true, hidden: true });
    this.file.addEventListener('change', () => { this.addFiles([...this.file.files]); this.file.value = ''; });
    this.plus = h('button', { class: 'ib round', type: 'button', 'aria-label': 'Add', 'data-tip': 'Add files, a folder or a skill', onclick: () => this.plusMenu() }, icon('plus', 19));
    this.webBtn = h('button', { class: 'pill web', type: 'button', onclick: () => { this.web = !this.web; db.pref('web', this.web); this.paint(); this.input.focus(); } });
    this.modelBtn = h('button', { class: 'pill', type: 'button', onclick: () => this.modelMenu() });
    this.sendBtn = h('button', { class: 'send', type: 'submit', 'aria-label': 'Send' }, icon('up', 19));
    this.row = h('div', { class: 'cmp-row' }, this.plus, this.webBtn, h('span', { class: 'grow' }), this.modelBtn, this.file, this.sendBtn);
    this.box = h('form', { class: 'cmp-box', 'aria-label': 'Message' }, this.chips, this.input, this.row);
    this.el = h('div', { class: 'cmp' }, this.box);

    this.input.addEventListener('input', () => { this.grow(); this.paintSend(); });
    this.input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && !e.shiftKey && !e.isComposing && e.keyCode !== 229) {
        if (matchMedia('(pointer: coarse)').matches && !e.ctrlKey && !e.metaKey) return;
        e.preventDefault(); this.submit();
      } else if (e.key === 'Escape' && this.busy && !this.input.value) { e.preventDefault(); this.app.page.stop(); }
    });
    this.input.addEventListener('paste', (e) => {
      if (e.clipboardData?.getData('text/plain')) return;
      const fs = [...(e.clipboardData?.files || [])];
      if (fs.length) { e.preventDefault(); this.addFiles(fs); }
    });
    this.box.addEventListener('submit', (e) => { e.preventDefault(); if (this.sendBtn.classList.contains('stop')) this.app.page.stop(); else this.submit(); });
    // files dropped on the composer are attached
    this.el.addEventListener('dragover', (e) => { if ([...(e.dataTransfer?.types || [])].includes('Files')) { e.preventDefault(); this.el.classList.add('drop'); } });
    this.el.addEventListener('dragleave', () => this.el.classList.remove('drop'));
    this.el.addEventListener('drop', (e) => { this.el.classList.remove('drop'); const fs = [...(e.dataTransfer?.files || [])]; if (fs.length) { e.preventDefault(); this.addFiles(fs); } });
    addEventListener('arcnave:ask', (e) => {
      const t = String(e.detail || '').trim();
      if (!t) return;
      if (this.input.value.trim()) this.setText(this.input.value.trimEnd() + '\n' + t);
      else this.setText(t);
    });
    this.paint();
  }

  // ------------------------------------------------------------ where it is and what it shows
  /** place: 'home' | 'thread' | 'project'. ctx: {sid, name, projectId}. */
  setPlace(place, ctx = {}) {
    this.place = place; this.ctx = ctx;
    if (place === 'thread') {
      this.folder = db.folders[ctx.sid] || null;
      const p = db.projectOf(ctx.sid); this.project = p ? p.id : null;
    } else if (place === 'project') { this.project = ctx.projectId; this.folder = null; }
    else { this.project = null; this.folder = null; this.atts = this.atts.filter((a) => a.fresh); }
    this.paint();
  }

  setBusy(b) { this.busy = b; this.paintSend(); this.paintPlaceholder(); }
  setText(t) { this.input.value = t; this.grow(); this.paintSend(); this.input.focus(); }
  focus() { this.input.focus({ preventScroll: true }); }
  grow() { this.input.style.height = 'auto'; this.input.style.height = Math.min(this.input.scrollHeight, 266) + 'px'; }

  paint() {
    this.webBtn.classList.toggle('on', this.web);
    this.webBtn.replaceChildren(icon('globe', 17), h('b', { text: 'Web' }));
    this.webBtn.setAttribute('aria-pressed', String(this.web));
    this.webBtn.setAttribute('aria-label', this.web ? 'Web is on' : 'Web is off');
    this.webBtn.setAttribute('data-tip', this.web ? 'Web is on|Arcnave may search the internet for this message' : 'Web is off|Arcnave answers from your books and files only');
    this.modelBtn.replaceChildren(h('b', { text: MODEL_NAME }), h('i', { text: effortName(this.effort) }), icon('chev', 15));
    this.modelBtn.setAttribute('aria-label', 'Model ' + MODEL_NAME + ', thinking ' + effortName(this.effort));
    this.paintChips(); this.paintPlaceholder(); this.paintSend();
  }

  paintPlaceholder() {
    this.input.placeholder = this.place === 'thread' ? (this.busy ? 'Add to what it is doing…' : 'Ask a follow-up')
      : this.place === 'project' ? 'Ask in ' + (this.ctx.name || 'this project') : 'Ask anything';
  }

  paintSend() {
    const has = this.input.value.trim().length > 0 || this.atts.some((a) => a.state === 'ready');
    const uploading = this.atts.some((a) => a.state === 'busy');
    const stop = this.busy && !has;
    this.sendBtn.classList.toggle('stop', stop);
    this.sendBtn.replaceChildren(stop ? icon('stop', 13) : icon('up', 19));
    this.sendBtn.setAttribute('aria-label', stop ? 'Stop' : 'Send');
    this.sendBtn.setAttribute('data-tip', stop ? 'Stop|Esc' : 'Send|Enter');
    this.sendBtn.disabled = !stop && (!has || uploading);
  }

  paintChips() {
    const chip = (ic, text, title, onx, state) => h('span', { class: 'att', 'data-state': state || '', title: title || text }, icon(ic, 15), h('span', { text }),
      h('button', { class: 'ib', type: 'button', 'aria-label': 'Remove ' + text, onclick: onx }, icon('x', 13)));
    const out = this.atts.map((a) => chip(a.state === 'bad' ? 'x' : a.state === 'busy' ? 'loader' : 'clip',
      a.state === 'busy' ? `Reading ${a.name}…` : a.state === 'bad' ? `${a.name}: ${a.error}` : `${a.name} · ${a.pages ? a.pages + (a.pages > 1 ? ' pages' : ' page') : fmtBytes(a.size)}`,
      a.name, () => { this.atts = this.atts.filter((x) => x !== a); this.paintChips(); this.paintSend(); }, a.state));
    if (this.folder) out.push(chip('folder', this.folder.name, 'Working in ' + this.folder.path, () => this.setFolder(null)));
    for (const s of this.skills) out.push(chip(skillIcon(s), skillTitle(s), 'Skill: ' + s, () => { this.skills.delete(s); this.paint(); this.app.page.paintRail(); }));
    const p = db.projects.find((x) => x.id === this.project);
    if (p && this.place === 'home') out.push(chip('project', p.name, 'Project: ' + p.name, () => { this.project = null; this.paint(); }));
    this.chips.hidden = !out.length;
    this.chips.replaceChildren(...out);
  }

  // ------------------------------------------------------------ attachments
  addFiles(files) {
    const sid = this.app.uploadSid();
    for (const f of files) {
      if (this.atts.length >= MAX_FILES) { toast(`Up to ${MAX_FILES} files per message.`); break; }
      if (f.size > MAX_MB * 1024 * 1024) { toast(`${f.name} is larger than ${MAX_MB} MB.`); continue; }
      if (!f.size) { toast(`${f.name} is empty.`); continue; }
      const a = { name: f.name, size: f.size, state: 'busy', hash: null, fresh: true };
      this.atts.push(a);
      api.upload(f, sid).then((m) => { a.state = 'ready'; a.hash = m.hash; a.pages = m.pages; }, (e) => { a.state = 'bad'; a.error = e.message; })
        .finally(() => { this.paintChips(); this.paintSend(); });
    }
    this.paintChips(); this.paintSend(); this.focus();
  }

  submit() {
    if (this.atts.some((a) => a.state === 'busy')) return;
    const ready = this.atts.filter((a) => a.state === 'ready');
    let text = this.input.value.trim();
    if (!text && !ready.length) return;
    if (!text) text = ready.length === 1 ? 'Please look at the attached file.' : 'Please look at the attached files.';
    const ok = this.app.send({ text, atts: ready, sid: this.place === 'thread' ? this.ctx.sid : null });
    if (ok === false) return;
    this.input.value = ''; this.atts = []; this.grow(); this.paintChips(); this.paintSend();
  }

  // ------------------------------------------------------------ the + menu: four plain rows
  plusMenu() {
    const names = this.app.health?.skills || [];
    menu(this.plus, [
      { icon: 'clip', label: 'Add photos and files', onclick: () => this.file.click() },
      { icon: 'folder', label: this.folder ? 'Change folder' : 'Work in a folder', sub: this.folder ? this.folder.path : null, onclick: () => this.pickFolder() },
      { icon: 'plug', label: 'Skills', right: this.skills.size ? String(this.skills.size) : '', subWidth: 250,
        submenu: () => (names.length ? names.map((s) => ({ icon: skillIcon(s), label: skillTitle(s), switch: this.skills.has(s), onclick: () => this.toggleSkill(s) })) : [{ label: 'No skills are installed', disabled: true }]) },
      this.place !== 'project' ? { icon: 'project', label: 'Project', subWidth: 250,
        submenu: () => [...db.projects.map((p) => ({ label: p.name, checked: this.project === p.id, onclick: () => this.setProject(this.project === p.id ? null : p.id) })),
          db.projects.length ? { sep: true } : null,
          { icon: 'plus', label: 'New project', onclick: async () => { const p = await this.app.newProject(); if (p) this.setProject(p.id); } }] } : null,
    ], { side: 'above', width: 250 });
  }

  setProject(id) { this.project = id; if (this.place === 'thread' && this.ctx.sid) this.app.setProject(this.ctx.sid, id); this.paint(); }
  toggleSkill(s) { if (this.skills.has(s)) this.skills.delete(s); else this.skills.add(s); this.paint(); this.app.page.paintRail(); }

  /** The skills list as a small menu (used from the thread's right rail). */
  skillMenu(anchor) {
    const names = this.app.health?.skills || [];
    menu(anchor, names.length ? names.map((s) => ({ icon: skillIcon(s), label: skillTitle(s), switch: this.skills.has(s), onclick: () => this.toggleSkill(s) })) : [{ label: 'No skills are installed', disabled: true }], { width: 260 });
  }

  // ------------------------------------------------------------ folder, thinking
  async pickFolder() {
    let f = null;
    if (window.arcnaveDesktop && window.arcnaveDesktop.pickFolder) { try { f = await window.arcnaveDesktop.pickFolder(); } catch (e) { f = null; } }
    else { const { promptText } = await import('./ui.js'); const p = await promptText({ title: 'Work in a folder', label: 'Full path of a folder on this computer', placeholder: 'D:\\my-project', ok: 'Use folder' }); if (p) f = { path: p, name: baseName(p) || p }; }
    if (!f || !f.path) return;
    this.setFolder({ path: f.path, name: f.name || baseName(f.path) });
  }

  setFolder(f) {
    this.folder = f;
    if (f && !db.folderList.some((x) => x.path === f.path)) { db.folderList.unshift(f); db.folderList = db.folderList.slice(0, 8); db.save('folderList'); }
    if (this.place === 'thread' && this.ctx.sid) { if (f) db.folders[this.ctx.sid] = f; else delete db.folders[this.ctx.sid]; db.save('folders'); this.app.page.paintRail(); }
    this.paint();
  }

  modelMenu() {
    const hl = this.app.health;
    menu(this.modelBtn, [
      { icon: 'spark', label: MODEL_NAME, sub: hl ? (hl.ok ? 'Ready' : 'Not answering right now') : 'Checking…' },
      { sep: true }, { head: 'Thinking' },
      ...EFFORTS.map(([v, l]) => ({ label: l, sub: EFFORT_NOTE[v], checked: this.effort === v, onclick: () => { this.effort = v; db.pref('effort', v); this.paint(); } })),
    ], { align: 'end', side: 'above', width: 250 });
  }
}
