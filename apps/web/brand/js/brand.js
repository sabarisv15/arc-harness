// Plain-JS port of the owner's React brand components (arcnave-frontend/src/brand: Wordmark.tsx,
// logo/Logo.tsx, logo/AiStateMark.tsx, icons.tsx, motion.ts). Geometry and rules are unchanged:
//   - wordmark L4 "Sprout cut", English + Tamil, always lowercase, drawn in currentColor
//   - logo D1 (rich / flat / idle)
//   - the nine AI states: >= 1.2 s dwell, 300 ms cross-fade, 32 px = chat size ("small" cut up to 48 px)
//   - icons N2: Lucide, 1.75 stroke, leaf-corner redraws for six icons, sky seed on the active one
// No framework, no network.
import { WORDMARK_EN, WORDMARK_TA } from "./wordmark-data.js";
import { AI_STATE_DEFS, AI_STATE_IDLE, AI_STATE_MARKUP } from "./ai-state-data.js";
import { ICON_NODES } from "./icon-data.js";

const SVGNS = "http://www.w3.org/2000/svg";
let uidCounter = 0;
const uid = () => "an" + (++uidCounter).toString(36);

function svgEl(tag, attrs = {}, html) {
  const el = document.createElementNS(SVGNS, tag);
  for (const [k, v] of Object.entries(attrs)) if (v !== undefined && v !== null) el.setAttribute(k, v);
  if (html !== undefined) el.innerHTML = html;
  return el;
}
function vb(str) { const p = str.split(" ").map(Number); return { w: p[2], h: p[3] }; }

/* ------------------------------------------------------------------ wordmark */
const EN = vb(WORDMARK_EN.viewBox), TA = vb(WORDMARK_TA.viewBox);
const TAMIL_TO_ENGLISH = 208.9 / 207.6;
const LOCKUP_GAP = 1.5 / 207.6;

/** lang: "en" | "ta" | "both". width = English mark width in px (Tamil scales with it). */
export function wordmark(lang = "en", width = 120) {
  const enW = width, enH = (enW * EN.h) / EN.w;
  const taW = lang === "ta" ? width : enW * TAMIL_TO_ENGLISH, taH = (taW * TA.h) / TA.w;
  const style = "color:var(--color-logo-ink);flex:none;display:block";
  const en = () => svgEl("svg", { width: enW, height: enH, viewBox: WORDMARK_EN.viewBox, role: "img", "aria-label": "arcnave", style },
    WORDMARK_EN.markup.replaceAll("__U__", uid()));
  const ta = () => svgEl("svg", { width: taW, height: taH, viewBox: WORDMARK_TA.viewBox, role: "img", "aria-label": "ஆர்க்நேவ்", lang: "ta", style }, WORDMARK_TA.markup);
  const wrap = document.createElement("span");
  wrap.className = "brand-wordmark";
  wrap.style.cssText = "display:inline-flex" + (lang === "both" ? `;flex-direction:column;gap:${enW * LOCKUP_GAP}px` : "");
  if (lang === "en" || lang === "both") wrap.append(en());
  if (lang === "ta" || lang === "both") wrap.append(ta());
  return wrap;
}

/* ---------------------------------------------------------------------- logo */
const TILE = "M50 12 H84 Q88 12 88 16 V50 A38 38 0 0 1 50 88 H16 Q12 88 12 84 V50 A38 38 0 0 1 50 12 Z";
const DROP = "M0 -24 C6 -14 11 -8 11 -1 A11 11 0 0 1 -11 -1 C-11 -8 -6 -14 0 -24Z";
const SEED_AT = "translate(67 33) rotate(225) scale(0.62)";

