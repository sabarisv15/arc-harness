#!/usr/bin/env node
'use strict';
// Arcnave headless browser sidecar for the web_browser tool (harness/src/tools/browser.rs).
//
// One persistent Playwright Chromium, one browser context per chat session, JSON lines over stdio:
//   in : {"id": 1, "session": "s1", "action": "navigate", "url": "...", "timeout_ms": 20000, ...}
//   out: {"id": 1, "ok": true, "text": "...", "url": "...", "title": "...", "image_b64": "...", "file": "..."}
// The page model follows Microsoft's Playwright MCP (browser_snapshot): an accessibility snapshot in the
// `ariaSnapshot({mode: 'ai'})` format with refs like e12, acted on through the `aria-ref=e12` selector.
// Changes from Playwright MCP, for tokens: unnamed wrapper nodes are dropped, interactive elements are listed first,
// long text is cut, snapshots are paged, and after an action only the lines that changed are returned.

const fs = require('fs');
const path = require('path');
const dns = require('dns');
const net = require('net');
const readline = require('readline');

function loadPlaywright() {
  const dirs = (process.env.NODE_PATH || '').split(path.delimiter).filter(Boolean);
  dirs.push('/usr/local/lib/node_modules');
  if (process.env.HOME) dirs.push(path.join(process.env.HOME, 'node_modules'));
  for (const mod of ['playwright', 'playwright-core']) {
    try { return require(mod); } catch (_) {}
    for (const d of dirs) {
      const p = path.join(d, mod);
      if (fs.existsSync(p)) { try { return require(p); } catch (_) {} }
    }
  }
  throw new Error('Playwright module not found (checked NODE_PATH and standard global dirs)');
}

const SNAP_PAGE_CHARS = Number(process.env.ARCNAVE_BROWSER_SNAPSHOT_CHARS || 9000);
const TEXT_CUT = 160;
// Resource limits (web.browser_* in the harness config, sent with every request as req.limits). Production bug
// (2026-12-05, WebVoyager dev on arc-browser6): every task is a new chat, a chat's context lived 30 min after its last
// use, so 7+ renderers at 360-670 MB each (~3.7 GB) piled up and took the machine to 1.3 GB available. Playwright MCP
// closes its context when the client session ends; Chrome's own tab discarding frees background tabs under memory
// pressure. Here: the harness ends a chat's contexts when its run ends (action "end"), plus an idle TTL, an LRU cap on
// contexts, a cap on tabs per context and a memory guard on the whole Chromium process tree.
const LIM = { idleMs: 10 * 60 * 1000, maxContexts: 4, maxPages: 5, maxRssMb: 1536 };
function setLimits(l) {
  if (!l) return;
  if (l.idle_min > 0) LIM.idleMs = l.idle_min * 60 * 1000;
  if (l.max_contexts > 0) LIM.maxContexts = l.max_contexts;
  if (l.max_tabs > 0) LIM.maxPages = l.max_tabs;
  if (l.max_rss_mb >= 0) LIM.maxRssMb = l.max_rss_mb; // 0 = no guard
}
// a closed chat's cookies and storage (storageState, a few KB) and last URL, restored when it uses the browser again
const parked = new Map();
// why a chat's tabs were closed, told to it once on its next call
const lostNote = new Map();
const INTERACTIVE = new Set(['button', 'link', 'textbox', 'searchbox', 'combobox', 'checkbox', 'radio', 'switch',
  'slider', 'spinbutton', 'menuitem', 'menuitemcheckbox', 'menuitemradio', 'tab', 'option', 'listbox']);

let pw = null;
let browser = null;
const sessions = new Map(); // session -> {ctx, pages, cur, last: {url, lines}, allow, downloadDir, used}

// ------------------------------------------------------------------ network guard (SSRF)
// The Rust side checks the URL of every navigate; this guard covers what the page loads by itself (redirects,
// subresources, links clicked): http(s)/data/blob/about only, and no private, loopback, link-local or metadata
// address unless the user named that host (allow list sent with each request).
function privateV4(ip) {
  const o = ip.split('.').map(Number);
  if (o.length !== 4 || o.some((x) => !Number.isInteger(x) || x < 0 || x > 255)) return false;
  const [a, b] = o;
  return a === 0 || a === 10 || a === 127 || (a === 169 && b === 254) || (a === 172 && b >= 16 && b <= 31) ||
    (a === 192 && b === 168) || (a === 100 && b >= 64 && b <= 127) || a >= 224;
}
function privateIp(ip) {
  if (net.isIPv4(ip)) return privateV4(ip);
  const s = ip.toLowerCase();
  if (s.startsWith('::ffff:')) return privateIp(s.slice(7));
  return s === '::' || s === '::1' || s.startsWith('fc') || s.startsWith('fd') || s.startsWith('fe8') ||
    s.startsWith('fe9') || s.startsWith('fea') || s.startsWith('feb') || s.startsWith('ff');
}
const dnsCache = new Map();
function hostPrivate(host) {
  host = host.replace(/^\[|\]$/g, '').toLowerCase().replace(/\.$/, '');
  if (host === 'localhost' || host.endsWith('.localhost') || host.endsWith('.local') || host.endsWith('.internal') ||
      host === 'metadata.google.internal') return Promise.resolve(true);
  if (net.isIP(host)) return Promise.resolve(privateIp(host));
  const hit = dnsCache.get(host);
  if (hit && Date.now() - hit.t < 60000) return Promise.resolve(hit.v);
  return new Promise((res) => {
    dns.lookup(host, { all: true }, (err, addrs) => {
      const v = err ? false : (addrs || []).some((a) => privateIp(a.address));
      dnsCache.set(host, { v, t: Date.now() });
      res(v);
    });
  });
}
async function guard(route, sess) {
  let u;
  try { u = new URL(route.request().url()); } catch (_) { return route.abort('blockedbyclient'); }
  if (['data:', 'blob:', 'about:'].includes(u.protocol)) return route.continue();
  if (u.protocol !== 'http:' && u.protocol !== 'https:') return route.abort('blockedbyclient');
  const host = u.hostname.replace(/^\[|\]$/g, '').toLowerCase();
  if (sess.allow.has(host)) return route.continue();
  if (await hostPrivate(host)) {
    if (route.request().isNavigationRequest()) sess.blocked = host;
    return route.abort('blockedbyclient');
  }
  return route.continue();
}

