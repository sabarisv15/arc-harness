// 2026-11-28 parity pass (apps/docs/claude-parity-audit-20261128.md, area C): what Claude's artifact panel has and the
// file panel lacked. Sources: Claude Help "Artifacts" (docs/reference/anthropic-raw/inv/raw/APP/ha-17153992.txt:60-83)
// and "Create and edit files" (ha-12111783.txt:137): Mermaid diagrams and React components render; an artifact can be
// edited in place, has versions, and a broken page offers "Try fixing". Libraries are local copies (apps/web/vendor,
// owner OK 2026-11-28): mermaid 11.4.1, react + react-dom 18.3.1, @babel/standalone 7.26.4.
import { el, iconBtn, toast, menu } from './util.js';
import { icon } from './icons.js';
import { api } from './api.js';
import { pageCsp } from '../../js/sandbox.js';

const VENDOR = new URL('../../vendor/', import.meta.url).href;
const loaded = new Map();

/** A vendor script loaded once, on first use. */
export function loadScript(rel) {
  if (!loaded.has(rel)) {
    loaded.set(rel, new Promise((resolve, reject) => {
      const s = document.createElement('script');
      s.src = VENDOR + rel; s.async = true;
      s.onload = () => resolve(); s.onerror = () => { loaded.delete(rel); reject(new Error('Could not load ' + rel)); };
      document.head.appendChild(s);
    }));
  }
  return loaded.get(rel);
}

const vendorText = new Map();
async function vendorSource(rel) {
  if (!vendorText.has(rel)) vendorText.set(rel, fetch(VENDOR + rel).then((r) => { if (!r.ok) throw new Error(rel); return r.text(); }));
  return vendorText.get(rel);
}

/* ------------------------------------------------------------------ Mermaid */
let mermaidReady = null, mermaidN = 0;
/** Draw Mermaid source into `box` as SVG. Mermaid's "strict" security level escapes labels and turns off click
 *  handlers in diagrams (mermaid docs, securityLevel), so model text cannot add script. */
export async function renderMermaid(box, src) {
  if (!mermaidReady) {
    mermaidReady = loadScript('mermaid/mermaid.min.js').then(() => {
      const dark = document.documentElement.dataset.theme === 'dark';
      window.mermaid.initialize({ startOnLoad: false, securityLevel: 'strict', theme: dark ? 'dark' : 'default', fontFamily: 'inherit' });
    });
  }
  await mermaidReady;
  const id = 'mmd-' + (++mermaidN);
  try {
    const { svg } = await window.mermaid.render(id, src);
    box.innerHTML = svg;
    box.classList.add('mmd-ok');
    return true;
  } catch (e) {
    document.getElementById('d' + id)?.remove();          // mermaid leaves a broken node behind
    box.textContent = '';
    box.appendChild(el('p', 'widget-missing', 'This diagram has an error: ' + String(e.message || e).split('\n')[0].slice(0, 200)));
    return false;
  }
}

/** Code blocks marked ```mermaid inside an answer become diagrams, with the source one click away. */
export function upgradeMermaidBlocks(root) {
  root.querySelectorAll('.code-block').forEach((wrap) => {
    const code = wrap.querySelector('code.language-mermaid');
    if (!code || wrap.dataset.mmd) return;
    wrap.dataset.mmd = '1';
    const src = code.textContent;
    const fig = el('div', 'mmd-fig');
    const view = el('div', 'mmd-view');
    fig.appendChild(view);
    const tog = el('button', 'code-copy mmd-toggle'); tog.type = 'button';
    tog.append(icon('code', { size: 14 }), el('span', '', 'Code'));
    const pre = wrap.querySelector('pre');
    pre.hidden = true;
    tog.addEventListener('click', () => { pre.hidden = !pre.hidden; fig.hidden = !pre.hidden; tog.lastChild.textContent = pre.hidden ? 'Code' : 'Diagram'; });
    wrap.querySelector('.code-head')?.appendChild(tog);
    wrap.insertBefore(fig, pre);
    renderMermaid(view, src);
  });
}

/* ------------------------------------------------------------------ React (.jsx / .tsx) */
/** A sandboxed page that runs one React component: compiled here with Babel (JSX + TypeScript, ES modules to
 *  CommonJS), then run in the locked frame with React from the local copy. Imports other than react / react-dom
 *  stop with a clear error (and the Try fixing bar). */
export async function jsxSrcdoc(code, web) {
  await loadScript('react/babel.min.js');
  const out = window.Babel.transform(code, {
    filename: 'App.tsx',
    presets: [['react', { runtime: 'classic' }], ['typescript', { allExtensions: true, isTSX: true }]],
    plugins: ['transform-modules-commonjs'],
  }).code;
  const [react, dom] = await Promise.all([vendorSource('react/react.production.min.js'), vendorSource('react/react-dom.production.min.js')]);
  const esc = (s) => s.replace(/<\/script/gi, '<\\/script');
  const dark = document.documentElement.dataset.theme === 'dark';
  return `<!doctype html><meta http-equiv="Content-Security-Policy" content="${pageCsp(web)}"><meta charset="utf-8">` +
    `<meta name="color-scheme" content="${dark ? 'dark' : 'light'}"><style>body{margin:0;font-family:system-ui,sans-serif}</style>` +
    ERROR_HOOK + `<script>${esc(react)}<\/script><script>${esc(dom)}<\/script><div id="root"></div><script>` +
    'var module={exports:{}},exports=module.exports;function require(n){if(n==="react")return React;' +
    'if(n==="react-dom"||n==="react-dom/client")return ReactDOM;throw new Error("The module \\""+n+"\\" is not available here (only react and react-dom).")}\n' +
    esc(out) +
    '\n;(function(){var C=module.exports.default||exports.default||Object.values(module.exports).find(function(v){return typeof v==="function"});' +
    'if(!C)throw new Error("The file has no component to show (export default a component).");' +
    'ReactDOM.createRoot(document.getElementById("root")).render(React.createElement(C));})();<\/script>';
}

