// One conversation turn on screen. UserTurn = the bubble (copy, edit). RunView = the assistant side of a run:
// activity timeline (thinking, plan, steps, files read, notices), approval card, sources strip, the answer, files made,
// end notes and message actions. It renders from the run view-model (reducer.js) once per animation frame.
import { el, iconBtn, fmtDuration, fmtClock, fmtBytes, fmtTokens, fileTile, fileKind, copyText, toast, prefersReducedMotion, spinner, menu, attCard } from './util.js';
import { icon, aiMark } from './icons.js';
import { AnswerView } from './answer.js';
import { renderTextInto } from '../../js/markdown.js';
import { currentStep, pendingApproval } from './reducer.js';

/* ------------------------------------------------------------------ user turn */
export class UserTurn {
  constructor(msg, ctx) {
    this.msg = msg; this.ctx = ctx;
    this.el = el('div', 'turn turn-user');
    this.el.dataset.msg = msg.id || '';
    this.render();
  }

  render() {
    this.el.textContent = '';
    const atts = this.msg.attachments || [];
    if (atts.length) {
      const row = el('div', 'u-atts');
      for (const a of atts) {
        row.appendChild(attCard(a));
      }
      this.el.appendChild(row);
    }
    // Perplexity desktop: a grey bubble on the right; time, copy and edit beside it on hover; long text folds behind
    // "Read more"
    const row = el('div', 'u-row');
    const acts = el('div', 'turn-actions u-actions');
    const when = this.msg.created_at ? new Date(this.msg.created_at * 1000) : new Date();
    // date line above a follow-up question (Perplexity: "Sun, Aug 30 10:33 PM"); CSS hides it on the first question
    if (this.showDate) this.el.prepend(el('div', 'u-date', when.toLocaleString(undefined, { weekday: 'short', month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' })));
    acts.appendChild(el('span', 'u-time', when.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })));
    const copy = iconBtn('copy', 'Copy', { size: 15 });
    copy.addEventListener('click', async () => { if (await copyText(this.msg.text)) flash(copy); });
    const edit = iconBtn('pencil', 'Edit', { size: 15 });
    edit.addEventListener('click', () => this.edit());
    edit.disabled = !this.msg.id;
    acts.append(copy, edit);
    const b = el('div', 'bubble');
    const text = el('div', 'bubble-text');
    text.textContent = this.msg.text;
    if (/[஀-௿]/.test(this.msg.text)) b.lang = 'ta';
    b.appendChild(text);
    if (this.msg.text.length > 320 || this.msg.text.split('\n').length > 6) {
      b.classList.add('is-folded');
      const more = el('button', 'bubble-more'); more.type = 'button';
      const label = () => { more.textContent = ''; const open = !b.classList.contains('is-folded');
        more.append(el('span', '', open ? 'Show less' : 'Read more'), icon(open ? 'chevronDown' : 'chevronDown', { size: 14 })); more.classList.toggle('open', open); };
      more.addEventListener('click', () => { b.classList.toggle('is-folded'); label(); });
      label();
      b.appendChild(more);
    }
    row.append(acts, b);
    this.el.appendChild(row);
    // ARCNAVE-DESKTOP: a message sent while the chat is answering (Claude desktop): "Send now" under it until the model
    // has it; a Ctrl+Enter one is marked as waiting for the end of this answer
    this.el.classList.toggle('is-queued', !!this.msg.pending);
    if (this.msg.pending) {
      const p = el('div', 'u-pending');
      if (this.msg.pending === 'later') p.appendChild(el('span', 'u-pending-note', 'Queued for after this answer'));
      const now = el('button', 'u-sendnow', this.msg.sending ? 'Sending…' : 'Send now'); now.type = 'button';
      now.disabled = !!this.msg.sending;
      now.addEventListener('click', () => this.ctx.onSendNow && this.ctx.onSendNow(this));
      p.appendChild(now);
      this.el.appendChild(p);
    }
  }

  edit() {
    if (this.ctx.isBusy()) { toast('Wait for the answer to finish, or stop it first.'); return; }
    this.el.textContent = '';
    this.el.classList.add('editing');
    const box = el('div', 'u-edit');
    const ta = el('textarea', 'u-edit-input');
    ta.value = this.msg.text; ta.rows = 1;
    ta.setAttribute('aria-label', 'Edit your message');
    const grow = () => { ta.style.height = 'auto'; ta.style.height = Math.min(ta.scrollHeight, 360) + 'px'; };
    ta.addEventListener('input', grow);
    const bar = el('div', 'u-edit-bar');
    bar.appendChild(el('span', 'u-edit-note', 'Sending replaces this message and everything after it.'));
    const cancel = el('button', 'an-btn an-btn--secondary an-btn--sm', 'Cancel'); cancel.type = 'button';
    const send = el('button', 'an-btn an-btn--primary an-btn--sm', 'Send'); send.type = 'button';
    bar.append(cancel, send);
    box.append(ta, bar);
    this.el.appendChild(box);
    const done = () => { this.el.classList.remove('editing'); this.render(); };
    cancel.addEventListener('click', done);
    send.addEventListener('click', () => {
      const text = ta.value.trim();
      if (!text) return;
      if (text === this.msg.text.trim()) { done(); return; }
      this.el.classList.remove('editing');
      this.ctx.onEdit(this, text);
    });
    ta.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); send.click(); }
      if (e.key === 'Escape') { e.preventDefault(); done(); }
    });
    requestAnimationFrame(() => { grow(); ta.focus(); ta.setSelectionRange(ta.value.length, ta.value.length); });
  }
}

function flash(btn) {
  const old = btn.firstChild;
  const ok = icon('check', { size: 15 });
  btn.replaceChild(ok, old);
  btn.classList.add('ok');
  setTimeout(() => { if (ok.isConnected) btn.replaceChild(old, ok); btn.classList.remove('ok'); }, 1500);
}

