// One chat message in the DOM. The assistant message is updated in place while it streams:
// text segments that did not change keep their DOM nodes, widgets are drawn once (never re-created per token).
import { t, citationLabel, errorMessage, verifyLabelText } from './i18n.js';
import { splitSegments, streamSafeText, renderTextInto, hasTamil } from './markdown.js';
import { aiMark, icon, logo } from '../brand/js/brand.js';
import { linkChips, decorateAnswer } from './pages.js';   // ARCNAVE: page panel

// status line key -> AI-state animation (board States-Polish: the seed becomes the tool). 32 px is the chat size.
const MARK_FOR = { statusSearching: 'searching', statusQueue: 'reading', statusReading: 'reading', statusThinking: 'thinking',
  statusThinkingLong: 'thinking', statusThink: 'thinking', statusWriting: 'writing', statusDrawing: 'creating', statusReconnecting: 'searching' };

// ARCNAVE: helpline numbers in a care card become tel: links (the same numbers index.html links in the empty state)
const HELPLINES = /\b(14416|1098|112)\b/g;
export function linkifyHelplines(root) {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const nodes = [];
  let n;
  while ((n = walker.nextNode())) if (HELPLINES.test(n.nodeValue) && !n.parentElement.closest('a, code, pre')) nodes.push(n);
  for (const node of nodes) {
    const frag = document.createDocumentFragment();
    let last = 0;
    node.nodeValue.replace(HELPLINES, (m, _num, i) => {
      frag.appendChild(document.createTextNode(node.nodeValue.slice(last, i)));
      const a = document.createElement('a'); a.href = 'tel:' + m; a.className = 'help-tel'; a.textContent = m;
      frag.appendChild(a);
      last = i + m.length;
      return m;
    });
    frag.appendChild(document.createTextNode(node.nodeValue.slice(last)));
    node.replaceWith(frag);
  }
}

function el(tag, cls, text) {
  const n = document.createElement(tag);
  if (cls) n.className = cls;
  if (text != null) n.textContent = text;
  return n;
}

/* ARCNAVE: raw chat mode (body.raw-chat) look. A text segment is re-rendered on every streamed frame, so each block
   (paragraph, step, table row, maths, code) keeps the time it first appeared in `born` and its entry animation resumes
   from there instead of restarting. Blocks that arrive together are staggered. Steps (ol) count from the list's own
   start; a paragraph that opens with "Example" / "உதாரணம்" becomes a card with the blocks that belong to it. */
const ENTER_MS = 480, STAGGER_MS = 90;
const BLOCKS = ':scope > :not(ol):not(ul):not(.table-scroll), li, tr';
const EXAMPLE = /^[^\p{L}\p{N}]*(real[- ]?life example|example|e\.g\.|for example|எளிய உதாரணம்|உதாரணம்|எடுத்துக்காட்டு)/iu;

function liven(node, segIndex, born) {
  const now = performance.now();
  let fresh = 0;
  node.querySelectorAll(BLOCKS).forEach((b, j) => {
    const key = segIndex + ':' + j;
    if (!born.has(key)) born.set(key, now + Math.min(fresh++, 6) * STAGGER_MS);
    const age = now - born.get(key);
    if (age < ENTER_MS) { b.classList.add('an-in'); b.style.animationDelay = `${-Math.round(age)}ms`; }
  });
  node.querySelectorAll('ol').forEach((ol) => { ol.style.counterReset = `step ${(ol.start || 1) - 1}`; });
  [...node.children].forEach((head) => {
    if (head.parentNode !== node || !/^(P|H[1-6])$/.test(head.tagName)) return;   // already moved into a card
    if (!EXAMPLE.test(head.textContent)) return;
    const card = el('div', 'ex-card' + (/^\s*\p{Extended_Pictographic}/u.test(head.textContent) ? '' : ' ex-mark'));
    head.before(card);
    card.appendChild(head);
    for (let k = 0; k < 6; k++) {                              // the example's own lines, up to the next section
      const nx = card.nextElementSibling;
      if (!nx || /^(H[1-6]|HR)$/.test(nx.tagName) || EXAMPLE.test(nx.textContent)) break;
      if (nx.tagName === 'P' && nx.firstElementChild && nx.firstElementChild.tagName === 'STRONG'
          && nx.textContent.trim().startsWith(nx.firstElementChild.textContent.trim())) break;  // a new bold-led section
      card.appendChild(nx);
    }
  });
}

