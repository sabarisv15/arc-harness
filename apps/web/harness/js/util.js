// Small DOM and formatting helpers shared by the harness UI.
import { icon } from './icons.js';

export function el(tag, cls, text) {
  const n = document.createElement(tag);
  if (cls) n.className = cls;
  if (text !== undefined && text !== null) n.textContent = text;
  return n;
}

/** Icon-only button with a tooltip and an accessible name. */
export function iconBtn(name, label, { size = 18, cls = 'ib' } = {}) {
  const b = el('button', cls);
  b.type = 'button';
  b.setAttribute('aria-label', label);
  b.dataset.tip = label;
  b.appendChild(icon(name, { size }));
  return b;
}

export const sleep = (ms, signal) => new Promise((resolve, reject) => {
  const t = setTimeout(resolve, ms);
  if (signal) signal.addEventListener('abort', () => { clearTimeout(t); reject(new DOMException('aborted', 'AbortError')); }, { once: true });
});

export function debounce(fn, ms) {
  let t;
  return (...a) => { clearTimeout(t); t = setTimeout(() => fn(...a), ms); };
}

export function fmtBytes(n) {
  if (n == null) return '';
  if (n < 1024) return n + ' B';
  if (n < 1024 * 1024) return (n / 1024).toFixed(n < 10240 ? 1 : 0) + ' KB';
  return (n / 1024 / 1024).toFixed(1) + ' MB';
}

/** 4.2 -> "4s", 72 -> "1m 12s" */
export function fmtDuration(s) {
  if (s == null || !isFinite(s)) return '';
  if (s < 1) return (Math.max(0.1, s)).toFixed(1) + 's';
  if (s < 60) return Math.round(s) + 's';
  const m = Math.floor(s / 60), r = Math.round(s % 60);
  return r ? `${m}m ${r}s` : `${m}m`;
}

/** live timer: 0:07, 1:12 */
export function fmtClock(s) {
  s = Math.max(0, Math.floor(s));
  return Math.floor(s / 60) + ':' + String(s % 60).padStart(2, '0');
}

export function fmtTokens(n) {
  if (n == null) return '–';
  return n >= 1000 ? (n / 1000).toFixed(n >= 10000 ? 0 : 1) + 'k' : String(n);
}

/** Sidebar group for a unix time (seconds). */
export function dayGroup(ts) {
  const d = new Date(ts * 1000), now = new Date();
  const start = (x) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const days = Math.round((start(now) - start(d)) / 86400000);
  if (days <= 0) return 'Today';
  if (days === 1) return 'Yesterday';
  if (days < 7) return 'Previous 7 days';
  if (days < 30) return 'Previous 30 days';
  return d.toLocaleDateString(undefined, { month: 'long', year: 'numeric' });
}

export function greeting(name) {
  const h = new Date().getHours();
  const part = h < 5 ? 'Working late' : h < 12 ? 'Good morning' : h < 17 ? 'Good afternoon' : 'Good evening';
  return name ? `${part}, ${name}` : part;
}

const EXT_KIND = {
  py: 'code', js: 'code', ts: 'code', sh: 'code', json: 'code', html: 'code', css: 'code', yaml: 'code', yml: 'code', sql: 'code',
  md: 'doc', txt: 'doc', pdf: 'pdf', docx: 'doc', csv: 'sheet', xlsx: 'sheet', tsv: 'sheet',
  png: 'image', jpg: 'image', jpeg: 'image', gif: 'image', webp: 'image', svg: 'image', pptx: 'slides', mp4: 'video', webm: 'video',
};
const KIND_LOOK = {
  code: { icon: 'code', tint: 'jamun', label: 'Code' }, doc: { icon: 'fileText', tint: 'sky', label: 'Document' },
  pdf: { icon: 'fileText', tint: 'terracotta', label: 'PDF' }, sheet: { icon: 'sheet', tint: 'green', label: 'Table' },
  image: { icon: 'image', tint: 'marigold', label: 'Image' }, slides: { icon: 'dashboard', tint: 'marigold', label: 'Slides' },
  video: { icon: 'image', tint: 'jamun', label: 'Video' }, file: { icon: 'file', tint: 'green', label: 'File' },
};
export function fileKind(path, mime = '') {
  const ext = (path.split('.').pop() || '').toLowerCase();
  const kind = EXT_KIND[ext] || (mime.startsWith('image/') ? 'image' : mime === 'application/pdf' ? 'pdf' : mime.startsWith('text/') ? 'doc' : 'file');
  return { kind, ext, ...KIND_LOOK[kind] };
}

/** Coloured file tile (brand tile tints are for file types only). */
export function fileTile(path, mime, size = 36) {
  const k = fileKind(path, mime);
  const t = el('span', 'tile tile-' + k.tint);
  t.style.width = t.style.height = size + 'px';
  t.appendChild(icon(k.icon, { size: Math.round(size * 0.5) }));
  return t;
}

