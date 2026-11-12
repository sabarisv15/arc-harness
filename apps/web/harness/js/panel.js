// Right panel: Sources of an answer (with the page image) and the chat's Files (with previews), like Perplexity's
// sources view and Claude's artifact panel. On phones it is a full-screen sheet.
import { el, iconBtn, fmtBytes, fileKind, fileTile, copyText, toast } from './util.js';
import { pageSrcdoc } from '../../js/sandbox.js';   // ARCNAVE: .html file -> sandboxed srcdoc + CSP
import { icon } from './icons.js';
import { renderTextInto } from '../../js/markdown.js';
import { highlight } from './answer.js';

export class Panel {
  constructor({ onClose, webOn = () => false }) {
    this.onClose = onClose;
    this.webOn = webOn;            // composer Web toggle: a page may load libraries from public CDNs only while on
    this.tab = 'sources';
    this.sources = [];
    this.files = [];
    this.threadId = null;
    this.detail = null;            // {type:'source', s} | {type:'file', f}

    this.el = el('aside', 'panel');
    this.el.id = 'panel';
    this.el.setAttribute('aria-label', 'Sources and files');
    this.el.hidden = true;
    const head = el('div', 'pn-head');
    this.tabs = el('div', 'pn-tabs');
    this.tabs.setAttribute('role', 'tablist');
    this.tabBtns = {};
    for (const [k, label] of [['sources', 'Sources'], ['files', 'Files']]) {
      const b = el('button', 'pn-tab'); b.type = 'button'; b.setAttribute('role', 'tab');
      b.append(el('span', '', label), el('span', 'pn-count'));
      b.addEventListener('click', () => { this.tab = k; this.detail = null; this.render(); });
      this.tabBtns[k] = b;
      this.tabs.appendChild(b);
    }
    const close = iconBtn('x', 'Close panel', { size: 18 });
    close.addEventListener('click', () => this.onClose());
    head.append(this.tabs, close);
    this.body = el('div', 'pn-body');
    this.el.append(head, this.body);
    this.el.addEventListener('keydown', (e) => { if (e.key === 'Escape') { e.stopPropagation(); if (this.detail) { this.detail = null; this.render(); } else this.onClose(); } });
  }

  get isOpen() { return !this.el.hidden; }

  setSources(list) { this.sources = list || []; if (this.isOpen) this.render(); }
  setFiles(threadId, list) {
    // another chat: the open file or source belonged to the last one (2026-11-10: the panel kept showing another chat's
    // picture, broken, after switching chats)
    if (threadId !== this.threadId) this.detail = null;
    this.threadId = threadId; this.files = list || []; if (this.isOpen) this.render();
  }

  show({ tab, source, file } = {}) {
    if (tab) this.tab = tab;
    this.detail = null;
    if (source) { this.tab = 'sources'; this.detail = { type: 'source', s: source }; }
    if (file) {
      this.tab = 'files';
      const f = this.files.find((x) => x.path === file) || { path: file, mime: '', size: null };
      this.detail = { type: 'file', f };
    }
    this.el.hidden = false;
    this.render();
    requestAnimationFrame(() => (this.body.querySelector('button, a') || this.body).focus({ preventScroll: true }));
  }

  hide() { this.el.hidden = true; }

  render() {
    for (const [k, b] of Object.entries(this.tabBtns)) {
      b.setAttribute('aria-selected', String(this.tab === k));
      b.querySelector('.pn-count').textContent = String(k === 'sources' ? this.sources.length : this.files.length);
    }
    this.body.textContent = '';
    this.body.scrollTop = 0;
    if (this.detail && this.detail.type === 'source') return this.sourceDetail(this.detail.s);
    if (this.detail && this.detail.type === 'file') return this.fileDetail(this.detail.f);
    if (this.tab === 'sources') this.sourceList(); else this.fileList();
  }

  back(label) {
    const b = el('button', 'pn-back'); b.type = 'button';
    b.append(icon('arrowLeft', { size: 16 }), el('span', '', label));
    b.addEventListener('click', () => { this.detail = null; this.render(); });
    return b;
  }

  sourceList() {
    if (!this.sources.length) { this.body.appendChild(empty('bookOpen', 'No sources for this answer', 'When the agent reads your books or files, the passages it used show up here.')); return; }
    const ul = el('ul', 'pn-list');
    for (const s of this.sources) {
      const li = el('li');
      const b = el('button', 'pn-src'); b.type = 'button';
      const n = el('span', 'pn-n', String(s.n));
      const t = el('span', 'pn-src-text');
      t.append(el('span', 'pn-src-doc', `${s.doc} · p. ${s.page}`), el('span', 'pn-src-snip', s.snippet));
      b.append(n, t);
      b.addEventListener('click', () => { this.detail = { type: 'source', s }; this.render(); });
      li.appendChild(b);
      ul.appendChild(li);
    }
    this.body.appendChild(ul);
  }

