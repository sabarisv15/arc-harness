// Run events (docs/16 §5) -> one run view-model. Pure apart from mutating the run object it is given, so the same code
// rebuilds a finished run from stored events and follows a live one. Unknown events are ignored.

export function newRun(init = {}) {
  return {
    id: null, mode: init.mode || 'think', status: 'running', phase: 'starting',
    startedAt: init.startedAt || Date.now() / 1000, endedAt: null,
    title: null,
    items: [],                 // activity timeline, arrival order: {type:'thinking'|'plan'|'step'|'notice'|'ingest'|'approval'|'memory', key}
    thinking: '', thinkingStart: null, thinkingEnd: null,
    thinkBlocks: {}, thinkKey: null,   // 2026-11-25: one block per model call, in place (Claude shows each thinking where it happened)
    plan: null,
    todos: null,               // the agent's task list (todo_write, Claude Code's TodoWrite): [{content, status}]
    steps: {},                 // step_id -> step
    agents: {},                // helper agent id -> {kind, task, status, start, end, tools, tokens, activity} (2026-11-19)
    ingest: {},                // file -> progress
    approvals: {},             // request_id -> approval
    notices: [], memory: [],
    sources: [],
    artifacts: [],
    answer: '', answerStart: null,
    usage: null, receipt: null,
    error: null, blocked: null,
    answerMsgId: null, userMsgId: init.userMsgId || null,
    lastSeq: 0,
    wake: !!init.wake,         // 2026-11-29: a turn the bridge started when background work finished (no user message)
  };
}

const addItem = (run, type, key) => {
  if (!run.items.some((i) => i.type === type && i.key === key)) run.items.push({ type, key });
};

