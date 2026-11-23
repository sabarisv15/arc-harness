// Runs before the first paint: the saved theme (or the system's), so a dark window never flashes white; and whether
// this is the desktop app's window (its preload gives window.arcnaveDesktop), so the bar is laid out as a title bar.
(function () {
  var pref = 'system';
  try { pref = (localStorage.getItem('arc.theme') || 'system').replace(/"/g, ''); } catch (e) { /* private window */ }   // stored as JSON
  var dark = pref === 'dark' || (pref === 'system' && matchMedia('(prefers-color-scheme: dark)').matches);
  var root = document.documentElement;
  root.dataset.theme = dark ? 'dark' : 'light';
  var d = window.arcnaveDesktop;
  if (d) {
    root.classList.add('desktop');
    try { d.setTheme(dark ? 'pond-dark' : 'pond-light'); } catch (e) { /* older shell */ }   // the window buttons take the pond's colour
  }
})();
