// Right panel: Sources of an answer (with the page image) and the chat's Files (with previews), like Perplexity's
// sources view and Claude's artifact panel. On phones it is a full-screen sheet.
import { el, iconBtn, fmtBytes, fileKind, fileTile, copyText, toast, safeHttpUrl } from './util.js';
import { pageSrcdoc } from '../../js/sandbox.js';   // ARCNAVE: .html file -> sandboxed srcdoc + CSP
import { icon } from './icons.js';
import { renderTextInto } from '../../js/markdown.js';
import { highlight } from './answer.js';
import { officePreview } from './ooxml.js';
import { renderMermaid, jsxSrcdoc, withErrorHook, withHooks, watchFrameErrors, versionsButton, canEdit, openEditor, selectionEdit,
  attachArtifactApi, isDeck, deckSrcdoc, deckControls, officeRendered, revokeOfficeBlob, slideViewer } from './artifacts2.js';
import { confirmDialog } from './dialogs.js';
import { API_SHIM as API_SHIM_TAG } from './artifacts2.js';
import { api } from './api.js';

export class Panel {
  constructor({ onClose, webOn = () => false, overview = null, onView = null }) {
    this.onView = onView;           // the header lights the button of the open view
    this.onClose = onClose;
    this.overview = overview;      // (box, go) => draws the chat's Details (main.js), Claude's right bar
    this.webOn = webOn;            // composer Web toggle: a page may load libraries from public CDNs only while on
    this.tab = overview ? 'overview' : 'sources';
    this.sources = [];
    this.files = [];
    this.threadId = null;
    this.detail = null;            // {type:'source', s} | {type:'file', f}

    this.el = el('aside', 'panel');
    this.el.id = 'panel';
    this.el.setAttribute('aria-label', 'Sources and files');
    this.el.hidden = true;
    const head = el('div', 'pn-head');
    // 2026-11-18 (owner, against Claude's right bar): one header, "Details" with the sections under it; Sources and
    // Files open from there with a back arrow, instead of two tabs beside the close button
    this.backBtn = iconBtn('arrowLeft', 'Back to details', { size: 17, cls: 'ib pn-back' });
    // one back button, in the header (owner 2026-11-18 "rendu back button ethuku?"): an open file or source goes back
    // to its list, a list goes back to Details
    this.backBtn.addEventListener('click', () => { if (this.detail) this.detail = null; else this.tab = 'overview'; this.render(); });
    this.titleEl = el('div', 'pn-title', 'Details');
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
    if (overview) this.tabs.hidden = true;
    head.append(this.backBtn, this.titleEl, this.tabs, close);
    this.body = el('div', 'pn-body');
    this.el.append(head, this.body);
    this.el.addEventListener('keydown', (e) => { if (e.key === 'Escape') { e.stopPropagation(); if (this.detail) { this.detail = null; this.render(); } else this.onClose(); } });
  }

  get isOpen() { return !this.el.hidden; }

  // 2026-11-28 audit: live events call these about once a second; render() emptied the panel and rebuilt an open file
  // (its frame reloaded, unsaved deck edits and the editor box were lost; bug confirmed in code). While a file is open
  // only the stored lists and that file's record change (React's rule: an unchanged view keeps its DOM, as render()).
  get fileOpen() { return !!(this.detail && this.detail.type === 'file'); }
  setSources(list) { this.sources = list || []; if (this.isOpen && !this.fileOpen) this.render(); }
  setFiles(threadId, list) {
    // another chat: the open file or source belonged to the last one (2026-11-10: the panel kept showing another chat's
    // picture, broken, after switching chats)
    if (threadId !== this.threadId) this.detail = null;
    this.threadId = threadId; this.files = list || [];
    if (this.fileOpen) {
      const was = this.detail.f, cur = this.files.find((x) => x.path === was.path);
      if (cur) this.detail.f = cur;
      // a file opened before the list arrived (show() made a stand-in record) is drawn once more with its real record
      if (cur && was.size == null && !was.mime && (cur.upload || cur.mime) && this.isOpen) this.render();
      return;
    }
    if (this.isOpen) this.render();
  }

