// One place for every call to the backend: session cookie + CSRF header (backend/tutor_core/auth/web.py), uniform errors,
// session-expired signal. The old X-User-Id stub header is only used in "legacy" mode, which is chosen automatically when the
// server has no /v1/auth router (the stdlib mock in ../mock and tools/dev_server.py still run the stub auth).
//
//   session mode : cookie `arcnave_session` (HttpOnly, sent by the browser) + header X-CSRF-Token on POST/PUT/PATCH/DELETE.
//                  The token comes from the readable cookie `arcnave_csrf` (login sets it) and falls back to the login body.
//   legacy mode  : header X-User-Id (config.userId / ?user= / localStorage arcnave.userId).
// Nothing secret is stored: no token, no PIN, no password in localStorage / URLs. Only the school code and UI preferences are remembered.
import { storage } from './storage.js';

const state = { cfg: { apiBase: '' }, mode: 'unknown', csrf: '', userId: '', user: null };
const expiredListeners = new Set();
const UNSAFE = new Set(['POST', 'PUT', 'PATCH', 'DELETE']);

export function configureApi(cfg, legacyUserId) {
  state.cfg = cfg || state.cfg;
  state.userId = legacyUserId || '';
}
export const apiBase = () => state.cfg.apiBase || '';
export const apiUrl = (path) => apiBase() + path;
export const getMode = () => state.mode;
export const setMode = (m) => { state.mode = m; };
export const currentUser = () => state.user;
export function setSession(user, csrf) { state.user = user || null; if (csrf) state.csrf = csrf; }
export function clearSession() { state.user = null; state.csrf = ''; }
export function onSessionExpired(fn) { expiredListeners.add(fn); return () => expiredListeners.delete(fn); }
export function signalExpired(code) { expiredListeners.forEach((fn) => { try { fn(code); } catch (e) { console.error(e); } }); }

export function readCookie(name) {
  try {
    const m = document.cookie.split('; ').find((c) => c.startsWith(name + '='));
    return m ? decodeURIComponent(m.slice(name.length + 1)) : '';
  } catch (e) { return ''; }
}
export const csrfToken = () => readCookie('arcnave_csrf') || state.csrf;

/** Credentials mode for fetch/XHR: cookies are sent to the same origin; to another origin only when apiBase is set (needs CORS on the server). */
export const credentialsMode = () => (state.cfg.apiBase ? 'include' : 'same-origin');

/** Auth headers for a request with this HTTP method. */
export function authHeaders(method = 'GET', extra) {
  const h = {};
  if (state.mode === 'legacy') h['X-User-Id'] = state.userId;
  else if (UNSAFE.has(String(method).toUpperCase())) {
    const c = csrfToken();
    if (c) h['X-CSRF-Token'] = c;
  }
  return Object.assign(h, extra || {});
}

export class ApiError extends Error {
  constructor(status, body, headerRetry) {
    super((body && body.code) || 'HTTP_' + status);
    this.status = status;
    this.body = body || null;
    this.code = (body && body.code) || (status === 401 ? 'SESSION_EXPIRED' : status === 403 ? 'FORBIDDEN' : status === 404 ? 'NOT_FOUND'
      : status === 429 ? 'RATE_LIMITED' : status >= 500 ? 'UPSTREAM_ERROR' : 'INVALID_REQUEST');
    const ra = body && (body.retry_after_s ?? body.retry_after);
    this.retryAfter = Number.isFinite(Number(ra)) && ra != null ? Number(ra) : (Number.isFinite(headerRetry) ? headerRetry : null);
    this.detail = (body && body.detail_code) || null;
  }
}

/** JSON request. Throws ApiError (typed body or mapped from status) or an Error with code NETWORK. 401 on a non-login call signals
 *  "session expired" to the app (back to the login screen with the S7 explanation). */
export async function api(path, { method = 'GET', body, headers, signal, quiet401 = false, text = false } = {}) {
  let res;
  try {
    res = await fetch(apiUrl(path), {
      method, signal, credentials: credentialsMode(),
      headers: authHeaders(method, { Accept: 'application/json', ...(body !== undefined ? { 'Content-Type': 'application/json' } : {}), ...(headers || {}) }),
      body: body !== undefined ? JSON.stringify(body) : undefined
    });
  } catch (e) {
    if (e && e.name === 'AbortError') throw e;
    throw Object.assign(new Error('network'), { code: 'NETWORK' });
  }
  if (res.ok) {
    if (text) return res.text();
    if (res.status === 204) return null;
    try { return await res.json(); } catch (e) { return null; }
  }
  let payload = null;
  try { payload = await res.json(); } catch (e) { /* not JSON (a proxy page) */ }
  const hdr = Number(res.headers.get('Retry-After'));
  const err = new ApiError(res.status, payload, Number.isFinite(hdr) && hdr > 0 ? hdr : null);
  if (res.status === 401 && !quiet401 && state.mode === 'session') signalExpired(err.code);
  throw err;
}

/** Probe which auth flavour the server speaks: 200 (session) | 401 (session, not signed in) | 404 (no auth router: legacy stub). */
export async function probeAuth() {
  if (!readCookie('arcnave_csrf')) {
    // No login cookie: the answer is "not signed in" for a server with auth, so skip the 401 probe (it would show up as a console error)
    // and ask a public endpoint instead: 200 = auth server, 404 = no auth router (legacy stub).
    try { await api('/v1/privacy/notices?lang=en', { quiet401: true }); state.mode = 'session'; return { signedIn: false, me: null }; }
    catch (e) { if (e instanceof ApiError && e.status === 404) { state.mode = 'legacy'; return { signedIn: true, me: null, legacy: true }; } throw e; }
  }
  try {
    const me = await api('/v1/auth/me', { quiet401: true });
    state.mode = 'session';
    return { signedIn: true, me };
  } catch (e) {
    if (e instanceof ApiError && e.status === 401) { state.mode = 'session'; return { signedIn: false, me: null }; }
    if (e instanceof ApiError && e.status === 404) { state.mode = 'legacy'; return { signedIn: true, me: null, legacy: true }; }
    throw e;
  }
}

/** The school code is the only login detail worth remembering (not secret). */
export const savedSchool = () => storage.get('arcnave.school') || '';
export const saveSchool = (code) => storage.set('arcnave.school', code);
