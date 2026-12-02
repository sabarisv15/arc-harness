// End-to-end test of apps/chrome-extension against the broker (browser.cjs), with Chrome in headless mode and a
// throwaway profile (never the user's own). Plain Node (no Electron window):
//   node test\chrome-extension.test.cjs <scratch folder> [path to chrome.exe]
// Chrome 137+ ignores --load-extension; the extension is loaded the way Puppeteer does it now: CDP over
// --remote-debugging-pipe with --enable-unsafe-extension-debugging, Extensions.loadUnpacked.
'use strict';
const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');
const { spawn } = require('node:child_process');
const { Broker, Settings } = require('../browser.cjs');
const { Workflows, SECRET } = require('../workflows.cjs');

const OUT = path.resolve(process.argv[2] || path.join(require('node:os').tmpdir(), 'arcnave-ext-test'));
const CHROME = process.argv[3] || (process.platform === 'win32'
  ? 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe'
  : '/usr/bin/google-chrome');
if (!fs.existsSync(CHROME)) {
  const { test } = require('node:test');
  test('chrome-extension.test.cjs (Chrome E2E — requires local Chrome binary)', { skip: `Chrome binary not found at ${CHROME}` }, () => {});
  return;
}
const EXT = path.resolve(__dirname, '..', '..', 'chrome-extension');
fs.mkdirSync(OUT, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const results = [];
const check = (name, ok, extra) => { results.push({ name, ok: !!ok }); console.log(JSON.stringify({ check: name, ok: !!ok, ...(extra !== undefined ? { info: extra } : {}) })); };

const PAGES = {
  '/form': `<!doctype html><title>Form page</title><h1>Test form</h1>
    <form action="/done" method="get"><label for="q">Query</label><input id="q" name="q" placeholder="type here">
    <button id="go" type="submit">Search now</button></form><p><a id="next" href="/page2">Next page</a></p><div style="height:3000px">tall</div>`,
  '/page2': '<!doctype html><title>Page two</title><main><article><h1>Second</h1><p>Article text for get_text.</p></article></main>',
  '/login': '<!doctype html><title>Sign in</title><input id="u"><input id="pw" type="password" autofocus><button>Sign in</button>',
  '/rec': `<!doctype html><title>Rec page</title><form id="f" onsubmit="event.preventDefault(); document.title = 'Submitted'">
    <label for="q">Query</label><input id="q" name="q"> <label for="pw">Password</label><input id="pw" type="password" name="password">
    <button id="go" type="submit">Search now</button></form><p><a id="next" href="/page2">Next page</a></p>`,
};
const site = http.createServer((req, res) => {
  const u = new URL(req.url, 'http://x');
  const body = u.pathname === '/done' ? `<!doctype html><title>Done ${u.searchParams.get('q')}</title>` : PAGES[u.pathname];
  res.writeHead(body ? 200 : 404, { 'Content-Type': 'text/html' }); res.end(body || 'nope');
});

/** CDP over the debugging pipe (fd 3 = to Chrome, fd 4 = from Chrome; messages end with a NUL byte). */
function pipeClient(proc) {
  let id = 0, buf = '';
  const wait = new Map();
  proc.stdio[4].on('data', (c) => {
    buf += c.toString('utf8');
    let i;
    while ((i = buf.indexOf('\0')) >= 0) {
      const m = JSON.parse(buf.slice(0, i)); buf = buf.slice(i + 1);
      if (m.id && wait.has(m.id)) { const w = wait.get(m.id); wait.delete(m.id); m.error ? w.reject(new Error(JSON.stringify(m.error))) : w.resolve(m.result); }
    }
  });
  return (method, params, sessionId) => new Promise((resolve, reject) => {
    const n = ++id; wait.set(n, { resolve, reject });
    proc.stdio[3].write(JSON.stringify({ id: n, method, params: params || {}, ...(sessionId ? { sessionId } : {}) }) + '\0');
  });
}

(async () => {
  let chrome = null;
  try {
    await new Promise((r) => site.listen(0, '127.0.0.1', r));
    const localPort = site.address().port;
    const S = `http://fixture.example:${localPort}`;
    const fakePane = { emit() {}, wc() { return null; }, extConnected: null };
    const settings = new Settings(path.join(OUT, 'browser.json'));
    const asks = [];
    const wfFile = path.join(OUT, 'workflows.json');
    fs.rmSync(wfFile, { force: true });
    const workflows = new Workflows(wfFile);
    const broker = new Broker({ pane: fakePane, settings, file: path.join(OUT, 'browser-broker.json'), port: 0, workflows,
      ask: async (s, a, t) => { asks.push({ s, a, t }); return 'once'; } });
    const port = await broker.start();
    const profile = path.join(OUT, 'chrome-profile');
    fs.rmSync(profile, { recursive: true, force: true });
    chrome = spawn(CHROME, ['--headless=new', '--user-data-dir=' + profile, '--remote-debugging-pipe', '--enable-unsafe-extension-debugging',
      '--host-resolver-rules=MAP fixture.example 127.0.0.1',
      '--no-first-run', '--no-default-browser-check', '--disable-sync', '--disable-component-update', '--disable-background-networking', 'about:blank'],
    { stdio: ['ignore', 'ignore', 'ignore', 'pipe', 'pipe'] });
    const cdp = pipeClient(chrome);
    const ld = await cdp('Extensions.loadUnpacked', { path: EXT });
    check('extension loaded (Extensions.loadUnpacked)', !!(ld && ld.id), ld);
    let sw = null;
    for (let i = 0; i < 50 && !sw; i++) {
      await sleep(200);
      const { targetInfos } = await cdp('Target.getTargets');
      sw = targetInfos.find((t) => t.type === 'service_worker' && /sw\.js$/.test(t.url));
    }
    check('extension service worker running', !!sw, sw && sw.url);
    if (!sw) throw new Error('extension did not load');
    const { sessionId } = await cdp('Target.attachToTarget', { targetId: sw.targetId, flatten: true });
    const swEval = (expression) => cdp('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true }, sessionId);
    const bad = await swEval(`chrome.storage.local.set({ pair: { url: 'https://evil.example:443', token: '${broker.pairing().token}' } }).then(() => 'set')`);
    await sleep(1500);
    check('pairing refuses a non-local address', !broker.extConnected(), bad);
    await swEval(`chrome.storage.local.set({ pair: { url: 'http://127.0.0.1:${port}', token: '${broker.pairing().token}' } }).then(() => 'set')`);
    for (let i = 0; i < 40 && !broker.extConnected(); i++) await sleep(200);
    check('extension connected (long poll)', broker.extConnected());

    const B = (b) => broker.run({ target: 'chrome', ...b });
    let r = await B({ action: 'tab_new', url: S + '/form' });
    check('tab_new', r.ok && r.title === 'Form page' && asks.length === 1 && asks[0].t === 'chrome', r);
    r = await B({ action: 'read_page' });
    const input = (r.elements || []).find((e) => e.name === 'Query');
    check('read_page', r.ok && input && /Test form/.test(r.text), { n: (r.elements || []).length, err: r.error });
    r = await B({ action: 'screenshot' });
    const png = r.ok ? Buffer.from(r.image_png_b64, 'base64') : Buffer.alloc(0);
    check('screenshot', r.ok && png.slice(1, 4).toString() === 'PNG' && r.width <= 1280 && r.scale <= 1, r.ok ? { w: r.width, h: r.height, scale: r.scale } : r);
    if (r.ok) fs.writeFileSync(path.join(OUT, 'chrome-shot.png'), png);
    r = await B({ action: 'click', ref: input.ref });
    check('click ref', r.ok, r);
    r = await B({ action: 'type', text: 'hello' });
    check('type', r.ok && r.typed === 5, r);
    r = await B({ action: 'key', keys: 'ctrl+a' });
    r = await B({ action: 'type', text: 'world' });
    r = await B({ action: 'key', keys: 'Enter' });
    check('ctrl+a, type, Enter submits', r.ok && r.title === 'Done world', r);
    r = await B({ action: 'back' });
    check('back', r.ok && r.title === 'Form page', r);
    r = await B({ action: 'scroll', direction: 'down', amount: 5 });
    check('scroll', r.ok && r.scroll_y > 0, r);
    r = await B({ action: 'scroll', direction: 'up', amount: 10 });
    r = await B({ action: 'find', query: 'Next page' });
    check('find', r.ok && r.matches.length && r.matches[0].role === 'link', r.matches);
    const box = r.matches[0].box;
    r = await B({ action: 'click', x: box.x + box.w / 2, y: box.y + box.h / 2 });
    check('click x,y follows the link', r.ok && r.title === 'Page two', r);
    r = await B({ action: 'get_text' });
    check('get_text', r.ok && /Article text/.test(r.text), r);
    r = await B({ action: 'navigate', url: S + '/login' });
    check('password page note', r.ok && /sign in/.test(r.note || ''), r);
    r = await B({ action: 'type', text: 'secret' });
    check('password field refused', r.ok === false && /never types/.test(r.error), r);
    r = await B({ action: 'tabs_list' });
    check('tabs_list', r.ok && r.tabs.some((t) => t.active && /login/.test(t.url)), r.tabs);
    r = await B({ action: 'navigate', url: 'file:///C:/Windows/win.ini' });
    check('file: refused', r.ok === false, r);
    r = await B({ action: 'navigate', url: `http://127.0.0.1:${localPort}/form` });
    check('loopback SSRF refused', r.ok === false && /blocked/.test(r.error || ''), r);
    r = await B({ action: 'navigate', url: 'http://169.254.169.254/latest/meta-data/' });
    check('metadata SSRF refused', r.ok === false && /(blocked|only http and https)/i.test(r.error || ''), r);

    // W2 record a workflow in Chrome: the popup's Record / Stop / Save (driven through the popup page's own messages),
    // the user's input as trusted CDP Input events on a page the test opens, the recording posted to the broker
    const { targetId: popT } = await cdp('Target.createTarget', { url: `chrome-extension://${ld.id}/popup.html` });
    const { sessionId: pops } = await cdp('Target.attachToTarget', { targetId: popT, flatten: true });
    const popEv = async (expression) => { const v = await cdp('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true }, pops); return v.result && v.result.value; };
    const { targetId: pageT } = await cdp('Target.createTarget', { url: S + '/rec?x=1' });
    const { sessionId: ps } = await cdp('Target.attachToTarget', { targetId: pageT, flatten: true });
    const pg = (method, params) => cdp(method, params, ps);
    const pev = async (expression) => { const v = await pg('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true }); return v.result && v.result.value; };
    await pg('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
    await sleep(1200);
    check('popup has the Record button', await popEv(`!!document.getElementById('rec') && document.getElementById('rec').textContent === 'Record'`));
    const tabId = (await swEval(`chrome.tabs.query({}).then((ts) => ts.find((t) => (t.url || '').includes('/rec?x=1')).id)`)).result.value;
    let rs = await popEv(`chrome.runtime.sendMessage({ type: 'rec-start', tabId: ${tabId} })`);
    check('record: start from the popup (the open page is step 1)', rs && rs.ok && rs.recording && rs.steps === 1, rs);
    await sleep(500);
    r = await B({ action: 'read_page' });
    check('record: the agent waits while the user records in Chrome', r.ok === false && /recording a workflow/.test(r.error || ''), r);
    const centre = (id) => pev(`(() => { const r = document.getElementById(${JSON.stringify(id)}).getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; })()`);
    const uClick = async (id) => { const c = await centre(id); for (const type of ['mousePressed', 'mouseReleased']) await pg('Input.dispatchMouseEvent', { type, x: c.x, y: c.y, button: 'left', clickCount: 1 }); await sleep(300); };
    const uType = async (text) => { await pg('Input.insertText', { text }); await sleep(200); };
    const uEnter = async () => { await pg('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: String.fromCharCode(13) }); await pg('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 }); await sleep(400); };
    await uClick('q');
    await uType('hello world');
    await uEnter();
    await uClick('pw');
    await uType('secret123');
    await uClick('go');
    const t1 = await pev('document.title');
    const mw = await pev(`(() => { document.getElementById('go').click(); return typeof window.__arcnaveRecOff; })()`);
    await sleep(300);
    await uClick('next');
    await sleep(1200);
    await pg('Page.navigate', { url: S + '/form', transitionType: 'typed' });
    await sleep(1500);
    await uClick('q');
    await uType('left in the field');
    rs = await popEv(`chrome.runtime.sendMessage({ type: 'rec-stop' })`);
    check('record: stop', rs && rs.ok && rs.stopped && !rs.recording, rs);
    const draftN = rs && rs.steps;
    rs = await popEv(`chrome.runtime.sendMessage({ type: 'rec-save', name: 'Chrome flow' })`);
    check('record: save posts to the app (/ext/workflow)', rs && rs.ok && rs.saved && rs.saved.name === 'Chrome flow' && !rs.stopped, rs);
    r = await broker.run({ action: 'workflows_list' });
    const wl = (r.workflows || []).find((w) => w.name === 'Chrome flow');
    check('broker workflows_list has the Chrome recording', r.ok && wl && wl.source === 'chrome' && wl.steps === draftN, r);
    r = await broker.run({ target: 'chrome', action: 'workflow_get', id: wl && wl.id });
    const steps = r.ok ? r.workflow.steps : [];
    check('record: steps in order (navigate, type, key, secret, click, click link, address bar, typing left at Stop)',
      steps.map((x) => x.action).join(',') === 'navigate,type,key,type,click,click,navigate,type', steps.map((x) => x.desc));
    const [, ty, key, sec, clk, lnk, nav, last] = steps.length === 8 ? steps : [];
    check('record: typing / Enter / secret / click / link / address bar / last typing',
      ty && ty.text === 'hello world' && ty.target.name === 'Query' && key.text === 'Enter' && sec.text === SECRET && sec.target.name === 'Password'
      && clk.target.role === 'button' && clk.target.name === 'Search now' && clk.target.selector === '#go' && t1 === 'Submitted'
      && lnk.target.role === 'link' && nav.url === S + '/form' && last.text === 'left in the field', steps);
    const wtext = fs.readFileSync(wfFile, 'utf8');
    check('record: the secret is nowhere in workflows.json; the page cannot see the recorder', !wtext.includes('secret123') && mw === 'undefined', mw);
    const st = await popEv(`chrome.runtime.sendMessage({ type: 'rec-state' })`);
    check('record: the extension keeps nothing after Save', st && st.ok && !st.recording && !st.stopped && st.steps === 0, st);
    const badTok = await new Promise((resolve) => {
      const data = Buffer.from(JSON.stringify({ name: 'x', steps: [{ action: 'navigate', url: S }] }));
      const rq = http.request({ host: '127.0.0.1', port, path: '/ext/workflow', method: 'POST', headers: { Authorization: 'Bearer ' + 'f'.repeat(64), 'Content-Type': 'application/json', 'Content-Length': data.length } },
        (res2) => { res2.resume(); resolve(res2.statusCode); });
      rq.on('error', () => resolve(0)); rq.end(data);
    });
    check("/ext/workflow needs the pairing token", badTok === 401, badTok);
    broker.stop();
  } catch (e) {
    check('no exception', false, String((e && e.stack) || e));
  }
  if (chrome) { try { process.platform === 'win32' ? spawn('taskkill', ['/pid', String(chrome.pid), '/t', '/f']) : chrome.kill(); } catch { /* gone */ } }
  site.close();
  const failed = results.filter((x) => !x.ok);
  console.log('RESULT ' + (failed.length ? 'fail ' + failed.map((x) => x.name).join(', ') : 'pass') + ` (${results.length - failed.length}/${results.length})`);
  setTimeout(() => process.exit(failed.length ? 1 : 0), 500);
})();
