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

const DEFAULTS = { root: 'D:\\arcnave', harnessPort: 47900, bridgePort: 47866, modelPort: 18000 };

class Local {
  constructor(cfg = {}) {
    this.c = { ...DEFAULTS, ...cfg };
    this.procs = [];
    this.url = `http://127.0.0.1:${this.c.bridgePort}/api/health`;
  }

  static available(cfg = {}) {
    const root = (cfg && cfg.root) || DEFAULTS.root;
    return fs.existsSync(path.join(root, '.venv', 'Scripts', 'python.exe')) && fs.existsSync(path.join(root, 'harness', 'harness', 'api.py'));
  }

  get origin() { return `http://127.0.0.1:${this.c.bridgePort}`; }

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
    if (await open(this.c.bridgePort)) return true;
    await freeOwn(this.c);                      // a harness or bridge left by a crashed app holds the ports
    const r = this.c.root, py = path.join(r, '.venv', 'Scripts', 'python.exe');
    const data = this.c.dataDir || path.join(r, 'data');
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
    this.procs.push(spawn(py, ['-m', 'harness.api'], {
      cwd: path.join(r, 'harness'), windowsHide: true, stdio: ['ignore', log('harness.log'), log('harness.log')],
      env: this.env({ ARCNAVE_CONFIG: path.join(r, 'harness', 'config.desktop.yaml'), ARCNAVE_DATA_DIR: path.join(data, 'harness'),
        ARCNAVE_API_TOKEN: token, ARCNAVE_PORT: String(this.c.harnessPort), ARCNAVE_HOST: '127.0.0.1',
        ARCNAVE_LLM_BASE_URL: modelUrl }),   // the model tunnel (vm.cjs model mode) or the HTTPS link
    }));
    // ready = the port accepts connections; /health also probes the model and is slow while the VM tunnel is off
    if (!(await waitOpen(this.c.harnessPort, 60000))) return false;
    this.procs.push(spawn(py, ['harness_bridge.py', String(this.c.bridgePort)], {
      cwd: path.join(r, 'bridge'), windowsHide: true, stdio: ['ignore', log('bridge.log'), log('bridge.log')],
      env: this.env({ BRIDGE_HARNESS_URL: `http://127.0.0.1:${this.c.harnessPort}`, BRIDGE_HARNESS_TOKEN: token,
        BRIDGE_USER: 'owner', BRIDGE_PASSWORD: this.password,
        BRIDGE_LLM_URL: modelUrl, BRIDGE_LLM_KEY_FILE: keyFile, ARCNAVE_DATA_DIR: path.join(data, 'harness'),
        BRIDGE_DATA: path.join(data, 'bridge'), BRIDGE_WEB: path.join(data, 'web'), BRIDGE_SAFETY_PATH: path.join(r, 'safety') }),
    }));
    return waitOpen(this.c.bridgePort, 60000);
  }

  stop() {
    for (const p of this.procs) {
      // the venv python.exe starts the real interpreter as a child: end the whole tree
      if (process.platform === 'win32') spawn('taskkill', ['/pid', String(p.pid), '/t', '/f'], { windowsHide: true });
      else p.kill('SIGTERM');
    }
    this.procs = [];
  }
}

/** End a harness or bridge an earlier app run left behind: the python process listening on our ports (and its venv
 *  launcher parent), only when it is a harness/bridge process. */
function freeOwn(c) {
  if (process.platform !== 'win32') return Promise.resolve();
  const ps = `Get-NetTCPConnection -State Listen -LocalPort ${c.harnessPort},${c.bridgePort} -ErrorAction SilentlyContinue | ForEach-Object {
    $p = Get-CimInstance Win32_Process -Filter "ProcessId=$($_.OwningProcess)"
    if ($p -and $p.Name -eq 'python.exe' -and ($p.CommandLine -like '*harness.api*' -or $p.CommandLine -like '*harness_bridge.py*')) {
      Stop-Process -Id $p.ProcessId -Force -ErrorAction SilentlyContinue
      $q = Get-CimInstance Win32_Process -Filter "ProcessId=$($p.ParentProcessId)"
      if ($q -and $q.Name -eq 'python.exe') { Stop-Process -Id $q.ProcessId -Force -ErrorAction SilentlyContinue }
    } }`;
  return new Promise((r) => { const p = spawn('powershell', ['-NoProfile', '-Command', ps], { windowsHide: true }); p.on('close', r); p.on('error', r); });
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

module.exports = { Local };
