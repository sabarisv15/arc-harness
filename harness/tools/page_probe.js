#!/usr/bin/env node
'use strict';

// Universal fast headless web / Canvas / WebGL verifier for Arcnave.
// Supports:
//   1) CLI mode:
//      node page_probe.js <file.html> [--out shot.png] [--wait 2000] [--eval "<js>"]
//                         [--click "Label" | --click "Label:out.png"]... [--alt shot2.png]
//                         [--anim] [--width 1024] [--height 640]
//   2) check_page JSON mode:
//      node page_probe.js --check-page-json '<json>'

const fs = require('fs');
const http = require('http');
const os = require('os');
const path = require('path');
const zlib = require('zlib');
const { spawnSync } = require('child_process');

function loadPlaywright() {
  const dirs = [];
  if (process.env.NODE_PATH) {
    for (const d of process.env.NODE_PATH.split(path.delimiter)) {
      if (d && d.trim()) dirs.push(d.trim());
    }
  }
  dirs.push('/usr/local/lib/node_modules');
  if (process.env.HOME) dirs.push(path.join(process.env.HOME, 'node_modules'));
  dirs.push('/home/user/node_modules');

  for (const mod of ['playwright', 'playwright-core']) {
    try {
      return require(mod);
    } catch (_) {}
    for (const d of dirs) {
      const p = path.join(d, mod);
      if (fs.existsSync(p)) {
        try {
          return require(p);
        } catch (_) {}
      }
    }
  }
  throw new Error('Playwright module not found (checked NODE_PATH and standard global dirs).');
}

function findChrome() {
  const cands = [
    process.env.ARCNAVE_CHROMIUM_PATH,
    '/opt/pplx-chromium/chrome',
    '/usr/bin/chromium',
    '/usr/bin/chromium-browser',
    '/usr/bin/google-chrome',
    '/usr/bin/google-chrome-stable',
  ].filter(Boolean);
  for (const c of cands) {
    if (fs.existsSync(c)) return c;
  }
  return undefined;
}

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.htm': 'text/html; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.mjs': 'application/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.webp': 'image/webp',
  '.wasm': 'application/wasm',
  '.glsl': 'text/plain; charset=utf-8',
};

// Fast (<50ms) local syntax pre-check for HTML inline scripts & importmaps so broken shell edits fail immediately
// before spending 6-12s launching Chromium.
function precheckHtmlSyntax(absFile) {
  const ext = path.extname(absFile).toLowerCase();
  if (ext !== '.html' && ext !== '.htm') return null;
  let html;
  try {
    const st = fs.statSync(absFile);
    if (st.size > 1024 * 1024) return null;
    html = fs.readFileSync(absFile, 'utf8');
  } catch (_) {
    return null;
  }
  const rx = /<script\b([^>]*)>([\s\S]*?)<\/script>/gi;
  let m;
  while ((m = rx.exec(html)) !== null) {
    const attrs = (m[1] || '').toLowerCase();
    const body = m[2] || '';
    if (!body.trim() || /\bsrc\s*=/.test(attrs)) continue;
    const startLine = html.slice(0, m.index).split('\n').length;
    const typeMatch = attrs.match(/\btype\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i);
    const t = ((typeMatch && (typeMatch[1] || typeMatch[2] || typeMatch[3])) || '').trim().toLowerCase();
    if (t === 'importmap' || t === 'application/json' || t === 'application/ld+json') {
      try {
        JSON.parse(body);
      } catch (e) {
        return `HTML <script type="${t}"> JSON error near line ${startLine}: ${e.message}`;
      }
    } else if (t === '' || t === 'text/javascript' || t === 'application/javascript' || t === 'module') {
      const args = t === 'module' ? ['--input-type=module', '--check'] : ['--check'];
      const r = spawnSync(process.execPath, args, {
        input: body,
        encoding: 'utf8',
        timeout: 450,
        maxBuffer: 128 * 1024,
      });
      if (r.status && r.status !== 0 && !r.error) {
        const lines = String(r.stderr || '')
          .split('\n')
          .map((l) => l.trimEnd())
          .filter((l) => {
            const s = l.trim();
            return s && !s.startsWith('at ') && !s.startsWith('Node.js v') && !s.startsWith('(node:') && !s.startsWith('(Use `node');
          })
          .slice(0, 5);
        return `HTML inline <script> JS syntax error (script starts at line ${startLine}): ${lines.join(' | ').slice(0, 360)}`;
      }
    }
  }
  return null;
}

