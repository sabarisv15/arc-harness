// Harness UI API client (docs/16-harness-ui-contract.md §4–§5). Same origin, cookie session, X-CSRF-Token on writes.
import { parseSseBlock } from '../../js/sse.js';
import { sleep } from './util.js';

const BASE = '';
export const TERMINAL = new Set(['run.completed', 'run.cancelled', 'run.blocked', 'error']);
let csrf = '';
let onAuthLost = () => {};

export function setCsrf(t) { csrf = t || ''; }
export function onSignedOut(fn) { onAuthLost = fn; }

export class ApiError extends Error {
  constructor(d = {}, status) {
    super(d.message || d.code || 'Error');
    this.code = d.code || (status ? 'HTTP_' + status : 'ERROR');
    this.status = status || d.status || 0;
    this.retryable = !!d.retryable;
  }
}

export async function api(path, { method = 'GET', body, raw, headers = {}, signal } = {}) {
  const h = { ...headers };
  if (method !== 'GET') h['X-CSRF-Token'] = csrf;
  let b = body;
  if (body !== undefined && !raw) { h['Content-Type'] = 'application/json'; b = JSON.stringify(body); }
  let res;
  try { res = await fetch(BASE + path, { method, headers: h, body: b, credentials: 'same-origin', signal }); }
  catch (e) {
    if (e.name === 'AbortError') throw e;
    throw new ApiError({ code: 'NETWORK', message: 'Cannot reach the harness. Check that it is running.', retryable: true });
  }
  if (res.status === 204 || res.status === 202) return null;
  const data = await res.json().catch(() => null);
  if (!res.ok) {
    if (res.status === 401 && path !== '/api/auth/login') onAuthLost();
    throw new ApiError(data || {}, res.status);
  }
  return data;
}

const cleanHdr = (v) => String(v ?? '').replace(/[\r\n]+/g, ' ').trim();

export function upload(file, onProgress, { signal } = {}) {
  // XHR for upload progress (fetch has none). Raw body + X-Filename (no multipart dependency in the harness).
  return new Promise((resolve, reject) => {
    if (signal?.aborted) { reject(new DOMException('aborted', 'AbortError')); return; }
    const x = new XMLHttpRequest();
    x.open('POST', BASE + '/api/uploads');
    x.setRequestHeader('X-CSRF-Token', cleanHdr(csrf));
    x.setRequestHeader('X-Filename', cleanHdr(encodeURIComponent(file.name).replace(/%20/g, ' ')));
    x.setRequestHeader('Content-Type', cleanHdr(file.type || 'application/octet-stream'));
    const cleanup = () => { signal && signal.removeEventListener('abort', onAbort); };
    const onAbort = () => { try { x.abort(); } catch (e) { /* ignore */ } };
    signal && signal.addEventListener('abort', onAbort, { once: true });
    x.upload.onprogress = (e) => { if (e.lengthComputable && onProgress) onProgress(e.loaded / e.total); };
    x.onabort = () => { cleanup(); reject(new DOMException('aborted', 'AbortError')); };
    x.onload = () => {
      cleanup();
      let d = null; try { d = JSON.parse(x.responseText); } catch (e) { /* not JSON */ }
      if (x.status >= 200 && x.status < 300) resolve(d);
      else { if (x.status === 401) onAuthLost(); reject(new ApiError(d || {}, x.status)); }
    };
    x.onerror = () => { cleanup(); reject(new ApiError({ code: 'NETWORK', message: 'Upload failed: no connection.', retryable: true })); };
    x.send(file);
  });
}

/** Read one SSE response; calls onBlock(event) per event. Resolves when the body ends. Idle watchdog: pings every 15 s. */
async function readEvents(res, signal, onBlock, idleMs = 45000) {
  if (signal && signal.aborted) throw new DOMException('aborted', 'AbortError');
  const reader = res.body.getReader();
  const dec = new TextDecoder('utf-8');
  let buf = '', idle;
  const arm = () => { clearTimeout(idle); idle = setTimeout(() => { try { reader.cancel(); } catch (e) { /* closed */ } }, idleMs); };
  const onAbort = () => { try { reader.cancel(); } catch (e) { /* closed */ } };
  signal && signal.addEventListener('abort', onAbort, { once: true });
  try {
    arm();
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      arm();
      buf += dec.decode(value, { stream: true });
      let m;
      while ((m = /\r?\n\r?\n/.exec(buf))) {
        if (signal && signal.aborted) { try { reader.cancel(); } catch (e) { /* closed */ } return; }
        const block = buf.slice(0, m.index);
        buf = buf.slice(m.index + m[0].length);
        const ev = parseSseBlock(block);
        if (ev && onBlock(ev) === 'stop') { try { reader.cancel(); } catch (e) { /* closed */ } return; }
      }
    }
    buf += dec.decode();
    if (buf.trim() && !(signal && signal.aborted)) {
      const ev = parseSseBlock(buf);
      if (ev) onBlock(ev);
    }
  } finally {
    clearTimeout(idle);
    signal && signal.removeEventListener('abort', onAbort);
    try { reader.releaseLock(); } catch (e) { /* ignore */ }
  }
  if (signal && signal.aborted) throw new DOMException('aborted', 'AbortError');
}

