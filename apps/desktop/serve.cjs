// Local server for the desktop app: the UI files ship inside the app (web/, same as the browser build) and only /api/*
// goes to the backend (the VM bridge through the tunnel, or the mock). So the app shows its own UI version whatever
// UI copy the VM has, the way installed desktop apps bundle their front end. Binds 127.0.0.1 only.
'use strict';
const http = require('node:http');
const crypto = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');

const PORT = 47861;
const TYPES = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8', '.json': 'application/json', '.svg': 'image/svg+xml', '.png': 'image/png',
  '.jpg': 'image/jpeg', '.ico': 'image/x-icon', '.woff2': 'font/woff2', '.woff': 'font/woff', '.ttf': 'font/ttf', '.txt': 'text/plain; charset=utf-8',
};

// SEC-11: Strict Content-Security-Policy on served HTML pages; sandboxed srcdoc/blob frames retain their own CSP meta.
const PAGE_CSP = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; connect-src 'self'; frame-src 'self' blob: data:; object-src 'none'; base-uri 'self'; frame-ancestors 'none'";

/** Validate Host header against loopback hostnames only (prevents DNS rebinding, SEC-11). */
function isLoopbackHost(hostHeader) {
  if (typeof hostHeader !== 'string' || !hostHeader.trim()) return false;
  const h = hostHeader.trim().toLowerCase();
  if (h.startsWith('[')) {
    return /^\[::1\](:\d{1,5})?$/.test(h);
  }
  const idx = h.lastIndexOf(':');
  const host = idx >= 0 ? h.slice(0, idx) : h;
  const port = idx >= 0 ? h.slice(idx + 1) : '';
  if (port && !/^\d{1,5}$/.test(port)) return false;
  return host === '127.0.0.1' || host === 'localhost';
}

function tokenMatches(provided, expected) {
  if (typeof provided !== 'string' || typeof expected !== 'string' || !expected) return false;
  const a = Buffer.from(provided, 'utf8');
  const b = Buffer.from(expected, 'utf8');
  return a.length === b.length && crypto.timingSafeEqual(a, b);
}

/** Serve `webDir`, proxy /api/* to `backend` (an origin like http://127.0.0.1:8766). Resolves the local origin. */
function serve(webDir, backend, port = PORT, opts = {}) {
  const root = path.resolve(webDir);
  const target = new URL(backend);
  const apiToken = typeof opts.token === 'string' && opts.token ? opts.token : null;
  let localOrigin = '';
  const server = http.createServer((req, res) => {
    if (!isLoopbackHost(req.headers.host)) {
      res.writeHead(403, { 'Content-Type': 'application/json' });
      return res.end(JSON.stringify({ code: 'FORBIDDEN_HOST', message: 'Forbidden Host header' }));
    }
    let url;
    try {
      url = new URL(req.url, 'http://127.0.0.1');
    } catch {
      res.writeHead(400, { 'Content-Type': 'text/plain' });
      return res.end('Bad request');
    }
    if (url.pathname.startsWith('/api/')) {
      const origin = req.headers.origin;
      if (origin && localOrigin && origin !== localOrigin) {
        res.writeHead(403, { 'Content-Type': 'application/json' });
        return res.end(JSON.stringify({ code: 'FORBIDDEN_ORIGIN', message: 'Cross-origin request rejected' }));
      }
      if (apiToken) {
        const auth = String(req.headers.authorization || '');
        const bearer = auth.startsWith('Bearer ') ? auth.slice(7) : '';
        const hdr = String(req.headers['x-arcnave-token'] || '');
        if (!tokenMatches(bearer, apiToken) && !tokenMatches(hdr, apiToken)) {
          res.writeHead(401, { 'Content-Type': 'application/json' });
          return res.end(JSON.stringify({ code: 'UNAUTHORIZED', message: 'Missing or invalid token' }));
        }
      }
      return proxy(req, res, target);
    }
    if (url.pathname === '/' || url.pathname === '/harness') { res.writeHead(302, { Location: '/harness/' }); return res.end(); }
    let rel;
    try {
      rel = decodeURIComponent(url.pathname);
    } catch {
      res.writeHead(400, { 'Content-Type': 'text/plain' });
      return res.end('Malformed URL');
    }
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
    const done = () => {
      localOrigin = `http://127.0.0.1:${server.address().port}`;
      resolve({ origin: localOrigin, server });
    };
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

module.exports = { serve, isLoopbackHost, PAGE_CSP };
