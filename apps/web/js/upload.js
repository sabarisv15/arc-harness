// Attachment tray: upload progress, server-side check/parse polling, Retry / Remove, and "Send waits for ready".
// Self-contained on purpose (own strings, own styles) so chat.js only needs a few lines (see backend/docs/integration_S4.md).
//
// Contract (backend/docs/attachments_design.md section 3, backend/docs/integration_S4.md):
//   POST   {apiBase}/v1/uploads              raw file bytes (NOT multipart: no python-multipart on the school box)
//          headers: X-CSRF-Token (the session cookie goes with the request), X-File-Name (encodeURIComponent), X-File-Kind (photo|doc), Content-Type: application/octet-stream
//          -> 202/200 {upload_id, name, kind, state, error, retryable, bytes, pages, ready, chunks, chat_id}
//          -> 429 {code:"UPLOAD_QUOTA"}  413 {code:"UPLOAD_TOO_LARGE"}  401/403 auth
//   GET    {apiBase}/v1/uploads/{id}         same view; poll until state is "ready" or "failed"
//   POST   {apiBase}/v1/uploads/{id}/retry   re-run a retryable failure from the kept original (404/409/410 -> upload again)
//   DELETE {apiBase}/v1/uploads/{id}         Remove (idempotent)
//   POST   /v1/chat body.attachments = [upload_id, ...] only when every item is "ready"
// States shown to the student: uploading -> checking -> parsing -> ready | failed(error). Error codes:
//   unsupported too_large encrypted corrupt malware ocr_failed timeout (server) + network quota auth (client side).
import { getLang, onLang } from './i18n.js';
import { apiUrl, authHeaders, credentialsMode, signalExpired } from './api.js';
import { icon } from '../brand/js/brand.js';

