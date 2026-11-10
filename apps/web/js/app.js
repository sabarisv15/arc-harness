// Boot: brand, theme, language, auth routing (login -> PIN change -> consent -> picker/chat), menu, session-expired dialog.
import { initLang, getLang, setLang, onLang, t } from './i18n.js';
import { storage } from './storage.js';
import { ProfilePicker, loadProfile } from './profile.js';
import { ChatScreen } from './chat.js';
import { AuthFlow } from './auth.js';
import { configureApi, probeAuth, onSessionExpired, api, getMode, currentUser, ApiError } from './api.js';
import { applyTheme, setTheme, getTheme } from '../brand/js/theme.js';
import { wordmark, logo, icon, hydrateIcons } from '../brand/js/brand.js';

const DEFAULTS = { apiBase: '', userId: 'demo-student', schoolCode: '', uploadsEnabled: false, idleTimeoutMs: 60000, maxImageMB: 10, maxDocMB: 20 };
const cfg = { ...DEFAULTS, ...(window.ARCNAVE_CONFIG || {}) };
const q = new URLSearchParams(location.search);
if (q.get('api')) cfg.apiBase = q.get('api').replace(/\/+$/, '');            // e.g. ?api=http://192.168.1.10:8000
if (q.get('school')) cfg.schoolCode = q.get('school');
const legacyUserId = q.get('user') || storage.get('arcnave.userId') || cfg.userId;   // only used when the server has no login (stdlib mock / dev_server)
configureApi(cfg, legacyUserId);

const $ = (id) => document.getElementById(id);
const appEl = $('app');

/* ------------------------------------------------------------------ brand placeholders */
function hydrateBrand(root = document) {
  root.querySelectorAll('[data-wordmark]').forEach((n) => { n.replaceChildren(wordmark(n.dataset.wordmark, Number(n.dataset.width) || 120)); });
  root.querySelectorAll('[data-logo]').forEach((n) => { n.replaceChildren(logo(Number(n.dataset.size) || 32, n.dataset.logo, n.dataset.label || undefined)); n.style.display = n.style.display || 'inline-flex'; });
  hydrateIcons(root);
}

/** Fill every [data-i18n] (text) and [data-i18n-attr="attr:key;attr2:key2"] element. */
function applyStatic() {
  document.querySelectorAll('[data-i18n]').forEach((n) => { n.textContent = t(n.getAttribute('data-i18n')); });
  document.querySelectorAll('[data-i18n-attr]').forEach((n) => {
    n.getAttribute('data-i18n-attr').split(';').forEach((pair) => {
      const [attr, key] = pair.split(':');
      if (attr && key) n.setAttribute(attr.trim(), t(key.trim()));
    });
  });
  document.title = 'ArcNave';
  document.querySelectorAll('#seg-lang button').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.lang === getLang())));
  document.querySelectorAll('#seg-theme button').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.themePref === getTheme())));
  syncThemeIcon();
}

function syncThemeIcon() {
  const dark = document.documentElement.dataset.theme === 'dark';
  const btn = $('rail-theme');
  btn.replaceChildren(icon(dark ? 'sun' : 'moon', { size: 20 }));
}

/* ------------------------------------------------------------------ screens */
const SHELL_SCREENS = new Set(['picker', 'chat']);
const screens = {
  show(name) {
    appEl.dataset.screen = name;
    ['boot', 'login', 'pinchange', 'consent', 'signedout'].forEach((n) => { $('screen-' + n).hidden = n !== name; });
    $('shell').hidden = !SHELL_SCREENS.has(name);
    $('screen-picker').hidden = name !== 'picker';
    $('screen-chat').hidden = name !== 'chat';
    document.body.classList.toggle('is-empty', name === 'chat' ? !chat.messages.length : false);
    if (!SHELL_SCREENS.has(name)) closeMenu();
  }
};

