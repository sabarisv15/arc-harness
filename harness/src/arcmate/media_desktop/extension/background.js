// ArcMate local-browser bridge (MV3 service worker). Protocol (harness/src/arcmate/media_desktop/relay.rs):
// long-poll GET {host}/relay/browser/poll?t=TOKEN -> {id, action, args}; answer POST {host}/relay/browser/result.
// Pairing: config.json shipped next to this file by `local_browser action=install`, or the popup (host + token).
const CH = 'browser';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let running = false;

async function cfg() {
  let { arcmate: c } = await chrome.storage.local.get('arcmate');
  if (!c || !c.host) {
    try {
      const f = await (await fetch(chrome.runtime.getURL('config.json'))).json();
      c = { ...(c || {}), ...f };
      await chrome.storage.local.set({ arcmate: c });
    } catch (_) {}
  }
  return c || {};
}

async function activeTab(id) {
  if (id) return chrome.tabs.get(Number(id));
  const [t] = await chrome.tabs.query({ active: true, lastFocusedWindow: true });
  if (t) return t;
  const all = await chrome.tabs.query({});
  return all[0];
}

function waitLoad(tabId, ms = 20000) {
  return new Promise((resolve) => {
    const done = () => { chrome.tabs.onUpdated.removeListener(l); clearTimeout(to); resolve(); };
    const l = (id, info) => { if (id === tabId && info.status === 'complete') done(); };
    const to = setTimeout(done, ms);
    chrome.tabs.onUpdated.addListener(l);
  });
}

function pageSnapshot(maxText) {
  const els = [];
  let n = 0;
  const sel = 'a[href],button,input,textarea,select,[role=button],[role=link],[role=checkbox],[contenteditable=true]';
  for (const el of document.querySelectorAll(sel)) {
    const r = el.getBoundingClientRect();
    if (r.width === 0 || r.height === 0) continue;
    if (!el.dataset.arcref) el.dataset.arcref = 'r' + (++n) + '_' + Math.random().toString(36).slice(2, 5);
    els.push({ ref: el.dataset.arcref, tag: el.tagName.toLowerCase(), type: el.type || '',
      name: (el.getAttribute('aria-label') || el.innerText || el.value || el.placeholder || el.name || '').trim().slice(0, 80) });
    if (els.length >= 150) break;
  }
  const frames = [...document.querySelectorAll('iframe')].map((f) => f.src).filter(Boolean).slice(0, 20);
  return { url: location.href, title: document.title, text: (document.body ? document.body.innerText : '').slice(0, maxText), elements: els, frames };
}

function pageAct(action, ref, text, submit, dy) {
  if (action === 'scroll') { window.scrollBy(0, dy || 600); return { scrolled: true, y: window.scrollY }; }
  const el = document.querySelector(`[data-arcref="${ref}"]`);
  if (!el) throw new Error('ref not found: take a new snapshot');
  el.scrollIntoView({ block: 'center' });
  if (action === 'click') { el.click(); return { clicked: ref }; }
  if (action === 'type') {
    el.focus();
    if (el.isContentEditable) el.textContent = text; else el.value = text;
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
    if (submit) { if (el.form) el.form.requestSubmit ? el.form.requestSubmit() : el.form.submit();
      else el.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })); }
    return { typed: ref };
  }
  throw new Error('unknown page action ' + action);
}

async function run(tabId, func, args) {
  const [r] = await chrome.scripting.executeScript({ target: { tabId }, func, args });
  return r ? r.result : null;
}

async function handle(cmd) {
  const a = cmd.args || {};
  switch (cmd.action) {
    case 'hello': return { ua: navigator.userAgent };
    case 'tabs': return (await chrome.tabs.query({})).map((t) => ({ id: t.id, url: t.url, title: t.title, active: t.active }));
    case 'open': { const t = await chrome.tabs.create({ url: a.url }); await waitLoad(t.id); return run(t.id, pageSnapshot, [a.max_text || 4000]).then((s) => ({ tab: t.id, ...s })); }
    case 'navigate': { const t = await activeTab(a.tab); await chrome.tabs.update(t.id, { url: a.url }); await waitLoad(t.id); return { tab: t.id, ...(await run(t.id, pageSnapshot, [a.max_text || 4000])) }; }
    case 'snapshot': { const t = await activeTab(a.tab); return { tab: t.id, ...(await run(t.id, pageSnapshot, [a.max_text || 4000])) }; }
    case 'click': case 'type': case 'scroll': {
      const t = await activeTab(a.tab);
      const r = await run(t.id, pageAct, [cmd.action, a.ref || '', a.text || '', !!a.submit, a.dy || 600]);
      await sleep(400);
      return r;
    }
    case 'back': { const t = await activeTab(a.tab); await chrome.tabs.goBack(t.id); await sleep(800); return { ok: true }; }
    case 'close': { const t = await activeTab(a.tab); await chrome.tabs.remove(t.id); return { ok: true }; }
    case 'screenshot': {
      const t = await activeTab(a.tab);
      await chrome.tabs.update(t.id, { active: true });
      // GPU readback can fail transiently (headless/virtual displays): retry, then try JPEG
      let url, err, format;
      for (const fmt of ['png', 'png', 'jpeg']) {
        try { url = await chrome.tabs.captureVisibleTab(t.windowId, { format: fmt }); format = fmt; break; } catch (e) { err = e; await sleep(500); }
      }
      if (!url) throw new Error('screenshot unavailable: ' + (err && err.message || err));
      return { png_b64: url.split(',')[1], format };
    }
    default: throw new Error('unknown action ' + cmd.action);
  }
}

async function loop() {
  if (running) return;
  running = true;
  try {
    for (;;) {
      const c = await cfg();
      if (!c.host || !c.token || c.paused) { await sleep(3000); continue; }
      const q = `t=${encodeURIComponent(c.token)}`;
      try {
        const r = await fetch(`${c.host}/relay/${CH}/poll?${q}&client=ext`);
        if (r.status !== 200) { if (r.status !== 204) await sleep(3000); continue; }
        const cmd = await r.json();
        let res;
        try { res = { id: cmd.id, ok: true, result: await handle(cmd) }; } catch (e) { res = { id: cmd.id, ok: false, error: String(e && e.message || e) }; }
        await fetch(`${c.host}/relay/${CH}/result?${q}`, { method: 'POST', body: JSON.stringify(res) });
      } catch (_) { await sleep(3000); }
    }
  } finally { running = false; }
}

chrome.alarms.create('arcmate-keepalive', { periodInMinutes: 0.5 });
chrome.alarms.onAlarm.addListener(() => loop());
chrome.runtime.onStartup.addListener(() => loop());
chrome.runtime.onInstalled.addListener(() => loop());
loop();