const S = {
  en: {
    uploading: 'Uploading… {n}%', checking: 'Checking…', parsing: 'Reading…', ready: 'Ready',
    retry: 'Retry', remove: 'Remove file', attachNotReady: 'Adding photos and files is not switched on for your school yet.',
    readingPhoto: 'Reading the text in your photo…', rate: 'You are adding files very fast. Please wait a moment.', reload: 'Please reload the page and try again.',
    consent: 'Please accept the notices first.',
    blockPending: 'Please wait until your files are ready.', blockFailed: 'Remove or retry the file that failed.',
    unsupported: 'This file type is not supported. Use a JPG/PNG photo, or a PDF, DOCX or TXT file. (Phone HEIC photos: save as JPG.)',
    too_large: 'This file is too large or has too many pages. Photos up to {img} MB, documents up to {doc} MB.',
    encrypted: 'This file is password protected. Save an unprotected copy and add it again.',
    corrupt: 'This file could not be opened. It may be damaged.',
    malware: 'This file was blocked by the safety check.',
    ocr_failed: 'The text in this file could not be read. Try a clearer photo.',
    timeout: 'Checking this file took too long. Try again.',
    network: 'Could not reach the library. Check the connection and retry.',
    quota: 'You have added too many files. Remove one first.', auth: 'You were signed out. Please sign in again.'
  },
  ta: {
    uploading: 'பதிவேற்றுகிறது… {n}%', checking: 'சரிபார்க்கிறது…', parsing: 'படிக்கிறது…', ready: 'தயார்',
    retry: 'மீண்டும் முயல்', remove: 'கோப்பை நீக்கு', attachNotReady: 'படம் / கோப்பு சேர்க்கும் வசதி உங்கள் பள்ளிக்கு இன்னும் இயக்கப்படவில்லை.',
    readingPhoto: 'உங்கள் படத்தில் உள்ள எழுத்துகளைப் படிக்கிறது…', rate: 'மிக வேகமாகக் கோப்புகளைச் சேர்க்கிறீர்கள். சற்றுக் காத்திருங்கள்.', reload: 'பக்கத்தை மீண்டும் ஏற்றி முயலுங்கள்.',
    consent: 'முதலில் அறிவிப்புகளை ஏற்கவும்.',
    blockPending: 'உங்கள் கோப்புகள் தயாராகும் வரை காத்திருக்கவும்.', blockFailed: 'தோல்வியடைந்த கோப்பை நீக்கவும் அல்லது மீண்டும் முயலவும்.',
    unsupported: 'இந்தக் கோப்பு வகை ஆதரிக்கப்படவில்லை. JPG/PNG படம், அல்லது PDF, DOCX, TXT கோப்பைப் பயன்படுத்துங்கள். (தொலைபேசி HEIC படம்: JPG ஆகச் சேமிக்கவும்.)',
    too_large: 'கோப்பு மிகப் பெரியது அல்லது பக்கங்கள் அதிகம். படம் {img} MB வரை, ஆவணம் {doc} MB வரை.',
    encrypted: 'இந்தக் கோப்பு கடவுச்சொல்லால் பாதுகாக்கப்பட்டுள்ளது. பாதுகாப்பு இல்லாத நகலைச் சேமித்து மீண்டும் சேர்க்கவும்.',
    corrupt: 'இந்தக் கோப்பைத் திறக்க முடியவில்லை. அது சேதமடைந்திருக்கலாம்.',
    malware: 'பாதுகாப்புச் சோதனையில் இந்தக் கோப்பு தடுக்கப்பட்டது.',
    ocr_failed: 'கோப்பில் உள்ள எழுத்துகளைப் படிக்க முடியவில்லை. தெளிவான படத்தை முயலுங்கள்.',
    timeout: 'இந்தக் கோப்பைச் சரிபார்க்க அதிக நேரம் ஆனது. மீண்டும் முயலுங்கள்.',
    network: 'நூலகத்துடன் இணைக்க முடியவில்லை. இணைப்பைச் சரிபார்த்து மீண்டும் முயலுங்கள்.',
    quota: 'நீங்கள் அதிகக் கோப்புகளைச் சேர்த்துவிட்டீர்கள். முதலில் ஒன்றை நீக்கவும்.', auth: 'நீங்கள் வெளியேற்றப்பட்டீர்கள். மீண்டும் உள்நுழையுங்கள்.'
  }
};
let LIMITS = { img: 10, doc: 20 };                       // MB, shown in the "too large" text (set from config.js)
const tt = (key, p) => {
  let s = (S[getLang()] || S.en)[key] || S.en[key] || key;
  const all = Object.assign({}, LIMITS, p || {});
  Object.keys(all).forEach((k) => { s = s.split('{' + k + '}').join(all[k]); });
  return s;
};

// Failures worth a "Retry" button (same bytes, try again). Everything else: Remove, or pick another file.
const RETRYABLE = new Set(['timeout', 'ocr_failed', 'network']);
const PENDING = new Set(['uploading', 'checking', 'parsing']);
const POLL_FIRST_MS = 700, POLL_MAX_MS = 3000, POLL_DEADLINE_MS = 180000;

// Styles live in app.css (.att-chip .att-main .att-status .att-bar .att-retry).
function injectStyles() {}

let seq = 0;

export class AttachmentTray {
  // opts: {cfg, container (the #attachments div), noteEl (the #att-note p), onChange()}
  constructor({ cfg, container, noteEl, onChange }) {
    injectStyles();
    LIMITS = { img: cfg.maxImageMB, doc: cfg.maxDocMB };
    this.cfg = cfg; this.box = container; this.noteEl = noteEl; this.onChange = onChange || (() => {});
    this.items = [];
    this.fixedNote = '';
    this.offLang = onLang(() => this.render());
    this.draw();                                    // first paint must not call onChange: the owner has no `tray` yet
  }