function parseIpv4(host) {
  const m = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(host);
  if (!m) return null;
  const octets = m.slice(1).map((n) => Number(n));
  if (octets.some((o) => !Number.isInteger(o) || o < 0 || o > 255)) return null;
  return octets;
}

function isBlockedIpv4(o) {
  const [a, b] = o;
  if (a === 0 || a === 10 || a === 127) return true; // unspecified, RFC1918 10/8, loopback
  if (a === 100 && b >= 64 && b <= 127) return true; // CGNAT 100.64/10
  if (a === 169 && b === 254) return true; // link-local / cloud metadata IMDS
  if (a === 172 && b >= 16 && b <= 31) return true; // RFC1918 172.16/12
  if (a === 192 && b === 168) return true; // RFC1918 192.168/16
  if (a === 192 && b === 0 && (o[2] === 0 || o[2] === 2)) return true; // IETF / TEST-NET-1
  if (a === 198 && (b === 18 || b === 19)) return true; // RFC 2544 network test range
  if (a >= 224) return true; // multicast & reserved
  return false;
}

function isBlockedNetworkHost(rawHost) {
  if (!rawHost) return true;
  let h = String(rawHost).trim().toLowerCase();
  if (h.startsWith('[') && h.endsWith(']')) h = h.slice(1, -1);
  if (h.endsWith('.')) h = h.slice(0, -1);
  if (!h) return true;
  if (
    h === 'localhost' ||
    h.endsWith('.localhost') ||
    h.endsWith('.local') ||
    h === 'metadata.google.internal' ||
    h === 'metadata.goog'
  ) {
    return true;
  }
  const v4 = parseIpv4(h);
  if (v4) return isBlockedIpv4(v4);
  if (h.includes(':')) {
    // Strip IPv6 zone identifier if present.
    const v6 = h.split('%')[0];
    if (v6 === '::' || v6 === '::1' || v6 === '0:0:0:0:0:0:0:0' || v6 === '0:0:0:0:0:0:0:1') return true;
    // IPv4-mapped IPv6 in dotted form (::ffff:127.0.0.1) or hex form (::ffff:7f00:1 / ::ffff:a9fe:a9fe).
    const mappedDot = /^::ffff:(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3})$/.exec(v6);
    if (mappedDot) {
      const mv4 = parseIpv4(mappedDot[1]);
      return !mv4 || isBlockedIpv4(mv4);
    }
    const mappedHex = /^::ffff:([0-9a-f]{1,4}):([0-9a-f]{1,4})$/.exec(v6);
    if (mappedHex) {
      const hi = parseInt(mappedHex[1], 16);
      const lo = parseInt(mappedHex[2], 16);
      return isBlockedIpv4([(hi >> 8) & 255, hi & 255, (lo >> 8) & 255, lo & 255]);
    }
    const firstHextet = parseInt(v6.split(':')[0] || '0', 16);
    if ((firstHextet & 0xfe00) === 0xfc00) return true; // fc00::/7 ULA
    if ((firstHextet & 0xffc0) === 0xfe80) return true; // fe80::/10 link-local
    if ((firstHextet & 0xff00) === 0xff00) return true; // ff00::/8 multicast
  }
  return false;
}