/** variant: "rich" (app icon, sign-in) | "flat" (<= 32 px, one colour) | "idle" (chat size, leaf + glowing seed) */
export function logo(size = 32, variant = "rich", label) {
  const u = uid();
  const a11y = label ? { role: "img", "aria-label": label } : { "aria-hidden": "true" };
  if (variant === "idle") {
    return svgEl("svg", { width: size, height: size, viewBox: "-6 -14 118 118", class: "brand-logo", focusable: "false", style: "flex:none;overflow:visible", ...a11y },
      `<defs>${AI_STATE_DEFS.replaceAll("__U__", u)}</defs>${AI_STATE_IDLE.replaceAll("__U__", u)}`);
  }
  const rich = variant === "rich";
  const defs = `<path id="${u}t" d="${TILE}"/><path id="${u}d" d="${DROP}"/>
    <mask id="${u}m" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="100"><rect width="100" height="100" fill="#FFFFFF"/><use href="#${u}d" transform="${SEED_AT}" fill="#000000"/></mask>` +
    // 2026-11-18 owner ("app icon konjam bolder ah stronger ah maathanum"): a deeper green with a light-to-dark fall,
    // less paper grain and a smaller glow, so the mark reads solid at small sizes
    (rich ? `<linearGradient id="${u}l" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2FA06D"/><stop offset="1" stop-color="#17704A"/></linearGradient>
    <radialGradient id="${u}g" cx="0.67" cy="0.33" r="0.2"><stop offset="0" stop-color="#B9E8FA" stop-opacity="0.75"/><stop offset="1" stop-color="#9BDAF6" stop-opacity="0"/></radialGradient>
    <filter id="${u}f" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency="1.6" numOctaves="2" seed="7" result="n"/><feColorMatrix in="n" type="matrix" values="0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  0 0 0 0.06 0"/><feComposite in2="SourceGraphic" operator="in"/></filter>` : "");
  const body = rich
    ? `<g mask="url(#${u}m)"><use href="#${u}t" fill="url(#${u}l)"/><use href="#${u}t" fill="#FFFFFF" filter="url(#${u}f)"/><use href="#${u}t" fill="url(#${u}g)"/></g>`
    : `<g mask="url(#${u}m)"><use href="#${u}t" fill="currentColor"/></g>`;
  return svgEl("svg", { width: size, height: size, viewBox: "0 0 100 100", class: "brand-logo", focusable: "false",
    style: "flex:none" + (rich ? "" : ";color:var(--color-logo-flat)"), ...a11y }, `<defs>${defs}</defs>${body}`);
}

/* ---------------------------------------------------------------- AI states */
export const AI_STATES = ["writing", "searching", "reading", "running", "creating", "thinking", "done", "needs-input", "error"];
export const AI_STATE_LABELS = { writing: "Writing", searching: "Searching", reading: "Reading", running: "Running", creating: "Creating", thinking: "Thinking", done: "Done", "needs-input": "Needs input", error: "Error" };
const MIN_DWELL = 1200, CROSSFADE = 300;
const VIEWBOX = { small: "-6 -14 118 118", large: "-20 -24 140 140" };

function layerHtml(state, cut, id) {
  const e = AI_STATE_MARKUP[state];
  return (`<defs>${AI_STATE_DEFS}</defs><g class="ai-mark__live">${e ? e[cut] : ""}</g><g class="ai-mark__idle">${AI_STATE_IDLE}</g>`).replaceAll("__U__", id);
}

/** Returns { el, set(state), destroy() }. Obeys the 1.2 s minimum dwell and the 300 ms cross-fade. */
export function aiMark(state = "writing", { size = 32, label } = {}) {
  const cut = size <= 48 ? "small" : "large";
  const root = document.createElement("span");
  root.className = "ai-mark";
  root.style.width = root.style.height = size + "px";
  let shown = null, shownAt = 0, timer = null, pending = null;
  const layer = (st, cls) => {
    const s = svgEl("svg", { class: "ai-mark__layer " + cls, width: size, height: size, viewBox: VIEWBOX[cut], focusable: "false", "aria-hidden": "true" }, layerHtml(st, cut, uid()));
    return s;
  };
  const show = (st) => {
    const old = root.querySelector(".ai-mark__layer");
    const fresh = layer(st, old ? "ai-mark__layer--in" : "");
    if (old) { old.classList.add("ai-mark__layer--out"); setTimeout(() => old.remove(), CROSSFADE); }
    root.append(fresh);
    shown = st; shownAt = Date.now();
    root.dataset.state = st;
    root.setAttribute("role", "img");
    root.setAttribute("aria-label", label || AI_STATE_LABELS[st]);
  };
  const set = (st) => {
    if (!AI_STATE_MARKUP[st] || st === shown) { pending = null; return; }
    if (shown === null) return show(st);
    pending = st;
    clearTimeout(timer);
    timer = setTimeout(() => { if (pending) { const p = pending; pending = null; show(p); } }, Math.max(0, MIN_DWELL - (Date.now() - shownAt)));
  };
  set(state);
  return { el: root, set, destroy() { clearTimeout(timer); } };
}

