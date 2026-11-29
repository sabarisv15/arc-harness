// ARCNAVE: a ```widget:html block (model-written interactive picture: sliders, Play/Next, tap-to-ask) in a locked
// sandbox. Shared by the raw student chat (js/message.js) and the desktop harness UI (harness/js/answer.js).
//
// Source: how claude.ai runs Claude's interactive visuals - model HTML in a sandboxed iframe with a CSP, and a
// sendPrompt-style call from inside the visual (support 13979539; docs/anthropic-rules/09 APP-23-04/06).
// - sandbox="allow-scripts" only: opaque origin, so no access to this page, its cookies, storage or files; no popups,
//   forms, downloads or top navigation.
// - CSP meta first in the document: default-src 'none', so nothing can be loaded or sent (offline, no exfiltration).
// - The only messages taken from the frame: its height, and arcnaveAsk(text), which puts a short question in the
//   message box for the student to send (never sent automatically; the desktop UI sends it only right after a click
//   inside that frame, Claude's sendPrompt). Both are checked against the frame's window.
// - Anything over the size cap shows a visible note instead.

import { kitCss, KIT_JS } from './widgetkit.js';   // pre-styled controls, colour classes, video-style player

// ARCNAVE 2026-11-07 (audit F26): `webrtc 'block'` (CSP3, MDN) closes the one network path default-src does not cover,
// a WebRTC/STUN connection from a model-written picture to a public host
const HTML_CSP ="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; media-src data: blob:; webrtc 'block'";
const HTML_MAX = 60000;
const ASK_MAX = 200;
const frames = new Set();

const TEXT = {
  en: { missing: 'This interactive picture could not be shown.', title: 'Interactive picture',
        label: 'Interactive picture · made by Arcnave · not from your textbook',
        broken: 'Part of this picture did not work (a mistake in its code).', fix: 'Ask to fix it',
        fixAsk: 'The picture in your last answer has a code error; please send a fixed picture. Error:' },
  ta: { missing: 'இந்த ஊடாடும் படத்தைக் காட்ட முடியவில்லை.', title: 'ஊடாடும் படம்',
        label: 'ஊடாடும் படம் · Arcnave உருவாக்கியது · பாடநூலில் இல்லை',
        broken: 'இந்தப் படத்தின் ஒரு பகுதி வேலை செய்யவில்லை (குறியீட்டில் பிழை).', fix: 'சரிசெய்யக் கேள்',
        fixAsk: 'உங்கள் கடைசி பதிலில் உள்ள படத்தின் குறியீட்டில் பிழை உள்ளது; சரிசெய்த படத்தை அனுப்புங்கள். Error:' },
};

window.addEventListener('message', (e) => {
  const d = e.data;
  if (!d || typeof d !== 'object') return;
  let frame = null;
  frames.forEach((f) => { if (f.isConnected && f.contentWindow === e.source) frame = f; });
  if (!frame) { frames.forEach((f) => { if (!f.isConnected) frames.delete(f); }); return; }
  if (typeof d.arcnaveHeight === 'number' && isFinite(d.arcnaveHeight)) {
    frame.style.height = Math.max(60, Math.min(1400, Math.ceil(d.arcnaveHeight))) + 'px';
  }
  if (typeof d.arcnaveError === 'string' && !frame.dataset.err) {   // Claude artifacts: show the error + "Try fixing"
    frame.dataset.err = '1';
    const L = TEXT[frame.dataset.lang === 'ta' ? 'ta' : 'en'];
    const note = node('div', 'widget-error');
    note.appendChild(node('span', null, L.broken));
    const fix = node('button', 'widget-fix', L.fix);
    const msg = d.arcnaveError.replace(/[\u0000-\u001f]+/g, ' ').slice(0, 300);
    fix.onclick = () => window.dispatchEvent(new CustomEvent('arcnave:ask', { detail: L.fixAsk + ' ' + msg }));
    note.appendChild(fix);
    frame.after(note);
  }
  if (typeof d.arcnaveAsk === 'string') {
    const text = d.arcnaveAsk.replace(/[\u0000-\u001f]+/g, ' ').trim().slice(0, ASK_MAX);
    // 2026-11-28 parity: a click in a visual sends its follow-up (Claude's sendPrompt, ha-13979539:14). 'arcnave:ask' fills
    // the box (the student app stops there); the desktop harness UI also listens for 'arcnave:send' and sends it.
    // 2026-11-28 audit: a visual could post this on a timer, with no click. Sending needs a click in THIS frame: the page
    // has transient activation (MDN navigator.userActivation.isActive; a click in a child frame activates its
    // ancestors) and the focus is in this frame (MDN document.activeElement is the iframe while focus is inside it).
    // Without both, the question only goes in the box for the user to send.
    const ua = navigator.userActivation;
    const clicked = !!(ua && ua.isActive) && document.activeElement === frame;
    if (text) { window.dispatchEvent(new CustomEvent('arcnave:ask', { detail: text })); if (clicked) window.dispatchEvent(new CustomEvent('arcnave:send', { detail: text })); }
  }
});

