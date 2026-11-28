// Recorded workflows (2026-11-28 W2): the user shows Arcnave a browser task once and it is kept as plain-language
// steps the agent can read back and repeat.
//
// Sources:
//   Claude in Chrome "Record a workflow" (docs/reference/anthropic-raw/inv/raw/APP/ha-12012173.txt:85-91): click the
//     record icon, perform the steps, stop recording, save it as a shortcut; shortcuts can be edited or deleted
//     (:107-112: "Edit or delete shortcuts through the extension settings").
//   Chrome DevTools Recorder (developer.chrome.com/docs/devtools/recorder): a recording is a list of steps (navigate,
//     click, change, keyDown ...) each with the page URL and the element's selectors (ARIA name, id, CSS path); we keep
//     the same idea with the agent's own action names, so a step reads like a browser-tool call.
//   Secrets: Claude never enters passwords, card numbers or one-time codes (ha-12902446:35); a recording keeps only a
//     placeholder for them, never the value.
// One store (userData/workflows.json) for both recorders: the built-in browser (browser.cjs Pane) and the Chrome
// extension (POST /ext/workflow on the broker). The agent reads it with the broker actions workflows_list and
// workflow_get.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');

const SECRET = '<the user types their secret here>';
const ACTIONS = new Set(['navigate', 'click', 'type', 'select', 'key', 'back', 'forward', 'reload', 'tab_new', 'tab_select']);
const MAX_STEPS = 500;
const MAX_WORKFLOWS = 500;

const str = (v, n) => (typeof v === 'string' ? v.replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f]/g, '').slice(0, n) : '');
const one = (v, n) => str(v, n).replace(/\s+/g, ' ').trim();
const webUrl = (u) => { try { const x = new URL(String(u || '')); return x.protocol === 'http:' || x.protocol === 'https:' ? x.href.slice(0, 2048) : ''; } catch { return ''; } };

/** One step from a recorder (the page, the pane or the extension: untrusted shape) -> a clean step, or null. */
function normStep(s) {
  if (!s || typeof s !== 'object' || !ACTIONS.has(s.action)) return null;
  const out = { action: s.action, url: webUrl(s.url) };
  const t = s.target && typeof s.target === 'object' ? s.target : null;
  if (t) {
    out.target = { role: one(t.role, 40) || 'generic', name: one(t.name, 200), selector: one(t.selector, 500) };
    const tag = one(t.tag, 20).toLowerCase();
    if (/^[a-z][a-z0-9-]*$/.test(tag)) out.target.tag = tag;
    const text = one(t.text, 200);
    if (text && text !== out.target.name) out.target.text = text;
    if (t.sensitive === true) out.target.sensitive = true;
  }
  if (s.action === 'type') {
    // a field the recorder marked as a password / card / one-time-code field never keeps its text, whatever was sent
    out.text = out.target && out.target.sensitive ? SECRET : str(s.text, 2000);
  } else if (s.action === 'select' || s.action === 'key') {
    out.text = one(s.text, 200);
    if (!out.text) return null;
  }
  if (s.action === 'navigate' && !out.url) return null;
  if (s.action === 'click' && !out.target) return null;
  out.desc = describe(out);
  return out;
}

const q = (s) => '"' + s + '"';
function what(t) {
  if (!t) return 'the page';
  const role = t.role && t.role !== 'generic' ? t.role : 'element';
  const name = t.name || t.text || '';
  return name ? `the ${role} ${q(name)}` : `the ${role} at ${t.selector || '?'}`;
}