  // ---------------------------------------------------------------- public API used by chat.js
  add(file, kind) {
    if (!this.cfg.uploadsEnabled) { this.fixedNote = tt('attachNotReady'); this.render(); return null; }
    this.fixedNote = '';
    const maxMB = kind === 'photo' ? this.cfg.maxImageMB : this.cfg.maxDocMB;
    const it = { key: 'a' + (++seq), file, kind, name: file.name, state: 'uploading', progress: 0, error: null, id: null,
                 url: kind === 'photo' ? URL.createObjectURL(file) : null, xhr: null, timer: 0, pollStart: 0, polls: 0, gen: 0 };
    this.items.push(it);
    if (file.size > maxMB * 1048576) this.fail(it, 'too_large');         // cheap client-side check; the server enforces the real limit
    else this.startUpload(it);
    this.render();
    return it;
  }
  allReady() { return this.items.length > 0 && this.items.every((i) => i.state === 'ready'); }
  hasPending() { return this.items.some((i) => PENDING.has(i.state)); }
  hasFailed() { return this.items.some((i) => i.state === 'failed'); }
  // null = Send is allowed (no files, or all ready); otherwise why it is blocked
  blockReason() { return this.hasPending() ? 'pending' : this.hasFailed() ? 'failed' : null; }
  canSend() { return this.blockReason() === null; }
  ids() { return this.items.filter((i) => i.state === 'ready').map((i) => i.id); }
  // For the "sent" bubble: [{file, kind, url}]
  snapshot() { return this.items.map((i) => ({ file: i.file, kind: i.kind, url: i.url })); }
  // After Send: the files now belong to the chat on the server. Forget them here without deleting anything.
  detach() {
    const ids = this.ids();
    this.items.forEach((i) => this.stop(i));
    this.items = []; this.fixedNote = ''; this.render();
    return ids;
  }
  // New chat / profile change: drop everything the student had not sent, including the server copies.
  clear() { this.items.slice().forEach((i) => this.remove(i, true)); this.fixedNote = ''; this.render(); }
  destroy() { this.clear(); if (this.offLang) this.offLang(); }

  // ---------------------------------------------------------------- uploading
  headers(method, extra) { return authHeaders(method || 'GET', extra); }
  url(path) { return apiUrl(path); }

  startUpload(it) {
    it.state = 'uploading'; it.progress = 0; it.error = null; it.id = null; it.polls = 0; it.pollStart = 0;
    const gen = ++it.gen;
    const xhr = new XMLHttpRequest();
    it.xhr = xhr;
    xhr.open('POST', this.url('/v1/uploads'));
    xhr.withCredentials = credentialsMode() === 'include';
    const h = this.headers('POST', { 'X-File-Name': encodeURIComponent(it.name), 'X-File-Kind': it.kind, 'Content-Type': 'application/octet-stream' });
    Object.keys(h).forEach((k) => xhr.setRequestHeader(k, h[k]));
    xhr.upload.onprogress = (e) => {
      if (gen !== it.gen || !e.lengthComputable) return;
      it.progress = Math.round((e.loaded / e.total) * 100);
      this.render();
    };
    xhr.onerror = () => { if (gen === it.gen) { this.fail(it, 'network'); this.render(); } };
    xhr.ontimeout = xhr.onerror;
    xhr.onload = () => {
      if (gen !== it.gen) return;
      let j = null;
      try { j = JSON.parse(xhr.responseText); } catch (e) { /* not json */ }
      const code = j && j.code;
      if (xhr.status === 413 || code === 'UPLOAD_TOO_LARGE') this.fail(it, 'too_large');
      else if (xhr.status === 429) this.fail(it, code === 'UPLOAD_QUOTA' ? 'quota' : 'rate');
      else if (xhr.status === 401) { this.fail(it, 'auth'); signalExpired(code || 'SESSION_EXPIRED'); }
      else if (code === 'CONSENT_REQUIRED') this.fail(it, 'consent');
      else if (code === 'CSRF_FAILED' || code === 'ORIGIN_NOT_ALLOWED') this.fail(it, 'reload');
      else if (xhr.status === 403) this.fail(it, 'auth');
      else if (xhr.status === 404) { this.cfg.uploadsEnabled = false; this.fail(it, 'attachNotReady'); }
      else if (xhr.status >= 200 && xhr.status < 300 && j && j.upload_id) this.apply(it, j);
      else this.fail(it, 'network');
      this.render();
    };
    xhr.send(it.file);
  }