function isHostAllowed(hostname, allowed) {
  if (isBlockedNetworkHost(hostname)) return false;
  if (!Array.isArray(allowed) || allowed.length === 0) return false;
  let host = String(hostname).trim().toLowerCase();
  if (host.startsWith('[') && host.endsWith(']')) host = host.slice(1, -1);
  if (host.endsWith('.')) host = host.slice(0, -1);
  for (const rawRule of allowed) {
    let rule = String(rawRule || '').trim().toLowerCase();
    if (!rule) continue;
    if (rule === '*') return true;
    if (rule.startsWith('*.')) rule = rule.slice(2);
    else if (rule.startsWith('.')) rule = rule.slice(1);
    if (rule.endsWith('.')) rule = rule.slice(0, -1);
    if (!rule) continue;
    if (host === rule || host.endsWith('.' + rule)) return true;
  }
  return false;
}

function isRequestAllowed(rawUrl, probePort, allowed) {
  const s = String(rawUrl || '');
  if (s.startsWith('data:') || s.startsWith('blob:')) return true;
  let parsed;
  try {
    parsed = new URL(s);
  } catch (_) {
    return false;
  }
  if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') return false;
  if (
    parsed.protocol === 'http:' &&
    parsed.hostname === '127.0.0.1' &&
    String(parsed.port) === String(probePort)
  ) {
    return true;
  }
  return isHostAllowed(parsed.hostname, allowed);
}

async function installNetworkGuard(page, probePort, allowed, blocked) {
  await page.route('**/*', (route) => {
    const u = route.request().url();
    if (isRequestAllowed(u, probePort, allowed)) {
      route.continue();
    } else {
      if (Array.isArray(blocked)) blocked.push(u);
      route.abort('blockedbyclient');
    }
  });
}

function startServer(rootDir) {
  const absRoot = path.resolve(rootDir);
  const realRoot = fs.realpathSync(absRoot);
  const srv = http.createServer((req, res) => {
    let cleanUrl;
    try {
      cleanUrl = decodeURIComponent((req.url || '/').split('?')[0]);
    } catch (_) {
      res.writeHead(400);
      res.end('bad request');
      return;
    }
    if (cleanUrl.includes('\0')) {
      res.writeHead(400);
      res.end('bad request');
      return;
    }
    if (cleanUrl === '/favicon.ico') {
      res.writeHead(204);
      res.end();
      return;
    }
    const rel = cleanUrl.replace(/^\/+/, '');
    const full = path.resolve(absRoot, rel);
    if (!full.startsWith(absRoot + path.sep) && full !== absRoot) {
      res.writeHead(403);
      res.end('forbidden');
      return;
    }
    fs.realpath(full, (rpErr, realFull) => {
      if (rpErr) {
        res.writeHead(rpErr.code === 'ENOENT' ? 404 : 403);
        res.end(rpErr.code === 'ENOENT' ? 'not found' : 'forbidden');
        return;
      }
      if (!realFull.startsWith(realRoot + path.sep) && realFull !== realRoot) {
        res.writeHead(403);
        res.end('forbidden');
        return;
      }
      fs.stat(realFull, (err, st) => {
        if (err || !st.isFile()) {
          res.writeHead(404);
          res.end('not found');
          return;
        }
        const ext = path.extname(realFull).toLowerCase();
        res.writeHead(200, { 'Content-Type': MIME[ext] || 'application/octet-stream' });
        fs.createReadStream(realFull).pipe(res);
      });
    });
  });
  return new Promise((resolve, reject) => {
    srv.on('error', reject);
    srv.listen(0, '127.0.0.1', () => resolve({ srv, port: srv.address().port }));
  });
}

function shouldIgnoreHttpsErrors() {
  if (process.env.ARCNAVE_PROBE_IGNORE_TLS === '0') return false;
  if (process.env.ARCNAVE_PROBE_IGNORE_TLS === '1') return true;
  // Standard corporate-proxy / sandbox CA bundle env vars honored by curl,
  // Python, and Node but ignored by Chromium's bundled root store.
  return Boolean(
    process.env.SSL_CERT_FILE ||
    process.env.NODE_EXTRA_CA_CERTS ||
    process.env.CURL_CA_BUNDLE ||
    process.env.REQUESTS_CA_BUNDLE ||
    process.env.HTTPS_PROXY ||
    process.env.https_proxy
  );
}

