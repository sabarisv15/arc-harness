'use strict';
const { describe, it } = require('node:test');
const assert = require('node:assert/strict');
const http = require('node:http');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { pathToFileURL } = require('node:url');

const { serve, isLoopbackHost, PAGE_CSP } = require('../serve.cjs');
const { Vm, validatePort: vmValidatePort, validateIdent } = require('../vm.cjs');
const { Local, defaultRoot, validatePort: localValidatePort } = require('../local.cjs');
const { siteOf, toUrl, parseKeys, Settings } = require('../browser.cjs');

function req(port, reqPath, headers = {}) {
  return new Promise((resolve, reject) => {
    const r = http.request({ host: '127.0.0.1', port, path: reqPath, headers }, (res) => {
      let body = '';
      res.on('data', (c) => { body += c; });
      res.on('end', () => resolve({ status: res.statusCode, headers: res.headers, body }));
    });
    r.on('error', reject);
    r.end();
  });
}

describe('serve.cjs security & routing (SEC-11)', () => {
  it('validates loopback Host headers strictly', () => {
    assert.equal(isLoopbackHost('127.0.0.1:47861'), true);
    assert.equal(isLoopbackHost('localhost:47861'), true);
    assert.equal(isLoopbackHost('[::1]:47861'), true);
    assert.equal(isLoopbackHost('127.0.0.1'), true);
    assert.equal(isLoopbackHost('evil.example:47861'), false);
    assert.equal(isLoopbackHost('127.0.0.1.evil.com:47861'), false);
    assert.equal(isLoopbackHost(''), false);
    assert.equal(isLoopbackHost(undefined), false);
  });

  it('rejects DNS-rebinding Host, malformed URLs, and cross-origin /api calls, and sets strict CSP', async () => {
    const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'arcnave-serve-'));
    fs.mkdirSync(path.join(tmp, 'harness'), { recursive: true });
    fs.writeFileSync(path.join(tmp, 'harness', 'index.html'), '<!doctype html><title>ok</title>');

    const api = http.createServer((_req, res) => {
      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ ok: true }));
    });
    await new Promise((r) => api.listen(0, '127.0.0.1', r));
    const apiPort = api.address().port;
    const token = 'test-secret-token-123456';
    const { origin, server } = await serve(tmp, `http://127.0.0.1:${apiPort}`, 0, { token });
    const port = Number(new URL(origin).port);

    try {
      // Valid HTML request gets strict CSP
      const ok = await req(port, '/harness/', { Host: `127.0.0.1:${port}` });
      assert.equal(ok.status, 200);
      assert.equal(ok.headers['content-security-policy'], PAGE_CSP);
      assert.match(PAGE_CSP, /default-src 'self'/);
      assert.match(PAGE_CSP, /script-src 'self'/);

      // DNS rebinding Host rejected with 403
      const rebind = await req(port, '/harness/', { Host: `attacker.example:${port}` });
      assert.equal(rebind.status, 403);

      // Malformed percent-encoding returns 400 instead of crashing process
      const badUri = await req(port, '/%E0%A4%A', { Host: `127.0.0.1:${port}` });
      assert.equal(badUri.status, 400);

      // Cross-origin /api rejected
      const cross = await req(port, '/api/health', { Host: `127.0.0.1:${port}`, Origin: 'https://evil.example', Authorization: `Bearer ${token}` });
      assert.equal(cross.status, 403);

      // Missing token on /api rejected when token is configured
      const noTok = await req(port, '/api/health', { Host: `127.0.0.1:${port}` });
      assert.equal(noTok.status, 401);

      // Valid token + loopback Host reaches upstream
      const authed = await req(port, '/api/health', { Host: `127.0.0.1:${port}`, Authorization: `Bearer ${token}` });
      assert.equal(authed.status, 200);
      assert.deepEqual(JSON.parse(authed.body), { ok: true });
    } finally {
      server.close();
      api.close();
      fs.rmSync(tmp, { recursive: true, force: true });
    }
  });
});