function node(tag, cls, text) {
  const n = document.createElement(tag);
  if (cls) n.className = cls;
  if (text != null) n.textContent = text;
  return n;
}

// The app's brand colours, read from the page (so light / dark follow the app) and handed to the kit inside the frame.
function theme(dark) {
  const cs = getComputedStyle(document.documentElement);
  const v = (name, fb) => (cs.getPropertyValue(name) || '').trim() || fb;
  return {
    dark,
    text: v('--color-text', dark ? '#e8eeeb' : '#142320'), text2: v('--color-text-2', dark ? '#c9d3cf' : '#2f3d38'),
    muted: v('--color-muted', dark ? '#9aa8a3' : '#53625e'), line: v('--color-line', 'rgba(127,140,136,.2)'),
    lineStrong: v('--color-line-strong', 'rgba(127,140,136,.32)'), brand: v('--color-brand', dark ? '#4fb585' : '#2e8b63'),
    primary: v('--color-primary', dark ? '#4fb585' : '#134e45'), onPrimary: v('--color-on-primary', dark ? '#06120d' : '#ffffff'),
    soft: v('--color-soft', dark ? '#1a2421' : '#f6f9f8'), hover: v('--color-hover', 'rgba(127,140,136,.1)'),
    focus: v('--color-focus', '#2e8b63'), ring: v('--color-ring', 'rgba(46,139,99,.22)'),
    green: v('--tint-green', '#e4f1ea'), greenFg: v('--tint-green-fg', '#2e8b63'),
    sky: v('--tint-sky', '#e5f2fa'), skyFg: v('--tint-sky-fg', '#2c7fb0'),
    marigold: v('--tint-marigold', '#f7eedd'), marigoldFg: v('--tint-marigold-fg', '#a86a12'),
    terracotta: v('--tint-terracotta', '#f8e7e1'), terracottaFg: v('--tint-terracotta-fg', '#a9472e'),
    jamun: v('--tint-jamun', '#eee9f7'), jamunFg: v('--tint-jamun-fg', '#6a4fa3'),
    gray: dark ? '#26302d' : '#eef1f0', grayFg: dark ? '#a9b5b1' : '#5c6763',
  };
}

/** Draw `src` (an HTML fragment) into `slot`. opts: {label: true} adds the "not from your textbook" caption
 *  (opts.labelText replaces its words, e.g. for a Lab simulation; opts.maxSize raises the size cap for the app's own
 *  checked code, never for model HTML). */