  sourceDetail(s) {
    this.body.appendChild(this.back('All sources'));
    const h = el('div', 'pn-detail-head');
    h.append(el('span', 'pn-n', String(s.n)));
    const t = el('div', 'pn-detail-title');
    t.append(el('strong', '', s.doc), el('span', '', `Page ${s.page}` + (s.pdfPage && String(s.pdfPage) !== String(s.page) ? ` (PDF page ${s.pdfPage})` : '') + (s.kind === 'upload' ? ' · your file' : ' · textbook')));
    h.appendChild(t);
    this.body.appendChild(h);
    const q = el('blockquote', 'pn-quote', s.snippet);
    this.body.appendChild(q);
    if (s.docId && s.pdfPage) {
      const fig = el('figure', 'pn-page');
      const img = el('img');
      img.alt = `${s.doc}, page ${s.page}`;
      img.loading = 'lazy';
      img.src = `/api/sources/${encodeURIComponent(s.docId)}/pages/${encodeURIComponent(s.pdfPage)}.png`;
      img.addEventListener('error', () => fig.replaceWith(el('p', 'pn-muted', 'The page picture is not available.')));
      fig.appendChild(img);
      this.body.appendChild(fig);
    }
  }

  fileList() {
    if (!this.files.length) { this.body.appendChild(empty('folder', 'No files yet', 'Files the agent writes in this chat appear here. You can open, copy and download them.')); return; }
    const ul = el('ul', 'pn-list');
    for (const f of this.files) {
      const k = fileKind(f.path, f.mime);
      const li = el('li');
      const b = el('button', 'pn-file'); b.type = 'button';
      const meta = el('span', 'pn-file-meta');
      meta.append(el('span', 'pn-file-name', f.path), el('span', 'pn-file-sub', `${k.label} · ${fmtBytes(f.size)}`));
      b.append(fileTile(f.path, f.mime, 36), meta, icon('chevronRight', { size: 16 }));
      b.addEventListener('click', () => { this.detail = { type: 'file', f }; this.render(); });
      li.appendChild(b);
      ul.appendChild(li);
    }
    this.body.appendChild(ul);
  }

  async fileDetail(f) {
    this.body.appendChild(this.back('All files'));
    const url = `/api/threads/${encodeURIComponent(this.threadId)}/files/${f.path.split('/').map(encodeURIComponent).join('/')}`;
    const k = fileKind(f.path, f.mime);
    const head = el('div', 'pn-file-head');
    const meta = el('div', 'pn-file-meta');
    meta.append(el('strong', 'pn-file-name', f.path), el('span', 'pn-file-sub', `${k.label}${f.size != null ? ' · ' + fmtBytes(f.size) : ''}`));
    const acts = el('div', 'pn-file-acts');
    const copy = iconBtn('copy', 'Copy contents', { size: 16 });
    const dl = el('a', 'ib'); dl.href = url + '?download=1'; dl.setAttribute('download', f.path.split('/').pop());
    dl.setAttribute('aria-label', 'Download'); dl.dataset.tip = 'Download'; dl.appendChild(icon('downloadLine', { size: 16 }));
    // ARCNAVE 2026-11-12: an .html file is shown as a page (Claude artifacts: Preview / Code) in a sandboxed srcdoc
    // frame with a CSP (js/sandbox.js pageSrcdoc; CDN libraries only with Web on); "open in a new tab" uses the
    // bridge's view route, which sends the same locks as headers. The code stays one click away.
    const page = k.ext === 'html' || k.ext === 'htm';
    const viewUrl = url.replace('/files/', '/view/') + (this.webOn() ? '?web=1' : '');
    const ext = el('a', 'ib'); ext.href = page ? viewUrl : url; ext.target = '_blank'; ext.rel = 'noopener noreferrer';
    ext.setAttribute('aria-label', 'Open in a new tab'); ext.dataset.tip = 'Open in a new tab'; ext.appendChild(icon('externalLink', { size: 16 }));
    acts.append(copy, dl, ext);
    head.append(fileTile(f.path, f.mime, 36), meta, acts);
    this.body.appendChild(head);
    const view = el('div', 'pn-preview');
    this.body.appendChild(view);
    const textual = ['code', 'doc', 'sheet'].includes(k.kind) && k.ext !== 'docx' && k.ext !== 'xlsx';
    copy.hidden = !textual;
    if (k.kind === 'image') { const img = el('img', 'pn-img'); img.src = url; img.alt = f.path; view.appendChild(img); return; }
    if (k.kind === 'pdf') { const fr = el('iframe', 'pn-pdf'); fr.src = url; fr.title = f.path; view.appendChild(fr); return; }
    if (page) {
      const tabs = el('div', 'pn-seg');
      const bPrev = el('button', 'pn-seg-b', 'Preview'), bCode = el('button', 'pn-seg-b', 'Code');
      bPrev.type = bCode.type = 'button';
      tabs.append(bPrev, bCode);
      this.body.insertBefore(tabs, view);
      const showPage = async () => {
        bPrev.setAttribute('aria-pressed', 'true'); bCode.setAttribute('aria-pressed', 'false');
        view.textContent = '';
        let html = '';
        try { const r = await fetch(url, { credentials: 'same-origin' }); if (!r.ok) throw new Error(r.status); html = await r.text(); }
        catch (e) { view.appendChild(empty('fileWarning', 'Could not load this file', 'It may have been removed.')); return; }
        if (!view.isConnected) return;
        const web = this.webOn();
        const fr = el('iframe', 'pn-htmlpage');
        fr.setAttribute('sandbox', 'allow-scripts');            // no same-origin, popups, forms or top navigation
        fr.setAttribute('referrerpolicy', 'no-referrer');
        fr.title = f.path; fr.srcdoc = pageSrcdoc(html, web);
        view.appendChild(fr);
      };
      bPrev.addEventListener('click', showPage);
      bCode.addEventListener('click', () => {
        bPrev.setAttribute('aria-pressed', 'false'); bCode.setAttribute('aria-pressed', 'true');
        this.showText(view, url, k, copy);
      });
      copy.onclick = async () => {                               // copies the source in Preview too
        try { const r = await fetch(url, { credentials: 'same-origin' }); if (r.ok && await copyText(await r.text())) toast('Copied'); } catch (e) { /* not copied */ }
      };
      showPage();
      return;
    }
    if (!textual) { view.appendChild(empty('file', 'No preview for this file type', 'Download it to open it in another app.')); return; }
    await this.showText(view, url, k, copy);
  }

