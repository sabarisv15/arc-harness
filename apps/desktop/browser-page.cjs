// Functions that run INSIDE a web page of the built-in browser (browser.cjs) and of the user's Chrome
// (apps/chrome-extension/page.js holds the same functions; browser.test.cjs checks the two copies match). Each one is
// self-contained (no closures), so the desktop runs it with executeJavaScript('(' + fn + ')(arg)') and the extension
// with chrome.scripting.executeScript({ func, args }).
//
// Method (Claude in Chrome / the built-in browser, ha-16607400:7 "same browsing capabilities"; the agent tools
// read_page, find, get_page_text): the page is read as text plus a list of the elements the agent can act on, each with
// a ref id kept in a data attribute, its role, name and box, so a later click can name the ref instead of guessing
// pixels. Boxes are in the screenshot frame: CSS px x scale, scale = min(1, 1280 / innerWidth).
'use strict';

/** read_page / find. arg: {query?, max?, textMax?, withText?}. */
function arcPageRead(arg) {
  const a = arg || {};
  const scale = Math.min(1, 1280 / Math.max(1, window.innerWidth));
  const max = a.max || 250;
  const q = String(a.query || '').trim().toLowerCase();
  const W = window.innerWidth, H = window.innerHeight;
  const SEL = 'a[href],button,input,select,textarea,summary,option,[role],[onclick],[contenteditable=""],[contenteditable="true"],[tabindex]:not([tabindex="-1"])'
    + (q ? ',h1,h2,h3,h4,label,p,li,td,th,span,div' : '');
  const IMPLICIT = { A: 'link', BUTTON: 'button', SELECT: 'combobox', TEXTAREA: 'textbox', SUMMARY: 'button', OPTION: 'option',
    H1: 'heading', H2: 'heading', H3: 'heading', H4: 'heading', LABEL: 'label', LI: 'listitem', TD: 'cell', TH: 'cell', P: 'text' };
  const INPUT = { checkbox: 'checkbox', radio: 'radio', button: 'button', submit: 'button', reset: 'button', image: 'button',
    range: 'slider', search: 'searchbox', file: 'button' };
  const sensitive = (e) => {
    if (!e || e.tagName !== 'INPUT' && e.tagName !== 'TEXTAREA') return false;
    const ac = String(e.getAttribute('autocomplete') || '').toLowerCase();
    const id = (String(e.name || '') + ' ' + String(e.id || '')).toLowerCase();
    return e.type === 'password' || /cc-|one-time-code|current-password|new-password/.test(ac) || /cvv|cvc|card.?num|iban|otp/.test(id);
  };
  const clip = (s, n) => { s = String(s || '').replace(/\s+/g, ' ').trim(); return s.length > n ? s.slice(0, n - 1) + '…' : s; };
  const nameOf = (e) => {
    const lb = e.getAttribute('aria-labelledby');
    if (lb) { const t = lb.split(/\s+/).map((i) => (document.getElementById(i) || {}).innerText || '').join(' '); if (t.trim()) return clip(t, 100); }
    const direct = e.getAttribute('aria-label') || e.getAttribute('alt') || e.getAttribute('title');
    if (direct) return clip(direct, 100);
    if (e.labels && e.labels.length) return clip(e.labels[0].innerText, 100);
    if (e.tagName === 'INPUT' || e.tagName === 'TEXTAREA') return clip(e.getAttribute('placeholder') || e.name || (e.type === 'submit' ? e.value : ''), 100);
    const img = e.querySelector && e.querySelector('img[alt]');
    return clip(e.innerText || (img && img.alt) || e.value || '', 100);
  };
  const visible = (e, r) => {
    if (r.width < 1 || r.height < 1) return false;
    const s = getComputedStyle(e);
    return s.visibility !== 'hidden' && s.display !== 'none' && Number(s.opacity) !== 0;
  };
  window.__arcnaveRef = window.__arcnaveRef || 0;
  const out = [];
  let password = false;
  for (const e of document.querySelectorAll(SEL)) {
    const r = e.getBoundingClientRect();
    if (!visible(e, r)) continue;
    if (e.tagName === 'INPUT' && e.type === 'hidden') continue;
    if (sensitive(e)) password = true;
    const role = e.getAttribute('role') || (e.tagName === 'INPUT' ? (INPUT[e.type] || 'textbox') : IMPLICIT[e.tagName] || (e.isContentEditable ? 'textbox' : 'generic'));
    const name = nameOf(e);
    if (q) {
      const hay = (role + ' ' + name + ' ' + (e.getAttribute('placeholder') || '')).toLowerCase();
      if (!hay.includes(q)) continue;
    }
    if (!q && role === 'generic' && !name) continue;
    if (!e.dataset.arcnaveRef) e.dataset.arcnaveRef = String(++window.__arcnaveRef);
    const row = { ref: e.dataset.arcnaveRef, role, name, tag: e.tagName.toLowerCase(),
      box: { x: Math.round(r.left * scale), y: Math.round(r.top * scale), w: Math.round(r.width * scale), h: Math.round(r.height * scale) },
      in_view: r.bottom > 0 && r.right > 0 && r.top < H && r.left < W };
    if (e.tagName === 'INPUT' && e.type) row.type = e.type;
    if (e.disabled) row.disabled = true;
    if (e.type === 'checkbox' || e.type === 'radio') row.checked = !!e.checked;
    if ((e.tagName === 'INPUT' || e.tagName === 'TEXTAREA' || e.tagName === 'SELECT') && e.type !== 'checkbox' && e.type !== 'radio') {
      if (sensitive(e)) row.sensitive = true;                      // its value is never read
      else if (e.value) row.value = clip(e.value, 120);
    }
    if (e.tagName === 'A') row.href = clip(e.href, 200);
    Object.defineProperty(row, '__el', { value: e, enumerable: false });
    out.push(row);
    if (out.length >= (q ? 1500 : max)) break;
  }
  // find: the smallest element that matches wins (a container whose child matched too is dropped)
  let rows = out;
  if (q) rows = out.filter((r) => !out.some((o) => o !== r && r.__el.contains(o.__el))).slice(0, max);
  const res = { url: location.href, title: document.title, viewport: { width: Math.round(W * scale), height: Math.round(H * scale) },
    scale, scroll_y: Math.round(window.scrollY * scale), page_height: Math.round(document.documentElement.scrollHeight * scale),
    elements: rows.map((r) => ({ ...r })), truncated: rows.length >= max, password_field: password };
  if (a.withText) res.text = clip(document.body ? document.body.innerText : '', a.textMax || 12000);
  return res;
}

