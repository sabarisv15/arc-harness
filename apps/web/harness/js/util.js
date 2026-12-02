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
  // a million and up as "1M" / "1.2M" (the context window read "1000k", 2026-11-18)
  if (n >= 1e6) return (n / 1e6).toFixed(n >= 1e7 || n % 1e6 === 0 ? 0 : 1).replace(/\.0$/, '') + 'M';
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
  // 2026-11-18 owner ("matha attachments um modern and trendy aah maathu"): a file is a row card, as ChatGPT shows an
  // attached file: a coloured format square, the name, and the type and size under it. An image in the message box is
  // a clean square thumbnail (ChatGPT's box); only progress or an error is laid over it.
  if (thumb) {
    c.classList.add('has-thumb');
    const img = el('img', 'att-thumb'); img.src = thumb; img.alt = ''; img.decoding = 'async';
    c.appendChild(img);
    if (sub) { const foot = el('span', 'att-foot'); foot.appendChild(el('span', 'att-tsub', sub)); c.appendChild(foot); }
    return c;
  }
  const ico = el('span', 'att-ico tile-' + k.tint);
  ico.appendChild(icon(k.icon, { size: 18 }));
  const body = el('span', 'att-body');
  body.appendChild(el('span', 'att-tname', a.name || 'File'));
  const type = (k.ext && k.ext.length <= 5 ? k.ext.toUpperCase() : k.label);
  const s = sub || [type, fmtBytes(a.size), a.pages > 1 ? `${a.pages} pages` : ''].filter(Boolean).join(' · ');
  body.appendChild(el('span', 'att-tsub', s));
  c.append(ico, body);
  return c;
}

/** The original of an uploaded file (bridge /api/uploads/<hash>/file). */
export const uploadUrl = (hash) => `/api/uploads/${encodeURIComponent(hash)}/file`;

