// ===================== PALETTE GENERATOR (plain JS, works in any output) =====================
// Pick numbers from your BRIEF, get a harmonious palette. Do not hand-type hex colors.
//   const P = makePalette({ hue: 205, scheme: 'complementary', light: 'night', vivid: 0.7 });
//   three.js: new THREE.Color(P.bg)      CSS: applyPaletteCSS(P) → var(--bg), var(--key) …
//
// hue    0-360, chosen from what the SUBJECT means (see references/art-direction.md, "Hue from meaning")
// scheme 'complementary' | 'analogous' | 'split' | 'triad' | 'mono'
// light  'night' | 'dusk' | 'golden' | 'day' | 'overcast' | 'studio-dark' | 'studio-light' | 'dream'
// vivid  0 (grey, gritty) … 1 (saturated, pop). Default 0.6
// temp   'warm-key' (warm key, cool rim — default) | 'cool-key' (cool key, warm rim)
// accentHue  optional: force the accent hue when a genre needs a specific pair (synthwave: hue 310 + accentHue 185 cyan)
function makePalette({ hue = 210, scheme = 'complementary', light = 'dusk', vivid = 0.6, temp = 'warm-key', accentHue: forceAccent } = {}) {
  const wrap = h => ((h % 360) + 360) % 360;
  const off = { complementary: [180, 180], analogous: [30, -30], split: [150, 210], triad: [120, 240], mono: [0, 0] }[scheme] || [180, 180];
  const accentHue = forceAccent !== undefined ? wrap(forceAccent) : wrap(hue + off[0]);
  const secondHue = forceAccent !== undefined ? wrap(hue + 25) : wrap(hue + off[1]);
  // [bg lightness, bg saturation scale, key lightness, ground darkening]
  const L = {
    'night':        [0.05, 0.55, 0.70, 0.5],
    'dusk':         [0.16, 0.60, 0.68, 0.45],
    'golden':       [0.58, 0.75, 0.72, 0.35],
    'day':          [0.74, 0.50, 0.92, 0.55],
    'overcast':     [0.58, 0.12, 0.85, 0.5],
    'studio-dark':  [0.035, 0.25, 0.92, 0.6],
    'studio-light': [0.90, 0.10, 0.97, 0.85],
    'dream':        [0.82, 0.45, 0.93, 0.8],
  }[light] || [0.16, 0.6, 0.68, 0.45];
  const s = Math.max(0, Math.min(1, vivid));
  const warm = 35, cool = 210;
  const keyHue = temp === 'cool-key' ? cool : (light === 'golden' ? 30 : warm);
  const rimHue = temp === 'cool-key' ? (scheme === 'mono' ? hue : accentHue) : (scheme === 'mono' ? hue : accentHue);
  // Yellow-greens (55-100°) look cheap when saturated: tame them. Dreamy/light moods get pastel accents.
  const tame = h => (h > 55 && h < 100 ? 0.55 : 1);
  const accL = { dream: 0.76, 'studio-light': 0.5, day: 0.5, overcast: 0.55 }[light] || 0.6;
  const accS = (h, base) => Math.min(1, (base + 0.45 * s) * tame(h) * (light === 'dream' ? 0.6 : 1));
  const P = {
    bg:     hsl(hue, s * L[1], L[0]),
    ground: hsl(hue, s * L[1] * 0.7, L[0] * L[3] + 0.02),
    key:    hsl(keyHue, 0.25 + 0.5 * s, L[2]),
    rim:    hsl(rimHue, accS(rimHue, 0.4), Math.max(0.55, accL)),
    fill:   hsl(hue, 0.3 * s + 0.1, Math.min(0.75, L[0] + 0.25)),
    accent: hsl(accentHue, accS(accentHue, 0.4), accL),
    second: hsl(secondHue, accS(secondHue, 0.3), accL - 0.04),
    text:   L[0] > 0.5 ? hsl(hue, 0.3, 0.12) : hsl(hue, 0.15, 0.94),
    isLight: L[0] > 0.5,
  };
  return P;
}
function hsl(h, s, l) {   // → { hex: 0xRRGGBB, css: '#rrggbb' }
  s = Math.max(0, Math.min(1, s)); l = Math.max(0, Math.min(1, l));
  const k = n => (n + h / 30) % 12, a = s * Math.min(l, 1 - l);
  const f = n => Math.round(255 * (l - a * Math.max(-1, Math.min(k(n) - 3, Math.min(9 - k(n), 1)))));
  const hex = (f(0) << 16) | (f(8) << 8) | f(4);
  return { hex, css: '#' + hex.toString(16).padStart(6, '0') };
}
function applyPaletteCSS(P, el = document.documentElement) {
  for (const k of ['bg', 'ground', 'key', 'rim', 'fill', 'accent', 'second', 'text']) el.style.setProperty('--' + k, P[k].css);
}
// ================================= END PALETTE GENERATOR =================================
