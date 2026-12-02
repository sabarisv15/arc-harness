// Previews of Office files (.docx, .xlsx, .pptx) in the side panel, so every file the agent makes can be looked at in
// the app the way Claude's app shows its files (owner 2026-11-18: "ella download um artifacts la paaka mudiuthu claude
// namalodathula apdi ila"). No library: an Office file is a ZIP of XML parts (ECMA-376 Part 2, Open Packaging
// Conventions); the ZIP central directory is read by hand (APPNOTE.TXT 4.3.12) and deflated parts are inflated with the
// browser's DecompressionStream('deflate-raw'). Text, tables and sheets only; layout, pictures and charts are not drawn.
import { el } from './util.js';

const MAX_ROWS = 500, MAX_COLS = 40;
const MAX_ENTRY_BYTES = 16 * 1024 * 1024;
const MAX_TOTAL_BYTES = 50 * 1024 * 1024;

async function readStreamCapped(stream, maxBytes, budget) {
  const reader = stream.getReader();
  const chunks = [];
  let total = 0;
  try {
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      total += value.byteLength;
      budget.used += value.byteLength;
      if (total > maxBytes || budget.used > MAX_TOTAL_BYTES) {
        try { await reader.cancel(); } catch { /* ignore */ }
        throw new Error('Archive entry exceeds safe preview size limit');
      }
      chunks.push(value);
    }
  } finally {
    try { reader.releaseLock(); } catch { /* ignore */ }
  }
  const out = new Uint8Array(total);
  let off = 0;
  for (const c of chunks) { out.set(c, off); off += c.byteLength; }
  return out;
}

/** {name: Uint8Array-producing async fn} for every entry of the ZIP. */
function unzip(buf) {
  const v = new DataView(buf), u8 = new Uint8Array(buf);
  let eocd = -1;
  for (let i = buf.byteLength - 22; i >= Math.max(0, buf.byteLength - 65557); i--) if (v.getUint32(i, true) === 0x06054b50) { eocd = i; break; }
  if (eocd < 0) throw new Error('not a ZIP file');
  const n = v.getUint16(eocd + 10, true);
  let p = v.getUint32(eocd + 16, true);
  const files = Object.create(null);
  const budget = { used: 0 };
  const dec = new TextDecoder();
  for (let i = 0; i < n; i++) {
    if (p + 46 > buf.byteLength || v.getUint32(p, true) !== 0x02014b50) break;
    const method = v.getUint16(p + 10, true), csize = v.getUint32(p + 20, true);
    const nlen = v.getUint16(p + 28, true), xlen = v.getUint16(p + 30, true), clen = v.getUint16(p + 32, true);
    const local = v.getUint32(p + 42, true);
    const name = dec.decode(u8.subarray(p + 46, p + 46 + nlen));
    files[name] = async () => {
      const start = local + 30 + v.getUint16(local + 26, true) + v.getUint16(local + 28, true);
      const data = u8.subarray(start, start + csize);
      if (method === 0) {
        if (data.byteLength > MAX_ENTRY_BYTES || (budget.used += data.byteLength) > MAX_TOTAL_BYTES) {
          throw new Error('Archive entry exceeds safe preview size limit');
        }
        return data;
      }
      if (method !== 8) throw new Error('unsupported compression');
      const s = new Blob([data]).stream().pipeThrough(new DecompressionStream('deflate-raw'));
      return readStreamCapped(s, MAX_ENTRY_BYTES, budget);
    };
    p += 46 + nlen + xlen + clen;
  }
  return files;
}

async function xml(files, name) {
  if (!files[name]) return null;
  const text = new TextDecoder().decode(await files[name]());
  return new DOMParser().parseFromString(text, 'application/xml');
}
const kids = (node, local) => [...node.childNodes].filter((c) => c.nodeType === 1 && c.localName === local);
const all = (node, local) => [...node.getElementsByTagNameNS('*', local)];

