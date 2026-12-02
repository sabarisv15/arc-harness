// Isolated test of the built-in browser + broker (browser.cjs). Runs its own Electron main process: no harness, no
// bridge, no app UI server; its own profile folder and a random broker port, so it never touches the installed app.
//   cd apps\desktop; node_modules\.bin\electron test\browser.test.cjs <scratch folder>
// Prints one JSON line per check and "RESULT pass/fail".
'use strict';
let electronMod = null;
try {
  electronMod = require('electron');
} catch {
  // Running under plain `node --test` without Electron runtime
}
if (!electronMod || !electronMod.app) {
  const { test } = require('node:test');
  test('browser.test.cjs (Electron integration — requires Electron runtime)', { skip: 'Run with: electron test/browser.test.cjs' }, () => {});
  return;
}
const { app, BrowserWindow, session, clipboard, screen, ClipboardItem, nativeImage } = electronMod;
const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');

const OUT = path.resolve(process.argv.find((a, i) => i > 1 && !a.startsWith('-') && !a.endsWith('.cjs')) || path.join(require('node:os').tmpdir(), 'arcnave-browser-test'));
fs.mkdirSync(OUT, { recursive: true });
app.setPath('userData', path.join(OUT, 'userData'));
// an offscreen window counts as covered on Windows and is not painted (Chromium native window occlusion): off here
app.commandLine.appendSwitch('disable-features', 'CalculateNativeWinOcclusion');
const { Pane, Broker, Settings, siteOf, toUrl, parseKeys, PARTITION } = require('../browser.cjs');
const { Workflows, SECRET } = require('../workflows.cjs');
const { captureRect, copyImage, HIDDEN } = require('../capture.cjs');

const results = [];
const check = (name, ok, extra) => { results.push({ name, ok: !!ok }); console.log(JSON.stringify({ check: name, ok: !!ok, ...(extra !== undefined ? { info: extra } : {}) })); };

/* a small site on 127.0.0.1 (offline) */
const PAGES = {
  '/form': `<!doctype html><title>Form page</title><h1>Test form</h1>
    <form action="/done" method="get"><label for="q">Query</label><input id="q" name="q" placeholder="type here">
    <button id="go" type="submit">Search now</button></form>
    <p><a id="next" href="/page2">Next page</a> <a href="/new" target="_blank">Open new</a></p>
    <div style="height:3000px">tall</div><p id="end">The end</p>`,
  '/page2': '<!doctype html><title>Page two</title><main><article><h1>Second</h1><p>Article text for get_text.</p></article></main>',
  '/login': '<!doctype html><title>Sign in</title><input id="u" name="user"><input id="pw" type="password" name="password"><button>Sign in</button>',
  '/new': '<!doctype html><title>New window page</title><p>opened from target=_blank</p>',
  '/rec': `<!doctype html><title>Rec page</title><form id="f" onsubmit="event.preventDefault(); document.title = 'Submitted'">
    <label for="q">Query</label><input id="q" name="q"> <label for="pw">Password</label><input id="pw" type="password" name="password">
    <button id="go" type="submit">Search now</button></form><p><a id="next" href="/page2">Next page</a></p>`,
};
const site = http.createServer((req, res) => {
  const u = new URL(req.url, 'http://x');
  const body = u.pathname === '/done' ? `<!doctype html><title>Done ${u.searchParams.get('q')}</title><p>q=${u.searchParams.get('q')}</p>` : PAGES[u.pathname];
  res.writeHead(body ? 200 : 404, { 'Content-Type': 'text/html' });
  res.end(body || 'nope');
});

