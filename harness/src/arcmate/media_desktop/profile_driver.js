#!/usr/bin/env node
'use strict';
// ArcMate persistent browser session (item 75). One Playwright persistent context per profile directory, so cookies,
// logins and local storage survive across turns and restarts. JSON lines over stdio:
//   in : {"id": 1, "action": "navigate", ...}   out: {"id": 1, "ok": true, ...} | {"id": 1, "ok": false, "error": "..."}
const fs = require('fs');
const path = require('path');
const readline = require('readline');

function loadPlaywright() {
  const dirs = (process.env.NODE_PATH || '').split(path.delimiter).filter(Boolean);
  dirs.push('/usr/local/lib/node_modules');
  if (process.env.HOME) dirs.push(path.join(process.env.HOME, 'node_modules'));
  for (const mod of ['playwright', 'playwright-core']) {
    try { return require(mod); } catch (_) {}
    for (const d of dirs) { const p = path.join(d, mod); if (fs.existsSync(p)) { try { return require(p); } catch (_) {} } }
  }
  throw new Error('Playwright module not found');
}

const USER_DATA = process.env.ARCMATE_PROFILE_DIR;
const DOWNLOADS = process.env.ARCMATE_DOWNLOADS;
const HEADLESS = process.env.ARCMATE_HEADED !== '1';
let ctx = null;
let page = null;

async function ensure() {
  if (ctx) return;
  const pw = loadPlaywright();
  fs.mkdirSync(USER_DATA, { recursive: true });
  fs.mkdirSync(DOWNLOADS, { recursive: true });
  ctx = await pw.chromium.launchPersistentContext(USER_DATA, {
    headless: HEADLESS, acceptDownloads: true, downloadsPath: DOWNLOADS, viewport: { width: 1280, height: 800 },
    args: ['--no-first-run', '--no-default-browser-check'],
  });
  ctx.on('close', () => { ctx = null; page = null; });
  page = ctx.pages()[0] || await ctx.newPage();
}

function snapshotFn(maxText) {
  const els = [];
  let n = 0;
  const sel = 'a[href],button,input,textarea,select,[role=button],[role=link],[role=checkbox],[contenteditable=true]';
  for (const el of document.querySelectorAll(sel)) {
    const r = el.getBoundingClientRect();
    if ((r.width === 0 || r.height === 0) && el.type !== 'file') continue;
    if (!el.dataset.arcref) el.dataset.arcref = 'r' + (++n) + '_' + Math.random().toString(36).slice(2, 5);
    els.push({ ref: el.dataset.arcref, tag: el.tagName.toLowerCase(), type: el.type || '', autocomplete: el.autocomplete || '',
      name: (el.getAttribute('aria-label') || el.innerText || el.value || el.placeholder || el.name || el.id || '').trim().slice(0, 80) });
    if (els.length >= 150) break;
  }
  return { url: location.href, title: document.title, text: (document.body ? document.body.innerText : '').slice(0, maxText), elements: els };
}

async function snap(max) {
  const s = await page.evaluate(snapshotFn, max || 4000);
  s.frames = page.frames().map((f) => f.url()).filter((u) => u && u !== 'about:blank');
  return s;
}

const loc = (r) => r.ref ? page.locator(`[data-arcref="${r.ref}"]`) : r.selector ? page.locator(r.selector) : page.getByText(r.text_match, { exact: false });

async function handle(r) {
  const t = r.timeout_ms || 20000;
  if (r.action === 'quit') { if (ctx) await ctx.close(); return { closed: true }; }
  await ensure();
  switch (r.action) {
    case 'open': case 'navigate':
      await page.goto(r.url, { waitUntil: 'domcontentloaded', timeout: t });
      try { await page.waitForLoadState('networkidle', { timeout: 3000 }); } catch (_) {}
      return snap(r.max_text);
    case 'snapshot': return snap(r.max_text);
    case 'click': await loc(r).first().click({ timeout: t }); await page.waitForTimeout(500); return snap(r.max_text);
    case 'type':
      await loc(r).first().fill(r.text || '', { timeout: t });
      if (r.submit) await loc(r).first().press('Enter');
      await page.waitForTimeout(400);
      return snap(r.max_text);
    case 'upload':
      await loc(r).first().setInputFiles(r.files, { timeout: t });
      await page.waitForTimeout(300);
      return snap(r.max_text);
    case 'download': {
      const [dl] = await Promise.all([page.waitForEvent('download', { timeout: t }), r.url ? page.evaluate((u) => { const a = document.createElement('a'); a.href = u; a.download = ''; document.body.appendChild(a); a.click(); }, r.url) : loc(r).first().click()]);
      const name = dl.suggestedFilename() || 'download.bin';
      const dest = path.join(DOWNLOADS, name);
      await dl.saveAs(dest);
      return { file: dest, bytes: fs.statSync(dest).size };
    }
    case 'scroll': await page.mouse.wheel(0, r.dy || 600); await page.waitForTimeout(300); return snap(r.max_text);
    case 'back': await page.goBack({ timeout: t }); return snap(r.max_text);
    case 'screenshot': return { png_b64: (await page.screenshot({ fullPage: !!r.full_page })).toString('base64') };
    case 'cookies': {
      const cs = await ctx.cookies();
      const by = {};
      for (const c of cs) by[c.domain] = (by[c.domain] || 0) + 1;
      return { count: cs.length, domains: by };
    }
    case 'tabs': return { tabs: ctx.pages().map((p, i) => ({ i, url: p.url(), current: p === page })) };
    case 'switch_tab': page = ctx.pages()[r.index || 0] || page; await page.bringToFront(); return snap(r.max_text);
    case 'new_tab': page = await ctx.newPage(); if (r.url) await page.goto(r.url, { timeout: t }); return snap(r.max_text);
    case 'solve_checkbox': {
      // one attempt at a plain checkbox challenge (reCAPTCHA anchor / Turnstile / hCaptcha checkbox)
      for (const f of page.frames()) {
        const u = f.url();
        let target = null;
        if (u.includes('recaptcha') && u.includes('anchor')) target = f.locator('#recaptcha-anchor');
        else if (u.includes('challenges.cloudflare.com')) target = f.locator('input[type=checkbox], label');
        else if (u.includes('hcaptcha.com') && !u.includes('challenge')) target = f.locator('#checkbox');
        if (target) { try { await target.first().click({ timeout: 5000 }); await page.waitForTimeout(2500); return { clicked: u, ...(await snap(r.max_text)) }; } catch (e) { return { error_click: String(e.message || e), ...(await snap(r.max_text)) }; } }
      }
      return { clicked: null, ...(await snap(r.max_text)) };
    }
    default: throw new Error('unknown action ' + r.action);
  }
}

const rl = readline.createInterface({ input: process.stdin });
let chain = Promise.resolve();
rl.on('line', (line) => {
  chain = chain.then(async () => {
    let r; try { r = JSON.parse(line); } catch (_) { return; }
    let out;
    try { out = { id: r.id, ok: true, ...(await handle(r)) }; } catch (e) { out = { id: r.id, ok: false, error: String(e && e.message || e).split('\n')[0] }; }
    process.stdout.write(JSON.stringify(out) + '\n');
    if (r.action === 'quit') process.exit(0);
  });
});
rl.on('close', async () => { try { if (ctx) await ctx.close(); } catch (_) {} process.exit(0); });