/** get_text: the main reading text (article / main first, else the body), as get_page_text does. arg: {max?}. */
function arcPageText(arg) {
  const max = (arg && arg.max) || 50000;
  const root = document.querySelector('article') || document.querySelector('main') || document.querySelector('[role="main"]') || document.body;
  let t = root ? root.innerText : '';
  t = t.replace(/\n{3,}/g, '\n\n').trim();
  const pw = !!document.querySelector('input[type="password"]');
  return { url: location.href, title: document.title, text: t.length > max ? t.slice(0, max) : t, truncated: t.length > max, password_field: pw };
}

/** A ref's centre in CSS px, scrolled into view first. arg: {ref}. */
function arcPageRefPoint(arg) {
  const e = document.querySelector('[data-arcnave-ref="' + String(arg && arg.ref).replace(/[^0-9]/g, '') + '"]');
  if (!e) return { error: 'no element with ref ' + (arg && arg.ref) + ' (read the page again)' };
  e.scrollIntoView({ block: 'center', inline: 'center' });
  const r = e.getBoundingClientRect();
  return { x: r.left + r.width / 2, y: r.top + r.height / 2, tag: e.tagName.toLowerCase() };
}

/** What has the keyboard focus, and is it a password / payment / one-time-code field (never typed into). */
function arcPageFocus() {
  let e = document.activeElement;
  while (e && e.shadowRoot && e.shadowRoot.activeElement) e = e.shadowRoot.activeElement;
  if (!e || e === document.body) return { tag: '', sensitive: false };
  const ac = String(e.getAttribute('autocomplete') || '').toLowerCase();
  const id = (String(e.name || '') + ' ' + String(e.id || '')).toLowerCase();
  const sens = (e.tagName === 'INPUT' || e.tagName === 'TEXTAREA')
    && (e.type === 'password' || /cc-|one-time-code|current-password|new-password/.test(ac) || /cvv|cvc|card.?num|iban|otp/.test(id));
  return { tag: e.tagName.toLowerCase(), type: e.type || '', sensitive: !!sens, url: location.href };
}

/** Record a workflow (Claude in Chrome, ha-12012173:85-91; step shape after the Chrome DevTools Recorder: each step
 *  names the element by role, accessible name and a CSS selector). Runs in an ISOLATED world (Electron
 *  executeJavaScriptInIsolatedWorld / chrome.scripting's default world), so the page's own scripts cannot see the nonce
 *  or the listeners, and only events the user really made count (Event.isTrusted: a page script's el.click() is false).
 *  Typing becomes one step per field when the field is left, changed or Enter/Tab is pressed (DevTools Recorder
 *  "change" steps); a password / card / one-time-code field gives a placeholder, its value is never read.
 *  arg: {nonce, via: 'console' | 'chrome'} starts; {stop: true} stops and returns the typing not yet sent. */