export function drawSandbox(slot, src, opts = {}) {
  const tamil = /[஀-௿]/.test(src || '');
  const L = TEXT[tamil ? 'ta' : 'en'];
  if (!src || src.length > (opts.maxSize || HTML_MAX)) { slot.appendChild(node('p', 'widget-missing', L.missing)); return slot; }
  const dark = document.documentElement.dataset.theme === 'dark' || document.documentElement.classList.contains('dark');
  const head = `<!doctype html><meta http-equiv="Content-Security-Policy" content="${HTML_CSP}"><meta charset="utf-8">` +
    `<meta name="color-scheme" content="${dark ? 'dark' : 'light'}">` +
    `<style>html{overflow:hidden}${kitCss(theme(dark))}</style>` +
    '<script>window.arcnaveAsk=function(t){try{parent.postMessage({arcnaveAsk:String(t)},"*")}catch(e){}};<\/script>' +
    `<script>${KIT_JS}<\/script>`;                               // window.Arcnave (film, place, ...) before the model's script
  const tail = '<script>(function(){var b=document.body;function p(){parent.postMessage({arcnaveHeight:Math.max(b.scrollHeight,b.offsetHeight)+2},"*")}' +
    'try{new ResizeObserver(p).observe(b)}catch(e){}addEventListener("load",p);p();setTimeout(p,300)})()<\/script>';
  const f = node('iframe', 'html-widget');
  f.setAttribute('sandbox', 'allow-scripts');                  // no allow-same-origin / popups / forms / top navigation
  f.setAttribute('referrerpolicy', 'no-referrer');
  f.title = L.title;
  f.dataset.lang = tamil ? 'ta' : 'en';
  f.style.height = '320px';
  f.srcdoc = head + src + tail;                                 // the CSP meta comes first, before any model markup
  frames.add(f);
  if (opts.label) {
    const fig = node('figure', 'html-picture');
    fig.appendChild(node('figcaption', 'svg-picture-label', opts.labelText || L.label));
    fig.appendChild(f);
    slot.appendChild(fig);
  } else slot.appendChild(f);
  return slot;
}

// ARCNAVE 2026-11-12: an agent-made .html FILE (frontend-design, algorithmic-art, a three.js scene) shown whole in the
// file panel, as Claude artifacts show an HTML artifact. Same locks as above: the frame gets sandbox="allow-scripts"
// (opaque origin) and a CSP meta put before anything in the document; the desktop app lets a sandboxed frame load only
// its srcdoc (apps/desktop/main.cjs will-frame-navigate), so the page goes in as srcdoc, never as a URL. With the
// composer's Web on, scripts, styles and fonts may come from the public CDNs Claude artifacts allow (cdnjs, jsdelivr
// npm, unpkg, the Tailwind CDN, jQuery's CDN, Google Fonts); fetch / XHR / WebSocket stay blocked either way.
export const PAGE_CDN = ['https://cdnjs.cloudflare.com', 'https://cdn.jsdelivr.net/npm/', 'https://unpkg.com',
  'https://cdn.tailwindcss.com', 'https://code.jquery.com'];
// three.js is kept on this machine; the desktop app answers this address from the local copy (apps/desktop main.cjs
// vendorThree), so it is allowed with Web off too, and any three@ version a page names is pointed at it (2026-11-18)
export const THREE_LOCAL = 'https://cdn.jsdelivr.net/npm/three@0.170.0/';
const THREE_ANY = /https:\/\/(?:cdn\.jsdelivr\.net\/npm|unpkg\.com)\/three@[^/"'\s]*/g;
export function pageCsp(web) {
  const cdn = web ? ' ' + PAGE_CDN.join(' ') : ' ' + THREE_LOCAL;
  return "default-src 'none'; " +
    `script-src 'unsafe-inline' 'unsafe-eval' blob:${cdn}; ` +
    `style-src 'unsafe-inline'${cdn}${web ? ' https://fonts.googleapis.com' : ''}; ` +
    `img-src data: blob:${cdn}; font-src data:${cdn}${web ? ' https://fonts.gstatic.com' : ''}; ` +
    // form-action 'none' (2026-11-29): page frames may get allow-forms for submit events (artifacts2.js pageFrame);
    // a real submission still goes nowhere (CSP form-action, MDN)
    "media-src data: blob:; worker-src blob:; webrtc 'block'; form-action 'none'";
}
/** The page's HTML with the CSP meta first (kept after a leading <!doctype> so the page keeps standards mode). */
export function pageSrcdoc(html, web) {
  html = (html || '').replace(THREE_ANY, THREE_LOCAL.slice(0, -1));
  const meta = `<meta http-equiv="Content-Security-Policy" content="${pageCsp(web)}">`;
  const m = /^\uFEFF?\s*<!doctype[^>]*>/i.exec(html || '');
  return m ? m[0] + meta + html.slice(m[0].length) : meta + (html || '');
}