// ------------------------------------------------------------------ browser and sessions
async function ensureBrowser() {
  if (browser && browser.isConnected()) return browser;
  pw = pw || loadPlaywright();
  const opts = { headless: true, args: ['--no-sandbox', '--disable-dev-shm-usage'] };
  if (process.env.ARCNAVE_CHROMIUM_PATH) opts.executablePath = process.env.ARCNAVE_CHROMIUM_PATH;
  browser = await pw.chromium.launch(opts);
  browser.on('disconnected', () => {
    browser = null;
    for (const k of sessions.keys()) if (!lostNote.has(k)) lostNote.set(k, 'the browser was restarted');
    sessions.clear();
  });
  return browser;
}

async function session(req) {
  let s = sessions.get(req.session);
  if (!s) {
    // LRU: past maxContexts the least recently used idle chat is closed (its cookies are kept)
    while (sessions.size >= LIM.maxContexts) {
      let lru = null;
      for (const [k, v] of sessions) if (!v.busy && (!lru || v.used < lru[1].used)) lru = [k, v];
      if (!lru) break;
      await closeSession(lru[0], `more than ${LIM.maxContexts} chats had the browser open`);
    }
    const b = await ensureBrowser();
    const saved = parked.get(req.session);
    const ctx = await b.newContext({ viewport: { width: 1280, height: 800 }, acceptDownloads: true,
      userAgent: undefined, locale: 'en-US', storageState: saved && saved.state ? saved.state : undefined });
    parked.delete(req.session);
    s = { ctx, pages: [], cur: 0, last: null, allow: new Set(), downloadDir: null, used: Date.now(), blocked: null,
      notes: [], busy: 0, lastUrl: saved ? saved.url : '' };
    await ctx.route('**/*', (route) => guard(route, s));
    ctx.on('page', (p) => {
      if (!s.pages.includes(p)) { if (s.pages.length) s.notes.push('a new tab opened'); s.pages.push(p); s.cur = s.pages.length - 1; }
      // tab cap: past maxPages the oldest other tab is closed
      while (s.pages.length > LIM.maxPages) {
        const old = s.pages.find((q) => q !== p);
        if (!old) break;
        s.pages.splice(s.pages.indexOf(old), 1);
        s.cur = s.pages.indexOf(p);
        s.notes.push(`the oldest tab was closed (at most ${LIM.maxPages} tabs)`);
        old.close().catch(() => {});
      }
      p.on('close', () => { const i = s.pages.indexOf(p); if (i >= 0) { s.pages.splice(i, 1); s.cur = Math.max(0, Math.min(s.cur, s.pages.length - 1)); } });
      p.on('download', (d) => saveDownload(s, d).catch(() => {}));
      p.on('dialog', (dlg) => { s.notes.push(`dialog "${dlg.message().slice(0, 200)}" accepted`); dlg.accept().catch(() => {}); });
    });
    sessions.set(req.session, s);
  }
  s.used = Date.now();
  for (const h of req.allow_hosts || []) s.allow.add(String(h).toLowerCase());
  if (req.download_dir) s.downloadDir = req.download_dir;
  if (!s.pages.length) await s.ctx.newPage();
  return s;
}
const page = (s) => s.pages[s.cur];

async function saveDownload(s, d) {
  const dir = s.downloadDir;
  if (!dir) { await d.cancel(); return null; }
  fs.mkdirSync(dir, { recursive: true });
  let name = path.basename(d.suggestedFilename() || 'download').replace(/[^\w.\- ()]+/g, '_').slice(0, 120) || 'download';
  let dest = path.join(dir, name);
  for (let i = 1; fs.existsSync(dest); i++) {
    const e = path.extname(name);
    dest = path.join(dir, `${path.basename(name, e)} (${i})${e}`);
  }
  await d.saveAs(dest);
  s.lastDownload = dest;
  s.notes.push(`downloaded ${path.basename(dest)}`);
  return dest;
}