  // Merge a server view into the item; keep polling while the server is still working on it.
  apply(it, view) {
    it.id = view.upload_id;
    if (view.state === 'ready') { this.stopTimer(it); it.state = 'ready'; it.error = null; }
    else if (view.state === 'failed') this.fail(it, view.error || 'corrupt');
    else {
      it.state = view.state === 'parsing' ? 'parsing' : 'checking';
      if (!it.pollStart) it.pollStart = Date.now();
      this.schedulePoll(it);
    }
  }

  schedulePoll(it) {
    this.stopTimer(it);
    const gen = it.gen;
    const wait = Math.min(POLL_MAX_MS, POLL_FIRST_MS * Math.pow(1.4, it.polls));
    it.timer = setTimeout(() => this.poll(it, gen), wait);
  }

  async poll(it, gen) {
    if (gen !== it.gen || !this.items.includes(it)) return;
    if (Date.now() - it.pollStart > POLL_DEADLINE_MS) { this.fail(it, 'timeout'); this.render(); return; }
    it.polls++;
    try {
      const res = await fetch(this.url('/v1/uploads/' + encodeURIComponent(it.id)), { headers: this.headers('GET'), credentials: credentialsMode() });
      if (gen !== it.gen) return;
      if (res.status === 401) { this.fail(it, 'auth'); signalExpired('SESSION_EXPIRED'); }
      else if (res.status === 404) { it.id = null; this.fail(it, 'network'); }       // server forgot it (expired / removed): Retry uploads again
      else if (!res.ok) this.schedulePoll(it);
      else this.apply(it, await res.json());
    } catch (e) {
      if (gen !== it.gen) return;
      if (it.polls > 6 && typeof navigator !== 'undefined' && navigator.onLine === false) this.fail(it, 'network');
      else this.schedulePoll(it);
    }
    if (gen === it.gen) this.render();
  }

  fail(it, code) {
    this.stopTimer(it);
    if (it.xhr && it.state === 'uploading') { it.gen++; try { it.xhr.abort(); } catch (e) { /* already done */ } it.xhr = null; }
    it.state = 'failed'; it.error = code;
  }
  stopTimer(it) { if (it.timer) { clearTimeout(it.timer); it.timer = 0; } }
  stop(it) {
    it.gen++;                                                          // invalidates every callback still in flight
    this.stopTimer(it);
    if (it.xhr) { try { it.xhr.abort(); } catch (e) { /* ignore */ } it.xhr = null; }
  }

  // ---------------------------------------------------------------- Retry / Remove
  async retry(it) {
    if (it.state !== 'failed') return;
    const id = it.id;
    it.error = null; it.pollStart = 0; it.polls = 0;
    // A server-side retryable failure (timeout / ocr_failed) is retried from the original the server kept ...
    if (id) {
      it.state = 'checking'; this.render();
      const gen = ++it.gen;
      try {
        const res = await fetch(this.url('/v1/uploads/' + encodeURIComponent(id) + '/retry'), { method: 'POST', headers: this.headers('POST'), credentials: credentialsMode() });
        if (gen !== it.gen) return;
        if (res.ok) { this.apply(it, await res.json()); this.render(); return; }
      } catch (e) { /* fall through: upload again */ }
      if (gen !== it.gen) return;
    }
    // ... otherwise (network error, original purged, no id yet) send the bytes again.
    this.stop(it);
    this.startUpload(it);
    this.render();
  }

