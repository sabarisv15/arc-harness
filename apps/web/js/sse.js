// POST + Server-Sent-Events reader (EventSource cannot POST). Wire format: tutor_core/sse.py, api.py, turns.py.
//   retry: 3000                                   first bytes (ignored: we do our own back-off)
//   id: 7 / event: delta / data: {"event": "delta", "request_id": "...", ...}   -> yielded as a plain object with .event and ._seq
//   : ping                                         comment every ~15 s in every state: only resets the idle watchdog
// ONE error shape everywhere (errors.py): {event:'error', request_id, code, message, retryable, retry_after_s, retry_after, status}
// as the JSON body of a pre-stream HTTP failure AND as the SSE `error` event. Both come out of streamChat as one error event.
// Auth: cookie session. `credentials` is passed through (same-origin by default); the caller puts X-CSRF-Token in `headers` (api.js authHeaders).
// A dropped connection does not stop the turn on the server: while no final/error arrived and the request id is known, the stream
// is re-attached with GET /v1/turns/{request_id}/events + Last-Event-ID (3 tries, 1/2/4 s), events already seen are skipped.

/** Parse one SSE block ("id: 3\nevent: x\ndata: {...}") into an object (with ._seq = the id), or null for comments/empty blocks. */
export function parseSseBlock(block) {
  let name = 'message';
  let seq;
  const data = [];
  for (const line of block.split(/\r?\n/)) {
    if (!line || line[0] === ':') continue;                    // comment / keep-alive
    const i = line.indexOf(':');
    const field = i < 0 ? line : line.slice(0, i);
    let value = i < 0 ? '' : line.slice(i + 1);
    if (value[0] === ' ') value = value.slice(1);
    if (field === 'event') name = value;
    else if (field === 'data') data.push(value);
    else if (field === 'id' && /^\d+$/.test(value)) seq = Number(value);
  }
  if (!data.length) return null;
  let obj;
  try { obj = JSON.parse(data.join('\n')); } catch (e) { return { event: 'error', code: 'BAD_OUTPUT', message: '', malformed: true }; }
  if (obj && typeof obj === 'object') { if (!obj.event) obj.event = name; if (seq !== undefined) obj._seq = seq; return obj; }
  return { event: name, data: obj, _seq: seq };
}

/** Wait for ms, rejecting with AbortError when `signal` aborts. */
function pause(ms, signal) {
  return new Promise((resolve, reject) => {
    const abortErr = () => Object.assign(new Error('aborted'), { name: 'AbortError' });
    if (signal && signal.aborted) { reject(abortErr()); return; }
    const t = setTimeout(() => { if (signal) signal.removeEventListener('abort', onAbort); resolve(); }, ms);
    const onAbort = () => { clearTimeout(t); reject(abortErr()); };
    if (signal) signal.addEventListener('abort', onAbort, { once: true });
  });
}

/** One random Idempotency-Key per user turn (8-128 chars [A-Za-z0-9._:-]). crypto.randomUUID needs a secure context: not on http://LAN-ip. */
export function newIdempotencyKey() {
  try { if (window.crypto && crypto.randomUUID) return 'ui-' + crypto.randomUUID(); } catch (e) { /* insecure context */ }
  let hex = '';
  try { const b = new Uint8Array(16); crypto.getRandomValues(b); hex = Array.from(b, (x) => x.toString(16).padStart(2, '0')).join(''); }
  catch (e) { for (let i = 0; i < 32; i++) hex += Math.floor(Math.random() * 16).toString(16); }
  return 'ui-' + hex;
}

const num = (v) => { const n = Number(v); return v != null && v !== '' && Number.isFinite(n) ? n : null; };

/** Uniform error event: retry_after_s is the one the UI reads (new name first, old `retry_after` as fallback). */
function normError(ev, extra) {
  const out = { ...ev, ...(extra || {}), event: 'error' };
  out.retry_after_s = num(ev.retry_after_s) ?? num(ev.retry_after) ?? (extra && num(extra.retry_after_s)) ?? null;
  return out;
}

/** A failed HTTP response (not an event stream) -> one error event. Typed JSON body wins; otherwise map by status. */
async function errorFromResponse(res) {
  let payload = null;
  try { payload = await res.json(); } catch (e) { /* not JSON */ }
  const header = num(res.headers.get('Retry-After'));
  if (payload && typeof payload.code === 'string') return normError(payload, { http_status: res.status, retry_after_s: header });
  // an untyped body (a proxy page, an old server): map by status
  const s = res.status;
  const code = s === 401 ? 'SESSION_EXPIRED' : s === 403 ? 'FORBIDDEN' : s === 404 ? 'NOT_FOUND' : s === 409 ? 'CONFLICT'
    : s === 429 ? 'BUSY' : s === 503 ? 'MODEL_WARMING' : s === 504 ? 'TIMEOUT'
      : s >= 400 && s < 500 ? 'INVALID_REQUEST' : 'UPSTREAM_ERROR';
  return { event: 'error', code, message: '', http_status: s, retry_after_s: header, retry_after: header };
}

