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
      res.writeHead(200, { 'Content-Type': TYPES[path.extname(file).toLowerCase()] || 'application/octet-stream', 'Cache-Control': 'no-cache',
        'Content-Length': st.size, 'X-Content-Type-Options': 'nosniff' });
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
    res.end(JSON.stringify({ code: 'NETWORK', message: 'Arcnave on the VM is not reachable. Turn the VM on (top right).', retryable: true }));
  });
  res.on('close', () => up.destroy());           // the page went away (stop, new chat): drop the upstream stream
  req.pipe(up);
}

module.exports = { serve };