// Close one chat's context, keeping its cookies and storage for when it comes back.
async function closeSession(key, reason) {
  const s = sessions.get(key);
  if (!s) return;
  sessions.delete(key);
  let state = null;
  try { state = await Promise.race([s.ctx.storageState(), new Promise((r) => setTimeout(() => r(null), 3000))]); } catch (e) { state = null; }
  const p = page(s);
  parked.set(key, { state, url: (p && p.url()) || s.lastUrl || '', at: Date.now() });
  while (parked.size > 64) parked.delete(parked.keys().next().value);
  if (reason) lostNote.set(key, reason);
  await s.ctx.close().catch(() => {});
}

// Memory of every process under this driver (Chromium, its renderers, GPU and utility processes; Playwright's Browser
// does not expose the pid), from /proc; 0 where there is no /proc. PSS (/proc/<pid>/smaps_rollup, Linux 4.14+)
// counts a page shared by N processes as 1/N each; summed RSS counts Chromium's shared pages once per process and
// read ~1.3 GB for one busy tab whose PSS was ~0.7 GB (measured 2026-12-05). RSS (statm) where smaps_rollup is missing.
function treeRssMb() {
  if (!browser || !fs.existsSync('/proc/self/statm')) return 0;
  const kids = new Map();
  for (const d of fs.readdirSync('/proc')) {
    if (!/^\d+$/.test(d)) continue;
    try {
      const st = fs.readFileSync(`/proc/${d}/stat`, 'utf8');
      const ppid = Number(st.slice(st.lastIndexOf(')') + 2).split(' ')[1]);
      if (!kids.has(ppid)) kids.set(ppid, []);
      kids.get(ppid).push(Number(d));
    } catch (e) { /* gone */ }
  }
  let pages = 0;
  const todo = [...(kids.get(process.pid) || [])];
  while (todo.length) {
    const pid = todo.pop();
    try {
      const m = /^Pss:\s+(\d+) kB/m.exec(fs.readFileSync(`/proc/${pid}/smaps_rollup`, 'utf8'));
      pages += m ? Number(m[1]) / 4 : Number(fs.readFileSync(`/proc/${pid}/statm`, 'utf8').split(' ')[1]) || 0;
    } catch (e) {
      try { pages += Number(fs.readFileSync(`/proc/${pid}/statm`, 'utf8').split(' ')[1]) || 0; } catch (e2) { /* gone */ }
    }
    for (const c of kids.get(pid) || []) todo.push(c);
  }
  return Math.round(pages * 4096 / 1048576);
}

let sweeping = false;
async function sweep() {
  if (sweeping) return;
  sweeping = true;
  try {
    const now = Date.now();
    for (const [k, s] of [...sessions]) {
      if (!s.busy && now - s.used > LIM.idleMs) await closeSession(k, `it was idle for ${Math.round(LIM.idleMs / 60000)} min`);
    }
    if (LIM.maxRssMb > 0 && browser && treeRssMb() > LIM.maxRssMb) {
      const why = `the browser used more than ${LIM.maxRssMb} MB`;
      const idle = [...sessions].filter(([, s]) => !s.busy).sort((a, b) => a[1].used - b[1].used);
      for (const [k] of idle) await closeSession(k, why);
      await new Promise((r) => setTimeout(r, 1500));
      if (browser && treeRssMb() > LIM.maxRssMb) {
        // still over with only busy chats left: restart Chromium (their calls fail and say so)
        for (const [k] of [...sessions]) await closeSession(k, why);
        const b = browser;
        browser = null;
        await b.close().catch(() => {});
      }
    }
  } finally { sweeping = false; }
}
setInterval(() => { sweep().catch(() => {}); }, 15000).unref();

function stats() {
  let pages = 0;
  for (const s of sessions.values()) pages += s.pages.length;
  return { contexts: sessions.size, pages, parked: parked.size, rss_mb: treeRssMb() }; // rss_mb: PSS, see treeRssMb
}

// ------------------------------------------------------------------ page helpers
async function settle(p, ms) {
  // network idle with a short cap: pages that poll forever must not stall every action
  await p.waitForLoadState('domcontentloaded', { timeout: ms }).catch(() => {});
  await p.waitForLoadState('networkidle', { timeout: Math.min(ms, 3000) }).catch(() => {});
}

// Run an action, then wait for what it set off: a navigation it started (a form post, an ASP.NET postback on a
// select) is followed to its load before the page is read. Bug from benchmark logs (2026-12-05, quotes.toscrape.com
// search.aspx): select returned during the postback, so the next refs were already stale.
async function acted(p, ms, fn) {
  let navReq = false, navDone = false;
  const onReq = (r) => { try { if (r.isNavigationRequest() && r.frame() === p.mainFrame()) navReq = true; } catch (_) {} };
  const onNav = (f) => { if (f === p.mainFrame()) navDone = true; };
  p.on('request', onReq);
  p.on('framenavigated', onNav);
  try {
    await fn();
    await p.waitForTimeout(150);
    if (navReq && !navDone) {
      await p.waitForEvent('framenavigated', { predicate: (f) => f === p.mainFrame(), timeout: ms }).catch(() => {});
    }
    if (navReq || navDone) await p.waitForLoadState('load', { timeout: ms }).catch(() => {});
    await settle(p, ms);
  } finally {
    p.off('request', onReq);
    p.off('framenavigated', onNav);
  }
}

