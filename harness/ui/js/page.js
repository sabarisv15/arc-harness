// A thread: one chat in its sheet. Head (back, tabs or title, menu, Share), the turns, the dock with the composer,
// the right rail (sources, files, skills, memory) and a viewer for a file. Turns are built two ways from the same
// shapes: from a saved session's records (reopen) and from live events.
import { h, icon, fmtBytes, baseName, cleanTask, copyText, toast, ago } from './util.js';
import { render, settledCut } from './md.js';
import { menu, popover, download, confirmBox, promptText } from './ui.js';
import { db, stripNote, skillTitle, skillIcon } from './state.js';
import * as api from './api.js';

const short = (s, n = 70) => { s = String(s == null ? '' : s).replace(/\s+/g, ' ').trim(); return s.length > n ? s.slice(0, n - 1) + '…' : s; };
const host = (u) => { try { return new URL(u).host.replace(/^www\./, ''); } catch (e) { return short(u, 40); } };
const fileOf = (a) => baseName(a.path || a.file || a.file_path || '');
const secs = (s) => { s = Math.max(0, Math.round(s)); return s < 60 ? s + 's' : Math.floor(s / 60) + 'm ' + (s % 60) + 's'; };
export const UPLOAD_COPY = /^docs\/[0-9a-f]{16}\//;
const isImage = (p) => /\.(png|jpe?g|gif|webp|svg)$/i.test(p);
export const fileKind = (p) => isImage(p) ? ['fileImage', 'Image'] : /\.html?$/i.test(p) ? ['app', 'App'] : /\.(md|txt|docx?|pdf|tex)$/i.test(p) ? ['note', 'Document']
  : /\.(csv|tsv|xlsx?)$/i.test(p) ? ['sheet', 'Spreadsheet'] : /\.(pptx?)$/i.test(p) ? ['slides', 'Presentation'] : /\.(py|js|ts|rs|css|json|sh|ya?ml|toml)$/i.test(p) ? ['fileCode', 'Code'] : ['file', 'File'];

/** What a tool call did, in plain words: [icon, text, code?]. */
function say(name, a = {}) {
  switch (name) {
    case 'bash': return ['term', 'Ran', short(a.command || a.cmd, 64)];
    case 'read': return ['fileSearch', 'Read ' + (fileOf(a) || 'a file')];
    case 'write': return ['filePen', 'Wrote ' + (fileOf(a) || 'a file')];
    case 'edit': return ['pen', 'Edited ' + (fileOf(a) || 'a file')];
    case 'grep': return ['search', 'Searched the files for', short(a.pattern, 40)];
    case 'glob': return ['search', 'Looked for files', short(a.pattern, 40)];
    case 'view_pages': return ['eye', 'Looked at pages of ' + (fileOf(a) || baseName(a.doc) || 'the document')];
    case 'load_skill': return ['spark', 'Using the skill “' + short(a.name || a.skill, 30) + '”'];
    case 'todo_write': return ['list', 'Updated its to-do list'];
    case 'ask_user': return ['chat', 'Asked you a question'];
    case 'confirm_action': return ['shield', 'Asked for your OK'];
    case 'run_subagent': return ['bot', 'Sent a helper: ' + short(a.description || a.task || a.prompt, 56)];
    case 'wide_research': return ['users', 'Researching widely: ' + short(a.topic || a.question || a.query, 50)];
    case 'check_page': return ['eye', 'Checked the page in a browser'];
    case 'web_fetch': return ['globe', 'Reading ' + host(a.url || '')];
    case 'web_search': return ['globe', 'Searching the web', short(a.query || a.q, 46)];
    case 'render_animation': return ['image', 'Rendered an animation'];
    case 'make_picture': return ['image', 'Drew a picture: ' + short(a.topic || a.title, 44)];
    default: return ['spark', name.replace(/_/g, ' ')];
  }
}

