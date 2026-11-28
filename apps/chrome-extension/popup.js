// Popup: pair with the Arcnave app (address + pairing code from the app), disconnect, resume after the user stopped it.
const $ = (id) => document.getElementById(id);
const ok = (p) => {
  try {
    const u = new URL(p.url);
    return u.protocol === 'http:' && ['127.0.0.1', 'localhost', '[::1]'].includes(u.hostname) && !!u.port && /^[0-9a-f]{64}$/.test(p.token);
  } catch { return false; }
};

async function show() {
  const s = await chrome.storage.local.get(['pair', 'status', 'stopped']);
  if (s.pair) { $('url').value = s.pair.url; $('token').value = s.pair.token; }
  const st = s.status && s.status.text ? s.status.text : 'Not paired';
  $('status').innerHTML = '';
  const b = document.createElement('b');
  b.textContent = st;
  $('status').append('Status: ', b);
  $('resume').hidden = !s.stopped;
}

$('pair').addEventListener('click', async () => {
  const p = { url: $('url').value.trim().replace(/\/+$/, '') || 'http://127.0.0.1:47910', token: $('token').value.trim().toLowerCase() };
  if (!ok(p)) { $('status').textContent = 'The address must be http://127.0.0.1:<port> of this computer, and the code 64 characters.'; return; }
  await chrome.storage.local.set({ pair: p, status: { text: 'Connecting...', at: Date.now() } });
  show();
});
$('unpair').addEventListener('click', async () => { await chrome.storage.local.remove('pair'); await chrome.storage.local.set({ status: { text: 'Not paired', at: Date.now() } }); show(); });
$('resume').addEventListener('click', async () => { await chrome.runtime.sendMessage({ type: 'resume' }); show(); });
chrome.storage.onChanged.addListener(show);
show();

/* Record a workflow (ha-12012173:85-91): Record, do the steps, Stop, then name and save it. The popup closes when the
   user clicks into the page; the worker keeps the recording, and opening the popup again shows Stop. */
const send = (m) => chrome.runtime.sendMessage(m).catch((e) => ({ ok: false, error: String(e.message || e) }));
let named = false;
let note = '';             // the last Saved / Discarded line stays while the worker's storage updates arrive
function showRec(r, msg) {
  const s = r || {};
  if (msg !== undefined) note = msg;
  msg = note;
  const rec = $('rec');
  rec.textContent = s.recording ? `Stop recording (${s.steps} ${s.steps === 1 ? 'step' : 'steps'})` : 'Record';
  rec.classList.toggle('on', !!s.recording);
  rec.hidden = !!s.stopped;
  $('saveform').hidden = !s.stopped;
  if (s.stopped && !named) {
    named = true;
    $('recname').value = 'Workflow ' + new Date().toLocaleString(undefined, { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
    $('recname').focus(); $('recname').select();
  }
  if (!s.stopped) named = false;
  $('recinfo').className = s.ok === false ? 'err' : '';
  $('recinfo').textContent = msg || (s.ok === false ? s.error : s.recording ? 'Recording. Do the steps in the page, then open this again and press Stop.' : '');
}
async function recRefresh() { showRec(await send({ type: 'rec-state' })); }
$('rec').addEventListener('click', async () => {
  const st = await send({ type: 'rec-state' });
  if (st.recording) { showRec(await send({ type: 'rec-stop' }), ''); return; }
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  const r = await send({ type: 'rec-start', tabId: tab && tab.id });
  showRec(r, '');
  if (r.ok) window.close();                       // out of the way: the user works in the page now
});
$('saveform').addEventListener('submit', async (e) => {
  e.preventDefault();
  const r = await send({ type: 'rec-save', name: $('recname').value.trim() });
  showRec(r, r.ok && r.saved ? `Saved "${r.saved.name}" (${r.saved.steps} steps) in Arcnave.` : '');
});
$('discard').addEventListener('click', async () => showRec(await send({ type: 'rec-discard' }), 'Recording discarded.'));
chrome.storage.onChanged.addListener((ch) => { if (ch.rec) recRefresh(); });
recRefresh();