/** Attached-file card, as Claude shows attachments: a square card with the file name on top and a coloured type badge
 *  (PDF, DOCX, PNG...) with the size below; an image fills the card with its own thumbnail. Used in the message box and
 *  in the sent question. `sub` replaces the size line (upload progress, errors). */
export function attCard(a, { sub = '', thumb = '' } = {}) {
  const k = fileKind(a.name || '', a.mime || '');
  const c = el('div', 'att-tile att-' + k.kind);
  c.title = a.name || '';
  if (thumb) {
    c.classList.add('has-thumb');
    const img = el('img', 'att-thumb'); img.src = thumb; img.alt = ''; img.decoding = 'async';
    c.appendChild(img);
  }
  c.appendChild(el('span', 'att-tname', a.name || 'File'));
  const foot = el('span', 'att-foot');
  foot.appendChild(el('span', 'att-badge tile-' + k.tint, (k.ext && k.ext.length <= 5 ? k.ext : k.label).toUpperCase()));
  const s = sub || [fmtBytes(a.size), a.pages > 1 ? `${a.pages} pages` : ''].filter(Boolean).join(' · ');
  if (s) foot.appendChild(el('span', 'att-tsub', s));
  c.appendChild(foot);
  return c;
}

export async function copyText(text) {
  try { await navigator.clipboard.writeText(text); return true; }
  catch (e) {
    const ta = el('textarea'); ta.value = text; ta.style.position = 'fixed'; ta.style.opacity = '0';
    document.body.appendChild(ta); ta.select();
    let ok = false; try { ok = document.execCommand('copy'); } catch (e2) { ok = false; }
    ta.remove(); return ok;
  }
}

/* -------------------------------------------------------------- toast */
let toastHost = null;
export function toast(message, { action, onAction, kind = '', ms = 3200 } = {}) {
  if (!toastHost) { toastHost = el('div', 'toasts'); toastHost.popover = 'manual'; toastHost.setAttribute('role', 'status'); toastHost.setAttribute('aria-live', 'polite'); document.body.appendChild(toastHost); }
  const t = el('div', 'toast ' + kind);
  t.appendChild(el('span', 'toast-text', message));
  if (action) {
    const b = el('button', 'toast-action', action); b.type = 'button';
    b.addEventListener('click', () => { onAction && onAction(); close(); });
    t.appendChild(b);
  }
  toastHost.appendChild(t);
  // top layer (popover), so a toast also shows above an open dialog
  if (toastHost.showPopover) { try { if (toastHost.matches(':popover-open')) toastHost.hidePopover(); toastHost.showPopover(); } catch (e) { /* old browser */ } }
  requestAnimationFrame(() => t.classList.add('in'));
  const close = () => { t.classList.remove('in'); setTimeout(() => t.remove(), 200); };
  setTimeout(close, ms);
  return close;
}

/* -------------------------------------------------------------- tooltips (data-tip) */
let tipEl = null, tipTimer = null, tipFor = null;
export function initTooltips() {
  tipEl = el('div', 'tip'); tipEl.setAttribute('role', 'tooltip'); document.body.appendChild(tipEl);
  const hide = () => { clearTimeout(tipTimer); tipEl.classList.remove('in'); tipFor = null; };
  document.addEventListener('pointerover', (e) => {
    const t = e.target.closest && e.target.closest('[data-tip]');
    if (!t || t === tipFor || e.pointerType === 'touch') return;
    hide(); tipFor = t;
    tipTimer = setTimeout(() => {
      if (!t.isConnected) return;
      tipEl.textContent = t.dataset.tip;
      const r = t.getBoundingClientRect();
      tipEl.classList.add('in');
      const w = tipEl.offsetWidth, h = tipEl.offsetHeight;
      let x = r.left + r.width / 2 - w / 2; x = Math.max(8, Math.min(x, innerWidth - w - 8));
      let y = r.top - h - 8; if (y < 8) y = r.bottom + 8;
      tipEl.style.transform = `translate(${Math.round(x)}px, ${Math.round(y)}px)`;
    }, 450);
  });
  document.addEventListener('pointerout', (e) => { if (tipFor && (!e.relatedTarget || !tipFor.contains(e.relatedTarget))) hide(); });
  document.addEventListener('pointerdown', hide, true);
  document.addEventListener('keydown', hide, true);
  addEventListener('scroll', hide, true);
}

