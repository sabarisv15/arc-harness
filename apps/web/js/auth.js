// Student sign-in flow against the integrated backend (backend/tutor_core/auth/web.py, docs/integration_S2.md section 2):
//   POST /v1/auth/login {school_code, login_id, secret} -> cookie + {user, must_change, csrf_token, consent}
//   POST /v1/auth/change-secret {old_secret, new_secret}      forced on the first login with a generated PIN
//   GET  /v1/privacy/notices?lang=  +  POST /v1/me/consent {kind}     privacy notice + AI disclosure (self-accepted)
//   guardian_consent: recorded by a teacher/admin with the paper form -> the student waits and presses "Check again"
//   POST /v1/auth/logout
// Screens: #screen-login, #screen-pinchange, #screen-consent, #screen-signedout. Strings: i18n.js (en/ta).
import { t, getLang, onLang, errorMessage } from './i18n.js';
import { api, ApiError, setSession, clearSession, savedSchool, saveSchool } from './api.js';
import { renderTextInto } from './markdown.js';
import { icon } from '../brand/js/brand.js';

const $ = (id) => document.getElementById(id);
const SELF_KINDS = ['privacy_notice', 'ai_disclosure'];

function showError(el, msg) {
  el.textContent = '';
  if (msg) { const span = document.createElement('span'); span.textContent = msg; el.append(icon('alert', { size: 18 }), span); }   // status = icon + words
  el.hidden = !msg;
}

export class AuthFlow {
  /** opts: {cfg, onReady(me), onSignedOut(), screens: {show(name)}} */
  constructor(opts) {
    this.opts = opts;
    this.me = null;
    this.lockTimer = 0;
    this.lastLogin = null;                          // {user_id} of the last successful login (to tell "same student signed in again")
    this.noticeCache = {};
    this.bind();
    onLang(() => this.relabel());
  }

  bind() {
    $('login-form').addEventListener('submit', (e) => { e.preventDefault(); this.submitLogin(); });
    $('pin-form').addEventListener('submit', (e) => { e.preventDefault(); this.submitPinChange(); });
    $('guardian-check').addEventListener('click', () => this.recheckConsent());
    $('signedout-signin').addEventListener('click', () => this.showLogin());
    document.querySelectorAll('.btn-signout').forEach((b) => b.addEventListener('click', () => this.signOut()));
    document.querySelectorAll('.pin-eye').forEach((b) => b.addEventListener('click', () => {
      const input = $(b.dataset.target);
      const show = input.type === 'password';
      input.type = show ? 'text' : 'password';
      b.setAttribute('aria-label', t(show ? 'hidePin' : 'showPin')); b.title = t(show ? 'hidePin' : 'showPin');
      b.replaceChildren(icon(show ? 'eyeOff' : 'eye', { size: 20 }));
    }));
    if (this.opts.cfg.schoolCode) $('f-school').hidden = true;
  }

  relabel() {
    if (this.stage === 'consent') this.renderConsent();
    if (this.lockUntil && this.lockUntil > Date.now()) this.tickLock();
  }

  /* ------------------------------------------------------------------ login */
  showLogin({ keepDraft = false } = {}) {
    this.stage = 'login';
    clearInterval(this.lockTimer);
    $('login-submit').disabled = false;
    showError($('login-error'), '');
    $('login-school').value = this.opts.cfg.schoolCode || savedSchool() || $('login-school').value || '';
    $('login-pin').value = ''; $('login-pin').type = 'password';
    if (!keepDraft) $('login-id').value = '';
    this.opts.screens.show('login');
    (($('login-school').value && !$('f-school').hidden) ? $('login-id') : ($('f-school').hidden ? $('login-id') : $('login-school'))).focus();
  }