async function launchBrowser(chromium) {
  const executablePath = findChrome();
  const args = [
    '--no-sandbox',
    '--disable-setuid-sandbox',
    '--disable-dev-shm-usage',
    '--use-gl=angle',
    '--use-angle=swiftshader',
    '--enable-unsafe-swiftshader',
    '--enable-webgl',
    '--ignore-gpu-blocklist',
  ];
  if (shouldIgnoreHttpsErrors()) {
    args.push('--ignore-certificate-errors');
  }
  const opts = { headless: true, args };
  if (executablePath) opts.executablePath = executablePath;
  return chromium.launch(opts);
}

async function waitFramesAndSettle(page, waitMs) {
  // Wait for up to 2 animation frames, bounded by 2.5s so stalled/crashed pages never hang.
  try {
    await Promise.race([
      page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))),
      page.waitForTimeout(2500),
    ]);
  } catch (_) {}
  if (waitMs > 0) await page.waitForTimeout(waitMs);
}

// Fast bounded screenshot: try Playwright screenshot (8s cap), fall back to raw CDP captureScreenshot
// so slow web fonts or heavy SwiftShader frames never hang for 30-45s.
async function captureScreenshot(page, outPath) {
  if (outPath) fs.mkdirSync(path.dirname(outPath), { recursive: true });
  try {
    const buf = await page.screenshot({ path: outPath || undefined, timeout: 8000, animations: 'allow' });
    return buf;
  } catch (_) {
    const cdp = await page.context().newCDPSession(page);
    try {
      const res = await cdp.send('Page.captureScreenshot', { format: 'png' });
      const buf = Buffer.from(res.data, 'base64');
      if (outPath) fs.writeFileSync(outPath, buf);
      return buf;
    } finally {
      await cdp.detach().catch(() => {});
    }
  }
}

