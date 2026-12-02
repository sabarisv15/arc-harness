// The one place that talks to the harness (the arc-harness API on this same address). Everything is same-origin.
//   GET  /health, /sessions, /sessions/<id>, /files?workspace=…, /memory
//   POST /v1/chat/completions (a message; its response is read to the end, which keeps the run alive)
//   GET  /events/<id> (the run, event by event: reasoning, content, tool_start, tool_end, final, run_end, …)
//   POST /approve, /sessions/<id>/cancel, /ingest, /memory     DELETE /sessions/<id>

async function fail(res) {
  let msg = res.status + ' ' + res.statusText;
  try {
    const d = await res.json();
    const e = d && d.error;
    msg = (e && (e.message || e)) || msg;
    const err = new Error(String(msg)); err.status = res.status; err.type = e && e.type; return err;
  } catch (x) { const err = new Error(msg); err.status = res.status; return err; }
}

export async function get(path) {
  const r = await fetch(path, { headers: { accept: 'application/json' } });
  if (!r.ok) throw await fail(r);
  return (r.headers.get('content-type') || '').includes('json') ? r.json() : r.text();
}

export async function send(method, path, body) {
  const r = await fetch(path, { method, headers: body ? { 'content-type': 'application/json' } : {}, body: body ? JSON.stringify(body) : undefined });
  if (!r.ok) throw await fail(r);
  return r.json();
}

/** Start a run (or add a message to the running one). Resolves when the harness has taken it; the response body is
 *  then read to its end in the background, because the harness stops a run whose reader went away. */
export async function startRun(body, { onRunError } = {}) {
  const r = await fetch('/v1/chat/completions', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ stream: true, ...body }) });
  if (!r.ok) throw await fail(r);
  const reader = r.body.getReader(), dec = new TextDecoder();
  (async () => {
    // The page draws from /events; here only one thing is looked for: the line the harness writes when the run
    // ended in an error, which it sends on this response alone.
    let tail = '';
    try {
      for (;;) {
        const { done, value } = await reader.read();
        if (done) break;
        tail = (tail + dec.decode(value, { stream: true })).slice(-4000);
        const m = /\(The run stopped because of an error: ([\s\S]*?)\)"/.exec(tail);
        if (m && onRunError) { onRunError(m[1].replace(/\\n/g, ' ').replace(/\\"/g, '"')); tail = ''; }
      }
    } catch (e) { /* the page was closed */ }
  })();
  return true;
}

/** Follow a session's events. Reconnects by itself from the last event seen. Returns {close()}. */
const MAX_SSE_BUF = 1024 * 1024;
export function follow(sid, onEvent, { after = 0, onState } = {}) {
  let closed = false, last = after, ctl = null, tries = 0;
  const emitBlock = (block) => {
    const data = block.split('\n').filter((l) => l.startsWith('data:')).map((l) => l.slice(5).replace(/^ /, '')).join('\n');
    if (!data) return;
    let ev; try { ev = JSON.parse(data); } catch (e) { return; }
    if (typeof ev.seq === 'number') last = Math.max(last, ev.seq);
    onEvent(ev);
  };
  const waitVisible = () => new Promise((resolve) => {
    if (!document.hidden || closed) { resolve(); return; }
    const onVis = () => { if (!document.hidden || closed) { document.removeEventListener('visibilitychange', onVis); resolve(); } };
    document.addEventListener('visibilitychange', onVis);
  });
  const run = async () => {
    while (!closed) {
      if (document.hidden) await waitVisible();
      if (closed) return;
      ctl = new AbortController();
      try {
        const r = await fetch('/events/' + encodeURIComponent(sid), { headers: { 'last-event-id': String(last) }, signal: ctl.signal });
        if (!r.ok) throw await fail(r);
        tries = 0; onState && onState('open');
        const reader = r.body.getReader(), dec = new TextDecoder();
        let buf = '';
        for (;;) {
          const { done, value } = await reader.read();
          if (done) {
            buf += dec.decode().replace(/\r\n/g, '\n');
            if (buf.trim()) emitBlock(buf);
            break;
          }
          buf += dec.decode(value, { stream: true }).replace(/\r\n/g, '\n');
          if (buf.length > MAX_SSE_BUF) { buf = ''; throw new Error('Event stream buffer overflow'); }
          let i;
          while ((i = buf.indexOf('\n\n')) >= 0) {
            const block = buf.slice(0, i); buf = buf.slice(i + 2);
            emitBlock(block);
          }
        }
      } catch (e) {
        if (closed) return;
        if (e.status === 400 || e.status === 401 || e.status === 403 || e.status === 404 || e.status === 410) {
          onState && onState('refused'); return;
        }
      }
      if (closed) return;
      onState && onState('retry');
      const base = Math.min(30000, 400 * 2 ** Math.min(tries++, 7));
      const delay = Math.round(base * (0.75 + Math.random() * 0.5));
      await new Promise((r) => setTimeout(r, delay));
    }
  };
  run();
  return { close() { closed = true; if (ctl) ctl.abort(); } };
}

export async function upload(file, sid) {
  const f = new FormData();
  f.append('file', file, file.name);
  f.append('session_id', sid);
  const r = await fetch('/ingest', { method: 'POST', body: f });
  if (!r.ok) throw await fail(r);
  return r.json();
}

export const fileUrl = (ws, path, download) => `/files?workspace=${encodeURIComponent(ws)}&path=${encodeURIComponent(path)}${download ? '&download=1' : ''}`;
