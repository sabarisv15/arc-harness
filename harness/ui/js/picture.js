// A picture the model drew (a ```widget:html block at the end of an answer): an SVG with a step player, built with
// the harness's picture kit (vendor/widgetkit.js: Arcnave.film, the kit its picture prompt names). It runs in a
// locked frame (widget.html: sandboxed, no origin, no network). The frame may tell the app three things only: its
// height, a script error, and a question to put in the ask bar; each is checked against the frame's own window.
// Every picture carries the label the project requires for anything that is not from the book.
import { kitCss, KIT_JS } from '../vendor/widgetkit.js';
import { h } from './util.js';

const CSP = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; media-src data: blob:; webrtc 'block'";
const MAX = 60000;
const frames = new Map();           // frame window -> {frame, doc}
const TEXT = {
  en: { label: 'Interactive picture · drawn by Arcnave · not from your textbook', missing: 'This picture could not be shown.',
    broken: 'Part of this picture did not work (a mistake in its code).', fix: 'Ask Arcnave to fix it',
    fixAsk: 'The picture in your last answer has a code error; please send a fixed picture. Error:' },
  ta: { label: 'ஊடாடும் படம் · Arcnave வரைந்தது · பாடநூலில் இல்லை', missing: 'இந்தப் படத்தைக் காட்ட முடியவில்லை.',
    broken: 'இந்தப் படத்தின் ஒரு பகுதி வேலை செய்யவில்லை (குறியீட்டில் பிழை).', fix: 'சரிசெய்யக் கேள்',
    fixAsk: 'உங்கள் கடைசி பதிலில் உள்ள படத்தின் குறியீட்டில் பிழை உள்ளது; சரிசெய்த படத்தை அனுப்புங்கள். Error:' },
};
const ask = (text) => window.dispatchEvent(new CustomEvent('arcnave:ask', { detail: text }));

window.addEventListener('message', (e) => {
  const d = e.data;
  if (!d || typeof d !== 'object') return;
  for (const [win, entry] of frames) { if (!entry.frame.isConnected) frames.delete(win); }
  let f = frames.get(e.source);
  if (!f) {                                    // first word from a frame: find which picture's frame it is
    for (const fr of document.querySelectorAll('iframe.pic-frame')) if (fr.contentWindow === e.source && fr.arcPicture) { f = { frame: fr, ...fr.arcPicture }; frames.set(e.source, f); }
    if (!f) return;
  }
  if (!f.frame.isConnected) { frames.delete(e.source); return; }
  if (d.arcnaveReady) {                        // also after the frame was moved and loaded again
    // The picture goes in only if the frame really is locked: a locked frame has no origin, so its document cannot
    // be reached from here. If it can, the header that locks it is missing, and the picture is not shown.
    let reachable = false;
    try { reachable = !!f.frame.contentDocument; } catch (x) { reachable = false; }
    if (reachable) { f.frame.replaceWith(h('p', { class: 'ans-note quiet', text: f.L.missing })); frames.delete(e.source); return; }
    e.source.postMessage({ arcnaveDoc: f.doc }, '*');
  }
  if (typeof d.arcnaveHeight === 'number' && isFinite(d.arcnaveHeight)) f.frame.style.height = Math.max(60, Math.min(1400, Math.ceil(d.arcnaveHeight))) + 'px';
  if (typeof d.arcnaveError === 'string' && !f.err) {
    f.err = true;
    const msg = d.arcnaveError.replace(/[\u0000-\u001f]+/g, ' ').slice(0, 300);
    f.frame.after(h('div', { class: 'ans-note bad' }, f.L.broken + ' ', h('button', { class: 'btn line', type: 'button', onclick: () => ask(f.L.fixAsk + ' ' + msg) }, f.L.fix)));
  }
  if (typeof d.arcnaveAsk === 'string') {
    const ua = navigator.userActivation;
    const activated = !!(ua && ua.isActive) && document.activeElement === f.frame;
    if (!activated) return;
    const t = d.arcnaveAsk.replace(/[\u0000-\u001f]+/g, ' ').trim().slice(0, 200);
    if (t) ask(t);
  }
});

/** The app's colours, handed to the kit so a picture's buttons, sliders and colour classes match the page. */
function theme() {
  const dark = document.documentElement.dataset.theme === 'dark';
  const cs = getComputedStyle(document.documentElement);
  const v = (n) => cs.getPropertyValue(n).trim();
  return {
    dark, text: v('--ink'), text2: v('--ink2'), muted: v('--ink3'), line: v('--line'), lineStrong: v('--line2'),
    brand: v('--leaf'), primary: v('--leaf'), onPrimary: v('--on-leaf'), soft: v('--card2'), hover: v('--hover'), focus: v('--leaf'), ring: v('--leaf-soft'),
    green: dark ? '#1f3a2e' : '#e4f1ea', greenFg: dark ? '#6fcb9d' : '#2e8b63', sky: dark ? '#17303f' : '#e5f2fa', skyFg: dark ? '#9bd3f2' : '#2c7fb0',
    marigold: dark ? '#3a2e16' : '#f7eedd', marigoldFg: dark ? '#f0c374' : '#a86a12', terracotta: dark ? '#3c231c' : '#f8e7e1', terracottaFg: dark ? '#f0a68e' : '#a9472e',
    jamun: dark ? '#2c2540' : '#eee9f7', jamunFg: dark ? '#c3b2ee' : '#6a4fa3', gray: dark ? '#26302d' : '#eef1f0', grayFg: dark ? '#a9b5b1' : '#5c6763',
  };
}

/** The picture as a labelled figure. */
export function picture(src) {
  const L = TEXT[/[஀-௿]/.test(src || '') ? 'ta' : 'en'];
  if (!src || src.length > MAX) return h('p', { class: 'ans-note quiet', text: L.missing });
  const t = theme();
  const doc = `<!doctype html><meta http-equiv="Content-Security-Policy" content="${CSP}"><meta charset="utf-8">`
    + `<meta name="color-scheme" content="${t.dark ? 'dark' : 'light'}"><style>html{overflow:hidden}${kitCss(t)}</style>`
    + '<script>window.arcnaveAsk=function(t){try{parent.postMessage({arcnaveAsk:String(t)},"*")}catch(e){}};'
    + 'addEventListener("error",function(e){try{parent.postMessage({arcnaveError:String(e.message||e)},"*")}catch(x){}});<\/script>'
    + `<script>${KIT_JS}<\/script>` + src
    + '<script>(function(){var b=document.body;function p(){parent.postMessage({arcnaveHeight:Math.max(b.scrollHeight,b.offsetHeight)+2},"*")}'
    + 'try{new ResizeObserver(p).observe(b)}catch(e){}addEventListener("load",p);p();setTimeout(p,300)})()<\/script>';
  // No sandbox attribute here on purpose: the harness sends widget.html with "Content-Security-Policy: sandbox
  // allow-scripts; default-src 'none'; …", which locks the document just the same (no origin, no network), and a
  // desktop shell may refuse to load a URL into a frame that carries the attribute.
  const frame = h('iframe', { class: 'pic-frame', referrerpolicy: 'no-referrer', title: 'Interactive picture', src: '/static/widget.html' });
  frame.arcPicture = { doc, L };               // handed over when the frame says it is ready (see the listener above)
  return h('figure', { class: 'pic' }, frame, h('figcaption', { text: L.label }));
}