/** The plain-language line shown to the user and read by the agent. */
function describe(s) {
  switch (s.action) {
    case 'navigate': return 'Go to ' + s.url;
    case 'click': return 'Click ' + what(s.target);
    case 'type': return s.text === SECRET ? `In ${what(s.target)}, the user types their secret (not recorded)` : `Type ${q(s.text)} into ${what(s.target)}`;
    case 'select': return `Choose ${q(s.text)} in ${what(s.target)}`;
    case 'key': return 'Press ' + s.text + (s.target ? ' in ' + what(s.target) : '');
    case 'back': return 'Go back';
    case 'forward': return 'Go forward';
    case 'reload': return 'Reload the page';
    case 'tab_new': return 'Open a new tab' + (s.url ? ' at ' + s.url : '');
    case 'tab_select': return 'Switch to the tab' + (s.url ? ' showing ' + s.url : '');
    default: return s.action;
  }
}

/** Steps as recorded -> clean list; drops repeats a recorder can send twice (the same click or key within one step). */
function normSteps(list) {
  const out = [];
  for (const s of Array.isArray(list) ? list : []) {
    const n = normStep(s);
    if (!n) continue;
    const prev = out[out.length - 1];
    if (prev && (n.action === 'navigate' || n.action === 'tab_select') && prev.action === n.action && prev.url === n.url) continue;
    out.push(n);
    if (out.length >= MAX_STEPS) break;
  }
  return out;
}

const normName = (n) => one(n, 100);

class Workflows {
  /** file: userData/workflows.json. onChange(list) after every change (the app tells its page). */
  constructor(file, onChange) {
    this.file = file;
    this.onChange = onChange || (() => {});
    this.items = this.load();
  }

  load() {
    try {
      const d = JSON.parse(fs.readFileSync(this.file, 'utf8'));
      return Array.isArray(d.workflows) ? d.workflows.filter((w) => w && typeof w.id === 'string' && Array.isArray(w.steps)) : [];
    } catch { return []; }
  }

  save() {
    // write to a temp file, then rename: a crash mid-write never leaves half a file
    try {
      fs.mkdirSync(path.dirname(this.file), { recursive: true });
      const tmp = this.file + '.tmp';
      fs.writeFileSync(tmp, JSON.stringify({ version: 1, workflows: this.items }, null, 2));
      fs.renameSync(tmp, this.file);
    } catch { /* best effort */ }
    try { this.onChange(this.list()); } catch { /* page gone */ }
  }

  /** Summaries, newest first: {id, name, created, source, steps (count), start_url}. */
  list() {
    return this.items.slice().sort((a, b) => String(b.created).localeCompare(String(a.created)))
      .map((w) => ({ id: w.id, name: w.name, created: w.created, source: w.source, steps: w.steps.length,
        start_url: (w.steps.find((s) => s.url) || {}).url || '' }));
  }

  get(id) { const w = this.items.find((x) => x.id === String(id || '')); return w ? JSON.parse(JSON.stringify(w)) : null; }

  /** {name, steps, source} -> the saved workflow; throws with a message the user can read. */
  add(p) {
    const steps = normSteps(p && p.steps);
    if (!steps.length) throw new Error('Nothing was recorded: no steps to save.');
    const name = normName(p && p.name) || ('Workflow ' + new Date().toISOString().slice(0, 16).replace('T', ' '));
    const w = { id: crypto.randomBytes(8).toString('hex'), name, created: new Date().toISOString(),
      source: p && p.source === 'chrome' ? 'chrome' : 'pane', steps };
    this.items.push(w);
    if (this.items.length > MAX_WORKFLOWS) this.items.splice(0, this.items.length - MAX_WORKFLOWS);
    this.save();
    return this.get(w.id);
  }

  rename(id, name) {
    const w = this.items.find((x) => x.id === String(id || ''));
    const n = normName(name);
    if (!w || !n) return null;
    w.name = n;
    this.save();
    return this.get(w.id);
  }

  remove(id) {
    const n = this.items.length;
    this.items = this.items.filter((x) => x.id !== String(id || ''));
    if (this.items.length === n) return false;
    this.save();
    return true;
  }
}

module.exports = { Workflows, normStep, normSteps, describe, SECRET, ACTIONS };
