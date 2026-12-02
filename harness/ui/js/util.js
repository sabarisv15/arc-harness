// Small helpers: elements, icons, local settings, time and text.
import { ICON_NODES } from './icon-data.js';

// Children given as null or false are left out everywhere (h() already does this; replaceChildren and append did not).
for (const P of [Element.prototype, DocumentFragment.prototype]) {
  for (const m of ['replaceChildren', 'append']) {
    const orig = P[m];
    P[m] = function (...kids) { return orig.apply(this, kids.flat().filter((k) => k != null && k !== false)); };
  }
}

/** h('div', {class: 'x', onclick: fn, 'aria-label': '…'}, child, 'text', …) */
export function h(tag, props, ...kids) {
  const n = document.createElement(tag);
  for (const [k, v] of Object.entries(props || {})) {
    if (v == null || v === false) continue;
    if (k === 'class') n.className = v;
    else if (k === 'text') n.textContent = v;
    else if (k.startsWith('on')) n.addEventListener(k.slice(2), v);
    else if (k === 'hidden') n.hidden = true;
    else n.setAttribute(k, v === true ? '' : v);
  }
  for (const c of kids.flat()) if (c != null && c !== false) n.append(c);
  return n;
}

export function icon(name, size = 18) {
  const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  s.setAttribute('viewBox', '0 0 24 24'); s.setAttribute('width', size); s.setAttribute('height', size);
  s.setAttribute('fill', 'none'); s.setAttribute('stroke', 'currentColor'); s.setAttribute('stroke-width', size <= 15 ? '2' : '1.8');
  s.setAttribute('stroke-linecap', 'round'); s.setAttribute('stroke-linejoin', 'round'); s.setAttribute('aria-hidden', 'true');
  // every icon is a Lucide icon (js/icon-data.js); an unknown name draws the plain file icon
  for (const [tag, attrs] of (ICON_NODES[name] || ICON_NODES.file)) { const n = document.createElementNS('http://www.w3.org/2000/svg', tag); for (const k in attrs) n.setAttribute(k, attrs[k]); s.append(n); }
  return s;
}

/** The turning ring shown while something is going on (Lucide loader-circle). */
export function spinner(size = 15) { const s = icon('loader', size); s.classList.add('spin'); return s; }

/** Settings kept on this computer (localStorage), JSON values under an "arc." prefix. */
export const store = {
  get(k, d) { try { const v = localStorage.getItem('arc.' + k); return v == null ? d : JSON.parse(v); } catch (e) { return d; } },
  set(k, v) { try { localStorage.setItem('arc.' + k, JSON.stringify(v)); } catch (e) { /* full or private */ } },
};

export const reducedMotion = () => matchMedia('(prefers-reduced-motion: reduce)').matches || store.get('calm', false);

export function fmtBytes(n) {
  if (n < 1024) return n + ' B';
  if (n < 1024 * 1024) return (n / 1024).toFixed(n < 10240 ? 1 : 0) + ' KB';
  return (n / 1024 / 1024).toFixed(1) + ' MB';
}

export function fmtSecs(s) {
  s = Math.max(0, Math.round(s));
  return s < 60 ? s + ' s' : Math.floor(s / 60) + ' min ' + (s % 60 ? (s % 60) + ' s' : '');
}

export function ago(ts) {
  const s = Math.max(0, Date.now() / 1000 - ts);
  if (s < 90) return 'just now';
  if (s < 3600) return Math.round(s / 60) + ' min ago';
  if (s < 86400) return Math.round(s / 3600) + ' h ago';
  if (s < 86400 * 7) return Math.round(s / 86400) + ' d ago';
  return new Date(ts * 1000).toLocaleDateString(undefined, { day: 'numeric', month: 'short' });
}

export const baseName = (p) => String(p || '').replace(/[\\/]+$/, '').split(/[\\/]/).pop() || '';

/** A small stable number from a string (book colours on the shelf, pebble shapes). */
export function hash(s) {
  let x = 2166136261;
  for (let i = 0; i < s.length; i++) { x ^= s.charCodeAt(i); x = Math.imul(x, 16777619); }
  return x >>> 0;
}

/** What the student typed, out of the task text the harness stored (it adds attachment summaries and notes). */
export function cleanTask(t) {
  let s = String(t || '');
  const atts = [];
  let m;
  while ((m = /^\[Attached\] ([^\n]*)[\s\S]*?\n\n(?=\[Attached\] |[^[])/.exec(s))) { atts.push(m[1].trim().replace(/^(?:Document|Image|File) (.+?), .*$/, '$1')); s = s.slice(m[0].length); }   // the summary's first line names the file
  // a summary that was cut short (the chat list keeps only the start of a task): the file's name is all there is
  atts.forEach((a, i) => { atts[i] = a.replace(/: \d+ pages?$/, ''); });
  const cutOff = /^\[Attached\] (?:Document|Image|File)? ?([^,\n(]{1,80}?)(?=: \d|[,\n(]|$)/.exec(s);
  if (cutOff) { atts.push(cutOff[1].trim()); s = ''; }
  const cut = s.search(/\n\n\[(Today's date:|Web is )/);
  if (cut >= 0) s = s.slice(0, cut);
  return { text: s.trim(), atts };
}

let toastBox;
export function toast(text, ms = 3200, { kind } = {}) {
  if (!toastBox) { toastBox = h('div', { class: 'toasts', role: 'status', 'aria-live': 'polite', 'aria-atomic': 'false' }); document.body.append(toastBox); }
  const t = h('div', { class: 'toast' + (kind ? ' ' + kind : ''), role: kind === 'error' ? 'alert' : 'status', text });
  toastBox.append(t);
  setTimeout(() => { t.classList.add('out'); setTimeout(() => t.remove(), 220); }, ms);
}

/** Copy text. The button that was pressed shows a tick for a moment; from a menu, a small note says so. */
export async function copyText(text, btn) {
  btn = btn || (document.activeElement && document.activeElement.closest && document.activeElement.closest('button.ib, button.code-copy, button.btn'));
  if (btn && !btn.isConnected) btn = null;
  let ok = true;
  try { await navigator.clipboard.writeText(text); }
  catch (e) {                                   // no clipboard permission (an unfocused window): the older way
    const ta = document.createElement('textarea'); ta.value = text; ta.style.cssText = 'position:fixed;left:-9999px;top:0';
    document.body.append(ta); ta.select();
    try { ok = document.execCommand('copy'); } catch (x) { ok = false; }
    ta.remove(); if (btn) btn.focus({ preventScroll: true });
  }
  if (!ok) { toast('Could not copy'); return; }
  const svg = btn && btn.querySelector('svg');
  if (!svg || btn.dataset.copied) { if (!btn) toast('Copied'); return; }
  const tick = icon('check', Number(svg.getAttribute('width')) || 16);
  btn.dataset.copied = '1'; btn.classList.add('copied'); svg.replaceWith(tick);
  setTimeout(() => { tick.replaceWith(svg); btn.classList.remove('copied'); delete btn.dataset.copied; }, 1500);
}
