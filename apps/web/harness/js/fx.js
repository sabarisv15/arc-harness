// Agent-mode intro on the new-chat page. Timing and look follow the Perplexity desktop app's Computer-mode switch
// (a field of small monospace glyphs that flickers and fades in about 0.8 s, leaving a faint dot grid); the direction
// follows Arcnave's locked brand motion "scattered -> one point" (Brand-Motion board): the glyphs gather into the logo
// instead of bursting out. Plain canvas, no library. Skipped under reduced motion (OS or Settings).
import { prefersReducedMotion } from './util.js';

const GLYPHS = ['0', '1', '/', '\\', '+', '-', ':', 'T', 'I', '·', '0', '1'];
const CELL = 15;          // px between glyph centres
const DURATION = 820;     // ms

let running = null;

/** Plays once over `host`, gathering toward the centre of `target`. */
export function gatherBurst(host, target) {
  if (prefersReducedMotion() || !host || !target) return;
  if (running) running.stop();
  const box = host.getBoundingClientRect();
  if (!box.width || !box.height) return;
  const dpr = Math.min(2, devicePixelRatio || 1);
  const cv = document.createElement('canvas');
  cv.className = 'fx-gather';
  cv.width = Math.round(box.width * dpr); cv.height = Math.round(box.height * dpr);
  cv.style.width = box.width + 'px'; cv.style.height = box.height + 'px';
  cv.setAttribute('aria-hidden', 'true');
  host.prepend(cv);
  const ctx = cv.getContext('2d');
  ctx.scale(dpr, dpr);
  const t = target.getBoundingClientRect();
  const cx = t.left + t.width / 2 - box.left, cy = t.top + t.height / 2 - box.top;
  const cs = getComputedStyle(document.documentElement);
  const ink = cs.getPropertyValue('--color-muted').trim() || '#808a89';
  const accent = cs.getPropertyValue('--color-brand').trim() || '#1d787d';
  const maxR = Math.hypot(Math.max(cx, box.width - cx), Math.max(cy, box.height - cy));
  const cols = Math.ceil(box.width / CELL), rows = Math.ceil(box.height / CELL);
  const cells = [];
  for (let r = 0; r < rows; r++) for (let c = 0; c < cols; c++) {
    const x = c * CELL + CELL / 2, y = r * CELL + CELL / 2;
    cells.push({ x, y, d: Math.hypot(x - cx, y - cy), g: GLYPHS[(Math.random() * GLYPHS.length) | 0], j: Math.random() });
  }
  ctx.font = '600 10px "JetBrains Mono Variable", ui-monospace, Consolas, monospace';
  ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
  const t0 = performance.now();
  let raf = 0, lastFlip = 0;
  const ease = (x) => 1 - Math.pow(1 - x, 3);
  const frame = (now) => {
    const p = Math.min(1, (now - t0) / DURATION);
    ctx.clearRect(0, 0, box.width, box.height);
    const ring = (1 - ease(p)) * maxR;                  // the front moves in from the edges to the logo
    const width = 70 + 90 * (1 - p);
    if (now - lastFlip > 55) { lastFlip = now; for (const cell of cells) if (Math.random() < 0.35) cell.g = GLYPHS[(Math.random() * GLYPHS.length) | 0]; }
    for (const cell of cells) {
      const k = Math.exp(-Math.pow((cell.d - ring) / width, 2));           // brightest on the moving front
      const behind = cell.d > ring ? 0.18 * (1 - p) : 0;                   // a faint trail left behind
      const a = Math.min(1, k * (0.85 - 0.6 * p) + behind) * (0.6 + 0.4 * cell.j);
      if (a < 0.03) continue;
      ctx.globalAlpha = a;
      ctx.fillStyle = k > 0.75 && cell.j > 0.7 ? accent : ink;
      ctx.fillText(cell.g, cell.x, cell.y);
    }
    if (p < 1) raf = requestAnimationFrame(frame);
    else stop();
  };
  const stop = () => { cancelAnimationFrame(raf); cv.remove(); if (running && running.cv === cv) running = null; };
  running = { cv, stop };
  raf = requestAnimationFrame(frame);
  // the logo settles as the glyphs arrive
  target.classList.remove('fx-settle'); void target.offsetWidth; target.classList.add('fx-settle');
}