export function reduce(run, ev) {
  if (ev.seq) run.lastSeq = Math.max(run.lastSeq, ev.seq);
  const ts = ev.ts || Date.now() / 1000;
  switch (ev.event) {
    case 'run.started':
      run.id = ev.run_id; run.mode = ev.mode || run.mode; run.model = ev.model || run.model || ''; run.startedAt = ts; run.userMsgId = ev.user_msg_id || run.userMsgId;
      if (ev.wake) run.wake = true;
      break;
    case 'thread.title': run.title = ev.title; break;
    case 'run.status': run.phase = ev.phase; break;
    case 'thinking.delta':
      // a saved run's deltas come joined (bridge coalesce_deltas): ts0 = the first delta's time
      if (run.thinkingStart == null) run.thinkingStart = ev.ts0 || ts;
      run.thinking += ev.text || '';
      run.streamChars = (run.streamChars || 0) + (ev.text || '').length;   // live token estimate until the call's usage
      run.thinkingEnd = ts;
      {
        // 2026-11-25 (UI audit B3): every call's thinking was appended to the FIRST thinking row, so text written after
        // step 5 showed up above step 1. A new block starts when anything else came after the current one.
        const last = run.items[run.items.length - 1];
        if (!run.thinkKey) run.thinkKey = 'thinking';
        else if (!(last && last.type === 'thinking' && last.key === run.thinkKey)) run.thinkKey = 'thinking:' + (Object.keys(run.thinkBlocks).length + 1);
        run.thinkBlocks[run.thinkKey] = (run.thinkBlocks[run.thinkKey] || '') + (ev.text || '');
        addItem(run, 'thinking', run.thinkKey);
      }
      break;
    case 'todos':
      run.todos = (ev.todos || []).filter((t) => t && t.content);
      break;
    case 'plan':
      run.plan = { text: ev.text || '', steps: ev.steps && ev.steps.length ? ev.steps : parsePlan(ev.text || '') };
      addItem(run, 'plan', 'plan');
      break;
    // 2026-11-29: the picture drawn in the background (bridge picture.*, harness picture_progress): a live card under
    // the answer while it is made (runview.js renderPicture)
    case 'picture.started':
      run.picture = { status: 'running', phase: 'thinking', round: 0, tokens: 0, start: ts, topic: ev.topic || '' };
      break;
    case 'picture.progress':
      if (!run.picture) run.picture = { status: 'running', start: ts, topic: '' };
      Object.assign(run.picture, { phase: ev.phase || run.picture.phase, round: ev.round || 0, tokens: ev.tokens || 0 });
      break;
    case 'picture.finished':
      if (run.picture) { run.picture.status = ev.shown ? 'done' : 'failed'; run.picture.end = ts; }
      break;
    case 'step.started':
      if (run.answer) run.answerBreak = true;     // text after this step is a new block (answer.delta)
      // 2026-11-29 the turn-end next-step box (harness wrap_up; Claude Code desktop next-step box, 2026-11-29 audit): not
      // a step of the work, so it gets no timeline row; its finished result carries the box (step.finished below)
      if (ev.tool === 'wrap_up') { (run.wrapSteps ||= {})[ev.step_id] = true; break; }
      run.steps[ev.step_id] = { id: ev.step_id, tool: ev.tool, title: ev.title || ev.tool, args: ev.args_preview || '',
        status: 'running', start: ts, duration: null, output: '', files: [] };
      addItem(run, 'step', ev.step_id);
      break;
    case 'step.finished': {
      if (run.wrapSteps && run.wrapSteps[ev.step_id]) { const b = nextStepFrom(ev.output_preview); if (b) run.nextStep = b; break; }
      const s = run.steps[ev.step_id] || (run.steps[ev.step_id] = { id: ev.step_id, tool: '', title: 'Step', args: '', start: ts });
      // W007-28: a call refused by a permission rule, a hook or the user did not run; it is not a failure
      s.status = ev.blocked ? 'blocked' : ev.ok === false ? 'failed' : 'done';
      s.duration = ev.duration_s ?? (ts - s.start);
      s.output = ev.output_preview || '';
      s.files = ev.files_changed || [];
      addItem(run, 'step', ev.step_id);
      break;
    }
    // helper agents (bridge agent.*, from the harness's subagent_* events): Claude Code's agent view lists each one with
    // what it is doing now
    case 'agent.started': {
      const ag = run.agents || (run.agents = {});
      const old = ag[ev.agent];
      ag[ev.agent] = { id: ev.agent, kind: ev.kind || 'general', task: ev.task || (old && old.task) || '', output: ev.output_file || '',
        description: ev.description || (old && old.description) || '',
        status: 'running', start: ts, end: null, tools: old ? old.tools : 0, tokens: old ? old.tokens : 0, activity: 'Starting', phase: 'start' };
      break;
    }
    case 'agent.activity': {
      const a = run.agents && run.agents[ev.agent];
      if (!a || a.status !== 'running') break;
      a.tools = ev.tools ?? a.tools; a.tokens = ev.tokens ?? a.tokens;
      if (ev.phase === 'tool') { a.activity = ev.title || 'Working'; a.phase = 'tool'; }
      else if (ev.phase === 'thinking') { a.activity = 'Thinking'; a.phase = 'thinking'; }
      break;
    }
    case 'agent.finished': {
      const a = run.agents && run.agents[ev.agent];
      if (!a) break;
      a.status = ev.status || 'done'; a.end = ts; a.stopping = false;
      break;
    }
    case 'approval.requested':
      run.approvals[ev.request_id] = { id: ev.request_id, kind: ev.kind || 'confirm', action: ev.action || '',
        details: ev.details || '', allowAlways: !!ev.allow_always, alwaysKeys: ev.always_keys || [],
        // SDK-12-30: each option is {label, description} (plain strings from older runs become labels)
        options: (ev.options || []).map((o) => (o && typeof o === 'object' ? { label: String(o.label ?? ''), description: String(o.description || '') }
          : { label: String(o), description: '' })).filter((o) => o.label),
        multiSelect: !!ev.multi_select, header: ev.header || '', commentOk: !!ev.comment_ok,
        status: 'pending', answer: null, comment: '' };
      addItem(run, 'approval', ev.request_id);
      break;
    case 'approval.resolved': {
      const a = run.approvals[ev.request_id];
      if (a) {
        // 2026-11-28 audit: the bridge sends {answer} instead of {approved} when the harness gave an answer, so "always"/
        // "yes"/true also count as allowed (bug in code: they showed as denied; Claude Code "Yes, and don't ask again")
        const yes = ev.approved === true || ev.answer === true || /^(always|yes|allow|approved?)$/i.test(String(ev.answer ?? ''));
        a.status = a.kind === 'question' ? 'answered' : (yes ? 'approved' : 'denied');
        a.answer = ev.answer ?? null; a.auto = !!ev.auto; a.comment = ev.comment || '';
      }
      break;
    }
    case 'ingest.progress': {
      const f = ev.file || 'file';
      run.ingest[f] = { file: f, status: ev.status, done: ev.done ?? 0, total: ev.total ?? ev.pages ?? 0, pages: ev.pages ?? ev.total };
      addItem(run, 'ingest', f);
      break;
    }
    case 'source':
      if (!run.sources.some((s) => s.n === ev.n)) run.sources.push({ n: ev.n, id: ev.source_id, doc: ev.doc, docId: ev.doc_id,
        page: ev.page_label, pdfPage: ev.pdf_page, snippet: ev.snippet || '', kind: ev.kind || 'textbook', url: ev.url || null });
      run.sources.sort((a, b) => a.n - b.n);
      break;
    case 'answer.delta': {
      if (run.answerStart == null) run.answerStart = ev.ts0 || ts;
      // 2026-11-29 (owner's Faraday chat: "...inside the lamp.Pedalling faster..."): the text the model wrote before a
      // tool call and the text after it were joined with nothing between. In the Claude API they are separate text
      // blocks around the tool_use block, shown as separate paragraphs; here a break after a finished sentence, a
      // space otherwise.
      let t = ev.text || '';
      if (run.answerBreak && t && run.answer && !/\s$/.test(run.answer) && !/^\s/.test(t)) t = (/[.!?:)\]]$/.test(run.answer) ? '\n\n' : ' ') + t;
      if (t) run.answerBreak = false;
      run.answer += t;
      run.streamChars = (run.streamChars || 0) + (ev.text || '').length;
      break;
    }
    case 'answer.retract': {
      // the model's words before a tool call are narration, not the answer: move them to the timeline
      const t = ev.text || '';
      if (t && run.answer.endsWith(t)) run.answer = run.answer.slice(0, run.answer.length - t.length);
      if (ev.narration && t.trim()) {
        run.notices.push({ kind: 'narration', name: 'narration', text: t.trim() });
        addItem(run, 'notice', String(run.notices.length - 1));
      }
      break;
    }
    case 'notice':
      run.notices.push({ kind: ev.kind, name: ev.name, text: ev.text || '' });
      addItem(run, 'notice', String(run.notices.length - 1));
      break;
    // 2026-11-28 parity: past chats the model searched (links back, ha-11817273:96-97) and web image results
    case 'past_chats':
      run.notices.push({ kind: 'past_chats', name: 'past_chats', text: '', chats: ev.chats || [] });
      addItem(run, 'notice', String(run.notices.length - 1));
      break;
    // the same box as its own event, should the bridge pass the harness's next_step on (it reads the step result today)
    case 'next_step': { const b = cleanNextStep(ev); if (b) run.nextStep = b; break; }
    case 'mcp_app': run.apps = [...(run.apps || []).filter((a) => a.call_id !== ev.call_id), ev].slice(-6); break;
    case 'images': run.images = [...(run.images || []), ...(ev.images || [])].slice(0, 16); break;
    case 'memory.updated':
      run.memory.push({ action: ev.action, id: ev.id, text: ev.text || '' });
      addItem(run, 'memory', String(run.memory.length - 1));
      break;
    // live=true after every model call (bridge, 2026-11-18), then once more at the end: running totals each time
    case 'usage': run.usage = { ...ev }; run.streamChars = 0; break;
    case 'artifact': {
      const i = run.artifacts.findIndex((a) => a.path === ev.path);
      const a = { path: ev.path, size: ev.size, mime: ev.mime || '', url: ev.url };
      if (i >= 0) run.artifacts[i] = a; else run.artifacts.push(a);
      break;
    }
    // 2026-11-29: the run deleted a file it had made (a check render, chat t_7d46e63f49), so its card goes (bridge diff_files)
    case 'artifact.removed': run.artifacts = run.artifacts.filter((a) => a.path !== ev.path); break;
    case 'run.completed':
      run.status = 'done'; run.endedAt = ts; run.receipt = ev.receipt || null; run.answerMsgId = ev.answer_msg_id || null;
      run.stoppedBy = ev.stopped_by || '';
      if (ev.usage) run.usage = ev.usage;
      closeRunning(run, ts);
      break;
    case 'run.cancelled':
      for (const g of Object.values(run.agents || {})) if (g.status === 'running') { g.status = 'cancelled'; g.end = ts; }
      run.status = 'cancelled'; run.endedAt = ts; run.answerMsgId = ev.answer_msg_id || null;
      if (ev.partial && ev.partial.length > run.answer.length) run.answer = ev.partial;
      closeRunning(run, ts);
      break;
    case 'run.blocked':
      run.status = 'blocked'; run.endedAt = ts; run.blocked = { reply: ev.reply || '', category: ev.category || '' };
      break;
    case 'error':
      run.status = 'error'; run.endedAt = ts;
      run.error = { code: ev.code || 'ERROR', message: ev.message || '', retryable: !!ev.retryable };
      closeRunning(run, ts);
      break;
    default: break;
  }
  return run;
}