class Turn {
  constructor(page, { q, atts = [], t0 = Date.now() / 1000, live = false, n = 1 }) {
    this.page = page; this.q = q; this.atts = atts; this.t0 = t0; this.t1 = null; this.live = live; this.n = n;
    this.status = live ? 'run' : 'done';
    this.steps = []; this.thinking = ''; this.draft = ''; this.answer = ''; this.settled = 0; this.shown = 0; this.pendingFinal = null;
    this.files = []; this.cards = new Map(); this.statusText = ''; this.userToggled = false; this.raf = 0; this.web = [];

    const when = new Date(t0 * 1000);
    this.whenEl = h('div', { class: 'turn-when', text: when.toLocaleDateString(undefined, { weekday: 'long', month: 'short', day: 'numeric' }) + ' ' + when.toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' }), hidden: true });
    this.bubble = h('div', { class: 'q-bubble' + (q.length > 600 ? ' long' : '') }, q,
      atts.length ? h('div', { class: 'q-atts' }, atts.map((n) => h('span', { class: 'q-att' }, icon('clip', 13), short(n, 36)))) : null);
    this.qEl = h('header', { class: 'q' },
      h('span', { class: 'q-tools' }, h('span', { text: when.toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' }) }),
        h('button', { class: 'ib sm', type: 'button', 'data-tip': 'Edit and ask again', 'aria-label': 'Edit this question', onclick: () => this.edit() }, icon('pen', 15)),
        h('button', { class: 'ib sm', type: 'button', 'data-tip': 'Copy', 'aria-label': 'Copy this question', onclick: (e) => copyText(this.q, e.currentTarget) }, icon('copy', 15))),
      this.bubble);
    this.workB = h('b');
    this.workT = h('span', { class: 't' });
    this.workNow = h('span', { class: 'now' });
    const chev = icon('chev', 14); chev.classList.add('chev');
    this.workHead = h('button', { class: 'work-head', type: 'button', 'aria-expanded': 'false', onclick: () => { this.userToggled = true; this.setOpen(!this.work.classList.contains('open')); } }, this.workB, this.workT, this.workNow, chev);
    this.list = h('ol', { class: 'work-list' });
    this.work = h('section', { class: 'work' }, this.workHead, this.list);
    this.cardBox = h('div', {});
    this.ansSettled = h('div', { class: 'ans-part' });
    this.ansTail = h('div', { class: 'ans-part' });
    this.ans = h('div', { class: 'ans md' }, this.ansSettled, this.ansTail);
    this.notes = h('div', {});
    this.filesEl = h('div', { class: 'files', hidden: true });
    this.acts = h('footer', { class: 'acts', hidden: true });
    this.el = h('article', { class: 'turn', 'data-status': this.status }, this.whenEl, this.qEl, this.work, this.cardBox, this.ans, this.notes, this.filesEl, this.acts);
    if (live) this.timer = setInterval(() => this.paintHead(), 1000);
  }

  setOpen(open) { this.work.classList.toggle('open', open); this.workHead.setAttribute('aria-expanded', String(open)); }
  setStatus(s) { this.status = s; this.el.dataset.status = s; if (s !== 'run' && this.timer) { clearInterval(this.timer); this.timer = 0; } }

  // ------------------------------------------------------------ the work line and its steps
  paintHead() {
    const run = this.status === 'run';
    const took = secs((run ? Date.now() / 1000 : (this.t1 || this.t0)) - this.t0);
    this.workB.textContent = run ? (this.cards.size ? 'Awaiting response' : this.steps.some((s) => s.kind === 'tool') || this.draft ? 'Working' : 'Thinking')
      : this.status === 'stopped' ? 'Stopped' : this.status === 'error' ? 'Stopped by an error' : this.status === 'blocked' ? 'Not answered' : 'Finished';
    this.workT.textContent = this.t1 || run ? took : '';
    const last = [...this.steps].reverse().find((s) => s.kind === 'tool' && s.state === 'run');
    this.workNow.textContent = run ? (this.statusText || (last ? '· ' + last.text + (last.code ? ' ' + last.code : '') : '')) : '';
    this.work.classList.toggle('empty', !this.steps.length);
  }

  addStep(s) {
    let ic = s.kind === 'think' ? 'bulb' : s.kind === 'plan' ? 'list' : 'note';
    if (s.kind === 'tool') { const w = say(s.name, s.args); ic = w[0]; s.text = w[1]; s.code = w[2] || ''; this.harvest(s); }
    s.textEl = h('button', { class: 'step-text', type: 'button', onclick: () => this.toggleDetail(s) });
    s.durEl = h('span', { class: 'step-dur' });
    s.el = h('li', { class: 'step' + (s.kind === 'note' ? ' note' : ''), 'data-state': s.state || 'done' }, s.kind === 'note' ? h('span') : icon(ic, 15), s.textEl, s.durEl);
    this.paintStep(s);
    this.steps.push(s);
    this.list.append(s.el);
    return s;
  }

  /** Web pages a step read or found: they are this turn's web sources. */
  harvest(s) {
    const add = (url, title) => { if (/^https?:\/\//.test(url) && !this.web.some((w) => w.url === url)) this.web.push({ url, host: host(url), title: title || '' }); };
    if (s.name === 'web_fetch' && s.args && s.args.url) add(String(s.args.url));
    if (s.name === 'web_search' && s.result) {
      const text = typeof s.result === 'string' ? s.result : JSON.stringify(s.result);
      for (const m of text.matchAll(/https?:\/\/[^\s"'<>)\]\\]+/g)) { if (this.web.length < 40) add(m[0].replace(/[.,;]+$/, '')); }
    }
    this.page.paintRail();
  }

  paintStep(s) {
    s.el.dataset.state = s.state || 'done';
    s.textEl.replaceChildren(s.text || '', ...(s.code ? [' ', h('code', { text: s.code })] : []));
    s.durEl.textContent = s.dur >= 1 ? secs(s.dur) : '';
  }

  toggleDetail(s) {
    if (s.detailEl) { s.detailEl.remove(); s.detailEl = null; return; }
    let body = '';
    if (s.kind === 'tool') {
      const args = Object.entries(s.args || {}).map(([k, v]) => `${k}: ${typeof v === 'string' ? v : JSON.stringify(v)}`).join('\n');
      body = [args, s.result != null ? '→ ' + (typeof s.result === 'string' ? s.result : JSON.stringify(s.result)) : ''].filter(Boolean).join('\n\n');
    } else body = s.full || '';
    if (!body || body === s.text) return;
    s.detailEl = h('pre', { class: 'step-detail', text: body.length > 6000 ? body.slice(0, 6000) + '\n…' : body });
    s.el.append(s.detailEl);
  }

  think(text) {
    this.thinking += text;
    if (!this.thinkStep) this.thinkStep = this.addStep({ kind: 'think', state: 'run', text: 'Thinking' });
    this.thinkStep.full = this.thinking;
    this.later();
  }

  endThinking() {
    const s = this.thinkStep;
    if (!s) return;
    s.state = 'done'; s.text = 'Thought about it'; this.paintStep(s);
    this.thinkStep = null; this.thinking = '';
  }

  /** Text written before a tool call is a remark on the way, not the answer: it moves into the steps. */
  demoteDraft() {
    const t = this.draft.trim();
    this.draft = ''; this.settled = 0; this.shown = 0;
    this.ansSettled.replaceChildren(); this.ansTail.replaceChildren();
    if (t) this.addStep({ kind: 'note', text: short(t, 400), full: t });
  }

  // ------------------------------------------------------------ the answer
  later() { if (!this.raf) this.raf = requestAnimationFrame(() => { this.raf = 0; this.paint(); }); }

  paint() {
    if (this.thinkStep && this.status === 'run') {
      const tail = this.thinking.replace(/\s+/g, ' ').trim();
      this.thinkStep.text = tail ? 'Thinking: ' + (tail.length > 110 ? '…' + tail.slice(-110) : tail) : 'Thinking';
      this.paintStep(this.thinkStep);
    }
    if (this.draft && (this.status === 'run' || this.pendingFinal != null)) {
      // Text arrives in bursts; it is shown at an even pace (a few characters a frame, faster when far behind),
      // the way ChatGPT and Claude smooth their streams, so words flow instead of jumping in.
      const behind = this.draft.length - this.shown;
      if (behind > 0) { this.shown = Math.min(this.draft.length, this.shown + Math.max(2, Math.ceil(behind / 14))); if (document.hidden) this.shown = this.draft.length; }
      let text = this.draft.slice(0, this.shown);
      if (this.shown < this.draft.length) { const sp = text.lastIndexOf(' '); if (sp > this.settled && text.length - sp < 24) text = text.slice(0, sp + 1); }   // whole words
      if (this.shown >= this.draft.length && this.pendingFinal != null) {            // caught up with the finished answer
        const fin = this.pendingFinal, st = this.finishAs; this.pendingFinal = null; this.finishAs = null;
        this.setAnswer(fin); this.draft = '';
        if (st) this.finish(st); else { this.paintHead(); }
        this.page.onGrow(); return;
      }
      if (this.shown < this.draft.length) this.later();
      const cut = settledCut(text, this.settled);
      if (cut > this.settled) { this.ansSettled.append(render(text.slice(this.settled, cut))); this.settled = cut; }
      const tail = render(text.slice(this.settled));
      const caret = h('span', { class: 'caret' });
      const lastBlock = tail.lastElementChild;
      if (lastBlock && /^(P|LI|H[1-6])$/.test(lastBlock.tagName)) lastBlock.append(caret); else tail.append(caret);
      this.ansTail.replaceChildren(tail);
    }
    this.paintHead();
    this.page.onGrow();
  }

  setAnswer(text) {
    this.answer = text || '';
    this.ansTail.replaceChildren();
    this.ansSettled.replaceChildren(render(this.answer));
    for (const w of this.ansSettled.querySelectorAll('.table-wrap')) this.tableTools(w);
    this.page.paintRail();
  }

  /** Copy or save a table (shown when the pointer is on it). */
  tableTools(wrap) {
    const rows = () => [...wrap.querySelectorAll('tr')].map((tr) => [...tr.children].map((c) => c.textContent.replace(/\s+/g, ' ').trim()));
    wrap.append(h('div', { class: 'table-tools' },
      h('button', { class: 'ib sm', type: 'button', 'data-tip': 'Copy table', 'aria-label': 'Copy table', onclick: (e) => copyText(rows().map((r) => r.join('\t')).join('\n'), e.currentTarget) }, icon('copy', 15)),
      h('button', { class: 'ib sm', type: 'button', 'data-tip': 'Download CSV', 'aria-label': 'Download table as CSV', onclick: () => download('table.csv', '﻿' + rows().map((r) => r.map((c) => { const s = /^[=+\-@\t\r]/.test(c) ? "'" + c : c; return '"' + s.replace(/"/g, '""') + '"'; }).join(',')).join('\r\n'), 'text/csv;charset=utf-8') }, icon('down', 15)),
      h('button', { class: 'ib sm', type: 'button', 'data-tip': 'Open large', 'aria-label': 'Open table large', onclick: () => this.page.app.showNode('Table', (() => { const d = h('div', { class: 'md' }); const t = wrap.querySelector('table').cloneNode(true); d.append(h('div', { class: 'table-wrap' }, t)); return d; })()) }, icon('expand', 15))));
  }

  note(text, kind = '') { this.notes.append(h('div', { class: 'ans-note ' + kind, text })); }

  /** The finished answer came: let the text that is still flowing reach its end, then settle it. */
  final(text) {
    if (this.status === 'run' && this.shown > 0 && text.startsWith(this.draft.slice(0, this.shown)) && text.length > this.shown) { this.draft = text; this.pendingFinal = text; this.later(); }
    else { this.setAnswer(text); this.draft = ''; this.later(); }
  }

  finish(status) {
    if (this.status !== 'run' && status !== 'blocked') return;
    if (this.pendingFinal != null && status === 'done') { this.finishAs = status; return; }     // settles when the text has caught up
    if (this.pendingFinal != null) { this.setAnswer(this.pendingFinal); this.pendingFinal = null; this.draft = ''; }
    this.endThinking();
    for (const s of this.steps) if (s.state === 'run') { s.state = status === 'done' ? 'done' : 'fail'; this.paintStep(s); }
    this.t1 = this.t1 || Date.now() / 1000;
    this.setStatus(status);
    if (!this.answer && this.draft.trim()) this.setAnswer(this.draft);
    this.draft = '';
    this.cards.forEach((c) => c.el.remove()); this.cards.clear();
    if (status === 'stopped') this.note('You stopped this answer.', 'quiet');
    if (!this.userToggled) this.setOpen(false);
    this.paintHead();
    this.paintFoot();
  }

  cites() {
    const out = new Map();
    for (const m of this.answer.matchAll(/\[([^\[\]\n]{2,90}?),? p(?:p|g)?\.? ?(\d+(?:\s?[-–]\s?\d+)?)\]/g)) {
      const k = m[1].trim(); if (!out.has(k)) out.set(k, new Set()); out.get(k).add(m[2]);
    }
    return [...out].map(([name, pages]) => ({ name, pages: [...pages] }));
  }

  sourceCount() { return this.web.length + this.cites().length + this.atts.length; }

  paintFoot() {
    const p = this.page;
    this.filesEl.hidden = !this.files.length;
    if (this.files.length) {
      this.filesEl.replaceChildren(this.files.length > 1 ? h('div', { class: 'files-head', text: this.files.length + ' files' }) : null,
        ...this.files.map((f) => h('button', { class: 'file-row', type: 'button', title: f.path, onclick: () => p.openFile(f) },
          h('span', { class: 'file-thumb' }, isImage(f.path) ? h('img', { src: api.fileUrl(p.ws, f.path), alt: '', loading: 'lazy' }) : icon(fileKind(f.path)[0], 20)),
          h('div', {}, h('b', { text: baseName(f.path) }), h('small', { text: fileKind(f.path)[1] + ' · ' + fmtBytes(f.size) })),
          h('a', { class: 'ib', href: api.fileUrl(p.ws, f.path, true), download: baseName(f.path), 'data-tip': 'Download', 'aria-label': 'Download ' + baseName(f.path), onclick: (e) => e.stopPropagation() }, icon('down', 17)))));
    }
    this.acts.replaceChildren();
    if (this.status === 'run') { this.acts.hidden = true; return; }
    const n = this.sourceCount();
    const more = h('button', { class: 'ib', type: 'button', 'aria-label': 'More', 'data-tip': 'More' }, icon('dots', 18));
    more.addEventListener('click', () => menu(more, [
      { icon: 'down', label: 'Download', submenu: [
        { label: 'Markdown (.md)', onclick: () => download('answer.md', this.answer, 'text/markdown;charset=utf-8') },
        { label: 'Text (.txt)', onclick: () => download('answer.txt', this.ans.innerText) }] },
      { icon: 'reply', label: 'Rewrite', sub: 'Ask this question again', onclick: () => p.redo(this, this.q) },
    ], { align: 'end' }));
    const share = h('button', { class: 'ib', type: 'button', 'aria-label': 'Share this answer', 'data-tip': 'Share' }, icon('share', 17));
    share.addEventListener('click', () => menu(share, [
      { icon: 'copy', label: 'Copy question and answer', onclick: () => copyText('**' + this.q + '**\n\n' + this.answer) },
      { icon: 'down', label: 'Save as Markdown', onclick: () => download(short(this.q, 40).replace(/[\\/:*?"<>|]/g, ' ') + '.md', '# ' + this.q + '\n\n' + this.answer, 'text/markdown;charset=utf-8') }]));
    this.acts.append(
      this.answer ? h('button', { class: 'ib', type: 'button', 'aria-label': 'Copy the answer', 'data-tip': 'Copy', onclick: (e) => copyText(this.answer, e.currentTarget) }, icon('copy', 17)) : null,
      this.answer ? share : null,
      n ? h('button', { class: 'srcs', type: 'button', onclick: () => p.showSources(this) }, icon('globe', 16), n + (n > 1 ? ' sources' : ' source')) : null,
      h('span', { class: 'grow' }), more);
    this.acts.hidden = false;
  }

  /** The question becomes a box; Done rewinds the chat to before it and asks the new text. */
  edit() {
    if (this.page.busy) { toast('Stop the answer first.'); return; }
    const ta = h('textarea', { 'aria-label': 'Edit your question' }); ta.value = this.q;
    const box = h('div', { class: 'q-edit' }, ta, h('div', {},
      h('button', { class: 'btn sm', type: 'button', onclick: () => box.replaceWith(this.qEl) }, 'Cancel'),
      h('button', { class: 'btn dark sm', type: 'button', onclick: () => { const v = ta.value.trim(); if (v) this.page.redo(this, v); } }, 'Done')));
    ta.addEventListener('keydown', (e) => { if (e.key === 'Escape') { e.stopPropagation(); box.replaceWith(this.qEl); } });
    this.qEl.replaceWith(box);
    ta.style.height = Math.min(300, ta.scrollHeight) + 'px'; ta.focus();
  }

  // ------------------------------------------------------------ cards: an OK or an answer Arcnave is waiting for
  ask(ev) {
    const id = ev.request_id, isQ = ev.kind === 'question';
    const answer = async (payload) => {
      card.querySelectorAll('button, input').forEach((b) => { b.disabled = true; });
      try { await api.send('POST', '/approve', { request_id: id, session_id: this.page.sid, ...payload }); }
      catch (e) { toast('Could not send your answer: ' + e.message); card.querySelectorAll('button, input').forEach((b) => { b.disabled = false; }); }
    };
    const card = h('div', { class: 'card wait' },
      h('div', { class: 'card-kicker', text: isQ ? (ev.header || 'A question for you') : 'Arcnave needs your OK' + (ev.subagent ? ' (a helper asks)' : '') }),
      h('p', { class: 'card-title', text: ev.action || '' }),
      ev.details ? h('pre', { class: 'card-detail', text: String(ev.details).slice(0, 4000) }) : null);
    if (isQ) {
      const picked = new Set();
      (ev.options || []).forEach((o, i) => {
        const b = h('button', { class: 'card-opt', type: 'button' }, h('i', { text: String(i + 1) }), h('span', { text: String(o) }));
        b.addEventListener('click', () => {
          if (!ev.multi_select) return answer({ answer: String(o) });
          if (picked.has(o)) picked.delete(o); else picked.add(o);
          b.setAttribute('aria-pressed', String(picked.has(o)));
        });
        card.append(b);
      });
      const input = h('input', { class: 'field', type: 'text', placeholder: 'Other: type your answer', 'aria-label': 'Your answer' });
      const go = () => { const v = input.value.trim(); if (ev.multi_select && picked.size) answer({ answer: [...picked, ...(v ? [v] : [])] }); else if (v) answer({ answer: v }); };
      input.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); go(); } });
      card.append(h('div', { class: 'card-row' }, input, h('button', { class: 'btn dark', type: 'button', onclick: go }, 'Send')));
    } else {
      card.append(h('div', { class: 'card-row' },
        h('button', { class: 'btn dark', type: 'button', onclick: () => answer({ approved: true }) }, icon('check', 15), 'Allow'),
        ev.allow_always ? h('button', { class: 'btn', type: 'button', onclick: () => answer({ answer: 'always' }) }, 'Always allow this') : null,
        h('button', { class: 'btn ghost', type: 'button', onclick: () => answer({ approved: false }) }, 'Don’t allow')));
    }
    this.cards.set(id, { el: card });
    this.cardBox.append(card);
    this.paintHead(); this.page.app.onWaiting(this.page.sid, true);
  }

  answered(ev) {
    const c = this.cards.get(ev.request_id);
    if (!c) return;
    c.el.remove(); this.cards.delete(ev.request_id);
    const what = 'answer' in ev ? 'You answered: ' + short(Array.isArray(ev.answer) ? ev.answer.join(', ') : ev.answer == null ? '(no answer)' : ev.answer, 120)
      : ev.approved ? 'You allowed it' : 'You did not allow it';
    this.addStep({ kind: 'note', text: what });
    this.paintHead(); if (!this.cards.size) this.page.app.onWaiting(this.page.sid, false);
  }
}

export class Page {
  constructor(app) {
    this.app = app; this.sid = null; this.ws = null; this.turns = []; this.sub = null; this.busy = false; this.stopping = false; this.tab = 'answer'; this.allFiles = [];
    // head
    this.titleEl = h('h1', {});
    this.tabsEl = h('div', { class: 'tabs' });
    this.moreBtn = h('button', { class: 'ib', type: 'button', 'aria-label': 'Thread menu', 'data-tip': 'More' }, icon('dots', 18));
    this.moreBtn.addEventListener('click', () => this.threadMenu());
    this.railBtn = h('button', { class: 'ib boxed', type: 'button', 'aria-label': 'Sources and files', 'data-tip': 'Sources and files' }, icon('panel', 17));
    this.railBtn.addEventListener('click', () => { const r = this.buildRailCard(); r.style.width = '340px'; popover(this.railBtn, r, { align: 'end', class: 'bare' }); });
    this.shareBtn = h('button', { class: 'btn dark', type: 'button' }, icon('share', 16), 'Share');
    this.shareBtn.addEventListener('click', () => this.shareMenu());
    this.head = h('div', { class: 'sheet-head' },
      h('button', { class: 'ib', type: 'button', 'aria-label': 'Back', 'data-tip': 'Back', onclick: () => app.back() }, icon('left', 18)),
      this.tabsEl, this.titleEl, h('span', { class: 'grow' }), this.moreBtn, this.railBtn, this.shareBtn);
    // thread
    this.leaf = h('div', { class: 'leaf' });
    this.scroller = h('div', { class: 'page-scroll', tabindex: '-1' }, this.leaf);
    this.ticks = h('nav', { class: 'ticks', 'aria-label': 'Questions in this chat', hidden: true });
    this.jump = h('button', { class: 'ib jump', type: 'button', 'aria-label': 'Go to the latest', hidden: true, onclick: () => this.toBottom(true) }, icon('arrowDown', 17));
    this.noteBar = h('div', { class: 'note-bar', hidden: true });
    this.dock = h('div', { class: 'dock' }, this.jump, this.noteBar);
    this.rail = h('aside', { class: 'rail', 'aria-label': 'Sources and files' });
    this.other = h('div', { class: 'sheet-scroll', hidden: true });
    this.threadMain = h('div', { class: 'thread-main' }, this.ticks, this.scroller, this.dock);
    this.viewerSlot = h('div', { hidden: true });
    this.thread = h('div', { class: 'thread has-rail' }, this.threadMain, this.other, this.rail, this.viewerSlot);
    this.el = h('section', { class: 'sheet', hidden: true }, this.head, this.thread);

    let ticking = false;
    this.scroller.addEventListener('scroll', () => { if (!ticking) { ticking = true; requestAnimationFrame(() => { ticking = false; this.paintJump(); this.paintTicks(); }); } }, { passive: true });
    new ResizeObserver(() => this.paintJump()).observe(this.leaf);
  }

  // ------------------------------------------------------------ scrolling: the newest question goes to the top; nothing follows by itself
  atBottom() { const s = this.scroller; return s.scrollHeight - s.scrollTop - s.clientHeight <= 24; }
  paintJump() { this.jump.hidden = this.atBottom(); }
  onGrow() { this.paintJump(); }
  toBottom(smooth) { this.scroller.scrollTo({ top: this.scroller.scrollHeight, behavior: smooth ? 'smooth' : 'auto' }); }

  clear() {
    if (this.sub) { this.sub.close(); this.sub = null; }
    for (const t of this.turns) if (t.timer) clearInterval(t.timer);
    this.turns = []; this.busy = false; this.stopping = false; this.replay = null; this.allFiles = []; this.railView = null;
    this.leaf.replaceChildren(); this.ticks.replaceChildren(); this.ticks.hidden = true; this.jump.hidden = true; this.noteBar.hidden = true;
    this.closeViewer(); this.showTab('answer');
  }

  setSid(sid) { this.sid = sid; this.ws = sid; }

  startNew(sid) { this.clear(); this.setSid(sid); this.paintHeadBar(); this.paintRail(); this.listen(false); }

  async open(sid) {
    this.clear(); this.setSid(sid); this.paintHeadBar(); this.paintRail();
    let recs = [];
    try { recs = (await api.get('/sessions/' + encodeURIComponent(sid))).records || []; }
    catch (e) {
      if (this.sid !== sid) return;
      if (e.status !== 404) { this.leaf.append(h('div', { class: 'empty-note' }, 'This chat could not be opened. ' + e.message)); return; }
    }
    if (this.sid !== sid) return;
    let turn = null;
    for (const r of recs) {
      if (r.kind === 'task') {
        const c = cleanTask(stripNote(r.text));
        turn = this.push(new Turn(this, { q: stripNote(c.text), atts: c.atts, t0: r.ts, n: this.turns.length + 1 }));
        turn.setStatus('stopped');
      } else if (!turn) continue;
      else if (r.kind === 'tool') { turn.addStep({ kind: 'tool', name: r.name, args: r.args, result: r.result, dur: r.duration_s, state: 'done' }); turn.t1 = r.ts; }
      else if (r.kind === 'plan') turn.addStep({ kind: 'plan', text: 'Made a plan', full: r.text });
      else if (r.kind === 'steer' || r.kind === 'queued_message') turn.addStep({ kind: 'note', text: 'You added: ' + short(cleanTask(r.text).text, 200) });
      else if (r.kind === 'final') { turn.setAnswer(r.text); turn.t1 = r.ts; turn.setStatus('done'); }
    }
    for (const t of this.turns) { if (t.status === 'stopped' && !t.answer) t.note('This answer was not finished.', 'quiet'); t.paintHead(); t.paintFoot(); }
    if (!this.turns.length && !recs.length) {

      this.leaf.append(h('div', { class: 'empty-note' }, 'This chat is not here. It may have been deleted.'));

    }
    this.paintTicks(); this.paintRail(); this.paintHeadBar();
    this.toBottom();
    this.refreshFiles();
    this.listen(true);
  }

  push(turn) {
    this.leaf.querySelector('.empty-note')?.remove();
    const prev = this.last;
    if (prev) { prev.el.style.minHeight = ''; if (turn.t0 - prev.t0 > 600) turn.whenEl.hidden = false; }
    this.turns.push(turn);
    this.leaf.append(turn.el);
    this.ticks.append(h('button', { class: 'tick', type: 'button', 'data-tip': short(turn.q, 80), 'aria-label': 'Question ' + this.turns.length, onclick: () => turn.el.scrollIntoView({ behavior: 'smooth', block: 'start' }) }));
    this.ticks.hidden = this.turns.length < 2;
    return turn;
  }

  paintTicks() {
    if (this.ticks.hidden) return;
    const top = this.scroller.getBoundingClientRect().top + this.scroller.clientHeight * 0.4;
    let on = 0;
    this.turns.forEach((t, i) => { if (t.el.getBoundingClientRect().top <= top) on = i; });
    [...this.ticks.children].forEach((b, i) => b.classList.toggle('on', i === on));
  }

  get last() { return this.turns[this.turns.length - 1]; }

  addUserTurn(text, atts) {
    if (this.replay && this.settle) this.settle();
    const t = this.push(new Turn(this, { q: text, atts: atts.map((a) => a.name), live: true, n: this.turns.length + 1 }));
    this.busy = true; this.stopping = false;
    this.live = t; t.paintHead();
    t.el.style.minHeight = Math.max(200, this.scroller.clientHeight - 24) + 'px';     // room to bring the new question to the top
    requestAnimationFrame(() => this.scroller.scrollTo({ top: t.el.offsetTop - 8, behavior: 'smooth' }));
    this.paintRail();
    return t;
  }

  listen(replay) {
    const sid = this.sid;
    this.replay = replay ? [] : null;
    let timer = 0;
    this.settle = () => {
      clearTimeout(timer);
      if (this.sid !== sid || !this.replay) return;
      const evs = this.replay; this.replay = null;
      const i = evs.map((e) => e.type).lastIndexOf('task');
      if (i < 0 || evs.slice(i).some((e) => e.type === 'run_end')) return;
      const lastTurn = this.last;
      if (lastTurn && lastTurn.status !== 'done') { lastTurn.el.remove(); this.turns.pop(); this.ticks.lastChild?.remove(); }
      for (const e of evs.slice(i)) this.onEvent(e);
    };
    this.sub = api.follow(sid, (ev) => {
      if (this.sid !== sid) return;
      if (this.replay) {
        if (ev.type === 'hello') { clearTimeout(timer); timer = setTimeout(this.settle, 350); } else this.replay.push(ev);
        return;
      }
      this.onEvent(ev);
    });
  }

  onEvent(ev) {
    let t = this.live;
    switch (ev.type) {
      case 'task': {
        if (!t || t.status !== 'run') {
          const c = cleanTask(stripNote(ev.text));
          t = this.push(new Turn(this, { q: stripNote(c.text), atts: c.atts, t0: ev.ts, live: true, n: this.turns.length + 1 }));
          this.live = t; this.busy = true; this.app.onBusy(this.sid, true);
        }
        t.t0 = ev.ts || t.t0; t.paintHead();
        return;
      }
      case 'blocked':
        if (!t || t.status !== 'run') return;
        t.setAnswer(ev.reply || ''); t.finish('blocked'); this.ended();
        return;
    }
    if (!t || t.status !== 'run') return;
    switch (ev.type) {
      case 'reasoning': t.think(ev.text || ''); break;
      case 'content': t.draft += ev.text || ''; t.statusText = ''; t.endThinking(); t.later(); break;
      case 'tool_start':
        t.demoteDraft(); t.statusText = ''; t.endThinking();
        t.addStep({ kind: 'tool', name: ev.name, args: ev.args || {}, state: 'run', n: ev.step });
        t.later(); break;
      case 'tool_end': {
        const s = [...t.steps].reverse().find((x) => x.kind === 'tool' && x.state === 'run' && x.name === ev.name);
        if (s) { s.state = /^\[error\]/.test(String(ev.result || '').slice(0, 40)) ? 'fail' : 'done'; s.result = ev.result; s.dur = ev.duration_s; t.paintStep(s); t.harvest(s); }
        t.later(); break;
      }
      case 'plan': t.addStep({ kind: 'plan', text: 'Made a plan', full: ev.text }); t.later(); break;
      case 'status': t.statusText = ev.text ? '· ' + ev.text : ''; t.later(); break;
      case 'retrying': t.statusText = `· The model did not answer; trying again (${ev.attempt} of ${ev.of})`; t.later(); break;
      case 'picture_start': t.statusText = '· Drawing a picture'; t.later(); break;
      case 'picture_done': t.statusText = ''; t.later(); break;
      case 'compaction': t.addStep({ kind: 'note', text: 'Made room in its memory of this chat' }); break;
      case 'message_queued': case 'steer': break;
      case 'approval_request': t.ask(ev); break;
      case 'approval_result': t.answered(ev); break;
      case 'sensitive_footer': t.footer = ev.text; break;
      case 'final': t.t1 = ev.ts; t.final(ev.text || ''); break;
      case 'run_end':
        t.t1 = t.t1 || ev.ts;
        if (t.footer) t.note(t.footer);
        t.finish(this.stopping ? 'stopped' : t.failed ? 'error' : 'done');
        this.ended();
        break;
    }
  }

  ended() {
    this.busy = false; this.live = null; this.stopping = false; this.noteBar.hidden = true;
    this.refreshFiles();
    this.app.onBusy(this.sid, false);
    this.paintJump(); this.paintRail();
  }

  failTurn(t, text) {
    t.failed = true;
    t.note(text, 'bad');
    if (t.status !== 'run') { t.setStatus('error'); t.paintHead(); }
  }

  refuse(t, text) {
    t.note(text, 'bad');
    if (t.status === 'run') { t.finish('error'); if (this.live === t) this.ended(); }
  }

  /** A message sent while it works waits its turn; "Send now" hands it over at once. */
  noteQueued(text) {
    if (this.live) this.live.addStep({ kind: 'note', text: 'You added: ' + short(text, 200) });
    this.noteBar.replaceChildren(icon('send', 15), h('span', { text: 'Your message waits until this task is done.' }),
      h('button', { class: 'btn sm', type: 'button', onclick: async () => { try { const r = await api.send('POST', `/sessions/${encodeURIComponent(this.sid)}/send_now`); toast(r.ok ? 'Sent to the running task.' : 'Nothing was waiting.'); this.noteBar.hidden = true; } catch (e) { toast('Could not send now: ' + e.message); } } }, 'Send now'));
    this.noteBar.hidden = false;
  }

  async stop() {
    if (!this.busy) return;
    this.stopping = true;
    try { await api.send('POST', `/sessions/${encodeURIComponent(this.sid)}/cancel`); } catch (e) { toast('Could not stop: ' + e.message); this.stopping = false; }
  }

  /** Go back to before question `turn` (files and conversation) and ask `text` there. */
  async redo(turn, text) {
    if (this.busy) { toast('Stop the answer first.'); return; }
    const sid = this.sid;
    const body = { user_turn: turn.n, workspace: sid };
    if (db.folders[sid]) body.folder = db.folders[sid].path;
    try { const r = await api.send('POST', `/sessions/${encodeURIComponent(sid)}/rewind`, body); if (!r.ok) throw new Error('the harness could not go back to that message'); }
    catch (e) { toast('Could not rewrite: ' + e.message); return; }
    await this.open(sid);
    if (this.sid === sid) this.app.send({ text, sid });
  }

  async refreshFiles() {
    const sid = this.sid;
    let files = [];
    try { files = (await api.get('/files?workspace=' + encodeURIComponent(this.ws))).files || []; } catch (e) { files = []; }
    if (this.sid !== sid) return;
    files = files.filter((f) => !UPLOAD_COPY.test(f.path));        // the harness's own reading copies of attachments
    this.allFiles = files;
    for (const t of this.turns) t.files = [];
    for (const f of files) {
      let owner = null;
      for (const t of this.turns) if (t.t0 - 2 <= f.mtime) owner = t;
      if (owner) owner.files.push(f);
    }
    for (const t of this.turns) if (t.status !== 'run') t.paintFoot();
    this.paintRail();
  }

  // ------------------------------------------------------------ head: the tabs

  paintHeadBar() {
    this.tabsEl.hidden = false; this.titleEl.hidden = true;

    const tab = (id, ic, label) => h('button', { class: 'tab' + (this.tab === id ? ' on' : ''), type: 'button', onclick: () => this.showTab(id) }, icon(ic, 17), label);
    this.tabsEl.replaceChildren(tab('answer', 'chat', 'Chat'), tab('links', 'link', 'Sources'), tab('images', 'image', 'Images'));
    this.railBtn.hidden = this.tab === 'answer' && innerWidth > 1180;
  }

  showTab(id) {
    this.tab = id;
    const ans = id === 'answer';
    this.threadMain.hidden = !ans; this.rail.hidden = !ans; this.other.hidden = ans;
    if (id === 'links') this.paintLinks();
    if (id === 'images') this.paintImages();
    if (this.sid) this.paintHeadBar();
  }

  allSources() {
    const out = [];
    for (const t of this.turns) {
      for (const a of t.atts) out.push({ turn: t, kind: 'file', host: 'Attachment', sub: 'Local upload', title: a });
      for (const c of t.cites()) out.push({ turn: t, kind: 'book', host: 'Library', sub: 'Pages ' + c.pages.join(', '), title: c.name });
      for (const w of t.web) out.push({ turn: t, kind: 'web', host: w.host, sub: w.url, title: w.title || w.url, url: w.url });
    }
    return out;
  }

  paintLinks() {
    const box = h('div', { class: 'links' });
    const src = this.allSources();
    if (!src.length) box.append(h('p', { class: 'empty-note', text: 'No sources in this thread yet. Web pages, book pages and files an answer used are listed here.' }));
    let lastTurn = null;
    for (const s of src) {
      if (s.turn !== lastTurn) { lastTurn = s.turn; box.append(h('p', { class: 'links-for' }, 'Sources for: ', h('b', { text: short(s.turn.q, 120) }))); }
      const inner = [h('span', { class: 'link-top' }, h('i', {}, icon(s.kind === 'web' ? 'globe' : s.kind === 'book' ? 'books' : 'clip', 15)), h('span', {}, h('b', { text: s.host }), h('small', { text: s.sub }))), h('h3', { text: s.title })];
      box.append(s.url ? h('a', { class: 'link', href: s.url, target: '_blank', rel: 'noopener noreferrer' }, inner) : h('div', { class: 'link' }, inner));
    }
    this.other.replaceChildren(box);
  }

  paintImages() {
    const imgs = this.allFiles.filter((f) => isImage(f.path));
    const box = h('div', { class: 'links' });
    if (!imgs.length) box.append(h('p', { class: 'empty-note', text: 'No images in this thread. Pictures Arcnave makes or you attach to the chat folder show here.' }));
    else box.append(h('p', { class: 'links-for' }, 'Images in: ', h('b', { text: this.app.titleOf(this.sid) })),
      h('div', { class: 'imgs' }, imgs.map((f, i) => h('button', { class: 'img-tile', type: 'button', onclick: () => this.app.lightbox(imgs.map((x) => ({ src: api.fileUrl(this.ws, x.path), name: baseName(x.path), dl: api.fileUrl(this.ws, x.path, true) })), i) },
        h('img', { src: api.fileUrl(this.ws, f.path), alt: baseName(f.path), loading: 'lazy' }), h('span', { text: baseName(f.path) })))));
    this.other.replaceChildren(box);
  }

  // ------------------------------------------------------------ the right rail
  buildRailCard() {
    const sec = (key, label, n, rows, extra) => {
      const closed = db.closed['rail-' + key];
      const chev = icon('chev', 16); chev.classList.add('chev');
      const s = h('div', { class: 'rail-sec' + (closed ? ' closed' : '') });
      s.append(h('button', { class: 'rail-head', type: 'button', onclick: () => { db.closed['rail-' + key] = !s.classList.contains('closed'); db.save('closed'); s.classList.toggle('closed'); } },
        h('span', { text: label }), n != null ? h('span', { class: 'n', text: String(n) }) : null, extra || null, chev), h('div', { class: 'rail-body' }, rows));
      return s;
    };
    const src = this.allSources(), web = src.filter((s) => s.kind === 'web'), books = src.filter((s) => s.kind === 'book'), ups = src.filter((s) => s.kind === 'file');
    const card = h('div', { class: 'rail-card' });
    if (this.railView) {                                            // one list, opened from a row
      const [label, list] = this.railView;
      card.append(h('button', { class: 'rail-head', type: 'button', onclick: () => { this.railView = null; this.paintRail(); } }, icon('chevL', 16), h('span', { text: label }), h('span', { class: 'n', text: String(list.length) })));
      let lastTurn = null;
      for (const s of list) {
        if (s.turn !== lastTurn) { lastTurn = s.turn; card.append(h('div', { class: 'src-group', text: 'Results for “' + short(s.turn.q, 60) + '”' })); }
        const inner = [h('span', { class: 'src-host' }, h('i', {}, icon(s.kind === 'web' ? 'globe' : s.kind === 'book' ? 'books' : 'clip', 12)), s.host), h('b', { text: short(s.title, 110) }), s.kind !== 'web' ? h('p', { text: s.sub }) : null];
        card.append(s.url ? h('a', { class: 'src', href: s.url, target: '_blank', rel: 'noopener noreferrer' }, inner) : h('div', { class: 'src' }, inner));
      }
      return card;
    }
    const row = (ic, label, list) => list.length ? h('button', { class: 'rail-row', type: 'button', onclick: () => { this.railView = [label, list]; this.paintRail(); } }, icon(ic, 17), h('span', { text: label }), h('span', { class: 'n', text: String(list.length) }), icon('chevR', 15)) : null;
    const files = this.allFiles;
    if (files.length) card.append(sec('files', 'Artifacts', files.length || null, files.length
      ? files.slice().sort((a, b) => b.mtime - a.mtime).slice(0, 30).map((f) => h('button', { class: 'rail-row', type: 'button', title: f.path, onclick: () => this.openFile(f) }, icon(fileKind(f.path)[0], 17), h('span', { text: baseName(f.path) })))
      : h('div', { class: 'rail-note', text: 'Files Arcnave makes in this chat appear here.' })));
    const skills = this.app.composer.skills;
    card.append(sec('skills', 'Skills', skills.size || null, [
      ...[...skills].map((s) => h('div', { class: 'rail-row' }, icon(skillIcon(s), 17), h('span', { text: skillTitle(s) }), h('button', { class: 'ib sm', type: 'button', 'aria-label': 'Stop using ' + s, 'data-tip': 'Remove', onclick: () => { skills.delete(s); this.app.composer.paintChips(); this.paintRail(); } }, icon('x', 14)))),
      h('button', { class: 'rail-row', type: 'button', onclick: (e) => this.app.composer.skillMenu(e.currentTarget) }, icon('plus', 17), h('span', { text: 'Use a skill' }))]));
    card.append(sec('sources', 'Sources', src.length || null, src.length
      ? [row('globe', 'Web', web), row('books', 'Library', books), row('file', 'Files', ups)]
      : h('div', { class: 'rail-note', text: this.busy ? 'Looking…' : 'Cited sources will appear here.' })));
    const t = this.last;
    card.append(sec('info', 'This thread', null, [
      h('div', { class: 'rail-row' }, icon('clock', 17), h('span', { text: 'Questions' }), h('span', { class: 'n', text: String(this.turns.length) })),
      h('div', { class: 'rail-row' }, icon('list', 17), h('span', { text: 'Steps' }), h('span', { class: 'n', text: String(this.turns.reduce((n, x) => n + x.steps.filter((s) => s.kind === 'tool').length, 0)) })),
      db.folders[this.sid] ? h('div', { class: 'rail-row', title: db.folders[this.sid].path }, icon('folder', 17), h('span', { text: db.folders[this.sid].name })) : null,
      t ? h('div', { class: 'rail-row' }, icon('brain', 17), h('span', { text: 'Memory' }), h('button', { class: 'btn sm soft', type: 'button', onclick: () => this.app.openSettings('memory') }, 'Open')) : null]));
    return card;
  }

  paintRail() { if (!this.sid) return; this.rail.replaceChildren(this.buildRailCard()); }

  showSources(turn) {
    const list = this.allSources().filter((s) => s.turn === turn);
    this.railView = ['Sources', list];
    if (innerWidth > 1180 && this.tab === 'answer') this.paintRail();
    else { const r = this.buildRailCard(); r.style.width = '340px'; this.railView = null; popover(this.acts || this.railBtn, r, { align: 'end' }); }
  }

  // ------------------------------------------------------------ a file, beside the thread
  closeViewer() { this.viewerSlot.hidden = true; this.viewerSlot.className = ''; this.viewerSlot.replaceChildren(); this.thread.classList.add('has-rail'); if (this.tab === 'answer') this.rail.hidden = false; }

  async openFile(f) {
    const url = api.fileUrl(this.ws, f.path), dl = api.fileUrl(this.ws, f.path, true), name = baseName(f.path);
    if (isImage(f.path)) { const imgs = this.allFiles.filter((x) => isImage(x.path)); const list = (imgs.length ? imgs : [f]).map((x) => ({ src: api.fileUrl(this.ws, x.path), name: baseName(x.path), dl: api.fileUrl(this.ws, x.path, true) })); this.app.lightbox(list, Math.max(0, imgs.findIndex((x) => x.path === f.path))); return; }
    const body = h('div', { class: 'viewer-body pad' }, h('p', { text: 'Opening…' }));
    const more = h('button', { class: 'ib boxed', type: 'button', 'aria-label': 'More', 'data-tip': 'More' }, icon('dots', 17));
    const ext = (f.path.match(/\.([a-z0-9]+)$/i) || [])[1]?.toLowerCase() || '';
    const openTabUrl = /^(html?|svg)$/i.test(ext) ? dl : url;
    more.addEventListener('click', () => menu(more, [
      { icon: 'out', label: /^(html?|svg)$/i.test(ext) ? 'Download file' : 'Open in new tab', onclick: () => window.open(openTabUrl, '_blank', 'noopener,noreferrer') },
      { icon: 'copy', label: 'Copy file name', onclick: () => copyText(f.path) }], { align: 'end' }));
    const full = h('button', { class: 'ib boxed', type: 'button', 'aria-label': 'Full width', 'data-tip': 'Full width', onclick: () => this.viewerSlot.classList.toggle('full') }, icon('expand', 17));
    this.viewerSlot.className = 'viewer';
    this.viewerSlot.replaceChildren(h('div', { class: 'viewer-head' }, h('b', { text: name }), more,
      h('a', { class: 'ib boxed', href: dl, download: name, 'aria-label': 'Download', 'data-tip': 'Download' }, icon('down', 17)), full,
      h('button', { class: 'ib boxed', type: 'button', 'aria-label': 'Close', 'data-tip': 'Close', onclick: () => this.closeViewer() }, icon('x', 17))), body);
    this.viewerSlot.hidden = false; this.rail.hidden = true; this.thread.classList.remove('has-rail');
    if (/^html?$/.test(ext)) {
      // Sandboxed iframe (no scripts, no same-origin) plus server CSP sandbox for defense in depth.
      const frame = h('iframe', { src: url, title: name, sandbox: '', referrerpolicy: 'no-referrer' });
      frame.addEventListener('load', () => { let reach = false; try { reach = !!frame.contentDocument; } catch (e) { reach = false; } if (reach) frame.replaceWith(h('p', { class: 'ans-note quiet', text: 'This page could not be shown safely. Download it to open it.' })); });
      body.className = 'viewer-body'; body.replaceChildren(frame); return;
    }
    if (ext === 'pdf') { body.className = 'viewer-body'; body.replaceChildren(h('iframe', { src: url, title: name, referrerpolicy: 'no-referrer' })); return; }
    if (/^(md|txt|csv|tsv|json|py|js|ts|rs|css|yaml|yml|toml|sh|tex|log|xml)$/.test(ext) && f.size < 2 * 1024 * 1024) {
      try { const text = await (await fetch(url)).text(); body.replaceChildren(ext === 'md' ? h('div', { class: 'md ans' }, render(text)) : h('pre', { class: 'plain', text })); }
      catch (e) { body.replaceChildren(h('p', { text: 'Could not open this file.' })); }
      return;
    }
    body.replaceChildren(h('p', { text: `This kind of file opens in its own program (${fmtBytes(f.size)}).` }), h('a', { class: 'btn dark', href: dl, download: name }, icon('down', 16), 'Download'));
  }

  // ------------------------------------------------------------ menus: the thread's, and Share
  markdown() {
    return '# ' + this.app.titleOf(this.sid) + '\n\n' + this.turns.map((t) => '## ' + t.q + '\n\n' + (t.answer || '_(no answer)_')).join('\n\n---\n\n') + '\n';
  }

  fileName() { return this.app.titleOf(this.sid).replace(/[\\/:*?"<>|]/g, ' ').slice(0, 60).trim() || 'arcnave-chat'; }

  exportHtml() {
    const body = this.turns.map((t) => { const d = h('div', {}); d.append(h('h2', { text: t.q }), t.ansSettled.cloneNode(true)); d.querySelectorAll('.table-tools, .code-copy, iframe').forEach((x) => x.remove()); return d.innerHTML; }).join('<hr>');
    return `<!doctype html><html><head><meta charset="utf-8"><title>${this.app.titleOf(this.sid).replace(/[<&]/g, ' ')}</title><style>body{font:16px/1.6 Georgia,serif;max-width:760px;margin:40px auto;padding:0 20px}h1,h2{font-family:Georgia,serif}table{border-collapse:collapse}td,th{border:1px solid #ccc;padding:6px 10px;text-align:left}pre{background:#f3f3f3;padding:12px;overflow:auto}</style></head><body><h1>${this.app.titleOf(this.sid).replace(/[<&]/g, ' ')}</h1>${body}</body></html>`;
  }

  exportItems() {
    return [
      { icon: 'file', label: 'Export as PDF', sub: 'Opens the print window: choose “Save as PDF”', onclick: () => { this.showTab('answer'); setTimeout(() => print(), 60); } },
      { icon: 'note', label: 'Export as Markdown', onclick: () => download(this.fileName() + '.md', this.markdown(), 'text/markdown;charset=utf-8') },
      { icon: 'file', label: 'Export as Word', sub: 'A .doc file Word and LibreOffice open', onclick: () => download(this.fileName() + '.doc', this.exportHtml(), 'application/msword') },
    ];
  }

  threadMenu() {
    const sid = this.sid, a = this.app, first = this.turns[0], lastT = this.last;
    const info = h('div', { style: 'padding:8px 10px 6px;min-width:250px' }, h('b', { style: 'display:block;font-weight:550;margin-bottom:8px', text: a.titleOf(sid) }),
      h('div', { style: 'display:flex;justify-content:space-between;font-size:13px;color:var(--ink2)' }, h('span', { text: 'Created' }), h('b', { style: 'font-weight:600;color:var(--ink)', text: first ? new Date(first.t0 * 1000).toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' }) : 'Now' })),
      h('div', { style: 'display:flex;justify-content:space-between;font-size:13px;color:var(--ink2);margin-top:6px' }, h('span', { text: 'Last updated' }), h('b', { style: 'font-weight:600;color:var(--ink)', text: lastT ? ago(lastT.t1 || lastT.t0) : 'Now' })));
    menu(this.moreBtn, [{ node: info }, { sep: true }, ...a.chatItems(sid), { sep: true }, ...this.exportItems(), { sep: true },
      { icon: 'trash', label: 'Delete', danger: true, onclick: () => a.deleteChat(sid) }], { align: 'end' });
  }

  shareMenu() {
    // Nothing leaves this computer: sharing is a copy or a file you pass on yourself.
    menu(this.shareBtn, [{ head: 'Share this session (stays on this computer until you send it)' },
      { icon: 'copy', label: 'Copy as Markdown', onclick: () => copyText(this.markdown()) },
      { icon: 'link', label: 'Copy link to this chat', sub: 'Opens it in Arcnave on this computer', onclick: () => copyText(location.origin + '/#/c/' + this.sid) },
      { sep: true }, ...this.exportItems()], { align: 'end', width: 330 });
  }
}

export { Turn, isImage, short };
void confirmBox; void promptText;
