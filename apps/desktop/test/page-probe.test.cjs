'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const os = require('node:os');
const path = require('node:path');

const probe = require('../../../harness/tools/page_probe.js');

test('isBlockedNetworkHost blocks loopback, private RFC1918, metadata, and IPv6 local targets', () => {
  const blocked = [
    'localhost',
    'sub.localhost',
    'myhost.local',
    '127.0.0.1',
    '127.255.255.254',
    '0.0.0.0',
    '10.0.0.1',
    '172.16.0.1',
    '172.31.255.254',
    '192.168.1.1',
    '100.64.0.1',
    '169.254.169.254',
    'metadata.google.internal',
    'metadata.goog',
    '::1',
    '[::1]',
    '::',
    'fe80::1',
    'fc00::1',
    'fd12:3456::1',
    '::ffff:127.0.0.1',
    '::ffff:7f00:1',
    '::ffff:169.254.169.254',
    '::ffff:a9fe:a9fe',
    '224.0.0.1',
  ];
  for (const host of blocked) {
    assert.equal(probe.isBlockedNetworkHost(host), true, `expected blocked: ${host}`);
  }
  const allowed = [
    'cdn.jsdelivr.net',
    'unpkg.com',
    '8.8.8.8',
    '1.1.1.1',
    '172.32.0.1',
    '192.169.1.1',
    '2606:4700:4700::1111',
  ];
  for (const host of allowed) {
    assert.equal(probe.isBlockedNetworkHost(host), false, `expected public: ${host}`);
  }
});

test('isRequestAllowed enforces strict allowlist, offline mode, and SSRF protection even with wildcard', () => {
  const port = 43210;

  // Probe origin, data:, and blob: are always allowed
  assert.equal(probe.isRequestAllowed(`http://127.0.0.1:${port}/index.html`, port, []), true);
  assert.equal(probe.isRequestAllowed('data:image/png;base64,AAAA', port, []), true);
  assert.equal(probe.isRequestAllowed('blob:http://127.0.0.1:43210/abc', port, []), true);

  // Offline mode blocks all external hosts
  assert.equal(probe.isRequestAllowed('https://cdn.jsdelivr.net/npm/three', port, []), false);

  // Explicit allowlist allows matching domains/subdomains and blocks non-matching hosts
  assert.equal(probe.isRequestAllowed('https://cdn.jsdelivr.net/npm/three', port, ['cdn.jsdelivr.net']), true);
  assert.equal(probe.isRequestAllowed('https://cdn.jsdelivr.net/npm/three', port, ['*.jsdelivr.net']), true);
  assert.equal(probe.isRequestAllowed('https://evil.example.com/x.js', port, ['cdn.jsdelivr.net']), false);
  assert.equal(probe.isRequestAllowed('https://notjsdelivr.net/x.js', port, ['jsdelivr.net']), false);

  // Wildcard allows public CDNs while STILL blocking SSRF targets and non-http(s) schemes
  assert.equal(probe.isRequestAllowed('https://cdn.jsdelivr.net/npm/three', port, ['*']), true);
  assert.equal(probe.isRequestAllowed('http://127.0.0.1:47900/api/health', port, ['*']), false);
  assert.equal(probe.isRequestAllowed('http://localhost:18000/v1/models', port, ['*']), false);
  assert.equal(probe.isRequestAllowed('http://169.254.169.254/latest/meta-data/', port, ['*']), false);
  assert.equal(probe.isRequestAllowed('http://10.0.0.5/internal', port, ['*']), false);
  assert.equal(probe.isRequestAllowed('http://[::1]:47900/', port, ['*']), false);
  assert.equal(probe.isRequestAllowed('file:///etc/passwd', port, ['*']), false);
});

function rawGet(port, reqPath) {
  return new Promise((resolve, reject) => {
    const req = http.request({ host: '127.0.0.1', port, path: reqPath, method: 'GET' }, (res) => {
      let body = '';
      res.setEncoding('utf8');
      res.on('data', (c) => { body += c; });
      res.on('end', () => resolve({ status: res.statusCode, body }));
    });
    req.on('error', reject);
    req.end();
  });
}

test('startServer handles malformed percent-encoding (HTTP 400) and blocks symlink escapes (HTTP 403)', async () => {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'arc-probe-srv-'));
  const root = path.join(base, 'work');
  const outside = path.join(base, 'secret.txt');
  fs.mkdirSync(root, { recursive: true });
  fs.writeFileSync(path.join(root, 'index.html'), '<h1>ok</h1>');
  fs.writeFileSync(outside, 'TOP_SECRET');
  const linkPath = path.join(root, 'escape.txt');
  let symlinkCreated = false;
  try {
    fs.symlinkSync(outside, linkPath);
    symlinkCreated = true;
  } catch (_) {
    // Windows without symlink privileges: still verify malformed URL and traversal checks.
  }

  const { srv, port } = await probe.startServer(root);
  try {
    const ok = await rawGet(port, '/index.html');
    assert.equal(ok.status, 200);
    assert.equal(ok.body, '<h1>ok</h1>');

    const bad = await rawGet(port, '/%E0%A4%A');
    assert.equal(bad.status, 400);

    const trav = await rawGet(port, '/../secret.txt');
    assert.equal(trav.status, 403);

    if (symlinkCreated) {
      const sym = await rawGet(port, '/escape.txt');
      assert.equal(sym.status, 403);
      assert.notEqual(sym.body, 'TOP_SECRET');
    }

    // Server must still be alive and responsive after malformed/forbidden requests
    const alive = await rawGet(port, '/index.html');
    assert.equal(alive.status, 200);
  } finally {
    await new Promise((r) => srv.close(r));
    fs.rmSync(base, { recursive: true, force: true });
  }
});