function post(port, body, token, extra = {}) {
  return new Promise((resolve, reject) => {
    const data = Buffer.from(JSON.stringify(body));
    const req = http.request({ host: '127.0.0.1', port, path: extra.path || '/browser', method: extra.method || 'POST',
      headers: { 'Content-Type': 'application/json', 'Content-Length': data.length, ...(token ? { Authorization: 'Bearer ' + token } : {}), ...(extra.headers || {}) } }, (res) => {
      const parts = []; res.on('data', (c) => parts.push(c));
      res.on('end', () => { const t = Buffer.concat(parts).toString(); let j = null; try { j = JSON.parse(t); } catch { /* 204 */ } resolve({ status: res.statusCode, json: j }); });
    });
    req.on('error', reject);
    req.end(data);
  });
}
const get = (port, p, token) => new Promise((resolve, reject) => {
  http.get({ host: '127.0.0.1', port, path: p, headers: token ? { Authorization: 'Bearer ' + token } : {} }, (res) => {
    const parts = []; res.on('data', (c) => parts.push(c));
    res.on('end', () => { const t = Buffer.concat(parts).toString(); let j = null; try { j = JSON.parse(t); } catch { /* 204 */ } resolve({ status: res.statusCode, json: j }); });
  }).on('error', reject);
});