export function createUserMessage(text, attachments) {
  const root = el('article', 'msg msg-user');
  const bubble = el('div', 'bubble', text);
  if (hasTamil(text)) bubble.lang = 'ta';
  root.appendChild(bubble);
  if (attachments && attachments.length) {
    const row = el('div', 'att-row');
    attachments.forEach((a) => {
      const chip = el('span', 'att-chip');
      const ico = el('span', 'att-ico'); ico.appendChild(icon(a.kind === 'photo' ? 'image' : 'fileText', { size: 16 })); chip.appendChild(ico);
      chip.appendChild(el('span', 'att-name', a.file.name));
      row.appendChild(chip);
    });
    root.appendChild(row);
  }
  return root;
}

/* ARCNAVE: raw chat mode only. A ```widget:html block (illustrations, scenes, own simulations: anything the declarative
   types cannot draw) runs in a sandboxed iframe: scripts only, opaque origin (no access to this page, its cookies or
   storage), no popups, forms or navigation, and a CSP with default-src 'none' so it cannot load or send anything
   (offline). It may only post its height back. Never shown in the student pipeline UI. */
const HTML_CSP = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; media-src data: blob:";
const HTML_MAX = 60000;
const sandboxes = new Set();
window.addEventListener('message', (e) => {
  const h = e.data && e.data.arcnaveHeight;
  if (typeof h !== 'number') return;
  sandboxes.forEach((f) => { if (f.contentWindow === e.source) f.style.height = Math.max(60, Math.min(1400, Math.ceil(h))) + 'px'; });
});

function drawSandbox(slot, src) {
  if (src.length > HTML_MAX) { slot.appendChild(el('p', 'widget-missing', t('unavailable'))); return; }
  const dark = document.documentElement.dataset.theme === 'dark';
  const head = `<!doctype html><meta http-equiv="Content-Security-Policy" content="${HTML_CSP}"><meta charset="utf-8">` +
    `<meta name="color-scheme" content="${dark ? 'dark' : 'light'}">` +
    `<style>html{overflow:hidden}html,body{margin:0;background:transparent;color:${dark ? '#e6ece9' : '#1d2422'};font-family:system-ui,sans-serif}</style>`;
  const tail = '<script>(function(){var b=document.body;function p(){parent.postMessage({arcnaveHeight:Math.max(b.scrollHeight,b.offsetHeight)+2},"*")}' +
    'try{new ResizeObserver(p).observe(b)}catch(e){}addEventListener("load",p);p();setTimeout(p,300)})()<\/script>';
  const f = el('iframe', 'html-widget');
  f.setAttribute('sandbox', 'allow-scripts');                  // no allow-same-origin / popups / forms / top navigation
  f.setAttribute('referrerpolicy', 'no-referrer');
  f.setAttribute('loading', 'lazy');
  f.title = 'Interactive example';
  f.style.height = '320px';
  f.srcdoc = head + src + tail;                                 // the CSP meta comes first, before any model markup
  sandboxes.add(f);
  slot.appendChild(f);
}

