// VM on/off for the desktop app: start the GCE VM, make sure vLLM + harness + bridge run on it, open the IAP tunnel to the
// bridge (:8766), and the reverse. Model mode (the local harness, local.cjs): only vLLM is needed on the VM, and the tunnel
// goes to it (local 127.0.0.1:18000 -> VM :8000); the VM's own harness and bridge are left as they are. Only gcloud commands the owner already uses (memory: harness-on-vm, gcloud-tunnel-numpy).
// The VM is shared with other sessions: "off" closes the tunnel by default; stopping the VM is a separate, confirmed step.
'use strict';
const { spawn } = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const http = require('node:http');

const DEFAULTS = {
  // 2026-11-12: arcnave-train-v4 (arcnave-train-5959) lost billing; new model VM in a new account. us-central1 SPOT
  // RTX PRO 6000 was preempted/stocked out; v5 (us-west4-a) then stocked out on start, so v6 = its disk snapshot in
  // us-central1-b, serving Qwen3.8-27B.
  name: 'arcnave-model-v6', project: 'arcnave-model-1112', zone: 'us-central1-b',
  account: 'sabarisv06@gmail.com', user: 'sabarivigneshs_arcnave_in', port: 8766,
};

// On the VM: nothing if the bridge answers; only harness + bridge if vLLM already serves (start_live.sh would start a
// second vLLM on a busy GPU); else the whole ~/start_live.sh. Lines starting with "@@" are progress for the app.
const REMOTE = `
if curl -sf -m 3 -o /dev/null http://127.0.0.1:8766/harness/; then echo "@@ Arcnave is already running on the VM"; echo LIVE_DONE; exit 0; fi
if curl -sf -m 3 -o /dev/null http://127.0.0.1:8000/v1/models; then
  echo "@@ Model is up; starting the harness and the bridge"
  grep -v 'vllm-qwen38.sh' ~/start_live.sh | bash
else
  echo "@@ Starting the model (this takes a few minutes)"
  bash ~/start_live.sh
fi`;

// Model mode: the VM's startup script (scripts/vm-startup-qwen38fn.sh) starts the qwen38-tp1 container at boot; start it
// here only when the model does not answer and the container is not running
const REMOTE_MODEL = `
if curl -sf -m 3 -o /dev/null http://127.0.0.1:8000/v1/models; then echo "@@ The model is already running"; echo LIVE_DONE; exit 0; fi
echo "@@ Starting the model (this takes a few minutes)"
sudo docker start qwen38-tp1 > /dev/null 2>&1
for i in $(seq 160); do curl -sf -m 3 localhost:8000/v1/models >/dev/null && { echo "vLLM READY $((i*5))s"; echo LIVE_DONE; exit 0; }; sleep 5; done
echo "@@ The model did not start (see sudo docker logs qwen38-tp1 on the VM)"`;

class Vm {
  constructor(cfg = {}, onState = () => {}) {
    this.c = { ...DEFAULTS, ...cfg };
    this.model = !!this.c.model;
    this.lport = this.model ? (this.c.modelPort || 18000) : this.c.port;     // local end of the tunnel
    this.rport = this.model ? 8000 : this.c.port;                            // VM end
    this.url = this.model ? `http://127.0.0.1:${this.lport}/v1/models` : `http://127.0.0.1:${this.c.port}/harness/`;
    this.onState = onState;
    this.state = { state: 'off', step: '' };
    this.tunnel = null;
    this.busy = false;
    this.watch = null;
    this.misses = 0;
  }

  set(state, step = '', extra = {}) { this.state = { state, step, ...extra }; this.onState(this.state); }

  env() {
    // the tunnel-only NumPy venv makes IAP uploads faster; fine without it
    const py = path.join(os.homedir(), '.gcloud-tunnel-py', 'Scripts', 'python.exe');
    return fs.existsSync(py) ? { ...process.env, CLOUDSDK_PYTHON: py, CLOUDSDK_PYTHON_SITEPACKAGES: '1' } : process.env;
  }

  base() { return ['--project', this.c.project, '--zone', this.c.zone, '--account', this.c.account]; }

  /** gcloud with args; resolves {code, out, err}. onLine gets each stdout line. */
  gcloud(args, { onLine, timeout = 0 } = {}) {
    return new Promise((resolve) => {
      // gcloud is gcloud.cmd on Windows, which needs a shell; every arg is quoted, none holds a double quote
      const cmd = ['gcloud', ...args.map((a) => (/^[\w@.:=\/-]+$/.test(a) ? a : `"${a}"`))].join(' ');
      const p = spawn(cmd, { shell: true, windowsHide: true, env: this.env() });
      let out = '', err = '', buf = '';
      p.stdout.on('data', (d) => {
        out += d; buf += d;
        let i;
        while ((i = buf.indexOf('\n')) >= 0) { const line = buf.slice(0, i).trim(); buf = buf.slice(i + 1); if (line && onLine) onLine(line); }
      });
      p.stderr.on('data', (d) => { err += d; });
      const t = timeout ? setTimeout(() => kill(p), timeout) : null;
      p.on('close', (code) => { if (t) clearTimeout(t); resolve({ code, out, err }); });
      p.on('error', (e) => resolve({ code: -1, out, err: String(e) }));
    });
  }