app.whenReady().then(async () => {
  try {
    // pure helpers
    check('siteOf', siteOf('www.example.com') === 'example.com' && siteOf('a.b.co.uk') === 'b.co.uk' && siteOf('127.0.0.1') === '127.0.0.1' && siteOf('tnschools.gov.in') === 'tnschools.gov.in');
    check('toUrl', toUrl('example.com') === 'https://example.com/' && toUrl('localhost:3000') === 'http://localhost:3000/' && toUrl('file:///c:/x') === null
      && toUrl('javascript:alert(1)') === null && toUrl('two words', 'https://s/?q=%s') === 'https://s/?q=two%20words');
    check('parseKeys', JSON.stringify(parseKeys('ctrl+a Enter')) === JSON.stringify([{ key: 'a', mods: ['control'], char: '' }, { key: 'Enter', mods: [], char: '\r' }]));
    check('one session object per partition', session.fromPartition(PARTITION) === session.fromPartition(PARTITION));

    await new Promise((r) => site.listen(0, '127.0.0.1', r));
    const S = `http://127.0.0.1:${site.address().port}`;
    // off the owner's screen: far outside every display, fully transparent, no taskbar button, never focused. A window
    // that was never shown cannot capture or take input events, so it is shown there (inactive) once.
    const win = new BrowserWindow({ x: -32000, y: -32000, width: 1300, height: 860, show: false, skipTaskbar: true, focusable: false,
      opacity: 0, webPreferences: { sandbox: true, contextIsolation: true } });
    await win.loadURL('data:text/html,<title>host</title><body style="margin:0">host page');
    win.setPosition(-32000, -32000);
    win.showInactive();

    const settings = new Settings(path.join(OUT, 'userData', 'browser.json'));
    const wfFile = path.join(OUT, 'userData', 'workflows.json');
    fs.rmSync(wfFile, { force: true });
    let wfChanged = 0;
    const workflows = new Workflows(wfFile, () => { wfChanged++; });
    const pane = new Pane({ getWin: () => win, barH: 48, settings, workflows });
    const asks = [];
    let answer = 'once';
    const file = path.join(OUT, 'browser-broker.json');
    const broker = new Broker({ pane, settings, file, port: 0, getWin: () => win, workflows, ask: async (s, a, t) => { asks.push({ s, a, t }); return answer; } });
    const port = await broker.start();
    const f = JSON.parse(fs.readFileSync(file, 'utf8'));
    check('broker file', f.port === port && f.token.length === 64 && f.pid === process.pid, { port });
    const T = f.token;
    const B = (body) => post(port, body, T).then((r) => r.json);

    // auth + host checks
    check('no token -> 401', (await post(port, { action: 'tabs_list' })).status === 401);
    check('wrong token -> 401', (await post(port, { action: 'tabs_list' }, 'x'.repeat(64))).status === 401);
    check('rebound Host -> 403', (await post(port, { action: 'tabs_list' }, T, { headers: { Host: 'evil.example:' + port } })).status === 403);
    check('agent token cannot poll as the extension', (await get(port, '/ext/poll', T)).status === 401);
    check('unknown action', (await B({ target: 'pane', action: 'rm_rf' })).ok === false);
    check('file: refused', (await B({ target: 'pane', action: 'navigate', url: 'file:///C:/Windows/win.ini' })).ok === false);

    // site approval: deny, then once
    answer = 'deny';
    let r = await B({ target: 'pane', action: 'navigate', url: S + '/form' });
    check('denied site', r.ok === false && /did not allow 127\.0\.0\.1/.test(r.error), r);
    answer = 'once';
    r = await B({ target: 'pane', action: 'navigate', url: S + '/form' });
    check('navigate (allowed once)', r.ok && r.title === 'Form page' && asks.length === 2, r);
    check('pane revealed by the agent (fallback bounds)', pane.visible && pane.bounds && pane.bounds.width > 100, pane.bounds);
    r = await B({ target: 'pane', action: 'read_page' });
    const els = (r.elements || []);
    const input = els.find((e) => e.role === 'textbox' && e.name === 'Query');
    const button = els.find((e) => e.role === 'button' && /Search now/.test(e.name));
    check('read_page', r.ok && input && button && /Test form/.test(r.text) && asks.length === 2, { n: els.length, input, button });
    r = await B({ target: 'pane', action: 'find', query: 'next page' });
    check('find', r.ok && r.matches.length >= 1 && r.matches[0].role === 'link', r.matches);
    // screenshot
    r = await B({ target: 'pane', action: 'screenshot' });
    const png = r.ok ? Buffer.from(r.image_png_b64, 'base64') : Buffer.alloc(0);
    check('screenshot', r.ok && png.slice(1, 4).toString() === 'PNG' && r.width <= 1280 && r.width > 100 && r.scale > 0 && r.scale <= 1,
      r.ok ? { width: r.width, height: r.height, scale: r.scale, bytes: png.length } : r);
    if (r.ok) fs.writeFileSync(path.join(OUT, 'shot1.png'), png);
    // click by ref, type, key Enter (submits the form)
    r = await B({ target: 'pane', action: 'click', ref: input.ref });
    r = await B({ target: 'pane', action: 'type', text: 'hello' });
    check('type', r.ok && r.typed === 5, r);
    const val = await pane.wc().executeJavaScript('document.getElementById("q").value');
    check('typed text landed', val === 'hello', val);
    r = await B({ target: 'pane', action: 'key', keys: 'ctrl+a' });
    const sel = await pane.wc().executeJavaScript('(() => { const e = document.getElementById("q"); return e.selectionEnd - e.selectionStart; })()');
    check('ctrl+a selects', r.ok && sel === 5, sel);
    r = await B({ target: 'pane', action: 'type', text: 'world' });
    r = await B({ target: 'pane', action: 'key', keys: 'Enter' });
    check('Enter submits the form', r.ok && r.title === 'Done world', r);
    r = await B({ target: 'pane', action: 'back' });
    check('back', r.ok && r.title === 'Form page', r);
    // scroll
    r = await B({ target: 'pane', action: 'scroll', direction: 'down', amount: 5 });
    check('scroll down', r.ok && r.scroll_y > 0, r);
    r = await B({ target: 'pane', action: 'scroll', direction: 'up', amount: 10 });
    check('scroll up', r.ok && r.scroll_y === 0, r);
    // click by coordinates (screenshot frame) on the link
    const rp = await B({ target: 'pane', action: 'find', query: 'Next page' });
    const box = rp.matches[0].box;
    r = await B({ target: 'pane', action: 'click', x: box.x + box.w / 2, y: box.y + box.h / 2 });
    check('click by x,y follows the link', r.ok && r.title === 'Page two', r);
    r = await B({ target: 'pane', action: 'get_text' });
    check('get_text (article first)', r.ok && /Article text/.test(r.text) && !/tall/.test(r.text), r);
    // password page: a note, and typing into the password field is refused
    r = await B({ target: 'pane', action: 'navigate', url: S + '/login' });
    check('password page note', r.ok && /ask the user to sign in/.test(r.note || ''), r);
    await pane.wc().executeJavaScript('document.getElementById("pw").focus()');
    r = await B({ target: 'pane', action: 'type', text: 'secret' });
    check('typing into a password field refused', r.ok === false && /never types/.test(r.error), r);
    r = await B({ target: 'pane', action: 'key', keys: 'a' });
    check('typing a key into a password field refused', r.ok === false, r);
    // tabs
    r = await B({ target: 'pane', action: 'tab_new', url: S + '/page2' });
    const t2 = r.id;
    r = await B({ target: 'pane', action: 'tabs_list' });
    check('tab_new + tabs_list', r.ok && r.tabs.length === 2 && r.tabs.find((t) => t.id === t2).active, r.tabs);
    r = await B({ target: 'pane', action: 'tab_select', id: r.tabs.find((t) => t.id !== t2).id });
    check('tab_select', r.ok && r.title === 'Sign in', r);
    r = await B({ target: 'pane', action: 'tab_close', id: t2 });
    check('tab_close', r.ok && r.tabs.length === 1, r.tabs);
    // target=_blank opens a tab in the pane
    await B({ target: 'pane', action: 'navigate', url: S + '/form' });
    await pane.wc().executeJavaScript('document.querySelector("a[target]").click()', true);
    await new Promise((res) => setTimeout(res, 800));
    check('target=_blank becomes a tab', pane.state().tabs.length === 2, pane.state().tabs);
    // a link elsewhere is not blocked by app policies (pane navigation allowed)
    // always-allow is saved
    settings.once.clear();
    answer = 'always';
    r = await B({ target: 'pane', action: 'read_page' });
    check('always allow saved', r.ok && settings.list().some((x) => x.site === '127.0.0.1') && JSON.parse(fs.readFileSync(path.join(OUT, 'userData', 'browser.json'), 'utf8')).sites['127.0.0.1'], settings.list());
    const n = asks.length;
    answer = 'deny';
    r = await B({ target: 'pane', action: 'read_page' });
    check('no ask once always-allowed', r.ok && asks.length === n);
    settings.revoke('127.0.0.1');
    r = await B({ target: 'pane', action: 'read_page' });
    check('revoked -> asks again', r.ok === false && asks.length === n + 1);
    answer = 'once';
    // take over
    pane.takenOver = true;
    r = await B({ target: 'pane', action: 'read_page' });
    check('take over stops the agent', r.ok === false && /taken over/.test(r.error), r);
    pane.takenOver = false;

    // W2 record a workflow in the pane: the user's real input (sendInputEvent = trusted events), never the secret
    const sleepMs = (ms) => new Promise((res) => setTimeout(res, ms));
    const wcNow = () => pane.wc();
    const centre = async (id) => wcNow().executeJavaScript(`(() => { const r = document.getElementById(${JSON.stringify(id)}).getBoundingClientRect(); return { x: Math.round(r.left + r.width / 2), y: Math.round(r.top + r.height / 2) }; })()`);
    const userClick = async (id) => { const c = await centre(id); const w = wcNow(); w.focus(); w.sendInputEvent({ type: 'mouseMove', ...c }); w.sendInputEvent({ type: 'mouseDown', ...c, button: 'left', clickCount: 1 }); w.sendInputEvent({ type: 'mouseUp', ...c, button: 'left', clickCount: 1 }); await sleepMs(250); };
    const userType = async (t) => { await wcNow().insertText(t); await sleepMs(150); };
    const userKey = async (k, ch) => { const w = wcNow(); w.sendInputEvent({ type: 'keyDown', keyCode: k }); if (ch) w.sendInputEvent({ type: 'char', keyCode: ch }); w.sendInputEvent({ type: 'keyUp', keyCode: k }); await sleepMs(300); };
    pane.navigate(S + '/rec');
    await pane.settle(wcNow());
    await sleepMs(300);
    const rs0 = pane.recordStart();
    check('record: start (the open page is step 1)', rs0.on && rs0.steps === 1 && pane.state().recording.on, rs0);
    await sleepMs(300);
    r = await B({ target: 'pane', action: 'read_page' });
    check('record: the agent waits while the user records', r.ok === false && /recording a workflow/.test(r.error), r);
    await userClick('q');
    await userType('hello world');
    await userKey('Enter', String.fromCharCode(13));
    await userClick('pw');
    await userType('secret123');
    await userClick('go');
    const title1 = wcNow().getTitle();
    // a page script cannot add steps: its clicks are not trusted, it cannot see the recorder, and a fake console line
    // without the nonce is ignored
    const mainWorld = await wcNow().executeJavaScript(`(() => { document.getElementById('go').click(); console.debug('arcnave-rec-x:' + JSON.stringify({ action: 'click', target: { role: 'button', name: 'FAKE' } })); return typeof window.__arcnaveRecOff; })()`);
    await sleepMs(300);
    const nBefore = pane.rec.steps.length;
    await userClick('next');
    await pane.settle(wcNow());
    await sleepMs(500);
    pane.navigate(S + '/form');                  // the address bar
    await pane.settle(wcNow());
    await sleepMs(500);
    await userClick('q');
    await userType('left in the field');
    const st0 = await pane.recordStop();
    check('record: stop', !st0.on && st0.stopped && pane.state().recording.stopped, st0);
    const draft = pane.rec.steps.map((x) => x.action + ':' + (x.text || (x.target && x.target.name) || x.url)).join(' | ');
    const sv = await pane.recordSave('Search flow');
    check('record: save', sv.ok && sv.workflow.name === 'Search flow' && sv.workflow.source === 'pane' && !pane.rec && wfChanged >= 1, sv.ok ? draft : sv);
    const steps = sv.ok ? sv.workflow.steps : [];
    const seq = steps.map((x) => x.action).join(',');
    check('record: steps in order (navigate, type, key, secret, click, click link, address bar, typing left at Stop)',
      seq === 'navigate,type,key,type,click,click,navigate,type', draft);
    const ty = steps[1] || {}, key = steps[2] || {}, sec = steps[3] || {}, clk = steps[4] || {}, lnk = steps[5] || {}, last = steps[7] || {};
    check('record: typing = field label + text', ty.text === 'hello world' && ty.target && ty.target.name === 'Query' && ty.target.selector === '#q' && ty.url === S + '/rec', ty);
    check('record: key Enter', key.text === 'Enter' && /Press Enter/.test(key.desc), key);
    check('record: password typed as the placeholder', sec.text === SECRET && sec.target && sec.target.sensitive && sec.target.name === 'Password', sec);
    check('record: click = role + name + selector', clk.target && clk.target.role === 'button' && clk.target.name === 'Search now' && clk.target.selector === '#go' && title1 === 'Submitted', clk);
    check('record: link click + the address bar navigation', lnk.target && lnk.target.role === 'link' && lnk.target.name === 'Next page' && (steps[6] || {}).url === S + '/form', { lnk, nav: steps[6] });
    check('record: typing not yet sent comes back at Stop', last.text === 'left in the field' && last.url === S + '/form', last);
    const fileText = fs.readFileSync(wfFile, 'utf8');
    check('record: the secret is nowhere in workflows.json', !fileText.includes('secret123') && fileText.includes(SECRET));
    check('record: page scripts cannot add steps or see the recorder', mainWorld === 'undefined' && !fileText.includes('FAKE') && nBefore === 5, { mainWorld, nBefore });
    r = await B({ target: 'pane', action: 'workflows_list' });
    check('broker workflows_list', r.ok && r.workflows.length === 1 && r.workflows[0].name === 'Search flow' && r.workflows[0].steps === 8 && r.workflows[0].start_url === S + '/rec', r);
    r = await B({ action: 'workflow_get', id: sv.workflow && sv.workflow.id });
    check('broker workflow_get (no target needed)', r.ok && r.workflow.steps.length === 8 && /must do themselves/.test(r.note), r.ok ? r.workflow.steps.map((x) => x.desc) : r);
    r = await B({ action: 'workflow_get', id: 'nope' });
    check('broker workflow_get unknown id', r.ok === false && /workflows_list/.test(r.error), r);
    check('rename + delete', !!sv.workflow && workflows.rename(sv.workflow.id, '  Renamed  ').name === 'Renamed' && workflows.list()[0].name === 'Renamed'
      && workflows.rename('nope', 'x') === null && workflows.remove(sv.workflow.id) === true && workflows.list().length === 0 && workflows.remove(sv.workflow.id) === false);
    pane.recordStart();
    pane.recordDiscard();
    check('record: discard', !pane.rec && !pane.state().recording.on && (await B({ target: 'pane', action: 'tabs_list' })).ok);
    pane.recordStart();
    pane.rec.steps = [];
    const empty = await pane.recordSave('x');
    check('record: nothing recorded is not saved', empty.ok === false && /Nothing was recorded/.test(empty.error), empty);
    pane.recordDiscard();

    // W1 capture a part of the window (copy as image / download as PNG): device pixels, clamped to the window
    {
      const sf = (screen.getDisplayMatching(win.getBounds()) || {}).scaleFactor || 1;
      let c = await captureRect(win, { x: 10, y: 10, width: 200, height: 100 }).catch((e) => ({ error: e.message }));
      check('capture: rect -> PNG at device pixels', !c.error && c.width === Math.round(200 * sf) && c.height === Math.round(100 * sf) && c.image.toPNG().slice(1, 4).toString() === 'PNG', c.error || { w: c.width, h: c.height, sf });
      c = await captureRect(win, { x: -50, y: -50, width: 100, height: 100 }).catch((e) => ({ error: e.message }));
      check('capture: clamped to the window', !c.error && c.rect.x === 0 && c.rect.y === 0 && c.rect.width === 50 && c.rect.height === 50, c.error || c.rect);
      c = await captureRect(win, { x: 5000, y: 5000, width: 10, height: 10 }).catch((e) => ({ error: e.message }));
      check('capture: outside the window refused', /not inside the window/.test(c.error || ''), c.error);
      c = await captureRect(win, { x: 0, y: 0, width: 'a' }).catch((e) => ({ error: e.message }));
      check('capture: bad rect refused', /needs x, y/.test(c.error || ''), c.error);
      // the clipboard path (Electron 44 async clipboard), with what the owner had on the clipboard read into memory
      // first and put back after (picture, text, HTML, RTF)
      const KEEP = ['image/png', 'text/plain', 'text/html', 'text/rtf'];
      const saved = {};
      for (const it of await clipboard.read().catch(() => [])) {
        for (const t of it.types.filter((x) => KEEP.includes(x))) {
          try { const v = await it.getType(t); saved[t] = new Blob([await v.arrayBuffer()], { type: t }); } catch { /* not readable */ }
        }
      }
      c = await captureRect(win, { x: 0, y: 0, width: 120, height: 80 });
      await copyImage(c.image);
      let gotPng = 0;
      for (const it of await clipboard.read()) if (it.types.includes('image/png')) gotPng = (await (await it.getType('image/png')).arrayBuffer()).byteLength;
      check('capture: picture on the clipboard as image/png', gotPng > 100, gotPng);
      if (Object.keys(saved).length) await clipboard.write([new ClipboardItem(saved)]);
      else clipboard.clear();
      let restored = true;
      if (saved['image/png']) {
        restored = false;
        // Windows re-encodes the PNG, so the picture's size is compared, not its bytes
        const size = async (blob) => JSON.stringify(nativeImage.createFromBuffer(Buffer.from(await blob.arrayBuffer())).getSize());
        for (const it of await clipboard.read()) if (it.types.includes('image/png')) restored = (await size(await it.getType('image/png'))) === (await size(saved['image/png']));
      }
      check('test put the clipboard back', restored, Object.keys(saved));
    }

    // the window hidden (in the tray, E7): opening and reading go on; clicks, typing and screenshots are refused with
    // a reason (a hidden window cannot draw, and typing into it stalled the page)
    win.hide();
    r = await B({ target: 'pane', action: 'navigate', url: S + '/page2' });
    const rt = await B({ target: 'pane', action: 'get_text' });
    check('hidden window: navigate + get_text work', r.ok && r.title === 'Page two' && rt.ok && /Article text/.test(rt.text), { r, rt: rt.ok });
    r = await B({ target: 'pane', action: 'type', text: 'x' });
    const rs = await B({ target: 'pane', action: 'screenshot' });
    check('hidden window: type / screenshot refused with the reason', r.ok === false && /tray or minimised/.test(r.error) && rs.ok === false && /tray/.test(rs.error), r.error);
    {
      const c = await captureRect(win, { x: 0, y: 0, width: 100, height: 100 }).catch((e) => ({ error: e.message }));
      // measured, not assumed: a window hidden after it was shown may still give a frame; when it gives none the API
      // says why (the real use is a visible window)
      check('capture: hidden window gives a picture or says it is hidden', (!c.error && c.width > 0) || c.error === HIDDEN, c.error || { w: c.width });
      console.log(JSON.stringify({ measured: 'capture of a hidden window', result: c.error ? 'error: ' + c.error : 'picture ' + c.width + 'x' + c.height }));
    }
    win.showInactive();
    await new Promise((res) => setTimeout(res, 500));
    r = await B({ target: 'pane', action: 'screenshot' });
    check('window shown again: screenshot works', r.ok && r.width > 100, r.ok ? r.width : r);

    // Chrome target: not connected
    r = await B({ target: 'chrome', action: 'tabs_list' });
    check('chrome not connected', r.ok === false && r.error === 'Chrome extension not connected', r);
    settings.set({ preferredBrowser: 'chrome' });
    r = await B({ action: 'tabs_list' });
    check('preferred chrome missing -> pane with a note', r.ok && r.target === 'pane' && /Chrome is not connected/.test(r.note), r);

    // simulated extension: poll, run, post the result
    const ET = broker.pairing().token;
    let stop = false;
    const fake = (async () => {
      while (!stop) {
        const p = await get(port, "/ext/poll", ET).catch(() => ({ status: 0 }));
        if (stop) break;
        if (p.status !== 200 || !p.json) continue;
        const c = p.json;
        const result = c.action === 'current_url' ? { ok: true, url: S + '/form' }
          : c.action === 'tabs_list' ? { ok: true, tabs: [{ id: 7, url: S + '/form', title: 'Form page', active: true }] }
            : { ok: false, error: 'not in the fake' };
        await post(port, { id: c.id, result }, ET, { path: '/ext/result' }).catch(() => {});
      }
    })();
    await new Promise((res) => setTimeout(res, 300));
    check('pairing info', broker.pairing().connected && /^http:\/\/127\.0\.0\.1:\d+$/.test(broker.pairing().url) && ET !== T);
    r = await B({ target: 'chrome', action: 'tabs_list' });
    check('chrome relay', r.ok && r.target === 'chrome' && r.tabs[0].id === 7, r);
    settings.once.clear();
    const before = asks.length;
    r = await B({ target: 'chrome', action: 'read_page' });
    check('chrome action asks for the site first', asks.length === before + 1 && asks[asks.length - 1].t === 'chrome', { r, ask: asks[asks.length - 1] });
    stop = true;
    broker.stop();
    check('broker file deleted on stop', !fs.existsSync(file));
    // page functions: the extension's copy matches
    const ext = path.resolve(__dirname, '..', '..', 'chrome-extension', 'page.js');
    if (fs.existsSync(ext)) {
      const PAGE = require('../browser-page.cjs');
      const src = fs.readFileSync(ext, 'utf8');
      const same = Object.values(PAGE).every((fn) => src.includes(fn.toString()));
      check('extension page.js matches browser-page.cjs', same);
    }
    void fake;
  } catch (e) {
    check('no exception', false, String(e && e.stack || e));
  }
  const failed = results.filter((x) => !x.ok);
  console.log('RESULT ' + (failed.length ? 'fail ' + failed.map((x) => x.name).join(', ') : 'pass') + ` (${results.length - failed.length}/${results.length})`);
  site.close();
  app.exit(failed.length ? 1 : 0);
});