/* -------------------------------------------------------------------- icons */
const LEAF = {
  messageSquare: [["path", { d: "M3 21 V10 A7 7 0 0 1 10 3 H19.5 Q21 3 21 4.5 V10 A7 7 0 0 1 14 17 H7.5 Z" }]],
  folder: [["path", { d: "M2 10 A6 6 0 0 1 8 4 H9.6 L11.6 7 H20.5 Q22 7 22 8.5 V14 A6 6 0 0 1 16 20 H3.5 Q2 20 2 18.5 Z" }]],
  copy: [["path", { d: "M8 13 A5 5 0 0 1 13 8 H20.5 Q22 8 22 9.5 V17 A5 5 0 0 1 17 22 H9.5 Q8 22 8 20.5 Z" }], ["path", { d: "M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2" }]],
  lock: [["path", { d: "M3 15.5 A4.5 4.5 0 0 1 7.5 11 H19.5 Q21 11 21 12.5 V17.5 A4.5 4.5 0 0 1 16.5 22 H4.5 Q3 22 3 20.5 Z" }], ["path", { d: "M7 11V7a5 5 0 0 1 10 0v4" }]],
  calendar: [["path", { d: "M8 2v4" }], ["path", { d: "M16 2v4" }], ["path", { d: "M3 10 A6 6 0 0 1 9 4 H19.5 Q21 4 21 5.5 V16 A6 6 0 0 1 15 22 H4.5 Q3 22 3 20.5 Z" }], ["path", { d: "M3 10h18" }]],
  image: [["path", { d: "M3 9 A6 6 0 0 1 9 3 H19.5 Q21 3 21 4.5 V15 A6 6 0 0 1 15 21 H4.5 Q3 21 3 19.5 Z" }], ["circle", { cx: "9", cy: "9", r: "2" }], ["path", { d: "m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21" }]],
};

export const ICON_NAMES = Object.keys(ICON_NODES);

/** icon("send", {size, active, label}). size 18 nav, 15 message actions, 32 main-nav. Colour = currentColor. */
export function icon(name, { size = 18, active = false, label, strokeWidth, className = "" } = {}) {
  const nodes = LEAF[name] || ICON_NODES[name];
  if (!nodes) throw new Error("unknown icon: " + name);
  const sw = strokeWidth ?? (size >= 28 ? 1.6 : 1.75);
  const id = uid();
  const a11y = label ? { role: "img", "aria-label": label } : { "aria-hidden": "true" };
  const glyph = nodes.map(([t, a]) => `<${t} ${Object.entries(a).map(([k, v]) => `${k}="${v}"`).join(" ")}/>`).join("");
  const mask = active
    ? `<defs><mask id="${id}" maskUnits="userSpaceOnUse" x="-2" y="-2" width="28" height="28"><rect x="-2" y="-2" width="28" height="28" fill="#fff"/><path d="${DROP}" transform="translate(20 4.6) rotate(225) scale(0.36)" fill="#000" stroke="#000" stroke-width="7"/></mask></defs>`
    : "";
  const seed = active ? `<path d="${DROP}" transform="translate(20 4.6) rotate(225) scale(0.3)" fill="var(--color-sky, #7CC8EE)" stroke="none"/>` : "";
  return svgEl("svg", { width: size, height: size, viewBox: "0 0 24 24", fill: "none", class: ("brand-icon " + (active ? "brand-icon--active " : "") + className).trim(), focusable: "false", ...a11y },
    `${mask}<g ${active ? `mask="url(#${id})"` : ""}><g fill="none" stroke="currentColor" stroke-width="${sw}" stroke-linecap="round" stroke-linejoin="round">${glyph}</g></g>${seed}`);
}

/** Replace every <i data-icon="name" data-size="18"> placeholder under `root` with the real SVG. */
export function hydrateIcons(root = document) {
  for (const el of root.querySelectorAll("[data-icon]")) {
    const name = el.dataset.icon;
    if (!ICON_NODES[name] && !LEAF[name]) continue;
    const svg = icon(name, { size: Number(el.dataset.size) || 18, active: el.dataset.active === "1", label: el.dataset.label || undefined });
    el.replaceWith(svg);
  }
}

/* ------------------------------------------------------------------- motion */
export function prefersStillMotion() {
  return document.documentElement.dataset.motion === "reduced" ||
    (typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches);
}