/* -------------------------------------------------------------- popover menu */
let openMenu = null;
export function closeMenu() { if (openMenu) { openMenu.close(); openMenu = null; } }
/** items: [{label, icon, onClick, danger, checked, hint}] or '-' (separator). Anchored under/over `anchor`. */
export function menu(anchor, items, { align = 'start', cls = '', swap = false } = {}) {
  // a second click on the button that opened the menu closes it (owner 2026-11-01: "clicking second time not collapsing")
  if (!swap && openMenu && openMenu.anchor === anchor) { closeMenu(); return null; }
  closeMenu();
  const m = el('div', 'menu ' + cls); m.setAttribute('role', 'menu');
  for (const it of items) {
    if (it === '-') { m.appendChild(el('div', 'menu-sep')); continue; }
    // { info: { title, rows: [[label, value]] } }: a read-only block at the top (Perplexity: chat title, created by, updated)
    if (it.info) {
      const box = el('div', 'menu-info');
      box.appendChild(el('div', 'menu-info-title', it.info.title));
      for (const [k, v] of it.info.rows || []) { const r = el('div', 'menu-info-row'); r.append(el('span', '', k), el('span', '', v)); box.appendChild(r); }
      m.appendChild(box);
      continue;
    }
    const b = el('button', 'menu-item' + (it.danger ? ' danger' : '')); b.type = 'button'; b.setAttribute('role', 'menuitem');
    if (it.icon) b.appendChild(icon(it.icon, { size: 16 }));
    const txt = el('span', 'menu-text');
    txt.appendChild(el('span', 'menu-label', it.label));
    if (it.hint) txt.appendChild(el('span', 'menu-hint', it.hint));
    b.appendChild(txt);
    if (it.kbd) b.appendChild(el('span', 'menu-kbd', it.kbd));
    if (it.checked) { const c = icon('check', { size: 16 }); c.classList.add('menu-check'); b.appendChild(c); }
    if (it.sub) { const c = icon('chevronRight', { size: 15 }); c.classList.add('menu-sub'); b.appendChild(c); }
    // { sub: [...] }: the menu shows the sub-items in place, with a Back row
    b.addEventListener('click', (e) => {
      e.stopPropagation();
      if (it.sub) { menu(anchor, [{ label: it.label, icon: 'arrowLeft', onClick: () => menu(anchor, items, { align, cls, swap: true }) }, '-', ...it.sub], { align, cls, swap: true }); return; }
      closeMenu(); it.onClick && it.onClick();
    });
    m.appendChild(b);
  }
  document.body.appendChild(m);
  const r = anchor.getBoundingClientRect();
  const w = m.offsetWidth, h = m.offsetHeight;
  let x = align === 'end' ? r.right - w : r.left; x = Math.max(8, Math.min(x, innerWidth - w - 8));
  let y = r.bottom + 6; if (y + h > innerHeight - 8) y = Math.max(8, r.top - h - 6);
  m.style.left = Math.round(x) + 'px'; m.style.top = Math.round(y) + 'px';
  anchor.setAttribute('aria-expanded', 'true');
  const items$ = [...m.querySelectorAll('.menu-item')];
  requestAnimationFrame(() => { m.classList.add('in'); (items$.find((b) => b.querySelector('.menu-check')) || items$[0])?.focus({ preventScroll: true }); });
  const onDoc = (e) => { if (!m.contains(e.target) && e.target !== anchor && !anchor.contains(e.target)) closeMenu(); };
  const onKey = (e) => {
    const i = items$.indexOf(document.activeElement);
    if (e.key === 'Escape') { e.preventDefault(); closeMenu(); anchor.focus(); }
    else if (e.key === 'ArrowDown') { e.preventDefault(); items$[(i + 1) % items$.length].focus(); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); items$[(i - 1 + items$.length) % items$.length].focus(); }
    else if (e.key === 'Tab') closeMenu();
  };
  setTimeout(() => document.addEventListener('pointerdown', onDoc, true));
  document.addEventListener('keydown', onKey, true);
  addEventListener('resize', closeMenu, { once: true });
  openMenu = { anchor, close() { m.remove(); anchor.setAttribute('aria-expanded', 'false'); document.removeEventListener('pointerdown', onDoc, true); document.removeEventListener('keydown', onKey, true); } };
  return m;
}

/** Gradient arc loader (replaces the old bordered spinner). */
export function spinner(size = 14) {
  const s = el('span', 'arc');
  s.style.width = s.style.height = size + 'px';
  s.setAttribute('aria-hidden', 'true');
  return s;
}

export function prefersReducedMotion() {
  return document.documentElement.dataset.motion === 'reduced' || matchMedia('(prefers-reduced-motion: reduce)').matches;
}

export const store = {
  get(k, d) { try { const v = localStorage.getItem('arcnave.h.' + k); return v === null ? d : JSON.parse(v); } catch (e) { return d; } },
  set(k, v) { try { localStorage.setItem('arcnave.h.' + k, JSON.stringify(v)); } catch (e) { /* private mode */ } },
};
