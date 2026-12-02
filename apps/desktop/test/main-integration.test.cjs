// Integration test of main.cjs (E1/E2/E5/E7/E8) next to the installed app, without touching it: its own profile
// folder (ARCNAVE_DEV_USERDATA), UI port and broker port, and a fake bridge (ARCNAVE_URL) so no harness or bridge
// starts. The window is never shown (ARCNAVE_DEV_HIDDEN: no window, tray or notice on the owner's screen; what they
// would show goes to userData/dev-trace.log). Drives the page over the DevTools protocol and closes the window the way
// the title bar's X does (WM_CLOSE to its handle).
//   node test\main-integration.test.cjs <scratch folder>
'use strict';
const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');
const { spawn } = require('node:child_process');

const OUT = path.resolve(process.argv[2] || path.join(require('node:os').tmpdir(), 'arcnave-main-test'));
const ELECTRON_EXE = path.join(__dirname, '..', 'node_modules', 'electron', 'dist', process.platform === 'win32' ? 'electron.exe' : 'electron');
if (!fs.existsSync(ELECTRON_EXE)) {
  const { test } = require('node:test');
  test('main-integration.test.cjs (Electron main integration — requires installed Electron binary)', { skip: `Electron binary not found at ${ELECTRON_EXE}` }, () => {});
  return;
}
const UD = path.join(OUT, 'userData');
fs.rmSync(UD, { recursive: true, force: true });
fs.mkdirSync(UD, { recursive: true });
const UI_PORT = 47961, CDP_PORT = 47977;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const results = [];
const check = (name, ok, extra) => { results.push({ name, ok: !!ok }); console.log(JSON.stringify({ check: name, ok: !!ok, ...(extra !== undefined ? { info: extra } : {}) })); };

let running = false;
const traceLog = () => { try { return fs.readFileSync(path.join(UD, 'dev-trace.log'), 'utf8').trim().split('\n').map((l) => JSON.parse(l)); } catch { return []; } };
/** The X button: WM_CLOSE (0x0010) posted to the window. */
function closeWindow(hwnd) {
  const ps = `Add-Type -Namespace W -Name U -MemberDefinition '[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);'; [W.U]::PostMessage([System.IntPtr]${hwnd}, 0x10, [System.IntPtr]::Zero, [System.IntPtr]::Zero)`;
  return new Promise((r) => { const c = spawn('powershell', ['-NoProfile', '-Command', ps], { windowsHide: true }); c.on('close', r); });
}
const fake = http.createServer((req, res) => {
  const u = new URL(req.url, 'http://x');
  const j = (v, h = {}) => { res.writeHead(200, { 'Content-Type': 'application/json', ...h }); res.end(JSON.stringify(v)); };
  if (u.pathname === '/harness/') { res.writeHead(200, { 'Content-Type': 'text/html' }); return res.end('ok'); }
  if (u.pathname === '/api/auth/login') return j({ user: { name: 'owner' }, csrf: 'c' }, { 'Set-Cookie': 'arc_session=testsession; Path=/; HttpOnly; SameSite=Lax' });
  if (u.pathname === '/api/threads') {
    const ok = /arc_session=testsession/.test(req.headers.cookie || '');
    if (!ok) { res.writeHead(401); return res.end('{}'); }
    return j({ threads: [{ id: 't1', title: 'x', running }], next: null });
  }
  if (u.pathname === '/api/me') { res.writeHead(401); return res.end('{"code":"AUTH"}'); }
  j({});
});
const site = http.createServer((req, res) => { res.writeHead(200, { 'Content-Type': 'text/html' }); res.end(`<!doctype html><title>Site ${req.url}</title><a id="l" href="/two">two</a>`); });

