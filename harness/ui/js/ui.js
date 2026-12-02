// Shared pieces of the shell: pop-up menus (with sub-menus, checks, switches), dialogs, switches, downloads.
import { h, icon } from './util.js';

const open = [];                                   // menus now on screen, outermost first

function closeFrom(i) { while (open.length > i) { const m = open.pop(); m.el.remove(); m.onClose && m.onClose(); } }
export function closeMenus() { closeFrom(0); }

document.addEventListener('pointerdown', (e) => {
  if (!open.length) return;
  if (open.some((m) => m.el.contains(e.target) || (m.anchor && m.anchor.contains(e.target)))) return;
  closeFrom(0);
}, true);
document.addEventListener('keydown', (e) => {
  if (e.isComposing) return;
  if (e.key === 'Escape' && open.length) {
    e.stopPropagation(); e.preventDefault();
    const top = open[open.length - 1];
    closeFrom(open.length - 1);
    if (top && top.anchor && top.anchor.isConnected) top.anchor.focus();
    return;
  }
  if (!open.length) return;
  const top = open[open.length - 1];
  const btns = [...top.el.querySelectorAll('button.menu-item:not(:disabled)')];
  if (!btns.length) return;
  const idx = btns.indexOf(document.activeElement);
  if (e.key === 'ArrowDown') { e.preventDefault(); btns[(idx + 1) % btns.length].focus(); }
  else if (e.key === 'ArrowUp') { e.preventDefault(); btns[(idx - 1 + btns.length) % btns.length].focus(); }
  else if (e.key === 'Home') { e.preventDefault(); btns[0].focus(); }
  else if (e.key === 'End') { e.preventDefault(); btns[btns.length - 1].focus(); }
  else if (e.key === 'ArrowLeft' && open.length > 1) {
    e.preventDefault();
    const prev = open[open.length - 1];
    closeFrom(open.length - 1);
    if (prev && prev.anchor && prev.anchor.isConnected) prev.anchor.focus();
  }
}, true);
addEventListener('blur', () => closeFrom(0));
addEventListener('resize', () => closeFrom(0));

function place(el, anchor, { side = 'below', align = 'start' } = {}) {
  const r = anchor.getBoundingClientRect ? anchor.getBoundingClientRect() : anchor;   // an element, or {left, top, right, bottom}
  const w = el.offsetWidth, ht = el.offsetHeight, pad = 8;
  let x, y;
  if (side === 'right') { x = r.right + 4; y = r.top - 6; if (x + w > innerWidth - pad) x = r.left - w - 4; }
  else {
    x = align === 'end' ? r.right - w : r.left;
    y = side === 'above' ? r.top - ht - 6 : r.bottom + 6;
    if (side === 'below' && y + ht > innerHeight - pad && r.top - ht - 6 > pad) y = r.top - ht - 6;
    if (side === 'above' && y < pad) y = r.bottom + 6;
  }
  el.style.left = Math.max(pad, Math.min(x, innerWidth - w - pad)) + 'px';
  el.style.top = Math.max(pad, Math.min(y, innerHeight - ht - pad)) + 'px';
  el.style.setProperty('--origin', (y < r.top - 1 ? 'bottom' : 'top') + ' ' + (x + w / 2 < r.left + r.width / 2 - 1 ? 'right' : 'left'));   // it grows out of its button
}

/** A menu beside `anchor`. items: {label, icon, sub, kbd, checked, danger, disabled, onclick, submenu: [...] | () => [...],
 *  switch: bool (a switch row; onclick(newState))} | {sep: true} | {head: 'text'} | {node: Element}. Returns a closer. */