/**
 * Stream one run. Start it (path + body, POST) or attach to a running one (runId + lastSeq).
 * A dropped connection re-attaches with GET /api/runs/{id}/events + Last-Event-ID; seen events are skipped.
 * 2026-11-29 audit X2: it kept trying only 4 times (1, 2, 4, 8 s) and then gave up while the run went on in the bridge,
 * which left the answer orphaned (Retry then got 409 THREAD_BUSY). Now it reconnects as EventSource does (HTML spec,
 * Server-sent events: a network error re-establishes the connection after the retry delay, "user agents might
 * introduce an exponential backoff"; only an HTTP error status or a non-event-stream reply fails it), with the delay
 * doubling from 1 s up to 15 s, until the run ends, the bridge answers with an error (404 RUN_LOST), or the caller
 * aborts (Stop, another chat). Claude Code remote control: the client reconnects after drops and the session resumes
 * without losing events (rule W034-4).
 * Resolves with the terminal event. Rejects with AbortError (detached by the caller) or ApiError.
 */
export async function streamRun({ path, body, runId = null, lastSeq = 0, signal, onEvent, onReconnect, onConnected }) {
  const st = { rid: runId, last: lastSeq, terminal: null };
  let first = !!path, attempt = 0, emptyEofs = 0;
  for (;;) {
    if (signal && signal.aborted) throw new DOMException('aborted', 'AbortError');
    let res = null;
    try {
      res = first
        ? await fetch(BASE + path, { method: 'POST', signal, credentials: 'same-origin', body: JSON.stringify(body),
          headers: { 'Content-Type': 'application/json', 'Accept': 'text/event-stream', 'X-CSRF-Token': cleanHdr(csrf) } })
        : await fetch(`${BASE}/api/runs/${encodeURIComponent(st.rid)}/events`, { signal, credentials: 'same-origin',
          headers: { 'Accept': 'text/event-stream', 'Last-Event-ID': cleanHdr(st.last) } });
    } catch (e) {
      if (e.name === 'AbortError') throw e;
      if (first) throw new ApiError({ code: 'NETWORK', message: 'Cannot reach the harness. Check that it is running.', retryable: true });
      res = null;
    }
    first = false;
    if (res) {
      if (!st.rid) st.rid = res.headers.get('X-Request-Id');
      if (!res.ok || !(res.headers.get('content-type') || '').includes('text/event-stream')) {
        const d = await res.json().catch(() => null);
        if (res.status === 401) onAuthLost();
        throw new ApiError(d || {}, res.status);
      }
      if (attempt && onConnected) onConnected();
      attempt = 0;
      let sawAny = false;
      try {
        await readEvents(res, signal, (ev) => {
          sawAny = true;
          const seq = ev.seq ?? ev._seq;
          if (seq != null) { if (seq <= st.last) return; st.last = seq; }
          if (ev.run_id && !st.rid) st.rid = ev.run_id;
          const r = onEvent(ev);
          if (TERMINAL.has(ev.event)) { st.terminal = ev; return 'stop'; }
          if (r === 'stop') return 'stop';
        });
      } catch (e) {
        if (e.name === 'AbortError') throw e;
      }
      if (st.terminal) return st.terminal;
      if (signal && signal.aborted) throw new DOMException('aborted', 'AbortError');
      if (!sawAny) {
        emptyEofs += 1;
        if (emptyEofs >= 5) throw new ApiError({ code: 'CONNECTION_LOST', message: 'Stream ended without a final response.', retryable: true });
      } else {
        emptyEofs = 0;
      }
    }
    if (!st.rid) {
      throw new ApiError({ code: 'CONNECTION_LOST', message: 'Lost the connection to the harness.', retryable: true });
    }
    attempt += 1;
    onReconnect && onReconnect(attempt);
    await sleep(Math.min(15000, 1000 * 2 ** Math.min(attempt - 1, 4)), signal);
  }
}