function drawWidget(slot, seg) {
  if (seg.type === 'html') {                                    // ARCNAVE
    if (document.body.classList.contains('raw-chat')) drawSandbox(slot, seg.src);
    else slot.appendChild(el('p', 'widget-missing', t('unavailable')));
    return;
  }
  let spec = seg.src;
  try {
    const parsed = JSON.parse(seg.src);
    // contract: the JSON `type` must equal the fence type, otherwise the widget is invalid -> caption only
    spec = parsed && typeof parsed === 'object' && parsed.type === seg.type ? parsed : { caption: parsed && parsed.caption };
  } catch (e) { /* leave the raw text: the renderer shows the fallback */ }
  try { window.ArcNaveWidgets.render(slot, spec); }
  catch (e) { slot.textContent = ''; slot.appendChild(el('p', 'widget-missing', t('unavailable'))); }
}

export class AssistantMessage {
  constructor() {
    this.root = el('article', 'msg msg-bot');
    const head = el('div', 'msg-head');
    this.mark = aiMark('searching', { size: 32 });
    head.appendChild(this.mark.el);
    head.appendChild(el('span', 'who', t('appName')));
    this.root.appendChild(head);
    this.statusEl = el('div', 'msg-status');
    this.statusEl.setAttribute('role', 'status');
    this.bodyEl = el('div', 'msg-body');
    this.bannerEl = el('div', 'msg-banner');
    this.basisEl = el('div', 'msg-basis');
    this.notesEl = el('div', 'msg-notes');
    this.sourcesEl = el('div', 'msg-sources');
    this.errorEl = el('div', 'msg-error');
    this.root.append(this.statusEl, this.bannerEl, this.bodyEl, this.basisEl, this.notesEl, this.sourcesEl, this.errorEl);
    [this.statusEl, this.bannerEl, this.bodyEl, this.basisEl, this.notesEl, this.sourcesEl, this.errorEl].forEach((n) => { n.hidden = true; });
    this.segs = [];
    this.text = '';
    this.statusKey = null;
    this.statusParams = null;
  }

  /** key = i18n key (re-translated when the UI language changes) or null to clear. */
  setStatus(key, params) {
    this.statusKey = key; this.statusParams = params || null;
    this.statusEl.textContent = key ? t(key, params) : '';
    this.statusEl.hidden = !key;
    if (key && MARK_FOR[key]) this.mark.set(MARK_FOR[key]);
  }
  retranslate() {
    if (this.statusKey) this.statusEl.textContent = t(this.statusKey, this.statusParams);
    if (this.bannerKey) this.setBanner(this.bannerKey);
    this.pendingNotes && this.renderNotes();
    if (this.errorInfo) this.renderError();
    if (this.citations) this.setCitations(this.citations);
    this.root.querySelector('.who').textContent = t('appName');
    if (this.abstainTitle) this.setTitle(t('abstainTitle'));
    this.root.querySelectorAll('.widget-pending').forEach((n) => { n.textContent = t('statusDrawing'); });
    if (this.careHead) {
      this.careHead.textContent = t(/refus|inject|sexual|bully|abus/i.test(this.careReason) ? 'refuseTitle' : /throttle/i.test(this.careReason) ? 'throttleTitle' : 'careTitle');
      this.careSub.textContent = t('careHelp');
    }
  }

  /** A note ABOVE the answer text (e.g. 'this is a textbook excerpt, the model is unavailable'). key = i18n key or null. */
  setBanner(key) {
    this.bannerKey = key;
    this.bannerEl.textContent = '';
    if (key) this.bannerEl.appendChild(el('p', 'note note-' + key, t(key)));
    this.bannerEl.hidden = !key;
  }

  /** Streaming started: the mark writes. */
  setTyping(on) { if (on) this.mark.set('writing'); }

  /** Turn finished (any outcome but an error): 'done' stamp for a moment, then the resting logo. */
  finish() {
    this.mark.set('done');
    this.doneTimer = setTimeout(() => { this.mark.el.replaceWith(this.restMark = logo(32, 'idle')); }, 2600);
  }