/* ------------------------------------------------------------------ docx: paragraphs, headings, lists, tables */
async function docx(files) {
  const doc = await xml(files, 'word/document.xml');
  if (!doc) throw new Error('no word/document.xml');
  const body = all(doc, 'body')[0];
  if (!body) throw new Error('empty word/document.xml');
  const out = el('div', 'ox-doc md');
  const para = (p) => {
    const style = (all(p, 'pStyle')[0] || {}).getAttribute?.call(all(p, 'pStyle')[0], 'w:val') || '';
    const list = all(p, 'numPr').length > 0;
    const m = /Heading(\d)|Title/i.exec(style);
    const node = el(m ? 'h' + Math.min(4, m[1] ? +m[1] + 1 : 1) : list ? 'li' : 'p');
    for (const r of all(p, 'r')) {
      const t = all(r, 't').map((x) => x.textContent).join('') + (all(r, 'tab').length ? '\t' : '');
      if (!t) { if (all(r, 'br').length) node.appendChild(el('br')); continue; }
      const bold = all(r, 'b').some((b) => b.getAttribute('w:val') !== '0' && b.getAttribute('w:val') !== 'false');
      const ital = all(r, 'i').some((b) => b.getAttribute('w:val') !== '0' && b.getAttribute('w:val') !== 'false');
      let span = document.createTextNode(t);
      if (ital) { const e = el('em'); e.appendChild(span); span = e; }
      if (bold) { const e = el('strong'); e.appendChild(span); span = e; }
      node.appendChild(span);
    }
    return node;
  };
  let ul = null;
  for (const c of [...body.childNodes].filter((x) => x.nodeType === 1)) {
    if (c.localName === 'p') {
      const node = para(c);
      if (node.tagName === 'LI') { if (!ul) { ul = el('ul'); out.appendChild(ul); } ul.appendChild(node); continue; }
      ul = null;
      if (node.textContent.trim() || node.querySelector('br')) out.appendChild(node);
    } else if (c.localName === 'tbl') {
      ul = null;
      const wrap = el('div', 'table-scroll'), t = el('table');
      kids(c, 'tr').forEach((tr, i) => {
        const row = el('tr');
        for (const tc of kids(tr, 'tc')) row.appendChild(el(i === 0 ? 'th' : 'td', '', all(tc, 'p').map((p) => p.textContent).join('\n')));
        t.appendChild(row);
      });
      wrap.appendChild(t); out.appendChild(wrap);
    }
  }
  return out;
}