/** A run that ended leaves no step spinning and no approval waiting. */
function closeRunning(run, ts) {
  for (const s of Object.values(run.steps)) if (s.status === 'running') { s.status = 'stopped'; s.duration = ts - s.start; }
  for (const a of Object.values(run.approvals)) if (a.status === 'pending') a.status = 'expired';
}

/** The next-step box from wrap_up's result: its last line is `[next_step] {"recap","ask","actions"}` (harness
 *  tools/claude.rs). Lengths are held to the harness's limits again, since a saved run may come from anywhere. */
export function nextStepFrom(text) {
  const m = /(?:^|\n)\[next_step\] (\{[^\n]*\})/.exec(String(text || ''));   // one line: the JSON holds no raw newline
  if (!m) return null;
  try { return cleanNextStep(JSON.parse(m[1])); } catch { return null; }
}

function cleanNextStep(o) {
  if (!o || typeof o !== 'object') return null;
  const s = (v, n) => String(v ?? '').replace(/\s+/g, ' ').trim().slice(0, n);
  const recap = s(o.recap, 320), ask = s(o.ask, 110);
  if (!recap) return null;
  const actions = ask ? (Array.isArray(o.actions) ? o.actions : []).map((a) => s(a && typeof a === 'object' ? a.label : a, 24)).filter(Boolean).slice(0, 2) : [];
  return { recap, ask, actions };
}

