// Local server for the desktop app: the UI files ship inside the app (web/, same as the browser build) and only /api/*
// goes to the backend (the VM bridge through the tunnel, or the mock). So the app shows its own UI version whatever
// UI copy the VM has, the way installed desktop apps bundle their front end. Binds 127.0.0.1 only.
'use strict';
const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');

const PORT = 47861;
const TYPES = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8', '.json': 'application/json', '.svg': 'image/svg+xml', '.png': 'image/png',
  '.jpg': 'image/jpeg', '.ico': 'image/x-icon', '.woff2': 'font/woff2', '.woff': 'font/woff', '.ttf': 'font/ttf', '.txt': 'text/plain; charset=utf-8',
};

// 2026-11-29 audit U5: the app's pages had no Content-Security-Policy. Electron security checklist item 7 "Define a
// Content Security Policy" (electronjs.org/docs/latest/tutorial/security#7-define-a-content-security-policy): Electron
// respects the Content-Security-Policy HTTP header, preferred over a <meta>. Narrow on purpose: the sandboxed srcdoc and
// blob: frames the page makes (model HTML, React and MCP app previews, web/js/sandbox.js, harness/js/artifacts2.js,
// mcpapp.js) inherit this policy on top of their own (reproduced 2026-11-29 in Chromium: a parent script-src 'self'
// blocked their inline scripts), and they need inline scripts, eval (Babel), blob: workers and, with Web on, CDNs and
// fonts. So script/style/img/connect limits would break them; they keep their own strict CSP meta. What is safe for
// all of them: no plugins (object-src), no <base> that re-points the page's relative script URLs (base-uri), and no
// other site may frame the app (frame-ancestors; header only).
const PAGE_CSP = "object-src 'none'; base-uri 'self'; frame-ancestors 'none'";

/** Serve `webDir`, proxy /api/* to `backend` (an origin like http://127.0.0.1:8766). Resolves the local origin. */
function serve(webDir, backend, port = PORT) {
  const root = path.resolve(webDir);
  const target = new URL(backend);
  const server = http.createServer((req, res) => {
    const url = new URL(req.url, 'http://x');
    if (url.pathname.startsWith('/api/')) return proxy(req, res, target);
    if (url.pathname === '/' || url.pathname === '/harness') { res.writeHead(302, { Location: '/harness/' }); return res.end(); }
    let rel = decodeURIComponent(url.pathname);
    if (rel.endsWith('/')) rel += 'index.html';
    const file = path.resolve(root, '.' + rel);
    if (!file.startsWith(root + path.sep)) { res.writeHead(403); return res.end(); }
    fs.stat(file, (e, st) => {
      if (e || !st.isFile()) { res.writeHead(404, { 'Content-Type': 'text/plain' }); return res.end('Not found'); }
      const ext = path.extname(file).toLowerCase();
      res.writeHead(200, { 'Content-Type': TYPES[ext] || 'application/octet-stream', 'Cache-Control': 'no-cache',
        'Content-Length': st.size, 'X-Content-Type-Options': 'nosniff', ...(ext === '.html' ? { 'Content-Security-Policy': PAGE_CSP } : {}) });
      fs.createReadStream(file).pipe(res);
    });
  });
  // a fixed port keeps the origin stable, so the UI's saved settings (folders, theme, mode) survive restarts
  return new Promise((resolve) => {
    const done = () => resolve({ origin: `http://127.0.0.1:${server.address().port}`, server });
    server.once('error', () => server.listen(0, '127.0.0.1', done));
    server.listen(port, '127.0.0.1', done);
  });
}

function proxy(req, res, target) {
  const up = http.request({
    host: target.hostname, port: target.port || 80, method: req.method, path: req.url,
    headers: { ...req.headers, host: target.host },
  }, (r) => {
    res.writeHead(r.statusCode, r.headers);
    r.pipe(res);                                 // streams SSE events as they come
  });
  up.on('error', () => {
    if (res.headersSent) return res.end();
    res.writeHead(502, { 'Content-Type': 'application/json' });
    // 2026-11-29 audit X1: there is no VM switch any more; what happened + what to do (Anthropic pr-review-toolkit
    // silent-failure-hunter: "Every error message must tell users what went wrong and what they can do about it")
    res.end(JSON.stringify({ code: 'NETWORK', message: 'Arcnave\'s background service is not answering. Wait a moment and try again; if it keeps happening, close Arcnave and open it again.', retryable: true }));
  });
  res.on('close', () => up.destroy());           // the page went away (stop, new chat): drop the upstream stream
  req.pipe(up);
}

module.exports = { serve };