// Cookie / consent banners: the common consent-manager buttons first, then a button whose whole label is an accept
// phrase inside an element that looks like a cookie or consent banner.
const CONSENT_SELECTORS = ['#onetrust-accept-btn-handler', '#didomi-notice-agree-button', '.fc-cta-consent',
  '#L2AGLb', 'button[aria-label="Accept all"]', '#truste-consent-button', '.cc-allow', '.cc-dismiss',
  '#CybotCookiebotDialogBodyLevelButtonLevelOptinAllowAll', '[data-testid="cookie-policy-manage-dialog-accept-button"]'];
async function dismissConsent(p) {
  for (const sel of CONSENT_SELECTORS) {
    const el = p.locator(sel).first();
    if (await el.isVisible({ timeout: 50 }).catch(() => false)) {
      if (await el.click({ timeout: 1500 }).then(() => true).catch(() => false)) return true;
    }
  }
  const clicked = await p.evaluate(() => {
    const rx = /^\s*(accept( all)?( cookies)?|allow( all)?( cookies)?|i agree|agree( and continue)?|got it|ok(ay)?|alle akzeptieren|tout accepter|aceptar( todo)?|accetta( tutto)?)\s*$/i;
    const boxes = [...document.querySelectorAll('[id*=cookie i],[class*=cookie i],[id*=consent i],[class*=consent i],[id*=gdpr i],[class*=gdpr i],[aria-label*=cookie i],[role=dialog]')];
    for (const box of boxes) {
      const r = box.getBoundingClientRect();
      if (!r.width || !r.height) continue;
      const txt = (box.innerText || '').toLowerCase();
      if (box.getAttribute('role') === 'dialog' && !/cookie|consent|privacy/.test(txt)) continue;
      for (const b of box.querySelectorAll('button,a,[role=button],input[type=button],input[type=submit]')) {
        const label = (b.innerText || b.value || b.getAttribute('aria-label') || '').trim();
        if (rx.test(label)) { b.click(); return true; }
      }
    }
    return false;
  }).catch(() => false);
  return clicked;
}

function cut(s, n) { return s.length > n ? s.slice(0, n - 1) + '…' : s; }

// ariaSnapshot (mode ai) -> compact lines: unnamed wrappers (generic/none/presentation without text) dropped and their
// children moved up, quoted names and text cut to TEXT_CUT, /url values kept short.
function compactSnapshot(raw) {
  const out = [];
  const stack = []; // indents of dropped wrappers
  for (const line of raw.split('\n')) {
    if (!line.trim()) continue;
    const ind = line.length - line.trimStart().length;
    while (stack.length && stack[stack.length - 1] >= ind) stack.pop();
    const body = line.trim();
    if (/^- (generic|none|presentation|group)( \[[^\]]*\])*:?$/.test(body)) { stack.push(ind); continue; }
    let t = body.replace(/"((?:[^"\\]|\\.)*)"/g, (m, g) => '"' + cut(g, TEXT_CUT) + '"');
    t = t.replace(/^(- text: )(.*)$/, (m, a, b) => a + cut(b, TEXT_CUT * 2));
    t = t.replace(/^(- \/url: )(.*)$/, (m, a, b) => a + cut(b, 120));
    t = t.replace(/ \[(cursor=pointer|active)\]/g, '');
    out.push(' '.repeat(Math.max(0, ind - 2 * stack.length)) + t);
  }
  return out;
}

function roleOf(line) { const m = /^\s*- ([a-z]+)/.exec(line); return m ? m[1] : ''; }

function formatSnapshot(lines, offset) {
  const inter = lines.filter((l) => INTERACTIVE.has(roleOf(l)) && /\[ref=(f\d+)?e\d+\]/.test(l));
  const body = lines.join('\n');
  // interactive elements first only when the page is paged: on a one-page snapshot they are already in context
  const head = inter.length && body.length > SNAP_PAGE_CHARS
    ? `Interactive elements (${inter.length}):\n` + inter.slice(0, 150).map((l) => l.trim().replace(/:$/, '')).join('\n') +
      (inter.length > 150 ? `\n… ${inter.length - 150} more in the page content below` : '') + '\n\n'
    : '';
  const start = Math.max(0, Math.min(offset || 0, body.length));
  const piece = body.slice(start, start + SNAP_PAGE_CHARS);
  const end = start + piece.length;
  let tail = '';
  if (end < body.length) tail = `\n[page content ${start}-${end} of ${body.length} characters; snapshot offset=${end} shows more]`;
  return (start === 0 ? head : '') + `Page content${start ? ` from character ${start}` : ''}:\n` + piece + tail;
}