/** An attachment shown as the picture itself (sent images, as Claude's and ChatGPT's apps show them). */
export const isImageAtt = (a) => !!a && (/^image\//.test(a.mime || '') || fileKind(a.name || '', a.mime || '').kind === 'image');

/** Validate that a URL uses http: or https: (blocks javascript:, data:, vbscript:, etc.). */
export function safeHttpUrl(u) {
  const s = String(u || '').trim();
  if (!s) return '';
  try {
    const parsed = new URL(s);
    return (parsed.protocol === 'http:' || parsed.protocol === 'https:') ? parsed.href : '';
  } catch (e) {
    return '';
  }
}

/** 2026-11-29 audit U7: the modal dialog keyboard contract for overlays that are not a native <dialog> (WAI-ARIA APG
 *  Dialog (Modal) pattern): aria-modal, Tab and Shift+Tab stay inside, Escape closes, and the returned release() puts
 *  the focus back on the element that opened it. The caller moves the focus in. */
const modalStack = [];
let modalKeyBound = false;
function onModalStackKey(e) {
  const top = modalStack[modalStack.length - 1];
  if (!top) return;
  if (e.key === 'Escape' && top.onEscape) { e.preventDefault(); e.stopPropagation(); top.onEscape(); return; }
  if (e.key !== 'Tab') return;
  const f = top.tabbable();
  if (!f.length) { e.preventDefault(); return; }
  const first = f[0], last = f[f.length - 1], at = document.activeElement;
  if (!top.box.contains(at)) { e.preventDefault(); first.focus(); }
  else if (e.shiftKey && at === first) { e.preventDefault(); last.focus(); }
  else if (!e.shiftKey && at === last) { e.preventDefault(); first.focus(); }
}
export function modalKeys(box, { onEscape } = {}) {
  const opener = document.activeElement;
  box.setAttribute('aria-modal', 'true');
  const tabbable = () => [...box.querySelectorAll('button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])')]
    .filter((x) => !x.disabled && x.getClientRects().length);
  const entry = { box, onEscape, tabbable };
  modalStack.push(entry);
  if (!modalKeyBound) {
    document.addEventListener('keydown', onModalStackKey, true);
    modalKeyBound = true;
  }
  let done = false;
  return (returnFocus = true) => {
    if (done) return; done = true;
    const idx = modalStack.indexOf(entry);
    if (idx >= 0) modalStack.splice(idx, 1);
    if (!modalStack.length && modalKeyBound) {
      document.removeEventListener('keydown', onModalStackKey, true);
      modalKeyBound = false;
    }
    if (returnFocus && opener && opener.isConnected && opener.focus) opener.focus({ preventScroll: true });
  };
}

/** Full-view of a picture: it grows out of the thumbnail that was clicked (FLIP, Paul Lewis) over a dimmed page;
 *  Esc, a click outside it or the close button shrinks it back. */
export function lightbox(src, name, from) {
  const wrap = el('div', 'lightbox');
  wrap.setAttribute('role', 'dialog'); wrap.setAttribute('aria-label', name || 'Image');
  const img = el('img', 'lb-img'); img.src = src; img.alt = name || '';
  const close = iconBtn('x', 'Close', { size: 18, cls: 'ib lb-close' });
  const cap = el('div', 'lb-cap', name || '');
  wrap.append(img, close, cap);
  document.body.appendChild(wrap);
  const fromRect = from && from.getBoundingClientRect();
  const flip = (dir) => {
    if (!fromRect || prefersReducedMotion()) return null;
    const r = img.getBoundingClientRect();
    if (!r.width) return null;
    const t = `translate(${fromRect.left + fromRect.width / 2 - (r.left + r.width / 2)}px, ${fromRect.top + fromRect.height / 2 - (r.top + r.height / 2)}px) scale(${fromRect.width / r.width})`;
    const frames = [{ transform: t, borderRadius: '18px' }, { transform: 'none', borderRadius: '12px' }];
    return img.animate(dir > 0 ? frames : frames.reverse(), { duration: dir > 0 ? 340 : 240, easing: 'cubic-bezier(.2, .9, .25, 1)', fill: 'both' });
  };
  const open = () => { wrap.classList.add('in'); flip(1); };
  if (img.complete) requestAnimationFrame(open); else { img.onload = () => requestAnimationFrame(open); img.onerror = open; }
  let done = false;
  // 2026-11-29 audit U7: the APG modal dialog keys (Tab stays in, Esc closes, focus goes back to the opener)
  const opener = document.activeElement;
  const release = modalKeys(wrap, { onEscape: () => shut() });
  const shut = () => {
    if (done) return; done = true;
    release(false);
    wrap.classList.remove('in');
    const a = flip(-1);
    setTimeout(() => wrap.remove(), a ? 250 : 180);
    const back = from && from.isConnected && from.focus ? from : opener;
    if (back && back.isConnected && back.focus) back.focus({ preventScroll: true });
  };
  wrap.addEventListener('click', (e) => { if (e.target !== img) shut(); });
  close.focus({ preventScroll: true });
  return shut;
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
// 2026-11-29 owner ("en error aprm ethuva irunthalum keela black card la varuthu? ethukellam antha black card varuthunu
// paaru stop panu"). Toasts that repeated what the screen already shows were removed at their call sites (pinned, deleted,
// theme, feedback thanks, every memory save, "connected again", unqueued). Here, for the ones left:
// - one at a time: a new one replaces the one showing (Material 3 snackbar: "Only one snackbar may be displayed at a
//   time"); the same text again only restarts its timer;
// - a problem is not the black card: it is a light InfoBar with an alert icon, red edge and its own Close, shown longer
//   (Fluent 2 / WinUI InfoBar for errors and warnings on Windows; the black snackbar stays for brief confirmations);
// - a bare "Error" or a browser fetch failure is said in words with what to do (NN/g, "Error-Message Guidelines").
const VAGUE = /^(error|failed to fetch|networkerror.*|load failed|internal server error|bad gateway|undefined|null)\.?$/i;
const PROBLEM = /^(could not|couldn't|can't|cannot|failed|error\b|not found|wait for|another app|notifications are blocked|up to \d|.* is larger than|.* is empty\.)/i;
let toastNow = null;
export function toast(message, { action, onAction, kind = '', ms = 3200 } = {}) {
  if (!toastHost) { toastHost = el('div', 'toasts'); toastHost.popover = 'manual'; toastHost.setAttribute('role', 'status'); toastHost.setAttribute('aria-live', 'polite'); document.body.appendChild(toastHost); }
  message = String(message == null ? '' : message).trim();
  if (!message || VAGUE.test(message)) { message = "Arcnave's service did not answer. Try again in a moment."; kind = 'error'; }
  if (!kind && PROBLEM.test(message)) kind = 'error';
  if (toastNow && toastNow.message === message && toastNow.el.isConnected) { clearTimeout(toastNow.timer); toastNow.timer = setTimeout(toastNow.close, kind === 'error' ? Math.max(ms, 6000) : ms); return toastNow.close; }
  if (toastNow) toastNow.close();
  const t = el('div', 'toast ' + kind);
  if (kind === 'error') { t.setAttribute('role', 'alert'); t.appendChild(icon('alert', { size: 16 })); }
  t.appendChild(el('span', 'toast-text', message));
  if (action) {
    const b = el('button', 'toast-action', action); b.type = 'button';
    b.addEventListener('click', () => { onAction && onAction(); close(); });
    t.appendChild(b);
  }
  if (kind === 'error') {
    const x = el('button', 'toast-close'); x.type = 'button'; x.setAttribute('aria-label', 'Close');
    x.appendChild(icon('x', { size: 14 }));
    x.addEventListener('click', () => close());
    t.appendChild(x);
  }
  toastHost.appendChild(t);
  // top layer (popover), so a toast also shows above an open dialog
  if (toastHost.showPopover) { try { if (toastHost.matches(':popover-open')) toastHost.hidePopover(); toastHost.showPopover(); } catch (e) { /* old browser */ } }
  requestAnimationFrame(() => t.classList.add('in'));
  const close = () => { t.classList.remove('in'); setTimeout(() => t.remove(), 200); if (toastNow && toastNow.el === t) toastNow = null; };
  const timer = setTimeout(close, kind === 'error' ? Math.max(ms, 6000) : ms);
  toastNow = { el: t, message, close, timer };
  return close;
}

/* -------------------------------------------------------------- tooltips (data-tip) */
let tipEl = null, tipTimer = null, tipFor = null;
const side0 = (t) => !!t.closest('[data-tip-side]');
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
      // icon rail (Perplexity in Comet, seen 2026-11-18): the label sits to the right of the icon, vertically centred
      const side = t.closest('[data-tip-side]')?.dataset.tipSide;
      if (side === 'right') { x = r.right + 10; y = r.top + r.height / 2 - h / 2; }
      tipEl.dataset.side = side || '';
      tipEl.style.transform = `translate(${Math.round(x)}px, ${Math.round(y)}px)`;
    }, side0(t) ? 250 : 450);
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
    // 2026-11-29 audit U7: a row that shows on/off is a menuitemcheckbox, one of a set (it.radio) a menuitemradio, each
    // with aria-checked (WAI-ARIA APG Menu and Menubar pattern); the check icon alone told screen readers nothing
    if (typeof it.checked === 'boolean') { b.setAttribute('role', it.radio ? 'menuitemradio' : 'menuitemcheckbox'); b.setAttribute('aria-checked', String(it.checked)); }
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
    if (e.key === 'Escape') { e.preventDefault(); closeMenu(); anchor.focus(); return; }
    if (e.key === 'Tab') { closeMenu(); return; }
    if (!items$.length) return;
    const i = items$.indexOf(document.activeElement);
    if (e.key === 'ArrowDown') { e.preventDefault(); items$[(i + 1) % items$.length].focus(); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); items$[(i - 1 + items$.length) % items$.length].focus(); }
  };
  const docTimer = setTimeout(() => document.addEventListener('pointerdown', onDoc, true));
  document.addEventListener('keydown', onKey, true);
  addEventListener('resize', closeMenu, { once: true });
  openMenu = { anchor, close() { clearTimeout(docTimer); m.remove(); anchor.setAttribute('aria-expanded', 'false'); document.removeEventListener('pointerdown', onDoc, true); document.removeEventListener('keydown', onKey, true); removeEventListener('resize', closeMenu); } };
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
  return document.documentElement.dataset.motion === 'reduced' ||
    (typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches);
}

export const store = {
  get(k, d) { try { const v = localStorage.getItem('arcnave.h.' + k); return v === null ? d : JSON.parse(v); } catch (e) { return d; } },
  set(k, v) { try { localStorage.setItem('arcnave.h.' + k, JSON.stringify(v)); } catch (e) { /* private mode */ } },
};