function cdpPage(wsUrl) {
  const ws = new WebSocket(wsUrl);
  let id = 0; const wait = new Map();
  ws.onmessage = (m) => { const d = JSON.parse(m.data); if (d.id && wait.has(d.id)) { wait.get(d.id)(d); wait.delete(d.id); } };
  const ready = new Promise((r) => { ws.onopen = r; });
  const send = async (method, params) => {
    await ready; const n = ++id;
    return new Promise((r, rej) => { wait.set(n, r); ws.send(JSON.stringify({ id: n, method, params })); setTimeout(() => { if (wait.delete(n)) rej(new Error('timeout ' + method)); }, 10000); });
  };
  const ev = async (expression) => {
    const d = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, userGesture: true });
    if (d.result && d.result.exceptionDetails) throw new Error(JSON.stringify(d.result.exceptionDetails).slice(0, 400));
    return d.result && d.result.result && d.result.result.value;
  };
  return { send, ev, close: () => ws.close() };
}
const getJson = (port, p) => new Promise((resolve, reject) => http.get({ host: '127.0.0.1', port, path: p }, (r) => {
  let t = ''; r.on('data', (c) => { t += c; }); r.on('end', () => { try { resolve(JSON.parse(t)); } catch (e) { reject(e); } });
}).on('error', reject));