/** Put first in a page's srcdoc: uncaught errors go to the parent, which offers "Try fixing" (ha-17153992:83). */
export const ERROR_HOOK = '<script>(function(){function s(m){try{parent.postMessage({arcnavePageError:String(m).slice(0,400)},"*")}catch(e){}}' +
  'addEventListener("error",function(e){s((e.message||"Error")+(e.lineno?" (line "+e.lineno+")":""))});' +
  'addEventListener("unhandledrejection",function(e){s(e.reason&&e.reason.message||e.reason||"Promise rejected")})})()<\/script>';

/** Insert ERROR_HOOK right after the CSP meta of a page srcdoc. */
export function withErrorHook(srcdoc) {
  const i = srcdoc.indexOf('>', srcdoc.indexOf('Content-Security-Policy'));
  return i > 0 ? srcdoc.slice(0, i + 1) + ERROR_HOOK + srcdoc.slice(i + 1) : ERROR_HOOK + srcdoc;
}

/** Watch one frame for page errors; shows the bar under it once. */
// 2026-11-29: errors a page of this chat threw in the panel go to the model with the user's next message (main.js send),
// as Claude's artifact "verify" reads the runtime errors viewers' browsers caught and treats them as data
// (Claude Code v2.1.257 Artifact tool; code.claude.com/docs/en/artifacts). chat id -> Map(path -> error text)
const pageErrors = new Map();
/** The page errors caught in this chat since the last message, and forget them (at most 3, 300 characters each). */
export function takePageErrors(tid) {
  const m = tid && pageErrors.get(tid);
  if (!m) return [];
  pageErrors.delete(tid);
  return [...m].slice(0, 3).map(([path, error]) => ({ path, error }));
}

export function watchFrameErrors(frame, path, { signal, tid = '' } = {}) {
  const on = (e) => {
    if (!frame.isConnected) { removeEventListener('message', on); return; }
    if (e.source !== frame.contentWindow || !e.data || typeof e.data.arcnavePageError !== 'string' || frame.dataset.err) return;
    frame.dataset.err = '1';
    if (tid) {
      if (!pageErrors.has(tid)) pageErrors.set(tid, new Map());
      pageErrors.get(tid).set(path, e.data.arcnavePageError.replace(/[\u0000-\u001f]+/g, ' ').slice(0, 300));
    }
    const bar = el('div', 'pn-fixbar');
    bar.append(icon('circleAlert', { size: 15 }), el('span', '', 'This page has an error: ' + e.data.arcnavePageError.replace(/[\u0000-\u001f]+/g, ' ')));
    const fix = el('button', 'an-btn an-btn--primary an-btn--sm', 'Try fixing'); fix.type = 'button';
    fix.addEventListener('click', () => window.dispatchEvent(new CustomEvent('arcnave:ask', {
      detail: `The file ${path} shows this error when it runs: "${e.data.arcnavePageError.slice(0, 300)}". Please fix the file.`,
    })));
    bar.appendChild(fix);
    frame.before(bar);
  };
  // 2026-11-28 audit: removed when the panel redraws (an AbortSignal per render; DOM addEventListener `signal`, MDN)
  addEventListener('message', on, { signal });
}

/* ------------------------------------------------------------------ versions and editing */
/** The ‹ Versions › button: lists the saved copies of a file, shows one, restores one (ha-17153992:60,70). */
export async function versionsButton(threadId, path, onRestored) {
  const b = iconBtn('history', 'Versions', { size: 16 });
  let rows = [];
  try { rows = (await api(`/api/threads/${encodeURIComponent(threadId)}/versions/${encPath(path)}`)).versions || []; } catch { rows = []; }
  b.hidden = rows.length < 2;
  b.dataset.tip = `${rows.length} versions`;
  b.addEventListener('click', () => menu(b, [...rows].reverse().map((r, i) => ({
    label: `Version ${r.n}${i === 0 ? ' (current)' : ''}`,
    hint: `${new Date(r.at * 1000).toLocaleString(undefined, { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' })} · ${r.source === 'you' ? 'your edit' : r.source}`,
    icon: i === 0 ? 'check' : 'history',
    onClick: async () => {
      if (i === 0) return;
      try { await api(`/api/threads/${encodeURIComponent(threadId)}/versions/${encPath(path)}`, { method: 'POST', body: { n: r.n } }); toast(`Restored version ${r.n}`); onRestored && onRestored(); }
      catch (e) { toast(e.message); }
    },
  })), { align: 'end' }));
  return b;
}

export const encPath = (p) => p.split('/').map(encodeURIComponent).join('/');

const EDITABLE = /\.(html?|svg|md|txt|csv|json|py|jsx?|tsx?|css|mmd|sh|ya?ml|xml|tex)$/i;
export const canEdit = (path) => EDITABLE.test(path);

/** Edit a text artifact in place (Claude: edit the artifact directly, ha-17153992:68): a plain editor, Save / Cancel. */
export async function openEditor(view, { threadId, path, url, onSaved }) {
  let text = '';
  try { const r = await fetch(url, { credentials: 'same-origin' }); if (!r.ok) throw new Error(r.status); text = await r.text(); }
  catch (e) { toast('Could not load the file to edit'); return; }
  view.textContent = '';
  const ta = el('textarea', 'pn-editor'); ta.value = text; ta.spellcheck = false;
  ta.setAttribute('aria-label', `Edit ${path}`);
  const bar = el('div', 'pn-editbar');
  const note = el('span', 'set-help', 'Your edit is saved as a new version; earlier versions stay.');
  const cancel = el('button', 'an-btn an-btn--secondary an-btn--sm', 'Cancel'); cancel.type = 'button';
  const save = el('button', 'an-btn an-btn--primary an-btn--sm', 'Save'); save.type = 'button';
  bar.append(note, cancel, save);
  view.append(bar, ta);
  ta.addEventListener('keydown', (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key === 's') { e.preventDefault(); save.click(); }
    if (e.key === 'Tab') { e.preventDefault(); const a = ta.selectionStart; ta.setRangeText('  ', a, ta.selectionEnd, 'end'); }
  });
  cancel.addEventListener('click', () => onSaved && onSaved(false));
  save.addEventListener('click', async () => {
    save.disabled = true;
    try {
      await api(`/api/threads/${encodeURIComponent(threadId)}/files/${encPath(path)}`, { method: 'PUT', raw: true, body: ta.value, headers: { 'Content-Type': 'text/plain; charset=utf-8' } });
      toast('Saved'); onSaved && onSaved(true);
    } catch (e) { toast('Could not save: ' + e.message); save.disabled = false; }
  });
  ta.focus();
}