  show({ tab, source, file, focus = true } = {}) {
    if (tab) this.tab = tab;
    else if (!source && !file && this.overview) this.tab = 'overview';
    this.detail = null;
    if (source) { this.tab = 'sources'; this.detail = { type: 'source', s: source }; }
    if (file) {
      this.tab = 'files';
      const f = this.files.find((x) => x.path === file) || { path: file, mime: '', size: null };
      this.detail = { type: 'file', f };
    }
    this.el.hidden = false;
    this.render();
    // opened by itself with a chat (autoRightBar), the bar does not take the focus from the message box
    if (focus) requestAnimationFrame(() => (this.body.querySelector('button, a') || this.body).focus({ preventScroll: true }));
  }

  hide() {
    if (this.viewAbort) { this.viewAbort.abort(); this.viewAbort = null; }
    revokeOfficeBlob();
    this.el.hidden = true;
  }

  render() {
    for (const [k, b] of Object.entries(this.tabBtns)) {
      b.setAttribute('aria-selected', String(this.tab === k));
      b.querySelector('.pn-count').textContent = String(k === 'sources' ? this.sources.length : this.files.length);
    }
    // 2026-11-18 owner ("refresh aaite iruku so app flicker aaite iruku"): Details is redrawn on every live event; it
    // used to be emptied and rebuilt each time, so every row replayed the panel's fade-in once a second. Like React's
    // reconciliation, an unchanged view keeps its DOM, and a changed Details view swaps its rows in without the
    // entrance animation or a jump back to the top.
    const view = this.detail ? null : this.tab;
    if (view === 'overview' && this.overview && this.lastView === 'overview' && !this.el.hidden) {
      const tmp = document.createElement('div');
      this.overview(tmp, (tab) => { this.tab = tab; this.detail = null; this.render(); });
      if (tmp.innerHTML !== this.body.innerHTML) {
        // 2026-11-19 owner ("agents flickr aaite iruku"): swapping every row once a second restarted hover fades and
        // animations. Keyed reconciliation (React: an element of the same type and key is kept and only its changed
        // attributes and text are updated; morphdom does the same on real DOM): rows stay, only what changed changes.
        const top = this.body.scrollTop;
        this.body.classList.add('is-refresh');
        morphKids(this.body, tmp);
        this.body.scrollTop = top;
      }
      return;
    }
    this.lastView = view;
    // 2026-11-28 audit: listeners a file view adds on window / document (selection button, frame messages, full screen)
    // piled up on every render; one AbortController per render removes them (DOM AbortSignal, MDN addEventListener)
    if (this.viewAbort) this.viewAbort.abort();
    this.viewAbort = new AbortController();
    this.body.classList.remove('is-refresh');
    this.body.textContent = '';
    this.body.scrollTop = 0;
    if (this.onView) this.onView();
    if (this.overview) {
      const top = this.tab === 'overview' && !this.detail;
      this.backBtn.hidden = top;
      this.titleEl.textContent = top ? 'Details' : this.tab === 'sources' ? 'Sources' : 'Files';
    } else { this.backBtn.hidden = true; this.titleEl.hidden = true; }
    // a file opened in the panel gets room to be read (Claude's artifact panel is about half the window)
    this.el.classList.toggle('is-wide', !!(this.detail && this.detail.type === 'file'));
    if (this.detail && this.detail.type === 'source') return this.sourceDetail(this.detail.s);
    if (this.detail && this.detail.type === 'file') return this.fileDetail(this.detail.f);
    if (this.tab === 'overview' && this.overview) { this.overview(this.body, (tab) => { this.tab = tab; this.detail = null; this.render(); }); return; }
    if (this.tab === 'sources') this.sourceList(); else this.fileList();
  }

  back(label) {
    const b = el('button', 'pn-back'); b.type = 'button';
    b.append(icon('arrowLeft', { size: 16 }), el('span', '', label));
    b.addEventListener('click', () => { this.detail = null; this.render(); });
    return b;
  }