  async submitLogin() {
    const school = ($('login-school').value || this.opts.cfg.schoolCode || '').trim();
    const id = $('login-id').value.trim();
    const pin = $('login-pin').value;
    const err = $('login-error');
    if (!school || !id || !pin) { showError(err, t('needAll')); return; }
    const btn = $('login-submit');
    btn.disabled = true; btn.textContent = t('signingIn'); showError(err, '');
    try {
      const r = await api('/v1/auth/login', { method: 'POST', body: { school_code: school, login_id: id, secret: pin }, quiet401: true });
      saveSchool(school);
      $('login-pin').value = '';
      setSession(r.user, r.csrf_token);
      this.me = { user: r.user, must_change: r.must_change, consent: r.consent };
      await this.route();
    } catch (e) {
      $('login-pin').value = '';
      if (e instanceof ApiError && e.code === 'LOCKED') {
        this.lockUntil = Date.now() + (Number(e.retryAfter) || 30) * 1000;
        this.tickLock(); clearInterval(this.lockTimer);
        this.lockTimer = setInterval(() => this.tickLock(), 1000);
        return;
      }
      showError(err, errorMessage(e.code || 'NETWORK'));
    } finally {
      if (!(this.lockUntil && this.lockUntil > Date.now())) { btn.disabled = false; }
      btn.textContent = t('signIn');
    }
  }

  tickLock() {
    const left = Math.ceil((this.lockUntil - Date.now()) / 1000);
    const btn = $('login-submit');
    if (left <= 0) { clearInterval(this.lockTimer); this.lockUntil = 0; btn.disabled = false; showError($('login-error'), ''); return; }
    btn.disabled = true;
    showError($('login-error'), t('lockedFor', { s: left }));
  }

  /* ---------------------------------------------------------- routing after login / reload */
  /** Decide the next screen from this.me: staff -> teacher page, PIN change, consent, or the chat. */
  async route() {
    const me = this.me;
    if (!me || !me.user) return this.showLogin();
    if (me.user.role && me.user.role !== 'student') { location.href = 'teacher/'; return; }
    if (me.must_change) return this.showPinChange();
    const c = me.consent;
    if (c && !c.satisfied) return this.showConsent();
    this.lastLogin = { id: me.user.id };
    this.opts.onReady(me);
  }

  /** Resume after a page reload with a live cookie. */
  async resume(me) { this.me = me; setSession(me.user, null); await this.route(); }

  /* ------------------------------------------------------------- forced PIN change */
  showPinChange() {
    this.stage = 'pinchange';
    ['pc-old', 'pc-new', 'pc-new2'].forEach((id) => { $(id).value = ''; });
    $('pc-username').value = this.me.user.display_name || '';
    showError($('pin-error'), '');
    this.opts.screens.show('pinchange');
    $('pc-old').focus();
  }

  async submitPinChange() {
    const o = $('pc-old').value, n = $('pc-new').value, n2 = $('pc-new2').value, err = $('pin-error');
    if (!o || !n || !n2) { showError(err, t('needAll')); return; }
    if (n !== n2) { showError(err, t('pinMismatch')); return; }
    const btn = $('pin-submit');
    btn.disabled = true; btn.textContent = t('savingPin'); showError(err, '');
    try {
      await api('/v1/auth/change-secret', { method: 'POST', body: { old_secret: o, new_secret: n } });
      ['pc-old', 'pc-new', 'pc-new2'].forEach((id) => { $(id).value = ''; });
      const me = await api('/v1/auth/me');
      this.me = me; setSession(me.user, null);
      await this.route();
    } catch (e) {
      ['pc-old', 'pc-new', 'pc-new2'].forEach((id) => { $(id).value = ''; });
      const pp = t('pinProblem');
      showError(err, e.code === 'WEAK_SECRET' && e.detail && pp && pp[e.detail] ? pp[e.detail] : errorMessage(e.code || 'NETWORK'));
    } finally { btn.disabled = false; btn.textContent = t('savePin'); }
  }

  /* ------------------------------------------------------------------- consent */
  async showConsent() {
    this.stage = 'consent';
    this.opts.screens.show('consent');
    this.accepted = new Set();
    await this.renderConsent();
  }

  async loadNotices() {
    const lang = getLang();
    if (this.noticeCache[lang]) return this.noticeCache[lang];
    const r = await api('/v1/privacy/notices?lang=' + encodeURIComponent(lang));
    this.noticeCache[lang] = r;
    return r;
  }