/** "Edit with Arcnave" on selected text in a file view (Claude: select part of an artifact and ask for a change,
 *  ha-17153992:69): a small button by the selection puts the request in the message box. */
export function selectionEdit(view, path, { signal } = {}) {
  let btn = null;
  const hide = () => { if (btn) { btn.remove(); btn = null; } };
  view.addEventListener('mouseup', () => setTimeout(() => {
    const sel = getSelection();
    const text = sel && String(sel).trim();
    hide();
    if (!text || text.length < 2 || !sel.rangeCount || !view.contains(sel.anchorNode)) return;
    const r = sel.getRangeAt(0).getBoundingClientRect();
    btn = el('button', 'sel-edit'); btn.type = 'button';
    btn.append(icon('sparkles', { size: 14 }), el('span', '', 'Edit with Arcnave'));
    btn.style.left = Math.round(Math.min(innerWidth - 180, r.left)) + 'px';
    btn.style.top = Math.round(Math.max(8, r.top - 38)) + 'px';
    btn.addEventListener('mousedown', (e) => e.preventDefault());
    btn.addEventListener('click', () => {
      hide();
      window.dispatchEvent(new CustomEvent('arcnave:ask', { detail: `In ${path}, change this part:\n"""\n${text.slice(0, 1500)}\n"""\nTo: ` }));
    });
    document.body.appendChild(btn);
  }, 0));
  view.addEventListener('scroll', hide, { passive: true });
  // 2026-11-28 audit: this document listener was added on every render and never removed; the panel's per-render
  // AbortSignal removes it (DOM addEventListener `signal` option, MDN) and the button with it
  document.addEventListener('pointerdown', (e) => { if (btn && !btn.contains(e.target)) hide(); }, { capture: true, signal });
  if (signal) signal.addEventListener('abort', hide, { once: true });
}

/* ------------------------------------------------------------------ inline visual tools (ha-13979539:5,18-20) */
/** Full screen, copy as image, download and save-to-files for an interactive picture in an answer. */
export function visualTools(slot, src, kind) {
  const bar = el('div', 'vis-tools');
  const full = iconBtn('maximize', 'Full screen', { size: 15 });
  full.addEventListener('click', () => { const f = slot.querySelector('iframe, img, svg') || slot; (f.requestFullscreen ? f : slot).requestFullscreen().catch(() => {}); });
  const dl = iconBtn('downloadLine', 'Download', { size: 15 });
  const ext = kind === 'svg' ? 'svg' : 'html';
  const doc = () => (kind === 'svg' ? src : `<!doctype html><meta charset="utf-8"><title>Arcnave visual</title>${src}`);
  dl.addEventListener('click', () => {
    const a = el('a'); a.href = URL.createObjectURL(new Blob([doc()], { type: ext === 'svg' ? 'image/svg+xml' : 'text/html' }));
    a.download = `visual.${ext}`; document.body.appendChild(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 4000);
  });
  const save = iconBtn('save', 'Save as artifact', { size: 15 });
  save.addEventListener('click', () => window.dispatchEvent(new CustomEvent('arcnave:save-visual', { detail: { name: `visual-${Date.now().toString(36)}.${ext}`, text: doc() } })));
  // copy as image (ha-13979539:18-20): an SVG is drawn on a canvas here; an interactive (HTML) visual is captured by the
  // desktop app (its frame cannot be read from this page), so outside the desktop app that button is not shown
  const copyImg = iconBtn('image', 'Copy as image', { size: 15 });
  const desk = window.arcnaveDesktop;
  copyImg.hidden = kind !== 'svg' && !(desk && desk.captureToClipboard);
  copyImg.addEventListener('click', async () => {
    try {
      if (kind === 'svg') {
        const img = new Image();
        img.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(src);
        await img.decode();
        const w = img.naturalWidth || 800, h = img.naturalHeight || 600, c = document.createElement('canvas');
        c.width = w * 2; c.height = h * 2;
        const g = c.getContext('2d'); g.fillStyle = '#fff'; g.fillRect(0, 0, c.width, c.height); g.drawImage(img, 0, 0, c.width, c.height);
        const blob = await new Promise((r) => c.toBlob(r, 'image/png'));
        await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })]);
      } else {
        const f = slot.querySelector('iframe') || slot;
        const r = f.getBoundingClientRect();
        const res = await desk.captureToClipboard({ x: Math.round(r.left), y: Math.round(r.top), width: Math.round(r.width), height: Math.round(r.height) });
        if (!res || res.ok === false) throw new Error((res && res.error) || 'capture failed');
      }
      toast('Copied as an image');
    } catch (e) { toast('Could not copy the image: ' + (e.message || e)); }
  });
  bar.append(full, copyImg, dl, save);
  slot.appendChild(bar);
}

/* ================================================================== part 2 (2026-11-28 late night, owner: "paniru") */

/* ------------------------------------------------------------------ artifacts that use the model and keep data
   Claude Help "Artifacts" (ha-17153992.txt:218-236): an artifact can call the model (window.arcnave.complete; Claude's is window.claude) and keep
   text data between sessions (window.storage get / set / delete / list, personal or shared, 20 MB, text only); a new
   artifact asks permission the first time it uses Claude. The page has no network (CSP); it asks the app through
   postMessage, the app checks the frame and calls the bridge, which screens the prompt first. */