  async vmStatus() {
    const r = await this.gcloud(['compute', 'instances', 'describe', this.c.name, ...this.base(), '--format=value(status)'], { timeout: 60000 });
    return r.code === 0 ? r.out.trim() : null;
  }

  async status() {
    if (await ping(this.url)) { if (this.state.state !== 'on') this.set('on', 'Connected'); return this.state; }
    if (this.busy) return this.state;
    const s = await this.vmStatus();
    this.set('off', s ? `VM is ${s.toLowerCase()}` : 'VM status unknown (gcloud sign-in?)', { vm: s });
    return this.state;
  }

  async start() {
    if (this.busy) return this.state;
    this.busy = true;
    try {
      if (await ping(this.url)) { this.set('on', 'Connected'); return this.state; }
      this.set('starting', 'Checking the VM');
      let s = await this.vmStatus();
      if (!s) throw new Error(authHint('Could not read the VM status.'));
      if (s !== 'RUNNING') {
        this.set('starting', 'Starting the VM');
        const r = await this.gcloud(['compute', 'instances', 'start', this.c.name, ...this.base()], { timeout: 600000 });
        if (r.code !== 0) throw new Error(authHint(lastLine(r.err) || 'The VM did not start.'));
        s = 'RUNNING';
      }
      this.set('starting', this.model ? 'Starting the model on the VM' : 'Starting Arcnave on the VM');
      const b64 = Buffer.from(this.model ? REMOTE_MODEL : REMOTE).toString('base64');
      let ok = false;
      for (let attempt = 0; attempt < 6 && !ok; attempt++) {     // ssh is refused for a while right after boot
        const r = await this.gcloud(['compute', 'ssh', `${this.c.user}@${this.c.name}`, ...this.base(), '--tunnel-through-iap',
          '--command', `echo ${b64} | base64 -d | bash`], {
          timeout: 1200000,
          onLine: (l) => {
            if (l.startsWith('@@ ')) this.set('starting', l.slice(3));
            else if (/vLLM READY/.test(l)) this.set('starting', 'Model is ready; starting the harness');
          },
        });
        ok = r.code === 0 && r.out.includes('LIVE_DONE');
        if (!ok) {
          if (/auth|credential|login/i.test(r.err)) throw new Error(authHint(lastLine(r.err)));
          this.set('starting', 'Waiting for the VM to accept a connection');
          await sleep(15000);
        }
      }
      if (!ok) throw new Error('Could not start Arcnave on the VM (ssh failed).');
      this.set('starting', 'Opening the tunnel');
      await this.freeStaleTunnels();
      this.openTunnel();
      if (!(await waitFor(this.url, 90000))) throw new Error(this.model ? 'The tunnel opened but the model did not answer.' : 'The tunnel opened but Arcnave did not answer.');
      this.set('on', 'Connected');
    } catch (e) {
      this.closeTunnel();
      this.set('error', e.message || String(e));
    } finally { this.busy = false; }
    return this.state;
  }

  /** Close tunnels to this port left from earlier (a manual tunnel, or one whose VM was stopped). Seen 2026-11-01: a dead
   *  tunnel kept 127.0.0.1:8766, the new one could bind only ::1, and the app's requests went to the dead one. */
  async freeStaleTunnels() {
    if (process.platform !== 'win32') return;
    const pat = `*-L*${this.lport}:127.0.0.1:${this.rport}*`;
    const iap = `*start-iap-tunnel*--local-host-port=127.0.0.1:${this.lport}*`;
    const ps = `Get-CimInstance Win32_Process | Where-Object { ($_.CommandLine -like '${pat}' -or $_.CommandLine -like '${iap}') -and $_.Name -match '^(putty|ssh|plink|python|cmd)' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }`;
    await new Promise((r) => { const p = spawn('powershell', ['-NoProfile', '-Command', ps], { windowsHide: true }); p.on('close', r); p.on('error', r); });
    await sleep(800);
  }