// Lazy-loaded lists (product grids, feeds) render their items only once scrolled into view, so a read of a long
// page first scrolls through it once and back: Crawl4AI's documented `scan_full_page` option (CrawlerRunConfig,
// "auto-scroll to load lazy content"). Bug from benchmark logs (2026-12-05, WebVoyager ArXiv--25 on
// bonfire.com/store/arxiv-official): the snapshot showed 1 of 6 products and the run spent 25 tools on it.
async function scanFullPage(s, p) {
  const url = p.url();
  if (s.scanned === url) return;
  s.scanned = url;
  const start = Date.now();
  const y0 = await p.evaluate(() => window.scrollY).catch(() => 0);
  // from the top, in steps shorter than the viewport: cards that load as each one comes into view are skipped by a
  // jump (bonfire.com: after one 2100 px scroll only 2 of 6 products ever loaded)
  await p.evaluate(() => window.scrollTo(0, 0)).catch(() => {});
  await p.mouse.move(640, 400).catch(() => {});
  for (let i = 0; i < 20 && Date.now() - start < 7000; i++) {
    const end = await p.evaluate(() => window.scrollY + window.innerHeight >= document.documentElement.scrollHeight - 50).catch(() => true);
    if (end) break;
    await p.mouse.wheel(0, 600).catch(() => {});
    await p.waitForTimeout(250);
  }
  await settle(p, 2000);
  await p.evaluate((y) => window.scrollTo(0, y), y0).catch(() => {});
}

async function takeLines(p) {
  const raw = await p.ariaSnapshot({ mode: 'ai', timeout: 8000 });
  return compactSnapshot(raw);
}

function header(p, extra) {
  return p.title().catch(() => '').then((t) => `[${p.url()}${t ? ` | ${cut(t, 120)}` : ''}]${extra ? ' ' + extra : ''}`);
}

// After an action: what changed. A new URL or a big change gives the whole snapshot.
async function snapshotReply(s, mode, offset) {
  const p = page(s);
  const lines = await takeLines(p);
  const url = p.url();
  const notes = s.notes.splice(0).join('; ');
  const prev = s.last;
  s.last = { url, lines };
  let text;
  if (mode === 'diff' && prev && prev.url === url) {
    const norm = (l) => l.replace(/ \[ref=(f\d+)?e\d+\]/g, '');
    const before = new Map();
    for (const l of prev.lines) before.set(norm(l), (before.get(norm(l)) || 0) + 1);
    const added = [];
    for (const l of lines) {
      const k = norm(l);
      const n = before.get(k) || 0;
      if (n > 0) before.set(k, n - 1); else added.push(l);
    }
    const removed = [];
    for (const [k, n] of before) for (let i = 0; i < n; i++) removed.push(k);
    if (!added.length && !removed.length) {
      text = 'The page did not change (same URL, same elements).';
    } else if (added.length + removed.length > 0.6 * lines.length || added.length + removed.length > 400) {
      text = formatSnapshot(lines, 0);
    } else {
      text = `Changes since the last snapshot (+${added.length} -${removed.length} lines; call snapshot for the whole page):\n` +
        added.slice(0, 200).map((l) => '+ ' + l.trim()).join('\n') +
        (removed.length ? '\n' + removed.slice(0, 60).map((l) => '- ' + l.trim()).join('\n') : '') +
        (removed.length > 60 ? `\n- … ${removed.length - 60} more removed` : '');
    }
  } else {
    text = formatSnapshot(lines, offset);
  }
  if (!offset && text.startsWith('Page content') && !lines.some((l) => INTERACTIVE.has(roleOf(l)))) {
    // a page with nothing to act on (JSON, plain text, a form's echo) is read as text: the snapshot cuts long text
    const md = await extract(p, SNAP_PAGE_CHARS).catch(() => '');
    if (md.length > text.length) text = `Page text (no interactive elements):\n${md}`;
  }
  return `${await header(p, notes ? `(${notes})` : '')}\n${text}`;
}

async function locate(p, ref) {
  if (!/^(f\d+)?e\d+$/.test(String(ref || ''))) throw new Error(`ref must look like e12 (got ${JSON.stringify(ref)}); take a snapshot to get refs`);
  const loc = p.locator(`aria-ref=${ref}`);
  // a ref from an older page fails at once instead of after the whole action timeout
  if (!(await loc.count().catch(() => 0))) throw new Error(`ref ${ref} is not on the current page; take a snapshot to get current refs`);
  return loc;
}