export const API_SHIM = '<script data-arcnave="1">(function(){var n=0,w={};' +
  'addEventListener("message",function(e){var d=e.data;if(e.source!==parent||!d||!d.arcnaveApiReply)return;var p=w[d.id];if(!p)return;delete w[d.id];if(d.error)p[1](new Error(d.error));else p[0](d.result)});' +
  'function c(op,a){return new Promise(function(res,rej){var id=++n;w[id]=[res,rej];parent.postMessage({arcnaveApi:op,id:id,args:a},"*")})}' +
  'window.arcnave={complete:function(p){return c("complete",{prompt:typeof p==="string"?p:JSON.stringify(p)}).then(function(r){return r.text})}};' +
  'window.storage={get:function(k,s){return c("get",{key:k,shared:!!s}).then(function(r){return r.value==null?null:{key:k,value:r.value,shared:!!s}})},' +
  'set:function(k,v,s){return c("set",{key:k,value:v,shared:!!s}).then(function(){return{key:k,value:v,shared:!!s}})},' +
  'delete:function(k,s){return c("delete",{key:k,shared:!!s}).then(function(){return{key:k,deleted:true,shared:!!s}})},' +
  'list:function(p,s){return c("list",{prefix:p||"",shared:!!s}).then(function(r){return{keys:r.keys,prefix:p,shared:!!s}})}};})()<\/script>';

/* ------------------------------------------------------------------ what a page frame allows (2026-11-29)
   Owner: "panel la velai seiyatha rule ah harness la intro panu aprm atha rule ah seru". The page contract of the
   artifact viewer (the artifact-design skill's "What the viewer's frame allows" and "Browser storage"; Claude Code docs
   code.claude.com/docs/en/artifacts "Page constraints") lets a page: handle form submit events in script, copy text
   from a click, go full screen / lock the pointer from a click, open real links outside the page, keep per-viewer data
   in localStorage (it can come back empty), and jump to #name anchors. Probed 2026-11-29 in a frame with this panel's
   sandbox="allow-scripts" and CSP: submit events never fired, localStorage threw SecurityError, clipboard.writeText
   NotAllowedError, requestFullscreen TypeError, requestPointerLock SecurityError, window.open null. Fixes:
   - sandbox allow-forms (submit events fire; CSP form-action 'none' and the app's frame-navigation guard still stop a
     real submission) and allow-pointer-lock; allow="fullscreen; clipboard-write" (Permissions Policy, MDN <iframe>
     allow); the desktop app grants clipboard-sanitized-write to the main window's subframes (main.cjs appPermission).
   - Links: a trusted click on an http(s) link goes to the app, which opens it only while the click's user activation
     is live (MDN navigator.userActivation; the same check as arcnaveAsk in js/sandbox.js) through window.open, the
     route MCP Apps' ui/open-link already uses (mcpapp.js) -> main.cjs setWindowOpenHandler -> openLink (system browser
     or the Arcnave browser, Settings > Open links in). Scripted window.open still returns null, as in the viewer.
   - Storage: an opaque-origin frame has no Web Storage, so localStorage / sessionStorage are replaced by in-memory
     Storage objects (getItem / setItem / removeItem / clear / key / length / property access). localStorage of a page
     in a chat is kept per page in the app's own localStorage (this computer only, as the viewer keeps it in that
     viewer's browser), at most 2,000,000 characters; sessionStorage lasts while the page is open.
   Left as the viewer has them: alert / confirm / prompt / print do nothing, no downloads, no device APIs. */
const STORE_MAX = 2000000;
const storeName = (key) => 'arcnave.pageStore.' + key;
/** The kept localStorage of one page (`threadId|path`), {} when none. */
export function readPageStore(key) {
  try { const v = JSON.parse(localStorage.getItem(storeName(key)) || '{}'); return v && typeof v === 'object' && !Array.isArray(v) ? v : {}; }
  catch { return {}; }
}
/** The script put first in a page frame: Storage objects (kept when `stored` is an object) and links that open outside. */
export function panelShim(stored) {
  const seed = stored && typeof stored === 'object' ? JSON.stringify(stored).replace(/</g, '\\u003c') : 'null';
  return '<script data-arcnave="1">(function(){' +
    'function mk(seed){var m=Object.create(null),t=0;if(seed)for(var k in seed)m[k]=String(seed[k]);' +
    'function save(){if(!seed)return;clearTimeout(t);t=setTimeout(function(){try{parent.postMessage({arcnaveStore:Object.assign({},m)},"*")}catch(e){}},150)}' +
    'var o={getItem:function(k){k=String(k);return k in m?m[k]:null},setItem:function(k,v){m[String(k)]=String(v);save()},' +
    'removeItem:function(k){delete m[String(k)];save()},clear:function(){for(var k in m)delete m[k];save()},' +
    'key:function(i){var a=Object.keys(m);return i>=0&&i<a.length?a[i]:null}};' +
    'return new Proxy(o,{get:function(x,p){if(p==="length")return Object.keys(m).length;if(p in x)return x[p];return typeof p==="string"&&p in m?m[p]:undefined},' +
    'set:function(x,p,v){m[String(p)]=String(v);save();return true},deleteProperty:function(x,p){delete m[String(p)];save();return true},' +
    'has:function(x,p){return p in x||p in m},ownKeys:function(){return Object.keys(m)},' +
    'getOwnPropertyDescriptor:function(x,p){return typeof p==="string"&&p in m?{value:m[p],enumerable:true,configurable:true,writable:true}:undefined}})}' +
    `var L=mk(${seed}),S=mk(null);` +
    'try{Object.defineProperty(window,"localStorage",{configurable:true,enumerable:true,get:function(){return L}})}catch(e){}' +
    'try{Object.defineProperty(window,"sessionStorage",{configurable:true,enumerable:true,get:function(){return S}})}catch(e){}' +
    'addEventListener("click",function(e){if(!e.isTrusted||e.defaultPrevented||e.button!==0)return;' +
    'var a=e.target&&e.target.closest&&e.target.closest("a[href]");if(!a||a.hasAttribute("download"))return;' +
    'var u;try{u=new URL(a.getAttribute("href"))}catch(x){return}if(!/^https?:$/.test(u.protocol))return;' +
    'e.preventDefault();try{parent.postMessage({arcnaveOpenLink:u.href},"*")}catch(x){}});' +
    '})()<\/script>';
}
/** Give a page frame the panel's sandbox: scripts, form events and pointer lock; full screen and copy by permission. */
export function pageFrame(fr) {
  fr.setAttribute('sandbox', 'allow-scripts allow-forms allow-pointer-lock');   // still no same-origin, popups, downloads, top navigation
  fr.setAttribute('allow', 'fullscreen; clipboard-write');
  fr.setAttribute('referrerpolicy', 'no-referrer');
  return fr;
}
/** Answer one page frame's link clicks and keep its localStorage (`storeKey` = threadId|path, '' = not kept). */
export function attachPageBridge(frame, { storeKey = '', signal } = {}) {
  const on = (e) => {
    if (e.source !== frame.contentWindow || !e.data || typeof e.data !== 'object') return;
    const d = e.data;
    if (typeof d.arcnaveOpenLink === 'string') {
      const ua = navigator.userActivation;                          // a click in the frame activates its ancestors
      if (!(ua && ua.isActive)) return;
      let u; try { u = new URL(d.arcnaveOpenLink); } catch { return; }
      if (u.protocol === 'http:' || u.protocol === 'https:') window.open(u.href, '_blank', 'noopener,noreferrer');
    } else if (storeKey && d.arcnaveStore && typeof d.arcnaveStore === 'object') {
      const s = JSON.stringify(d.arcnaveStore);
      if (s.length > STORE_MAX) return;
      try { localStorage.setItem(storeName(storeKey), s); } catch { /* full or blocked: the page keeps it in memory */ }
    }
  };
  addEventListener('message', on, { signal });
}

