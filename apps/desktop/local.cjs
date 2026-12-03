// Local harness for the desktop app: the agent's tools run on this computer, in the folder the user chose, the way Claude
// Code works (the model runs elsewhere, the tools run here). Two processes from the local copy (default D:\arcnave,
// see its README): the harness (native backend: Git Bash in the folder, approvals instead of a sandbox) and the bridge
// (the UI API the app's pages call). The model is the VM's vLLM through the tunnel (vm.cjs, model mode, local :18000).
'use strict';
const { spawn } = require('node:child_process');
const crypto = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');
const net = require('node:net');

/** Resolve local runtime root cleanly without hardcoded machine paths (PKG-02, M-14). */
function defaultRoot() {
  if (process.env.ARCNAVE_ROOT) return path.resolve(process.env.ARCNAVE_ROOT);
  if (process.resourcesPath && (
    fs.existsSync(path.join(process.resourcesPath, 'bridge')) ||
    fs.existsSync(path.join(process.resourcesPath, 'harness')) ||
    fs.existsSync(path.join(process.resourcesPath, 'tools', 'arc-harness'))
  )) {
    return process.resourcesPath;
  }
  return path.resolve(__dirname, '..', '..');
}

/** Validate TCP port is a safe integer in 1..=65535 (SEC-15). */
function validatePort(val, fallback) {
  const n = Number(val);
  if (Number.isInteger(n) && n >= 1 && n <= 65535) return n;
  if (fallback !== undefined) return fallback;
  throw new Error(`Invalid TCP port: ${val}`);
}

function findPython(root) {
  const candidates = process.platform === 'win32'
    ? [path.join(root, '.venv', 'Scripts', 'python.exe'), path.join(root, 'python', 'python.exe')]
    : [path.join(root, '.venv', 'bin', 'python3'), path.join(root, '.venv', 'bin', 'python')];
  return candidates.find((p) => fs.existsSync(p)) || candidates[0];
}

function findHarnessExe(root) {
  const name = process.platform === 'win32' ? 'arc-harness.exe' : 'arc-harness';
  const candidates = [
    path.join(root, 'tools', 'arc-harness', name),
    path.join(root, 'harness', 'target', 'release', name),
    path.join(root, name),
  ];
  return candidates.find((p) => fs.existsSync(p)) || candidates[0];
}

const DEFAULTS = { harnessPort: 47900, bridgePort: 47866, modelPort: 18000 };
// 2026-11-29 audit H4: the harness, bridge and model adapter had no exit handler, so one that died stayed dead until the
// app was restarted. Electron crash-reporting tutorial ("Reacting to crashes at runtime",
// electronjs.org/docs/latest/tutorial/crash-reporting): log the reason and exit code and restart, with a counter that
// allows at most 3 restarts and drops by one 60 s after each crash ("don't retry forever"). Electron's
// child-process-gone covers only Chromium's own processes, not child_process.spawn children, so each sidecar gets its
// own 'exit' handler here (Node child_process docs: 'exit' gives code and signal; 'error' when it cannot start).
const MAX_RESTARTS = 3;
const RESTART_WINDOW_MS = 60000;

class Local {
  /** cfg = config.json "local"; opts.onState({name, state: 'restarted'|'failed', code, signal}) hears about sidecars. */
  constructor(cfg = {}, opts = {}) {
    this.c = { root: defaultRoot(), ...DEFAULTS, ...cfg };
    this.c.harnessPort = validatePort(this.c.harnessPort, DEFAULTS.harnessPort);
    this.c.bridgePort = validatePort(this.c.bridgePort, DEFAULTS.bridgePort);
    this.c.modelPort = validatePort(this.c.modelPort, DEFAULTS.modelPort);
    this.sups = [];                               // supervised sidecars: {name, child, crashes, gaveUp}
    this.stopping = false;
    this.onState = typeof opts.onState === 'function' ? opts.onState : () => {};
    this.url = `http://127.0.0.1:${this.c.bridgePort}/api/health`;
  }

  /** One line in the sidecar's own log (data folder), next to what the process itself wrote. */
  note(file, text) {
    try { fs.appendFileSync(path.join(Local.dataDir(this.c), file), `[arcnave ${new Date().toISOString()}] ${text}\n`); } catch { /* no folder */ }
  }