// Readable markdown of the main content (Mozilla Readability's idea in a few lines: <main>/<article> or the
// biggest text block; headings, paragraphs, lists, links, tables).
async function extract(p, maxChars) {
  return p.evaluate((max) => {
    const pick = () => {
      const c = document.querySelector('main, article, [role=main]');
      if (c && (c.innerText || '').trim().length > 200) return c;
      let best = document.body, score = 0;
      for (const el of document.querySelectorAll('div, section')) {
        const t = (el.innerText || '').length;
        const links = [...el.querySelectorAll('a')].reduce((n, a) => n + (a.innerText || '').length, 0);
        const sc = t - 2 * links;
        if (sc > score && t < (document.body.innerText || '').length * 0.95) { score = sc; best = el; }
      }
      // a block that leaves out most of the page's headings is a side text (an about box next to a product grid)
      const heads = (el) => el.querySelectorAll('h1,h2,h3,h4,h5,h6').length;
      if (score > 500 && heads(document.body) >= 4 && heads(best) * 2 < heads(document.body)) return document.body;
      return score > 500 ? best : document.body;
    };
    const skip = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'SVG', 'NAV', 'FOOTER', 'IFRAME', 'TEMPLATE', 'FORM', 'BUTTON']);
    const out = [];
    const txt = (el) => (el.innerText || el.textContent || '').replace(/\s+/g, ' ').trim();
    const walk = (el) => {
      if (skip.has(el.tagName)) return;
      const st = getComputedStyle(el);
      if (st.display === 'none') return;
      // visibility is inherited but a child may set it back to visible (CSS 2.1 §11.2), as slider cards inside a
      // hidden track do: walk into a hidden container and keep its visible children. Bug from benchmark logs
      // (ArXiv--25 on build 11, bonfire.com: extract returned 163 characters while 6 product cards were shown).
      if (st.visibility === 'hidden') { for (const k of el.children) walk(k); return; }
      const tag = el.tagName;
      if (/^H[1-6]$/.test(tag)) { const t = txt(el); if (t) out.push('\n' + '#'.repeat(+tag[1]) + ' ' + t + '\n'); return; }
      if (tag === 'P' || tag === 'BLOCKQUOTE' || tag === 'PRE' || tag === 'DT' || tag === 'DD' || tag === 'FIGCAPTION') {
        let t = '';
        for (const n of el.childNodes) {
          if (n.nodeType === 3) t += n.textContent;
          else if (n.tagName === 'A' && n.href && txt(n)) t += `[${txt(n)}](${n.href})`;
          else if (n.nodeType === 1) t += n.innerText || '';
        }
        t = t.replace(/\s+/g, ' ').trim();
        if (t) out.push((tag === 'BLOCKQUOTE' ? '> ' : '') + t + '\n');
        return;
      }
      if (tag === 'LI') { const t = txt(el); if (t) out.push('- ' + t); return; }
      if (tag === 'TABLE') {
        const rows = [...el.querySelectorAll('tr')].slice(0, 200).map((r) => [...r.children].map((c) => txt(c).replace(/\|/g, '\\|')));
        if (rows.length) {
          const w = Math.max(...rows.map((r) => r.length));
          out.push('\n| ' + rows[0].join(' | ') + ' |\n|' + ' --- |'.repeat(w));
          for (const r of rows.slice(1)) out.push('| ' + r.join(' | ') + ' |');
          out.push('');
        }
        return;
      }
      if (tag === 'IMG') { const a = el.getAttribute('alt'); if (a) out.push(`![${a}]`); return; }
      const kids = [...el.children];
      if (!kids.length) { const t = txt(el); if (t && t.length > 2) out.push(t); return; }
      for (const k of kids) walk(k);
      // text sitting directly in a container next to elements
      for (const n of el.childNodes) if (n.nodeType === 3 && n.textContent.trim().length > 30) out.push(n.textContent.trim());
    };
    walk(pick());
    let md = out.join('\n').replace(/\n{3,}/g, '\n\n').trim();
    const total = md.length;
    if (md.length > max) md = md.slice(0, max) + `\n[extract cut at ${max} of ${total} characters; use snapshot with offset or wait_for/scroll for the rest]`;
    return md;
  }, maxChars);
}