/** Read one event-stream response. Yields parsed events (duplicates by id skipped); sets st.terminal on final/error and st.timedOut
 *  when the idle watchdog fired. Pings are comments: any bytes at all reset the watchdog. */
async function* readStream(res, st, idleMs, onRid) {
  const reader = res.body.getReader();
  const dec = new TextDecoder('utf-8');
  let buf = '';
  let idle = null;
  const arm = () => {
    if (!idleMs) return;
    clearTimeout(idle);
    idle = setTimeout(() => { st.timedOut = true; try { reader.cancel(); } catch (e) { /* closed */ } }, idleMs);
  };
  const take = (block) => {
    const ev = parseSseBlock(block);
    if (!ev) return null;
    if (ev._seq !== undefined) { if (ev._seq <= st.lastId) return null; st.lastId = ev._seq; }       // resume replays: dedupe
    if (ev.request_id) onRid(ev.request_id);
    if (ev.event === 'final' || ev.event === 'error') st.terminal = true;
    return ev;
  };
  try {
    arm();
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      arm();
      buf += dec.decode(value, { stream: true });
      let m;
      while ((m = /\r?\n\r?\n/.exec(buf))) {
        const block = buf.slice(0, m.index);
        buf = buf.slice(m.index + m[0].length);
        const ev = take(block);
        if (ev) { yield ev; if (st.terminal) return; }
      }
    }
    buf += dec.decode();
    if (buf.trim()) { const ev = take(buf); if (ev) yield ev; }
  } finally {
    clearTimeout(idle);
    try { await reader.cancel(); } catch (e) { /* already closed */ }
    try { reader.releaseLock(); } catch (e) { /* ignore */ }
  }
}

/**
 * Async generator of events for one turn. Throws DOMException AbortError when `signal` aborts, an Error with .code='NETWORK' when
 * the server cannot be reached at all, and .code='CONNECTION_LOST' when the stream broke and could not be resumed.
 *   url / resumeUrl(rid)   POST target / GET target for re-attaching
 *   idleMs                 max silence (pings count as bytes) before the connection is treated as lost (0 = off)
 *   idempotencyKey         sent as Idempotency-Key (one per user turn; a manual retry makes a new one)
 *   onRequestId(rid)       called once, as soon as the server tells the request id (X-Request-Id header or any event)
 *   onReconnect(n)         called before resume attempt n (1..maxResumes)
 */
export async function* streamChat({ url, resumeUrl, headers, resumeHeaders, credentials = 'same-origin', body, signal, idleMs = 0, idempotencyKey, onRequestId, onReconnect,
  maxResumes = 3, backoffMs = [1000, 2000, 4000] }) {
  const st = { rid: null, lastId: 0, terminal: false, timedOut: false };
  const setRid = (rid) => { if (rid && !st.rid) { st.rid = rid; if (onRequestId) onRequestId(rid); } };
  const isAbort = (e) => e && e.name === 'AbortError';

  let res = null;
  try {
    res = await fetch(url, {
      method: 'POST', signal, credentials,
      headers: { 'Content-Type': 'application/json', 'Accept': 'text/event-stream', ...(idempotencyKey ? { 'Idempotency-Key': idempotencyKey } : {}), ...headers },
      body: JSON.stringify(body)
    });
  } catch (e) {
    if (isAbort(e)) throw e;
    const err = new Error('network'); err.code = 'NETWORK'; throw err;
  }

  let attempt = 0;
  for (;;) {
    if (res) {
      setRid(res.headers.get('X-Request-Id'));
      if (!res.ok || !(res.headers.get('content-type') || '').includes('text/event-stream')) {
        // pre-stream failure (or a failed resume: 404 = the server forgot the turn -> the normal error UI)
        const err = await errorFromResponse(res);
        yield attempt > 0 ? { ...err, during_resume: true } : err;
        return;
      }
      st.timedOut = false;
      try {
        for await (const ev of readStream(res, st, idleMs, setRid)) {
          yield ev.event === 'error' ? normError(ev) : ev;
          if (st.terminal) return;
        }
      } catch (e) {
        if (isAbort(e)) throw e;                        // Stop / new chat
        // anything else = the connection broke: fall through to the resume logic
      }
      if (st.terminal) return;
    }
    // the stream ended or broke without final/error: the turn may still be running on the server
    if (!st.rid || attempt >= maxResumes) {
      if (st.timedOut && !st.rid) { yield { event: 'error', code: 'TIMEOUT', message: '', retry_after_s: null, retry_after: null }; return; }
      const err = new Error('stream'); err.code = 'CONNECTION_LOST'; throw err;
    }
    await pause(backoffMs[Math.min(attempt, backoffMs.length - 1)], signal);
    attempt += 1;
    if (onReconnect) onReconnect(attempt);
    try {
      res = await fetch(resumeUrl(st.rid), {
        method: 'GET', signal, credentials,
        headers: { 'Accept': 'text/event-stream', ...(resumeHeaders || headers), 'Last-Event-ID': String(st.lastId) }
      });
    } catch (e) {
      if (isAbort(e)) throw e;
      res = null;                                       // still offline: count it and back off again
    }
  }
}