  /** Start `run()` (returns a ChildProcess) and restart it when it exits on its own (audit H4, source above). */
  supervise(name, run, logFile) {
    const s = { name, child: null, crashes: 0, gaveUp: false };
    const go = () => {
      const p = run();
      s.child = p;
      p.on('error', (err) => {
        this.note(logFile, `${name} could not start: ${err && err.message}`);
        if (s.child === p && !p.pid) { s.child = null; s.gaveUp = true; this.onState({ name, state: 'failed', error: String(err && err.message) }); }
      });
      p.on('exit', (code, signal) => {
        if (s.child !== p) return;
        s.child = null;
        if (this.stopping || s.gaveUp) return;     // the app is quitting, or start() gave up on it
        s.crashes += 1;
        const t = setTimeout(() => { s.crashes = Math.max(0, s.crashes - 1); }, RESTART_WINDOW_MS);
        if (t.unref) t.unref();
        const again = s.crashes <= MAX_RESTARTS;
        this.note(logFile, `${name} exited (code ${code}, signal ${signal}); ` +
          (again ? `restarting (${s.crashes} of ${MAX_RESTARTS} within ${RESTART_WINDOW_MS / 1000} s)` : `not restarting: it stopped ${s.crashes} times within ${RESTART_WINDOW_MS / 1000} s`));
        if (!again) { s.gaveUp = true; this.onState({ name, state: 'failed', code, signal }); return; }
        go();
        this.onState({ name, state: 'restarted', code, signal, count: s.crashes });
      });
    };
    go();
    this.sups.push(s);
    return s;
  }

  static available(cfg = {}) {
    const root = (cfg && cfg.root) || defaultRoot();
    const exe = findHarnessExe(root);
    if (fs.existsSync(exe)) return true;
    const py = findPython(root);
    return fs.existsSync(py) && fs.existsSync(path.join(root, 'harness', 'harness', 'api.py'));
  }

  /** The data folder (config "local": {"dataDir"}, default <root>/data); the harness's own is <dataDir>/harness. */
  static dataDir(cfg = {}) { return (cfg && cfg.dataDir) || path.join((cfg && cfg.root) || defaultRoot(), 'data'); }

  get origin() { return `http://127.0.0.1:${this.c.bridgePort}`; }

  /** Where the new app is served (the harness itself), once start() has set ui = 'new'. */
  get harnessOrigin() { return `http://127.0.0.1:${this.c.harnessPort}`; }

  env(extra) {
    const r = this.c.root;
    const poppler = path.join(r, 'tools', 'poppler');
    let bin = '';
    try {   // tools\poppler\poppler-<version>\Library\bin
      const v = fs.readdirSync(poppler).find((d) => fs.existsSync(path.join(poppler, d, 'Library', 'bin', 'pdfinfo.exe')));
      if (v) bin = path.join(poppler, v, 'Library', 'bin');
    } catch { /* no poppler: PDF page tools report it */ }
    const PATH = [bin, process.env.PATH || process.env.Path || ''].filter(Boolean).join(path.delimiter);
    const env = { ...process.env, PYTHONUTF8: '1', PYTHONIOENCODING: 'utf-8', ...extra };
    delete env.Path;
    env.PATH = PATH;
    return env;
  }

