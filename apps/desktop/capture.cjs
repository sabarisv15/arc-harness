// "Copy as image" / "Download as PNG" for a visual in the chat (2026-11-28 W1). Claude: a custom visual can be kept by
// "Copy as image — grab a static snapshot for notes, slides, or a quick paste" or downloaded
// (docs/reference/anthropic-raw/inv/raw/APP/ha-13979539.txt:5,18-20).
// Method (Electron docs): webContents.capturePage(rect) photographs that part of the page (rect in DIP; the picture
// comes back at the display's device pixels, so a 2x screen gives a 2x PNG), clipboard.writeImage puts it on the
// clipboard, NativeImage.toDataURL gives "data:image/png;base64,..." for a download. The page sends its rect in CSS px
// (getBoundingClientRect); CSS px x the page zoom = DIP. The rect is clamped to the window.
'use strict';

const HIDDEN = 'The Arcnave window is hidden or minimised, so the picture cannot be taken. Open the window and try again.';

/** win + {x, y, width, height} in CSS px of its page -> {image (NativeImage), width, height (device px), rect (DIP)}.
 *  Throws with a message the user can read. */
async function captureRect(win, rect) {
  if (!win || win.isDestroyed()) throw new Error('There is no window to take the picture from.');
  const r = rect || {};
  if (![r.x, r.y, r.width, r.height].every(Number.isFinite)) throw new Error('The area needs x, y, width and height.');
  const wc = win.webContents;
  let z = 1;
  try { z = wc.getZoomFactor() || 1; } catch { /* default zoom */ }
  const [cw, ch] = win.getContentSize();
  const x0 = Math.max(0, Math.floor(r.x * z)), y0 = Math.max(0, Math.floor(r.y * z));
  const x1 = Math.min(cw, Math.ceil((r.x + r.width) * z)), y1 = Math.min(ch, Math.ceil((r.y + r.height) * z));
  if (x1 - x0 < 1 || y1 - y0 < 1) throw new Error('That area is not inside the window.');
  const dip = { x: x0, y: y0, width: x1 - x0, height: y1 - y0 };
  const hidden = !win.isVisible() || win.isMinimized();
  // stayHidden: taking the picture must not make a hidden window's page count as visible (Electron capturePage opts)
  const shot = wc.capturePage(dip, { stayHidden: true });
  const img = await Promise.race([shot, new Promise((res) => setTimeout(() => res(null), 8000))]).catch(() => null);
  if (!img || img.isEmpty()) throw new Error(hidden ? HIDDEN : 'The picture could not be taken.');
  const sz = img.getSize();
  return { image: img, width: sz.width, height: sz.height, rect: dip };
}

/** Put a NativeImage on the clipboard as a PNG. Electron 44 dropped clipboard.writeImage for the W3C-shaped async API
 *  (electron.d.ts: clipboard.write(ClipboardItem[]), new ClipboardItem({'image/png': Blob})), so the PNG goes in as a
 *  Blob of that type; other apps paste it as a picture. */
async function copyImage(img) {
  const { clipboard, ClipboardItem } = require('electron');
  if (typeof clipboard.writeImage === 'function') { clipboard.writeImage(img); return; }    // older Electron
  await clipboard.write([new ClipboardItem({ 'image/png': new Blob([img.toPNG()], { type: 'image/png' }) })]);
}

module.exports = { captureRect, copyImage, HIDDEN };