/** Insert the hook scripts right after the CSP meta: the error hook, the panel shim (storage, links) and, for files of
 *  a chat, the model/storage API. `store` = the page's kept localStorage, or null to keep nothing. */
export function withHooks(srcdoc, { api = false, store = null } = {}) {
  const add = ERROR_HOOK.replace('<script>', '<script data-arcnave="1">') + panelShim(store) + (api ? API_SHIM : '');
  const i = srcdoc.indexOf('>', srcdoc.indexOf('Content-Security-Policy'));
  return i > 0 ? srcdoc.slice(0, i + 1) + add + srcdoc.slice(i + 1) : add + srcdoc;
}

const aiOk = (key) => { try { return localStorage.getItem('arcnave.artAI.' + key) === '1'; } catch { return false; } };
const aiSet = (key) => { try { localStorage.setItem('arcnave.artAI.' + key, '1'); } catch { /* private mode */ } };
// 2026-11-28 audit: a page calling complete() in a loop opened one Allow box per call. One question per file at a time
// (later calls wait for the same answer), and a "no" holds for this session (Claude: the artifact asks the first time,
// ha-17153992:218-236; a refusal is not asked again until the app restarts)
const aiAsking = new Map(), aiRefused = new Set();

/** Answer the page's model and storage calls (one frame, one file of one chat). */
export function attachArtifactApi(frame, { threadId, path, confirm, signal }) {
  const key = `${threadId}|${path}`;
  const on = async (e) => {
    if (!frame.isConnected) { removeEventListener('message', on); return; }
    const d = e.data;
    if (e.source !== frame.contentWindow || !d || typeof d.arcnaveApi !== 'string' || typeof d.id !== 'number') return;
    const reply = (result, error) => { try { frame.contentWindow.postMessage({ arcnaveApiReply: 1, id: d.id, result, error }, '*'); } catch { /* gone */ } };
    const a = d.args && typeof d.args === 'object' ? d.args : {};
    try {
      if (d.arcnaveApi === 'complete') {
        if (!aiOk(key)) {
          if (aiRefused.has(key)) { reply(null, 'The user did not allow this page to use the model.'); return; }
          let ask = aiAsking.get(key);
          if (!ask) {
            ask = Promise.resolve(confirm(`${path.split('/').pop()} wants to use Arcnave's model`,
              'This page asks the model questions while you use it. Each question goes to the model this chat uses, the same as a message you send.'))
              .then((yes) => { if (yes) aiSet(key); else aiRefused.add(key); return !!yes; }, () => false)
              .finally(() => aiAsking.delete(key));
            aiAsking.set(key, ask);
          }
          if (!(await ask)) { reply(null, 'The user did not allow this page to use the model.'); return; }
        }
        reply(await api(`/api/threads/${encodeURIComponent(threadId)}/artifact-api`, { method: 'POST', body: { path, op: 'complete', prompt: String(a.prompt || '') } }));
        return;
      }
      if (!['get', 'set', 'delete', 'list'].includes(d.arcnaveApi)) { reply(null, 'Unknown call'); return; }
      reply(await api(`/api/threads/${encodeURIComponent(threadId)}/artifact-api`, { method: 'POST', body: { path, op: d.arcnaveApi, ...a } }));
    } catch (er) { reply(null, er.message || 'Failed'); }
  };
  addEventListener('message', on, { signal });                  // 2026-11-28 audit: removed on the next render (MDN)
}

/* ------------------------------------------------------------------ HTML slide decks: edit and present
   Claude Slides (ha-17153992.txt:84-200): edit any slide directly, a slide menu (Duplicate slide, Add slide after, Move
   left, Move right, Skip slide, Delete slide), thumbnails, Present with Right / Down / Page Down / Space next, Left /
   Up / Page Up back, Home / End, 1-9 jump, F full screen, Escape ends. A deck here is one HTML file whose slides are
   elements with class "slide". The editor runs INSIDE the sandboxed frame (no access to the app), and the app only
   sends commands and receives the edited HTML to save. */