  sourceList() {
    if (!this.sources.length) { this.body.appendChild(empty('bookOpen', 'No sources for this answer', 'When the agent reads the library or your files, or searches the web, what it used shows up here.')); return; }
    const ul = el('ul', 'pn-list');
    for (const s of this.sources) {
      const li = el('li');
      const b = el('button', 'pn-src'); b.type = 'button';
      const web = s.kind === 'web';
      const n = el('span', 'pn-n', String(web && s.n > 100 ? s.n - 100 : s.n));
      const t = el('span', 'pn-src-text');
      // web hits (audit B4): title, then the site and date; a click opens the page in the browser
      t.append(el('span', 'pn-src-doc', web ? s.doc : `${s.doc} · p. ${s.page}`), el('span', 'pn-src-snip', web ? [s.docId, s.page].filter(Boolean).join(' · ') : s.snippet));
      b.append(n, t);
      if (web) { b.append(icon('externalLink', { size: 14 })); b.classList.add('pn-src--web'); }
      b.addEventListener('click', () => { if (web) { const u = safeHttpUrl(s.url); if (u) window.open(u, '_blank', 'noopener,noreferrer'); return; } this.detail = { type: 'source', s }; this.render(); });
      li.appendChild(b);
      ul.appendChild(li);
    }
    this.body.appendChild(ul);
  }

