// Markdown -> safe DOM. The model's text is untrusted: marked makes HTML, then only a short list of plain tags and
// attributes is kept (no scripts, styles, forms, frames, event handlers or outside pictures). Maths ($…$, $$…$$,
// \(…\), \[…\]) is taken out before marked and drawn by KaTeX afterwards; KaTeX loads the first time maths appears.
import { h, icon, copyText } from './util.js';
import { picture } from './picture.js';

const TAGS = new Set(['P', 'BR', 'HR', 'STRONG', 'B', 'EM', 'I', 'DEL', 'S', 'U', 'SUB', 'SUP', 'CODE', 'PRE', 'BLOCKQUOTE', 'UL', 'OL', 'LI',
  'H1', 'H2', 'H3', 'H4', 'H5', 'H6', 'TABLE', 'THEAD', 'TBODY', 'TR', 'TH', 'TD', 'A', 'IMG', 'SPAN', 'DIV', 'KBD', 'MARK', 'DETAILS', 'SUMMARY', 'INPUT']);
const DROP_WITH_CONTENT = new Set(['SCRIPT', 'STYLE', 'IFRAME', 'OBJECT', 'EMBED', 'TEMPLATE', 'NOSCRIPT', 'SVG', 'MATH', 'FORM', 'TEXTAREA', 'SELECT', 'BUTTON', 'LINK', 'META', 'BASE', 'TITLE', 'HEAD']);
const OPEN = '', CLOSE = '';

function clean(root) {
  for (const n of [...root.childNodes]) {
    if (n.nodeType === Node.TEXT_NODE) continue;
    if (n.nodeType !== Node.ELEMENT_NODE) { n.remove(); continue; }
    const tag = n.tagName;
    if (DROP_WITH_CONTENT.has(tag)) { n.remove(); continue; }
    if (!TAGS.has(tag)) { clean(n); n.replaceWith(...n.childNodes); continue; }
    for (const a of [...n.attributes]) {
      const k = a.name.toLowerCase(), v = a.value;
      let keep = false;
      if (tag === 'A' && k === 'href') keep = /^(https?:|mailto:)/i.test(v.trim());
      else if (tag === 'IMG' && k === 'src') keep = /^data:image\/(png|jpeg|gif|webp);base64,/i.test(v.trim());
      else if (tag === 'IMG' && k === 'alt') keep = true;
      else if (tag === 'CODE' && k === 'class') keep = /^language-[\w+-]+$/.test(v);
      else if ((tag === 'TH' || tag === 'TD') && k === 'align') keep = /^(left|right|center)$/.test(v);
      else if (tag === 'OL' && k === 'start') keep = /^\d+$/.test(v);
      else if (tag === 'INPUT' && (k === 'type' || k === 'checked' || k === 'disabled')) keep = k !== 'type' || v === 'checkbox';
      if (!keep) n.removeAttribute(a.name);
    }
    if (tag === 'INPUT') { if (n.getAttribute('type') !== 'checkbox') { n.remove(); continue; } n.disabled = true; }
    if (tag === 'IMG' && !n.getAttribute('src')) { n.replaceWith(document.createTextNode(n.getAttribute('alt') || '')); continue; }
    if (tag === 'A') { n.target = '_blank'; n.rel = 'noopener noreferrer'; if (!n.getAttribute('href')) { n.replaceWith(...n.childNodes); continue; } }
    clean(n);
  }
}