export const isDeck = (html) => (html.match(/class\s*=\s*["'][^"']*\bslide\b/gi) || []).length >= 2;

const DECK_JS = `<script data-arcnave="1">(function(){
var S=function(){return [].slice.call(document.querySelectorAll('.slide'))},i=0,edit=false,present=false;
var st=document.createElement('style');st.setAttribute('data-arcnave','1');
st.textContent='.slide[data-arc-hide]{display:none!important}.slide[data-skip]{opacity:.45}html.arc-present .slide[data-skip]{opacity:1}[contenteditable=true]{outline:2px dashed rgba(19,78,69,.5);outline-offset:4px}html.arc-present,html.arc-present body{background:#000}html.arc-present .slide{margin:auto}'+
 '.slide[data-arc-force]{visibility:visible!important}.slide[data-arc-force=block]{display:block!important}.slide[data-arc-force=flex]{display:flex!important}.slide[data-arc-force=grid]{display:grid!important}.slide[data-arc-op]{opacity:1!important}';
document.head.appendChild(st);
function title(s){var h=s.querySelector('h1,h2,h3');return (h?h.textContent:s.textContent).trim().replace(/\\s+/g,' ').slice(0,60)}
/* 2026-11-28 audit: decks styled .slide{display:none}.slide.active{display:flex} showed a blank slide once the app moved
   off the page's own .active slide. The current slide is forced visible when the page CSS hides it (CSSOM
   getComputedStyle), with the display the page's own .slide rules use (CSSOM document.styleSheets / cssRules). */
function disp(){var d='block';[].forEach.call(document.styleSheets,function(sh){if(sh.ownerNode===st)return;try{[].forEach.call(sh.cssRules,function(r){
 if(r.selectorText&&/\\.slide(?![\\w-])/.test(r.selectorText)&&r.style&&/^(block|flex|grid)$/.test(r.style.display))d=r.style.display})}catch(e){}});return d}
function vis(){var l=S();if(i>=l.length)i=l.length-1;if(i<0)i=0;l.forEach(function(s,k){s.removeAttribute('data-arc-force');s.removeAttribute('data-arc-op');if(k===i)s.removeAttribute('data-arc-hide');else s.setAttribute('data-arc-hide','')});
var c=l[i];if(c){var cs=getComputedStyle(c);if(cs.display==='none'||cs.visibility==='hidden')c.setAttribute('data-arc-force',cs.display==='none'?disp():'keep');if(cs.opacity==='0')c.setAttribute('data-arc-op','')}
l.forEach(function(s,k){var on=edit&&k===i&&!present;if(on)s.setAttribute('contenteditable','true');else s.removeAttribute('contenteditable')});
parent.postMessage({deckState:{i:i,count:l.length,edit:edit,present:present,titles:l.map(title),skipped:l.map(function(s){return s.hasAttribute('data-skip')})}},'*')}
function go(d){var l=S(),k=i;do{k+=d}while(present&&l[k]&&l[k].hasAttribute('data-skip'));if(l[k]){i=k;vis()}}
/* 2026-11-28 audit: Home / End / 1-9 jumped onto skipped slides; like go(), Present counts only the shown slides
   (Claude Slides: a skipped slide is left out of Present, ha-17153992:84-200) */
function seek(n){var v=[];S().forEach(function(s,k){if(!present||!s.hasAttribute('data-skip'))v.push(k)});var k=v[n<0?v.length+n:n];if(k!=null){i=k;vis()}}
function clean(){var c=document.documentElement.cloneNode(true);[].forEach.call(c.querySelectorAll('[data-arcnave],meta[http-equiv="Content-Security-Policy"]'),function(n){n.remove()});
[].forEach.call(c.querySelectorAll('.slide'),function(s){s.removeAttribute('data-arc-hide');s.removeAttribute('contenteditable');s.removeAttribute('data-arc-force');s.removeAttribute('data-arc-op')});
c.classList.remove('arc-present');if(!c.getAttribute('class'))c.removeAttribute('class');return '<!doctype html>\\n'+c.outerHTML}
addEventListener('message',function(e){if(e.source!==parent)return;var d=e.data||{},l=S(),s=l[i];if(!d.deck)return;
if(d.deck==='show'){i=d.i|0}
else if(d.deck==='edit'){edit=!!d.on}
else if(d.deck==='present'){present=!!d.on;document.documentElement.classList.toggle('arc-present',present);if(present){edit=false;var f=l.findIndex(function(x){return !x.hasAttribute('data-skip')});if(d.fromStart&&f>=0)i=f}}
else if(d.deck==='op'&&s){var op=d.op;
 if(op==='dup'){var c=s.cloneNode(true);s.after(c);i++}
 else if(op==='add'){var n=s.cloneNode(false);n.removeAttribute('data-skip');n.innerHTML='<h2>New slide</h2><p>Click Edit and type here.</p>';s.after(n);i++}
 else if(op==='left'&&s.previousElementSibling&&s.previousElementSibling.classList.contains('slide')){s.previousElementSibling.before(s);i--}
 else if(op==='right'&&s.nextElementSibling&&s.nextElementSibling.classList.contains('slide')){s.nextElementSibling.after(s);i++}
 else if(op==='skip'){if(s.hasAttribute('data-skip'))s.removeAttribute('data-skip');else s.setAttribute('data-skip','')}
 else if(op==='delete'&&l.length>1){s.remove()}}
else if(d.deck==='serialize'){parent.postMessage({deckSaved:clean()},'*');return}
vis()});
/* 2026-11-28 audit: the page's own key handler also moved its slides, so one key press moved two steps. In Present this
   listener runs first (capture phase on window) and a handled key stops there (DOM stopImmediatePropagation, MDN). */
addEventListener('keydown',function(e){if(!present)return;var k=e.key,h=true;
 if(k==='ArrowRight'||k==='ArrowDown'||k==='PageDown'||k===' ')go(1);
 else if(k==='ArrowLeft'||k==='ArrowUp'||k==='PageUp')go(-1);
 else if(k==='Home')seek(0);else if(k==='End')seek(-1);
 else if(/^[1-9]$/.test(k))seek(+k-1);
 else if(k==='f'||k==='F')parent.postMessage({deckFull:1},'*');
 else if(k==='Escape')parent.postMessage({deckEnd:1},'*');
 else h=false;
 if(h){e.preventDefault();e.stopImmediatePropagation()}},true);
addEventListener('input',function(){parent.postMessage({deckDirty:1},'*')});
vis()})()<\/script>`;

/** The deck page with the editor script at its end. */
export function deckSrcdoc(srcdoc) {
  const i = srcdoc.toLowerCase().lastIndexOf('</body>');
  return i > 0 ? srcdoc.slice(0, i) + DECK_JS + srcdoc.slice(i) : srcdoc + DECK_JS;
}

/** The deck controls above the frame: slide list, prev / next, Edit, slide menu, Save, Present. */
export function deckControls(frame, { onSave, scripted = false, signal }) {
  const bar = el('div', 'deck-bar');
  const prev = iconBtn('chevronLeft', 'Previous slide', { size: 16 });
  const pos = el('button', 'deck-pos', '1 / 1'); pos.type = 'button'; pos.setAttribute('aria-haspopup', 'menu');
  const next = iconBtn('chevronRight', 'Next slide', { size: 16 });
  const edit = el('button', 'an-btn an-btn--secondary an-btn--sm', 'Edit'); edit.type = 'button';
  const slideMenu = iconBtn('more', 'Slide menu', { size: 16 });
  const save = el('button', 'an-btn an-btn--primary an-btn--sm', 'Save'); save.type = 'button'; save.hidden = true;
  const present = el('button', 'an-btn an-btn--primary an-btn--sm deck-present'); present.type = 'button';
  present.append(icon('presentation', { size: 14 }), el('span', '', 'Present'));
  bar.append(prev, pos, next, edit, slideMenu, el('span', 'deck-space'), save, present);
  // 2026-11-28 audit: Save writes the live page; in a deck with its own <script> that page holds what the script built
  // (reproduced in code: clean() clones document.documentElement after the scripts ran), so saving would write that
  // into the file. Such a deck is viewed and presented here, not edited (bug confirmed in code; smallest safe fix).
  if (scripted) {
    edit.hidden = true; slideMenu.hidden = true;
    const note = el('span', 'set-help', 'This deck runs its own scripts, so edit it by asking Arcnave.');
    bar.insertBefore(note, save);
  }
  let state = { i: 0, count: 1, titles: [], skipped: [] }, editing = false, dirty = false, saving = false;
  const send = (m) => { try { frame.contentWindow.postMessage({ ...m }, '*'); } catch { /* not ready */ } };
  const markDirty = () => { if (scripted) return; dirty = true; save.hidden = false; };
  prev.addEventListener('click', () => send({ deck: 'show', i: state.i - 1 }));
  next.addEventListener('click', () => send({ deck: 'show', i: state.i + 1 }));
  pos.addEventListener('click', () => menu(pos, state.titles.map((t, k) => ({ label: `${k + 1}. ${t || 'Slide'}`, radio: true, checked: k === state.i,   // menuitemradio (APG Menu, audit U7)
    hint: state.skipped[k] ? 'Skipped' : '', onClick: () => send({ deck: 'show', i: k }) }))));
  edit.addEventListener('click', () => { editing = !editing; edit.textContent = editing ? 'Done' : 'Edit'; send({ deck: 'edit', on: editing }); });
  const op = (o) => () => { send({ deck: 'op', op: o }); markDirty(); };
  slideMenu.addEventListener('click', () => menu(slideMenu, [
    { label: 'Duplicate slide', icon: 'copy', onClick: op('dup') },
    { label: 'Add slide after', icon: 'plus', onClick: op('add') },
    { label: 'Move left', icon: 'chevronLeft', onClick: op('left') },
    { label: 'Move right', icon: 'chevronRight', onClick: op('right') },
    { label: state.skipped[state.i] ? 'Show slide' : 'Skip slide', icon: 'eyeOff', onClick: op('skip') },
    '-',
    { label: 'Delete slide', icon: 'trash', danger: true, onClick: op('delete') },
  ], { align: 'end' }));
  // 2026-11-28 audit: the page's own script could post deckSaved at any time and overwrite the file; a reply is taken
  // only while a Save the user clicked is waiting (bug confirmed in code), and that wait ends after 5 s
  save.addEventListener('click', () => {
    if (scripted || saving) return;
    if (editing) edit.click();
    saving = true; save.disabled = true; send({ deck: 'serialize' });
    setTimeout(() => { if (saving) { saving = false; save.disabled = false; } }, 5000);
  });
  const startPresent = () => {
    if (editing) edit.click();
    (frame.requestFullscreen ? frame.requestFullscreen() : Promise.reject()).catch(() => {});
    send({ deck: 'present', on: true, fromStart: true });
    setTimeout(() => frame.focus(), 50);
  };
  present.addEventListener('click', startPresent);
  const onFs = () => { if (document.fullscreenElement !== frame) send({ deck: 'present', on: false }); };
  document.addEventListener('fullscreenchange', onFs, { signal });   // 2026-11-28 audit: removed on the next render (MDN)
  const onMsg = (e) => {
    if (!frame.isConnected) { removeEventListener('message', onMsg); document.removeEventListener('fullscreenchange', onFs); return; }
    if (e.source !== frame.contentWindow || !e.data) return;
    const d = e.data;
    if (d.deckState) { state = d.deckState; pos.textContent = `${state.i + 1} / ${state.count}`; prev.disabled = state.i <= 0; next.disabled = state.i >= state.count - 1; }
    if (d.deckDirty) markDirty();
    if (d.deckFull) { if (document.fullscreenElement) document.exitFullscreen(); else frame.requestFullscreen().catch(() => {}); }
    if (d.deckEnd) { if (document.fullscreenElement) document.exitFullscreen(); send({ deck: 'present', on: false }); }
    if (typeof d.deckSaved === 'string' && saving) {
      saving = false;
      onSave(d.deckSaved).then((ok) => { save.disabled = false; if (ok) { dirty = false; save.hidden = true; } }, () => { save.disabled = false; });
    }
  };
  addEventListener('message', onMsg, { signal });
  return bar;
}

/** pptx / docx / xlsx and OpenDocument files shown as they look: the bridge renders a PDF with LibreOffice. */
export function officeRendered(view, url) {
  const box = el('div', 'office-render');
  const note = el('p', 'set-help', 'Rendering the file…');
  box.appendChild(note);
  view.appendChild(box);
  return fetch(url, { credentials: 'same-origin' }).then(async (r) => {
    if (!r.ok) throw new Error((await r.json().catch(() => ({}))).message || r.status);
    const blob = await r.blob();
    const fr = el('iframe', 'pn-pdf'); fr.title = 'Rendered file';
    // 2026-11-28 audit: each render made a new blob URL and kept the old PDF in memory; the one it replaces is revoked
    // (MDN URL.revokeObjectURL). The desktop app's frame guard allows a blob: of the app's own origin (main.cjs).
    if (lastOfficeBlob) URL.revokeObjectURL(lastOfficeBlob);
    lastOfficeBlob = URL.createObjectURL(new Blob([blob], { type: 'application/pdf' }));
    fr.src = lastOfficeBlob;
    box.replaceChildren(fr);
    return fr;
  });
}
let lastOfficeBlob = null;

/** 2026-11-29 owner ("ppt is good, but artifact UI is like old school"): a .pptx opened as a raw PDF in the browser's
 *  PDF viewer. Claude Slides (Help Center, Work with artifacts > Use Claude Slides with a keyboard, ha-17153992:86,
 *  100-108, 189): the slide being viewed, a list of slide thumbnails, Left/Right or Page Up/Down change slides, Home/End
 *  go to the first/last, and Present shows it full screen (Right or Space next, Left previous, Escape ends; focus
 *  returns to Present). Pages are PNGs the bridge draws from the rendered PDF (/slides). Resolves to the Present button. */
export async function slideViewer(view, surl, { signal } = {}) {
  if (!document.getElementById('deck-preview-css')) {           // its own sheet, loaded on first use
    const l = document.createElement('link');
    l.id = 'deck-preview-css'; l.rel = 'stylesheet'; l.href = new URL('../deck-preview.css', import.meta.url).href;
    document.head.appendChild(l);
  }
  const box = el('div', 'sv');
  box.appendChild(el('p', 'set-help', 'Drawing the slides…'));
  view.appendChild(box);
  const r = await fetch(surl, { credentials: 'same-origin' });
  const d = await r.json().catch(() => ({}));
  if (!r.ok || !d.count) throw new Error(d.message || `HTTP ${r.status}`);
  const src = (k) => `/api/slides/${encodeURIComponent(d.key)}/${k + 1}.png`;
  let i = 0;
  const bar = el('div', 'deck-bar');
  const prev = iconBtn('chevronLeft', 'Previous slide', { size: 16 });
  const pos = el('span', 'deck-pos sv-pos');
  const next = iconBtn('chevronRight', 'Next slide', { size: 16 });
  const present = el('button', 'an-btn an-btn--primary an-btn--sm deck-present'); present.type = 'button';
  present.append(icon('presentation', { size: 14 }), el('span', '', 'Present'));
  bar.append(prev, pos, next, el('span', 'deck-space'), present);
  const stage = el('div', 'sv-stage'); stage.tabIndex = 0;
  stage.setAttribute('role', 'region'); stage.setAttribute('aria-roledescription', 'slide');
  const img = el('img', 'sv-slide'); img.alt = '';
  stage.appendChild(img);
  const thumbs = el('div', 'sv-thumbs'); thumbs.setAttribute('role', 'listbox'); thumbs.setAttribute('aria-label', 'Slides');
  const tb = [];
  for (let k = 0; k < d.count; k++) {
    const b = el('button', 'sv-thumb'); b.type = 'button'; b.setAttribute('role', 'option');
    b.setAttribute('aria-label', `Slide ${k + 1}`);
    const t = el('img'); t.src = src(k); t.alt = ''; t.loading = 'lazy';
    b.append(t, el('span', 'sv-num', String(k + 1)));
    b.addEventListener('click', () => show(k));
    tb.push(b); thumbs.appendChild(b);
  }
  // Present: the slide alone on black, full screen
  const show_ = el('div', 'sv-show'); show_.tabIndex = -1;
  const simg = el('img', 'sv-show-img'); simg.alt = '';
  show_.appendChild(simg);
  const show = (k) => {
    i = Math.max(0, Math.min(d.count - 1, k));
    img.src = simg.src = src(i);
    img.alt = simg.alt = `Slide ${i + 1} of ${d.count}`;
    pos.textContent = `${i + 1} / ${d.count}`;
    prev.disabled = i <= 0; next.disabled = i >= d.count - 1;
    tb.forEach((b, k) => { b.setAttribute('aria-selected', String(k === i)); b.classList.toggle('on', k === i); });
    tb[i].scrollIntoView({ block: 'nearest', inline: 'nearest' });
  };
  const keys = (e, presenting) => {
    const m = { ArrowRight: 1, PageDown: 1, ArrowLeft: -1, PageUp: -1 };
    if (presenting && e.key === ' ') m[' '] = 1;
    if (e.key in m) { e.preventDefault(); show(i + m[e.key]); }
    else if (e.key === 'Home') { e.preventDefault(); show(0); }
    else if (e.key === 'End') { e.preventDefault(); show(d.count - 1); }
  };
  stage.addEventListener('keydown', (e) => keys(e, false));
  thumbs.addEventListener('keydown', (e) => { keys(e, false); if (e.key in { ArrowRight: 1, ArrowLeft: 1, Home: 1, End: 1, PageUp: 1, PageDown: 1 }) tb[i].focus(); });
  show_.addEventListener('keydown', (e) => keys(e, true));
  show_.addEventListener('click', (e) => show(i + (e.clientX < innerWidth / 3 ? -1 : 1)));
  prev.addEventListener('click', () => show(i - 1));
  next.addEventListener('click', () => show(i + 1));
  stage.addEventListener('click', () => stage.focus());
  present.addEventListener('click', () => {
    show_.requestFullscreen().then(() => show_.focus()).catch(() => {});
  });
  let presenting = false;
  document.addEventListener('fullscreenchange', () => {
    const now = document.fullscreenElement === show_;
    if (presenting && !now && present.isConnected) present.focus();     // Escape ends; focus goes back to Present
    presenting = now;
  }, { signal });
  box.replaceChildren(bar, stage, thumbs, show_);
  show(0);
  return present;
}