  /** Render the answer text. While streaming only the safe prefix is shown (no half-typed math / table / widget). */
  setText(text, streaming) {
    this.text = text;
    let segs = splitSegments(text, streaming);
    if (streaming) {
      const last = segs[segs.length - 1];
      if (last && last.kind === 'text') {
        const safe = streamSafeText(last.src);
        if (safe) last.src = safe; else segs.pop();
      }
    }
    segs = segs.filter((s) => s.kind !== 'text' || s.src.trim());
    segs.forEach((seg, i) => {
      const key = seg.kind + '|' + (seg.type || '') + '|' + (seg.src || '');
      const old = this.segs[i];
      if (old && old.key === key) return;
      let node;
      if (seg.kind === 'text') {
        node = old && old.kind === 'text' ? old.node : el('div', 'md');
        renderTextInto(node, seg.src);
        if (hasTamil(seg.src)) node.lang = 'ta'; else node.removeAttribute('lang');
        if (document.body.classList.contains('raw-chat')) liven(node, i, this.born || (this.born = new Map()));   // ARCNAVE
      } else if (seg.kind === 'widget') {
        node = el('div', 'widget-slot');
        drawWidget(node, seg);
      } else {
        node = el('div', 'widget-pending', t('statusDrawing'));
      }
      if (old) { if (old.node !== node) old.node.replaceWith(node); }
      else this.bodyEl.appendChild(node);
      this.segs[i] = { key, kind: seg.kind, node };
    });
    while (this.segs.length > segs.length) this.segs.pop().node.remove();
    this.bodyEl.hidden = this.segs.length === 0;
    // ARCNAVE 2026-11-07 (UI audit U46): in a care card the helpline numbers are tappable, like the 14416 link in the
    // empty state and the menu (Claude's crisis banner links its helplines; support.claude.com 13171706)
    if (!streaming && this.root.classList.contains('care')) linkifyHelplines(this.bodyEl);
  }

  /** answer_basis 'general' (closed-book answer, no citations): the "please verify" label. verify_label '' = no label (chit-chat, maths),
   *  'optional' = small and muted, 'required' = visible with an icon. Language = the answer's (Tamil script -> ta), else the chat medium. */
  setBasis(basis, verifyLabel, answer, medium) {
    this.basisEl.textContent = '';
    this.basisEl.hidden = true;
    if (basis !== 'general' || (verifyLabel !== 'optional' && verifyLabel !== 'required')) return;
    const lang = hasTamil(answer) ? 'ta' : (medium === 'ta' ? 'ta' : 'en');
    const p = el('p', 'basis basis-' + verifyLabel);
    if (verifyLabel === 'required') { const ic = icon('info', { size: 16 }); ic.style.cssText = 'vertical-align:-3px;margin-right:6px'; p.appendChild(ic); }
    p.appendChild(document.createTextNode(verifyLabelText(lang, verifyLabel)));
    p.lang = lang;
    this.basisEl.appendChild(p);
    this.basisEl.hidden = false;
  }

  setAbstain() { this.root.classList.add('abstain'); this.setTitle(t('abstainTitle')); }

  /** Safety layer reply (refusal, support, crisis care, cool-down): shown in full in a supportive card, never hidden. */
  setCare(reason) {
    this.root.classList.add('care');
    this.careReason = reason || '';
    const head = el('div', 'care-title');
    head.appendChild(icon('heartHandshake', { size: 18 }));
    this.careHead = el('span', null, t(/refus|inject|sexual|bully|abus/i.test(this.careReason) ? 'refuseTitle' : /throttle/i.test(this.careReason) ? 'throttleTitle' : 'careTitle'));
    head.appendChild(this.careHead);
    this.root.insertBefore(head, this.bodyEl);
    this.careSub = el('p', 'care-sub', t('careHelp'));
    this.root.insertBefore(this.careSub, this.notesEl);
    this.careTitleEl = head;
  }
  setTitle(text) {
    let h = this.root.querySelector('.abstain-title');
    if (!h) { h = el('div', 'abstain-title'); this.root.insertBefore(h, this.bodyEl); }
    h.textContent = text;
    this.abstainTitle = true;
  }