/* ------------------------------------------------------------------ assistant run */
const TOOL_ICON = {
  bash: 'terminal', shell: 'terminal', read: 'fileText', view_pages: 'scanText', write: 'pencil', edit: 'pencil',
  grep: 'search', glob: 'search', search: 'search', load_skill: 'zap', run_subagent: 'users', wide_research: 'users',
  ask_user: 'messageSquare', confirm_action: 'shieldCheck', verify: 'badgeCheck',
};
// group rows: what a run of steps did, in Claude Code's words ("Ran 2 commands, read a file")
const TOOL_GROUP = {
  bash: 'cmd', shell: 'cmd', read: 'read', view_pages: 'read', grep: 'search', glob: 'search', search: 'search',
  write: 'edit', edit: 'edit', web_search: 'web', web_fetch: 'web', check_page: 'web', load_skill: 'skill',
  run_subagent: 'agent', wide_research: 'agent', todo_write: 'todo', ask_user: 'ask', confirm_action: 'approval',
};
const GROUP_WORDS = [
  ['cmd', 'ran a command', 'ran # commands'], ['read', 'read a file', 'read # files'], ['search', 'searched', 'searched # times'],
  ['edit', 'edited a file', 'edited # files'], ['web', 'searched the web', 'searched the web # times'],
  ['skill', 'loaded a skill', 'loaded # skills'], ['agent', 'ran a subagent', 'ran # subagents'],
  ['todo', 'updated the task list', 'updated the task list'], ['ask', 'asked you', 'asked you # times'],
  ['approval', 'asked for your OK', 'asked for your OK # times'], ['plan', 'made a plan', 'made a plan'],
  ['memory', 'updated memory', 'updated memory'], ['other', 'ran a step', 'ran # steps'], ['note', 'added a note', 'added # notes'],
];
function groupLabel(r, items, live) {
  const n = {};
  let thought = false;
  const add = (k) => { n[k] = (n[k] || 0) + 1; };
  for (const it of items) {
    if (it.type === 'thinking') thought = true;
    else if (it.type === 'step') add(TOOL_GROUP[r.steps[it.key].tool] || 'other');
    else if (it.type === 'ingest') add('read');
    else if (it.type === 'approval') add('approval');
    else if (it.type === 'plan') add('plan');
    else if (it.type === 'memory') add('memory');
    else add('note');
  }
  const parts = GROUP_WORDS.filter(([k]) => n[k]).map(([k, one, many]) => (n[k] === 1 ? one : many.replace('#', n[k])));
  if (!parts.length) {
    if (!thought) return live ? 'Working' : 'Steps';
    return live ? 'Thinking' : `Thought for ${fmtDuration(Math.max(1, (r.thinkingEnd || 0) - (r.thinkingStart || 0)))}`;
  }
  const s = parts.join(', ');
  return s[0].toUpperCase() + s.slice(1);
}
/* Approval text (audit 2026-11-07 U01, U06). The harness labels an action ("Run a command on your computer: …",
   "destructive command: …", "deletes files: …", "network access: …", "send: …") with the command cut at 120-200 chars,
   and sends the whole command (or an edit's diff) as `details`. The command shown is the whole one. */
const ACTION_PREFIX = /^(Run a command on your computer|destructive command|deletes files|deletes uploaded documents|network access|send): /;