export function menu(anchor, items, opts = {}) {
  const depth = opts.depth || 0;
  if (!depth && open.length && open[0].anchor === anchor) { closeFrom(0); return () => {}; }   // the same button again closes it
  closeFrom(depth);
  const el = h('div', { class: 'menu' + (opts.class ? ' ' + opts.class : ''), role: 'menu' });
  if (opts.width) el.style.width = opts.width + 'px';
  const me = { el, anchor, onClose: opts.onClose };
  for (const it of items.filter(Boolean)) {
    if (it.sep) { el.append(h('div', { class: 'menu-sep' })); continue; }
    if (it.head) { el.append(h('div', { class: 'menu-head', text: it.head })); continue; }
    if (it.node) { el.append(it.node); continue; }
    const row = h('button', { class: 'menu-item' + (it.danger ? ' danger' : ''), type: 'button', role: 'menuitem', disabled: it.disabled },
      it.icon ? (typeof it.icon === 'string' ? icon(it.icon, 16) : it.icon) : null,
      h('span', { class: 'menu-text' }, h('span', { text: it.label }), it.sub ? h('small', { text: it.sub }) : null),
      it.kbd ? h('kbd', { text: it.kbd }) : null,
      it.right ? h('span', { class: 'menu-right', text: it.right }) : null,
      'switch' in it ? sw(it.switch) : null,
      it.checked ? icon('check', 15) : null,
      it.submenu ? icon('chevR', 14) : null);
    if (it.checked) row.classList.add('checked');
    const openSub = () => menu(row, typeof it.submenu === 'function' ? it.submenu() : it.submenu, { depth: depth + 1, side: 'right', width: it.subWidth });
    row.addEventListener('click', () => {
      if (it.submenu) { openSub(); return; }
      if ('switch' in it) { it.switch = !it.switch; row.querySelector('.sw').classList.toggle('on', it.switch); it.onclick && it.onclick(it.switch); return; }
      closeFrom(0);
      it.onclick && it.onclick();
    });
    row.addEventListener('pointerenter', () => { if (it.submenu) openSub(); else closeFrom(depth + 1); });
    el.append(row);
  }
  document.body.append(el);
  place(el, opts.at || anchor, { side: opts.side || 'below', align: opts.align || 'start' });
  open.push(me);
  return () => { const i = open.indexOf(me); if (i >= 0) closeFrom(i); };
}

/** A free pop-over (any content) beside an anchor; closes like a menu. */
export function popover(anchor, node, opts = {}) {
  if (open.length && open[0].anchor === anchor) { closeFrom(0); return () => {}; }
  closeFrom(0);
  const el = h('div', { class: 'menu pop' + (opts.class ? ' ' + opts.class : '') }, node);
  if (opts.width) el.style.width = opts.width + 'px';
  document.body.append(el);
  place(el, anchor, { side: opts.side || 'below', align: opts.align || 'start' });
  const me = { el, anchor, onClose: opts.onClose };
  open.push(me);
  return () => { const i = open.indexOf(me); if (i >= 0) closeFrom(i); };
}

function sw(on) { return h('span', { class: 'sw' + (on ? ' on' : ''), 'aria-hidden': 'true' }, h('i')); }

/** A switch button. onchange(newState). */
export function toggle(on, onchange, label) {
  const b = h('button', { class: 'sw' + (on ? ' on' : ''), type: 'button', role: 'switch', 'aria-checked': String(!!on), 'aria-label': label || 'Toggle' }, h('i'));
  b.addEventListener('click', () => { on = !on; b.classList.toggle('on', on); b.setAttribute('aria-checked', String(on)); onchange(on); });
  return b;
}

/** A small drop-down button: options [[value, label]]. */
export function select(value, options, onchange) {
  const lab = h('span', { text: (options.find((o) => o[0] === value) || options[0])[1] });
  const b = h('button', { class: 'btn soft sel', type: 'button' }, lab, icon('chev', 14));
  b.addEventListener('click', () => menu(b, options.map(([v, l]) => ({ label: l, checked: v === value, onclick: () => { value = v; lab.textContent = l; onchange(v); } })), { align: 'end' }));
  return b;
}