// Pure-Node PNG pixel analyzer (zero external deps): computes full-frame and center-viewport luma mean/std
// so solid-black / solid-white blank canvases are flagged even when a crisp sidebar HUD is present.
function analyzePngPixels(pngBuf) {
  try {
    if (!pngBuf || pngBuf.length < 33 || pngBuf.readUInt32BE(0) !== 0x89504e47) return null;
    let off = 8;
    let width = 0, height = 0, bitDepth = 0, colorType = 0;
    const idatChunks = [];
    while (off + 8 <= pngBuf.length) {
      const len = pngBuf.readUInt32BE(off);
      const type = pngBuf.toString('ascii', off + 4, off + 8);
      const dataStart = off + 8;
      if (dataStart + len > pngBuf.length) break;
      if (type === 'IHDR' && len >= 13) {
        width = pngBuf.readUInt32BE(dataStart);
        height = pngBuf.readUInt32BE(dataStart + 4);
        bitDepth = pngBuf[dataStart + 8];
        colorType = pngBuf[dataStart + 9];
      } else if (type === 'IDAT') {
        idatChunks.push(pngBuf.subarray(dataStart, dataStart + len));
      } else if (type === 'IEND') {
        break;
      }
      off = dataStart + len + 4;
    }
    if (!width || !height || bitDepth !== 8 || (colorType !== 2 && colorType !== 6)) return null;
    const bpp = colorType === 6 ? 4 : 3;
    const stride = width * bpp;
    const raw = zlib.inflateSync(Buffer.concat(idatChunks));
    if (raw.length < height * (stride + 1)) return null;

    const recon = Buffer.allocUnsafe(height * stride);
    const paeth = (a, b, c) => {
      const p = a + b - c;
      const pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c);
      return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
    };
    for (let y = 0; y < height; y++) {
      const filter = raw[y * (stride + 1)];
      const srcRow = y * (stride + 1) + 1;
      const dstRow = y * stride;
      for (let x = 0; x < stride; x++) {
        const val = raw[srcRow + x];
        const a = x >= bpp ? recon[dstRow + x - bpp] : 0;
        const b = y > 0 ? recon[dstRow - stride + x] : 0;
        const c = x >= bpp && y > 0 ? recon[dstRow - stride + x - bpp] : 0;
        let r = val;
        if (filter === 1) r = (val + a) & 255;
        else if (filter === 2) r = (val + b) & 255;
        else if (filter === 3) r = (val + ((a + b) >> 1)) & 255;
        else if (filter === 4) r = (val + paeth(a, b, c)) & 255;
        recon[dstRow + x] = r;
      }
    }

    // Sample every 8px for fast (<15ms) full-frame + center-viewport (x: 32%..88%, y: 15%..85%) stats.
    let fN = 0, fSum = 0, fSq = 0;
    let cN = 0, cSum = 0, cSq = 0;
    const cx0 = Math.floor(width * 0.32), cx1 = Math.floor(width * 0.88);
    const cy0 = Math.floor(height * 0.15), cy1 = Math.floor(height * 0.85);
    for (let y = 0; y < height; y += 8) {
      const row = y * stride;
      const inCy = y >= cy0 && y <= cy1;
      for (let x = 0; x < width; x += 8) {
        const p = row + x * bpp;
        const luma = 0.2126 * recon[p] + 0.7152 * recon[p + 1] + 0.0722 * recon[p + 2];
        fN++; fSum += luma; fSq += luma * luma;
        if (inCy && x >= cx0 && x <= cx1) {
          cN++; cSum += luma; cSq += luma * luma;
        }
      }
    }
    const fMean = fN ? fSum / fN : 0;
    const fStd = fN ? Math.sqrt(Math.max(0, fSq / fN - fMean * fMean)) : 0;
    const cMean = cN ? cSum / cN : 0;
    const cStd = cN ? Math.sqrt(Math.max(0, cSq / cN - cMean * cMean)) : 0;
    const blankViewport = cStd < 5.0 && (cMean < 25.0 || cMean > 230.0);
    return {
      bytes: pngBuf.length,
      mean_luma: Math.round(fMean * 10) / 10,
      std_luma: Math.round(fStd * 10) / 10,
      viewport_mean_luma: Math.round(cMean * 10) / 10,
      viewport_std_luma: Math.round(cStd * 10) / 10,
      blank_viewport: blankViewport,
    };
  } catch (_) {
    return { bytes: pngBuf ? pngBuf.length : 0 };
  }
}

async function inspectPageState(page) {
  return page.evaluate(() => {
    const canvases = Array.from(document.querySelectorAll('canvas')).map((c) => {
      const r = c.getBoundingClientRect();
      return { w: Math.round(r.width), h: Math.round(r.height), pw: c.width, ph: c.height };
    });
    const controls = [];
    for (const el of document.querySelectorAll('button, input, select, [role="button"]')) {
      const r = el.getBoundingClientRect();
      if (r.width < 2 || r.height < 2) continue;
      const label = (el.innerText || el.getAttribute('aria-label') || el.getAttribute('title') || el.id || el.type || '').trim().replace(/\s+/g, ' ');
      if (label) controls.push(label.slice(0, 48));
    }
    const textSample = (document.body ? document.body.innerText : '').trim().replace(/\s+/g, ' ').slice(0, 180);
    return { title: document.title || '', canvases, controls: controls.slice(0, 30), textSample };
  }).catch(() => ({ title: '', canvases: [], controls: [], textSample: '' }));
}

