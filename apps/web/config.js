// Deployment settings. Edit this one file to point the UI at the real backend.
//   apiBase: ''                      -> same origin as this page (api.py serves this folder itself: config.static_dir)  [default]
//   apiBase: 'http://10.0.0.5:8000'  -> another host: api.py then needs its CORS flag (config.cors_allow_origins, default OFF) AND the
//                                       auth allowed_origins setting, because the session cookie is SameSite=Strict. Same origin needs none of this.
// Can also be overridden per visit: index.html?api=http://host:8000&school=demo-school
window.ARCNAVE_CONFIG = {
  apiBase: '',
  schoolCode: '',              // set to the school's code to hide the "School code" box on the login screen (e.g. 'demo-school'); '' = students type it once, it is remembered
  userId: 'demo-student',      // ONLY for servers without login (tools/dev_server.py, ui/mock): sent as X-User-Id. The integrated backend ignores it.
  uploadsEnabled: false,       // overwritten at start-up by GET /v1/health -> attachments_enabled (the backend decides)
  idleTimeoutMs: 60000,        // no bytes at all for this long = connection lost (the server sends a `: ping` comment every ~15 s, even while thinking)
  maxImageMB: 10,              // backend limits (files/limits.py): shown to the student; the server enforces the real ones
  maxDocMB: 20
};