  async renderConsent() {
    const c = (this.me && this.me.consent) || { missing: [], outdated: [] };
    const pending = [...(c.missing || []), ...(c.outdated || [])];
    const needSelf = SELF_KINDS.filter((k) => pending.includes(k));
    const needGuardian = pending.includes('guardian_consent');
    const box = $('consent-notices');
    box.textContent = '';
    showError($('consent-error'), '');
    $('consent-help').hidden = !needSelf.length;
    $('consent-title').textContent = needSelf.length ? t('consentTitle') : t('guardianTitle');
    $('consent-guardian').hidden = !(needGuardian && !needSelf.length);
    if (needGuardian && !needSelf.length) { $('guardian-status').textContent = ''; return; }
    if (!needSelf.length) { await this.recheckConsent(); return; }

    let notices = null;
    const loading = document.createElement('p'); loading.className = 'an-help'; loading.textContent = t('noticeLoading'); box.appendChild(loading);
    try { notices = await this.loadNotices(); } catch (e) { showError($('consent-error'), t('noticeFailed')); box.textContent = ''; return; }
    box.textContent = '';

    const goBtn = document.createElement('button');
    goBtn.type = 'button'; goBtn.className = 'an-btn an-btn--primary an-btn--lg an-btn--block'; goBtn.disabled = true; goBtn.textContent = t('acceptContinue');
    const refresh = () => { goBtn.disabled = !needSelf.every((k) => this.accepted.has(k)); };

    needSelf.forEach((kind) => {
      const n = notices[kind] || { text: '' };
      const card = document.createElement('section'); card.className = 'notice';
      const h = document.createElement('h2'); h.textContent = t(kind === 'privacy_notice' ? 'noticePrivacy' : 'noticeAI'); card.appendChild(h);
      const body = document.createElement('div'); body.className = 'notice-body'; body.lang = getLang(); body.tabIndex = 0;
      body.setAttribute('role', 'region'); body.setAttribute('aria-label', h.textContent);
      // the first line of the file (VERSION:) is already removed by the server; the text is rendered as Markdown with raw HTML escaped
      renderTextInto(body, n.text || '');
      card.appendChild(body);
      const foot = document.createElement('div'); foot.className = 'notice-foot';
      const lab = document.createElement('label');
      const cb = document.createElement('input'); cb.type = 'checkbox'; cb.className = 'an-check'; cb.checked = this.accepted.has(kind);
      cb.addEventListener('change', () => { if (cb.checked) this.accepted.add(kind); else this.accepted.delete(kind); card.classList.toggle('is-done', cb.checked); refresh(); });
      const sp = document.createElement('span'); sp.textContent = t('accept');
      lab.append(cb, sp); foot.appendChild(lab);
      card.classList.toggle('is-done', cb.checked);
      card.appendChild(foot);
      box.appendChild(card);
    });

    goBtn.addEventListener('click', async () => {
      goBtn.disabled = true; goBtn.textContent = t('accepting'); showError($('consent-error'), '');
      try {
        for (const kind of needSelf) await api('/v1/me/consent', { method: 'POST', body: { kind } });
        await this.recheckConsent();
      } catch (e) {
        showError($('consent-error'), errorMessage(e.code || 'NETWORK'));
        goBtn.textContent = t('acceptContinue'); refresh();
      }
    });
    box.appendChild(goBtn);
  }

  /** Re-read consent from the server (after accepting, or when the teacher may have recorded the guardian form). */
  async recheckConsent() {
    const status = $('guardian-status');
    try {
      const me = await api('/v1/auth/me');
      this.me = me;
      if (me.must_change) return this.showPinChange();
      if (me.consent && me.consent.satisfied) return this.route();
      const pending = [...(me.consent.missing || []), ...(me.consent.outdated || [])];
      if (pending.some((k) => SELF_KINDS.includes(k))) return this.renderConsent();
      $('consent-guardian').hidden = false; $('consent-title').textContent = t('guardianTitle'); $('consent-help').hidden = true;
      $('consent-notices').textContent = '';
      status.textContent = t('stillWaiting');
    } catch (e) {
      showError($('consent-error'), errorMessage(e.code || 'NETWORK'));
    }
  }

  /* ------------------------------------------------------------------- sign out */
  async signOut() {
    try { await api('/v1/auth/logout', { method: 'POST', quiet401: true }); } catch (e) { /* already ended on the server: same result for the student */ }
    clearSession();
    this.me = null; this.lastLogin = null;
    this.opts.onSignedOut();
    this.opts.screens.show('signedout');
  }
}