  async showText(view, url, k, copy) {
    view.textContent = '';
    view.appendChild(el('div', 'an-skeleton pn-skel'));
    let text = '';
    try {
      const res = await fetch(url, { credentials: 'same-origin' });
      if (!res.ok) throw new Error(res.status);
      text = await res.text();
    } catch (e) { view.textContent = ''; view.appendChild(empty('fileWarning', 'Could not load this file', 'It may have been removed.')); return; }
    if (!view.isConnected) return;
    view.textContent = '';
    copy.onclick = async () => { if (await copyText(text)) toast('Copied'); };
    if (k.ext === 'md' || k.ext === 'txt') {
      const md = el('div', 'md pn-md');
      if (k.ext === 'md') renderTextInto(md, text); else { md.appendChild(el('pre', 'pn-plain', text)); }
      view.appendChild(md);
    } else if (k.kind === 'sheet') {
      view.appendChild(csvTable(text, k.ext === 'tsv' ? '\t' : ','));
    } else {
      view.appendChild(codeView(text, k.ext));
    }
  }
}

function empty(ic, title, text) {
  const d = el('div', 'pn-empty');
  const i = el('span', 'pn-empty-ic'); i.appendChild(icon(ic, { size: 22 }));
  d.append(i, el('strong', '', title), el('p', '', text));
  return d;
}

function codeView(text, ext) {
  const wrap = el('div', 'pn-code');
  const lines = text.replace(/\n$/, '').split('\n');
  const nums = el('pre', 'pn-ln', lines.map((_, i) => i + 1).join('\n'));
  nums.setAttribute('aria-hidden', 'true');
  const pre = el('pre', 'pn-src-code');
  const code = el('code', '', lines.join('\n'));
  pre.appendChild(code);
  highlight(code, ext);
  wrap.append(nums, pre);
  return wrap;
}

export function parseCsv(text, sep = ',') {
  const rows = []; let row = [], cell = '', q = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (q) { if (c === '"') { if (text[i + 1] === '"') { cell += '"'; i++; } else q = false; } else cell += c; }
    else if (c === '"') q = true;
    else if (c === sep) { row.push(cell); cell = ''; }
    else if (c === '\n' || c === '\r') { if (c === '\r' && text[i + 1] === '\n') i++; row.push(cell); rows.push(row); row = []; cell = ''; }
    else cell += c;
  }
  if (cell || row.length) { row.push(cell); rows.push(row); }
  return rows.filter((r) => r.some((x) => x !== ''));
}

function csvTable(text, sep) {
  const rows = parseCsv(text, sep).slice(0, 501);
  const wrap = el('div', 'table-scroll pn-table');
  const t = el('table');
  rows.forEach((r, i) => {
    const tr = el('tr');
    for (const c of r) { const cell = el(i === 0 ? 'th' : 'td', /^-?[\d.,]+%?$/.test(c.trim()) && i ? 'num' : '', c); tr.appendChild(cell); }
    (i === 0 ? (t.tHead || t.createTHead()) : (t.tBodies[0] || t.createTBody())).appendChild(tr);
  });
  wrap.appendChild(t);
  return wrap;
}
