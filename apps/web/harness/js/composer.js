// The message box (Perplexity-style): auto-growing text, file attachments (picker, paste, drag and drop) with upload
// progress, the mode switch (Quick / Think / Deep as one segmented control), the working folder (desktop app), the Web
// toggle (internet for the agent, per message), and Send / Stop.
import { el, iconBtn, fileTile, fmtBytes, menu, closeMenu, store, toast, attCard } from './util.js';
import { icon } from './icons.js';
import { upload } from './api.js';
import { desktop, folders, folderName, pickFolder } from './desktop.js';

export const MODES = {
  quick: { label: 'Quick', icon: 'zap', hint: 'Fast answer. No plan, no thinking.' },
  think: { label: 'Think', icon: 'brain', hint: 'Thinks and plans, uses tools. Best for most tasks.' },
  deep: { label: 'Deep', icon: 'telescope', hint: 'Most effort, for hard or long tasks. Slower.' },
};
const MAX_FILES = 20, MAX_MB = 25;
const ACCEPT = '.pdf,.png,.jpg,.jpeg,.webp,.gif,.docx,.pptx,.xlsx,.txt,.md,.csv,.json,.jsonl,.py,image/*,application/pdf';

export class Composer {
  constructor({ onSubmit, onStop, onFolder }) {
    this.onSubmit = onSubmit; this.onStop = onStop; this.onFolder = onFolder || (() => {});
    this.folder = null; this.folderLocked = false;
    this.mode = 'think';                              // owner 2026-11-01: Agent only (no Quick, no Deep)
    this.web = true;                                  // owner 2026-11-01: Web always on (no toggle)
    this.atts = [];
    this.busy = false;

    this.el = el('form', 'composer');
    this.el.setAttribute('aria-label', 'Message');
    this.card = el('div', 'composer-card');
    this.attRow = el('div', 'c-atts'); this.attRow.hidden = true;
    this.input = el('textarea', 'c-input');
    this.input.rows = 1;
    this.input.id = 'composer-input';
    this.input.setAttribute('aria-label', 'Message Arcnave');
    this.input.setAttribute('enterkeyhint', 'send');
    this.input.spellcheck = true;

    const bar = el('div', 'c-bar');
    const left = el('div', 'c-left');
    // Perplexity: two top modes [Search | Computer] and an effort chip for Computer. Arcnave: [Quick | Agent], and the
    // effort chip (Think / Deep) on the right while Agent is on. The modes sent to the harness stay quick / think / deep.
    this.modeSeg = el('div', 'c-seg');
    this.modeSeg.setAttribute('role', 'radiogroup'); this.modeSeg.setAttribute('aria-label', 'Mode');
    this.modeBtns = {};
    for (const [k, ic, label, tip] of [['quick', 'zap', 'Quick', 'Quick · a fast answer, no plan, no tools'],
      ['agent', 'agent', 'Agent', 'Agent · plans, uses tools and works on your files']]) {
      const b = el('button', 'c-seg-btn'); b.type = 'button';
      b.setAttribute('role', 'radio');
      b.dataset.tip = tip;
      b.append(icon(ic, { size: 16 }), el('span', 'c-seg-label', label));
      b.addEventListener('click', () => { this.setMode(k === 'quick' ? 'quick' : store.get('effort', 'think')); this.focus(); });
      b.addEventListener('keydown', (e) => {
        if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') return;
        e.preventDefault(); this.setMode(this.mode === 'quick' ? store.get('effort', 'think') : 'quick'); this.modeBtns[this.kind()].focus();
      });
      this.modeBtns[k] = b;
      this.modeSeg.appendChild(b);
    }
    this.effortBtn = el('button', 'c-effort'); this.effortBtn.type = 'button';
    this.effortBtn.setAttribute('aria-haspopup', 'menu');
    // one mode chip on the right (Claude desktop: the model picker beside Send) replaces the Quick/Agent switch, the
    // effort chip and the Web button (owner 2026-11-01: "composer neat ah irukanum")
    this.effortBtn.addEventListener('click', () => this.focus());
    if (false) this.effortBtn.addEventListener('click', () => menu(this.effortBtn, [
      { label: 'Quick', hint: MODES.quick.hint, icon: 'zap', checked: this.mode === 'quick', onClick: () => { this.setMode('quick'); this.focus(); } },
      { label: 'Agent', hint: 'Plans, uses tools and works on your files.', icon: 'agent', checked: this.mode === 'think', onClick: () => { this.setMode('think'); this.focus(); } },
      { label: 'Agent · Deep', hint: MODES.deep.hint, icon: 'telescope', checked: this.mode === 'deep', onClick: () => { this.setMode('deep'); this.focus(); } },
    ], { align: 'end', cls: 'menu-modes' }));
    // the working folder sits in a tray under the box on the new-chat page (Perplexity: "Work in a project")
    this.folderBtn = el('button', 'c-folder'); this.folderBtn.type = 'button';
    this.folderBtn.addEventListener('click', () => this.openFolders());
    this.tray = el('div', 'c-tray');
    this.tray.appendChild(this.folderBtn);
    this.attachBtn = iconBtn('plus', 'Add files', { size: 20, cls: 'ib c-tool' });
    // in a chat the folder shows as a grey pill in the box (Perplexity: the project pill next to Computer)
    this.folderPill = el('span', 'c-folder-pill'); this.folderPill.hidden = true;
    this.modeSeg.hidden = true;
    left.append(this.attachBtn, this.modeSeg, this.folderPill);

    const right = el('div', 'c-right');
    this.hint = el('span', 'c-hint');
    this.webBtn = el('button', 'ib c-tool c-web'); this.webBtn.type = 'button'; this.webBtn.hidden = true;
    this.webBtn.addEventListener('click', () => { this.web = !this.web; store.set('web', this.web); this.renderWeb(); this.focus(); });
    this.file = el('input'); this.file.type = 'file'; this.file.multiple = true; this.file.accept = ACCEPT; this.file.hidden = true;
    this.attachBtn.addEventListener('click', () => this.togglePlus());
    this.file.addEventListener('change', () => { this.addFiles([...this.file.files]); this.file.value = ''; });
    this.send = el('button', 'c-send'); this.send.type = 'submit';
    this.send.setAttribute('aria-label', 'Send'); this.send.dataset.tip = 'Send (Enter)';
    this.send.appendChild(icon('arrowUp', { size: 18 }));
    this.stop = el('button', 'c-send c-stop'); this.stop.type = 'button';
    this.stop.setAttribute('aria-label', 'Stop'); this.stop.dataset.tip = 'Stop (Esc)';
    const sq = el('span', 'c-stop-sq'); this.stop.appendChild(sq);
    this.stop.hidden = true;
    this.stop.addEventListener('click', () => this.onStop());
    right.append(this.hint, this.effortBtn, this.webBtn, this.file, this.send, this.stop);
    bar.append(left, right);

    // the + list opens inside the box, under the controls (Perplexity), and the + turns into ×
    this.plusList = el('div', 'c-plus'); this.plusList.hidden = true; this.plusList.setAttribute('role', 'menu');
    this.card.append(this.attRow, this.input, bar, this.plusList);
    // ARCNAVE Claude layout (measured on claude.ai 2026-11-07, docs/research/claude-ui-2026-11.md): the project/folder
    // chip and the mode chip sit in a row UNDER the box; in a chat the box is one line and the + moves down there too,
    // with a short note in the middle.
    this.left = left;
    this.below = el('div', 'c-below');
    this.belowLeft = el('div', 'c-below-l');
    this.note = el('span', 'c-note', 'Arcnave can make mistakes. Check the cited page.');
    this.belowRight = el('div', 'c-below-r');
    this.belowLeft.append(this.tray);
    // 2026-11-18 (Perplexity in Comet): the mode chip sits inside the box, left of Send, like its model picker
    this.below.append(this.belowLeft, this.note, this.belowRight);
    this.el.append(this.card, this.below);

    this.input.addEventListener('input', () => { this.grow(); this.sync(); });
    // ARCNAVE: tap-to-ask from an interactive picture (js/sandbox.js): the question goes in the box, the user sends it.
    window.addEventListener('arcnave:ask', (e) => {
      if (!this.input.isConnected || this.input.offsetParent === null) return;
      this.input.value = String(e.detail || '');
      this.grow(); this.sync(); this.input.focus();
    });
    this.input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && !e.shiftKey && !e.isComposing && e.keyCode !== 229) {
        if (matchMedia('(pointer: coarse)').matches && !e.ctrlKey && !e.metaKey) return;   // phones: Enter = new line
        // while it answers (Claude desktop): Enter sends into the running task, Ctrl+Enter queues it for later
        e.preventDefault(); this.submit({ later: this.busy && (e.ctrlKey || e.metaKey) });
      } else if (e.key === 'Escape' && this.busy) { e.preventDefault(); this.onStop(); }
    });
    this.input.addEventListener('paste', (e) => {
      const files = [...(e.clipboardData && e.clipboardData.files || [])];
      if (files.length) { e.preventDefault(); this.addFiles(files); }
    });
    this.el.addEventListener('submit', (e) => { e.preventDefault(); this.submit(); });
    this.card.addEventListener('click', (e) => { if (e.target === this.card || e.target === bar) this.input.focus(); });
    // a light on the box's edge follows the pointer (comet.css .composer-card::after; the spotlight border of Linear's
    // and Vercel's sites, done with a radial gradient at the pointer and a border-only mask)
    this.card.addEventListener('pointermove', (e) => {
      const r = this.card.getBoundingClientRect();
      this.card.style.setProperty('--mx', `${e.clientX - r.left}px`); this.card.style.setProperty('--my', `${e.clientY - r.top}px`);
    });
    this.card.addEventListener('pointerenter', () => this.card.classList.add('is-lit'));
    this.card.addEventListener('pointerleave', () => this.card.classList.remove('is-lit'));
    this.renderMode();
    this.renderWeb();
    this.renderFolder();
    this.setPlaceholder('landing');
    this.sync();
  }

  setPlaceholder(where) {
    this.where = where;
    // ARCNAVE Claude-style wording (owner 2026-11-07): "How can I help you today?" on the home box, "Reply…" in a chat
    this.input.placeholder = where !== 'landing' ? 'Reply…'
      : this.folder ? `How can I help with ${folderName(this.folder)}?` : 'How can I help you today?';
    this.el.classList.toggle('is-followup', where !== 'landing');
    if (this.belowLeft) {
      if (where !== 'landing') this.belowLeft.prepend(this.attachBtn, this.folderPill);
      else this.left.prepend(this.attachBtn, this.folderPill);
      // Claude's app (owner's screenshot 2026-11-18): in a chat the box holds only the text and Send; the mode chip
      // sits under it on the right, like Claude's model picker. On the home box it stays inside, left of Send.
      if (where !== 'landing') this.belowRight.append(this.effortBtn);
      else this.send.before(this.effortBtn);
      this.grow();   // the home box is taller; re-measure so the chat box drops back to one line
    }
  }

  grow() {
    this.input.style.height = 'auto';
    this.input.style.height = Math.min(this.input.scrollHeight, Math.round(innerHeight * 0.4)) + 'px';
  }

  focus() { this.input.focus({ preventScroll: true }); }

  setText(t) { this.input.value = t; this.grow(); this.sync(); this.focus(); }

  setBusy(b) {
    this.busy = b;
    this.el.classList.toggle('is-busy', b);         // the Agent badge's eyes move while it works
    this.setPlaceholder(this.where);
    if (b && this.where !== 'landing') this.input.placeholder = 'Enter to send, Ctrl+Enter to queue for later';
    this.sync();
  }

  // ARCNAVE-DESKTOP 2026-11-02: an unsent draft (text and files) stays with its chat, as in the Claude apps; main.js
  // takes it when leaving a chat (or the new-chat page) and puts it back on return
  takeDraft() {
    const d = { text: this.input.value, atts: this.atts };
    this.input.value = ''; this.atts = []; this.renderAtts(); this.grow(); this.sync();
    return d;
  }

  putDraft(d) {
    this.input.value = d ? d.text : ''; this.atts = d ? d.atts : [];
    this.renderAtts(); this.grow(); this.sync();
  }

  uploading() { return this.atts.some((a) => a.status === 'uploading'); }

  sync() {
    const hasText = this.input.value.trim().length > 0;
    const ready = this.atts.filter((a) => a.status === 'ready').length;
    // while a run works (Claude desktop): an empty box shows Stop; once there is something to send, Send takes its place
    this.send.hidden = this.busy && !hasText && !ready;
    this.stop.hidden = !this.busy || hasText || ready > 0;
    this.send.disabled = this.uploading() || (!hasText && !ready);
    this.hint.textContent = this.uploading() ? 'Uploading…' : '';
  }

  kind() { return this.mode === 'quick' ? 'quick' : 'agent'; }

  setMode(k) {
    const was = this.kind();
    this.mode = k; store.set('mode', k);
    if (k !== 'quick') store.set('effort', k);
    this.renderMode();
    if (was !== this.kind() && this.onKind) this.onKind(this.kind());
  }

  /** + : a small menu beside the button (Claude: add files, and here the working folder), not a list across the box. */
  togglePlus(force) {
    if (force === false) { closeMenu(); return; }
    menu(this.attachBtn, [
      { label: 'Add files or photos', icon: 'paperclip', onClick: () => this.file.click() },
      ...(desktop && !this.folderLocked ? [{ label: this.folder ? `Folder: ${folderName(this.folder)}` : 'Work in a folder…', icon: 'folder',
        onClick: () => this.openFolders() }] : []),
    ], { cls: 'menu-plus' });
  }

  togglePlusOld(force) {
    const open = force ?? this.plusList.hidden;
    this.plusList.hidden = !open;
    this.attachBtn.replaceChildren(icon(open ? 'x' : 'plus', { size: 20 }));
    this.attachBtn.setAttribute('aria-expanded', String(open));
    if (!open) return;
    const row = (ic, label, { checked, hint, onClick } = {}) => {
      const b = el('button', 'c-plus-item'); b.type = 'button'; b.setAttribute('role', 'menuitem');
      b.append(icon(ic, { size: 16 }), el('span', 'c-plus-label', label));
      if (hint) b.appendChild(el('span', 'c-plus-hint', hint));
      if (checked) { const c = icon('check', { size: 16 }); c.classList.add('c-plus-check'); b.appendChild(c); }
      b.addEventListener('click', () => { this.togglePlus(false); onClick(); });
      return b;
    };
    this.plusList.textContent = '';
    for (const [k, m] of Object.entries(MODES)) this.plusList.appendChild(row(m.icon, m.label, { hint: m.hint, checked: k === this.mode, onClick: () => { this.setMode(k); this.focus(); } }));
    this.plusList.appendChild(el('div', 'c-plus-sep'));
    this.plusList.appendChild(row('paperclip', 'Upload files or images', { onClick: () => this.file.click() }));
    this.plusList.appendChild(row('globe', 'Web search', { checked: this.web, hint: this.web ? 'On for this message' : 'Off: works offline',
      onClick: () => { this.web = !this.web; store.set('web', this.web); this.renderWeb(); this.focus(); } }));
    if (desktop && !this.folderLocked) this.plusList.appendChild(row('folder', 'Work in a folder…', { hint: this.folder ? folderName(this.folder) : '', onClick: () => this.openFolders() }));
    const first = this.plusList.querySelector('.c-plus-item');
    if (first) first.focus({ preventScroll: true });
    const off = (e) => {
      if (e.type === 'keydown' && e.key !== 'Escape') return;
      if (e.type === 'pointerdown' && (this.plusList.contains(e.target) || this.attachBtn.contains(e.target))) return;
      document.removeEventListener('pointerdown', off, true); document.removeEventListener('keydown', off, true);
      if (!this.plusList.hidden) { this.togglePlus(false); if (e.type === 'keydown') this.focus(); }
    };
    setTimeout(() => { document.addEventListener('pointerdown', off, true); document.addEventListener('keydown', off, true); });
  }

  renderMode() {
    const kind = this.kind();
    for (const [k, b] of Object.entries(this.modeBtns)) {
      const on = k === kind;
      b.classList.toggle('on', on);
      b.setAttribute('aria-checked', String(on));
      b.tabIndex = on ? 0 : -1;
    }
    this.el.classList.toggle('is-agent', kind === 'agent');
    // Agent only: a quiet badge whose screen "looks around" while it works (CSS .c-agent), no menu
    this.effortBtn.hidden = false;
    this.effortBtn.textContent = '';
    this.effortBtn.classList.add('c-agent');
    this.effortBtn.append(icon('agent', { size: 16 }), el('span', '', 'Agent'));
    this.effortBtn.setAttribute('aria-label', 'Agent');
    this.effortBtn.dataset.tip = 'Arcnave plans, uses tools and works on your files';
    if (this.where) this.setPlaceholder(this.where);
  }

  renderWeb() {
    this.webBtn.textContent = '';
    this.webBtn.append(icon('globe', { size: 18 }));
    this.webBtn.classList.toggle('on', this.web);
    this.webBtn.setAttribute('aria-pressed', String(this.web));
    this.webBtn.setAttribute('aria-label', `Web ${this.web ? 'on' : 'off'}`);
    this.webBtn.dataset.tip = this.web ? 'Web on · the agent can use the internet for this message'
      : 'Web off · the agent works offline. Click to let it use the internet';
  }

  /** The folder the next new chat works in (desktop app). Locked inside a chat: a chat keeps its folder. */
  setFolder(p, { locked = false } = {}) {
    this.folder = p || null; this.folderLocked = locked;
    this.renderFolder();
    if (this.where) this.setPlaceholder(this.where);
  }

  renderFolder() {
    const b = this.folderBtn;
    b.textContent = '';
    b.hidden = !this.folder && (!desktop || this.folderLocked);
    this.tray.hidden = b.hidden || this.folderLocked;
    this.tray.classList.toggle('has-folder', !!this.folder);
    this.folderPill.hidden = !(this.folderLocked && this.folder);
    this.folderPill.textContent = '';
    if (!this.folderPill.hidden) {
      this.folderPill.append(icon('folderOpen', { size: 15 }), el('span', '', folderName(this.folder)));
      this.folderPill.dataset.tip = this.folder;
    }
    if (b.hidden) return;
    b.disabled = this.folderLocked;
    b.append(icon(this.folder ? 'folderOpen' : 'folder', { size: 16 }),
      el('span', 'c-folder-label', this.folder ? folderName(this.folder) : 'Work in a folder'));
    if (!this.folderLocked) b.appendChild(icon('chevronDown', { size: 14 }));
    b.classList.toggle('on', !!this.folder);
    b.dataset.tip = this.folder || 'Pick a folder on this computer for the agent to work in';
    b.setAttribute('aria-label', this.folder ? `Folder: ${folderName(this.folder)}` : 'Choose a folder');
  }

  openFolders() {
    if (this.folderLocked) return;
    const use = (p) => { this.setFolder(p); this.onFolder(p); this.focus(); };
    const choose = async () => { const f = await pickFolder(); if (f) use(f.path); else this.focus(); };
    if (!folders().length && desktop) { choose(); return; }
    // anchor to whatever is on screen: the tray button is hidden in Quick mode (then the + button)
    const anchor = this.folderBtn.offsetParent ? this.folderBtn : this.attachBtn;
    menu(anchor, [
      ...folders().slice(0, 8).map((f) => ({ label: f.name, hint: f.path, icon: 'folder', checked: f.path === this.folder, onClick: () => use(f.path) })),
      ...(desktop ? ['-', { label: 'Choose a folder…', icon: 'folderPlus', onClick: choose }] : []),
      ...(this.folder ? [{ label: 'No folder', icon: 'x', onClick: () => use(null) }] : []),
    ], { cls: 'menu-modes' });
  }

  addFiles(files) {
    for (const f of files) {
      if (this.atts.length >= MAX_FILES) { toast(`Up to ${MAX_FILES} files per message.`); break; }
      if (f.size > MAX_MB * 1024 * 1024) { toast(`${f.name} is larger than ${MAX_MB} MB.`); continue; }
      if (!f.size) { toast(`${f.name} is empty.`); continue; }
      const a = { id: Math.random().toString(36).slice(2), file: f, name: f.name, size: f.size, mime: f.type, status: 'uploading', progress: 0, hash: null };
      this.atts.push(a);
      this.start(a);
    }
    this.renderAtts(); this.sync(); this.focus();
  }

  start(a) {
    a.status = 'uploading'; a.progress = 0;
    upload(a.file, (p) => { a.progress = p; this.renderAtt(a); })
      .then((d) => { a.status = 'ready'; a.hash = d.hash; a.pages = d.pages; this.renderAtt(a); this.sync(); })
      .catch((e) => { a.status = 'error'; a.error = e.message; this.renderAtt(a); this.sync(); });
  }

  renderAtts() {
    this.attRow.hidden = !this.atts.length;
    const ids = new Set(this.atts.map((a) => a.id));
    [...this.attRow.children].forEach((n) => { if (!ids.has(n.dataset.id)) n.remove(); });
    for (const a of this.atts) this.renderAtt(a);
  }

  renderAtt(a) {
    // ARCNAVE: Claude-style square cards (owner 2026-11-01: "attached files konjam modern ah"); an image shows its own
    // thumbnail from the local file, nothing is uploaded for it
    if (!a.thumb && a.file && /^image\//.test(a.mime || '')) a.thumb = URL.createObjectURL(a.file);
    // after the last byte the harness still reads the file (a 300-page book: ~15 s), so 100% must not look stuck
    const reading = a.status === 'uploading' && a.progress >= 0.999;
    const sub = reading ? 'Reading the pages…' : a.status === 'uploading' ? `Uploading ${Math.round(a.progress * 100)}%`
      : a.status === 'error' ? (a.error || 'Upload failed') : '';
    const card = attCard(a, { sub, thumb: a.thumb });
    card.classList.add('c-att');
    card.dataset.id = a.id; card.dataset.status = a.status;
    if (reading) card.classList.add('is-reading');
    if (a.status === 'uploading') { const bar = el('span', 'c-att-bar'); const f = el('span'); f.style.width = Math.round(a.progress * 100) + '%'; bar.appendChild(f); card.appendChild(bar); }
    if (a.status === 'error') {
      const r = iconBtn('refresh', 'Try the upload again', { size: 14, cls: 'ib c-att-x c-att-retry' });
      r.addEventListener('click', () => { this.start(a); this.renderAtt(a); this.sync(); });
      card.appendChild(r);
    }
    const x = iconBtn('x', `Remove ${a.name}`, { size: 14, cls: 'ib c-att-x' });
    x.addEventListener('click', () => {
      if (a.thumb) URL.revokeObjectURL(a.thumb);
      this.atts = this.atts.filter((y) => y !== a); this.renderAtts(); this.sync(); this.focus();
    });
    card.appendChild(x);
    const old = this.attRow.querySelector(`[data-id="${a.id}"]`);
    if (old) old.replaceWith(card); else this.attRow.appendChild(card);
  }

  submit({ later = false } = {}) {
    if (this.send.disabled) return;
    const ready = this.atts.filter((a) => a.status === 'ready');
    let text = this.input.value.trim();
    if (!text && ready.length) text = ready.length === 1 ? 'Please look at the attached file.' : 'Please look at the attached files.';
    const ok = this.onSubmit({
      text, mode: this.mode, web: this.web, folder: this.folder, later,
      attachments: ready.map((a) => ({ hash: a.hash, name: a.name, size: a.size, mime: a.mime })),
    });
    if (ok === false) return;
    this.input.value = ''; this.atts = []; this.renderAtts(); this.grow(); this.sync();
  }
}
