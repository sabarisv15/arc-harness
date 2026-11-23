// Theme + motion preference. Brand tokens switch on <html data-theme="dark"> (tokens.css) and <html data-motion="reduced"> (logo.css).
// Stored in localStorage "arcnave.theme" = "light" | "dark" | "system" (default system). Every storage access is try/catch (private mode).
const KEY = "arcnave.theme";
const get = () => { try { return localStorage.getItem(KEY) || "system"; } catch { return "system"; } };
const mq = typeof matchMedia === "function" ? matchMedia("(prefers-color-scheme: dark)") : null;
export function applyTheme(pref = get()) {
  const dark = pref === "dark" || (pref === "system" && mq && mq.matches);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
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