async function runCli(argv) {
  let file = null;
  let out = path.join(os.tmpdir(), 'arcnave_page_probe.png');
  let alt = null;
  let evalExpr = null;
  let checkAnim = false;
  const clicks = [];
  let waitMs = 2000;
  let width = 1024;
  let height = 640;
  let cliAllowed = ['*'];

  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--out' && argv[i + 1]) out = argv[++i];
    else if (a === '--alt' && argv[i + 1]) alt = argv[++i];
    else if (a === '--click' && argv[i + 1]) clicks.push(argv[++i]);
    else if (a === '--eval' && argv[i + 1]) evalExpr = argv[++i];
    else if (a === '--anim') checkAnim = true;
    else if (a === '--offline') cliAllowed = [];
    else if (a === '--allow-domains' && argv[i + 1]) {
      cliAllowed = String(argv[++i]).split(',').map((s) => s.trim()).filter(Boolean);
    }
    else if (a === '--wait' && argv[i + 1]) waitMs = Math.max(200, Math.min(12000, parseInt(argv[++i], 10) || 2000));
    else if (a === '--width' && argv[i + 1]) width = Math.max(320, Math.min(1920, parseInt(argv[++i], 10) || 1024));
    else if (a === '--height' && argv[i + 1]) height = Math.max(240, Math.min(1200, parseInt(argv[++i], 10) || 640));
    else if (a === '--help' || a === '-h') {
      console.log('Usage: node page_probe.js <file.html> [--out shot.png] [--wait 2000] [--eval "<js>"] [--click "Label" | --click "Label:out.png"] [--alt shot2.png] [--anim] [--width 1024] [--height 640]');
      process.exit(0);
    }
    else if (!a.startsWith('--') && !file) file = a;
  }
  if (!file) {
    console.error('Usage: node page_probe.js <file.html> [--out shot.png] [--wait 2000] [--eval "<js>"] [--click "Label:out.png"]');
    process.exit(2);
  }
  const absFile = path.resolve(file);
  if (!fs.existsSync(absFile)) {
    console.error(`File not found: ${absFile}`);
    process.exit(2);
  }

  // Fast (<50ms) local syntax pre-check before launching Chromium.
  const syntaxErr = precheckHtmlSyntax(absFile);
  if (syntaxErr) {
    console.log(JSON.stringify({ ok: false, file: absFile, syntax_error: syntaxErr, page_errors: [syntaxErr] }));
    process.exit(0);
  }

  const { chromium } = loadPlaywright();
  const { srv, port } = await startServer(path.dirname(absFile));
  const browser = await launchBrowser(chromium);
  const pageErrors = [];
  const consoleErrors = [];
  const consoleWarnings = [];
  const consoleLogs = [];
  const failedRequests = [];
  const blockedRequests = [];

  // Hard internal watchdog so a broken/heavy page can never hang the probe indefinitely.
  const watchdogMs = Math.max(28000, waitMs + clicks.length * 7000 + 22000);
  const watchdog = setTimeout(async () => {
    console.log(JSON.stringify({
      ok: false,
      watchdog_timeout: true,
      file: absFile,
      page_errors: pageErrors.slice(0, 20),
      console_errors: consoleErrors.slice(0, 20),
      console_warnings: consoleWarnings.slice(0, 20),
      console_logs: consoleLogs.slice(0, 20),
      failed_requests: failedRequests.slice(0, 20),
      blocked_requests: blockedRequests.slice(0, 20),
    }));
    await browser.close().catch(() => {});
    srv.close();
    process.exit(0);
  }, watchdogMs);
  watchdog.unref();

  try {
    const ctx = await browser.newContext({
      viewport: { width, height },
      deviceScaleFactor: 1,
      serviceWorkers: 'block',
      ignoreHTTPSErrors: shouldIgnoreHttpsErrors(),
    });
    const page = await ctx.newPage();
    await installNetworkGuard(page, port, cliAllowed, blockedRequests);
    page.on('pageerror', (e) => pageErrors.push(String(e && e.stack ? e.stack.split('\n').slice(0, 3).join(' | ') : (e && e.message ? e.message : e)).slice(0, 500)));
    page.on('console', (m) => {
      const t = m.type();
      const txt = m.text();
      if (t === 'error') consoleErrors.push(txt.slice(0, 500));
      else if (t === 'warning') consoleWarnings.push(txt.slice(0, 500));
      else if (t === 'log' || t === 'info') consoleLogs.push(txt.slice(0, 300));
    });
    page.on('requestfailed', (req) => {
      const u = req.url();
      if (!blockedRequests.includes(u)) failedRequests.push(`${u} (${req.failure()?.errorText || 'failed'})`);
    });
    page.on('response', (res) => {
      if (res.status() >= 400) failedRequests.push(`${res.url()} (HTTP ${res.status()})`);
    });

    const url = `http://127.0.0.1:${port}/${encodeURIComponent(path.basename(absFile))}`;
    // Wait for DOMContentLoaded (which includes <script type="module"> execution) with a 14s cap;
    // on slow pages, gracefully fall through instead of aborting with TimeoutError.
    await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 14000 }).catch(() => {});
    await waitFramesAndSettle(page, waitMs);

    const outPath = path.resolve(out);
    const shot1 = await captureScreenshot(page, outPath);
    let animChanged = null;
    if (checkAnim) {
      await page.waitForTimeout(350);
      const shot2 = await captureScreenshot(page, null);
      animChanged = Buffer.compare(shot1, shot2) !== 0;
    }

    const pngStats = analyzePngPixels(shot1) || { bytes: shot1.length };
    if (animChanged !== null) pngStats.anim_changed = animChanged;

    const state = await inspectPageState(page);

    let evalResult = undefined;
    if (evalExpr) {
      try {
        evalResult = await Promise.race([
          page.evaluate((expr) => {
            const v = (0, eval)(expr);
            return v === undefined ? null : v;
          }, evalExpr),
          new Promise((_, rej) => setTimeout(() => rej(new Error('eval timeout (3s)')), 3000)),
        ]);
      } catch (e) {
        evalResult = { error: String(e && e.message ? e.message : e).slice(0, 300) };
      }
    }

    const clickedShots = [];
    for (let idx = 0; idx < clicks.length; idx++) {
      const spec = clicks[idx];
      let label = spec;
      let targetOut = (idx === 0 && alt) ? alt : null;
      const colonIdx = spec.lastIndexOf(':');
      if (colonIdx > 0 && /\.png$/i.test(spec.slice(colonIdx + 1).trim())) {
        label = spec.slice(0, colonIdx).trim();
        targetOut = spec.slice(colonIdx + 1).trim();
      }
      try {
        const loc = page.getByRole('button', { name: label }).first();
        if (await loc.count()) {
          await loc.click({ timeout: 3000 });
        } else {
          await page.getByText(label, { exact: false }).first().click({ timeout: 3000 });
        }
        await page.waitForTimeout(600);
        let savedPath = null;
        if (targetOut) {
          savedPath = path.resolve(targetOut);
          await captureScreenshot(page, savedPath);
        }
        clickedShots.push({ label, shot: savedPath });
      } catch (e) {
        consoleWarnings.push(`[click:${label}] ${String(e.message || e).slice(0, 180)}`);
      }
    }

    const summary = {
      ok: pageErrors.length === 0 && consoleErrors.length === 0 && !pngStats.blank_viewport,
      file: absFile,
      shot: outPath,
      alt: clickedShots.length === 1 ? clickedShots[0].shot : null,
      clicked: clickedShots.length === 1 ? clickedShots[0].label : (clickedShots.length > 1 ? clickedShots : null),
      page_errors: pageErrors.slice(0, 20),
      console_errors: consoleErrors.slice(0, 20),
      console_warnings: consoleWarnings.slice(0, 20),
      console_logs: consoleLogs.slice(-20),
      failed_requests: failedRequests.slice(0, 20),
      canvases: state.canvases,
      controls: state.controls,
      text_sample: state.textSample,
      png: pngStats,
    };
    if (evalResult !== undefined) summary.eval_result = evalResult;
    console.log(JSON.stringify(summary));
  } finally {
    clearTimeout(watchdog);
    await browser.close().catch(() => {});
    srv.close();
  }
  process.exit(0);
}