  /** Start harness + bridge (or attach when the bridge already answers). Resolves true when the bridge is up. */
  async start() {
    // the old UI attaches to a bridge that is already up; the new app has no bridge and always starts its own harness
    if (this.c.ui === 'old' && await open(this.c.bridgePort)) return true;
    // a harness or bridge left by a crashed app holds the ports. The PowerShell check costs ~2 s (measured 2026-11-18,
    // most of the time the window stayed blank), so it runs only when one of the ports is actually taken
    if (await open(this.c.harnessPort) || await open(this.c.bridgePort)) await freeOwn(this.c);
    const r = this.c.root, py = findPython(r);
    const data = Local.dataDir(this.c);
    fs.mkdirSync(path.join(data, 'harness'), { recursive: true });
    fs.mkdirSync(path.join(data, 'web'), { recursive: true });   // the bridge serves a UI folder; the app ships its own (serve.cjs)
    const token = crypto.randomBytes(24).toString('hex');
    // ARCNAVE 2026-11-07 (audit F24): the bridge's sign-in used the fixed test password, so any local process could
    // sign in and start runs in any folder. A random per-launch password, like the harness token above; the window
    // gets it over IPC (main.cjs auth:local) and signs in by itself (Electron: secrets reach the page only through
    // the context bridge).
    this.password = crypto.randomBytes(18).toString('base64url');
    const log = (n) => fs.openSync(path.join(data, n), 'a');
    // 2026-11-12: config.json "local": {"modelUrl": "https://<ip>.sslip.io/v1", "modelKeyFile": "~/.arcnave/model_api_key"}
    // = the VM's HTTPS link (Caddy + key) instead of the IAP tunnel (measured: new connection 1.7 s vs 2.8 s). Unset =
    // the tunnel as before. The harness reads the key through llm.api_key_file; the bridge (chat titles) through
    // BRIDGE_LLM_KEY_FILE.
    const modelUrl = this.c.modelUrl || `http://127.0.0.1:${this.c.modelPort}/v1`;
    const keyFile = this.c.modelKeyFile ? this.c.modelKeyFile.replace(/^~(?=[\\/])/, require('node:os').homedir()) : '';
    const exe = findHarnessExe(r);
    const hasPy = fs.existsSync(py);
    const adapter = path.join(r, 'tools', 'model-adapter', 'adapter.py');
    const adapterPort = this.c.adapterPort || 18100;
    if (!(await open(adapterPort))) {
      if (this.c.adapter !== 'python' && fs.existsSync(exe) && this.c.adapterUpstreamUrl) {
        const ao = { cwd: path.join(r, 'harness'), windowsHide: true,
          stdio: ['ignore', log('adapter.log'), log('adapter.log')],
          env: this.env({ ADAPTER_HOST: '127.0.0.1', ADAPTER_PORT: String(adapterPort), ADAPTER_UPSTREAM_URL: this.c.adapterUpstreamUrl }) };
        this.supervise('adapter', () => spawn(exe, ['adapter'], ao), 'adapter.log');
      } else if (hasPy && fs.existsSync(adapter)) {
        const akey = (this.c.anthropicKeyFile || '~/.arcnave/anthropic_api_key_desktop').replace(/^~(?=[\\/])/, require('node:os').homedir());
        const ao = { cwd: path.dirname(adapter), windowsHide: true,
          stdio: ['ignore', log('adapter.log'), log('adapter.log')], env: this.env({ ANTHROPIC_KEY_FILE: akey }) };
        this.supervise('adapter', () => spawn(py, [adapter, String(adapterPort)], ao), 'adapter.log');   // audit H4
      }
    }
    const henv = { ARCNAVE_CONFIG: path.join(r, 'harness', 'config.desktop.yaml'), ARCNAVE_DATA_DIR: path.join(data, 'harness'),
      ARCNAVE_API_TOKEN: token, ARCNAVE_PORT: String(this.c.harnessPort), ARCNAVE_HOST: '127.0.0.1',
      ARCNAVE_LLM_BASE_URL: modelUrl,   // the model tunnel (vm.cjs model mode) or the HTTPS link
      ARCNAVE_ROOT: path.join(r, 'harness'),
      // 2026-11-28: the app's browser broker (browser.cjs) writes {port, token, pid} here; the harness's browser tool
      // reads it for each call (the file is gone when the app is closed)
      ARCNAVE_BROWSER_BROKER: path.join(data, 'harness', 'browser-broker.json') };
    const hopts = () => ({ cwd: path.join(r, 'harness'), windowsHide: true, stdio: ['ignore', log('harness.log'), log('harness.log')], env: this.env(henv) });
    // Rust arc-harness ships native safety screening built in (crate::safety), so newUi needs only the UI folder.
    const uiDir = path.join(r, 'tools', 'arc-harness', 'ui');
    const newUi = this.c.ui === 'new' && fs.existsSync(path.join(uiDir, 'index.html'));
    this.harness = '';
    this.ui = 'old';
    this.token = token;
    if (!fs.existsSync(exe)) { this.note('harness.log', `no harness at ${exe}`); return false; }
    if (!newUi) {
      // The classic UI signs in through /api/auth/login and loads saved chats through
      // /api/threads. Keep its Python bridge by default when that bridge is available.
      const usePyBridge = (this.c.bridge ?? 'python') === 'python' && hasPy && fs.existsSync(path.join(r, 'bridge', 'harness_bridge.py'));
      if (usePyBridge) {
        const bo = { cwd: path.join(r, 'bridge'), windowsHide: true, stdio: ['ignore', log('bridge.log'), log('bridge.log')],
          env: this.env({ BRIDGE_HARNESS_URL: `http://127.0.0.1:${this.c.harnessPort}`, BRIDGE_HARNESS_TOKEN: token,
            BRIDGE_USER: 'owner', BRIDGE_PASSWORD: this.password,
            BRIDGE_LLM_URL: modelUrl, BRIDGE_LLM_KEY_FILE: keyFile, ARCNAVE_DATA_DIR: path.join(data, 'harness'),
            BRIDGE_DATA: path.join(data, 'bridge'), BRIDGE_WEB: path.join(data, 'web'), BRIDGE_SAFETY_PATH: path.join(r, 'safety') }) };
        this.supervise('bridge', () => spawn(py, ['harness_bridge.py', String(this.c.bridgePort)], bo), 'bridge.log');   // audit H4
      } else {
        const webRoot = fs.existsSync(path.join(r, 'web', 'harness')) ? path.join(r, 'web', 'harness') : path.join(r, 'apps', 'web', 'harness');
        const studentWebRoot = fs.existsSync(path.join(r, 'web')) ? path.join(r, 'web') : path.join(r, 'apps', 'web');
        const bo = { cwd: path.join(r, 'harness'), windowsHide: true, stdio: ['ignore', log('bridge.log'), log('bridge.log')],
          env: this.env({
            ARCNAVE_CONFIG: path.join(r, 'harness', 'config.desktop.yaml'),
            ARCNAVE_DATA_DIR: path.join(data, 'harness'),
            ARCNAVE_API_TOKEN: token,
            BRIDGE_HOST: '127.0.0.1',
            BRIDGE_PORT: String(this.c.bridgePort),
            HARNESS_URL: `http://127.0.0.1:${this.c.harnessPort}`,
            BRIDGE_USER: 'owner',
            BRIDGE_PASSWORD: this.password,
            BRIDGE_DATA_DIR: path.join(data, 'bridge'),
            BRIDGE_WEB_ROOT: webRoot,
            BRIDGE_STUDENT_WEB_ROOT: studentWebRoot,
          }) };
        this.supervise('bridge', () => spawn(exe, ['bridge'], bo), 'bridge.log');   // audit H4
      }
    }
    const o = hopts();
    if (newUi) o.env = this.env({ ...henv, ARCNAVE_UI_DIR: uiDir });
    const h = this.supervise('harness', () => spawn(exe, ['serve'], o), 'harness.log');   // audit H4
    // ready = the port accepts connections (a start-up crash is restarted by supervise and still counts here)
    if (!(await waitOpen(this.c.harnessPort, 20000))) {
      h.gaveUp = true;
      if (h.child) killTree(h.child);
      this.note('harness.log', 'harness did not open its port within 20 s');
      return false;
    }
    this.harness = 'rust';
    if (newUi) { this.ui = 'new'; return true; }
    return waitOpen(this.c.bridgePort, 60000);
  }