  sourceDetail(s) {
    if (!this.overview) this.body.appendChild(this.back('All sources'));
    const h = el('div', 'pn-detail-head');
    h.append(el('span', 'pn-n', String(s.n)));
    const t = el('div', 'pn-detail-title');
    t.append(el('strong', '', s.doc), el('span', '', `Page ${s.page}` + (s.pdfPage && String(s.pdfPage) !== String(s.page) ? ` (PDF page ${s.pdfPage})` : '') + (s.kind === 'upload' ? ' · your file' : s.kind === 'web' ? ' · web' : ' · library')));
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
      meta.append(el('span', 'pn-file-name', f.path), el('span', 'pn-file-sub', `${f.upload ? 'Attached · ' : ''}${k.label} · ${fmtBytes(f.size)}`));
      b.append(fileTile(f.path, f.mime, 36), meta, icon('chevronRight', { size: 16 }));
      b.addEventListener('click', () => { this.detail = { type: 'file', f }; this.render(); });
      li.appendChild(b);
      ul.appendChild(li);
    }
    this.body.appendChild(ul);
  }

  async fileDetail(f) {
    if (!this.overview) this.body.appendChild(this.back('All files'));
    // a file the user attached opens from its upload copy (bridge /api/uploads/<hash>/file, 2026-11-18)
    const url = f.upload ? `/api/uploads/${encodeURIComponent(f.upload)}/file`
      : `/api/threads/${encodeURIComponent(this.threadId)}/files/${f.path.split('/').map(encodeURIComponent).join('/')}`;
    const k = fileKind(f.path, f.mime);
    const head = el('div', 'pn-file-head');
    const meta = el('div', 'pn-file-meta');
    meta.append(el('strong', 'pn-file-name', f.path), el('span', 'pn-file-sub', `${f.upload ? 'Attached · ' : ''}${k.label}${f.size != null ? ' · ' + fmtBytes(f.size) : ''}`));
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
    // full screen (owner 2026-11-18 "full screen option ila preview la"): the preview box fills the screen, Esc returns
    // (Fullscreen API on the box; Claude's artifact panel has the same button)
    const full = iconBtn('maximize', 'Full screen', { size: 16 });
    // 2026-11-28 parity: edit in place and versions (Claude artifacts, ha-17153992:60,68-70)
    const editable = !f.upload && canEdit(f.path) && this.threadId;
    const editBtn = iconBtn('pencil', 'Edit', { size: 16 }); editBtn.hidden = !editable;
    acts.append(copy, dl, full, ext);
    if (editable) {
      acts.prepend(editBtn);
      versionsButton(this.threadId, f.path, () => this.render()).then((vb) => acts.prepend(vb));
    }
    head.append(fileTile(f.path, f.mime, 36), meta, acts);
    this.body.appendChild(head);
    const view = el('div', 'pn-preview');
    full.addEventListener('click', () => { if (document.fullscreenElement) document.exitFullscreen(); else view.requestFullscreen().catch(() => {}); });
    this.body.appendChild(view);
    editBtn.addEventListener('click', () => {
      this.body.querySelector('.pn-seg')?.remove();
      openEditor(view, { threadId: this.threadId, path: f.path, url, onSaved: () => this.render() });
    });
    const signal = this.viewAbort && this.viewAbort.signal;
    if (!f.upload) selectionEdit(view, f.path, { signal });
    const textual = ['code', 'doc', 'sheet'].includes(k.kind) && k.ext !== 'docx' && k.ext !== 'xlsx';
    copy.hidden = !textual;
    if (k.kind === 'image') {
      const img = el('img', 'pn-img'); img.src = url; img.alt = f.path;
      img.onerror = () => { view.textContent = ''; view.appendChild(empty('fileWarning', 'Could not load this image', 'Download it to view it in another app.')); };
      view.appendChild(img); return;
    }
    if (k.kind === 'pdf') { const fr = el('iframe', 'pn-pdf'); fr.src = url; fr.title = f.path; view.appendChild(fr); return; }
    if (page) {
      const tabs = el('div', 'pn-seg');
      const bPrev = el('button', 'pn-seg-b', 'Preview'), bCode = el('button', 'pn-seg-b', 'Code');
      bPrev.type = bCode.type = 'button';
      tabs.append(bPrev, bCode);
      this.body.insertBefore(tabs, view);
      let tabSeq = 0;
      const showPage = async () => {
        const seq = ++tabSeq;
        bPrev.setAttribute('aria-pressed', 'true'); bCode.setAttribute('aria-pressed', 'false');
        view.textContent = '';
        let html = '';
        try { const r = await fetch(url, { credentials: 'same-origin', signal }); if (!r.ok) throw new Error(r.status); html = await r.text(); }
        catch (e) { if (e.name !== 'AbortError' && seq === tabSeq && view.isConnected) view.appendChild(empty('fileWarning', 'Could not load this file', 'It may have been removed.')); return; }
        if (seq !== tabSeq || signal?.aborted || !view.isConnected) return;
        const web = this.webOn();
        const fr = el('iframe', 'pn-htmlpage');
        fr.setAttribute('sandbox', 'allow-scripts');            // no same-origin, popups, forms or top navigation
        fr.setAttribute('referrerpolicy', 'no-referrer');
        // a page whose script throws shows the error and "Try fixing" (Claude artifacts, ha-17153992:83)
        // a page of this chat may also call the model and keep data (ha-17153992:218-236); an attached file may not
        const own = !f.upload && this.threadId;
        let doc = withHooks(pageSrcdoc(html, web), { api: !!own });
        // a slide deck (slides = elements with class "slide") gets the deck editor and Present (ha-17153992:84-200)
        if (own && isDeck(html)) {
          doc = deckSrcdoc(doc);
          // 2026-11-28 audit: a deck with its own scripts or inline handlers is not saved from the live page
          view.appendChild(deckControls(fr, { signal, scripted: /<script\b|\bon[a-z]+\s*=|javascript:/i.test(html), onSave: async (text) => {
            try {
              await api(`/api/threads/${encodeURIComponent(this.threadId)}/files/${f.path.split('/').map(encodeURIComponent).join('/')}`,
                { method: 'PUT', raw: true, body: text, headers: { 'Content-Type': 'text/html; charset=utf-8' } });
              toast('Deck saved as a new version'); return true;
            } catch (er) { toast('Could not save: ' + er.message); return false; }
          } }));
          fr.classList.add('deck-frame');
        }
        fr.title = f.path; fr.srcdoc = doc;
        view.appendChild(fr);
        watchFrameErrors(fr, f.path, { signal });
        if (own) attachArtifactApi(fr, { threadId: this.threadId, path: f.path, signal, confirm: (title, text) => confirmDialog({ title, text, confirm: 'Allow', danger: false }) });
      };
      bPrev.addEventListener('click', showPage);
      bCode.addEventListener('click', () => {
        tabSeq++;
        bPrev.setAttribute('aria-pressed', 'false'); bCode.setAttribute('aria-pressed', 'true');
        this.showText(view, url, k, copy, signal);
      });
      copy.onclick = async () => {                               // copies the source in Preview too
        try { const r = await fetch(url, { credentials: 'same-origin' }); if (r.ok && await copyText(await r.text())) toast('Copied'); else toast('Could not copy'); } catch (e) { toast('Could not copy'); }
      };
      showPage();
      return;
    }
    // 2026-11-28 parity: React components and Mermaid diagrams render (ha-12111783:137), the source one click away
    if (['jsx', 'tsx', 'mmd'].includes(k.ext) || /\.(jsx|tsx|mmd)$/i.test(f.path)) {
      const isMmd = /\.mmd$/i.test(f.path);
      const tabs = el('div', 'pn-seg');
      const bPrev = el('button', 'pn-seg-b', 'Preview'), bCode = el('button', 'pn-seg-b', 'Code');
      bPrev.type = bCode.type = 'button';
      tabs.append(bPrev, bCode);
      this.body.insertBefore(tabs, view);
      let tabSeq = 0;
      const showPrev = async () => {
        const seq = ++tabSeq;
        bPrev.setAttribute('aria-pressed', 'true'); bCode.setAttribute('aria-pressed', 'false');
        view.textContent = '';
        let src = '';
        try { const r = await fetch(url, { credentials: 'same-origin', signal }); if (!r.ok) throw new Error(r.status); src = await r.text(); }
        catch (e) { if (e.name !== 'AbortError' && seq === tabSeq && view.isConnected) view.appendChild(empty('fileWarning', 'Could not load this file', 'It may have been removed.')); return; }
        if (seq !== tabSeq || signal?.aborted || !view.isConnected) return;
        if (isMmd) { const box = el('div', 'mmd-view pn-mmd'); view.appendChild(box); renderMermaid(box, src); return; }
        const fr = el('iframe', 'pn-htmlpage');
        fr.setAttribute('sandbox', 'allow-scripts'); fr.setAttribute('referrerpolicy', 'no-referrer'); fr.title = f.path;
        view.appendChild(fr);
        watchFrameErrors(fr, f.path, { signal });
        if (!f.upload && this.threadId) attachArtifactApi(fr, { threadId: this.threadId, path: f.path, signal, confirm: (title, text) => confirmDialog({ title, text, confirm: 'Allow', danger: false }) });
        try {
          const d = await jsxSrcdoc(src, this.webOn());
          if (seq !== tabSeq || signal?.aborted || !fr.isConnected) return;
          fr.srcdoc = (!f.upload && this.threadId) ? d.replace('<div id="root">', API_SHIM_TAG + '<div id="root">') : d;
        }
        catch (e) {
          fr.remove();
          if (seq !== tabSeq || !view.isConnected) return;
          const bar = el('div', 'pn-fixbar');
          bar.append(icon('circleAlert', { size: 15 }), el('span', '', 'This component does not compile: ' + String(e.message || e).split('\n')[0].slice(0, 240)));
          const fix = el('button', 'an-btn an-btn--primary an-btn--sm', 'Try fixing'); fix.type = 'button';
          fix.addEventListener('click', () => window.dispatchEvent(new CustomEvent('arcnave:ask', { detail: `${f.path} does not compile: "${String(e.message || e).split('\n')[0].slice(0, 300)}". Please fix it.` })));
          bar.appendChild(fix);
          view.appendChild(bar);
        }
      };
      bPrev.addEventListener('click', showPrev);
      bCode.addEventListener('click', () => { tabSeq++; bPrev.setAttribute('aria-pressed', 'false'); bCode.setAttribute('aria-pressed', 'true'); this.showText(view, url, { ...k, kind: 'code', ext: isMmd ? 'text' : 'js' }, copy, signal); });
      copy.hidden = false;
      showPrev();
      return;
    }
    // 2026-11-28 parity: Office and OpenDocument files show as they look (LibreOffice renders a PDF; Claude's file
    // previews, ha-15520349:59), with the text view one click away; a deck can be presented full screen
    const RENDER = ['docx', 'doc', 'pptx', 'ppt', 'xlsx', 'xls', 'odt', 'odp', 'ods', 'rtf'];
    const ext2 = (f.path.split('.').pop() || '').toLowerCase();
    if (RENDER.includes(ext2)) {
      const rurl = f.upload ? `/api/uploads/${encodeURIComponent(f.upload)}/render`
        : `/api/threads/${encodeURIComponent(this.threadId)}/render/${f.path.split('/').map(encodeURIComponent).join('/')}`;
      const tabs = el('div', 'pn-seg');
      const deck = ['pptx', 'ppt', 'odp'].includes(ext2);
      const bLook = el('button', 'pn-seg-b', deck ? 'Slides' : 'As it looks'), bText = el('button', 'pn-seg-b', 'Text');
      bLook.type = bText.type = 'button';
      tabs.append(bLook, bText);
      this.body.insertBefore(tabs, view);
      // 2026-11-29: a deck opens as slides with thumbnails and Present (artifacts2.js slideViewer, Claude Slides,
      // ha-17153992:86,100-108) instead of the browser's PDF viewer; other Office files keep the rendered PDF
      const surl = f.upload ? `/api/uploads/${encodeURIComponent(f.upload)}/slides`
        : `/api/threads/${encodeURIComponent(this.threadId)}/slides/${f.path.split('/').map(encodeURIComponent).join('/')}`;
      let tabSeq = 0;
      const look = async () => {
        const seq = ++tabSeq;
        bLook.setAttribute('aria-pressed', 'true'); bText.setAttribute('aria-pressed', 'false'); view.textContent = '';
        try { if (deck) await slideViewer(view, surl, { signal }); else await officeRendered(view, rurl, { signal }); }
        catch (e) { if (e.name !== 'AbortError' && seq === tabSeq && view.isConnected) { view.textContent = ''; view.appendChild(empty('fileWarning', 'Could not render this file', String(e.message || e) + ' The text view still works.')); } }
      };
      const text = async () => {
        const seq = ++tabSeq;
        bLook.setAttribute('aria-pressed', 'false'); bText.setAttribute('aria-pressed', 'true'); view.textContent = '';
        try { if (await officePreview(view, url, k.ext, { signal })) return; } catch (e) { if (e.name === 'AbortError') return; }
        if (seq === tabSeq && view.isConnected) view.appendChild(empty('file', 'No text view for this file', 'Use “As it looks”, or download it.'));
      };
      bLook.addEventListener('click', look); bText.addEventListener('click', text);
      look();
      return;
    }
    // 2026-11-18: Word, Excel and PowerPoint files show their text, tables and sheets (js/ooxml.js)
    if (['docx', 'xlsx', 'pptx'].includes(k.ext)) {
      try { if (await officePreview(view, url, k.ext, { signal })) return; }
      catch (e) { if (e.name !== 'AbortError' && view.isConnected) view.appendChild(empty('fileWarning', 'Could not show this file', 'Download it to open it in another app.')); return; }
    }
    if (!textual) { view.appendChild(empty('file', 'No preview for this file type', 'Download it to open it in another app.')); return; }
    await this.showText(view, url, k, copy, signal);
  }

  async showText(view, url, k, copy, signal) {
    view.textContent = '';
    view.appendChild(el('div', 'an-skeleton pn-skel'));
    let text = '';
    try {
      const res = await fetch(url, { credentials: 'same-origin', signal });
      if (!res.ok) throw new Error(res.status);
      text = await res.text();
    } catch (e) { if (e.name !== 'AbortError' && view.isConnected) { view.textContent = ''; view.appendChild(empty('fileWarning', 'Could not load this file', 'It may have been removed.')); } return; }
    if (signal?.aborted || !view.isConnected) return;
    view.textContent = '';
    copy.onclick = async () => { if (await copyText(text)) toast('Copied'); else toast('Could not copy'); };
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

// ---- keyed DOM reconciliation for the live Details view (see Panel.render)
function sameNode(a, b) {
  if (a.nodeType !== b.nodeType) return false;
  if (a.nodeType !== 1) return true;
  if (a.tagName !== b.tagName) return false;
  const ka = a.getAttribute('data-key'), kb = b.getAttribute('data-key');
  if (ka || kb) return ka === kb;
  return a.className === b.className;
}
function patchNode(o, n) {
  if (o.nodeType !== 1) { if (o.nodeValue !== n.nodeValue) o.nodeValue = n.nodeValue; return; }
  if (o.isEqualNode(n)) return;
  for (const at of [...o.attributes]) if (!n.hasAttribute(at.name)) o.removeAttribute(at.name);
  for (const at of [...n.attributes]) if (o.getAttribute(at.name) !== at.value) o.setAttribute(at.name, at.value);
  if ('disabled' in o && o.disabled !== n.disabled) o.disabled = n.disabled;
  morphKids(o, n);
}
function morphKids(from, to) {
  const kids = [...to.childNodes];
  kids.forEach((n, i) => {
    const o = from.childNodes[i];
    if (!o) from.appendChild(n);
    else if (sameNode(o, n)) patchNode(o, n);
    else from.replaceChild(n, o);
  });
  while (from.childNodes.length > kids.length) from.lastChild.remove();
}