export function approvalCommand(a) {
  if (!a || a.kind === 'question') return '';
  const d = a.details || '';
  if (ACTION_PREFIX.test(a.action)) {
    if (d && !/^\s*[{[]/.test(d)) return d;                       // the harness's full command
    try { const j = JSON.parse(d || '{}'); if (j.cmd || j.command) return j.cmd || j.command; } catch (e) { /* not JSON */ }
    return a.action.replace(ACTION_PREFIX, '');
  }
  return '';
}

/** What "Always allow" would cover, from the harness's always_keys ("bash:npm run", "edit"): Claude Code's option reads
 *  "Yes, and don't ask again for: npm test *", one rule per subcommand (permissions docs). */
export function alwaysScope(a, cmd) {
  const keys = (a.alwaysKeys || []).map((k) => String(k));
  const cmds = keys.filter((k) => k.startsWith('bash:')).map((k) => k.slice(5).trim()).filter(Boolean);
  const edits = keys.some((k) => k === 'edit' || k === 'write');
  if (cmds.length === 1) return { label: `Always allow ${cmds[0]} …`, tip: `Allow every "${cmds[0]} …" command in this chat without asking` };
  if (cmds.length > 1) return { label: 'Always allow these commands', tip: `Allow ${cmds.map((c) => `"${c} …"`).join(', ')} in this chat without asking` };
  if (edits || (!cmd && /^Change your file /.test(a.action))) return { label: 'Always allow file changes', tip: 'Allow changes to your files in this chat without asking' };
  return { label: 'Always allow', tip: cmd ? 'Allow this command again in this chat without asking' : 'Allow this kind of action in this chat without asking' };
}

/** One line of what the run did (Claude Code /usage: duration, code changes; /recap: one line). '' when there is
 *  nothing beyond a plain answer. */
export function receiptLine(r) {
  const steps = Object.keys(r.steps || {}).length;
  const files = (r.artifacts || []).length;
  const asked = Object.values(r.approvals || {}).filter((a) => a.kind !== 'question' && a.status !== 'pending').length;
  const allowed = Object.values(r.approvals || {}).filter((a) => a.status === 'approved').length;
  if (!steps && !files && !asked) return '';
  const bits = [];
  if (steps) bits.push(`${steps} step${steps === 1 ? '' : 's'}`);
  if (files) bits.push(`${files} file${files === 1 ? '' : 's'} made`);
  if (asked) bits.push(`${allowed} of ${asked} approval${asked === 1 ? '' : 's'} allowed`);
  if (r.endedAt && r.startedAt) bits.push(fmtDuration(Math.max(1, Math.floor(r.endedAt - r.startedAt))));
  return bits.join(' · ');
}

const PHASE_LABEL = {
  starting: 'Starting', screening: 'Checking your message', reading_files: 'Reading your files', searching_book: 'Searching your books',
  thinking: 'Thinking', planning: 'Planning', working: 'Working', answering: 'Writing the answer', finalizing: 'Finishing up',
};
const PHASE_MARK = {
  starting: 'searching', screening: 'searching', reading_files: 'reading', searching_book: 'searching', thinking: 'thinking',
  planning: 'thinking', working: 'running', answering: 'writing', finalizing: 'writing',
};

export class RunView {
  /**
   * ctx: { live, showThinking, isLast(view), onCite(view, n, anchor, how), openSource(src), openFile(path),
   *        onApprove(view, approval, payload), onRegenerate(view), onRetry(view), onFeedback(view, rating), openMemory() }
   */
  constructor(run, ctx) {
    this.run = run; this.ctx = ctx;
    this.live = !!ctx.live;
    this.shown = this.live ? 0 : run.answer.length;   // typewriter position
    this.userOpen = null;                              // activity open state chosen by the user (null = automatic)
    this.openItems = new Set(ctx.showThinking ? ['thinking:thinking'] : []);
    this.itemNodes = new Map();
    this.rating = null;
    this.conn = null;                                  // 'reconnecting' | null
    this.raf = 0;

    this.el = el('article', 'turn turn-ai' + (this.live ? ' enter' : ''));
    this.el.setAttribute('aria-label', 'Answer');

    // activity
    this.actEl = el('section', 'activity');
    this.actHead = el('button', 'act-head'); this.actHead.type = 'button';
    this.mark = aiMark(this.live ? 'searching' : 'done', { size: 22 });
    this.actLabel = el('span', 'act-label');
    this.actMeta = el('span', 'act-meta');
    this.actChev = icon('chevronDown', { size: 16 }); this.actChev.classList.add('act-chev');
    this.actHead.append(this.actLabel, this.actMeta, this.actChev);   // no icon in the chat line (Perplexity; owner 2026-11-01)
    this.actHead.addEventListener('click', () => {
      this.userOpen = !this.isOpen();
      if (!this.userOpen && this.openGroups) this.openGroups.clear();
      this.renderNow();
    });
    this.actBody = el('div', 'act-body');
    this.timeline = el('ol', 'transcript');            // notes and folded step groups, in order
    this.actBody.appendChild(this.timeline);
    this.actEl.append(this.actHead, this.actBody);

    this.approvalEl = el('div', 'approval-slot');
    this.sourcesEl = el('section', 'sources');
    this.answerEl = el('div', 'answer');
    this.answer = new AnswerView(this.answerEl, { onCite: (n, anchor, how) => this.ctx.onCite(this, n, anchor, how) });
    this.filesEl = el('section', 'made-files');
    this.noteEl = el('div', 'turn-note');
    this.actionsEl = el('div', 'turn-actions ai-actions');
    this.liveEl = el('span', 'an-sr'); this.liveEl.setAttribute('aria-live', 'polite');

    this.el.append(this.actEl, this.approvalEl, this.sourcesEl, this.answerEl, this.filesEl, this.noteEl, this.actionsEl, this.liveEl);
    if (this.live) this.timer = setInterval(() => { this.renderHead(); this.tickStep(); }, 1000);
    this.renderNow();
  }

  /** The running step's own elapsed time, once a second (Claude Code: the spinner line carries the elapsed time of the
   *  current turn, "Deciphering… (10m 27s · ↓ 5.5k tokens)", costs docs). Without it a long step looked like a hang. */
  tickStep() {
    const cur = currentStep(this.run);
    if (!cur) return;
    const node = this.itemNodes.get('step:' + cur.id);
    const meta = node && node.querySelector('.tl-row > .tl-meta');
    if (meta) meta.textContent = fmtDuration(Math.max(1, Math.floor(Date.now() / 1000 - cur.start)));
  }

  isOpen() {
    // Perplexity: one status line while it works ("Working 12s", the current step's name); the steps stay folded
    // until the user opens them. Showing them open doubled the status ("Thinking…" twice, owner 2026-11-01).
    if (this.userOpen !== null) return this.userOpen;
    return false;
  }

  update() {
    if (this.raf) return;
    this.raf = requestAnimationFrame(() => { this.raf = 0; this.renderNow(); });
  }

  setConn(state) { this.conn = state; this.update(); }

  destroy() { clearInterval(this.timer); cancelAnimationFrame(this.raf); this.mark.destroy(); }

  renderNow() {
    const r = this.run;
    if (r.status !== 'running') { clearInterval(this.timer); this.timer = null; }
    this.renderHead();
    this.renderTimeline();
    this.renderApproval();
    this.renderSources();
    this.renderAnswer();
    this.renderFiles();
    this.renderNote();
    this.renderActions();
  }


  /* ---------------- activity header */
  activityCounts() {
    const r = this.run;
    const steps = Object.values(r.steps);
    return { steps: steps.length, items: r.items.length, thought: r.thinkingStart != null };
  }

  renderHead() {
    const r = this.run;
    const c = this.activityCounts();
    const running = r.status === 'running';
    const showAct = running || c.items > 0;
    this.actEl.hidden = !showAct;
    if (!showAct) return;
    const open = this.isOpen();
    this.actEl.classList.toggle('open', open);
    this.actHead.setAttribute('aria-expanded', String(open));
    this.actEl.classList.toggle('live', running);
    this.el.classList.toggle('live', running);
    this.actLabel.classList.toggle('shimmer', running);
    let label, meta = '';
    const elapsed = ((r.endedAt || Date.now() / 1000) - r.startedAt);
    if (running) {
      const pa = pendingApproval(r);
      const cur = currentStep(r);
      if (pa) { label = 'Waiting for you'; this.mark.set('needs-input'); }
      else if (r.phase === 'working' && cur) {
        // Claude Code names a command that outlived its 120 s timeout ("Command did not complete within its 120s
        // timeout and was moved to the background", tools reference); here the step keeps running, so say so
        const stepAge = Date.now() / 1000 - cur.start;
        label = stepAge > 120 ? `Still running · ${cur.title} · ${fmtDuration(Math.floor(stepAge))}` : cur.title;
        this.mark.set(markForTool(cur.tool));
      }
      else if (r.phase === 'reading_files') {
        const f = Object.values(r.ingest).find((x) => x.status !== 'done');
        label = f ? `Reading ${f.file}` : PHASE_LABEL.reading_files; this.mark.set('reading');
      } else { label = PHASE_LABEL[r.phase] || 'Working'; this.mark.set(PHASE_MARK[r.phase] || 'thinking'); }
      if (this.conn === 'reconnecting') label = 'Reconnecting';
      // Perplexity's working line: plain words, then the seconds, muted ("Working 2s"); no icon, no "0:00" clock
      meta = fmtDuration(Math.max(1, Math.floor(elapsed)));
    } else {
      // Perplexity: "Finished" in the text colour, the time muted after it ("Finished 17s ▾")
      const dur = fmtDuration(elapsed);
      label = 'Finished';
      const bits = [dur];
      if (r.status === 'cancelled') label = 'Stopped';
      if (r.status === 'error') { label = 'Stopped by an error'; bits.length = 0; }
      if (r.status === 'blocked') { label = 'Not answered'; bits.length = 0; }
      if (c.steps) bits.push(`${c.steps} step${c.steps === 1 ? '' : 's'}`);
      meta = bits.join(' · ');
      this.mark.set(r.status === 'error' ? 'error' : 'done');
    }
    if (this.actLabel.textContent !== label) {
      this.actLabel.textContent = label;
      if (running) this.liveEl.textContent = label;
    }
    this.actMeta.textContent = meta;
  }

  /* ---------------- timeline */
  /* Claude Code's transcript (owner 2026-11-01: "the chat is empty, everything is in thinking"): the model's notes to
     the user (narration, the text it wrote before a tool call) stay in the chat as text, in order, and the steps
     between two notes fold into one row ("Ran 2 commands, read a file ›") that opens to the steps themselves. The
     header still toggles every row open or shut. */
  segments() {
    const r = this.run, segs = [];
    let g = null;
    for (const it of r.items) {
      const n = it.type === 'notice' ? r.notices[Number(it.key)] : null;
      if (n && n.kind === 'narration') { g = null; segs.push({ kind: 'say', key: 'say:' + it.key, text: n.text }); continue; }
      if (!g) { g = { kind: 'group', key: 'grp:' + it.type + ':' + it.key, items: [] }; segs.push(g); }
      g.items.push(it);
    }
    return segs;
  }

  renderTimeline() {
    const r = this.run;
    this.actBody.hidden = !r.items.length;
    this.segNodes = this.segNodes || new Map();
    this.openGroups = this.openGroups || new Set();
    const segs = this.segments();
    segs.forEach((sg, i) => {
      let node = this.segNodes.get(sg.key);
      if (!node) {
        node = el('li', sg.kind === 'say' ? 'tl-say' : 'tl-group');
        node.dataset.key = sg.key;
        this.segNodes.set(sg.key, node);
        this.timeline.appendChild(node);
        if (sg.kind === 'say') { const md = el('div', 'md tl-say-md'); renderTextInto(md, sg.text); node.appendChild(md); }
      }
      if (sg.kind === 'group') this.renderGroup(node, sg, i === segs.length - 1);
    });
  }

  renderGroup(node, sg, last) {
    const r = this.run;
    const running = r.status === 'running';
    const open = this.userOpen === true || this.openGroups.has(sg.key);
    const cur = running && last ? sg.items.map((it) => it.type === 'step' && r.steps[it.key]).find((s) => s && s.status === 'running') : null;
    const label = cur ? cur.title : groupLabel(r, sg.items, running && last);
    const live = !!cur || (running && last && sg.items.some((it) => it.type === 'thinking') && !Object.keys(r.steps).length);
    const failed = sg.items.some((it) => it.type === 'step' && r.steps[it.key].status === 'failed');
    const sig = [label, open, live, failed, sg.items.length].join('|');
    if (node._gsig !== sig) {
      node._gsig = sig;
      let head = node.querySelector(':scope > .tl-ghead');
      if (!head) {
        head = el('button', 'tl-ghead'); head.type = 'button';
        head.addEventListener('click', () => {
          if (this.userOpen === true) { this.userOpen = null; this.openGroups.clear(); }
          if (this.openGroups.has(sg.key)) this.openGroups.delete(sg.key); else this.openGroups.add(sg.key);
          this.renderNow();
        });
        node.prepend(head);
      }
      head.textContent = '';
      head.setAttribute('aria-expanded', String(open));
      if (live) head.appendChild(spinner(13));
      else if (failed) head.appendChild(icon('circleAlert', { size: 14 }));
      head.appendChild(el('span', 'tl-glabel' + (live ? ' shimmer' : ''), label));
      const ch = icon('chevronRight', { size: 14 }); ch.classList.add('tl-chev'); head.appendChild(ch);
      node.classList.toggle('open', open);
    }
    let list = node.querySelector(':scope > .timeline');
    if (!open) { if (list) list.hidden = true; return; }
    if (!list) { list = el('ol', 'timeline'); node.appendChild(list); }
    list.hidden = false;
    for (const it of sg.items) {
      const key = it.type + ':' + it.key;
      let item = this.itemNodes.get(key);
      if (!item) {
        item = el('li', 'tl-item tl-k-' + it.type + (running ? ' enter' : ''));
        item.dataset.key = key;
        this.itemNodes.set(key, item);
        list.appendChild(item);
      }
      this.renderItem(item, it, key);
    }
  }

  renderItem(node, it, key) {
    const r = this.run;
    let ic = 'info', title = '', meta = '', state = 'done', body = null, expandable = false;
    if (it.type === 'thinking') {
      ic = 'brain';
      const live = r.status === 'running' && !r.answer && !Object.keys(r.steps).length && !r.plan;
      title = live ? 'Thinking' : `Thought for ${fmtDuration(Math.max(1, (r.thinkingEnd || 0) - (r.thinkingStart || 0)))}`;
      state = live ? 'running' : 'done';
      expandable = true;
      body = () => { const p = el('div', 'tl-thinking'); p.textContent = r.thinking; return p; };
    } else if (it.type === 'plan') {
      ic = 'listChecks'; title = 'Plan';
      body = () => {
        const md = el('div', 'md tl-plan-md');            // the plan is Markdown (bold, code, lists)
        renderTextInto(md, r.plan.text || r.plan.steps.map((s) => `${s.n}. ${s.text}`).join('\n'));
        return md;
      };
      expandable = false;
    } else if (it.type === 'step') {
      const s = r.steps[it.key];
      ic = TOOL_ICON[s.tool] || 'wrench';
      title = s.title;
      state = s.status;
      meta = s.status === 'running' ? fmtDuration(Math.max(1, Math.floor(Date.now() / 1000 - s.start))) : s.status === 'stopped' ? 'stopped' : fmtDuration(s.duration);
      expandable = !!(s.args || s.output);
      body = () => {
        const box = el('div', 'tl-io');
        if (s.args) { const a = el('div', 'tl-args'); a.appendChild(el('span', 'tl-prompt', s.tool === 'bash' ? '$' : '›')); a.appendChild(el('code', '', s.args)); box.appendChild(a); }
        if (s.output) box.appendChild(el('pre', 'tl-out', s.output));
        if (s.files && s.files.length) {
          const f = el('div', 'tl-files');
          for (const p of s.files) {
            const b = el('button', 'tl-file'); b.type = 'button';
            b.append(icon('file', { size: 13 }), el('span', '', p));
            b.addEventListener('click', () => this.ctx.openFile(p));
            f.appendChild(b);
          }
          box.appendChild(f);
        }
        return box;
      };
    } else if (it.type === 'ingest') {
      const f = r.ingest[it.key];
      ic = 'fileText';
      const done = f.status === 'done' || f.status === 'cached';
      title = done ? `Read ${f.file}` : `Reading ${f.file}`;
      meta = done ? `${f.pages || f.total} page${(f.pages || f.total) === 1 ? '' : 's'}` : (f.total ? `${f.done} / ${f.total} pages` : '');
      state = done ? 'done' : (r.status === 'running' ? 'running' : 'stopped');
      if (!done && f.total) body = () => { const bar = el('div', 'tl-progress'); const fill = el('span'); fill.style.width = Math.round(100 * f.done / f.total) + '%'; bar.appendChild(fill); return bar; };
    } else if (it.type === 'notice') {
      const n = r.notices[Number(it.key)];
      ic = n.kind === 'compaction' ? 'list' : n.kind === 'narration' ? 'messageSquare' : 'info';
      title = n.text; state = 'note';
    } else if (it.type === 'approval') {
      const a = r.approvals[it.key];
      ic = a.kind === 'question' ? 'messageSquare' : 'shieldCheck';
      const cmd = approvalCommand(a);
      title = a.kind === 'question' ? `Asked: ${a.action}` : a.status === 'pending' ? 'Waiting for your OK'
        : a.status === 'denied' || a.status === 'expired' ? `Not allowed: ${cmd || a.action}` : `Allowed: ${cmd || a.action}`;
      meta = a.status === 'pending' ? 'waiting' : a.status === 'approved' ? 'approved' : a.status === 'denied' ? 'denied'
        : a.status === 'answered' ? `answer: ${a.answer}` : 'no answer';
      state = a.status === 'pending' ? 'waiting' : a.status === 'denied' || a.status === 'expired' ? 'stopped' : 'done';
    } else if (it.type === 'memory') {
      const m = r.memory[Number(it.key)];
      ic = 'bookMarked';
      title = m.action === 'removed' ? `Removed from memory: ${m.text}` : `Saved to memory: ${m.text}`;
      state = 'note';
      expandable = false;
    }
    // thinking grows on every delta and its "Thought for" title changes with it: update both in place. Rebuilding the
    // node on every frame (~20/s, 22K chars, 2026-10-30) flickered and pulled the open box back to its bottom.
    const think = it.type === 'thinking';
    // a running step's seconds are ticked in place (tickStep), so they stay out of the signature
    const sig = [ic, think ? '' : title, it.type === 'step' && state === 'running' ? '' : meta, state, expandable, this.openItems.has(key), '',
      it.type === 'step' ? (r.steps[it.key].output || '').length : '', it.type === 'plan' ? 'p' : '', it.type === 'ingest' ? r.ingest[it.key].done : ''].join('|');
    if (node._sig === sig) {
      if (think) this.updateThinking(node, title);
      return;
    }
    node._sig = sig;
    node.textContent = '';
    node.dataset.state = state;
    // an approved command stays in the list as "Allowed: <cmd>" (it was hidden before, so after the run nobody could
    // see what they had allowed; audit 2026-11-07 U10)
    node.hidden = false;
    if (think) {
      // Claude: the thinking text sits right under the "Thinking 12s" line, with no second "Thinking" title (owner
      // 2026-11-01: "thinking kula thinking varuthu"); a short, quiet, scrolling block
      const p = el('div', 'tl-thinking');
      p.textContent = r.thinking;
      node.appendChild(p);
      node._thinkEl = p; node._titleEl = null;
      if (r.status === 'running') p.scrollTop = p.scrollHeight;
      return;
    }
    const row = el(expandable ? 'button' : 'div', 'tl-row');
    if (expandable) {
      row.type = 'button';
      row.setAttribute('aria-expanded', String(this.openItems.has(key)));
      row.addEventListener('click', () => {
        if (this.openItems.has(key)) this.openItems.delete(key); else this.openItems.add(key);
        node._sig = ''; this.renderItem(node, it, key);
      });
    }
    const dot = el('span', 'tl-dot');
    dot.appendChild(state === 'running' ? spinner(15) : state === 'failed' ? icon('circleAlert', { size: 15 }) : icon(ic, { size: 15 }));
    const titleEl = el('span', 'tl-title' + (state === 'running' || state === 'waiting' ? ' shimmer' : ''), title);
    node._titleEl = titleEl;
    row.append(dot, titleEl);
    if (meta) row.appendChild(el('span', 'tl-meta', meta));
    if (expandable) { const ch = icon('chevronRight', { size: 14 }); ch.classList.add('tl-chev'); row.appendChild(ch); }
    if (it.type === 'memory') {
      const b = el('button', 'tl-link', 'Manage'); b.type = 'button';
      b.addEventListener('click', () => this.ctx.openMemory());
      row.appendChild(b);
    }
    node.appendChild(row);
    node._thinkEl = null;
    if (body && (!expandable || this.openItems.has(key))) {
      const wrap = el('div', 'tl-body');
      wrap.appendChild(body());
      node.appendChild(wrap);
      if (think) node._thinkEl = wrap.firstChild;
      if (think && r.status === 'running') wrap.firstChild.scrollTop = wrap.firstChild.scrollHeight;
    }
  }

  // appends only the new thinking text; follows it down only while the reader is already at the bottom
  updateThinking(node, title) {
    if (node._titleEl && node._titleEl.textContent !== title) node._titleEl.textContent = title;
    const p = node._thinkEl, text = this.run.thinking;
    if (!p) return;
    const have = p.textContent.length;
    if (have === text.length) return;
    const atBottom = p.scrollHeight - p.scrollTop - p.clientHeight < 40;
    if (text.length > have) p.appendChild(document.createTextNode(text.slice(have)));
    else p.textContent = text;
    if (atBottom && this.run.status === 'running') p.scrollTop = p.scrollHeight;
  }

  /* ---------------- approval card */
  renderApproval() {
    const a = pendingApproval(this.run);
    const id = a ? a.id : '';
    if (this.approvalEl.dataset.id === id) return;
    this.approvalEl.dataset.id = id;
    this.approvalEl.textContent = '';
    if (!a) return;
    const card = el('div', 'approval');
    card.setAttribute('role', 'group');
    card.setAttribute('aria-label', a.kind === 'question' ? 'Question from the agent' : 'Approval needed');
    const head = el('div', 'approval-head');
    // Claude Code's prompt: a short question, the whole command itself, then the choices ("A permission prompt shows
    // what Claude is about to do", permissions docs). The command is the harness's details for a bash call (full,
    // never cut); for an edit the details are the diff, for a write the new text (orchestrator._approval_details).
    const cmd = approvalCommand(a);
    const change = (a.action.match(/^Change your file (.+)$/) || [])[1];
    const q = a.kind === 'question' ? 'Question for you' : cmd ? 'Allow this command?' : change ? `Allow changes to ${change}?` : 'Allow this?';
    head.appendChild(icon(a.kind === 'question' ? 'messageSquare' : cmd ? 'terminal' : 'shieldCheck', { size: 16 }));
    head.appendChild(el('span', 'approval-kicker', q));
    card.appendChild(head);
    if (a.kind === 'question') {
      card.appendChild(el('p', 'approval-action', a.action));
      if (a.details) card.appendChild(el('pre', 'approval-details', a.details));
    } else {
      if (cmd) card.appendChild(el('pre', 'approval-cmd', cmd));
      else card.appendChild(el('p', 'approval-action', a.action));
      // everything the harness sent about the action is shown (a diff, a file's new text, a hook's reason): the user
      // approves only what they can read (audit 2026-11-07 U01)
      if (a.details && a.details !== cmd) card.appendChild(el('pre', 'approval-details', a.details));
    }
    const bar = el('div', 'approval-bar');
    const send = (payload, btn) => {
      bar.querySelectorAll('button, input').forEach((b) => { b.disabled = true; });
      if (btn) btn.classList.add('busy');
      this.ctx.onApprove(this, a, payload).catch(() => { bar.querySelectorAll('button, input').forEach((b) => { b.disabled = false; }); });
    };
    if (a.kind === 'question') {
      for (const o of a.options || []) {
        const b = el('button', 'an-btn an-btn--secondary an-btn--sm', o); b.type = 'button';
        b.addEventListener('click', () => send({ answer: o }, b));
        bar.appendChild(b);
      }
      const form = el('form', 'approval-free');
      const inp = el('input', 'an-input'); inp.placeholder = 'Or type an answer'; inp.setAttribute('aria-label', 'Your answer');
      const go = el('button', 'an-btn an-btn--primary an-btn--sm', 'Send'); go.type = 'submit';
      form.append(inp, go);
      form.addEventListener('submit', (e) => { e.preventDefault(); if (inp.value.trim()) send({ answer: inp.value.trim() }, go); });
      card.append(bar, form);
    } else {
      const deny = el('button', 'an-btn an-btn--secondary an-btn--sm', 'Deny'); deny.type = 'button';
      const ok = el('button', 'an-btn an-btn--primary an-btn--sm', 'Allow'); ok.type = 'button';
      deny.addEventListener('click', () => send({ approved: false }, deny));
      ok.addEventListener('click', () => send({ approved: true }, ok));
      bar.append(deny);
      // desktop app (no sandbox): Claude Code's "Yes, and don't ask again" for this kind of action, for this chat
      if (a.allowAlways) {
        // Claude Code's option names what it will cover: "Yes, and don't ask again for: npm test *" (permissions docs,
        // one rule per subcommand). The harness grants per command prefix (always_keys), not every command.
        const scope = alwaysScope(a, cmd);
        const all = el('button', 'an-btn an-btn--secondary an-btn--sm', scope.label); all.type = 'button';
        all.dataset.tip = scope.tip;
        all.setAttribute('aria-label', scope.tip);
        all.addEventListener('click', () => send({ answer: 'always' }, all));
        bar.appendChild(all);
      }
      bar.appendChild(ok);
      card.appendChild(bar);
    }
    this.approvalEl.appendChild(card);
    // the card must not be missed: bring it into view, put the keyboard on it and tell the screen reader what is
    // being asked (Claude Code: the prompt takes the input; the Notification hook fires `permission_prompt`)
    requestAnimationFrame(() => {
      try { card.scrollIntoView({ block: 'nearest' }); } catch (e) { /* old browser */ }
      // Claude Code's prompt starts on "Yes"; a question starts on its text box
      const first = card.querySelector('button.an-btn--primary') || card.querySelector('input, button');
      if (first && !document.activeElement?.closest?.('.composer')) first.focus({ preventScroll: true });
    });
    this.liveEl.textContent = (a.kind === 'question' ? 'Question for you: ' : 'Approval needed: ') + (cmd || a.action);
  }

  /* ---------------- sources strip (Perplexity-style cards above the answer) */
  renderSources() {
    const srcs = this.run.sources;
    const sig = srcs.map((s) => s.n).join(',');
    if (this.sourcesEl.dataset.sig === sig) return;
    this.sourcesEl.dataset.sig = sig;
    this.sourcesEl.textContent = '';
    this.answer.setSources(srcs);
    this.sourcesEl.hidden = !srcs.length;
    if (!srcs.length) return;
    const head = el('div', 'sec-head');
    head.append(icon('bookOpen', { size: 15 }), el('span', '', 'Sources'));
    this.sourcesEl.appendChild(head);
    const row = el('div', 'src-row');
    const max = 4;
    srcs.slice(0, srcs.length > max ? max - 1 : max).forEach((s) => row.appendChild(this.sourceCard(s)));
    if (srcs.length > max) {
      const more = el('button', 'src-card src-more'); more.type = 'button';
      const stack = el('span', 'src-stack');
      srcs.slice(max - 1, max + 2).forEach((s) => { const d = el('span', 'src-badge', String(s.n)); stack.appendChild(d); });
      more.append(stack, el('span', 'src-more-text', `+${srcs.length - (max - 1)} more`));
      more.addEventListener('click', () => this.ctx.openSource(null, this));
      row.appendChild(more);
    }
    this.sourcesEl.appendChild(row);
  }

  sourceCard(s) {
    const c = el('button', 'src-card'); c.type = 'button';
    c.setAttribute('aria-label', `Source ${s.n}: ${s.doc}, page ${s.page}`);
    const top = el('span', 'src-title', s.snippet || s.doc);
    const foot = el('span', 'src-foot');
    const badge = el('span', 'src-kind src-kind-' + s.kind);
    badge.appendChild(icon(s.kind === 'upload' ? 'fileText' : 'bookOpen', { size: 11 }));
    foot.append(badge, el('span', 'src-doc', s.doc), el('span', 'src-page', `p. ${s.page}`), el('span', 'src-n', String(s.n)));
    c.append(top, foot);
    c.addEventListener('click', () => this.ctx.openSource(s, this));
    return c;
  }

  /* ---------------- answer (typewriter-smoothed) */
  renderAnswer() {
    const r = this.run;
    if (r.status === 'blocked') { this.answerEl.hidden = true; return; }
    const target = r.answer;
    const streaming = r.status === 'running';
    if (prefersReducedMotion() || !this.live) this.shown = target.length;
    else if (this.shown < target.length) {
      const backlog = target.length - this.shown;
      const step = streaming ? Math.max(2, Math.ceil(backlog / 12)) : Math.max(6, Math.ceil(backlog / 5));
      this.shown = Math.min(target.length, this.shown + step);
    }
    const text = target.slice(0, this.shown);
    const typing = streaming || this.shown < target.length;
    this.answerEl.hidden = !text;
    this.answerEl.classList.toggle('typing', typing);
    if (text !== this.lastText || typing !== this.lastTyping) {
      this.answer.set(text, typing);
      this.lastText = text; this.lastTyping = typing;
      this.ctx.onGrow && this.ctx.onGrow(this);
    }
    if (this.shown < target.length) this.update();
  }

  /* ---------------- files the agent made */
  renderFiles() {
    const fs = this.run.artifacts;
    const sig = fs.map((f) => f.path + f.size).join('|');
    if (this.filesEl.dataset.sig === sig) return;
    this.filesEl.dataset.sig = sig;
    this.filesEl.textContent = '';
    this.filesEl.hidden = !fs.length;
    if (!fs.length) return;
    // Perplexity file cards: a plain white card per file (a picture first for images), then icon, name and type,
    // with "…" (open / download / copy name) and a download button on the right. No header, no coloured tiles.
    const list = el('div', 'file-list');
    for (const f of fs) {
      const k = fileKind(f.path, f.mime);
      const name = f.path.split('/').pop();
      const href = f.url + (f.url.includes('?') ? '&' : '?') + 'download=1';
      const card = el('div', 'file-card');
      if (/\.(png|jpe?g|gif|webp|svg)$/i.test(f.path)) {
        card.classList.add('is-image');
        const pic = el('button', 'file-pic'); pic.type = 'button';
        pic.setAttribute('aria-label', `Open ${name}`);
        const img = el('img'); img.src = f.url; img.alt = ''; img.loading = 'lazy';
        pic.appendChild(img);
        pic.addEventListener('click', () => this.ctx.openFile(f.path));
        card.appendChild(pic);
      } else if (/\.(mp4|webm)$/i.test(f.path)) {
        // ARCNAVE: an explainer video the agent rendered (render_animation, Manim). Plays in the answer like a GIF:
        // muted, looping, inline, with controls; paused for reduced-motion users. Labelled as not from the textbook
        // (CLAUDE.md "label what is not from the book").
        const box = el('div', 'file-video');
        const v = el('video');
        v.src = f.url; v.controls = true; v.muted = true; v.loop = true; v.playsInline = true; v.preload = 'metadata';
        v.setAttribute('aria-label', `Explainer video ${name}`);
        if (!matchMedia('(prefers-reduced-motion: reduce)').matches) v.autoplay = true;
        box.append(v, el('div', 'file-video-label', 'Animated by Arcnave · not from your textbook'));
        card.classList.add('has-video');
        card.appendChild(box);
      }
      const row = el('div', 'file-row');
      const open = el('button', 'file-open'); open.type = 'button';
      open.setAttribute('aria-label', `Open ${f.path}`);
      const meta = el('span', 'file-meta');
      meta.append(el('span', 'file-name', name), el('span', 'file-sub', `${k.label}${f.size != null ? ' · ' + fmtBytes(f.size) : ''}`));
      const ic = fileTile(name, f.mime, 40);           // coloured type tile (ChatGPT / Claude file cards)
      open.append(ic, meta);
      open.addEventListener('click', () => this.ctx.openFile(f.path));
      const more = iconBtn('more', 'File options', { size: 16, cls: 'ib file-more' });
      more.addEventListener('click', () => menu(more, [
        { label: 'Open', icon: 'externalLink', onClick: () => this.ctx.openFile(f.path) },
        { label: 'Download', icon: 'downloadLine', onClick: () => { const a = el('a'); a.href = href; a.download = name; document.body.appendChild(a); a.click(); a.remove(); } },
        { label: 'Copy name', icon: 'copy', onClick: () => copyText(f.path) },
      ], { align: 'end' }));
      const dl = el('a', 'ib file-dl');
      dl.href = href; dl.setAttribute('download', name);
      dl.setAttribute('aria-label', `Download ${name}`); dl.dataset.tip = 'Download';
      dl.append(icon('downloadLine', { size: 15 }), el('span', 'file-dl-label', 'Download'));
      row.append(open, more, dl);
      card.appendChild(row);
      list.appendChild(card);
    }
    this.filesEl.appendChild(list);
  }

  /* ---------------- end notes: blocked, stopped, error, reconnecting */
  renderNote() {
    const r = this.run;
    const sig = [r.status, r.error && r.error.code, this.conn, r.status === 'done' ? receiptLine(r) + '|' + (r.answer ? 'a' : '') : ''].join('|');
    if (this.noteEl.dataset.sig === sig) return;
    this.noteEl.dataset.sig = sig;
    this.noteEl.textContent = '';
    if (r.status === 'done') {
      // Claude Code's /usage Session block and the one-line /recap: what the run did, in plain words, where the
      // answer ends (audit 2026-11-07 U09, U11). Nothing when there is nothing to report (a plain answer, no steps).
      if (!r.answer && !r.artifacts.length) {
        const p = el('p', 'stopped');
        p.append(icon('circleAlert', { size: 12 }), el('span', '', 'The agent finished without writing an answer. Open the steps above to see what it did, then try again or ask differently.'));
        this.noteEl.appendChild(p);
      }
      const line = receiptLine(r);
      if (line) this.noteEl.appendChild(el('p', 'receipt', line));
    } else if (r.status === 'blocked') {
      const c = el('div', 'care');
      const h = el('div', 'care-head'); h.append(icon('heartHandshake', { size: 18 }), el('span', '', 'I can’t help with this one'));
      c.append(h, el('p', '', r.blocked.reply));
      this.noteEl.appendChild(c);
    } else if (r.status === 'cancelled') {
      const p = el('p', 'stopped');
      p.append(icon('square', { size: 12 }), el('span', '', r.answer ? 'You stopped this answer. What was written so far is kept.' : 'You stopped this answer.'));
      this.noteEl.appendChild(p);
    } else if (r.status === 'error') {
      const b = el('div', 'an-banner an-banner--err run-error');
      b.appendChild(icon('circleAlert', { size: 18 }));
      const t = el('div', 'run-error-text');
      t.append(el('strong', '', errorTitle(r.error.code)), el('span', '', errorHint(r.error.code) || r.error.message || ''));
      b.appendChild(t);
      const retry = el('button', 'an-btn an-btn--secondary an-btn--sm', 'Try again'); retry.type = 'button';
      retry.addEventListener('click', () => this.ctx.onRetry(this));
      b.appendChild(retry);
      this.noteEl.appendChild(b);
    } else if (this.conn === 'reconnecting') {
      const p = el('p', 'reconnecting'); p.append(spinner(13), el('span', 'shimmer', 'Connection dropped. Reconnecting…'));
      this.noteEl.appendChild(p);
    }
  }

  /* ---------------- actions */
  renderActions() {
    const r = this.run;
    const show = (r.status === 'done' || r.status === 'cancelled' || r.status === 'blocked') && this.shown >= r.answer.length;
    const last = this.ctx.isLast(this);
    const sig = [show, last, this.rating, r.status].join('|');
    if (this.actionsEl.dataset.sig === sig) return;
    this.actionsEl.dataset.sig = sig;
    this.actionsEl.textContent = '';
    this.el.classList.toggle('is-last', last);
    if (!show) return;
    if (r.answer) {
      const copy = iconBtn('copy', 'Copy', { size: 15 });
      copy.addEventListener('click', async () => { if (await copyText(r.answer)) flash(copy); else toast('Could not copy'); });
      this.actionsEl.appendChild(copy);
    }
    if (last) {
      const regen = iconBtn('refreshCcw', 'Regenerate', { size: 15 });
      regen.addEventListener('click', () => this.ctx.onRegenerate(this));
      this.actionsEl.appendChild(regen);
    }
    if (r.status !== 'blocked') {
      const up = iconBtn('thumbsUp', 'Good answer', { size: 15 });
      const down = iconBtn('thumbsDown', 'Bad answer', { size: 15 });
      if (this.rating === 'up') up.classList.add('on');
      if (this.rating === 'down') down.classList.add('on');
      up.setAttribute('aria-pressed', String(this.rating === 'up'));
      down.setAttribute('aria-pressed', String(this.rating === 'down'));
      up.addEventListener('click', () => this.ctx.onFeedback(this, this.rating === 'up' ? null : 'up', up));
      down.addEventListener('click', () => this.ctx.onFeedback(this, this.rating === 'down' ? null : 'down', down));
      this.actionsEl.append(up, down);
    }
    // Perplexity: "N sources" with the source icons, then "…" at the far right
    if (r.sources.length) {
      const chip = el('button', 'src-chip'); chip.type = 'button';
      const stack = el('span', 'src-chip-stack');
      for (const k of [...new Set(r.sources.map((s) => s.kind))].slice(0, 3)) {
        const d = el('span', 'src-kind src-kind-' + k); d.appendChild(icon(k === 'upload' ? 'fileText' : 'bookOpen', { size: 10 })); stack.appendChild(d);
      }
      chip.append(stack, el('span', '', `${r.sources.length} source${r.sources.length === 1 ? '' : 's'}`));
      chip.addEventListener('click', () => this.ctx.showSources(this));
      this.actionsEl.appendChild(chip);
    }
    this.actionsEl.appendChild(el('span', 'ai-actions-space'));
    const more = iconBtn('more', 'More', { size: 16, cls: 'ib ai-more' });
    more.setAttribute('aria-haspopup', 'menu');
    more.addEventListener('click', () => {
      const u = r.usage;
      const rows = [['Mode', r.mode]];
      if (r.endedAt) rows.push(['Time', fmtDuration(r.endedAt - r.startedAt)]);
      if (u) rows.push(['Tokens', `${fmtTokens(u.prompt_tokens)} in · ${fmtTokens(u.completion_tokens)} out`]);
      if (u && u.reasoning_tokens) rows.push(['Thinking', `${fmtTokens(u.reasoning_tokens)} tokens`]);
      if (u && u.first_token_ms) rows.push(['First token', `${(u.first_token_ms / 1000).toFixed(1)} s`]);
      menu(more, [
        { info: { title: 'This answer', rows } },
        '-',
        ...(r.answer ? [{ label: 'Copy', icon: 'copy', onClick: async () => { if (!(await copyText(r.answer))) toast('Could not copy'); } }] : []),
        ...(last ? [{ label: 'Regenerate', icon: 'refreshCcw', onClick: () => this.ctx.onRegenerate(this) }] : []),
        { label: 'Steps', icon: 'listChecks', onClick: () => { this.userOpen = true; this.renderNow(); this.actEl.scrollIntoView({ block: 'nearest', behavior: 'smooth' }); } },
      ], { align: 'end' });
    });
    this.actionsEl.appendChild(more);
  }
}

function markForTool(tool) {
  if (tool === 'write' || tool === 'edit') return 'creating';
  if (tool === 'read' || tool === 'view_pages') return 'reading';
  if (tool === 'search' || tool === 'grep' || tool === 'glob' || tool === 'wide_research') return 'searching';
  return 'running';
}

function errorHint(code) {
  return ({ MODEL_DOWN: 'Check that the model server is running, then try again.', TIMEOUT: 'Try again, or pick Quick mode for a shorter answer.',
    CONNECTION_LOST: 'Check that the harness is still running, then try again.', NETWORK: 'Check that the harness is running, then try again.' })[code] || '';
}

function errorTitle(code) {
  return ({ MODEL_DOWN: 'The model stopped answering', TIMEOUT: 'This took too long', CONNECTION_LOST: 'Lost the connection',
    SANDBOX_UNAVAILABLE: 'The sandbox is not available', RUN_LOST: 'The harness restarted during this answer',
    NETWORK: 'Cannot reach the harness' })[code] || 'Something went wrong';
}
