// One conversation turn on screen. UserTurn = the bubble (copy, edit). RunView = the assistant side of a run:
// activity timeline (thinking, plan, steps, files read, notices), approval card, sources strip, the answer, files made,
// end notes and message actions. It renders from the run view-model (reducer.js) once per animation frame.
import { el, iconBtn, fmtDuration, fmtClock, fmtBytes, fmtTokens, fileTile, fileKind, copyText, toast, prefersReducedMotion, spinner, menu, attCard, uploadUrl, isImageAtt, lightbox, safeHttpUrl } from './util.js';
import { icon, aiMark } from './icons.js';
import { AnswerView } from './answer.js';
import { renderTextInto } from '../../js/markdown.js';
import { currentStep, pendingApproval, pendingApprovals } from './reducer.js';
import { modelLabel, effortLabel } from './composer.js';
import { renderMcpApp } from './mcpapp.js';   // interactive connectors (ha-13454812)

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
    // 2026-11-18 owner (screenshot of Claude's app: "image na attach pana intha mari varanum, palaya mari vendam"): a
    // sent picture shows as the picture itself above the question, rounded, full width up to 440 px for one, square
    // tiles for several (Claude's and ChatGPT's apps); a click opens it full size. Other files are row cards.
    const pics = atts.filter((a) => isImageAtt(a) && (a.hash || a.thumb));
    const docs = atts.filter((a) => !pics.includes(a));
    if (pics.length) {
      const media = el('div', 'u-media ' + (pics.length === 1 ? 'n-1' : 'n-many'));
      for (const a of pics) {
        const b = el('button', 'u-img'); b.type = 'button';
        b.setAttribute('aria-label', `Open ${a.name || 'image'}`); b.title = a.name || '';
        const img = el('img'); img.alt = a.name || ''; img.decoding = 'async'; img.loading = 'lazy';
        img.onload = () => b.classList.add('is-loaded');
        img.onerror = () => b.replaceWith(attCard(a));     // upload gone: the file card instead
        img.src = a.hash ? uploadUrl(a.hash) : a.thumb;
        b.appendChild(img);
        b.addEventListener('click', () => lightbox(img.currentSrc || img.src, a.name, img));
        media.appendChild(b);
      }
      this.el.appendChild(media);
    }
    if (docs.length) {
      const row = el('div', 'u-atts u-tiles');
      for (const a of docs) row.appendChild(sentTile(a));
      this.el.appendChild(row);
    }
    // Perplexity desktop: a grey bubble on the right; time, copy and edit beside it on hover; long text folds behind
    // "Read more"
    const row = el('div', 'u-row');
    const acts = el('div', 'turn-actions u-actions');
    const when = this.msg.created_at ? new Date(this.msg.created_at * 1000) : new Date();
    // date line above a follow-up question (Perplexity: "Sun, Aug 30 10:33 PM"); CSS hides it on the first question
    if (this.showDate) this.el.prepend(el('div', 'u-date', when.toLocaleString(undefined, { weekday: 'short', month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' })));
    // Claude (owner's screenshots 2026-11-28): "just now" on hover, the full date and time in its tip, then edit, copy
    acts.appendChild(timeTag('u-time', when.getTime() / 1000, this.el));
    const copy = iconBtn('copy', 'Copy', { size: 15 });
    copy.addEventListener('click', async () => { if (await copyText(this.msg.text)) flash(copy); });
    const edit = iconBtn('pencil', 'Edit', { size: 15 });
    edit.addEventListener('click', () => this.edit());
    edit.disabled = !this.msg.id;
    const again = iconBtn('refreshCcw', 'Retry', { size: 15 });
    again.addEventListener('click', () => this.ctx.onRetry && this.ctx.onRetry(this));
    again.disabled = !this.msg.id;
    acts.append(again, edit, copy);
    // an edited question keeps its earlier versions (Claude: < 2/2 > under an edited message, ha-16761823:56)
    const br = this.msg.branch;
    if (br && br.count > 1) {
      const nav = el('span', 'ver-nav u-ver');
      const prev = iconBtn('chevronLeft', 'Earlier version', { size: 14 }), next = iconBtn('chevronRight', 'Later version', { size: 14 });
      prev.disabled = br.index <= 0; next.disabled = br.index >= br.count - 1;
      prev.addEventListener('click', () => this.ctx.onBranch(this, br.index - 1));
      next.addEventListener('click', () => this.ctx.onBranch(this, br.index + 1));
      nav.append(prev, el('span', 'ver-label', `${br.index + 1} / ${br.count}`), next);
      acts.prepend(nav);
    }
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
      // 2026-11-25 premium phase 3: a queued message can be taken back to edit or removed (Perplexity Computer: queued
      // messages with Send now / edit / delete; ChatGPT desktop "Follow-up behavior")
      if (this.msg.pending === 'later' && !this.msg.sending && this.ctx.onUnqueue) {
        const ed = el('button', 'u-sendnow', 'Edit'); ed.type = 'button';
        ed.addEventListener('click', () => this.ctx.onUnqueue(this, true));
        const rm = el('button', 'u-sendnow', 'Remove'); rm.type = 'button';
        rm.addEventListener('click', () => this.ctx.onUnqueue(this, false));
        p.append(ed, rm);
      }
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
    bar.appendChild(el('span', 'u-edit-note', 'Sending makes a new version; the old one stays (use < > to switch).'));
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

/** A sent file as Claude's square tile: the name over a few lines and a type badge; a click opens or downloads it. */
function sentTile(a) {
  const t = el('a', 'att-card sq u-tile');
  if (a.hash) { t.href = uploadUrl(a.hash) + '?download=1'; t.setAttribute('download', a.name || 'file'); }
  t.title = `${a.name || 'File'}${a.size ? ' · ' + fmtBytes(a.size) : ''}`;
  const nm = a.name || 'File';
  t.appendChild(el('span', 'att-tname', nm.length > 64 ? nm.slice(0, 49) + '…' + nm.slice(-14) : nm));
  const ext = nm.includes('.') ? nm.split('.').pop() : '';
  const pill = el('span', 'att-pill'); pill.appendChild(el('span', '', ext && ext.length <= 5 ? ext.toUpperCase() : 'FILE'));
  t.appendChild(pill);
  return t;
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
  // 2026-11-22 Claude Code's other tools (harness fixes.claude_tools_only)
  TaskCreate: 'todo', TaskUpdate: 'todo', TaskList: 'todo', TaskGet: 'todo', TaskStop: 'cmd', Monitor: 'cmd', PowerShell: 'cmd',
  NotebookEdit: 'edit', EnterPlanMode: 'todo', ExitPlanMode: 'approval', ListAgents: 'agent', SendMessage: 'agent',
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
    return live ? 'Thinking' : thinkSummary(r);
  }
  // 2026-11-25 (UI audit B3): a group that also holds thinking says so, so the text inside is not a surprise
  const s = (thought && !live ? ['thought'] : []).concat(parts).join(', ');
  return s[0].toUpperCase() + s.slice(1);
}
/* A finished step reads in the past tense, as Claude's rows do ("Ran python --version", "Updated the task list"); the
   harness names a step while it runs ("Running python --version"). */
const PAST = [[/^Running /, 'Ran '], [/^Reading /, 'Read '], [/^Writing /, 'Wrote '], [/^Editing /, 'Edited '],
  [/^Searching /, 'Searched '], [/^Fetching /, 'Fetched '], [/^Loading /, 'Loaded '], [/^Looking /, 'Looked '],
  [/^Checking /, 'Checked '], [/^Creating /, 'Created '], [/^Listing /, 'Listed '], [/^Finding /, 'Found ']];
function pastTitle(s) {
  if (s.tool === 'todo_write' || s.tool === 'TaskCreate' || s.tool === 'TaskUpdate') return 'Updated the task list';
  if (s.status !== 'done') return s.title;
  for (const [re, to] of PAST) if (re.test(s.title)) return s.title.replace(re, to);
  return s.title;
}
/* A shell command with its parts coloured (as a terminal or Claude's code block shows it): command names, flags,
   quoted strings and the joins between commands. Built from text nodes only, nothing from the run becomes markup. */
function hlShell(cmd) {
  const frag = document.createDocumentFragment();
  // a here-document's body is a script in another language (python - <<'EOF'): only the shell line is coloured
  const hd = cmd.match(/<<-?\s*['"]?(\w+)['"]?[^\n]*\n/);
  if (hd) {
    const cut = hd.index + hd[0].length;
    frag.appendChild(hlShell(cmd.slice(0, cut - 1)));            // the shell line, without its newline (no re-match)
    frag.appendChild(document.createTextNode(cmd.slice(cut - 1)));
    return frag;
  }
  const re = /("(?:[^"\\]|\\.)*"?|'[^']*'?)|(\|\||&&|[|;]|\n)|(\s+)|(--?[A-Za-z][\w-]*=?)|([^\s|;&"']+|&)/g;
  let m, head = true;
  while ((m = re.exec(cmd))) {
    let cls = '';
    if (m[1]) cls = 'sh-str';
    else if (m[2]) { cls = 'sh-op'; head = true; }
    else if (m[3]) { frag.appendChild(document.createTextNode(m[3])); continue; }
    else if (m[4] && !head) cls = 'sh-flag';
    else if (head && !/=/.test(m[0])) { cls = 'sh-cmd'; head = false; }
    else if (/^\$\w+|^\$\{/.test(m[0])) cls = 'sh-var';
    if (!cls) { frag.appendChild(document.createTextNode(m[0])); continue; }
    const sp = document.createElement('span'); sp.className = cls; sp.textContent = m[0];
    frag.appendChild(sp);
  }
  return frag;
}
/* Approval text (audit 2026-11-07 U01, U06). The harness labels an action ("Run a command on your computer: …",
   "destructive command: …", "deletes files: …", "network access: …", "send: …") with the command cut at 120-200 chars,
   and sends the whole command (or an edit's diff) as `details`. The command shown is the whole one. */
const ACTION_PREFIX = /^(Run a command on your computer|destructive command|deletes files|deletes uploaded documents|network access|send): /;
/** W006-67: how long a new approval card ignores clicks and keys. */
const APPROVAL_ARM_MS = 500;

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
  starting: 'Starting', screening: 'Checking your message', reading_files: 'Reading your files', searching_book: 'Searching the library',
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
    // 2026-11-18 owner ("chat stream aagrapa paaru animations iruku", Claude's three twinkling dots before "Editing 51s"):
    // three small dots before the status while it works; CSS shows them only on a live run
    const dots = el('span', 'act-dots'); dots.setAttribute('aria-hidden', 'true');
    // 2026-11-18 owner ("thinking, ran a command, creating nu model neraya panum, atha justify pana mari pananum, ore
    // rotation blink beating ila"): the mark before the status draws what is being done, one small moving picture
    // per kind of work (js GLYPHS, comet.css .ag-*), following the same kinds the status line already names
    this.glyphEl = dots;
    const setMark = this.mark.set.bind(this.mark);
    this.mark.set = (k) => { setMark(k); this.setGlyph(k); };
    // the model's own latest thinking words drift past beside the live status (owner 2026-11-18 evening: show the work,
    // not a routine spinner); comet.css .act-ghost fades their older end out
    this.ghostEl = el('span', 'act-ghost'); this.ghostEl.setAttribute('aria-hidden', 'true');
    this.ghostText = el('span', 'act-ghost-t'); this.ghostEl.appendChild(this.ghostText);
    this.actHead.append(dots, this.actLabel, this.actMeta, this.ghostEl, this.actChev);   // no icon in the chat line (Perplexity; owner 2026-11-01)
    this.actHead.addEventListener('click', () => {
      // while it works, the live line opens or shuts only the steps in hand (owner 2026-11-18: "working click pana
      // current matum ilama whole ah expand aaguthu"); once finished it toggles them all, as before
      if (this.run.status === 'running') {
        const segs = this.segments(), lastGroup = [...segs].reverse().find((g) => g.kind === 'group');
        if (lastGroup) {
          this.openGroups = this.openGroups || new Set();
          if (this.openGroups.has(lastGroup.key)) this.openGroups.delete(lastGroup.key); else this.openGroups.add(lastGroup.key);
          this.renderNow();
          return;
        }
      }
      this.userOpen = !this.isOpen();
      if (!this.userOpen && this.openGroups) this.openGroups.clear();
      this.renderNow();
    });
    this.actBody = el('div', 'act-body');
    this.timeline = el('ol', 'transcript');            // notes and folded step groups, in order
    this.actBody.appendChild(this.timeline);
    this.actEl.append(this.actHead, this.actBody);

    // the agent's plan (todo_write), in the chat itself as Claude Code shows its task list: one row per step, a
    // spinner on the step in progress, a tick when done. It lived only in the side card, which shows from 1440 px, so
    // on a laptop the plan was never seen (owner 2026-11-18: "arcnave um plan podanum")
    this.todoEl = el('section', 'plan-card'); this.todoEl.hidden = true;
    this.approvalEl = el('div', 'approval-slot');
    this.sourcesEl = el('section', 'sources');
    this.answerEl = el('div', 'answer');
    this.answer = new AnswerView(this.answerEl, { onCite: (n, anchor, how) => this.ctx.onCite(this, n, anchor, how) });
    this.pictureEl = el('div', 'pic-live'); this.pictureEl.hidden = true;
    this.filesEl = el('section', 'made-files');
    this.noteEl = el('div', 'turn-note');
    this.actionsEl = el('div', 'turn-actions ai-actions');
    this.liveEl = el('span', 'an-sr'); this.liveEl.setAttribute('aria-live', 'polite');

    // the plan sits at the end of the steps, just above the live line (Claude's task list stays pinned there while
    // it works: steps and notes come in above it, the live line under it); comet.css orders them while live
    this.actEl.appendChild(this.todoEl);
    this.el.append(this.actEl, this.approvalEl, this.sourcesEl, this.answerEl, this.pictureEl, this.filesEl, this.noteEl, this.actionsEl, this.liveEl);
    if (this.live) this.timer = setInterval(() => { this.renderHead(); this.syncWriting(); this.tickStep(); this.renderPicture(); }, 1000);
    this.renderNow();
  }

  setGlyph(kind) {
    const k = GLYPH_KINDS.has(kind) ? kind : 'thinking';
    if (this.glyphEl.dataset.kind === k) return;
    // 2026-11-18 evening (owner: "still old terminal search lens maari tha use paniruka, be in trend"): no pictures
    // of terminals or lenses; four dots that re-form for each kind of work (comet.css .act-dots[data-kind]) and glide
    // from one formation to the next, the morphing-dots indicator of current assistants
    // 2026-11-18 later ("animation um maathu, out of box ah think panu"): the dots are now a liquid: four drops that
    // orbit, touch, merge and split, drawn through an SVG gooey filter (blur, then a hard alpha threshold; "The Gooey
    // Effect", Lucas Bebber, CSS-Tricks). The kind of work sets their pace and reach (comet.css .act-dots.goo), and
    // streamed tokens make the core beat (beat(), like a voice assistant's wave answering sound).
    // 2026-11-18 night (owner: "6 dots ... concept 6 dots", then "ella action um 3D ah irukanum"): one mark of six
    // dots, each kind of work a 3D solid with its own turn (SIX_SHAPES / SIX_TURN): a tumbling octahedron while it
    // thinks, an antiprism spinning like a turbine for a command, a book opening while it reads, a crown for search, a
    // globe's counter-turning latitudes for the web, the digit 6 gathering out of the air for a new file, a ring the
    // words ripple round while it writes,
    // a gyroscope for helpers, an amber tetrahedron while it waits. The dots fly between solids.
    if (!this.glyphEl.classList.contains('six')) {
      this.glyphEl.textContent = '';
      this.glyphEl.classList.add('six', 'd3');
      for (let i = 0; i < 4; i++) this.glyphEl.appendChild(el('i'));
    }
    // 2026-11-18 night (owner: "3d rotation antha mari elam panu"): the six dots live in 3D (an octahedron has six
    // corners); each kind of work has its own solid and turn, projected with perspective, and the dots fly between
    // solids (sixFrame).
    // 2026-11-18 night (owner: "6 dots vendam 4 pothum, patterns maathite iru, fixed pattern vendam, random ah 15
    // generate pani vechuka"): four dots, and no shape is tied to a kind of work: 15 generated 3D patterns (PAT4) play
    // in a random order, a new one every 2.6 s and on every change of work, the dots flying between them.
    this.nextPattern();
    this.startSixLoop();
    this.glyphEl.dataset.kind = k;
  }

  startSixLoop() {
    if (this.sixRaf || this.run.status !== 'running' || prefersReducedMotion()) return;
    let last = 0;
    const step = (now) => {
      this.sixRaf = 0;
      if (this.run.status !== 'running' || prefersReducedMotion()) return;
      if (!document.hidden && now - last >= 33) {
        last = now;
        this.sixFrame();
      }
      this.sixRaf = requestAnimationFrame(step);
    };
    this.sixRaf = requestAnimationFrame(step);
  }

  /** The live mark's core beats when new words stream in (at most ~6 a second, so it reads as a pulse, not a buzz). */
  beat(chars) {
    if (chars === this.lastChars || prefersReducedMotion()) return;
    this.lastChars = chars;
    const now = performance.now();
    if (now - (this.beatAt || 0) < 160) return;
    this.beatAt = now;
    if (this.glyphEl.animate) {
      this.glyphEl.animate([{ transform: 'scale(1)' }, { transform: 'scale(1.16)' }, { transform: 'scale(1)' }], { duration: 180, easing: 'ease-out' });
    }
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

  destroy() {
    clearInterval(this.timer);
    if (this.sixRaf) { cancelAnimationFrame(this.sixRaf); this.sixRaf = 0; }
    cancelAnimationFrame(this.raf);
    this.mark.destroy();
    if (this.todoEl && this.todoEl.parentNode) {
      const shell = this.todoEl.closest('.shell');
      if (shell) shell.classList.remove('has-plan');
      this.todoEl.remove();
    }
    // 2026-11-28 audit: each connector app is torn down with its answer (MCP Apps spec ui/resource-teardown; MDN
    // MutationObserver.disconnect)
    for (const d of this.appDisposers || []) { try { d(); } catch { /* gone */ } }
    this.appDisposers = [];
  }

  /** The answer text on screen: the version picked with < k/N >, else the newest. */
  shownText() {
    const vers = this.versions || [];
    return vers.length && this.verIdx != null && this.verIdx < vers.length ? (vers[this.verIdx].text || '') : this.run.answer;
  }

  /** One frame of the 3D six: ease each dot toward the current solid, turn it the way this kind of work turns, and
   *  project it (perspective: nearer dots larger and brighter, drawn on top). Braille dots not raised stay faint. */
  /** Pick another of the 15 patterns at random (never the same one twice running). Each dot flies to the nearest
   *  corner of the new pattern, and a pattern is taken only if the 0.55 s flight to it never lines three dots up level
   *  or upright (PAT4_ROW); in a 10-minute simulation (cycle4q.cjs) no frame, held or in flight, showed one. */
  nextPattern() {
    const now = performance.now();
    if (this.patIdx == null) { this.patIdx = Math.floor(Math.random() * PAT4.length); this.patAt = now; this.patPerm = [0, 1, 2, 3]; return; }
    if (now - this.patAt < PAT4_FADE) return;                        // mid-flight: finish it first
    const fi = this.patIdx, fa = this.patAt, at = (now - fa) / 1000;
    const order = PAT4.map((_, n) => n).filter((n) => n !== fi).sort(() => Math.random() - 0.5);
    const A = PAT4_AT(fi, this.patPerm, at);
    let pick = null;
    for (const n of order) {
      const B = PAT4_WORLD(PAT4[n], 0);
      let best = Infinity, perm = null;
      for (const pm of PERMS4) {
        const d = pm.reduce((sum, jj, ii) => sum + Math.hypot(A[ii][0] - B[jj][0], A[ii][1] - B[jj][1], A[ii][2] - B[jj][2]), 0);
        if (d < best) { best = d; perm = pm; }
      }
      let clean = true;
      for (let u = 0; u <= PAT4_FADE / 1000 + 1e-9 && clean; u += 0.033) {
        if (PAT4_ROW(PAT4_BLEND(PAT4_AT(fi, this.patPerm, at + u), PAT4_AT(n, perm, u), u * 1000 / PAT4_FADE))) clean = false;
      }
      if (!pick) pick = [n, perm];
      if (clean) { pick = [n, perm]; break; }
    }
    this.patFrom = fi; this.patFromAt = fa; this.patFromPerm = this.patPerm;
    [this.patIdx, this.patPerm] = pick; this.patAt = now;
  }

  sixFrame() {
    if (this.run.status !== 'running') { if (this.sixRaf) { cancelAnimationFrame(this.sixRaf); this.sixRaf = 0; } return; }
    const g = this.glyphEl;
    if (!g.isConnected || !g.offsetParent) return;
    const now = performance.now();
    if (now - (this.patAt || 0) > 2600) this.nextPattern();
    // a held pattern is drawn exactly as it was scored, from its own t = 0; a change is a 0.55 s flight between the
    // two patterns' dots in 3D (both moving). Easing toward a turning target lagged and squeezed shapes into lines
    // (10-minute simulation), so there is no easing otherwise.
    const cur = PAT4_AT(this.patIdx, this.patPerm, (now - this.patAt) / 1000);
    const k = (now - this.patAt) / PAT4_FADE;
    const pts = this.patFrom != null && k < 1
      ? PAT4_BLEND(PAT4_AT(this.patFrom, this.patFromPerm, (now - this.patFromAt) / 1000), cur, k) : cur;
    const amber = g.dataset.kind === 'needs-input';
    [...g.children].forEach((d, i) => {
      const [x, y, z] = pts[i] || [0, 0, 0];
      const R = 7, D = 4.2, sc = D / (D - z);                       // radius in px, viewer distance in radii
      d.style.transform = `translate(${(x * R * sc).toFixed(2)}px, ${(y * R * sc).toFixed(2)}px) scale(${sc.toFixed(3)})`;
      if (amber) d.style.setProperty('--c', '#d08a1e'); else d.style.removeProperty('--c');
      d.style.opacity = (0.72 + 0.28 * Math.min(1, Math.max(0, (z + 1.2) / 2.4))).toFixed(3);   // far dots dim only a little (owner: brighter)
      d.style.zIndex = String(Math.round((z + 2) * 10));
    });
  }


  renderNow() {
    const r = this.run;
    if (r.status !== 'running') { clearInterval(this.timer); this.timer = null; }
    // 2026-11-18 owner ("still two thinking"): an answer without tool steps shows one line, as Claude does: the live
    // status while it works, then only "Thought for Ns" (CSS .no-steps)
    this.el.classList.toggle('no-steps', !Object.keys(r.steps).length);
    // once the answer streams, its text is the live sign: the status line steps aside (comet.css .is-writing)
    // (the text left after narration moved to the timeline can be just a line break: that is not writing; owner
    // 2026-11-18 "athenna grey dot?" was the typing dot of an empty answer, with the live line hidden)
    // is-writing is set in renderAnswer, from what is actually drawn
    this.renderHead();
    this.renderTimeline();
    this.renderTodos();
    this.renderApproval();
    this.renderSources();
    this.renderAnswer();
    this.renderPicture();
    this.renderFiles();
    this.renderNote();
    this.renderActions();
  }

  /** 2026-11-29 owner ("ipa picture load aagrapa live widget varanum ethume kaatala loading creating mari"): while the
   *  picture is drawn in the background a live card sits under the answer, where the picture will appear: a sketch
   *  that draws itself, what the job is doing now (planning, drawing with its token count, checking it in a browser,
   *  fixing a detail) and the time so far. Claude shows an artifact while it is being written, and ChatGPT a "Creating
   *  image" placeholder in the picture's place; the picture then replaces the card (it arrives in the answer text). */
  renderPicture() {
    const p = this.run.picture;
    const on = !!p && p.status === 'running' && this.run.status === 'running';
    this.pictureEl.hidden = !on;
    if (!on) { if (this.pictureEl.firstChild) this.pictureEl.textContent = ''; return; }
    if (!this.pictureEl.firstChild) {
      const art = el('div', 'pic-live-art'); art.setAttribute('aria-hidden', 'true');
      art.innerHTML = '<svg viewBox="0 0 240 120" preserveAspectRatio="xMidYMid meet">'
        + '<rect class="pl-frame" x="6" y="6" width="228" height="108" rx="10"/>'
        + '<path class="pl-s pl-s1" d="M24 92 C 60 30, 96 30, 120 64 S 182 100, 216 34"/>'
        + '<circle class="pl-s pl-s2" cx="58" cy="44" r="14"/>'
        + '<path class="pl-s pl-s3" d="M150 86 h52 M150 96 h36"/>'
        + '<path class="pl-s pl-s4" d="M160 30 l14 14 l22 -24"/></svg>';
      const head = el('div', 'pic-live-head');
      head.append(icon('image', { size: 16 }), el('span', 'pic-live-title', 'Creating your picture'), el('span', 'pic-live-time'));
      const bar = el('div', 'pic-live-bar'); bar.appendChild(el('span'));
      this.pictureEl.append(art, el('div', 'pic-live-text', ''), bar);
      this.pictureEl.querySelector('.pic-live-text').before(head);
      this.pictureEl.setAttribute('role', 'status');
    }
    const n = p.tokens || 0, tok = n >= 1000 ? `${(n / 1000).toFixed(1)}k` : String(n);
    const what = p.round > 0 && p.phase !== 'checking' ? `Fixing a detail it found (try ${p.round + 1})`
      : p.phase === 'checking' ? 'Checking it in a browser'
      : p.phase === 'drawing' ? `Drawing · ${tok} tokens`
      : 'Planning the picture';
    const t = this.pictureEl.querySelector('.pic-live-text');
    if (t.textContent !== what) t.textContent = what;
    const secs = Math.max(0, Math.round(Date.now() / 1000 - (p.start || Date.now() / 1000)));
    this.pictureEl.querySelector('.pic-live-time').textContent = secs ? `${secs}s` : '';
    this.pictureEl.dataset.phase = p.phase || 'thinking';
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
    // 2026-11-18 owner ("finished ku keela ethuku again thought?"): Claude's finished turn has no "Finished" line; the
    // steps, notes and answer stay as they were. The line stays for a stopped or failed run, where it says what happened.
    this.actHead.hidden = !running && r.status === 'done';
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
      } else {
        // between steps: the phase ("Thinking"), not the task list's item in progress. The model does not always
        // update its list, so that item went stale ("Load cinematic-visuals skill 26m" while it ran check_page,
        // owner 2026-11-18); the task list above already shows the plan, the live line shows what is happening now
        label = PHASE_LABEL[r.phase] || 'Working'; this.mark.set(PHASE_MARK[r.phase] || 'thinking');
      }
      if (this.conn === 'reconnecting') label = 'Reconnecting';
      // between steps, while it thinks: the tail of its thinking, live (only text the run already streamed)
      let ghost = '';
      if (!pa && !(r.phase === 'working' && cur) && r.thinking && r.thinkingEnd && Date.now() / 1000 - r.thinkingEnd < 4) {
        ghost = r.thinking.replace(/[*_`#>]+/g, '').replace(/\s+/g, ' ').trim().slice(-110).replace(/^\S*\s/, '');
      }
      if (this.ghostText.textContent !== ghost) { this.ghostText.textContent = ghost; this.ghostEl.classList.toggle('has', !!ghost); }
      // Perplexity's working line: plain words, then the seconds, muted ("Working 2s"); no icon, no "0:00" clock
      meta = fmtDuration(Math.max(1, Math.floor(elapsed)));
      // Claude Code's live line counts the tokens as it works ("(10m 27s · ↓ 5.5k tokens)"): the output so far, from
      // the bridge's per-call usage plus the words streaming now (~4 characters a token) (owner 2026-11-18 evening)
      const out = ((r.usage && r.usage.completion_tokens) || 0) + Math.round((r.streamChars || 0) / 4);
      this.beat(r.streamChars || 0);
      if (out > 0) meta += ` · ↓ ${fmtTokens(out)} tokens`;
    } else {
      // Perplexity: "Finished" in the text colour, the time muted after it ("Finished 17s ▾")
      const dur = fmtDuration(elapsed);
      label = 'Finished';
      this.ghostText.textContent = ''; this.ghostEl.classList.remove('has');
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
      // 2026-11-25 (UI audit B11): one turn showed nine identical "Updated the task list" rows; the group label already
      // folds them into one ("updated the task list")
      // only the newest task-list update of a group is listed (the list's latest state); earlier ones drop out
      if (isTodoStep(r, it)) { const j = g.items.findIndex((x) => isTodoStep(r, x)); if (j >= 0) g.items.splice(j, 1); }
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
    // 2026-11-18 (owner: "rendu thinking varuthu"): the thinking row stays "Thinking" only until the thinking ends or
    // the answer starts, and it never spins: the status line above already shows the live state (Claude shows one)
    const thinkingLive = running && last && r.phase !== 'answering' && (r.lastEvent === 'thinking.delta' || !(r.answer && r.answer.length));
    const label = cur ? cur.title : groupLabel(r, sg.items, thinkingLive);
    const live = !!cur;
    // the step running now is told by the live line under the steps (picture + time); its own row would say it twice
    node.classList.toggle('is-live', live);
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
    // an earlier task-list update dropped from the group (segments) leaves the open list too, so rows stay one per item
    const keep = new Set(sg.items.map((it) => it.type + ':' + it.key));
    for (const c of [...list.children]) if (!keep.has(c.dataset.key)) c.remove();
  }

  renderItem(node, it, key) {
    const r = this.run;
    let ic = 'info', title = '', meta = '', state = 'done', body = null, expandable = false;
    if (it.type === 'thinking') {
      ic = 'brain';
      const live = r.status === 'running' && !r.answer && !Object.keys(r.steps).length && !r.plan;
      title = live ? 'Thinking' : thinkSummary(r, it.key);
      state = live ? 'running' : 'done';
      expandable = true;
      body = () => { const p = el('div', 'tl-thinking'); p.textContent = thinkText(r, it.key); return p; };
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
      title = s.status === 'running' ? s.title : s.status === 'blocked' ? `Not run: ${s.title}` : pastTitle(s);
      // W007-28: a call refused by a permission rule, a hook or the user is shown as not run, not as failed
      state = s.status === 'blocked' ? 'stopped' : s.status;
      meta = s.status === 'running' ? fmtDuration(Math.max(1, Math.floor(Date.now() / 1000 - s.start))) : s.status === 'stopped' ? 'stopped'
        : s.status === 'blocked' ? 'not run' : fmtDuration(s.duration);
      expandable = !!(s.args || s.output);
      body = () => {
        // Claude's opened step (owner's screenshot 2026-11-18): the command in a code block with its words coloured and
        // a copy button, the output right under it in the same box, quieter. The task list's raw JSON is not shown:
        // its output already reads as the list.
        const box = el('div', 'tl-io');
        const shell = s.tool === 'bash' || s.tool === 'shell';
        if (s.args && s.tool !== 'todo_write' && !/^Task(Create|Update|List|Get)$/.test(s.tool)) {
          const a = el('div', 'tl-args' + (shell ? ' is-shell' : ''));
          a.appendChild(el('span', 'tl-prompt', shell ? '$' : '›'));
          const code = el('code', '');
          if (shell) code.appendChild(hlShell(s.args)); else code.textContent = s.args;
          a.appendChild(code);
          const cp = iconBtn('copy', 'Copy', { size: 14, cls: 'ib tl-copy' });
          cp.addEventListener('click', (e) => { e.stopPropagation(); copyText(s.args); flash(cp); });
          a.appendChild(cp);
          box.appendChild(a);
        }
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
      ic = n.kind === 'compaction' ? 'list' : n.kind === 'narration' ? 'messageSquare' : n.kind === 'past_chats' ? 'history' : 'info';
      title = n.text; state = 'note';
      if (n.kind === 'past_chats') {
        title = `Looked at ${n.chats.length} earlier chat${n.chats.length === 1 ? '' : 's'}`;
        body = () => {
          const ul = el('ul', 'past-chats');
          for (const c of n.chats) {
            const a = el('a', '', c.title || 'Chat'); a.href = '#/c/' + c.id;
            const li = el('li'); li.append(icon('messageSquare', { size: 13 }), a);
            if (c.date) li.appendChild(el('span', 'past-date', new Date(c.date).toLocaleDateString(undefined, { month: 'short', day: 'numeric' })));
            ul.appendChild(li);
          }
          return ul;
        };
      }
    } else if (it.type === 'approval') {
      const a = r.approvals[it.key];
      ic = a.kind === 'question' ? 'messageSquare' : 'shieldCheck';
      const cmd = approvalCommand(a);
      title = a.kind === 'question' ? `Asked: ${a.action}` : a.status === 'pending' ? 'Waiting for your OK'
        : a.status === 'denied' || a.status === 'expired' ? `Not allowed: ${cmd || a.action}` : `Allowed: ${cmd || a.action}`;
      meta = a.status === 'pending' ? 'waiting' : a.status === 'approved' ? 'approved' : a.status === 'denied' ? 'denied'
        : a.status === 'answered' ? `answer: ${Array.isArray(a.answer) ? a.answer.join('; ') : a.answer}` : 'no answer';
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
      p.textContent = thinkText(r, it.key);
      node.appendChild(p);
      node._thinkEl = p; node._titleEl = null; node._thinkKey = it.key;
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
    const p = node._thinkEl, text = thinkText(this.run, node._thinkKey || 'thinking');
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
    // LOG-01-327: stacked prompts show "2 of 5": the stack is every prompt waiting since the first of them appeared
    const waiting = pendingApprovals(this.run);
    if (!waiting.length) this.apStack = null;
    else if (!this.apStack || !waiting.some((w) => this.apStack.has(w.id))) this.apStack = new Set(waiting.map((w) => w.id));
    else waiting.forEach((w) => this.apStack.add(w.id));
    const total = this.apStack ? this.apStack.size : 0;
    const countText = total > 1 ? `${total - waiting.length + 1} of ${total}` : '';
    if (this.approvalEl.dataset.id === id) {
      if (this.apCount) { this.apCount.textContent = countText; this.apCount.hidden = !countText; }
      return;
    }
    this.approvalEl.dataset.id = id;
    this.approvalEl.textContent = '';
    this.apCount = null;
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
    head.appendChild(el('span', 'approval-kicker', a.kind === 'question' && a.header ? a.header : q));
    this.apCount = el('span', 'approval-count', countText);
    this.apCount.hidden = !countText;
    head.appendChild(this.apCount);
    card.appendChild(head);
    if (a.kind === 'question') {
      card.appendChild(el('p', 'approval-action', a.action));
      if (a.details) card.appendChild(el('pre', 'approval-details', a.details));
    } else {
      // LOG-01-D006: the prompt says why it asks (the harness's reason) next to the whole command
      const why = cmd ? (a.action.match(ACTION_PREFIX) || [])[1] : '';
      if (why) card.appendChild(el('p', 'approval-why', `Why it asks: ${why}`));
      if (cmd) card.appendChild(el('pre', 'approval-cmd', cmd));
      else card.appendChild(el('p', 'approval-action', a.action));
      // everything the harness sent about the action is shown (a diff, a file's new text, a hook's reason): the user
      // approves only what they can read (audit 2026-11-07 U01)
      if (a.details && a.details !== cmd) card.appendChild(el('pre', 'approval-details', a.details));
    }
    const bar = el('div', 'approval-bar');
    // W006-67: keys typed just after sending a message, or clicks before the card is read, must not answer it; the
    // buttons ignore clicks and keys for the first ~500 ms
    const shownAt = Date.now();
    const armed = () => Date.now() - shownAt >= APPROVAL_ARM_MS;
    card.classList.add('is-arming');
    setTimeout(() => { card.classList.remove('is-arming'); }, APPROVAL_ARM_MS);
    card.addEventListener('keydown', (e) => { if (e.isComposing) return; if (!armed() && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); e.stopPropagation(); } }, true);
    const send = (payload, btn) => {
      if (!armed()) return;
      bar.querySelectorAll('button, input').forEach((b) => { b.disabled = true; });
      card.querySelectorAll('.approval-note, .approval-free input, .approval-free button').forEach((b) => { b.disabled = true; });
      if (btn) btn.classList.add('busy');
      this.ctx.onApprove(this, a, payload).catch(() => {
        card.querySelectorAll('button, input').forEach((b) => { b.disabled = false; });
      }).finally(() => {
        if (btn) btn.classList.remove('busy');
      });
    };
    const optBtn = (o) => {
      // SDK-12-30: an option shows its label and, under it, its description
      const b = el('button', 'an-btn an-btn--secondary an-btn--sm approval-opt'); b.type = 'button';
      b.appendChild(el('span', 'approval-opt-label', o.label));
      if (o.description) { b.appendChild(el('span', 'approval-opt-desc', o.description)); b.title = o.description; }
      return b;
    };
    if (a.kind === 'question' && a.multiSelect) {
      // LOG-01-330, LOG-01c-123: multi-select options toggle; the answer is an array, with any typed Other text kept
      const picked = new Set();
      for (const o of a.options || []) {
        const b = optBtn(o);
        b.setAttribute('aria-pressed', 'false');
        b.addEventListener('click', () => {
          if (!armed()) return;
          if (picked.has(o.label)) picked.delete(o.label); else picked.add(o.label);
          const on = picked.has(o.label);
          b.setAttribute('aria-pressed', String(on)); b.classList.toggle('is-picked', on);
        });
        bar.appendChild(b);
      }
      const form = el('form', 'approval-free');
      const inp = el('input', 'an-input'); inp.placeholder = 'Other (optional)'; inp.setAttribute('aria-label', 'Other answer');
      const go = el('button', 'an-btn an-btn--primary an-btn--sm', 'Send'); go.type = 'submit';
      form.append(inp, go);
      form.addEventListener('submit', (e) => {
        e.preventDefault();
        const ans = [...picked];
        if (inp.value.trim()) ans.push(inp.value.trim());
        if (ans.length) send({ answer: ans }, go);
      });
      card.append(bar, form);
    } else if (a.kind === 'question') {
      for (const o of a.options || []) {
        const b = optBtn(o);
        b.addEventListener('click', () => send({ answer: o.label }, b));
        bar.appendChild(b);
      }
      const form = el('form', 'approval-free');
      const inp = el('input', 'an-input'); inp.placeholder = 'Or type an answer'; inp.setAttribute('aria-label', 'Your answer');
      const go = el('button', 'an-btn an-btn--primary an-btn--sm', 'Send'); go.type = 'submit';
      form.append(inp, go);
      form.addEventListener('submit', (e) => { e.preventDefault(); if (inp.value.trim()) send({ answer: inp.value.trim() }, go); });
      card.append(bar, form);
    } else {
      // CC2-19-4, CC2-19-5, LOG-01-326: an optional note goes with Allow or Deny (not with "Always allow"); on Deny it
      // is the reason the agent reads, and a Deny with no note ends the turn
      let note = null;
      if (a.commentOk) {
        note = el('input', 'an-input approval-note');
        note.placeholder = 'Add a note for Arc (optional)';
        note.setAttribute('aria-label', 'Note sent with your answer');
        note.maxLength = 2000;
        card.appendChild(note);
      }
      const withNote = (p) => { const c = note && note.value.trim(); return c ? { ...p, comment: c } : p; };
      const deny = el('button', 'an-btn an-btn--secondary an-btn--sm', 'Deny'); deny.type = 'button';
      const ok = el('button', 'an-btn an-btn--primary an-btn--sm', 'Allow'); ok.type = 'button';
      deny.addEventListener('click', () => send(withNote({ approved: false }), deny));
      ok.addEventListener('click', () => send(withNote({ approved: true }), ok));
      if (note) {
        deny.dataset.tip = 'Deny. With a note, Arc tries another way; without one, it stops.';
        deny.setAttribute('aria-label', deny.dataset.tip);
      }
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
      srcs.slice(max - 1, max + 2).forEach((s) => { const d = el('span', 'src-badge', String(s.kind === 'web' && s.n > 100 ? s.n - 100 : s.n)); stack.appendChild(d); });
      more.append(stack, el('span', 'src-more-text', `+${srcs.length - (max - 1)} more`));
      more.addEventListener('click', () => this.ctx.openSource(null, this));
      row.appendChild(more);
    }
    this.sourcesEl.appendChild(row);
  }

  sourceCard(s) {
    // 2026-11-25 (audit B4): a web_search hit is a source too (bridge web_sources): title, site, opens the page
    if (s.kind === 'web') {
      const wn = s.n > 100 ? s.n - 100 : s.n;
      const c = el('button', 'src-card src-card--web'); c.type = 'button';
      c.setAttribute('aria-label', `Web source ${wn}: ${s.doc}, ${s.docId}`);
      const foot = el('span', 'src-foot');
      const badge = el('span', 'src-kind src-kind-web'); badge.appendChild(icon('globe', { size: 11 }));
      foot.append(badge, el('span', 'src-doc', s.docId || ''), el('span', 'src-n', String(wn)));
      c.append(el('span', 'src-title', s.doc), foot);
      c.addEventListener('click', () => { const u = safeHttpUrl(s.url); if (u) window.open(u, '_blank', 'noopener,noreferrer'); });
      return c;
    }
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
    // interactive connector apps, as inline cards above the answer (ha-13454812: inline cards and full screen)
    if (r.apps && r.apps.length && this.ctx.threadId && this.ctx.threadId()) {
      if (!this.appsEl) { this.appsEl = el('div', 'mcp-apps'); this.answerEl.before(this.appsEl); this.appsDone = new Set(); }
      for (const a of r.apps) {
        if (this.appsDone.has(a.call_id)) continue;
        this.appsDone.add(a.call_id);
        (this.appDisposers ||= []).push(renderMcpApp(this.appsEl, a, { threadId: this.ctx.threadId(), onMessage: (t) => this.ctx.onAppMessage && this.ctx.onAppMessage(t) }));
      }
    }
    // web image results above the answer (Claude shows image results from web search, ha-10684626:37-44)
    // 2026-11-28 audit: the count drawn is kept apart from the cards left, so a failed image (removed by onerror) no
    // longer rebuilds the strip on every frame (bug in code)
    if (r.images && r.images.length && (!this.imgEl || this.imgDrawn !== r.images.length)) {
      if (!this.imgEl) { this.imgEl = el('div', 'img-strip'); this.answerEl.before(this.imgEl); }
      this.imgDrawn = r.images.length;
      this.imgEl.textContent = '';
      for (const im of r.images) {
        const href = safeHttpUrl(im.page || im.src), src = safeHttpUrl(im.src);
        if (!href || !src) continue;
        const a = el('a', 'img-card'); a.href = href; a.target = '_blank'; a.rel = 'noopener noreferrer'; a.title = im.title || '';
        const img = el('img'); img.loading = 'lazy'; img.referrerPolicy = 'no-referrer'; img.alt = im.title || ''; img.src = src;
        img.onerror = () => a.remove();
        a.appendChild(img);
        this.imgEl.appendChild(a);
      }
    }
    // an earlier version picked with the < k/N > arrows (renderActions) is shown whole, read-only
    const old = this.versions && this.verIdx != null && this.verIdx < this.versions.length ? this.versions[this.verIdx] : null;
    if (old) {
      const t = old.text || '';
      if (t !== this.lastText) { this.answer.set(t, false); this.lastText = t; this.lastTyping = false; }
      this.answerEl.hidden = false; this.answerEl.classList.remove('typing');
      return;
    }
    const target = r.answer;
    const streaming = r.status === 'running';
    if (this.shown > target.length) this.shown = target.length;
    if (prefersReducedMotion() || !this.live) this.shown = target.length;
    else if (this.shown < target.length) {
      const backlog = target.length - this.shown;
      const step = streaming ? Math.max(2, Math.ceil(backlog / 12)) : Math.max(6, Math.ceil(backlog / 5));
      this.shown = Math.min(target.length, this.shown + step);
    }
    const text = target.slice(0, this.shown);
    const typing = streaming || this.shown < target.length;
    this.answerEl.hidden = !text.trim();
    this.answerEl.classList.toggle('typing', typing);
    if (text !== this.lastText || typing !== this.lastTyping) {
      this.answer.set(text, typing);
      this.lastText = text; this.lastTyping = typing;
      this.ctx.onGrow && this.ctx.onGrow(this);
    }
    // shown only once something is drawn: words held back while streaming (an unclosed ` or **) leave the box empty,
    // and then the live line, not a lone dot, says it is working (owner 2026-11-18 "antha grey point inu blink aaguthu")
    const drawn = this.answer.segs.length > 0;
    this.answerEl.hidden = !drawn;
    if (target.length !== this.textLen) { this.textLen = target.length; this.textAt = performance.now(); }
    this.writingDrawn = streaming && drawn;
    this.syncWriting();
    if (this.shown < target.length) this.update();
  }

  /** 2026-11-29 owner ("loading animations kaanom plain ah iruku chat la harness work panrapa"): the live line stepped
   *  aside for the whole time answer text was on screen, so while the model built its next tool call the chat sat still
   *  with nothing moving. Claude Code keeps its spinner line for the whole turn and marks a stream that has gone quiet
   *  (no tokens for a few seconds); here the line steps aside only while words are actually arriving, and comes back
   *  once they have stopped for 1.5 s while the run still works. */
  syncWriting() {
    const flowing = this.writingDrawn && this.run.status === 'running' && performance.now() - (this.textAt || 0) < 1500;
    this.el.classList.toggle('is-writing', !!flowing);
  }

  /* ---------------- the plan (todo_write) */
  renderTodos() {
    const r = this.run, todos = r.todos || [];
    const running = r.status === 'running';
    const sig = todos.map((t) => t.status + t.content).join('|') + '|' + r.status + '|' + this.planOpen;
    if (this.todoEl.dataset.sig === sig) return;
    this.todoEl.dataset.sig = sig;
    // Claude's task list is a working aid: it goes away once every item is done or the turn ends (owner 2026-11-18:
    // "plan mudinja atha plan ah chat la kaamika vendam"); the finished plan stays in Details > Plan
    const allDone = todos.length && todos.every((t) => t.status === 'completed');
    const hide = !todos.length || !running || allDone;
    // 2026-11-26: while the turn works the card is docked on the composer (Claude Code keeps its todo list pinned just
    // above the input), not in the chat; it sinks back into the composer when the work is done
    const slot = this.ctx.planDock && this.ctx.planDock();
    const shell = slot && slot.parentNode;
    if (hide) {
      if (shell && this.todoEl.parentNode === slot) shell.classList.remove('has-plan');
      if (slot && this.todoEl.parentNode === slot && !this.todoEl.hidden) {
        this.todoEl.classList.add('leaving');
        setTimeout(() => { if (this.todoEl.classList.contains('leaving')) { this.todoEl.hidden = true; this.todoEl.remove(); this.todoEl.classList.remove('leaving'); } }, 260);
      } else this.todoEl.hidden = true;
      return;
    }
    this.todoEl.classList.remove('leaving');
    if (slot) {
      this.todoEl._owner = this.el;
      this.todoEl.classList.add('is-docked');
      if (this.todoEl.parentNode !== slot) slot.replaceChildren(this.todoEl);
      if (shell) shell.classList.add('has-plan');
    }
    this.todoEl.hidden = false;
    const done = todos.filter((t) => t.status === 'completed').length;
    let nowIdx = todos.findIndex((t) => t.status === 'in_progress');
    // 2026-11-28 (owner: "current la ena task run aaguthunu therila"): some models leave every item "pending". While the
    // run works, the first unfinished item is the one in hand, which is what the head's "k/n" already counted.
    if (nowIdx < 0 && this.run.status === 'running') nowIdx = todos.findIndex((t) => t.status !== 'completed');
    // the docked card is short: a head line (step k of n, a progress bar) that folds the rows away on click
    const open = this.planOpen ?? true;
    const prev = new Map([...this.todoEl.querySelectorAll('.plan-item')].map((li) => [li.dataset.text, li.dataset.st]));
    this.todoEl.textContent = '';
    this.todoEl.classList.toggle('is-folded', !open);
    if (slot) {
      const head = el('button', 'plan-head'); head.type = 'button';
      head.setAttribute('aria-expanded', String(open));
      const step = nowIdx >= 0 ? nowIdx + 1 : Math.min(done + 1, todos.length);
      const cur = todos[nowIdx >= 0 ? nowIdx : Math.min(done, todos.length - 1)];
      head.append(el('span', 'plan-head-n', `${step}/${todos.length}`),
        el('span', 'plan-head-t shimmer', open ? 'Tasks' : cur.content.replace(/\*\*|__|`/g, '')));
      const ch = icon('chevronDown', { size: 15 }); ch.classList.add('plan-head-chev'); head.appendChild(ch);
      head.addEventListener('click', () => { this.planOpen = !open; this.renderTodos(); });
      const bar = el('span', 'plan-bar'), fill = el('span', 'plan-bar-fill');
      fill.style.width = `${Math.round(100 * done / todos.length)}%`;
      bar.appendChild(fill);
      this.todoEl.append(bar, head);
    }
    const ol = el('ol', 'plan-list');
    ol.setAttribute('aria-label', `Task list, ${done} of ${todos.length} done`);
    for (const [i, t] of todos.entries()) {
      const st = t.status === 'completed' ? 'done' : i === nowIdx ? 'now' : 'todo';
      const text = t.content.replace(/\*\*|__|`/g, '');
      const was = prev.get(text);
      // each change gets its own motion: a tick pops in, the new step in hand slides in, a new row fades up
      const fx = was == null ? (prev.size ? ' fx-new' : '') : was !== st ? (st === 'done' ? ' fx-done' : st === 'now' ? ' fx-now' : '') : '';
      const li = el('li', 'plan-item ' + st + fx);
      li.dataset.text = text; li.dataset.st = st;
      const mark = el('span', 'plan-mark');
      if (st === 'done') mark.appendChild(icon('check', { size: 13 }));
      else if (st === 'now') mark.appendChild(spinner(14));
      li.append(mark, el('span', 'plan-text', text));
      ol.appendChild(li);
    }
    this.todoEl.appendChild(ol);
    // a long list scrolls inside the panel; keep the step in hand in view (Claude Code's list follows its current item)
    const nowLi = slot && ol.querySelector('.plan-item.now');
    if (nowLi) requestAnimationFrame(() => { ol.scrollTop = Math.max(0, nowLi.offsetTop - ol.offsetTop - ol.clientHeight / 2 + nowLi.offsetHeight / 2); });
  }

  /* ---------------- files the agent made */
  renderFiles() {
    // pictures and videos first, side by side, then the other files (Claude's reply: the pictures, then the cards;
    // owner 2026-11-18 "always media formats 1st")
    const isMedia = (f) => /\.(png|jpe?g|gif|webp|svg|mp4|webm)$/i.test(f.path);
    const fs = [...this.run.artifacts.filter(isMedia), ...this.run.artifacts.filter((f) => !isMedia(f))];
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
        // muted, looping, inline, with controls; paused for reduced-motion users. Labelled as not from the sources
        // (CLAUDE.md "label what is not from the book").
        const box = el('div', 'file-video');
        const v = el('video');
        v.src = f.url; v.controls = true; v.muted = true; v.loop = true; v.playsInline = true; v.preload = 'metadata';
        v.setAttribute('aria-label', `Explainer video ${name}`);
        if (!matchMedia('(prefers-reduced-motion: reduce)').matches) v.autoplay = true;
        box.append(v, el('div', 'file-video-label', 'Animated by Arcnave · not from your sources'));
        card.classList.add('has-video');
        card.appendChild(box);
      }
      // 2026-11-18 owner ("ivalo periya download card vendam, fixed ah vechuka ovoru format kum", Claude's screenshot):
      // a short card of one size, the format's icon, the name and "Table · CSV"; the card opens the file in the side
      // panel, the download button shows on hover. A picture is shown as itself, with no card around it.
      const row = el('div', 'file-row');
      const open = el('button', 'file-open'); open.type = 'button';
      open.setAttribute('aria-label', `Open ${f.path}`);
      const meta = el('span', 'file-meta');
      const ext = (name.match(/\.([^.]+)$/) || [])[1] || '';
      meta.append(el('span', 'file-name', name), el('span', 'file-sub', `${k.label}${ext ? ' · ' + ext.toUpperCase() : ''}`));
      const thumb = el('span', 'file-thumb');
      thumb.appendChild(fileTile(name, f.mime, 22));     // one fixed icon per format, as Claude's file card
      open.append(thumb, meta);
      open.addEventListener('click', () => this.ctx.openFile(f.path));
      const dl = el('a', 'ib file-dl');
      dl.href = href; dl.setAttribute('download', name);
      dl.setAttribute('aria-label', `Download ${name}`); dl.dataset.tip = 'Download';
      dl.append(icon('downloadLine', { size: 16 }));
      row.append(open, dl);
      card.appendChild(row);
      list.appendChild(card);
    }
    this.filesEl.appendChild(list);
  }

  /* ---------------- end notes: blocked, stopped, error, reconnecting */
  renderNote() {
    const r = this.run;
    const sig = [r.status, r.stoppedBy || '', r.error && r.error.code, this.conn, r.status === 'done' ? receiptLine(r) + '|' + (r.answer ? 'a' : '') : ''].join('|');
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
      // the chat's context is full (Claude: "start a new chat to continue", ha-11647753:15-21,33)
      if (/context/i.test(r.stoppedBy || '')) {
        const p = el('div', 'an-banner run-error ctx-full');
        p.appendChild(icon('info', { size: 18 }));
        const t = el('div', 'run-error-text');
        // 2026-11-28 audit: the words say what New chat does (it puts the last three questions in the box; nothing from
        // an incognito chat), not a "summary" (ha-11647753:33)
        t.append(el('strong', '', 'This chat is full'), el('span', '', 'There is no more room in this chat. Start a new chat to go on; your last questions from this one are put in its message box.'));
        const acts = el('div', 'run-error-acts');
        const nb = el('button', 'an-btn an-btn--primary an-btn--sm', 'New chat'); nb.type = 'button';
        nb.addEventListener('click', () => this.ctx.onNewChat && this.ctx.onNewChat(r));
        acts.appendChild(nb);
        p.append(t, acts);
        this.noteEl.appendChild(p);
      }
      // no "9 steps · 1 file made · 55s" line under the answer (owner 2026-11-18: "ethuku?"); Claude ends a turn with
      // the answer itself. The counts stay in the Details panel (Time working, Files).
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
      // 2026-11-25 nature theme: a model error also offers the model picker beside Send (Claude desktop: an error
      // names the fix next to Retry); the button opens the same picker the composer chip opens.
      const acts = el('div', 'run-error-acts');
      const retry = el('button', 'an-btn an-btn--secondary an-btn--sm', 'Try again'); retry.type = 'button';
      retry.addEventListener('click', () => this.ctx.onRetry(this));
      acts.appendChild(retry);
      // 2026-11-28 audit: a run that failed because the context is full also offers New chat (Claude: "start a new chat
      // to continue", ha-11647753:15-21,33)
      if (/context/i.test(r.error.code || '') || /context (window|length|is full)|prompt is too long/i.test(r.error.message || '')) {
        const nb = el('button', 'an-btn an-btn--primary an-btn--sm', 'New chat'); nb.type = 'button';
        nb.addEventListener('click', () => this.ctx.onNewChat && this.ctx.onNewChat(r));
        acts.appendChild(nb);
      }
      const chip = /^MODEL_/.test(r.error.code || '') && document.querySelector('.composer .c-model');
      if (chip) {
        const sw = el('button', 'an-btn an-btn--primary an-btn--sm', 'Switch model'); sw.type = 'button';
        sw.addEventListener('click', (ev) => { ev.stopPropagation(); const c = document.querySelector('.composer .c-model'); if (c) { c.scrollIntoView({ block: 'nearest' }); c.click(); } });
        acts.appendChild(sw);
      }
      b.appendChild(acts);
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
    const sig = [show, last, this.rating, r.status, this.verIdx, (this.versions || []).length].join('|');
    if (this.actionsEl.dataset.sig === sig) return;
    this.actionsEl.dataset.sig = sig;
    this.actionsEl.textContent = '';
    this.el.classList.toggle('is-last', last);
    if (!show) return;
    // 2026-11-25 premium phase 3: answers replaced by Regenerate are kept (bridge "versions"): < k/N > like Claude's
    // "Try again" versions and ChatGPT's regenerated answers
    const vers = this.versions || [];
    if (vers.length) {
      const n = vers.length + 1, at = this.verIdx == null ? n - 1 : this.verIdx;
      const nav = el('span', 'ver-nav');
      const prev = iconBtn('chevronLeft', 'Earlier answer', { size: 14 }), next = iconBtn('chevronRight', 'Later answer', { size: 14 });
      prev.disabled = at === 0; next.disabled = at === n - 1;
      const go = (i) => { this.verIdx = i === n - 1 ? null : i; this.lastText = null; this.renderAnswer(); this.renderActions(); };
      prev.addEventListener('click', () => go(at - 1)); next.addEventListener('click', () => go(at + 1));
      const lab = el('span', 'ver-label', `${at + 1} / ${n}`); lab.setAttribute('aria-live', 'polite');
      nav.append(prev, lab, next);
      this.actionsEl.appendChild(nav);
    }
    const shownText = this.shownText();
    if (shownText) {
      const copy = iconBtn('copy', 'Copy', { size: 15 });
      copy.addEventListener('click', async () => { if (await copyText(shownText)) flash(copy); else toast('Could not copy'); });
      this.actionsEl.appendChild(copy);
    }
    // Claude's answer row (owner's screenshots 2026-11-28): copy, read aloud, thumbs, retry, and the time on hover.
    // Read aloud uses the system's own voices (speechSynthesis), nothing leaves the machine.
    if (shownText && 'speechSynthesis' in window) {
      const say = iconBtn('volume', 'Read aloud', { size: 15 });
      say.setAttribute('aria-pressed', String(speechSynthesis.speaking && reading === shownText));
      say.addEventListener('click', () => readAloud(shownText, say));
      this.actionsEl.appendChild(say);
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
    if (last) {
      const regen = iconBtn('refreshCcw', 'Regenerate', { size: 15 });
      regen.addEventListener('click', () => this.ctx.onRegenerate(this));
      this.actionsEl.appendChild(regen);
    }
    if (r.endedAt || r.startedAt) this.actionsEl.appendChild(timeTag('ai-time', r.endedAt || r.startedAt, this.el));
    // Perplexity: "N sources" with the source icons, then "…" at the far right
    if (r.sources.length) {
      const chip = el('button', 'src-chip'); chip.type = 'button';
      const stack = el('span', 'src-chip-stack');
      for (const k of [...new Set(r.sources.map((s) => s.kind))].slice(0, 3)) {
        const d = el('span', 'src-kind src-kind-' + k); d.appendChild(icon(k === 'upload' ? 'fileText' : k === 'web' ? 'globe' : 'bookOpen', { size: 10 })); stack.appendChild(d);
      }
      chip.append(stack, el('span', '', `${r.sources.length} source${r.sources.length === 1 ? '' : 's'}`));
      chip.addEventListener('click', () => this.ctx.showSources(this));
      this.actionsEl.appendChild(chip);
    }
    this.actionsEl.appendChild(el('span', 'ai-actions-space'));
    // which model wrote this answer (the composer's picker can change it between messages)
    if (r.model) { const tag = el('span', 'ai-model', modelLabel(r.model).replace(/^Claude\s+/, '')); tag.dataset.id = r.model; tag.dataset.mode = r.mode; tag.dataset.tip = `${modelLabel(r.model)} · ${effortLabel(r.mode)} effort`; this.actionsEl.appendChild(tag); }
    const more = iconBtn('more', 'More', { size: 16, cls: 'ib ai-more' });
    more.setAttribute('aria-haspopup', 'menu');
    more.addEventListener('click', () => {
      const u = r.usage;
      const rows = [...(r.model ? [['Model', modelLabel(r.model)]] : []), ['Effort', effortLabel(r.mode) || r.mode]];
      if (r.endedAt) rows.push(['Time', fmtDuration(r.endedAt - r.startedAt)]);
      if (u) rows.push(['Tokens', `${fmtTokens(u.prompt_tokens)} in · ${fmtTokens(u.completion_tokens)} out`]);
      if (u && u.reasoning_tokens) rows.push(['Thinking', `${fmtTokens(u.reasoning_tokens)} tokens`]);
      if (u && u.first_token_ms) rows.push(['First token', `${(u.first_token_ms / 1000).toFixed(1)} s`]);
      menu(more, [
        { info: { title: 'This answer', rows } },
        '-',
        // 2026-11-28 audit: Copy / Read aloud / Save act on the version shown with < k/N >, not always the newest (bug in code)
        ...(shownText ? [{ label: 'Copy', icon: 'copy', onClick: async () => { if (!(await copyText(shownText))) toast('Could not copy'); } }] : []),
        ...(last ? [{ label: 'Regenerate', icon: 'refreshCcw', onClick: () => this.ctx.onRegenerate(this) }] : []),
        { label: 'Steps', icon: 'listChecks', onClick: () => { this.userOpen = true; this.renderNow(); this.actEl.scrollIntoView({ block: 'nearest', behavior: 'smooth' }); } },
        // 2026-11-25 premium phase 3: read aloud (Claude's action row), export one answer (Perplexity: export a thread
        // as PDF / Markdown). Read aloud uses the system's own voices (speechSynthesis), nothing leaves the machine.
        ...(shownText && 'speechSynthesis' in window ? [{ label: speechSynthesis.speaking && reading === shownText ? 'Stop reading' : 'Read aloud', icon: 'eye', onClick: () => readAloud(shownText) }] : []),
        ...(shownText && this.ctx.onExport ? [{ label: 'Save as Markdown', icon: 'download', onClick: () => this.ctx.onExport('md', this) },
          { label: 'Save as PDF', icon: 'fileText', onClick: () => this.ctx.onExport('pdf', this) }] : []),
      ], { align: 'end' });
    });
    this.actionsEl.appendChild(more);
  }
}

const isTodoStep = (r, it) => it.type === 'step' && r.steps[it.key] && /^(todo_write|TaskCreate|TaskUpdate)$/.test(r.steps[it.key].tool || '');

/** The text of one thinking block (reducer thinkBlocks); runs saved before 2026-11-25 have only run.thinking. */
/** The closed thinking line, as Claude shows it (owner 2026-11-28: "thoughts theria vendam", Claude's "Greeting
 *  received; checking Tanglish preference."): one short line about what the model thought, not "Thought for 1s" and
 *  never the whole text, which opens only on a click. Claude writes that line with a summary model; here it is the
 *  first sentence of the thinking, cut at about 90 characters. No thinking text: "Thought for Ns". */
function thinkSummary(r, key) {
  const dur = `Thought for ${fmtDuration(Math.max(1, (r.thinkingEnd || 0) - (r.thinkingStart || 0)))}`;
  const t = (key ? thinkText(r, key) : (r.thinking || '')).replace(/[*_`#>]+/g, '').replace(/\s+/g, ' ').trim();
  if (!t) return dur;
  let first = (t.match(/^.+?[.!?](?=\s|$)/) || [t])[0].trim();
  if (first.length > 90) first = first.slice(0, 88).replace(/\s+\S*$/, '') + '…';
  return first;
}

/** "just now", "5m ago", then the time of day, then the date; the full date and time in the hover tip (Claude:
 *  "Nov 28, 2026, 8:02 PM"). The words are worked out again each time the pointer comes over the turn. */
function timeTag(cls, ts, turnEl) {
  const t = el('span', cls);
  const d = new Date(ts * 1000);
  const words = () => {
    const s = Math.max(0, Date.now() / 1000 - ts);
    if (s < 60) return 'just now';
    if (s < 3600) return Math.round(s / 60) + 'm ago';
    if (new Date().toDateString() === d.toDateString()) return d.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
    return d.toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
  };
  t.textContent = words();
  t.dataset.tip = d.toLocaleString(undefined, { month: 'short', day: 'numeric', year: 'numeric', hour: 'numeric', minute: '2-digit' });
  // 2026-11-29 audit U4 (bug in code): renderActions draws a new tag each time, and each one added another listener to
  // the turn that was never removed. MDN addEventListener: a new anonymous function is a new listener, so they piled
  // up. Now the turn holds one listener (added once) that refreshes the tag drawn last for that class.
  if (turnEl) {
    const tags = turnEl._timeTags || (turnEl._timeTags = {});
    tags[cls] = () => { t.textContent = words(); };
    if (!turnEl._timeHooked) {
      turnEl._timeHooked = true;
      turnEl.addEventListener('pointerenter', () => { for (const f of Object.values(turnEl._timeTags)) f(); });
    }
  }
  return t;
}

function thinkText(r, key) {
  return r.thinkBlocks && r.thinkBlocks[key] != null ? r.thinkBlocks[key] : key === 'thinking' ? r.thinking : '';
}

/** Reads an answer with the system voices; a second call stops. Markdown marks, code and links are left out, and the
 *  voice follows the text (Tamil script -> a Tamil voice when Windows has one). */
// 2026-11-28 audit: the text being read, so a click on another answer stops this one and starts that one (bug in code;
// MDN SpeechSynthesis.cancel/speak)
let reading = null, readingBtn = null;
function setReadingBtn(btn, on) {
  if (!btn) return;
  btn.classList.toggle('is-reading', on);
  btn.setAttribute('aria-pressed', String(on));
  btn.dataset.tip = on ? 'Stop reading' : 'Read aloud';
  btn.setAttribute('aria-label', on ? 'Stop reading' : 'Read aloud');
}
function readAloud(md, btn = null) {
  const same = speechSynthesis.speaking && reading === md;
  speechSynthesis.cancel();
  if (readingBtn) { setReadingBtn(readingBtn, false); readingBtn = null; }
  reading = null;
  if (same) return;
  reading = md;
  readingBtn = btn;
  setReadingBtn(btn, true);
  const text = md.replace(/```[\s\S]*?```/g, ' ').replace(/`([^`]*)`/g, '$1').replace(/!\[[^\]]*\]\([^)]*\)/g, '')
    .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1').replace(/\[\d+\]/g, '').replace(/[#*_>|~-]{1,3}/g, ' ').replace(/\s+/g, ' ').trim();
  const tamil = /[஀-௿]/.test(text);
  const speakNow = () => {
    if (reading !== md) return;
    const voices = speechSynthesis.getVoices();
    const voice = voices.find((v) => (tamil ? /^ta/i : /^en-(IN|GB|US)/i).test(v.lang));
    const parts = text.match(/[^.!?।]+[.!?।]?/g) || [text];
    parts.forEach((part, idx) => {
      const u = new SpeechSynthesisUtterance(part.trim());
      if (voice) { u.voice = voice; u.lang = voice.lang; } else if (tamil) u.lang = 'ta-IN';
      if (idx === parts.length - 1) {
        const done = () => { if (reading === md) { reading = null; if (readingBtn) { setReadingBtn(readingBtn, false); readingBtn = null; } } };
        u.onend = done; u.onerror = done;
      }
      speechSynthesis.speak(u);
    });
  };
  if (speechSynthesis.getVoices().length) speakNow();
  else {
    let ran = false;
    const go = () => { if (ran) return; ran = true; speakNow(); };
    speechSynthesis.addEventListener('voiceschanged', go, { once: true });
    setTimeout(go, 250);
  }
}

function markForTool(tool) {
  if (tool === 'write' || tool === 'edit') return 'creating';
  if (tool === 'read' || tool === 'view_pages') return 'reading';
  if (tool === 'web_search' || tool === 'web_fetch' || tool === 'browser') return 'web';
  if (/subagent|wide_research/.test(tool || '')) return 'agents';
  if (tool === 'search' || tool === 'grep' || tool === 'glob') return 'searching';
  return 'running';
}

// The live mark's 14 patterns of four dots in 3D (owner 2026-11-18 night: "dots brighter ah ila, 3D patterns onne
// repeat aagra mari iruku, like traditional ah rotation mari, konjam different ah panu"): the dots chase each other
// round 9 Lissajous knots and 5 torus knots, no two with the same frequency ratios and no flat rings; the camera only
// tilts and drifts. Generated at random (gen5.cjs, deleted 2026-11-22) and kept only if, in its 3.4 s
// on screen (from its own t = 0), three dots never sit within 2.2 px of a level or upright (20 deg) row for more than
// 2 frames (66 ms) or in more than 4 frames, it never goes flat, and every dot stays inside the mark. Free-drifting,
// spiral, juggling, binary-star and pulsing dots were tried and could not meet that (best5.cjs).
// [family, motion params, camera = [tip, tip wobble, wobble speed, drift, slant]]
const PAT4 = [["lissa",[4,4,1,1.02,0.39,1.59],[0.39,0.17,1.01,0.01,0.14]],["lissa",[2,2,1,1.27,0.65,1.12],[0.56,0.05,0.48,-0.17,0.56]],["lissa",[3,3,1,1,0.53,0.82],[0.55,0.07,1.08,-0.09,0.55]],["lissa",[4,4,3,1.49,0.37,1.18],[0.41,0.1,0.86,0.09,0.37]],["lissa",[3,3,2,1.15,0.39,1.5],[0.47,0.01,1.11,-0.22,0.54]],["lissa",[3,3,4,0.83,0.5,0.95],[0.37,0.15,0.41,-0.03,0.11]],["lissa",[2,2,4,1.27,0.74,1.38],[0.4,0.03,0.56,0.03,0.55]],["lissa",[2,1,3,0.86,0.68,0.83],[0.68,0,0.59,-0.07,0.56]],["lissa",[1,2,2,0.48,0.66,0.85],[0.42,0.08,0.76,0.31,0.39]],["torus",[3,2,0.72,0.2,0.49,0.82],[0.79,0.16,0.89,-0.29,0.56]],["torus",[5,2,0.8,0.25,0.31,0.62],[0.53,0.19,1.06,0.28,0.37]],["torus",[5,3,0.71,0.21,0.3,0.5],[0.8,0.06,1.05,-0.05,0.39]],["torus",[4,3,0.79,0.23,0.37,0.53],[0.72,0.2,0.53,-0.3,0.19]],["torus",[3,4,0.79,0.24,0.56,1.11],[0.8,0.14,1.11,0.14,0.56]]];
// Four-dot pattern maths, the same text as core4.js (deleted 2026-11-22; gen5.cjs scored it).
// Families move the dots themselves, not a turning object (owner 2026-11-18 night: "traditional ah rotation mari,
// konjam different ah panu"); the camera only tilts and drifts slowly:
//   wander  - each dot drifts on its own smooth path (a sum of sines, the cheap stand-in for Perlin noise)
//   lissa   - the dots chase each other round a 3D Lissajous knot
//   torus   - the dots chase each other round a torus knot (a knot wound on a doughnut)
//   binary  - two pairs, each circling its own centre, the two centres circling each other (binary stars)
//   pulse   - a tetrahedron that bursts outward with an elastic overshoot and gathers again (a heartbeat)
//   spiral  - dots ride a cone inward and are thrown back out, one after another (a vortex)
//   juggle  - dots thrown from the centre on arcs in different directions, landing back in turn
const TET4 = [[0, -1, 0], [0.94, 0.33, 0], [-0.47, 0.33, 0.82], [-0.47, 0.33, -0.82]];
function PAT4_SHAPE([f, p], t) {
  if (f === 'wander') return [0, 1, 2, 3].map((i) => [0, 1, 2].map((c) => {
    const q = p[i * 3 + c]; return 0.62 * Math.sin(t * q[0] + q[1]) + 0.38 * Math.sin(t * q[2] + q[3]) + TET4[i][c] * 0.35; }));
  if (f === 'lissa') { const [a, b, c, d, ph, sp] = p;
    return [0, 1, 2, 3].map((i) => { const u = t * sp - i * ph; return [Math.sin(a * u + d), Math.sin(b * u), Math.sin(c * u + 1.1) * 0.9]; }); }
  if (f === 'torus') { const [P, Q, R, r, ph, sp] = p;              // dots chasing round a (P, Q) torus knot
    return [0, 1, 2, 3].map((i) => { const u = t * sp - i * ph, w = R + r * Math.cos(Q * u);
      return [w * Math.cos(P * u), r * Math.sin(Q * u) * 1.2, w * Math.sin(P * u)]; }); }
  if (f === 'binary') { const [R, r, W, w1, w2, tilt] = p, cs = [Math.cos(t * W) * R, Math.sin(t * W) * R];
    const pair = (cx, cz, w, k) => [0, 1].map((s) => { const a = t * w + s * Math.PI + k; return [cx + Math.cos(a) * r, Math.sin(a) * r * Math.sin(tilt) * (k ? -1 : 1), cz + Math.sin(a) * r * Math.cos(tilt)]; });
    return [...pair(cs[0], cs[1], w1, 0), ...pair(-cs[0], -cs[1], w2, 1)]; }
  if (f === 'pulse') { const [per, amp, tw] = p, ph = (t % per) / per;
    const k = ph < 0.35 ? 1 + amp * Math.sin((ph / 0.35) * Math.PI / 2) * (1 + 0.25 * Math.sin(ph * 40) * (1 - ph / 0.35)) : 1 + amp * Math.pow(Math.cos(((ph - 0.35) / 0.65) * Math.PI / 2), 2);
    const a = t * tw, ca = Math.cos(a), sa = Math.sin(a);
    return TET4.map(([x, y, z]) => [(x * ca - z * sa) * k * 0.8, y * k * 0.8, (x * sa + z * ca) * k * 0.8]); }
  if (f === 'spiral') { const [per, turns, h] = p;
    return [0, 1, 2, 3].map((i) => { const ph = ((t / per + i / 4) % 1), r = 1.15 * (1 - ph) + 0.15, a = ph * turns * 2 * Math.PI + i * 1.57;
      return [Math.cos(a) * r, h * (ph - 0.5) * 2, Math.sin(a) * r]; }); }
  const [per, hgt, spread] = p;                                   // juggle
  return [0, 1, 2, 3].map((i) => { const ph = ((t / per + i / 4) % 1), dir = i * 1.57 + spread, d = Math.sin(ph * Math.PI) * 1.1;
    return [Math.cos(dir) * d, 0.9 - hgt * 4 * ph * (1 - ph) * 1.6, Math.sin(dir) * d]; });
}
/** A pattern's dots at time t: its own motion, then the camera: tip toward the viewer, a slow drift, a slant. */
function PAT4_WORLD(pat, t) {
  const [ax0, aAmp, w1, drift, az] = pat[2], ax = ax0 + aAmp * Math.sin(t * w1), ay = t * drift;
  const cx = Math.cos(ax), sx = Math.sin(ax), cy = Math.cos(ay), sy = Math.sin(ay), cz = Math.cos(az), sz = Math.sin(az);
  return PAT4_SHAPE(pat, t).map(([x, y, z]) => {
    const x1 = x * cy + z * sy, z1 = -x * sy + z * cy, y2 = y * cx - z1 * sx, z2 = y * sx + z1 * cx;
    return [x1 * cz - y2 * sz, x1 * sz + y2 * cz, z2];
  });
}

const PAT4_FADE = 550;
const PERMS4 = []; (function perms(a, r) { if (!r.length) PERMS4.push(a); r.forEach((x, n) => perms([...a, x], r.filter((_, m) => m !== n))); })([], [0, 1, 2, 3]);
/** Pattern n at its own time t, its dots in the order `perm`. */
function PAT4_AT(n, perm, t) { const w = PAT4_WORLD(PAT4[n], t); return perm.map((j) => w[j]); }
function PAT4_BLEND(a, b, k) { const e = k * k * (3 - 2 * k); return a.map((q, i) => q.map((v, c) => v + (b[i][c] - v) * e)); }
/** True when three of the dots, as drawn, sit within 2.2 px of a level or upright (20 deg) row. */
function PAT4_ROW(pts) {
  const P = pts.map(([x, y, z]) => { const sc = 4.2 / (4.2 - z); return [x * 7 * sc, y * 7 * sc]; });
  for (let i = 0; i < 4; i++) for (let j = 0; j < 4; j++) for (let m = 0; m < 4; m++) {
    if (i === j || j === m || i === m) continue;
    const L = Math.hypot(P[j][0] - P[i][0], P[j][1] - P[i][1]); if (L < 4) continue;
    const tt = ((P[m][0] - P[i][0]) * (P[j][0] - P[i][0]) + (P[m][1] - P[i][1]) * (P[j][1] - P[i][1])) / (L * L);
    if (tt < 0 || tt > 1) continue;
    const h = Math.abs((P[j][0] - P[i][0]) * (P[i][1] - P[m][1]) - (P[i][0] - P[m][0]) * (P[j][1] - P[i][1])) / L;
    const ang = Math.abs(Math.atan2(P[j][1] - P[i][1], P[j][0] - P[i][0]) * 180 / Math.PI) % 180;
    if (h < 2.2 && Math.min(ang, Math.abs(ang - 90), 180 - ang) < 20) return true;
  }
  return false;
}


/* The live mark's formations (comet.css .act-dots[data-kind]): the kinds of work the status line names. */
const GLYPH_KINDS = new Set(['thinking', 'running', 'creating', 'reading', 'searching', 'web', 'writing', 'agents', 'needs-input']);

function errorHint(code) {
  return ({ MODEL_DOWN: 'Check that the model server is running, then try again.', TIMEOUT: 'Try again, or pick Low effort for a shorter answer.',
    CONNECTION_LOST: 'Check that the harness is still running, then try again.', NETWORK: 'Check that the harness is running, then try again.' })[code] || '';
}

function errorTitle(code) {
  return ({ MODEL_DOWN: 'The model stopped answering', MODEL_KEY: 'This model is not connected', MODEL_BUSY: 'The model is busy',
    TIMEOUT: 'This took too long', CONNECTION_LOST: 'Lost the connection',
    SANDBOX_UNAVAILABLE: 'The sandbox is not available', RUN_LOST: 'The harness restarted during this answer',
    NETWORK: 'Cannot reach the harness' })[code] || 'Something went wrong';
}