/* ------------------------------------------------------------------ xlsx: every sheet as a table, one tab per sheet */
function colIndex(ref) { let n = 0; for (const ch of ref.replace(/\d+/g, '')) n = n * 26 + ch.charCodeAt(0) - 64; return n - 1; }
async function xlsx(files) {
  const wb = await xml(files, 'xl/workbook.xml');
  if (!wb) throw new Error('no xl/workbook.xml');
  const ss = await xml(files, 'xl/sharedStrings.xml');
  const strings = ss ? all(ss, 'si').map((si) => all(si, 't').map((t) => t.textContent).join('')) : [];
  const rels = await xml(files, 'xl/_rels/workbook.xml.rels');
  const target = {};
  if (rels) for (const r of all(rels, 'Relationship')) target[r.getAttribute('Id')] = r.getAttribute('Target');
  const sheets = all(wb, 'sheet').map((s) => {
    const rid = s.getAttribute('r:id') || s.getAttributeNS('http://schemas.openxmlformats.org/officeDocument/2006/relationships', 'id');
    let t = target[rid] || ''; t = t.startsWith('/') ? t.slice(1) : 'xl/' + t.replace(/^\.\//, '');
    return { name: s.getAttribute('name'), path: t };
  });
  const out = el('div', 'ox-book');
  const tabs = el('div', 'pn-seg ox-tabs'), view = el('div', 'ox-sheet');
  let showSeq = 0;
  const show = async (i, btn) => {
    const seq = ++showSeq;
    tabs.querySelectorAll('button').forEach((b) => b.setAttribute('aria-pressed', String(b === btn)));
    view.textContent = '';
    let sh = null;
    try { sh = await xml(files, sheets[i].path); } catch (e) { sh = null; }
    if (seq !== showSeq) return;
    if (!sh) { view.appendChild(el('p', 'pn-note', 'This sheet could not be read.')); return; }
    const rows = all(sh, 'row').slice(0, MAX_ROWS);
    const grid = rows.map((r) => {
      const cells = [];
      for (const c of kids(r, 'c')) {
        const i2 = colIndex(c.getAttribute('r') || 'A1');
        if (i2 < 0 || i2 >= MAX_COLS) continue;
        const type = c.getAttribute('t'), vNode = kids(c, 'v')[0];
        let val = vNode ? vNode.textContent : '';
        if (type === 's') val = strings[+val] ?? '';
        else if (type === 'inlineStr') val = all(c, 't').map((t) => t.textContent).join('');
        else if (type === 'b') val = val === '1' ? 'TRUE' : 'FALSE';
        else if (val && !isNaN(+val) && /\.\d{6,}/.test(val)) val = String(Math.round(+val * 1e6) / 1e6);
        cells[i2] = val;
      }
      return cells;
    });
    const width = Math.min(MAX_COLS, Math.max(0, ...grid.map((r) => r.length)));
    const span = Object.create(null);                 // "row,col" -> colspan; "row,col" -> 0 for covered cells
    for (const m of all(sh, 'mergeCell')) {
      const [a, z] = (m.getAttribute('ref') || '').split(':');
      if (!a || !z) continue;
      const r1 = Math.max(1, +a.replace(/\D/g, '') || 1);
      const r2 = Math.min(+z.replace(/\D/g, '') || r1, MAX_ROWS);
      const c1 = Math.max(0, colIndex(a));
      const c2 = Math.min(colIndex(z), width - 1, MAX_COLS - 1);
      if (r1 > r2 || c1 > c2) continue;
      for (let r0 = r1; r0 <= r2; r0++) for (let c = c1; c <= c2; c++) span[r0 + ',' + c] = (r0 === r1 && c === c1) ? c2 - c1 + 1 : 0;
    }
    const wrap = el('div', 'table-scroll ox-grid'), t = el('table');
    const head = el('tr'); head.appendChild(el('th', 'ox-rn', ''));
    for (let j = 0; j < width; j++) head.appendChild(el('th', 'ox-cn', j < 26 ? String.fromCharCode(65 + j) : String.fromCharCode(64 + Math.floor(j / 26)) + String.fromCharCode(65 + (j % 26))));
    t.appendChild(head);
    rows.forEach((r, k) => {
      const rn = +(r.getAttribute('r') || k + 1);
      const tr = el('tr'); tr.appendChild(el('th', 'ox-rn', String(rn)));
      for (let j = 0; j < width; j++) {
        const key = rn + ',' + j;
        if (span[key] === 0) continue;
        const v = grid[k][j] ?? '';
        let n = span[key] || 1;
        if (n === 1 && v && !/^-?[\d.,]+$/.test(v)) { while (j + n < width && (grid[k][j + n] ?? '') === '' && span[rn + ',' + (j + n)] === undefined) n++; }
        const td = el('td', (/^-?[\d.,]+$/.test(v) ? 'num' : '') + (n > 1 ? ' ox-span' : ''), v);
        if (n > 1) { td.colSpan = n; j += n - 1; }
        if (v.length > 30) td.title = v;
        tr.appendChild(td);
      }
      t.appendChild(tr);
    });
    wrap.appendChild(t); view.appendChild(wrap);
    if (all(sh, 'row').length > MAX_ROWS) view.appendChild(el('p', 'pn-note', `First ${MAX_ROWS} rows shown. Download the file for the rest.`));
  };
  sheets.forEach((s, i) => {
    const b = el('button', 'pn-seg-b', s.name); b.type = 'button';
    b.addEventListener('click', () => show(i, b));
    tabs.appendChild(b);
  });
  out.append(tabs, view);
  if (sheets.length) await show(0, tabs.firstChild);
  if (sheets.length < 2) tabs.hidden = true;
  return out;
}

/* ------------------------------------------------------------------ pptx: the text of each slide, in order */
async function pptx(files) {
  const names = Object.keys(files).filter((n) => /^ppt\/slides\/slide\d+\.xml$/.test(n))
    .sort((a, b) => +a.match(/(\d+)\.xml/)[1] - +b.match(/(\d+)\.xml/)[1]);
  if (!names.length) throw new Error('no slides');
  const out = el('div', 'ox-deck');
  for (const [i, n] of names.entries()) {
    const s = await xml(files, n);
    const card = el('section', 'ox-slide');
    card.appendChild(el('div', 'ox-slide-n', `Slide ${i + 1}`));
    const paras = all(s, 'p').map((p) => all(p, 't').map((t) => t.textContent).join('')).filter((t) => t.trim());
    paras.forEach((t, k) => card.appendChild(el(k === 0 ? 'h3' : 'p', '', t)));
    if (!paras.length) card.appendChild(el('p', 'pn-note', 'No text on this slide.'));
    out.appendChild(card);
  }
  return out;
}

/** Render a preview of an Office file into `view`. Returns false when the type is not one of these. */
export async function officePreview(view, url, ext, { signal } = {}) {
  const fn = { docx, xlsx, pptx }[ext];
  if (!fn) return false;
  const r = await fetch(url, { credentials: 'same-origin', signal });
  if (!r.ok) throw new Error('HTTP ' + r.status);
  const files = unzip(await r.arrayBuffer());
  const dom = await fn(files);
  if (signal?.aborted || !view.isConnected) return true;
  view.appendChild(dom);
  return true;
}