  remove(it, silent) {
    const i = this.items.indexOf(it);
    if (i < 0) return;
    this.stop(it);
    this.items.splice(i, 1);
    if (it.url) URL.revokeObjectURL(it.url);
    if (it.id) fetch(this.url('/v1/uploads/' + encodeURIComponent(it.id)), { method: 'DELETE', headers: this.headers('DELETE'), credentials: credentialsMode() }).catch(() => {});
    if (!silent) this.render();
  }

  // ---------------------------------------------------------------- rendering
  statusText(it) {
    if (it.state === 'uploading') return tt('uploading', { n: it.progress });
    if (it.state === 'failed') return tt(it.error);
    if (it.state === 'parsing' && it.kind === 'photo') return tt('readingPhoto');      // OCR runs on photos
    return tt(it.state);
  }

  render() { this.draw(); this.onChange(this); }

  draw() {
    const box = this.box;
    box.textContent = '';
    this.items.forEach((it) => {
      const chip = document.createElement('span');
      chip.className = 'att-chip is-' + (it.state === 'failed' ? 'failed' : it.state === 'ready' ? 'ready' : 'busy');
      chip.dataset.state = it.state;
      if (it.url) { const im = document.createElement('img'); im.src = it.url; im.alt = ''; chip.appendChild(im); }
      else { const ic = document.createElement('span'); ic.className = 'att-ico'; ic.appendChild(icon('fileText', { size: 20 })); chip.appendChild(ic); }
      const main = document.createElement('span'); main.className = 'att-main';
      const name = document.createElement('span'); name.className = 'att-name'; name.textContent = it.name;
      const st = document.createElement('span'); st.className = 'att-status'; st.setAttribute('role', 'status'); st.textContent = this.statusText(it);
      main.append(name, st);
      if (PENDING.has(it.state)) {
        const bar = document.createElement('span'); bar.className = 'att-bar' + (it.state === 'uploading' ? '' : ' is-busy');
        bar.setAttribute('role', 'progressbar');
        if (it.state === 'uploading') { bar.setAttribute('aria-valuemin', '0'); bar.setAttribute('aria-valuemax', '100'); bar.setAttribute('aria-valuenow', String(it.progress)); }
        const fill = document.createElement('i'); if (it.state === 'uploading') fill.style.width = it.progress + '%';
        bar.appendChild(fill); main.appendChild(bar);
      }
      chip.appendChild(main);
      if (it.state === 'failed' && RETRYABLE.has(it.error)) {
        const r = document.createElement('button'); r.type = 'button'; r.className = 'an-btn an-btn--secondary an-btn--sm att-retry'; r.textContent = tt('retry');
        r.addEventListener('click', () => this.retry(it));
        chip.appendChild(r);
      }
      const x = document.createElement('button');
      x.type = 'button'; x.className = 'att-x'; x.appendChild(icon('x', { size: 16 })); x.setAttribute('aria-label', tt('remove') + ': ' + it.name);
      x.addEventListener('click', () => this.remove(it));
      chip.appendChild(x);
      box.appendChild(chip);
    });
    box.hidden = !this.items.length;
    const reason = this.blockReason();
    const msg = this.fixedNote || (reason === 'pending' ? tt('blockPending') : reason === 'failed' ? tt('blockFailed') : '');
    if (this.noteEl) { this.noteEl.textContent = msg; this.noteEl.hidden = !msg; }
  }
}

// Kept for older callers: one blocking upload without UI (resolves when the server says ready or failed).
export function uploadAttachment(file, kind, cfg) {
  if (!cfg.uploadsEnabled) return Promise.resolve({ ok: false, reason: 'NOT_READY' });
  return new Promise((resolve) => {
    const tray = new AttachmentTray({ cfg, container: document.createElement('div'), noteEl: null });
    let it = null;
    tray.onChange = () => {
      if (!it) return;
      if (it.state === 'ready') { const id = it.id; tray.detach(); resolve({ ok: true, uploadId: id }); }
      else if (it.state === 'failed') resolve({ ok: false, reason: it.error });
    };
    it = tray.add(file, kind);
  });
}