/* ------------------------------------------------------------------ language + theme + motion */
initLang((navigator.language || '').startsWith('ta') ? 'ta' : 'en');          // a saved UI language wins
function setMotion(reduced) {
  if (reduced) document.documentElement.dataset.motion = 'reduced'; else delete document.documentElement.dataset.motion;
  storage.set('arcnave.motion', reduced ? 'reduced' : 'normal');
}
if (storage.get('arcnave.motion') === 'reduced') setMotion(true);
applyTheme();
new MutationObserver(syncThemeIcon).observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });

/* ------------------------------------------------------------------ chat + picker */
const picker = new ProfilePicker($('screen-picker'), {
  apiBase: cfg.apiBase, userId: legacyUserId,
  onDone: (p) => { chat.setProfile(p); screens.show('chat'); chat.input.focus(); }
});
const chat = new ChatScreen($('screen-chat'), cfg, legacyUserId);

function openPicker() { picker.show(chat.profile || picker.state); screens.show('picker'); }

document.querySelectorAll('.btn-lang').forEach((b) => b.addEventListener('click', () => setLang(getLang() === 'ta' ? 'en' : 'ta')));
$('btn-profile').addEventListener('click', openPicker);
$('rail-profile').addEventListener('click', openPicker);
$('menu-profile').addEventListener('click', () => { closeMenu(); openPicker(); });
$('pick-cancel').addEventListener('click', () => { if (chat.profile) screens.show('chat'); });
$('rail-new').addEventListener('click', () => { if (chat.profile) { chat.newChat(); screens.show('chat'); chat.input.focus(); } });
$('rail-theme').addEventListener('click', () => setTheme(document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark') && applyStatic());
$('rail-account').addEventListener('click', openMenu);
document.querySelectorAll('.menu-btn').forEach((b) => b.addEventListener('click', openMenu));
onLang(() => { applyStatic(); picker.relabel(); document.documentElement.lang = getLang(); });
const origNewChat = chat.newChat.bind(chat);
chat.newChat = () => { origNewChat(); document.body.classList.add('is-empty'); };
const origRefreshEmpty = () => document.body.classList.toggle('is-empty', chat.emptyEl && !chat.emptyEl.hidden);
new MutationObserver(origRefreshEmpty).observe($('empty'), { attributes: true, attributeFilter: ['hidden'] });

/* ------------------------------------------------------------------ menu */
let menuOpener = null;
function userInitials(name) {
  const w = String(name || 'A').trim().split(/\s+/).filter(Boolean);
  return ((w[0] || 'A')[0] + (w.length > 1 ? w[w.length - 1][0] : '')).toUpperCase();
}
function openMenu() {
  menuOpener = document.activeElement;
  const u = currentUser();
  $('menu-avatar').textContent = userInitials(u && u.display_name);
  $('menu-title').textContent = (u && u.display_name) || 'ArcNave';
  $('menu-sub').textContent = u ? `${t('class')} ${u.cls ?? ''}`.trim() : '';
  $('opt-motion').checked = document.documentElement.dataset.motion === 'reduced';
  applyStatic();
  $('menu').hidden = false;
  $('menu').querySelector('.menu-card button[data-close]').focus();
}
function closeMenu() {
  if ($('menu').hidden) return;
  $('menu').hidden = true;
  if (menuOpener && menuOpener.focus) menuOpener.focus();
}
$('menu').addEventListener('click', (e) => { if (e.target.closest('[data-close]')) closeMenu(); });
document.addEventListener('keydown', (e) => { if (e.key === 'Escape') closeMenu(); });
$('seg-lang').addEventListener('click', (e) => { const b = e.target.closest('button[data-lang]'); if (b) setLang(b.dataset.lang); });
$('seg-theme').addEventListener('click', (e) => { const b = e.target.closest('button[data-theme-pref]'); if (b) { setTheme(b.dataset.themePref); applyStatic(); } });
$('opt-motion').addEventListener('change', (e) => setMotion(e.target.checked));

/* ------------------------------------------------------------------ auth flow */
let expiredFor = null;                                       // user id whose session ended while the chat was open
const auth = new AuthFlow({
  cfg, screens,
  onReady: (me) => {
    if (expiredFor) {
      const same = me.user.id === expiredFor;
      expiredFor = null;
      if (!same) { location.reload(); return; }
      screens.show('chat'); chat.input.focus(); return;       // same student signed in again: the chat (and the typed draft) is still there
    }
    startApp(me);
  },
  onSignedOut: () => { chat.newChat(); chat.profile = null; picker.reset(); $('input').value = ''; expiredFor = null; }
});

async function startApp(me) {
  picker.userKey = me.user.id;
  $('rail-account').textContent = userInitials(me.user.display_name);
  await picker.refreshCatalog();                                // subjects come from GET /v1/profiles (needs the session)
  const p = loadProfile(me.user.id);
  const defaults = { cls: me.user.cls || 10, medium: me.user.medium || 'en' };
  if (p) { picker.show(p); chat.setProfile(p); screens.show('chat'); chat.input.focus(); }
  else { picker.show(defaults); screens.show('picker'); }
}

/* ------------------------------------------------------------------ session expired (board S7-Expired) */
const expiredEl = $('expired');
onSessionExpired(() => {
  if (!SHELL_SCREENS.has(appEl.dataset.screen) || !expiredEl.hidden) return;
  const u = currentUser();
  expiredFor = u ? u.id : null;
  chat.cancelTurn();
  $('expired-keep').hidden = !$('input').value.trim();
  expiredEl.hidden = false;
  $('expired-signin').focus();
});
$('expired-signin').addEventListener('click', () => { expiredEl.hidden = true; auth.showLogin({ keepDraft: false }); });

/* ------------------------------------------------------------------ toast */
export function toast(text, ms = 3500) {
  const host = $('toast');
  const el = document.createElement('div'); el.className = 'an-toast'; el.textContent = text;
  host.replaceChildren(el);
  setTimeout(() => { if (el.parentNode === host) el.remove(); }, ms);
}

/* ------------------------------------------------------------------ ARCNAVE: raw chat mode */
// ARCNAVE_CHAT_MODE=raw (Colab notebook 06): the answer model alone. A plain chat screen: no library picker, no class chip,
// no suggestions or uploads (app.css .raw-chat); one line under the composer says the answers are not from the textbook.
function startRaw() {
  document.body.classList.add('raw-chat');
  document.querySelector('#empty .greet').dataset.i18n = 'rawTitle';
  document.querySelector('#empty .help').dataset.i18n = 'rawHelp';
  document.querySelector('#composer .ai-hint').dataset.i18n = 'rawHint';
  $('input').dataset.i18nAttr = 'placeholder:rawPlaceholder;aria-label:rawPlaceholder';
  document.querySelector('#composer .hard-text').dataset.i18n = 'rawThink';
  document.querySelector('#composer .hard').dataset.i18nAttr = 'title:rawThinkHint';
  document.querySelectorAll('#menu .btn-signout, #rail-account').forEach((b) => { b.hidden = true; });
  applyStatic();
  chat.setProfile({ cls: null, subject: null, medium: getLang() });
  screens.show('chat');
  chat.input.focus();
}

/* ------------------------------------------------------------------ boot */
async function boot() {
  hydrateBrand();
  applyStatic();
  screens.show('boot');
  try {
    const health = await api('/v1/health', { quiet401: true }).catch(() => null);
    if (health && typeof health.attachments_enabled === 'boolean') cfg.uploadsEnabled = health.attachments_enabled;
    if (health && health.chat_mode === 'raw') { startRaw(); return; }
    const r = await probeAuth();
    if (r.legacy) {                                               // stub-auth server (mock / dev_server): old behaviour
      document.querySelectorAll('#menu .btn-signout, #rail-account').forEach((b) => { b.hidden = true; });   // no accounts on this server
      const p = loadProfile(null);
      await picker.refreshCatalog();
      picker.show(p || null); if (p) { chat.setProfile(p); screens.show('chat'); } else screens.show('picker');
      return;
    }
    if (!r.signedIn) { auth.showLogin(); return; }
    await auth.resume(r.me);
  } catch (e) {
    auth.showLogin();
    const el = $('login-error');
    el.textContent = t('errors.NETWORK'); el.hidden = false;
  }
}
boot();