function arcPageRecorder(arg) {
  const a = arg || {};
  const W = window;
  if (W.__arcnaveRecOff) { const left = W.__arcnaveRecOff(); if (a.stop) return left; } else if (a.stop) return [];
  const SECRET = '<the user types their secret here>';
  const clip = (s, n) => { s = String(s || '').replace(/\s+/g, ' ').trim(); return s.length > n ? s.slice(0, n - 1) + '…' : s; };
  const NOTEXT = /^(checkbox|radio|button|submit|reset|image|file|range|color|hidden)$/i;
  const isText = (e) => !!e && e.nodeType === 1 && (e.tagName === 'TEXTAREA' || e.isContentEditable || (e.tagName === 'INPUT' && !NOTEXT.test(e.type || 'text')));
  const sensitive = (e) => {
    if (!e || (e.tagName !== 'INPUT' && e.tagName !== 'TEXTAREA')) return false;
    const ac = String(e.getAttribute('autocomplete') || '').toLowerCase();
    const id = (String(e.name || '') + ' ' + String(e.id || '') + ' ' + String(e.getAttribute('aria-label') || '')).toLowerCase();
    return e.type === 'password' || /cc-|one-time-code|current-password|new-password/.test(ac)
      || /pass|pwd|\bpin\b|cvv|cvc|card.?num|cc.?num|iban|otp|one.?time|security.?code|ssn|aadhaar/.test(id);
  };
  const ROLE = { A: 'link', BUTTON: 'button', SELECT: 'combobox', TEXTAREA: 'textbox', SUMMARY: 'button', OPTION: 'option', LABEL: 'label', IMG: 'image' };
  const INPUT = { checkbox: 'checkbox', radio: 'radio', button: 'button', submit: 'button', reset: 'button', image: 'button', range: 'slider', search: 'searchbox', file: 'button' };
  const roleOf = (e) => e.getAttribute('role') || (e.tagName === 'INPUT' ? (INPUT[String(e.type || '').toLowerCase()] || 'textbox') : ROLE[e.tagName] || (e.isContentEditable ? 'textbox' : 'generic'));
  const nameOf = (e) => {
    const lb = e.getAttribute('aria-labelledby');
    if (lb) { const t = lb.split(/\s+/).map((i) => (document.getElementById(i) || {}).innerText || '').join(' '); if (t.trim()) return clip(t, 100); }
    const direct = e.getAttribute('aria-label') || e.getAttribute('alt') || e.getAttribute('title');
    if (direct) return clip(direct, 100);
    if (e.labels && e.labels.length) return clip(e.labels[0].innerText, 100);
    if (e.tagName === 'INPUT' || e.tagName === 'TEXTAREA') return clip(e.getAttribute('placeholder') || e.name || (/^(submit|button|reset)$/.test(e.type) ? e.value : ''), 100);
    const img = e.querySelector && e.querySelector('img[alt]');
    return clip(e.innerText || (img && img.alt) || '', 100);
  };
  const esc = (s) => (W.CSS && W.CSS.escape ? W.CSS.escape(s) : String(s).replace(/[^\w-]/g, (c) => '\\' + c));
  const uniq = (s) => { try { return document.querySelectorAll(s).length === 1; } catch { return false; } };
  const selectorOf = (el) => {
    if (el.id && uniq('#' + esc(el.id))) return '#' + esc(el.id);
    for (const at of ['data-testid', 'data-test', 'name', 'aria-label']) {
      const v = el.getAttribute(at);
      if (v) { const s = el.tagName.toLowerCase() + '[' + at + '="' + v.replace(/["\\]/g, '\\$&') + '"]'; if (uniq(s)) return s; }
    }
    const parts = [];
    for (let e = el; e && e.nodeType === 1 && e !== document.documentElement && parts.length < 8; e = e.parentElement) {
      if (e !== el && e.id && uniq('#' + esc(e.id))) { parts.unshift('#' + esc(e.id)); break; }
      let i = 1;
      for (let s = e.previousElementSibling; s; s = s.previousElementSibling) if (s.tagName === e.tagName) i++;
      parts.unshift(e.tagName.toLowerCase() + ':nth-of-type(' + i + ')');
    }
    return parts.join(' > ');
  };
  const target = (e) => {
    const t = { role: roleOf(e), name: nameOf(e), selector: selectorOf(e), tag: e.tagName.toLowerCase() };
    if (!isText(e)) { const tx = clip(e.innerText, 80); if (tx && tx !== t.name) t.text = tx; }
    if (sensitive(e)) t.sensitive = true;
    return t;
  };
  const send = (step) => {
    step.url = location.href;
    if (a.via === 'chrome') { try { chrome.runtime.sendMessage({ type: 'arcnave-rec', nonce: a.nonce, step }).catch(() => {}); } catch { /* extension reloaded */ } }
    else console.debug(a.nonce + JSON.stringify(step));
  };
  const dirty = new Set();                 // fields typed into since their last step
  let keyAt = 0;                           // when the last key step was sent
  const typed = (e) => {
    const step = { action: 'type', target: target(e) };
    step.text = sensitive(e) ? SECRET : String((e.isContentEditable ? e.innerText : e.value) || '').slice(0, 2000);
    return step;
  };
  const flush = (e) => { if (e && dirty.has(e)) { dirty.delete(e); send(typed(e)); } };
  const CLICKABLE = 'a[href],button,input,select,textarea,summary,label,option,[role],[onclick],[contenteditable=""],[contenteditable="true"],[tabindex]:not([tabindex="-1"])';
  const first = (ev) => { let e = ev.composedPath ? ev.composedPath()[0] : ev.target; if (e && e.nodeType !== 1) e = e.parentElement; return e; };
  const on = {
    input: (ev) => { const e = first(ev); if (ev.isTrusted && isText(e)) dirty.add(e); },
    change: (ev) => {
      if (!ev.isTrusted) return;
      const e = first(ev);
      if (e && e.tagName === 'SELECT') { const o = e.selectedOptions && e.selectedOptions[0]; send({ action: 'select', target: target(e), text: clip(o ? o.text : e.value, 200) }); } else flush(e);
    },
    focusout: (ev) => { if (ev.isTrusted) flush(first(ev)); },
    keydown: (ev) => {
      if (!ev.isTrusted || ev.isComposing) return;
      const k = ev.key;
      if (!k || /^(Shift|Control|Alt|Meta|CapsLock|Dead|Unidentified|Process|AltGraph)$/.test(k)) return;
      const mod = ev.ctrlKey || ev.metaKey || ev.altKey;
      let e = document.activeElement;
      while (e && e.shadowRoot && e.shadowRoot.activeElement) e = e.shadowRoot.activeElement;
      const inText = isText(e);
      const special = /^(Enter|Escape|Tab|F\d{1,2})$/.test(k) || (!inText && /^(ArrowUp|ArrowDown|ArrowLeft|ArrowRight|PageUp|PageDown|Home|End|Backspace|Delete| )$/.test(k));
      if (!mod && !special) return;          // plain typing: the field's text is the step
      if (inText) flush(e);                  // the text before Enter / Tab first, then the key
      const key = k === ' ' ? 'Space' : k.length === 1 ? k.toLowerCase() : k;
      const combo = [ev.ctrlKey && 'ctrl', ev.altKey && 'alt', ev.shiftKey && (mod || k.length > 1) && 'shift', ev.metaKey && 'meta', key].filter(Boolean).join('+');
      keyAt = Date.now();
      send({ action: 'key', text: combo, ...(inText ? { target: target(e) } : {}) });
    },
    click: (ev) => {
      if (!ev.isTrusted || ev.button !== 0) return;
      // Enter in a form clicks its submit button, Enter / Space on a button clicks it: that click (detail 0, no mouse)
      // is the key step just sent, not a step of its own
      if (ev.detail === 0 && Date.now() - keyAt < 1000) return;
      const e = first(ev);
      if (!e || !e.closest) return;
      const c = e.closest(CLICKABLE) || e;
      if (isText(c) || c.tagName === 'SELECT' || c.tagName === 'OPTION') return;   // focusing a field: its typing is the step
      if (c.tagName === 'LABEL' && c.control) return;                               // the control's own click (or typing) follows
      send({ action: 'click', target: target(c) });
    },
    pagehide: () => { for (const e of [...dirty]) flush(e); },
  };
  for (const [k, f] of Object.entries(on)) (k === 'pagehide' ? W : document).addEventListener(k, f, true);
  W.__arcnaveRecOff = () => {
    for (const [k, f] of Object.entries(on)) (k === 'pagehide' ? W : document).removeEventListener(k, f, true);
    W.__arcnaveRecOff = null;
    const left = [];
    for (const e of [...dirty]) { const s = typed(e); s.url = location.href; left.push(s); }
    dirty.clear();
    return left;
  };
  return true;
}

module.exports = { arcPageRead, arcPageText, arcPageRefPoint, arcPageFocus, arcPageRecorder };
