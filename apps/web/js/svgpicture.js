// ARCNAVE: the animated picture in an answer (a ```widget:svg fence holding one <svg>), shared by the student chat
// (js/message.js) and the desktop harness UI (harness/js/answer.js).
//
// Safety, from proven practice:
// - The SVG is shown as an <img> from a data: URL. Browsers draw SVG images in "secure animated mode" (W3C SVG
//   Integration): SMIL and CSS animations run, scripts never run, and nothing is fetched (no network: offline). That
//   is how GitHub and Wikipedia show untrusted SVG. The model's markup is never inserted into this page's DOM.
// - Before that, a cheap gate refuses anything script- or link-like, a DOCTYPE/entity, a non-<svg> root, XML that does
//   not parse (DOMParser never runs scripts) and anything over the size cap.
// - Anything that fails becomes a visible note, never a broken image (owner rule).
// - The picture is labelled as drawn by Arcnave and not from the textbook, like the example (CLAUDE.md "label what
//   is not from the book"). White card in both themes: the picture uses fixed colours for a white background.

const SVG_NS = 'http://www.w3.org/2000/svg';
const SVG_MAX = 16000;
const SVG_BAD = /<\s*(script|foreignObject|iframe|image|use|a|feImage|object|embed)\b|\son[a-z]+\s*=|href\s*=|javascript:|data:|@import|<!DOCTYPE|<!ENTITY/i;
const TAMIL = /[஀-௿]/;

const TEXT = {
  en: { label: 'Animated picture · drawn by Arcnave · not from your textbook',
        still: 'Picture · drawn by Arcnave · not from your textbook',
        missing: 'The picture for this answer could not be shown.', alt: 'Animated picture of the idea' },
  ta: { label: 'அசையும் படம் · Arcnave வரைந்தது · பாடநூலில் இல்லை',
        still: 'படம் · Arcnave வரைந்தது · பாடநூலில் இல்லை',
        missing: 'இந்தப் பதிலுக்கான படத்தைக் காட்ட முடியவில்லை.', alt: 'கருத்தை விளக்கும் அசையும் படம்' },
};

function node(tag, cls, text) {
  const n = document.createElement(tag);
  if (cls) n.className = cls;
  if (text != null) n.textContent = text;
  return n;
}

/** {ok, svg, alt, animated, lang} or {ok: false, why}. No DOM of this page is touched. */
export function checkSvg(src) {
  let svg = (src || '').trim();
  if (!/^<svg[\s>]/i.test(svg)) return { ok: false, why: 'not an <svg>' };
  if (svg.length > SVG_MAX) return { ok: false, why: 'too large' };
  if (SVG_BAD.test(svg)) return { ok: false, why: 'unsafe markup' };
  if (!/^<svg[^>]*\sxmlns\s*=/i.test(svg)) svg = svg.replace(/^<svg/i, `<svg xmlns="${SVG_NS}"`);   // <img> needs it
  let doc;
  try { doc = new DOMParser().parseFromString(svg, 'image/svg+xml'); } catch (e) { return { ok: false, why: 'parse' }; }
  const root = doc.documentElement;
  if (doc.getElementsByTagName('parsererror').length || root.localName !== 'svg') return { ok: false, why: 'not well-formed' };
  const vb = (root.getAttribute('viewBox') || '').trim().split(/[\s,]+/).map(Number);
  if (vb.length !== 4 || vb.some((v) => !isFinite(v)) || vb[2] <= 0 || vb[3] <= 0) return { ok: false, why: 'no viewBox' };
  if (!root.querySelector('rect,circle,ellipse,line,polyline,polygon,path')) return { ok: false, why: 'nothing drawn' };
  if (!root.hasAttribute('width')) { root.setAttribute('width', String(vb[2])); root.setAttribute('height', String(vb[3])); }
  const pick = (tag) => { const n = root.getElementsByTagName(tag)[0]; return n ? n.textContent.trim() : ''; };
  const alt = [pick('title'), pick('desc')].filter(Boolean).join('. ');
  const animated = !!root.querySelector('animate,animateTransform,animateMotion') ||
    (/@keyframes/.test(svg) && /animation(-name)?\s*:/.test(svg));
  return { ok: true, svg: new XMLSerializer().serializeToString(root), alt, animated, lang: TAMIL.test(root.textContent) ? 'ta' : 'en' };
}

/** Draw the picture into `slot` (a container element). `lang` 'ta'|'en' overrides the label language. */
export function drawSvgPicture(slot, src, lang) {
  const res = checkSvg(src);
  const L = TEXT[lang || (res.ok ? res.lang : 'en')] || TEXT.en;
  const missing = () => { slot.textContent = ''; slot.appendChild(node('p', 'widget-missing', L.missing)); };
  if (!res.ok) { missing(); return slot; }
  const fig = node('figure', 'svg-picture');
  const cap = node('figcaption', 'svg-picture-label', res.animated ? L.label : L.still);
  if (lang === 'ta' || (!lang && res.lang === 'ta')) cap.lang = 'ta';
  const img = node('img');
  img.alt = res.alt || L.alt;
  img.decoding = 'async';
  img.referrerPolicy = 'no-referrer';
  img.addEventListener('error', missing);
  img.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(res.svg);
  fig.appendChild(cap);
  fig.appendChild(img);
  slot.appendChild(fig);
  return slot;
}