// ------------------------------------------------------------------ actions
const ACTIONS = {
  async navigate(s, r) {
    const p = page(s);
    s.blocked = null;
    const resp = await p.goto(r.url, { waitUntil: 'domcontentloaded', timeout: r.timeout_ms }).catch((e) => { throw e; });
    await settle(p, r.timeout_ms);
    const banner = await dismissConsent(p);
    if (banner) { s.notes.push('cookie banner dismissed'); await settle(p, 3000); }
    const status = resp ? resp.status() : 0;
    if (status >= 400) s.notes.push(`HTTP ${status}`);
    return { text: await snapshotReply(s, 'full', 0) };
  },
  async snapshot(s, r) { if (!r.offset) await scanFullPage(s, page(s)); return { text: await snapshotReply(s, 'full', r.offset || 0) }; },
  async click(s, r) {
    const p = page(s);
    const el = await locate(p, r.ref);
    await acted(p, Math.min(r.timeout_ms, 15000), () => el.click({ timeout: r.timeout_ms }));
    return { text: await snapshotReply(s, 'diff') };
  },
  async type(s, r) {
    const p = page(s);
    const el = await locate(p, r.ref);
    await el.fill(String(r.text ?? ''), { timeout: r.timeout_ms });
    if (r.submit) await acted(p, Math.min(r.timeout_ms, 15000), () => el.press('Enter', { timeout: r.timeout_ms }));
    return { text: await snapshotReply(s, 'diff') };
  },
  async select(s, r) {
    const p = page(s);
    const el = await locate(p, r.ref);
    const v = String(r.value ?? '');
    await acted(p, Math.min(r.timeout_ms, 15000),
      () => el.selectOption({ label: v }, { timeout: 3000 }).catch(() => el.selectOption(v, { timeout: r.timeout_ms })));
    return { text: await snapshotReply(s, 'diff') };
  },
  // Playwright MCP's browser_fill_form: several fields in one call (text boxes filled, selects chosen by label,
  // checkboxes / radios set), then one diff. W1 of the 2026-12-05 runs took 9 calls for one form without it.
  async fill_form(s, r) {
    const p = page(s);
    const fields = Array.isArray(r.fields) ? r.fields.slice(0, 60) : [];
    if (!fields.length) throw new Error('fill_form needs fields: [{"ref": "e5", "value": "..."}, ...]');
    for (const f of fields) {
      const el = await locate(p, f && f.ref);
      const info = await el.evaluate((e) => ({ tag: e.tagName.toLowerCase(), type: (e.getAttribute('type') || '').toLowerCase(),
        role: (e.getAttribute('role') || '').toLowerCase() }));
      const v = f.value;
      await acted(p, Math.min(r.timeout_ms, 15000), async () => {
        if (info.tag === 'select' || info.role === 'combobox' && info.tag !== 'input') {
          await el.selectOption({ label: String(v) }, { timeout: 3000 }).catch(() => el.selectOption(String(v), { timeout: r.timeout_ms }));
        } else if (['checkbox', 'radio'].includes(info.type) || ['checkbox', 'radio', 'switch'].includes(info.role)) {
          const on = !(v === false || /^(false|no|off|0|unchecked)$/i.test(String(v)));
          await el.setChecked(on, { timeout: r.timeout_ms });
        } else {
          await el.fill(String(v ?? ''), { timeout: r.timeout_ms });
        }
      });
    }
    return { text: await snapshotReply(s, 'diff') };
  },
  async press(s, r) {
    const p = page(s);
    await acted(p, Math.min(r.timeout_ms, 15000), () => p.keyboard.press(String(r.key || 'Enter')));
    return { text: await snapshotReply(s, 'diff') };
  },
  async scroll(s, r) {
    const p = page(s);
    const dy = (r.direction === 'up' ? -1 : 1) * 700 * Math.max(1, Math.min(10, r.amount || 1));
    if (r.ref) await (await locate(p, r.ref)).scrollIntoViewIfNeeded({ timeout: r.timeout_ms });
    else {
      // the wheel scrolls what is under the mouse, so put it in the viewport first; infinite-scroll pages load on
      // the scroll event, so give their request a moment to start before waiting for the network
      await p.mouse.move(640, 400);
      await p.mouse.wheel(0, dy);
      await p.waitForTimeout(400);
    }
    await settle(p, 4000);
    return { text: await snapshotReply(s, 'diff') };
  },
  async back(s, r) {
    const p = page(s);
    await p.goBack({ waitUntil: 'domcontentloaded', timeout: r.timeout_ms });
    await settle(p, r.timeout_ms);
    return { text: await snapshotReply(s, 'full', 0) };
  },
  async tabs(s, r) {
    if (r.index !== undefined && r.index !== null) {
      const i = Number(r.index);
      if (!(i >= 0 && i < s.pages.length)) throw new Error(`no tab ${i}; there are ${s.pages.length}`);
      if (r.close) { await s.pages[i].close(); if (!s.pages.length) await s.ctx.newPage(); }
      else s.cur = i;
      s.last = null;
    }
    const list = await Promise.all(s.pages.map(async (p, i) => `${i === s.cur ? '*' : ' '} ${i}: ${cut(await p.title().catch(() => ''), 80)} ${p.url()}`));
    let text = `Tabs (* = current):\n${list.join('\n')}`;
    if (r.index !== undefined && r.index !== null && !r.close) text += '\n\n' + await snapshotReply(s, 'full', 0);
    return { text };
  },
  async wait_for(s, r) {
    const p = page(s);
    const t = String(r.text || '');
    if (!t) { await p.waitForTimeout(Math.min(r.timeout_ms, 10000)); }
    else await p.getByText(t, { exact: false }).first().waitFor({ state: 'visible', timeout: r.timeout_ms });
    return { text: await snapshotReply(s, 'diff') };
  },
  async extract(s, r) {
    const p = page(s);
    await scanFullPage(s, p);
    const md = await extract(p, r.max_chars || 20000);
    return { text: `${await header(p)}\n${md}` };
  },
  async screenshot(s, r) {
    const p = page(s);
    const buf = await p.screenshot({ type: 'jpeg', quality: 55, fullPage: false, timeout: r.timeout_ms });
    return { text: `${await header(p)} screenshot of the visible part (1280x800, JPEG)`, image_b64: buf.toString('base64') };
  },
  async download(s, r) {
    const p = page(s);
    if (!s.downloadDir) throw new Error('downloads are off for this chat');
    s.lastDownload = null;
    if (r.ref) {
      const el = await locate(p, r.ref);
      const [d] = await Promise.all([p.waitForEvent('download', { timeout: r.timeout_ms }), el.click({ timeout: r.timeout_ms })]);
      // the page-level handler saves it; wait for the file
      const t0 = Date.now();
      while (!s.lastDownload && Date.now() - t0 < r.timeout_ms) await new Promise((res) => setTimeout(res, 100));
      if (!s.lastDownload) await saveDownload(s, d);
    } else if (r.url) {
      const u = new URL(r.url, p.url());
      if (u.protocol !== 'http:' && u.protocol !== 'https:') throw new Error('download needs an http(s) URL');
      if (!s.allow.has(u.hostname.toLowerCase()) && await hostPrivate(u.hostname)) throw new Error(`${u.hostname} is a private or local address`);
      const resp = await s.ctx.request.get(u.href, { timeout: r.timeout_ms, maxRedirects: 5 });
      if (!resp.ok()) throw new Error(`HTTP ${resp.status()} for ${u.href}`);
      fs.mkdirSync(s.downloadDir, { recursive: true });
      const cd = resp.headers()['content-disposition'] || '';
      const m = /filename\*?=(?:UTF-8'')?"?([^";]+)"?/i.exec(cd);
      let name = (m ? decodeURIComponent(m[1]) : path.basename(u.pathname)) || 'download';
      name = name.replace(/[^\w.\- ()]+/g, '_').slice(0, 120) || 'download';
      let dest = path.join(s.downloadDir, name);
      for (let i = 1; fs.existsSync(dest); i++) { const e = path.extname(name); dest = path.join(s.downloadDir, `${path.basename(name, e)} (${i})${e}`); }
      fs.writeFileSync(dest, await resp.body());
      s.lastDownload = dest;
    } else throw new Error('download needs ref (a link or button that starts a download) or url');
    s.notes.splice(0);
    const size = fs.statSync(s.lastDownload).size;
    return { text: `Downloaded ${path.basename(s.lastDownload)} (${size} bytes)`, file: s.lastDownload };
  },
  async close(s) {
    sessions.forEach((v, k) => { if (v === s) sessions.delete(k); });
    await s.ctx.close().catch(() => {});
    return { text: 'Browser session closed.' };
  },
};

