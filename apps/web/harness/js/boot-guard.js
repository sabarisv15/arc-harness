// Boot guard (2026-11-29 audit U1). A classic script, loaded before the ES modules, so it runs even when a module
// fails to load or link (2026-11-28: an empty js/artifacts2.js left the window on the boot logo for good).
// Sources: HTML spec "fetch a module script graph" (a failed fetch fires `error` at the <script> element, which does
// not bubble, so it is caught on window in the capture phase: MDN Window `error` event) and "report an exception"
// (a module that throws or fails to link fires `error` on window); MDN Window `unhandledrejection`.
// main.js calls window.__arcnaveReady() once boot() has drawn the app, the sign-in or its own error card. Until then,
// an error, or no ready signal within 20 s, replaces the boot logo with a plain message. An external file (not inline)
// so a `script-src 'self'` Content-Security-Policy allows it.
(function () {
  var ready = false, errors = [], timer = null;
  function text(x) {
    if (!x) return '';
    if (typeof x === 'string') return x;
    return (x.name ? x.name + ': ' : '') + (x.message || String(x));
  }
  function show(reason) {
    if (ready) return;
    var root = document.getElementById('root');
    // only while the boot logo is still all there is: never cover a page the app has drawn
    if (!root || !root.querySelector('.boot')) return;
    var detail = errors.length ? errors.join('\n') : reason;
    root.textContent = '';
    var box = document.createElement('main'); box.className = 'login';
    var card = document.createElement('div'); card.className = 'login-card'; card.setAttribute('role', 'alert');
    var h = document.createElement('h1'); h.className = 'login-title'; h.textContent = 'Arcnave could not start';
    var p = document.createElement('p'); p.className = 'login-sub';
    p.textContent = 'Arcnave could not start: ' + (errors[0] || reason) + '. Restart the app.';
    var pre = document.createElement('pre'); pre.className = 'login-sub';
    pre.style.whiteSpace = 'pre-wrap'; pre.style.textAlign = 'left'; pre.style.fontSize = '12px';
    pre.textContent = detail;
    var b = document.createElement('button'); b.type = 'button'; b.className = 'an-btn an-btn--primary an-btn--lg an-btn--block';
    b.textContent = 'Try again';
    b.addEventListener('click', function () { location.reload(); });
    card.appendChild(h); card.appendChild(p);
    if (errors.length > 1) card.appendChild(pre);   // the first error is already in the line above
    card.appendChild(b);
    box.appendChild(card); root.appendChild(box);
  }
  // a short grace after an error: a harmless one during boot is not fatal if the app still comes up
  function soon(msg) {
    if (ready) return;
    errors.push(msg);
    setTimeout(function () { show(msg); }, 3000);
  }
  window.addEventListener('error', function (e) {
    if (ready) return;
    var t = e.target;
    if (t && t !== window && t.tagName) {
      // a resource failed to load: only scripts matter here (an image that fails is not a boot failure)
      if (t.tagName === 'SCRIPT') soon('could not load ' + (t.getAttribute('src') || 'a script'));
      return;
    }
    var where = e.filename ? ' (' + String(e.filename).split('/').pop() + (e.lineno ? ':' + e.lineno : '') + ')' : '';
    soon((text(e.error) || e.message || 'a script error') + where);
  }, true);
  window.addEventListener('unhandledrejection', function (e) {
    if (ready) return;
    soon(text(e.reason) || 'an unhandled error');
  });
  timer = setTimeout(function () { show('it did not finish loading within 20 seconds'); }, 20000);
  window.__arcnaveReady = function () { ready = true; clearTimeout(timer); };
})();