  stop() {
    this.stopping = true;                         // audit H4: exits from here on are the app quitting, not crashes
    for (const s of this.sups) { s.gaveUp = true; if (s.child) killTree(s.child); }
    this.sups = [];
  }
}

// the venv python.exe starts the real interpreter as a child: end the whole tree
function killTree(p) {
  if (process.platform === 'win32') spawn('taskkill', ['/pid', String(p.pid), '/t', '/f'], { windowsHide: true });
  else p.kill('SIGTERM');
}

/** End a harness or bridge an earlier app run left behind: the arc-harness.exe or python process listening on our ports (and its venv
 *  launcher parent), only when it is a harness/bridge process. */
function freeOwn(c) {
  if (process.platform !== 'win32') return Promise.resolve();
  const hPort = validatePort(c.harnessPort, DEFAULTS.harnessPort);
  const bPort = validatePort(c.bridgePort, DEFAULTS.bridgePort);
  const ps = `Get-NetTCPConnection -State Listen -LocalPort ${hPort},${bPort} -ErrorAction SilentlyContinue | ForEach-Object {
    $p = Get-CimInstance Win32_Process -Filter "ProcessId=$($_.OwningProcess)"
    if ($p -and (($p.Name -eq 'arc-harness.exe' -and $p.CommandLine -like '*serve*') -or ($p.Name -eq 'python.exe' -and ($p.CommandLine -like '*harness.api*' -or $p.CommandLine -like '*harness_bridge.py*')))) {
      Stop-Process -Id $p.ProcessId -Force -ErrorAction SilentlyContinue
      $q = Get-CimInstance Win32_Process -Filter "ProcessId=$($p.ParentProcessId)"
      if ($q -and $q.Name -eq 'python.exe') { Stop-Process -Id $q.ProcessId -Force -ErrorAction SilentlyContinue }
    } }`;
  return new Promise((r) => { const p = spawn('powershell', ['-NoProfile', '-Command', ps], { shell: false, windowsHide: true }); p.on('close', r); p.on('error', r); });
}

function open(port) {
  return new Promise((resolve) => {
    const s = net.connect({ host: '127.0.0.1', port });
    const done = (ok) => { s.destroy(); resolve(ok); };
    s.once('connect', () => done(true));
    s.once('error', () => done(false));
    s.setTimeout(1500, () => done(false));
  });
}
async function waitOpen(port, ms) {
  const end = Date.now() + ms;
  while (Date.now() < end) { if (await open(port)) return true; await new Promise((r) => setTimeout(r, 400)); }
  return false;
}

module.exports = { Local, defaultRoot, validatePort };