export function parsePlan(text) {
  // only the list lines (numbered or bulleted), not the sentences around them
  const lines = text.split('\n').map((l) => l.trim()).filter(Boolean);
  // numbered steps when there are any (the plan asks for 3-5 of them); bullets otherwise (file lists stay out)
  const num = lines.filter((l) => /^\d+[.)]\s+/.test(l));
  const items = num.length ? num : lines.filter((l) => /^[-*•]\s+/.test(l));
  return (items.length ? items : lines).map((l, i) => ({ n: i + 1, text: l.replace(/^(\d+[.)]|[-*•])\s*/, '') }));
}

export function runFromEvents(events, init) {
  const r = newRun(init);
  for (const ev of events || []) reduce(r, ev);
  return r;
}

export const isLive = (run) => run.status === 'running';

/** The step that is running now, if any (last started). */
export function currentStep(run) {
  const running = run.items.filter((i) => i.type === 'step').map((i) => run.steps[i.key]).filter((s) => s && s.status === 'running');
  return running[running.length - 1] || null;
}

export function pendingApproval(run) {
  return Object.values(run.approvals).find((a) => a.status === 'pending') || null;
}

/** LOG-01-327: every approval still waiting, in arrival order (the card shows "1 of N"). */
export function pendingApprovals(run) {
  return Object.values(run.approvals).filter((a) => a.status === 'pending');
}