describe('vm.cjs & local.cjs hardening (SEC-15, PKG-02)', () => {
  it('rejects non-integer or out-of-range ports and shell-injected identifiers', () => {
    assert.equal(vmValidatePort(8766), 8766);
    assert.throws(() => vmValidatePort('8766; calc'));
    assert.throws(() => vmValidatePort(0));
    assert.throws(() => vmValidatePort(70000));
    assert.throws(() => localValidatePort('47866; calc'));

    assert.equal(validateIdent('us-central1-b', 'zone'), 'us-central1-b');
    assert.throws(() => validateIdent('us-central1-b & calc.exe', 'zone'));
    assert.throws(() => validateIdent('--evil-flag', 'name'));
    assert.throws(() => new Vm({ zone: 'us-central1-b; rm -rf /' }));
  });

  it('has zero shell: true occurrences in vm.cjs, local.cjs, main.cjs', () => {
    for (const file of ['vm.cjs', 'local.cjs', 'main.cjs']) {
      const src = fs.readFileSync(path.join(__dirname, '..', file), 'utf8')
        .replace(/\/\*[\s\S]*?\*\//g, '')
        .replace(/\/\/[^\n]*/g, '');
      assert.equal(/shell\s*:\s*(true|process\.platform)/.test(src), false, `${file} must not use shell: true`);
    }
  });

  it('resolves local root dynamically without hardcoded D:\\arcnave', () => {
    const src = fs.readFileSync(path.join(__dirname, '..', 'local.cjs'), 'utf8');
    assert.equal(src.includes("root: 'D:"), false);
    const root = defaultRoot();
    assert.equal(typeof root, 'string');
    assert.ok(root.length > 0);
    const loc = new Local({ harnessPort: 47900, bridgePort: 47866 });
    assert.equal(loc.c.harnessPort, 47900);
    assert.equal(loc.c.bridgePort, 47866);
  });
});

describe('browser.cjs pure helpers', () => {
  it('parses sites, URLs, and key combos safely', () => {
    assert.equal(siteOf('www.example.com'), 'example.com');
    assert.equal(siteOf('a.b.co.uk'), 'b.co.uk');
    assert.equal(siteOf('127.0.0.1'), '127.0.0.1');
    assert.equal(toUrl('example.com'), 'https://example.com/');
    assert.equal(toUrl('file:///etc/passwd'), null);
    assert.equal(toUrl('javascript:alert(1)'), null);
    assert.equal(toUrl('http://169.254.169.254/latest/meta-data/'), null);
    assert.equal(toUrl('http://metadata.google.internal/computeMetadata/v1/'), null);
    assert.equal(toUrl('http://[fe80::1]/'), null);
    assert.equal(toUrl('http://[fd00:ec2::254]/latest/meta-data/'), null);
    assert.equal(toUrl('http://127.0.0.1:3000/'), 'http://127.0.0.1:3000/');
    assert.deepEqual(parseKeys('ctrl+a Enter'), [
      { key: 'a', mods: ['control'], char: '' },
      { key: 'Enter', mods: [], char: '\r' },
    ]);
    const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'arcnave-set-'));
    try {
      const s = new Settings(path.join(tmp, 'browser.json'));
      s.always('example.com', 'pane');
      assert.equal(s.allowed('example.com', 'pane'), true);
      s.revoke('example.com');
      assert.equal(s.allowed('example.com', 'pane'), false);
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true });
    }
  });
});

describe('start.html accessibility & resilience (UI-10, UI-28, UI-31, UI-67)', () => {
  it('contains dark-mode spinner contrast, alert role, focus-visible, font-display swap, and vm.start error handling', () => {
    const html = fs.readFileSync(path.join(__dirname, '..', 'start.html'), 'utf8');
    assert.match(html, /font-display:\s*swap/);
    assert.equal(html.includes('woff2-variations'), false);
    assert.match(html, /border-top-color:\s*currentColor/);
    assert.match(html, /\.btn:focus-visible/);
    assert.match(html, /id="err"\s+role="alert"/);
    assert.match(html, /try\s*\{\s*await d\.vm\.start\(\)/);
    assert.match(html, /const target = q\.get\('url'\);\s*if \(target\)/);
  });
});

describe('chrome-extension sw.js hardening (EXT-01, EXT-02, SEC-33)', () => {
  it('blocks SSRF targets, guards modifier shortcuts, and enforces tab ownership', async () => {
    const swUrl = pathToFileURL(path.resolve(__dirname, '..', '..', 'chrome-extension', 'sw.js')).href;
    const sw = await import(swUrl);

    // EXT-02: public URLs allowed, private/loopback/metadata/non-http blocked
    assert.equal(sw.validateNavigationUrl('https://example.com/path'), 'https://example.com/path');
    for (const bad of [
      'http://127.0.0.1:47866/api/threads',
      'http://localhost:8080/',
      'http://[::1]:47866/',
      'http://169.254.169.254/latest/meta-data/',
      'http://metadata.google.internal/computeMetadata/v1/',
      'http://10.0.0.1/admin',
      'http://192.168.1.1/',
      'http://172.16.0.1/',
      'http://printer.local/',
      'file:///etc/passwd',
      'chrome://settings',
      'javascript:alert(1)',
    ]) {
      assert.throws(() => sw.validateNavigationUrl(bad), `Expected SSRF block for ${bad}`);
    }

    // EXT-01: modifier shortcuts & edit keys trigger guardFocus
    assert.equal(sw.needsFocusGuard({ key: 'v', mods: 2, text: '' }), true);
    assert.equal(sw.needsFocusGuard({ key: 'c', mods: 2, text: '' }), true);
    assert.equal(sw.needsFocusGuard({ key: 'Backspace', mods: 0, text: '' }), true);
    assert.equal(sw.needsFocusGuard({ key: 'a', mods: 0, text: 'a' }), true);
    assert.equal(sw.needsFocusGuard({ key: 'ArrowDown', mods: 0, text: '' }), false);

    // SEC-33: tab ownership check
    assert.equal(sw.isOwnedTab({ id: 5, groupId: -1 }, 5, 10), true);
    assert.equal(sw.isOwnedTab({ id: 9, groupId: 10 }, 5, 10), true);
    assert.equal(sw.isOwnedTab({ id: 99, groupId: -1 }, 5, 10), false);
  });
});
