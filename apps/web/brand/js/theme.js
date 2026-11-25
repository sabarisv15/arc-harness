// Theme + motion preference. Brand tokens switch on <html data-theme="dark"> (tokens.css) and <html data-motion="reduced"> (logo.css).
// Stored in localStorage "arcnave.theme" = "light" | "dark" | "system" (default system). Every storage access is try/catch (private mode).
const KEY = "arcnave.theme";
const get = () => { try { return localStorage.getItem(KEY) || "system"; } catch { return "system"; } };
const mq = typeof matchMedia === "function" ? matchMedia("(prefers-color-scheme: dark)") : null;
export function applyTheme(pref = get()) {
  const dark = pref === "dark" || (pref === "system" && mq && mq.matches);
  const root = document.documentElement, next = dark ? "dark" : "light";
  // 2026-11-25 (audit B7): every colour transition ran at once on a theme change and the text was near-invisible for
  // about a second; switch with transitions off for two frames, as next-themes' disableTransitionOnChange does
  const switching = root.dataset.theme && root.dataset.theme !== next && document.body;
  if (switching) root.classList.add("theme-switching");
  root.dataset.theme = next;
  if (switching) {
    void getComputedStyle(document.body).backgroundColor;          // apply the new colours now, with transitions off
    setTimeout(() => root.classList.remove("theme-switching"), 1);  // next-themes does the same: force style, then remove
  }
  return pref;
}
export function setTheme(pref) {
  try { localStorage.setItem(KEY, pref); } catch {}
  const r = applyTheme(pref);
  document.dispatchEvent(new CustomEvent("arcnave:themepref", { detail: pref }));   // the desktop app follows the choice (harness/js/desktop.js)
  return r;
}
export function getTheme() { return get(); }
export function initTheme() {
  applyTheme();
  if (mq && mq.addEventListener) mq.addEventListener("change", () => get() === "system" && applyTheme());
}
initTheme();