/** A dialog in the middle of the window. Returns {el, body, close}. */
const dialogStack = [];
document.addEventListener('keydown', (e) => {
  if (e.isComposing || !dialogStack.length) return;
  const top = dialogStack[dialogStack.length - 1];
  if (e.key === 'Escape' && !open.length) {
    e.stopPropagation(); e.preventDefault(); top.close(); return;
  }
  if (e.key === 'Tab') {
    const focusables = [...top.card.querySelectorAll('a[href], button:not(:disabled), input:not(:disabled), textarea:not(:disabled), select:not(:disabled), [tabindex]:not([tabindex="-1"])')].filter((el) => el.offsetParent !== null);
    if (!focusables.length) return;
    const first = focusables[0], last = focusables[focusables.length - 1];
    if (e.shiftKey && (document.activeElement === first || !top.card.contains(document.activeElement))) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && (document.activeElement === last || !top.card.contains(document.activeElement))) { e.preventDefault(); first.focus(); }
  }
}, true);

export function dialog({ title, body, cls = '', onClose, foot } = {}) {
  const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  let closed = false;
  const close = () => {
    if (closed) return;
    closed = true;
    const i = dialogStack.findIndex((x) => x.box === box);
    if (i >= 0) dialogStack.splice(i, 1);
    box.remove();
    if (opener && opener.isConnected) opener.focus();
    onClose && onClose();
  };
  const bodyEl = h('div', { class: 'dlg-body' }, body);
  const card = h('div', { class: 'dlg-card ' + cls, role: 'dialog', 'aria-modal': 'true', 'aria-label': title || 'Dialog', tabindex: '-1' },
    title ? h('div', { class: 'dlg-head' }, h('h2', { text: title }), h('button', { class: 'ib round', type: 'button', 'aria-label': 'Close', onclick: close }, icon('x', 16))) : null,
    bodyEl, foot ? h('div', { class: 'dlg-foot' }, foot) : null);
  const box = h('div', { class: 'dlg', onpointerdown: (e) => { if (e.target === box) close(); } }, card);
  dialogStack.push({ box, card, close });
  document.body.append(box);
  const first = card.querySelector('input, textarea, button') || card;
  setTimeout(() => { if (!closed) first.focus(); }, 30);
  return { el: card, body: bodyEl, close };
}

/** Ask for one line of text. Resolves to the text, or null. */
export function promptText({ title, label, value = '', placeholder = '', ok = 'Save' }) {
  return new Promise((res) => {
    let done = false;
    const input = h('input', { class: 'field', type: 'text', value, placeholder, 'aria-label': label || title, maxlength: '120' });
    const finish = (v) => { if (done) return; done = true; d.close(); res(v); };
    const d = dialog({ title, body: [label ? h('label', { class: 'field-label', text: label }) : null, input], cls: 'small', onClose: () => { if (!done) { done = true; res(null); } },
      foot: [h('button', { class: 'btn ghost', type: 'button', onclick: () => finish(null) }, 'Cancel'), h('button', { class: 'btn dark', type: 'button', onclick: () => finish(input.value.trim() || null) }, ok)] });
    input.addEventListener('keydown', (e) => { if (!e.isComposing && e.key === 'Enter') finish(input.value.trim() || null); });
    input.select();
  });
}

/** Ask yes or no. Resolves true or false. */
export function confirmBox({ title, text, ok = 'Delete', danger = true }) {
  return new Promise((res) => {
    let done = false;
    const finish = (v) => { if (done) return; done = true; d.close(); res(v); };
    const d = dialog({ title, body: h('p', { class: 'dlg-text', text }), cls: 'small', onClose: () => { if (!done) { done = true; res(false); } },
      foot: [h('button', { class: 'btn ghost', type: 'button', onclick: () => finish(false) }, 'Cancel'), h('button', { class: 'btn ' + (danger ? 'danger' : 'dark'), type: 'button', onclick: () => finish(true) }, ok)] });
  });
}

/** Save text (or a Blob) as a file through the browser's download. */
export function download(name, data, type = 'text/plain;charset=utf-8') {
  const url = URL.createObjectURL(data instanceof Blob ? data : new Blob([data], { type }));
  const a = h('a', { href: url, download: name });
  document.body.append(a); a.click(); a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 4000);
}