(async () => {
  let el = null, exited = false;
  try {
    await new Promise((r) => fake.listen(0, '127.0.0.1', r));
    await new Promise((r) => site.listen(0, '127.0.0.1', r));
    const SITE = `http://127.0.0.1:${site.address().port}`;
    const exe = path.join(__dirname, '..', 'node_modules', 'electron', 'dist', 'electron.exe');
    el = spawn(exe, ['.', '--remote-debugging-port=' + CDP_PORT], { cwd: path.join(__dirname, '..'), stdio: ['ignore', 'pipe', 'pipe'],
      env: { ...process.env, ARCNAVE_DEV_USERDATA: UD, ARCNAVE_DEV_UI_PORT: String(UI_PORT), ARCNAVE_DEV_BROKER_PORT: '0', ARCNAVE_DEV_HIDDEN: '1',
        ARCNAVE_URL: `http://127.0.0.1:${fake.address().port}/harness/` } });
    el.on('exit', () => { exited = true; });
    let target = null;
    for (let i = 0; i < 60 && !target; i++) {
      await sleep(500);
      const list = await getJson(CDP_PORT, '/json/list').catch(() => []);
      target = list.find((t) => t.type === 'page' && t.url.startsWith(`http://127.0.0.1:${UI_PORT}/harness/`));
    }
    check('app window loaded the UI on the test port', !!target, target && target.url);
    if (!target) throw new Error('no window');
    const p = cdpPage(target.webSocketDebuggerUrl);
    await sleep(1500);
    const brokerFile = path.join(UD, 'browser-broker.json');
    const bf = JSON.parse(fs.readFileSync(brokerFile, 'utf8'));
    check('broker file in userData (no local harness)', bf.port > 0 && bf.port !== 47910 && bf.token.length === 64, { port: bf.port });
    const api = await p.ev(`Object.keys(window.arcnaveDesktop.browser).sort().join(',')`);
    check('preload browser API', /back,clearData,closeTab,deleteWorkflow,forward,getSettings,hide,navigate,newTab,onReveal,onState,onWorkflows,pairingInfo,recordDiscard,recordSave,recordStart,recordStop,reload,renameWorkflow,revokeSite,selectTab,setSettings,show,sites,state,tabs,takeOver,workflow,workflows/.test(api), api);
    check('preload capture API', await p.ev(`typeof window.arcnaveDesktop.captureToClipboard === 'function' && typeof window.arcnaveDesktop.capturePng === 'function'`));
    check('old preload API kept', await p.ev(`['pickFolder','localLogin','setTheme','vm','setBusy'].every((k) => k in window.arcnaveDesktop)`));
    check('Open links in defaults to the system browser', (await p.ev('window.arcnaveDesktop.browser.getSettings()')).openLinksIn === 'system');

    // E2: mount the panel from the real UI files and open it
    await p.ev(`(async () => { const l = document.createElement('link'); l.rel = 'stylesheet'; l.href = '/harness/browserpane.css'; document.head.append(l);
      window.__bp = await import('/harness/js/browserpane.js'); window.__bp.mountBrowserPane(); window.__bp.toggleBrowserPane(true); return 1; })()`);
    await sleep(1200);
    const st = await p.ev('window.arcnaveDesktop.browser.state()');
    const rect = await p.ev(`(() => { const r = document.querySelector('.bp-view').getBoundingClientRect(); return { x: Math.round(r.left), y: Math.round(r.top), w: Math.round(r.width), h: Math.round(r.height) }; })()`);
    check('panel opened, native view shown at the viewport rect', st.visible && st.tabs.length === 1 && rect.w > 300, { rect, tabs: st.tabs.length });
    await p.ev(`window.arcnaveDesktop.browser.navigate(${JSON.stringify(SITE + '/one')})`);
    await sleep(1200);
    const addr = await p.ev(`document.querySelector('.bp-addr input').value`);
    const tabName = await p.ev(`document.querySelector('.bp-tab.is-active .bp-tab-name').textContent`);
    check('address bar + tab strip follow the page', addr === SITE + '/one' && tabName === 'Site /one', { addr, tabName });
    // (no page screenshot: CDP Page.captureScreenshot does not answer for a window that is never shown)

    // E3 through the app's broker: navigate + click a link inside the pane (the app's navigation limits do not apply)
    const B = (body) => new Promise((resolve, reject) => {
      const data = Buffer.from(JSON.stringify(body));
      const rq = http.request({ host: '127.0.0.1', port: bf.port, path: '/browser', method: 'POST', headers: { Authorization: 'Bearer ' + bf.token, 'Content-Type': 'application/json', 'Content-Length': data.length } },
        (r) => { let t = ''; r.on('data', (c) => { t += c; }); r.on('end', () => resolve(JSON.parse(t))); });
      rq.on('error', reject); rq.end(data);
    });
    // (the site-approval dialog is native and is covered by browser.test.cjs with a stub; agent actions on sites are not
    // sent here so no dialog opens)
    // E5: Open links in = pane: a link the user clicks in the app opens as a tab in the pane
    await p.ev(`window.arcnaveDesktop.browser.setSettings({ openLinksIn: 'pane' })`);
    await p.ev(`(() => { const a = document.createElement('a'); a.href = ${JSON.stringify(SITE + '/linked')}; a.target = '_blank'; a.textContent = 'x'; document.body.append(a); a.click(); a.remove(); return 1; })()`);
    await sleep(1500);
    const st2 = await p.ev('window.arcnaveDesktop.browser.state()');
    check('E5: chat link opens in the pane', st2.tabs.some((t) => t.url === SITE + '/linked' && t.active), st2.tabs);
    await p.ev(`window.arcnaveDesktop.browser.setSettings({ openLinksIn: 'system' })`);
    // pairing info for the extension
    const pi = await p.ev('window.arcnaveDesktop.browser.pairingInfo()');
    check('pairingInfo', pi && pi.url === 'http://127.0.0.1:' + bf.port && pi.token.length === 64 && pi.token !== bf.token, { url: pi && pi.url });
    // a pane page cannot reach the app API (no preload in the pane)
    const r1 = await B({ target: 'pane', action: 'tabs_list' });
    check('broker answers in the app', r1.ok && r1.tabs.length === 2, r1);

    // W2 record a workflow from the panel's own Record button, Stop, name, Save; then the preload's list / rename /
    // delete and the broker's workflows_list (the steps themselves are covered by browser.test.cjs)
    await p.ev(`(() => { window.__wf = []; window.arcnaveDesktop.browser.onWorkflows((l) => window.__wf.push(l.length)); return 1; })()`);
    await p.ev(`document.querySelector('.bp-rec-btn').click()`);
    await sleep(600);
    const recOn = await p.ev(`(async () => { const s = await window.arcnaveDesktop.browser.state(); return { on: s.recording.on, steps: s.recording.steps, strip: !document.querySelector('.bp-recbar').hidden, text: document.querySelector('.bp-recbar').textContent, pressed: document.querySelector('.bp-rec-btn').getAttribute('aria-pressed') }; })()`);
    check('W2 Record button starts recording (strip + pressed)', recOn.on && recOn.strip && recOn.pressed === 'true' && /Recording your steps/.test(recOn.text), recOn);
    const rBusy = await B({ target: 'pane', action: 'get_text' });
    check('W2 agent waits while the user records', rBusy.ok === false && /recording a workflow/.test(rBusy.error || ''), rBusy);
    await p.ev(`window.arcnaveDesktop.browser.navigate(${JSON.stringify(SITE + '/two')})`);
    await sleep(1200);
    await p.ev(`document.querySelector('.bp-rec-btn').click()`);
    await sleep(800);
    const named = await p.ev(`(() => { const i = document.querySelector('.bp-recform input'); return i ? { value: i.value, btn: document.querySelector('.bp-rec-btn').disabled } : null; })()`);
    check('W2 Stop asks for a name', !!named && named.value.length > 0 && named.btn === true, named);
    await p.ev(`(() => { document.querySelector('.bp-recform input').value = 'Two pages'; document.querySelector('.bp-recform button[type=submit]').click(); return 1; })()`);
    await sleep(800);
    const list = await p.ev('window.arcnaveDesktop.browser.workflows()');
    const saved = await p.ev(`document.querySelector('.bp-recbar').textContent`);
    check('W2 saved: workflows() lists it, the strip says so', list.length === 1 && list[0].name === 'Two pages' && list[0].steps >= 2 && list[0].source === 'pane' && /Saved "Two pages"/.test(saved), { list, saved });
    const full = await p.ev(`window.arcnaveDesktop.browser.workflow(${JSON.stringify(list[0] && list[0].id)})`);
    check('W2 workflow(id): steps with plain-language desc', full && full.steps[0].action === 'navigate' && full.steps.some((x) => x.url === SITE + '/two' && /^Go to /.test(x.desc)), full && full.steps);
    const bl = await B({ action: 'workflows_list' });
    check('W2 broker workflows_list in the app', bl.ok && bl.workflows.length === 1 && bl.workflows[0].id === list[0].id, bl);
    const rn = await p.ev(`window.arcnaveDesktop.browser.renameWorkflow(${JSON.stringify(list[0].id)}, 'Renamed')`);
    const del = await p.ev(`window.arcnaveDesktop.browser.deleteWorkflow(${JSON.stringify(list[0].id)})`);
    const after = await p.ev('window.arcnaveDesktop.browser.workflows()');
    const evs = await p.ev('window.__wf');
    check('W2 rename + delete + onWorkflows events', rn && rn.name === 'Renamed' && del === true && after.length === 0 && evs.join(',') === '1,1,0', { rn: rn && rn.name, del, evs });
    check('W2 workflows.json in userData', fs.existsSync(path.join(UD, 'workflows.json')));

    // W1 capture: the main page may photograph a part of its window; out-of-window rects and other frames are refused
    const cap = await p.ev(`window.arcnaveDesktop.capturePng({ x: 0, y: 0, width: 120, height: 60 })`);
    console.log(JSON.stringify({ measured: 'capturePng in a never-shown window', result: cap.ok ? 'picture ' + cap.width + 'x' + cap.height : 'error: ' + cap.error }));
    check('W1 capturePng: a PNG data URL, or "window is hidden" for a never-shown window',
      (cap.ok && /^data:image\/png;base64,/.test(cap.dataUrl) && cap.width >= 120) || (!cap.ok && /hidden or minimised/.test(cap.error)), cap.ok ? { w: cap.width, h: cap.height } : cap);
    const capOut = await p.ev(`window.arcnaveDesktop.captureToClipboard({ x: 99999, y: 99999, width: 10, height: 10 })`);
    check('W1 captureToClipboard: a rect outside the window is refused (clipboard untouched)', capOut.ok === false && /not inside the window/.test(capOut.error), capOut);
    const capBad = await p.ev(`window.arcnaveDesktop.capturePng({ x: 0, y: 0 })`);
    check('W1 capture: a rect without a size is refused', capBad.ok === false, capBad);
    const frameApi = await p.ev(`new Promise((res) => { const f = document.createElement('iframe'); f.setAttribute('sandbox', 'allow-scripts');
      f.srcdoc = '<script>parent.postMessage(typeof window.arcnaveDesktop, "*")<\/script>';
      window.addEventListener('message', function h(e) { if (e.source === f.contentWindow) { window.removeEventListener('message', h); f.remove(); res(e.data); } });
      document.body.append(f); setTimeout(() => res('timeout'), 3000); })`);
    check('W1 a sandboxed visual has no desktop API', frameApi === 'undefined', frameApi);

    // W3 (measured): links opened from a visual. The chat's visuals are sandbox="allow-scripts" (no allow-popups), so
    // Chromium refuses window.open inside them before main.cjs's setWindowOpenHandler runs; a frame that had
    // allow-popups would reach the same handler, which already follows "Open links in" (openLink)
    await p.ev(`window.arcnaveDesktop.browser.setSettings({ openLinksIn: 'pane' })`);
    const tabs0 = (await p.ev('window.arcnaveDesktop.browser.state()')).tabs.length;
    const openFrom = (sb, u) => p.ev(`new Promise((res) => { const f = document.createElement('iframe'); f.setAttribute('sandbox', ${JSON.stringify(sb)});
      f.srcdoc = '<script>let w = null; try { w = window.open(${JSON.stringify(u)}); } catch (e) {} parent.postMessage(w === null ? "null" : "window", "*")<\\/script>';
      window.addEventListener('message', function h(e) { if (e.source === f.contentWindow) { window.removeEventListener('message', h); f.remove(); res(e.data); } });
      document.body.append(f); setTimeout(() => res('timeout'), 3000); })`);
    const w3a = await openFrom('allow-scripts', SITE + '/fromvisual');
    await sleep(1200);
    const tabs1 = (await p.ev('window.arcnaveDesktop.browser.state()')).tabs;
    const w3b = await openFrom('allow-scripts allow-popups', SITE + '/frompopups');
    await sleep(1500);
    const tabs2 = (await p.ev('window.arcnaveDesktop.browser.state()')).tabs;
    console.log(JSON.stringify({ measured: 'W3 window.open from sandboxed frames', chatSandbox: { open: w3a, newTabs: tabs1.length - tabs0 },
      withAllowPopups: { open: w3b, reachedPane: tabs2.some((t) => /frompopups/.test(t.url)) } }));
    check('W3 measured: a chat-style sandboxed visual cannot open a window', w3a === 'null' && tabs1.length === tabs0, { w3a, tabs: tabs1.length - tabs0 });
    await p.ev(`window.arcnaveDesktop.browser.setSettings({ openLinksIn: 'system' })`);

    // E8: microphone yes, camera no, for the app's own page
    const mic = await p.ev(`navigator.mediaDevices.getUserMedia({ audio: true }).then((s) => { s.getTracks().forEach((t) => t.stop()); return 'granted'; }, (e) => e.name)`);
    const cam = await p.ev(`navigator.mediaDevices.getUserMedia({ video: true }).then((s) => { s.getTracks().forEach((t) => t.stop()); return 'granted'; }, (e) => e.name)`);
    const geo = await p.ev(`new Promise((r) => navigator.geolocation.getCurrentPosition(() => r('granted'), (e) => r('code ' + e.code), { timeout: 3000 }))`);
    const notif = await p.ev('Notification.permission');
    check('E8: microphone allowed (or no device)', mic === 'granted' || mic === 'NotFoundError', mic);
    check('E8: camera refused', cam === 'NotAllowedError', cam);
    check('E8: location refused', geo === 'code 1', geo);
    check('E8: notifications still allowed', notif === 'granted', notif);

    // E7: close while a run is going -> hidden to the tray, process still alive
    await p.ev(`fetch('/api/auth/login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: '{}' }).then((r) => r.status)`);
    running = true;
    const hw = (traceLog().find((t) => t[0] === 'hwnd') || [])[1];
    await closeWindow(hw);
    await sleep(2500);
    check('E7: X while a run is going -> tray + notice, app keeps running', !exited && traceLog().some((t) => t[0] === 'tray')
      && traceLog().some((t) => t[0] === 'notify' && /still working/.test(t[1])), { exited, trace: traceLog() });
    running = false;
    await sleep(6000);
    check('E7: run ended -> "finished" notice, still in the tray', !exited && traceLog().some((t) => t[0] === 'notify' && /finished/.test(t[1])), traceLog());
    // open it again (the tray's Open = second instance path is the same show()), then close with nothing running
    // -> the app quits as before
    await closeWindow(hw);
    for (let i = 0; i < 20 && !exited; i++) await sleep(500);
    check('E7: closing with nothing running quits', exited);
    check('broker file deleted on quit', !fs.existsSync(brokerFile));
    p.close();
  } catch (e) {
    check('no exception', false, String((e && e.stack) || e));
  }
  if (el && !exited) { try { spawn('taskkill', ['/pid', String(el.pid), '/t', '/f']); } catch { /* gone */ } }
  fake.close(); site.close();
  const failed = results.filter((x) => !x.ok);
  console.log('RESULT ' + (failed.length ? 'fail ' + failed.map((x) => x.name).join(', ') : 'pass') + ` (${results.length - failed.length}/${results.length})`);
  setTimeout(() => process.exit(failed.length ? 1 : 0), 300);
})();
