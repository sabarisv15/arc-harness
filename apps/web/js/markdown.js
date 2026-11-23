// Answer text -> segments -> DOM.  Markdown (marked, GFM) + KaTeX ($..$, $$..$$, \(..\), \[..\]) + widget fences.
// Needs the globals `marked` (vendor/marked.umd.js) and `katex` (vendor/katex/katex.min.js).
// Raw HTML in model text is never interpreted: it is escaped. Links are limited to http(s)/mailto, images are dropped.

const FENCE_OPEN = /^ {0,3}```widget:([a-z_]+)[ \t]*$/;
const FENCE_CLOSE = /^ {0,3}```[ \t]*$/;
const PH_OPEN = '', PH_CLOSE = '';
const PH_RE = /(\d+)/g;

/* ------------------------------------------------------------------ segments */

/**
 * Split answer text into [{kind:'text', src}, {kind:'widget', type, src, complete}].
 * streaming=true: an unclosed widget fence is returned as {kind:'pending'} (nothing of its JSON is shown) and the
 * partial text before it is kept; the text after the opening fence is never rendered until the fence closes.
 */
export function splitSegments(text, streaming) {
  const lines = text.split('\n');
  const out = [];
  let buf = [];
  const flush = () => { if (buf.length) { out.push({ kind: 'text', src: buf.join('\n') }); buf = []; } };
  let i = 0;
  let inCode = false;                                         // ordinary ``` code fence: do not look for widgets inside
  while (i < lines.length) {
    const line = lines[i];
    if (!inCode) {
      const m = FENCE_OPEN.exec(line);
      if (m) {
        let j = i + 1;
        while (j < lines.length && !FENCE_CLOSE.test(lines[j])) j++;
        const closed = j < lines.length;
        flush();
        if (closed) out.push({ kind: 'widget', type: m[1], src: lines.slice(i + 1, j).join('\n') });
        else if (streaming) out.push({ kind: 'pending', type: m[1] });
        else out.push({ kind: 'widget', type: m[1], src: lines.slice(i + 1).join('\n') });
        i = closed ? j + 1 : lines.length;
        continue;
      }
    }
    if (/^ {0,3}(```|~~~)/.test(line)) inCode = !inCode;
    buf.push(line);
    i++;
  }
  flush();
  return out;
}

/* ------------------------------------------------------------------ math scanning */

/** Walk text and report `$`-math spans, skipping fenced code, inline code and escaped dollars. */
function scanMath(src) {
  const spans = [];                                           // {start, end, display, body}   end is exclusive
  let i = 0;
  const n = src.length;
  let lineStart = true;
  while (i < n) {
    const c = src[i];
    if (lineStart && /^ {0,3}(```|~~~)/.test(src.slice(i, i + 8))) {         // fenced code block: skip to its closing fence
      const fence = /(```|~~~)/.exec(src.slice(i, i + 8))[1];
      const nl = src.indexOf('\n', i);
      if (nl < 0) break;
      const close = src.indexOf('\n' + fence, nl);
      if (close < 0) { i = n; break; }
      const nl2 = src.indexOf('\n', close + 1);
      i = nl2 < 0 ? n : nl2;
      lineStart = false;
      continue;
    }
    lineStart = c === '\n';
    if (c === '\\' && (src[i + 1] === '[' || src[i + 1] === '(')) {   // ARCNAVE: \[..\] and \(..\) too (Qwen3.8 writes these)
      const display = src[i + 1] === '[';
      const end = src.indexOf(display ? '\\]' : '\\)', i + 2);
      if (end < 0) { spans.push({ start: i, end: n, display, body: src.slice(i + 2), open: true }); break; }
      if (display || src.slice(i + 2, end).indexOf('\n\n') < 0) {   // inline math never crosses a blank line
        spans.push({ start: i, end: end + 2, display, body: src.slice(i + 2, end) });
        i = end + 2; continue;
      }
    }
    if (c === '\\') { i += 2; continue; }                      // \$ and other escapes
    if (c === '`') {                                           // inline code (same run length closes it)
      let k = i; while (src[k] === '`') k++;
      const run = src.slice(i, k);
      const end = src.indexOf(run, k);
      if (end >= 0) { i = end + run.length; continue; }
      i = k; continue;
    }
    if (c === '$') {
      if (src[i + 1] === '$') {                                // display
        const end = src.indexOf('$$', i + 2);
        if (end < 0) { spans.push({ start: i, end: n, display: true, body: src.slice(i + 2), open: true }); break; }
        spans.push({ start: i, end: end + 2, display: true, body: src.slice(i + 2, end) });
        i = end + 2; continue;
      }
      // inline: opener must be followed by a non-space; closer preceded by a non-space and not followed by a digit;
      // never crosses a blank line ("costs $5 and $6" stays text because the closer is followed by a digit)
      if (i + 1 < n && !/\s/.test(src[i + 1])) {
        let k = i + 1, found = -1;
        while (k < n) {
          const ch = src[k];
          if (ch === '\\') { k += 2; continue; }
          if (ch === '\n' && src[k + 1] === '\n') break;
          if (ch === '$') {
            if (!/\s/.test(src[k - 1]) && !/\d/.test(src[k + 1] || '')) { found = k; }
            break;
          }
          k++;
        }
        if (found > 0) { spans.push({ start: i, end: found + 1, display: false, body: src.slice(i + 1, found) }); i = found + 1; continue; }
        // a `$` that never closes: in streaming this is "math still being typed"
        spans.push({ start: i, end: n, display: false, body: '', open: true, orphan: true });
      }
    }
    i++;
  }
  return spans;
}

/**
 * Text that is safe to render while the answer is still streaming: never shows a half-typed $$..$$ / $..$ / table
 * header / widget-fence start. The cut text is simply shown later, once the block is complete (or in `final`).
 */
export function streamSafeText(src) {
  let s = src;
  const spans = scanMath(s);
  for (const sp of spans) {
    if (sp.open && !sp.orphan) { s = s.slice(0, sp.start); break; }                // unbalanced $$
    if (sp.open && sp.orphan && sp.start >= s.lastIndexOf('\n\n') ) { s = s.slice(0, sp.start); break; } // lone $ in the open paragraph
  }
  // a partly typed widget fence on the last line ("`", "``", "```wid" ...)
  s = s.replace(/(^|\n) {0,3}`{1,3}(w(i(d(g(e(t(:[a-z_]*)?)?)?)?)?)?)?$/, '$1');
  // a table still being typed: the last block starts with "|" and is not yet header + separator + complete rows
  const bs = s.lastIndexOf('\n\n');
  const blockStart = bs < 0 ? 0 : bs + 2;
  const block = s.slice(blockStart);
  if (/^\s*\|/.test(block)) {
    let rows = block.split('\n');
    if (!s.endsWith('\n')) rows = rows.slice(0, -1);                       // last row is still being typed
    const sepOk = rows.length >= 2 && /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$/.test(rows[1]);
    s = sepOk ? s.slice(0, blockStart) + rows.join('\n') : s.slice(0, blockStart);
  }
  return s.replace(/\s+$/, '');
}

/* ------------------------------------------------------------------ marked setup */

let markedReady = false;
function escapeHtml(s) { return String(s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c])); }

function setupMarked() {
  if (markedReady) return;
  markedReady = true;
  const m = window.marked;
  m.use({
    gfm: true,
    breaks: true,                                              // model answers use single newlines between steps
    renderer: {
      html(token) { return escapeHtml(token.text || token.raw || ''); },
      link(token) {
        const href = String(token.href || '');
        const inner = this.parser.parseInline(token.tokens || []);
        if (!/^(https?:|mailto:)/i.test(href)) return inner;
        return `<a href="${escapeHtml(href)}" target="_blank" rel="noopener noreferrer">${inner}</a>`;
      },
      image(token) { return escapeHtml(token.text || ''); }
    }
  });
}

/* ------------------------------------------------------------------ KaTeX */

const mathCache = new Map();
function renderMath(body, display) {
  const key = (display ? 'D' : 'I') + body;
  let html = mathCache.get(key);
  if (html === undefined) {
    try {
      html = window.katex.renderToString(body, { displayMode: display, throwOnError: false, strict: 'ignore', trust: false, output: 'htmlAndMathml' });
    } catch (e) {
      html = null;                                             // caller shows the raw $..$ source
    }
    if (mathCache.size > 500) mathCache.clear();
    mathCache.set(key, html);
  }
  return html;
}

/* ------------------------------------------------------------------ table cells with |A| */

/* A GFM row splits on every "|", so a determinant like "(|A|=8)" in a cell adds columns. In a row that has more cells
   than its header, a "|" with non-space characters on both sides is a maths bar, not a cell border: escape it. */
const SEP_ROW = /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$/;
function cellCount(line) {
  return line.trim().replace(/^\|/, '').replace(/(?<!\\)\|$/, '').split(/(?<!\\)\|/).length;
}
export function fixTablePipes(src) {
  if (!src.includes('|')) return src;
  const lines = src.split('\n');
  let cols = 0;
  for (let i = 0; i < lines.length; i++) {
    const l = lines[i];
    if (!l.includes('|')) { cols = 0; continue; }
    if (SEP_ROW.test(l)) { cols = i > 0 ? cellCount(lines[i - 1]) : 0; continue; }
    if (cols && cellCount(l) > cols) lines[i] = l.replace(/(?<=[^\s|\\])\|(?=[^\s|])/g, '\\|');
  }
  return lines.join('\n');
}

/* ------------------------------------------------------------------ text -> DOM */

/** Render a Markdown+KaTeX text segment into `el` (replaces its content). */
export function renderTextInto(el, src) {
  setupMarked();
  // ARCNAVE: a doubled Tamil pulli (U+0BCD U+0BCD) is never valid Tamil; Qwen3.8-Flash-Next writes "தான்்"
  // (7 times in one answer, D:\arcnave-compare\t10_film\out\w_f3.md, 2026-11-05). Show one pulli.
  src = (src || '').replace(/\u0BCD{2,}/g, '\u0BCD');
  const spans = scanMath(src).filter((sp) => !sp.open);
  const store = [];
  let out = '', pos = 0;
  for (const sp of spans) {
    out += src.slice(pos, sp.start);
    const ph = PH_OPEN + store.length + PH_CLOSE;
    out += sp.display ? '\n\n' + ph + '\n\n' : ph;                // display math becomes its own paragraph
    store.push(sp);
    pos = sp.end;
  }
  out += src.slice(pos);
  el.innerHTML = window.marked.parse(fixTablePipes(out), { async: false });   // raw HTML was escaped by the renderer above

  // inline code stays on one line (CSS nowrap); only code too long for a line may wrap
  el.querySelectorAll(':not(pre) > code').forEach((c) => { if (c.textContent.length > 48) c.classList.add('is-long'); });

  // tables scroll sideways inside their own box, never the page
  el.querySelectorAll('table').forEach((tb) => {
    const wrap = document.createElement('div');
    wrap.className = 'table-scroll';
    tb.replaceWith(wrap);
    wrap.appendChild(tb);
  });

  if (!store.length) return;
  const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  const nodes = [];
  while (walker.nextNode()) { if (walker.currentNode.nodeValue.indexOf(PH_OPEN) >= 0) nodes.push(walker.currentNode); }
  for (const node of nodes) {
    const text = node.nodeValue;
    const frag = document.createDocumentFragment();
    let last = 0, m;
    PH_RE.lastIndex = 0;
    while ((m = PH_RE.exec(text))) {
      if (m.index > last) frag.appendChild(document.createTextNode(text.slice(last, m.index)));
      const sp = store[Number(m[1])];
      const html = sp ? renderMath(sp.body, sp.display) : null;
      const holder = document.createElement(sp && sp.display ? 'div' : 'span');
      if (html) { holder.className = sp.display ? 'math-block' : 'math-inline'; holder.innerHTML = html; }
      else { holder.className = 'math-fallback'; holder.textContent = sp ? (sp.display ? '$$' + sp.body + '$$' : '$' + sp.body + '$') : ''; }
      frag.appendChild(holder);
      last = m.index + m[0].length;
    }
    if (last < text.length) frag.appendChild(document.createTextNode(text.slice(last)));
    node.parentNode.replaceChild(frag, node);
  }
}

export function hasTamil(s) { return /[஀-௿]/.test(s || ''); }