async function handle(req) {
  const action = String(req.action || '');
  setLimits(req.limits);
  if (action === 'ping') return { text: 'pong' };
  // harness-only actions (not in the model's enum): end a chat's contexts when its run ends, counts, a sweep now
  if (action === 'end') {
    const p = String(req.session || '');
    for (const k of [...sessions.keys()]) {
      if (k === p || k.startsWith(p + '-sub')) await closeSession(k, 'the previous message ended');
    }
    return { text: 'ended', ...stats() };
  }
  if (action === 'stats') return { text: 'stats', ...stats() };
  if (action === 'sweep') { await sweep(); return { text: 'swept', ...stats() }; }
  if (!ACTIONS[action]) throw new Error(`unknown action ${action}`);
  req.timeout_ms = Math.max(1000, Math.min(Number(req.timeout_ms) || 15000, 120000));
  const key = String(req.session || '');
  const s = await session(req);
  s.busy++;
  try {
    const r = await ACTIONS[action](s, req);
    const p = page(s);
    if (p) { r.url = p.url(); r.title = await p.title().catch(() => ''); }
    const why = lostNote.get(key);
    if (why) {
      lostNote.delete(key);
      if (action !== 'navigate' && action !== 'close') {
        r.text = `[note] this chat's browser tabs were closed because ${why}; cookies and logins were kept` +
          (s.lastUrl ? `. The last page was ${s.lastUrl}; navigate there again if you need it.` : '; navigate again.') + `\n${r.text}`;
      }
    }
    return r;
  } catch (e) {
    if (s.blocked) { const h = s.blocked; s.blocked = null; throw new Error(`${h} is a private or local address; the browser does not open it`); }
    throw e;
  } finally { s.busy--; }
}

function send(o) { process.stdout.write(JSON.stringify(o) + '\n'); }

const rl = readline.createInterface({ input: process.stdin });
let chain = Promise.resolve();
const perSession = new Map();
rl.on('line', (line) => {
  let req;
  try { req = JSON.parse(line); } catch (e) { send({ id: null, ok: false, error: 'bad json' }); return; }
  // actions of one session run in order; sessions run side by side
  const key = String(req.session || '');
  const prev = perSession.get(key) || Promise.resolve();
  const next = prev.then(() => handle(req)).then(
    (r) => send({ id: req.id, ok: true, ...r }),
    (e) => send({ id: req.id, ok: false, error: String((e && e.message) || e).split('\n')[0].slice(0, 400) }));
  perSession.set(key, next.catch(() => {}));
});
rl.on('close', async () => { await chain; if (browser) await browser.close().catch(() => {}); process.exit(0); });
send({ id: 0, ok: true, text: 'ready' });