/** Take maths out of the text (never inside code), leaving a marker per formula. */
function liftMath(src, bag) {
  return src.split(/(```[\s\S]*?(?:```|$)|`[^`\n]*`)/g).map((part, i) => {
    if (i % 2) return part;                                           // code: untouched
    const put = (tex, display) => { bag.push({ tex, display }); return OPEN + (bag.length - 1) + CLOSE; };
    return part
      .replace(/\$\$([\s\S]+?)\$\$/g, (_, t) => put(t, true))
      .replace(/\\\[([\s\S]+?)\\\]/g, (_, t) => put(t, true))
      .replace(/\\\(([\s\S]+?)\\\)/g, (_, t) => put(t, false))
      .replace(/(^|[^\\$\w])\$([^\s$](?:[^$\n]*?[^\s$\\])?)\$(?![\w$])/g, (_, pre, t) => pre + put(t, false));
  }).join('');
}

let katexLoad = null;
function needKatex() {
  if (window.katex) return Promise.resolve();
  if (!katexLoad) {
    katexLoad = new Promise((ok, bad) => {
      const css = document.getElementById('katex-css'); if (css) css.media = 'all';
      const s = document.createElement('script'); s.src = '/static/vendor/katex/katex.min.js';
      s.onload = ok; s.onerror = bad; document.head.append(s);
    });
  }
  return katexLoad;
}

function drawMath(span) {
  try { span.innerHTML = window.katex.renderToString(span.dataset.tex, { displayMode: span.classList.contains('math-block'), throwOnError: false, output: 'html', maxSize: 20, maxExpand: 200 }); }
  catch (e) { span.textContent = span.dataset.tex; }
}

function placeMath(root, bag) {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const hits = [];
  while (walker.nextNode()) if (walker.currentNode.nodeValue.includes(OPEN)) hits.push(walker.currentNode);
  const spans = [];
  for (const t of hits) {
    const frag = document.createDocumentFragment();
    t.nodeValue.split(new RegExp(OPEN + '(\\d+)' + CLOSE)).forEach((piece, i) => {
      if (i % 2 === 0) { if (piece) frag.append(piece); return; }
      const m = bag[Number(piece)]; if (!m) return;
      const s = h('span', { class: m.display ? 'math math-block' : 'math', 'data-tex': m.tex, text: m.tex });
      spans.push(s); frag.append(s);
    });
    t.replaceWith(frag);
  }
  if (!spans.length) return;
  if (window.katex) spans.forEach(drawMath); else needKatex().then(() => spans.forEach((s) => s.isConnected && drawMath(s))).catch(() => {});
}

/** "[book or file p.12]" in an answer is its evidence: shown as a small bookmark, not as loose brackets. */
function markCitations(root) {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const hits = [];
  const rx = /\[([^\[\]\n]{2,90}?),? p(?:p|g)?\.? ?(\d+(?:\s?[-–]\s?\d+)?)\]/g;
  while (walker.nextNode()) {
    const n = walker.currentNode;
    if (n.nodeValue.includes(' p') && !n.parentElement?.closest('code, pre, a, .math')) hits.push(n);
  }
  for (const t of hits) {
    const s = t.nodeValue;
    let last = 0, m, frag = null;
    rx.lastIndex = 0;
    while ((m = rx.exec(s))) {
      frag = frag || document.createDocumentFragment();
      if (m.index > last) frag.append(s.slice(last, m.index));
      frag.append(h('span', { class: 'cite', title: `${m[1]}, page ${m[2]}` }, h('b', { text: m[1] }), ' p. ' + m[2]));
      last = m.index + m[0].length;
    }
    if (frag) { if (last < s.length) frag.append(s.slice(last)); t.replaceWith(frag); }
  }
}

function dress(root) {
  markCitations(root);
  for (const pre of root.querySelectorAll('pre')) {
    const code = pre.querySelector('code');
    const lang = code && (code.className.match(/language-([\w+-]+)/) || [])[1];
    const box = h('div', { class: 'code' });
    const b = h('button', { class: 'code-copy', type: 'button', 'aria-label': 'Copy code', onclick: (e) => copyText(pre.textContent, e.currentTarget) }, icon('copy', 14), h('span', { text: 'Copy' }));
    pre.replaceWith(box); box.append(h('div', { class: 'code-head' }, h('span', { text: lang || 'text' }), b), pre);
  }
  for (const t of root.querySelectorAll('table')) { const w = h('div', { class: 'table-wrap' }); t.replaceWith(w); w.append(t); }
}

/** Put each picture (a ```widget:html block, taken out before marked) where its marker paragraph is. */
function placePictures(root, pics) {
  if (!pics.length) return;
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const hits = [];
  while (walker.nextNode()) if (walker.currentNode.nodeValue.includes(OPEN + 'P')) hits.push(walker.currentNode);
  for (const t of hits) {
    const m = new RegExp(OPEN + 'P(\\d+)' + CLOSE).exec(t.nodeValue);
    const host = t.parentElement && t.parentElement.tagName === 'P' ? t.parentElement : t;
    if (m && pics[Number(m[1])] != null) host.replaceWith(picture(pics[Number(m[1])])); else host.remove();
  }
}

/** Markdown text -> a DocumentFragment that is safe to put in the page. */
function extractWidgetHtml(raw, pics) {
  const lines = raw.split(/\r?\n/);
  const out = [];
  let inFence = false, fenceChar = '', fenceLen = 0, inWidget = false, widgetBuf = [];
  for (const line of lines) {
    if (!inFence) {
      const m = /^[ ]{0,3}(`{3,}|~{3,})[ \t]*([^\s`~]*)/.exec(line);
      if (m) {
        inFence = true; fenceChar = m[1][0]; fenceLen = m[1].length;
        if (fenceChar === '`' && m[2] === 'widget:html') { inWidget = true; widgetBuf = []; continue; }
      }
      out.push(line);
    } else {
      const close = new RegExp(`^[ ]{0,3}${fenceChar}{${fenceLen},}[ \\t]*$`).test(line);
      if (close) {
        inFence = false;
        if (inWidget) {
          pics.push(widgetBuf.join('\n'));
          out.push('', `${OPEN}P${pics.length - 1}${CLOSE}`, '');
          inWidget = false; widgetBuf = [];
          continue;
        }
      }
      if (inWidget) widgetBuf.push(line); else out.push(line);
    }
  }
  if (inWidget && widgetBuf.length) { out.push('```widget:html', ...widgetBuf); }
  return out.join('\n');
}

export function render(src) {
  const bag = [], pics = [];
  const safeSrc = String(src || '').replace(/[\uE000\uE001]/g, '');
  const text = extractWidgetHtml(safeSrc, pics);
  const html = window.marked.parse(liftMath(text, bag), { gfm: true, breaks: false });
  const tpl = document.createElement('template');
  tpl.innerHTML = html;
  clean(tpl.content);
  placeMath(tpl.content, bag);
  placePictures(tpl.content, pics);
  for (const el of tpl.content.querySelectorAll('p, li, td, th, h1, h2, h3, h4, h5, h6, blockquote')) {
    if (/[\u0B80-\u0BFF]/.test(el.textContent || '')) el.setAttribute('lang', 'ta');
  }
  dress(tpl.content);
  return tpl.content;
}

/** Where a streaming text can be cut so that everything before it will not change: the last blank line that is not
 *  inside a code fence or a display formula. */
export function settledCut(text, from) {
  let cut = -1, i = text.lastIndexOf('\n\n');
  while (i > from) {
    const head = text.slice(0, i);
    const fences = (head.match(/^```/gm) || []).length, dollars = (head.match(/\$\$/g) || []).length;
    const next = text.slice(i + 2, i + 8);
    const inList = /^(\s*([-*+]|\d+[.)])\s|\s{2,}\S|\|)/.test(next);          // a list or table still growing
    if (fences % 2 === 0 && dollars % 2 === 0 && !inList) { cut = i + 2; break; }
    i = text.lastIndexOf('\n\n', i - 1);
  }
  return cut;
}