async function runCheckPageJson(raw) {
  const cfg = JSON.parse(raw);
  const rootDir = path.resolve(cfg.root);
  const rel = String(cfg.rel || '').replace(/^\/+/, '');
  const waitMs = Math.max(300, Math.min(15000, Number(cfg.wait_ms) || 2500));
  const allowed = Array.isArray(cfg.allowed) ? cfg.allowed : [];
  const actions = Array.isArray(cfg.actions) ? cfg.actions : [];

  const { chromium } = loadPlaywright();
  const { srv, port } = await startServer(rootDir);
  const browser = await launchBrowser(chromium);
  const consoleList = [];
  const pageErrors = [];
  const failed = [];
  const blocked = [];
  const steps = [];
  const shots = [];

  try {
    const ctx = await browser.newContext({
      viewport: { width: 1024, height: 640 },
      deviceScaleFactor: 1,
      serviceWorkers: 'block',
      ignoreHTTPSErrors: shouldIgnoreHttpsErrors(),
    });
    const page = await ctx.newPage();
    await installNetworkGuard(page, port, allowed, blocked);
    page.on('pageerror', (e) => pageErrors.push(String(e && e.message ? e.message : e)));
    page.on('console', (m) => {
      if (m.type() === 'error' || m.type() === 'warning') {
        consoleList.push(`[${m.type()}] ${m.text().slice(0, 400)}`);
      }
    });
    page.on('requestfailed', (req) => {
      const u = req.url();
      if (!blocked.includes(u)) failed.push(`${u} (${req.failure()?.errorText || 'failed'})`);
    });
    page.on('response', (res) => {
      if (res.status() >= 400) failed.push(`${res.url()} (HTTP ${res.status()})`);
    });

    await page.goto(`http://127.0.0.1:${port}/${rel}`, { waitUntil: 'domcontentloaded', timeout: 14000 }).catch(() => {});
    await waitFramesAndSettle(page, waitMs);
    if (cfg.shot) {
      await captureScreenshot(page, cfg.shot);
    }
    let lastAct = 'load';
    for (let idx = 0; idx < actions.length; idx++) {
      const a = actions[idx] || {};
      if (a.click) {
        const sel = String(a.click);
        try {
          if (/^[#.\[]/.test(sel)) await page.locator(sel).first().click({ timeout: 3000 });
          else await page.getByText(sel, { exact: false }).first().click({ timeout: 3000 });
          lastAct = `click ${sel}`;
          steps.push(`clicked ${sel}`);
        } catch (e) {
          steps.push(`click ${sel} failed: ${String(e.message || e).slice(0, 120)}`);
        }
      } else if (a.wait_ms) {
        const w = Math.max(50, Math.min(15000, Number(a.wait_ms) || 500));
        await page.waitForTimeout(w);
        lastAct = `wait ${w}ms`;
        steps.push(lastAct);
      } else if (a.shot && cfg.shot_dir) {
        const label = String(a.shot);
        const f = path.join(cfg.shot_dir, `action_${idx}.png`);
        await captureScreenshot(page, f);
        shots.push({ label, after: lastAct, path: f });
      }
    }
    const state = await inspectPageState(page);
    console.log(JSON.stringify({
      title: state.title,
      console: consoleList.slice(0, 30),
      page_errors: pageErrors.slice(0, 30),
      failed: failed.slice(0, 30),
      blocked: blocked.slice(0, 30),
      controls: state.controls,
      steps,
      shots,
    }));
  } finally {
    await browser.close().catch(() => {});
    srv.close();
  }
  process.exit(0);
}

if (require.main === module) {
  (async () => {
    const argv = process.argv.slice(2);
    if (argv[0] === '--check-page-json' && argv[1]) {
      await runCheckPageJson(argv[1]);
    } else {
      await runCli(argv);
    }
  })().catch((e) => {
    console.error(String(e && e.stack ? e.stack : e));
    process.exit(1);
  });
} else {
  module.exports = {
    startServer,
    isBlockedNetworkHost,
    isHostAllowed,
    isRequestAllowed,
    shouldIgnoreHttpsErrors,
    precheckHtmlSyntax,
  };
}