  /** notes = [{kind: 'coverageLow'|'cutOff'|'widgetStripped'|'stopped'|'partialKept'}] */
  setNotes(kinds) { this.pendingNotes = kinds; this.renderNotes(); }
  renderNotes() {
    this.notesEl.textContent = '';
    (this.pendingNotes || []).forEach((k) => {
      const p = el('p', 'note note-' + k);
      const ic = icon(k === 'stopped' ? 'square' : 'info', { size: 15 }); ic.style.cssText = 'vertical-align:-3px;margin-right:6px';
      p.append(ic, document.createTextNode(t(k)));
      this.notesEl.appendChild(p);
    });
    this.notesEl.hidden = !this.notesEl.childNodes.length;
  }

  setCitations(list) {
    this.citations = list;
    this.sourcesEl.textContent = '';
    if (!list || !list.length) { this.sourcesEl.hidden = true; return; }
    this.sourcesEl.hidden = false;
    this.sourcesEl.appendChild(el('span', 'sources-label', t('sources')));
    const ul = el('ul', 'chips');
    const seen = new Set();
    list.forEach((c) => {
      const label = citationLabel(c);
      if (!label || seen.has(label)) return;
      seen.add(label);
      const li = el('li', 'chip');
      const ci = el('span', 'chip-ico'); ci.appendChild(icon('bookOpen', { size: 13 })); li.appendChild(ci);
      li.appendChild(document.createTextNode(label));
      if (c.book) li.title = c.book;
      ul.appendChild(li);
    });
    this.sourcesEl.appendChild(ul);
    linkChips(ul, list);
  }

  /** ARCNAVE: after the final text, page buttons for "[p. 112]" references and the example box style. */
  decorate(citations) { decorateAnswer(this.bodyEl, citations || [], ['Example', 'உதாரணம்']); }

  /** info = {code, retryAfter, partialSaved, retryLabel}; onRetry = () => void (null = no retry button).
   *  Friendly, localized; the server's own text is never shown. */
  setError(info, onRetry) {
    this.errorInfo = info; this.onRetry = onRetry;
    this.mark.set('error');
    this.renderError();
  }
  renderError() {
    const { code, retryAfter, partialSaved, retryLabel } = this.errorInfo;
    this.errorEl.hidden = false;
    this.errorEl.textContent = '';
    this.errorEl.setAttribute('role', 'alert');
    const ep = el('p', 'err-text');
    const eic = icon('alert', { size: 16 }); eic.style.cssText = 'vertical-align:-3px;margin-right:6px';
    ep.append(eic, document.createTextNode(errorMessage(code)));
    this.errorEl.appendChild(ep);
    if (this.hasPartial()) this.errorEl.appendChild(el('p', 'err-sub', t(partialSaved ? 'cutShort' : 'partialKept')));
    if (this.onRetry) {
      const label = t(retryLabel || 'retry');
      const b = el('button', 'an-btn an-btn--secondary', label);
      b.type = 'button';
      b.addEventListener('click', () => { clearInterval(this.timer); this.onRetry(); });
      this.errorEl.appendChild(b);
      const wait = Math.ceil(Number(retryAfter) || 0);
      if (wait > 0) {
        let left = wait;
        b.disabled = true; b.textContent = t('retryIn', { s: left });
        clearInterval(this.timer);
        this.timer = setInterval(() => {
          left -= 1;
          if (left <= 0) { clearInterval(this.timer); b.disabled = false; b.textContent = label; }
          else b.textContent = t('retryIn', { s: left });
        }, 1000);
      }
    }
  }
  hasPartial() { return this.segs.length > 0; }
  dispose() { clearInterval(this.timer); clearTimeout(this.doneTimer); this.mark.destroy(); }
}