  openTunnel() {
    this.closeTunnel();
    // Model mode: Google's IAP TCP forwarding (gcloud compute start-iap-tunnel), one IAP connection per TCP connection.
    // The ssh -L tunnel carried every request inside one PuTTY stream and stalled under parallel requests (2026-11-01:
    // 6 image requests at once, 2 answered and 4 hung until the timeout; start-iap-tunnel: 12/12 in 7 s). Needs the
    // firewall rule allow-iap-vllm (tcp:8000 from IAP's 35.235.240.0/20 only). Bridge mode keeps ssh -L: the VM's bridge
    // listens on 127.0.0.1 only.
    // bind IPv4 explicitly (ssh -L bind_address:port:host:hostport): the local proxy connects to 127.0.0.1
    const args = this.model
      ? ['compute', 'start-iap-tunnel', this.c.name, String(this.rport), `--local-host-port=127.0.0.1:${this.lport}`, ...this.base()]
      : ['compute', 'ssh', `${this.c.user}@${this.c.name}`, ...this.base(), '--tunnel-through-iap', '--',
        '-L', `127.0.0.1:${this.lport}:127.0.0.1:${this.rport}`, '-N'];
    // gcloud runs PuTTY on Windows, which takes no OpenSSH -o keepalive options: a tunnel that hangs after the network
    // drops is caught by the watchdog below (two failed checks, 20 s apart) and opened again
    const p = spawn(['gcloud', ...args].join(' '), { shell: true, windowsHide: true, env: this.env(), stdio: 'ignore' });
    this.tunnel = p;
    p.on('exit', () => {
      if (this.tunnel !== p) return;
      this.tunnel = null;
      if (this.state.state === 'on' || this.state.state === 'reconnecting') this.reconnect();
    });
    this.startWatch();
  }

  /** autossh's practice: when the tunnel dies or stops answering, open it again (with a growing wait), as long as the
   *  user left the switch on. */
  async reconnect() {
    if (this.busy || this.reconnecting) return;
    this.reconnecting = true;
    try {
      for (let i = 0; i < 40; i++) {
        this.set('reconnecting', 'Connection lost; reconnecting');
        await sleep(Math.min(30000, 3000 * (i + 1)));
        if (this.state.state !== 'reconnecting') return;          // the user turned it off meanwhile
        await this.freeStaleTunnels();
        this.openTunnel();
        if (await waitFor(this.url, 45000)) { this.set('on', 'Connected'); return; }
      }
      this.closeTunnel();
      this.set('error', 'Could not reconnect. Check the internet, then turn it on again.');
    } finally { this.reconnecting = false; }
  }

  /** Every 20 s while on: two failed checks in a row (a tunnel alive but not passing traffic) -> reconnect. */
  startWatch() {
    if (this.watch) return;
    this.watch = setInterval(async () => {
      if (this.state.state !== 'on' || this.busy || this.reconnecting) { this.misses = 0; return; }
      this.misses = (await ping(this.url)) ? 0 : this.misses + 1;
      if (this.misses >= 2) { this.misses = 0; this.closeTunnel(); this.reconnect(); }
    }, 20000);
  }

  /** After the computer wakes: check now instead of waiting for the next tick. */
  wake() { if (this.state.state === 'on') { this.misses = 1; } }

  closeTunnel() { const p = this.tunnel; this.tunnel = null; if (p) kill(p); }

  /** mode 'tunnel' = disconnect this app only; 'vm' = also stop the VM (other sessions may be using it). */
  async stop(mode = 'tunnel') {
    this.set('stopping', mode === 'vm' ? 'Stopping the VM' : 'Disconnecting');
    this.closeTunnel();
    await this.freeStaleTunnels();                  // a tunnel opened by hand counts as connected, so close it too
    if (mode !== 'vm') { this.set('off', 'Disconnected. The VM keeps running.'); return this.state; }
    this.busy = true;
    this.set('stopping', 'Stopping the VM');
    const r = await this.gcloud(['compute', 'instances', 'stop', this.c.name, ...this.base()], { timeout: 600000 });
    this.busy = false;
    this.set(r.code === 0 ? 'off' : 'error', r.code === 0 ? 'VM stopped' : authHint(lastLine(r.err) || 'The VM did not stop.'));
    return this.state;
  }

  dispose() { if (this.watch) clearInterval(this.watch); this.watch = null; this.closeTunnel(); }
}

function kill(p) {
  if (process.platform === 'win32') spawn('taskkill', ['/pid', String(p.pid), '/t', '/f'], { windowsHide: true });
  else p.kill('SIGTERM');
}
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const lastLine = (s) => String(s || '').trim().split(/\r?\n/).filter(Boolean).pop() || '';
const authHint = (m) => (/auth|credential|login|token/i.test(m) ? `${m} Run "gcloud auth login" in a terminal, then try again.` : m);

// Each check is a new TCP connection, and every new connection through the IAP tunnel opens its own IAP WebSocket:
// 2026-11-10 measured 2.2-2.5 s each (10/10), so the old 2 s limit failed every check, the switch said "the model did
// not answer" and closed a working tunnel. 10 s leaves room for a slow IAP handshake; a dead tunnel still fails fast
// (connection refused) or after 10 s.
const PING_TIMEOUT_MS = 10000;

function ping(url) {
  return new Promise((resolve) => {
    const req = http.get(url, (res) => { res.resume(); resolve(res.statusCode < 500); });
    req.on('error', () => resolve(false));
    req.setTimeout(PING_TIMEOUT_MS, () => { req.destroy(); resolve(false); });
  });
}
async function waitFor(url, ms) {
  const end = Date.now() + ms;
  while (Date.now() < end) { if (await ping(url)) return true; await sleep(1000); }
  return false;
}

module.exports = { Vm, ping, waitFor };
