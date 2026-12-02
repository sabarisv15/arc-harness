// ARCNAVE: a ```widget:lab block - {"sim": "<id>", "lang": "ta"|"en", "set": {"<param>": number}} - plays one of the
// hand-built simulations (js/lab/sims.js) with the Lab engine (js/lab/lab.js) inside the same locked sandbox as
// model HTML (js/sandbox.js: sandbox="allow-scripts", CSP default-src 'none'). The model only chooses which checked
// simulation to show and its starting values; it writes no code, so the picture is always the reviewed one.
// The sandbox cannot load scripts by URL (CSP), so the engine and the sims are fetched here once and inlined.

import { drawSandbox } from './sandbox.js';

const LAB_URL = new URL('./lab/lab.js', import.meta.url);
const SIMS_URL = new URL('./lab/sims.js', import.meta.url);
let code = null;
function loadCode() {
  if (!code) {
    const get = (u) => fetch(u).then((r) => { if (!r.ok) throw new Error('HTTP ' + r.status); return r.text(); });
    code = Promise.all([get(LAB_URL), get(SIMS_URL)]).catch((e) => { code = null; throw e; });
  }
  return code;
}

const TEXT = {
  en: { bad: 'This simulation could not be shown.', label: 'Interactive simulation · made by Arcnave · not from your textbook' },
  ta: { bad: 'இந்த உருவகப்படுத்தலைக் காட்ட முடியவில்லை.', label: 'ஊடாடும் உருவகப்படுத்தல் · Arcnave உருவாக்கியது · பாடநூலில் இல்லை' },
};

/** Parse and clean a lab spec: only a known-looking id, a language and numeric starting values pass. */
export function parseLab(src) {
  let j;
  try { j = JSON.parse(src); } catch (e) { return null; }
  if (!j || typeof j !== 'object' || typeof j.sim !== 'string' || !/^[a-z0-9_]{2,40}$/.test(j.sim)) return null;
  const set = {};
  if (j.set && typeof j.set === 'object') {
    for (const [k, v] of Object.entries(j.set)) if (/^[a-z0-9_]{1,20}$/.test(k) && typeof v === 'number' && isFinite(v)) set[k] = v;
  }
  return { sim: j.sim, lang: j.lang === 'en' ? 'en' : 'ta', set };
}

export function drawLab(slot, src) {
  const spec = parseLab(src);
  const L = TEXT[spec && spec.lang === 'en' ? 'en' : 'ta'];
  const note = (t) => { const p = document.createElement('p'); p.className = 'widget-missing'; p.textContent = t; slot.appendChild(p); };
  if (!spec) { note(L.bad); return slot; }
  loadCode().then(([lab, sims]) => {
    if (!slot.isConnected) return;
    // the spec is re-serialised (numbers and plain ids only) and '<' is escaped, so it cannot close the script tag
    const json = JSON.stringify(spec).replace(/</g, '\\u003c');
    const html = '<div id="lab"></div><script>' + lab + '\n' + sims + '\n;ArcnaveLab.run(' + json + ', window.ARCNAVE_SIMS);<\/script>';
    drawSandbox(slot, html, { label: true, labelText: L.label, maxSize: 400000 });   // our own code, not model HTML
  }).catch(() => { if (slot.isConnected) note(L.bad); });
  return slot;
}
