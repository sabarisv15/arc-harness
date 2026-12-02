// Chat screen controller: composer K3, attachment tray, streaming turn state machine (cookie session + CSRF).
import { t, onLang } from './i18n.js';
import { streamChat, newIdempotencyKey } from './sse.js';
import { AssistantMessage, createUserMessage } from './message.js';
import { AttachmentTray } from './upload.js';
import { profileLabel, AUTO_SUBJECT } from './profile.js';
import { storage } from './storage.js';
import { apiUrl, authHeaders, credentialsMode, signalExpired } from './api.js';

const HARD_UNTIL_KEY = 'arcnave.hardUntil';          // epoch ms until which the think-harder toggle stays off (daily HARD_LIMIT)
const AUTH_CODES = new Set(['SESSION_EXPIRED', 'UNAUTHENTICATED']);

/** "All subjects (auto)" is stored as AUTO_SUBJECT; the backend wants a real subject (it treats it as a preference and searches the class's other
 *  subjects when the chosen one does not cover the question). Until the backend accepts an alias (BACKEND_REQUESTS 22) the picker also stores one real subject. */
const apiSubject = (p) => (p.subject === AUTO_SUBJECT ? (p.subjectApi || 'Mathematics') : p.subject);

export class ChatScreen {
  constructor(root, cfg, userId) {
    this.root = root; this.cfg = cfg; this.userId = userId;
    this.profile = null;
    this.chatId = null;                       // from the `start` event; reused so the backend keeps history
    this.busy = false;
    this.abort = null;
    this.rid = null;                          // request id of the running turn (X-Request-Id), needed for Stop -> cancel
    this.hardTimer = 0;
    this.current = null;                      // the AssistantMessage being streamed
    this.messages = [];                       // AssistantMessage objects (for relabelling)

    this.listEl = root.querySelector('#list');
    this.emptyEl = root.querySelector('#empty');
    this.scrollEl = root.querySelector('#messages');
    this.form = root.querySelector('#composer');
    this.input = root.querySelector('#input');
    this.sendBtn = root.querySelector('#btn-send');
    this.stopBtn = root.querySelector('#btn-stop');
    this.hardEl = root.querySelector('#hard');
    this.attEl = root.querySelector('#attachments');
    this.attNote = root.querySelector('#att-note');
    this.tray = new AttachmentTray({ cfg, container: this.attEl, noteEl: this.attNote, onChange: () => this.refresh() });
    this.profileBtn = root.querySelector('#btn-profile');
    this.suggestEl = root.querySelector('#suggestions');

    this.stick = true;                        // follow the stream unless the student scrolled up
    this._lastScrollTop = 0;
    this.scrollEl.addEventListener('wheel', (e) => { if (e.deltaY < 0) this.stick = false; }, { passive: true });
    this.scrollEl.addEventListener('scroll', () => {
      const s = this.scrollEl;
      const top = s.scrollTop;
      const gap = s.scrollHeight - top - s.clientHeight;
      if (top < this._lastScrollTop - 2) this.stick = false;
      else if (gap < 24) this.stick = true;
      this._lastScrollTop = top;
    }, { passive: true });
    this.form.addEventListener('submit', (e) => { e.preventDefault(); this.submit(); });
    this.stopBtn.addEventListener('click', () => this.stop());
    this.input.addEventListener('input', () => { this.autosize(); this.refresh(); });
    this.input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && !e.shiftKey && !e.isComposing && !window.matchMedia('(pointer: coarse)').matches) {
        e.preventDefault(); this.submit();
      }
    });
    root.querySelector('#btn-photo').addEventListener('click', () => root.querySelector('#file-photo').click());
    root.querySelector('#btn-doc').addEventListener('click', () => root.querySelector('#file-doc').click());
    root.querySelector('#file-photo').addEventListener('change', (e) => this.pick(e, 'photo'));
    root.querySelector('#file-doc').addEventListener('change', (e) => this.pick(e, 'doc'));
    root.querySelector('#btn-new').addEventListener('click', () => this.newChat());
    this.hardNote = document.createElement('p');       // shown while the daily think-harder limit is used up
    this.hardNote.className = 'att-note'; this.hardNote.setAttribute('role', 'status'); this.hardNote.hidden = true;
    this.attNote.after(this.hardNote);
    const until = Number(storage.get(HARD_UNTIL_KEY)) || 0;
    if (until > Date.now()) this.lockHard(until - Date.now());
    onLang(() => this.relabel());
    this.refresh();
  }

  /** HARD_LIMIT: untick + disable the 'think harder' toggle with a note, re-enable when the day's wait is over. */
  lockHard(ms) {
    const wait = Math.min(Math.max(Number(ms) || 0, 60000), 24 * 3600 * 1000);
    storage.set(HARD_UNTIL_KEY, String(Date.now() + wait));
    this.hardEl.checked = false; this.hardEl.disabled = true;
    this.hardNote.textContent = t('hardLimitNote'); this.hardNote.hidden = false;
    clearTimeout(this.hardTimer);
    this.hardTimer = setTimeout(() => {
      this.hardEl.disabled = false; this.hardNote.hidden = true; storage.remove(HARD_UNTIL_KEY);
    }, wait);
  }

  setProfile(p) {
    const changed = !this.profile || p.cls !== this.profile.cls || p.subject !== this.profile.subject || p.medium !== this.profile.medium;
    this.profile = p;
    this.profileBtn.textContent = profileLabel(p);
    this.input.lang = p.medium === 'ta' ? 'ta' : 'en';
    if (changed) this.newChat();                // the backend chat is bound to its profile: a new profile = a new chat
  }

  relabel() {
    if (this.profile) this.profileBtn.textContent = profileLabel(this.profile);
    this.messages.forEach((m) => m.retranslate());
    this.renderSuggestions();
    if (!this.hardNote.hidden) this.hardNote.textContent = t('hardLimitNote');
  }

  newChat() {
    this.cancelTurn();
    this.chatId = null; this.busy = false; this.current = null;
    this.listEl.querySelectorAll('img[src^="blob:"]').forEach((img) => { try { URL.revokeObjectURL(img.src); } catch {} });
    this.listEl.textContent = '';
    this.messages.forEach((m) => m.dispose());
    this.messages = [];
    this.tray.clear();                          // unsent uploads are deleted on the server too
    this.emptyEl.hidden = false;
    this.renderSuggestions();
    this.refresh();
  }

  renderSuggestions() {
    const list = t('suggestions');
    this.suggestEl.textContent = '';
    (Array.isArray(list) ? list : []).forEach((q) => {
      const b = document.createElement('button');
      b.type = 'button'; b.className = 'suggest'; b.textContent = q;
      b.addEventListener('click', () => { this.input.value = q; this.autosize(); this.submit(); });
      this.suggestEl.appendChild(b);
    });
  }

  /* ---- composer ---- */
  autosize() {
    const i = this.input;
    i.style.height = 'auto';
    i.style.height = Math.min(i.scrollHeight, 132) + 'px';
  }
  refresh() {
    const has = this.input.value.trim().length > 0;
    this.sendBtn.hidden = this.busy;
    this.stopBtn.hidden = !this.busy;
    this.sendBtn.disabled = !has || !this.tray.canSend();       // Send waits until every file is ready; a failed file must be retried or removed
    this.root.classList.toggle('is-busy', this.busy);
  }

  pick(e, kind) {
    const files = Array.from(e.target.files || []);
    e.target.value = '';
    files.forEach((f) => this.tray.add(f, kind));               // upload starts at once
  }

  /* ---- sending ---- */
  async submit() {
    const q = this.input.value.trim();
    if (!q || this.busy || !this.profile || !this.tray.canSend()) return;
    const shown = this.tray.snapshot();                          // [{file, kind, url}] for the sent bubble
    const atts = this.tray.detach();                             // ready upload ids; the server keeps them for this chat
    this.input.value = ''; this.autosize();
    this.emptyEl.hidden = true;
    this.listEl.appendChild(createUserMessage(q, shown));
    await this.runTurn(q, atts);
  }

  async runTurn(question, atts) {
    const msg = new AssistantMessage();
    this.messages.push(msg);
    this.listEl.appendChild(msg.root);
    this.current = msg;
    this.busy = true; this.refresh();
    const hard = !!this.hardEl.checked;
    msg.setStatus('statusThink');                                       // honest first line: the backend sends the real phase next
    this.toBottom(true);

    const body = { question, hard };
    if (this.chatId) body.chat_id = this.chatId;
    else Object.assign(body, { cls: this.profile.cls, subject: apiSubject(this.profile), medium: this.profile.medium });
    if (atts && atts.length) body.attachments = atts;

    this.abort = new AbortController();
    this.rid = null;
    const signal = this.abort.signal;
    let text = '', gotFinal = false, raf = 0, sawDelta = false, reconnecting = false;
    let phaseSeen = false;
    let shown = { key: 'statusThink', params: null };               // what the status line says (restored after a reconnect)
    const setSt = (key, params) => { shown = { key, params }; if (!reconnecting) msg.setStatus(key, params); };
    const draw = () => { raf = 0; msg.setText(text, true); this.toBottom(false); };
    const stopDraw = () => { if (raf) { cancelAnimationFrame(raf); raf = 0; } };
    const fail = (info) => {
      // error with a retry button (a NEW Idempotency-Key is made by runTurn), except where a retry cannot succeed
      const code = info.code;
      const canRetry = (info.retryable !== false || code === 'HARD_LIMIT' || code === 'NOT_FOUND') && !AUTH_CODES.has(code);
      msg.setError({ ...info, retryAfter: code === 'HARD_LIMIT' ? 0 : info.retryAfter, retryLabel: code === 'HARD_LIMIT' ? 'retryNormal' : undefined },
        canRetry ? () => this.retry(msg, question, atts) : null);
      if (AUTH_CODES.has(code)) {                                         // back to the sign-in screen (board S7); the question is not lost
        if (!this.input.value.trim()) { this.input.value = question; this.autosize(); this.refresh(); }
        signalExpired(code);
      }
    };

    try {
      const stream = streamChat({
        url: apiUrl('/v1/chat'),
        resumeUrl: (rid) => apiUrl(`/v1/turns/${encodeURIComponent(rid)}/events`),
        headers: authHeaders('POST'), resumeHeaders: authHeaders('GET'), credentials: credentialsMode(),
        body, signal, idleMs: this.cfg.idleTimeoutMs,
        idempotencyKey: newIdempotencyKey(),
        onRequestId: (rid) => { this.rid = rid; },
        onReconnect: () => { reconnecting = true; msg.setStatus('statusReconnecting'); }
      });
      for await (const ev of stream) {
        if (reconnecting) {                                              // events are flowing again
          reconnecting = false;
          if (sawDelta) msg.setStatus(null); else msg.setStatus(shown.key, shown.params);
        }
        switch (ev.event) {
          case 'start':
            if (ev.chat_id) this.chatId = ev.chat_id;
            break;
          case 'phase':                                                  // thinking -> retrieving (only when the textbook is really searched) -> answering
            phaseSeen = true;
            if (!sawDelta) {
              if (ev.phase === 'retrieving') setSt('statusSearching');
              else if (ev.phase === 'answering') setSt('statusWriting');
              else if (shown.key !== 'statusThinkingLong') setSt('statusThink');
            }
            break;
          case 'context':
            // the weak-match note belongs to textbook answers only; a general answer is labelled at the end instead
            if (ev.coverage === 'low' && ev.answer_basis !== 'general') msg.setNotes(['coverageLow']);
            else if (ev.coverage === 'attachment' || ev.answer_basis === 'attachment') msg.setNotes(['coverageAttachment']);
            break;
          case 'queue':
            if (!sawDelta && Number(ev.position) > 0) setSt('statusQueue', { n: ev.position });
            break;
          case 'admitted':                                               // got a generation slot: the queue position is stale now
            if (!sawDelta && !phaseSeen) setSt(ev.think ? 'statusThinking' : 'statusThink');   // older backends: no phase events
            break;
          case 'thinking':                                               // think mode: silent while reasoning, pings keep the line open
            if (!sawDelta) setSt('statusThinkingLong');
            break;
          case 'widget_pending':                                         // a diagram is held back until it is validated (final)
            stopDraw(); msg.setText(text, true);
            msg.setTyping(false); setSt('statusDrawing');
            break;
          case 'delta':
            if (!sawDelta) { sawDelta = true; shown = { key: null, params: null }; msg.setStatus(null); msg.setTyping(true); }
            text += ev.text || '';
            if (!raf) raf = requestAnimationFrame(draw);
            break;
          case 'final': {
            gotFinal = true;
            stopDraw();
            if (ev.chat_id) this.chatId = ev.chat_id;
            msg.setStatus(null); msg.setTyping(false);
            if (ev.kind === 'abstain') msg.setAbstain();
            let answer = ev.answer || text;
            const notes = [];
            if (ev.kind === 'safety') msg.setCare(ev.reason);       // refusal / care / crisis reply: shown in full in a supportive card
            if (ev.kind === 'degraded' || ev.degraded) {
              // model unavailable: answer = server notice + "\n\n" + top textbook excerpt. Our own localized banner replaces the notice.
              const i = answer.indexOf('\n\n');
              if (i > 0) answer = answer.slice(i + 2);
              msg.setBanner('degraded');
            }
            msg.setText(answer, false);                    // `final.answer` is authoritative (validated, widgets included)
            if (ev.coverage === 'low' && ev.answer_basis !== 'general') notes.push('coverageLow');
            if (ev.coverage === 'attachment' || ev.answer_basis === 'attachment') notes.push('coverageAttachment');
            if (ev.cut_off && ev.kind !== 'stopped') notes.push('cutOff');
            if (ev.kind === 'stopped') notes.push('stopped');
            if (ev.format && ev.format.widgets_stripped && ev.format.widgets_stripped.length) notes.push('widgetStripped');
            msg.setNotes(notes);
            msg.setBasis(ev.answer_basis, ev.verify_label, answer, this.profile && this.profile.medium);
            msg.setCitations(ev.kind === 'abstain' || ev.kind === 'safety' || ev.answer_basis === 'general' ? [] : ev.citations);
            if (ev.kind === 'answer') msg.decorate(ev.citations);       // ARCNAVE: page panel buttons, example box
            msg.finish();
            break;
          }
          case 'error':
            stopDraw();
            msg.setStatus(null); msg.setTyping(false);
            if (text) msg.setText(text, true);                // the streamed text stays (the server kept it too when partial_saved)
            // a resume that finds no turn (404) = the answer was lost with the connection; a 404 on the first request = the chat is gone
            if (ev.during_resume && ev.code === 'NOT_FOUND') fail({ code: 'CONNECTION_LOST' });
            else {
              if (ev.code === 'NOT_FOUND' && this.chatId) this.chatId = null;   // the retry starts a fresh chat
              fail({ code: ev.code, retryAfter: ev.retry_after_s, retryable: ev.retryable, partialSaved: !!ev.partial_saved });
            }
            gotFinal = true;
            break;
          default:
            break;
        }
        if (ev.event === 'final' || ev.event === 'error') {
          this.toBottom(false);
          if (ev.event === 'error' && ev.code === 'HARD_LIMIT') this.lockHard((Number(ev.retry_after_s) || 3600) * 1000);
        }
      }
      if (!gotFinal) throw Object.assign(new Error('no final'), { code: 'CONNECTION_LOST' });
    } catch (e) {
      stopDraw();
      msg.setStatus(null); msg.setTyping(false);
      if (e && e.name === 'AbortError') {
        if (text) msg.setText(text, true);
        msg.setNotes([...(msg.pendingNotes || []), 'stopped']);
        msg.finish();
      } else {
        if (text) msg.setText(text, true);
        fail({ code: (e && e.code) || 'INTERNAL' });
      }
    } finally {
      this.abort = null; this.rid = null; this.busy = false; this.current = null;
      this.refresh();
      this.toBottom(false);
      this.input.focus({ preventScroll: true });
    }
  }

  retry(msg, question, atts) {
    if (this.busy) return;
    const i = this.messages.indexOf(msg);
    if (i >= 0) this.messages.splice(i, 1);
    msg.dispose(); msg.root.remove();
    this.runTurn(question, atts);
  }

  /** Stop / leave: abort the fetch AND tell the server to end the turn (a dropped connection alone does not stop it). */
  cancelTurn() {
    const rid = this.rid;
    if (this.abort) this.abort.abort();
    if (rid) {
      fetch(apiUrl(`/v1/turns/${encodeURIComponent(rid)}/cancel`), { method: 'POST', headers: authHeaders('POST'), credentials: credentialsMode(), keepalive: true })
        .catch(() => { /* fire and forget: the turn is simply left to finish */ });
    }
  }

  stop() { this.cancelTurn(); }

  toBottom(force) {
    if (force || this.stick) this.scrollEl.scrollTop = this.scrollEl.scrollHeight;
  }
}
