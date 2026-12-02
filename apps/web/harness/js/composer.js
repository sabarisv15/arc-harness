// The message box (Perplexity-style): auto-growing text, file attachments (picker, paste, drag and drop) with upload
// progress, the mode switch (Quick / Think / Deep as one segmented control), the working folder (desktop app), the Web
// toggle (internet for the agent, per message), and Send / Stop.
import { el, iconBtn, fileTile, fmtBytes, menu, closeMenu, store, toast, attCard } from './util.js';
import { icon } from './icons.js';
import { upload, api } from './api.js';
import { desktop, folders, folderName, pickFolder } from './desktop.js';

export const MODES = {
  quick: { label: 'Quick', icon: 'zap', hint: 'Fast answer. No plan, no thinking.' },
  think: { label: 'Think', icon: 'brain', hint: 'Thinks and plans, uses tools. Best for most tasks.' },
  deep: { label: 'Deep', icon: 'telescope', hint: 'Most effort, for hard or long tasks. Slower.' },
};
// 2026-11-25 owner: "agent ku bathila models and efforts vei" -> the Agent badge became a model + effort picker (Claude
// desktop / claude.ai: the model menu beside Send, with its effort levels). The values sent stay the old mode names
// (bridge EFFORT: quick / think / deep / max -> the harness's light / standard / high / ultra), so old chats still load.
// 2026-11-28 parity (Claude Help "Choosing a model and effort", ha-8664678.txt:9-20): five levels Low / Medium / High /
// Extra high / Max, with the recommended one marked "Default". 'xhigh' goes to the harness's xhigh profile.
export const EFFORTS = [
  ['quick', 'Low', 'Quick replies, light thinking'],
  ['think', 'Medium', 'Balanced, best for most work'],
  ['deep', 'High', 'Thinks longer and checks its work'],
  ['xhigh', 'Extra high', 'Even longer thinking for hard problems'],
  ['max', 'Max', 'Deepest thinking, for the hardest tasks'],
];
export const DEFAULT_EFFORT = 'think';
// 2026-11-26 owner: "official logo download pannu" -> the makers' own marks from lobe-icons
// (@lobehub/icons-static-svg 1.106.0, MIT, (c) 2023 LobeHub; licence in apps/web/vendor/lobe-icons-LICENSE.txt):
// claude-color, qwen-color, deepseek-color, path data copied as published. Logos are their makers' trademarks, shown only
// to name the model in use.
const SVG_NS = 'http://www.w3.org/2000/svg';
const LOGOS = {
  Anthropic: [['path', { fill: '#D97757', d: 'M4.709 15.955l4.72-2.647.08-.23-.08-.128H9.2l-.79-.048-2.698-.073-2.339-.097-2.266-.122-.571-.121L0 11.784l.055-.352.48-.321.686.06 1.52.103 2.278.158 1.652.097 2.449.255h.389l.055-.157-.134-.098-.103-.097-2.358-1.596-2.552-1.688-1.336-.972-.724-.491-.364-.462-.158-1.008.656-.722.881.06.225.061.893.686 1.908 1.476 2.491 1.833.365.304.145-.103.019-.073-.164-.274-1.355-2.446-1.446-2.49-.644-1.032-.17-.619a2.97 2.97 0 01-.104-.729L6.283.134 6.696 0l.996.134.42.364.62 1.414 1.002 2.229 1.555 3.03.456.898.243.832.091.255h.158V9.01l.128-1.706.237-2.095.23-2.695.08-.76.376-.91.747-.492.584.28.48.685-.067.444-.286 1.851-.559 2.903-.364 1.942h.212l.243-.242.985-1.306 1.652-2.064.73-.82.85-.904.547-.431h1.033l.76 1.129-.34 1.166-1.064 1.347-.881 1.142-1.264 1.7-.79 1.36.073.11.188-.02 2.856-.606 1.543-.28 1.841-.315.833.388.091.395-.328.807-1.969.486-2.309.462-3.439.813-.042.03.049.061 1.549.146.662.036h1.622l3.02.225.79.522.474.638-.079.485-1.215.62-1.64-.389-3.829-.91-1.312-.329h-.182v.11l1.093 1.068 2.006 1.81 2.509 2.33.127.578-.322.455-.34-.049-2.205-1.657-.851-.747-1.926-1.62h-.128v.17l.444.649 2.345 3.521.122 1.08-.17.353-.608.213-.668-.122-1.374-1.925-1.415-2.167-1.143-1.943-.14.08-.674 7.254-.316.37-.729.28-.607-.461-.322-.747.322-1.476.389-1.924.315-1.53.286-1.9.17-.632-.012-.042-.14.018-1.434 1.967-2.18 2.945-1.726 1.845-.414.164-.717-.37.067-.662.401-.589 2.388-3.036 1.44-1.882.93-1.086-.006-.158h-.055L4.132 18.56l-1.13.146-.487-.456.061-.746.231-.243 1.908-1.312-.006.006z' }]],
  Qwen: [['path', { fill: '#082dff', d: 'M19.713 2.825h-5.907c0-.251-.066-.503-.196-.728L12.819.728A1.46 1.46 0 0 0 11.559 0h-1.58c-.52 0-1 .275-1.26.728l-2.42 4.19a1.45 1.45 0 0 0 0 1.453l.791 1.37c.26.448.74.727 1.26.727h11.36c.52 0 1-.275 1.26-.728l.79-1.37a1.45 1.45 0 0 0 0-1.451l-.79-1.37a1.46 1.46 0 0 0-1.26-.728zM.195 9.905l2.951 5.115a1.46 1.46 0 0 0-.531.531l-.791 1.37a1.45 1.45 0 0 0 0 1.452l.79 1.37c.26.448.74.727 1.26.727h4.84c.52 0 1-.275 1.26-.728l.79-1.37a1.45 1.45 0 0 0 0-1.451L5.086 7.083a1.46 1.46 0 0 0-1.26-.728h-1.58c-.52 0-1 .276-1.26.728l-.79 1.37a1.45 1.45 0 0 0 0 1.452m15.888 13.367 2.951-5.115c.217.125.469.196.728.196h1.582c.52 0 1-.275 1.26-.728l.79-1.37a1.45 1.45 0 0 0 0-1.451l-2.42-4.191a1.46 1.46 0 0 0-1.259-.728h-1.582c-.52 0-1 .276-1.259.728l-5.678 9.838a1.45 1.45 0 0 0 0 1.452l.79 1.37c.26.448.74.727 1.26.727h1.582c.52 0 1-.275 1.26-.728z' }]],
  DeepSeek: [['path', { fill: '#4D6BFE', d: 'M23.748 4.482c-.254-.124-.364.113-.512.234-.051.039-.094.09-.137.136-.372.397-.806.657-1.373.626-.829-.046-1.537.214-2.163.848-.133-.782-.575-1.248-1.247-1.548-.352-.156-.708-.311-.955-.65-.172-.241-.219-.51-.305-.774-.055-.16-.11-.323-.293-.35-.2-.031-.278.136-.356.276-.313.572-.434 1.202-.422 1.84.027 1.436.633 2.58 1.838 3.393.137.093.172.187.129.323-.082.28-.18.552-.266.833-.055.179-.137.217-.329.14a5.526 5.526 0 01-1.736-1.18c-.857-.828-1.631-1.742-2.597-2.458a11.365 11.365 0 00-.689-.471c-.985-.957.13-1.743.388-1.836.27-.098.093-.432-.779-.428-.872.004-1.67.295-2.687.684a3.055 3.055 0 01-.465.137 9.597 9.597 0 00-2.883-.102c-1.885.21-3.39 1.102-4.497 2.623C.082 8.606-.231 10.684.152 12.85c.403 2.284 1.569 4.175 3.36 5.653 1.858 1.533 3.997 2.284 6.438 2.14 1.482-.085 3.133-.284 4.994-1.86.47.234.962.327 1.78.397.63.059 1.236-.03 1.705-.128.735-.156.684-.837.419-.961-2.155-1.004-1.682-.595-2.113-.926 1.096-1.296 2.746-2.642 3.392-7.003.05-.347.007-.565 0-.845-.004-.17.035-.237.23-.256a4.173 4.173 0 001.545-.475c1.396-.763 1.96-2.015 2.093-3.517.02-.23-.004-.467-.247-.588zM11.581 18c-2.089-1.642-3.102-2.183-3.52-2.16-.392.024-.321.471-.235.763.09.288.207.486.371.739.114.167.192.416-.113.603-.673.416-1.842-.14-1.897-.167-1.361-.802-2.5-1.86-3.301-3.307-.774-1.393-1.224-2.887-1.298-4.482-.02-.386.093-.522.477-.592a4.696 4.696 0 011.529-.039c2.132.312 3.946 1.265 5.468 2.774.868.86 1.525 1.887 2.202 2.891.72 1.066 1.494 2.082 2.48 2.914.348.292.625.514.891.677-.802.09-2.14.11-3.054-.614zm1-6.44a.306.306 0 01.415-.287.302.302 0 01.2.288.306.306 0 01-.31.307.303.303 0 01-.304-.308zm3.11 1.596c-.2.081-.399.151-.59.16a1.245 1.245 0 01-.798-.254c-.274-.23-.47-.358-.552-.758a1.73 1.73 0 01.016-.588c.07-.327-.008-.537-.239-.727-.187-.156-.426-.199-.688-.199a.559.559 0 01-.254-.078c-.11-.054-.2-.19-.114-.358.028-.054.16-.186.192-.21.356-.202.767-.136 1.146.016.352.144.618.408 1.001.782.391.451.462.576.685.914.176.265.336.537.445.848.067.195-.019.354-.25.452z' }]],
};
export function makerLogo(maker, size = 16) {
  const s = document.createElementNS(SVG_NS, 'svg');
  s.setAttribute('viewBox', '0 0 24 24'); s.setAttribute('width', String(size)); s.setAttribute('height', String(size));
  s.setAttribute('aria-hidden', 'true'); s.classList.add('mm5-logo');
  const parts = LOGOS[maker];
  if (!parts) {   // a maker we have no mark for: a neutral chip
    const c = document.createElementNS(SVG_NS, 'circle'); c.setAttribute('cx', '12'); c.setAttribute('cy', '12'); c.setAttribute('r', '8');
    c.setAttribute('fill', 'none'); c.setAttribute('stroke', 'currentColor'); c.setAttribute('stroke-width', '2'); s.appendChild(c);
    return s;
  }
  for (const [tag, attrs] of parts) { const n = document.createElementNS(SVG_NS, tag); for (const [k, v] of Object.entries(attrs)) n.setAttribute(k, v); s.appendChild(n); }
  return s;
}
// the level glyph in the card's header: a 3x3 dot grid, more dots lit at higher effort (1, 3, 5, 9)
function levelGlyph() {
  const s = document.createElementNS(SVG_NS, 'svg');
  s.setAttribute('viewBox', '0 0 18 18'); s.setAttribute('width', '18'); s.setAttribute('height', '18'); s.setAttribute('aria-hidden', 'true');
  s.classList.add('mm5-glyph');
  for (let k = 0; k < 9; k++) {
    const c = document.createElementNS(SVG_NS, 'circle');
    c.setAttribute('cx', String(4 + (k % 3) * 5)); c.setAttribute('cy', String(4 + Math.floor(k / 3) * 5)); c.setAttribute('r', '1.6');
    c.style.setProperty('--i', String([4, 1, 5, 3, 0, 2, 7, 8, 6][k]));
    s.appendChild(c);
  }
  return s;
}
// Mode presets (Perplexity Effort Mode: Light / Standard / High / Ultra + Custom): [key, label, hint, model id, effort]
// [key, label, hint, model id, effort, what it does, cost/speed line]
export const PRESETS = [
  ['light', 'Light', 'Fast, short answers', 'claude-haiku-5-5', 'quick', 'Quick answers to simple questions.', 'Fastest, least usage'],
  ['standard', 'Standard', 'Balanced for everyday work', 'claude-sonnet-5-5', 'think', 'Good answers for everyday work.', 'Balanced speed and usage'],
  ['high', 'High', 'Thinks longer and checks its work', 'claude-sonnet-5-5', 'deep', 'Deeper thinking for hard problems.', 'Slower, more usage'],
  ['ultra', 'Ultra', 'Most capable, deepest thinking', 'claude-opus-5-5', 'max', 'Strongest model, longest thinking.', 'Slowest, most usage'],
];
// audit B9: before the harness lists its models the chip shows a blank placeholder, not the word "Model"
const shortName = (m) => (m ? m.label.replace(/^Claude\s+/, '') : '');
// the rows the harness listed, for labels elsewhere (an answer names the model and effort it ran with)
const MODEL_ROWS = new Map();
export const modelLabel = (id) => (MODEL_ROWS.get(id) || {}).label || id || '';
export const effortLabel = (mode) => (EFFORTS.find((e) => e[0] === mode) || [null, ''])[1];
// 2026-11-28 parity (Claude Help "Uploading files", ha-8241126.txt:3-33): 30 MB per file in chat, and ODT / RTF / EPUB /
// HTML documents too (the harness ingests them since the same pass)
const MAX_FILES = 20, MAX_MB = 30;
const ACCEPT = '.pdf,.png,.jpg,.jpeg,.webp,.gif,.docx,.pptx,.xlsx,.odt,.rtf,.epub,.html,.htm,.txt,.md,.csv,.json,.jsonl,.py,.js,.ts,.jsx,.tsx,.mmd,image/*,application/pdf';

export class Composer {
  constructor({ onSubmit, onStop, onFolder, signal }) {
    this.onSubmit = onSubmit; this.onStop = onStop; this.onFolder = onFolder || (() => {});
    this.signal = signal;
    this.folder = null; this.folderLocked = false;
    this.mode = EFFORTS.some((e) => e[0] === store.get('effortMode')) ? store.get('effortMode') : 'think';
    this.models = []; this.defaultModel = '';
    this.model = store.get('model', '');           // the last model picked; a chat opened later shows its own
    // 2026-11-28 owner: the Web switch comes back (Claude: web search on/off in the message box, ha-10684626:17-23;
    // CLAUDE.md "the cloud only while the user has Web on"). Default on, remembered.
    this.web = store.get('web', true) !== false;
    // 2026-11-29: Web is switched in Settings > Capabilities (dialogs.js sends arcnave:web); the box follows at once
    window.addEventListener('arcnave:web', (e) => { this.setWeb(!!(e.detail && e.detail.on)); }, { signal });
    // extended thinking on/off (ha-8664678:27-34), remembered like Claude's toggle
    this.thinking = store.get('thinking', true) !== false;
    // per-chat switches from the + menu, reset for each new chat (Claude: memory off and research are chosen before
    // the first message, ha-11817273:44-61, ha-11088861)
    this.chatOpts = { research: false, memory: true };
    // 2026-11-29 owner: "ask permission vendam, default auto la irukatum". No permission chip in the box; every message
    // runs in auto mode, which the harness runs like Claude Code's: a second model call reviews each risky action and
    // blocks the ones beyond the request; ask rules, sending and critical deletes still ask (harness automode.rs,
    // permission-modes.md:327-356, 576-600). Claude Code also starts sessions in auto by default (:11).
    this.perm = 'auto';
    this.tools = { computer: null, browser: '' };
    this.mcpOff = new Set();
    this.atts = [];
    this.busy = false;

    this.el = el('form', 'composer');
    this.el.setAttribute('aria-label', 'Message');
    this.card = el('div', 'composer-card');
    this.attRow = el('div', 'c-atts'); this.attRow.hidden = true;
    this.input = el('textarea', 'c-input');
    this.input.rows = 1;
    this.input.id = 'composer-input';
    this.input.setAttribute('aria-label', 'Message Arcnave');
    this.input.setAttribute('enterkeyhint', 'send');
    this.input.spellcheck = true;

    const bar = el('div', 'c-bar');
    const left = el('div', 'c-left');
    // Perplexity: two top modes [Search | Computer] and an effort chip for Computer. Arcnave: [Quick | Agent], and the
    // effort chip (Think / Deep) on the right while Agent is on. The modes sent to the harness stay quick / think / deep.
    this.modeSeg = el('div', 'c-seg');
    this.modeSeg.setAttribute('role', 'radiogroup'); this.modeSeg.setAttribute('aria-label', 'Mode');
    this.modeBtns = {};
    for (const [k, ic, label, tip] of [['quick', 'zap', 'Quick', 'Quick · a fast answer, no plan, no tools'],
      ['agent', 'agent', 'Agent', 'Agent · plans, uses tools and works on your files']]) {
      const b = el('button', 'c-seg-btn'); b.type = 'button';
      b.setAttribute('role', 'radio');
      b.dataset.tip = tip;
      b.append(icon(ic, { size: 16 }), el('span', 'c-seg-label', label));
      b.addEventListener('click', () => { this.setMode(k === 'quick' ? 'quick' : store.get('effort', 'think')); this.focus(); });
      b.addEventListener('keydown', (e) => {
        if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') return;
        e.preventDefault(); this.setMode(this.mode === 'quick' ? store.get('effort', 'think') : 'quick'); this.modeBtns[this.kind()].focus();
      });
      this.modeBtns[k] = b;
      this.modeSeg.appendChild(b);
    }
    this.effortBtn = el('button', 'c-effort'); this.effortBtn.type = 'button';
    // 2026-11-29 audit U7: the picker it opens is role=dialog, and aria-haspopup must name the popup's role (WAI-ARIA 1.2
    // aria-haspopup; APG Dialog pattern)
    this.effortBtn.setAttribute('aria-haspopup', 'dialog');
    // one chip beside Send (Claude desktop: the model picker): the model and its effort, one panel for both
    this.effortBtn.classList.add('c-model');
    this.effortBtn.addEventListener('click', (e) => { e.preventDefault(); this.togglePicker(); });
    if (false) this.effortBtn.addEventListener('click', () => menu(this.effortBtn, [
      { label: 'Quick', hint: MODES.quick.hint, icon: 'zap', checked: this.mode === 'quick', onClick: () => { this.setMode('quick'); this.focus(); } },
      { label: 'Agent', hint: 'Plans, uses tools and works on your files.', icon: 'agent', checked: this.mode === 'think', onClick: () => { this.setMode('think'); this.focus(); } },
      { label: 'Agent · Deep', hint: MODES.deep.hint, icon: 'telescope', checked: this.mode === 'deep', onClick: () => { this.setMode('deep'); this.focus(); } },
    ], { align: 'end', cls: 'menu-modes' }));
    // the working folder sits in a tray under the box on the new-chat page (Perplexity: "Work in a project")
    this.folderBtn = el('button', 'c-folder'); this.folderBtn.type = 'button';
    this.folderBtn.addEventListener('click', () => this.openFolders());
    this.tray = el('div', 'c-tray');
    this.tray.appendChild(this.folderBtn);
    this.attachBtn = iconBtn('plus', 'Add files', { size: 20, cls: 'ib c-tool' });
    // in a chat the folder shows as a grey pill in the box (Perplexity: the project pill next to Computer)
    this.folderPill = el('span', 'c-folder-pill'); this.folderPill.hidden = true;
    this.modeSeg.hidden = true;
    // chips for this message's switches (Research, memory off, computer use, the browser): each has an ×
    this.chips = el('div', 'c-chips');
    left.append(this.attachBtn, this.modeSeg, this.folderPill, this.chips);

    const right = el('div', 'c-right');
    this.hint = el('span', 'c-hint');
    // 2026-11-29 owner: "web + ku keela sub menu kondu poiru": Web is a row with a sub-menu in the + menu (togglePlus),
    // and a "Web off" chip in the box while it is off
    this.file = el('input'); this.file.type = 'file'; this.file.multiple = true; this.file.accept = ACCEPT; this.file.hidden = true;
    this.attachBtn.addEventListener('click', () => this.togglePlus());
    this.file.addEventListener('change', () => { this.addFiles([...this.file.files]); this.file.value = ''; });
    this.send = el('button', 'c-send'); this.send.type = 'submit';
    this.send.setAttribute('aria-label', 'Send'); this.send.dataset.tip = 'Send (Enter)';
    this.send.appendChild(icon('arrowUp', { size: 18 }));
    this.stop = el('button', 'c-send c-stop'); this.stop.type = 'button';
    this.stop.setAttribute('aria-label', 'Stop'); this.stop.dataset.tip = 'Stop (Esc)';
    const sq = el('span', 'c-stop-sq'); this.stop.appendChild(sq);
    this.stop.hidden = true;
    this.stop.addEventListener('click', () => this.onStop());
    // 2026-11-29 evening owner ("microphone click pana voice mode ku poguthu, thapa wire airuku"; then "Mic = dictation,
    // voice mode remove"): the microphone beside Send dictates again, as Claude desktop's does: speak, click again, and
    // the words land in the message box (local Whisper through /api/transcribe; nothing leaves the computer). Voice mode
    // is gone from the box.
    this.micBtn = iconBtn('mic', 'Dictate', { size: 18, cls: 'ib c-tool c-mic' });
    this.micBtn.dataset.tip = 'Dictate (speak, then click again)';
    this.micBtn.addEventListener('click', () => this.toggleDictation());
    right.append(this.hint, this.micBtn, this.file, this.send, this.stop);
    bar.append(left, right);

    // the + list opens inside the box, under the controls (Perplexity), and the + turns into ×
    this.plusList = el('div', 'c-plus'); this.plusList.hidden = true; this.plusList.setAttribute('role', 'menu');
    this.card.append(this.attRow, this.input, bar, this.plusList);
    // ARCNAVE Claude layout (measured on claude.ai 2026-11-07, docs/research/claude-ui-2026-11.md): the project/folder
    // chip and the mode chip sit in a row UNDER the box; in a chat the box is one line and the + moves down there too,
    // with a short note in the middle.
    this.left = left;
    this.right = right;
    this.below = el('div', 'c-below');
    this.belowLeft = el('div', 'c-below-l');
    this.note = el('span', 'c-note', 'Arcnave can make mistakes. Check the cited page.');
    this.belowRight = el('div', 'c-below-r');
    this.belowLeft.append(this.tray);
    // 2026-11-18 (Perplexity in Comet): the mode chip sits inside the box, left of Send, like its model picker
    this.below.append(this.belowLeft, this.note, this.belowRight);
    this.el.append(this.card, this.below);

    this.input.addEventListener('input', () => { this.grow(); this.sync(); if (this.input.value.startsWith('/') || this.slash) this.openSlash(); });
    this.input.addEventListener('blur', () => setTimeout(() => this.closeSlash(), 120));
    // ARCNAVE: tap-to-ask from an interactive picture (js/sandbox.js): the question goes in the box, the user sends it.
    window.addEventListener('arcnave:ask', (e) => {
      if (!this.input.isConnected || this.input.offsetParent === null) return;
      // 2026-11-28 audit: what is typed already stays; the request is added after it (Claude: edit requests are added
      // to the next message, ha-17153992:71)
      const add = String(e.detail || ''), cur = this.input.value.trim();
      this.input.value = cur && !cur.includes(add) ? `${cur}

${add}` : add;
      this.grow(); this.sync(); this.input.focus();
    }, { signal });
    // a click inside an interactive visual sends its question (Claude's sendPrompt, ha-13979539:14); at most one every
    // 4 s and never while an answer is coming in, so a visual cannot flood the chat
    window.addEventListener('arcnave:send', (e) => {
      if (!this.input.isConnected || this.busy || Date.now() - (this.lastAutoSend || 0) < 4000) return;
      // 2026-11-28 audit: only a real click sends (ha-13979539:14 "clicking inside a visual"); a click in the frame gives
      // this page transient activation too (HTML user activation, MDN navigator.userActivation)
      if (navigator.userActivation && !navigator.userActivation.isActive) return;
      if (this.input.value.trim() !== String(e.detail || '').trim()) return;
      this.lastAutoSend = Date.now();
      this.submit();
    }, { signal });
    this.input.addEventListener('keydown', (e) => {
      if (this.slashKey(e)) return;
      if (e.key === 'Enter' && !e.shiftKey && !e.isComposing && e.keyCode !== 229) {
        if (matchMedia('(pointer: coarse)').matches && !e.ctrlKey && !e.metaKey) return;   // phones: Enter = new line
        // while it answers (Claude desktop): Enter sends into the running task, Ctrl+Enter queues it for later
        e.preventDefault(); this.submit({ later: this.busy && (e.ctrlKey || e.metaKey) });
      } else if (e.key === 'Escape' && !e.isComposing && this.busy && !this.input.value) { e.preventDefault(); this.onStop(); }
    });
    this.input.addEventListener('paste', (e) => {
      const dt = e.clipboardData;
      const files = [...(dt && dt.files || [])];
      const plain = dt ? dt.getData('text/plain') : '';
      if (files.length && !plain) { e.preventDefault(); this.addFiles(files); }
    });
    this.el.addEventListener('submit', (e) => { e.preventDefault(); this.submit(); });
    this.card.addEventListener('click', (e) => { if (e.target === this.card || e.target === bar) this.input.focus(); });
    // a light on the box's edge follows the pointer (comet.css .composer-card::after; the spotlight border of Linear's
    // and Vercel's sites, done with a radial gradient at the pointer and a border-only mask)
    this.card.addEventListener('pointermove', (e) => {
      const r = this.card.getBoundingClientRect();
      this.card.style.setProperty('--mx', `${e.clientX - r.left}px`); this.card.style.setProperty('--my', `${e.clientY - r.top}px`);
    });
    this.card.addEventListener('pointerenter', () => this.card.classList.add('is-lit'));
    this.card.addEventListener('pointerleave', () => this.card.classList.remove('is-lit'));
    this.renderMode();
    this.renderWeb();
    this.renderFolder();
    this.renderPerm();
    this.renderChips();
    this.setPlaceholder('landing');
    this.sync();
    this.loadConnectors();
  }

  setPlaceholder(where) {
    this.where = where;
    // ARCNAVE Claude-style wording (owner 2026-11-07): "How can I help you today?" on the home box, "Reply…" in a chat
    this.input.placeholder = where !== 'landing' ? 'Reply…'
      : this.folder ? `How can I help with ${folderName(this.folder)}?` : 'How can I help you today?';
    this.el.classList.toggle('is-followup', where !== 'landing');
    if (this.belowLeft) {
      // 2026-11-29 owner: "AI composer crowded ah iruku, organized ah maathu". In a chat the + , the permission chip and
      // the model chip sat in a row under the box, mixed with the note. Now every control is inside the box, in one row
      // under the text, on the home page and in a chat alike: + , folder and chips on the left; permission, model, web,
      // mic, voice and Send on the right. Under the box only the note stays. Reference: Perplexity's composer as the
      // owner saw it live (comet.css header, 2026-11-18: "a rounded composer with chips inside it and a round dark send
      // button"); Claude's home box has the same text-then-controls order (docs/research/claude-ui-2026-11.md:27-28).
      this.left.prepend(this.attachBtn, this.folderPill);
      this.right.prepend(this.hint);
      // 2026-11-29 owner: "model composer vitu keela kondu poiru": the model + effort chip sits under the box, on the
      // right, on the home page and in a chat (composer-tidy.css)
      this.belowRight.append(this.effortBtn);
      this.grow();
    }
  }

  grow() {
    this.input.style.height = 'auto';
    this.input.style.height = Math.min(this.input.scrollHeight, Math.round(innerHeight * 0.4)) + 'px';
  }

  focus() { this.input.focus({ preventScroll: true }); }

  setText(t) { this.input.value = t; this.grow(); this.sync(); this.focus(); }

  setBusy(b) {
    this.busy = b;
    this.el.classList.toggle('is-busy', b);         // the Agent badge's eyes move while it works
    this.setPlaceholder(this.where);
    if (b && this.where !== 'landing') this.input.placeholder = 'Enter to send, Ctrl+Enter to queue for later';
    this.sync();
  }

  // ARCNAVE-DESKTOP 2026-11-02: an unsent draft (text and files) stays with its chat, as in the Claude apps; main.js
  // takes it when leaving a chat (or the new-chat page) and puts it back on return
  takeDraft() {
    this.dictationGen = (this.dictationGen || 0) + 1;
    if (this.rec) this.stopDictation(); else if (this.recStarting) this.recCancel = true;
    const d = { text: this.input.value, atts: this.atts };
    this.input.value = ''; this.atts = []; this.renderAtts(); this.grow(); this.sync();
    return d;
  }

  putDraft(d) {
    this.input.value = d ? d.text : ''; this.atts = d ? d.atts : [];
    this.renderAtts(); this.grow(); this.sync();
  }

  uploading() { return this.atts.some((a) => a.status === 'uploading'); }

  sync() {
    const hasText = this.input.value.trim().length > 0;
    const ready = this.atts.filter((a) => a.status === 'ready').length;
    // while a run works (Claude desktop): an empty box shows Stop; once there is something to send, Send takes its place
    this.send.hidden = this.busy && !hasText && !ready;
    this.stop.hidden = !this.busy || hasText || ready > 0;
    this.send.disabled = this.uploading() || (!hasText && !ready);
    if (!this.rec && !this.recTranscribing) this.hint.textContent = this.uploading() ? 'Uploading…' : '';
  }

  // every effort runs as the agent (tools on); Low only thinks less
  kind() { return 'agent'; }

  setMode(k) {
    if (!EFFORTS.some((e) => e[0] === k)) return;
    this.mode = k; store.set('effortMode', k);
    this.renderMode();
  }

  /** The picker rows from the harness (GET /api/models). A stored or chat model that is gone falls back to the default. */
  async loadModels() {
    try {
      const d = await api('/api/models');
      this.models = Array.isArray(d.models) ? d.models : [];
      for (const m of this.models) MODEL_ROWS.set(m.id, m);
      // answers drawn before the list came name their model by id: relabel them
      for (const t of document.querySelectorAll('.ai-model[data-id]')) {
        t.textContent = modelLabel(t.dataset.id).replace(/^Claude\s+/, '');
        t.dataset.tip = `${modelLabel(t.dataset.id)} · ${effortLabel(t.dataset.mode)} effort`;
      }
      this.defaultModel = d.default || (this.models[0] && this.models[0].id) || '';
    } catch {
      this.models = [];
      // 2026-11-25: right after a fresh sign-in the first call can fail (seen in testing: the chip stayed "Model" until a
      // reload); try again a few times instead of leaving the picker empty
      this.modelTries = (this.modelTries || 0) + 1;
      if (this.modelTries < 4) setTimeout(() => this.loadModels(), 1500 * this.modelTries);
    }
    if (!this.modelRow(this.model)) this.model = this.defaultModel;
    this.renderMode();
  }

  modelRow(id) { return this.models.find((m) => m.id === id); }

  /** The preset the current model + effort match ('custom' when none). */
  presetKey() {
    const p = PRESETS.find(([, , , id, eff]) => (this.modelRow(id) ? id : this.defaultModel) === this.model && eff === this.mode);
    return p ? p[0] : 'custom';
  }

  applyPreset(k) {
    const p = PRESETS.find((x) => x[0] === k);
    if (!p) return;
    const id = this.modelRow(p[3]) ? p[3] : this.defaultModel;
    const changed = !!id && id !== this.model;
    if (id) { this.model = id; store.set('model', id); }
    if (changed) document.dispatchEvent(new CustomEvent('arcnave:model', { detail: { id } }));
    this.setMode(p[4]);
  }

  /** A chat opened from the list shows the model it last ran on (claude.ai keeps a chat's model). */
  setModel(id, { remember = true } = {}) {
    if (!id || (this.models.length && !this.modelRow(id))) return;
    const changed = id !== this.model;
    this.model = id;
    if (remember) store.set('model', id);
    this.renderMode();
    if (changed) document.dispatchEvent(new CustomEvent('arcnave:model', { detail: { id } }));
  }

  // 2026-11-25 owner: "perp" = match Perplexity's Effort Mode card exactly. Measured on perplexity.ai/computer (the live
  // card, 1400 px viewport): 270 px card, 4 px inset, 12 px radius, layered hairline shadow; header 14/500 level name with
  // a 3x3 dot glyph, model 12 px on the right; a 26 px slider whose fill starts as a 24 px circle and carries a dot field;
  // an 18 px white thumb; stop dots shown on hover; 12 px description, usage line that folds away (grid rows 0fr/1fr,
  // 200 ms); a separator and a 36 px "Custom" row. Custom folds the presets away inside the same card and shows Model and
  // Reasoning rows, each opening a side menu. Open: scale .95 -> 1 + fade, 150 ms cubic-bezier(.16,1,.3,1).
  // Owner, same day: the dot field moves like sea waves (not Perplexity's single pulse), and models show their maker's
  // logo, not a letter. Our own code, words and colours.
  togglePicker() {
    if (this.picker) { this.closePicker(); return; }
    closeMenu();
    const p = el('div', 'menu model-menu mm5'); p.setAttribute('role', 'dialog'); p.setAttribute('aria-label', 'Model and effort');
    this.picker = p;
    const inner = el('div', 'mm5-in');
    // ---- presets (folds away for Custom)
    const presets = el('div', 'mm5-fold mm5-presets');
    const body = el('div', 'mm5-body');
    const head = el('div', 'mm5-head');
    const glyph = levelGlyph();
    const lvlName = el('span', 'mm5-name');
    const topModel = el('span', 'mm5-model');
    head.append(glyph, lvlName, topModel);
    const bar = el('div', 'mm5-bar'); bar.setAttribute('role', 'slider'); bar.tabIndex = 0;
    bar.setAttribute('aria-label', 'Effort'); bar.setAttribute('aria-valuemin', '0'); bar.setAttribute('aria-valuemax', String(PRESETS.length - 1));
    const fill = el('span', 'mm5-fill'), sea = el('span', 'mm5-sea'), canvas = el('canvas', 'mm5-canvas');
    sea.appendChild(canvas); fill.appendChild(sea);
    const thumb = el('span', 'mm5-thumb');
    bar.append(fill);
    const ticks = PRESETS.map((_, j) => { const t = el('span', 'mm5-tick'); t.style.setProperty('--t', String(j / (PRESETS.length - 1))); bar.appendChild(t); return t; });
    bar.appendChild(thumb);
    const text = el('div', 'mm5-text');
    const desc = el('div', 'mm5-desc');
    const useWrap = el('div', 'mm5-usewrap'), use = el('div', 'mm5-use');
    useWrap.appendChild(use);
    text.append(desc, useWrap);
    body.append(head, bar, text);
    presets.appendChild(body);
    // ---- the Custom row (it becomes "Return to presets" while Custom is open)
    const sep = el('div', 'mm5-sep');
    const customRow = el('button', 'mm5-item mm5-custom'); customRow.type = 'button';
    const crBack = icon('chevronLeft', { size: 16 }); crBack.classList.add('mm5-back');
    const crLabel = el('span', 'mm5-item-label', 'Custom');
    const crVal = el('span', 'mm5-item-val');
    const crArrow = icon('chevronRight', { size: 16 }); crArrow.classList.add('mm5-arrow');
    customRow.append(crBack, crLabel, crVal, crArrow);
    // ---- Custom: Model and Reasoning rows, each opens a side menu
    const customs = el('div', 'mm5-fold mm5-customs');
    const cbody = el('div', 'mm5-cbody');
    const subRow = (label, kind) => {
      const b = el('button', 'mm5-item mm5-subrow'); b.type = 'button'; b.dataset.sub = kind; b.setAttribute('aria-haspopup', 'menu');
      const v = el('span', 'mm5-item-val');
      const a = icon('chevronRight', { size: 16 }); a.classList.add('mm5-arrow');
      b.append(el('span', 'mm5-item-label', label), v, a);
      b.addEventListener('click', () => openSub(kind, b));
      b.addEventListener('keydown', (e) => { if (e.key === 'ArrowRight') { e.preventDefault(); e.stopPropagation(); openSub(kind, b, true); } });
      return [b, v];
    };
    const [modelRowBtn, modelVal] = subRow('Model', 'model');
    const [thinkRowBtn, thinkVal] = subRow('Reasoning', 'think');
    // Extended thinking on/off (Claude's model menu, ha-8664678:27-34)
    const thinkSw = el('button', 'mm5-item mm5-switch'); thinkSw.type = 'button'; thinkSw.setAttribute('role', 'switch');
    const swKnob = el('span', 'mm5-sw');
    thinkSw.append(el('span', 'mm5-item-label', 'Extended thinking'), swKnob);
    const swSync = () => { thinkSw.setAttribute('aria-checked', String(this.thinking)); thinkSw.classList.toggle('on', this.thinking); };
    thinkSw.addEventListener('click', () => { this.thinking = !this.thinking; store.set('thinking', this.thinking); swSync(); this.renderMode(); });
    swSync();
    cbody.append(el('div', 'mm5-sep'), modelRowBtn, thinkRowBtn, thinkSw);
    customs.appendChild(cbody);
    inner.append(presets, sep, customRow, customs);
    p.appendChild(inner);

    // ---- side menu (Model list or Reasoning levels)
    let sub = null;
    const closeSub = (focusRow) => {
      if (!sub) return;
      const s = sub; sub = null;
      s.row.setAttribute('aria-expanded', 'false');
      s.el.classList.remove('in'); setTimeout(() => s.el.remove(), 150);
      if (focusRow) s.row.focus({ preventScroll: true });
    };
    const openSub = (kind, row, viaKey) => {
      if (sub && sub.kind === kind) { closeSub(); return; }
      closeSub();
      const m = el('div', 'menu model-menu mm5 mm5-side'); m.setAttribute('role', 'menu');
      m.setAttribute('aria-label', kind === 'model' ? 'Model' : 'Reasoning');
      const list = el('div', 'mm5-in');
      const items = kind === 'model'
        ? this.models.map((mo) => {
          const b = el('button', 'mm5-item mm5-opt'); b.type = 'button'; b.setAttribute('role', 'menuitemradio');
          const on = mo.id === this.model; b.setAttribute('aria-checked', String(on)); b.classList.toggle('on', on);
          const t = el('span', 'mm5-opt-text'); t.append(el('span', 'mm5-opt-label', mo.label), el('span', 'mm5-opt-note', mo.note || mo.maker || ''));
          const c = icon('check', { size: 15 }); c.classList.add('mm5-check');
          b.append(makerLogo(mo.maker, 18), t, c);
          b.addEventListener('click', () => { this.setModel(mo.id); sync(); closeSub(true); });
          return b;
        })
        : EFFORTS.map(([k, label, hint]) => {
          const b = el('button', 'mm5-item mm5-opt'); b.type = 'button'; b.setAttribute('role', 'menuitemradio');
          const on = k === this.mode; b.setAttribute('aria-checked', String(on)); b.classList.toggle('on', on);
          const lab = el('span', 'mm5-opt-label', label);
          if (k === DEFAULT_EFFORT) lab.appendChild(el('span', 'mm5-default', 'Default'));
          const t = el('span', 'mm5-opt-text'); t.append(lab, el('span', 'mm5-opt-note', hint));
          const c = icon('check', { size: 15 }); c.classList.add('mm5-check');
          b.append(t, c);
          b.addEventListener('click', () => { this.setMode(k); sync(); closeSub(true); });
          return b;
        });
      if (!items.length) list.appendChild(el('div', 'mm5-empty', 'No models listed. Restart Arcnave if this stays empty.'));
      list.append(...items);
      m.appendChild(list);
      document.body.appendChild(m);
      // beside the card: right when there is room, else left (the card sits at the right of the message box)
      const pr = p.getBoundingClientRect(), rr = row.getBoundingClientRect(), w = m.offsetWidth, h = m.offsetHeight;
      const right = pr.right + 6 + w <= innerWidth - 8;
      m.classList.add(right ? 'from-left' : 'from-right');
      m.style.left = Math.round(right ? pr.right + 6 : Math.max(8, pr.left - 6 - w)) + 'px';
      m.style.top = Math.round(Math.max(8, Math.min(rr.top - 4, innerHeight - h - 8))) + 'px';
      row.setAttribute('aria-expanded', 'true');
      sub = { kind, row, el: m, items };
      requestAnimationFrame(() => m.classList.add('in'));
      if (viaKey) (items.find((b) => b.classList.contains('on')) || items[0])?.focus({ preventScroll: true });
    };

    // ---- folding Custom in and out: the leaving part's height goes to 0 while the other grows (one card, no page swap)
    let onCustom = false;
    const fold = (node, open, animate) => {
      const to = open ? node.firstElementChild.offsetHeight : 0;
      if (!animate) { node.style.height = open ? 'auto' : '0px'; node.classList.toggle('open', open); return; }
      node.style.height = node.offsetHeight + 'px';
      void node.offsetHeight;
      node.classList.toggle('open', open);
      node.style.height = to + 'px';
      const done = (e) => { if (e.target !== node || e.propertyName !== 'height') return; node.removeEventListener('transitionend', done); if (open) node.style.height = 'auto'; };
      node.addEventListener('transitionend', done);
    };
    const showCustom = (custom, animate = true) => {
      onCustom = custom;
      closeSub();
      p.classList.toggle('on-custom', custom);
      crLabel.textContent = custom ? 'Return to presets' : 'Custom';
      customRow.setAttribute('aria-expanded', String(custom));
      fold(presets, !custom, animate); fold(customs, custom, animate);
    };
    customRow.addEventListener('click', () => { showCustom(!onCustom); (onCustom ? modelRowBtn : bar).focus({ preventScroll: true }); });

    // ---- state -> view
    const sync = () => {
      const k = this.presetKey(), i = PRESETS.findIndex((x) => x[0] === k);
      const m = this.modelRow(this.model), eff = (EFFORTS.find((e) => e[0] === this.mode) || EFFORTS[1]);
      p.classList.toggle('is-custom', i < 0);
      const pos = i < 0 ? 0 : i / (PRESETS.length - 1);
      bar.style.setProperty('--pos', String(pos));
      ticks.forEach((t, j) => { const tp = j / (PRESETS.length - 1); t.classList.toggle('under', i >= 0 && tp < pos); t.classList.toggle('here', i >= 0 && j === i); });
      glyph.dataset.level = String(i < 0 ? 0 : i + 1);
      lvlName.textContent = i < 0 ? 'Custom' : PRESETS[i][1];
      topModel.textContent = '';
      if (m) topModel.append(makerLogo(m.maker, 14), el('span', 'mm5-model-name', m.label));
      desc.textContent = i < 0 ? `${m ? m.label : 'No model'} with ${eff[1].toLowerCase()} reasoning.` : PRESETS[i][5];
      const usage = i < 0 ? 'Move the slider to go back to a preset.' : (PRESETS[i][6] || '');
      if (usage) use.textContent = usage;
      useWrap.classList.toggle('open', !!usage);
      bar.setAttribute('aria-valuenow', String(Math.max(0, i)));
      bar.setAttribute('aria-valuetext', i < 0 ? 'Custom' : `${PRESETS[i][1]}: ${PRESETS[i][5]}`);
      crVal.textContent = !onCustom && i < 0 ? `${shortName(m)} · ${eff[1]}` : '';
      modelVal.textContent = ''; if (m) modelVal.append(makerLogo(m.maker, 14), el('span', '', shortName(m)));
      thinkVal.textContent = eff[1];
      seaLevel = i < 0 ? 0 : i;
    };

    // ---- the sea in the fill: a dot grid (2 px dots, 5 px pitch, 5 rows) whose water line rolls toward the thumb.
    // Two travelling sine waves make the surface (the usual way to draw a water surface: a sum of sines); dots under it are
    // lit, the crest dot is brightest and a little larger. Calm at Light, higher and quicker toward Ultra. One canvas, one
    // requestAnimationFrame loop that stops when the card closes; reduced motion draws one still frame.
    let seaLevel = 0, raf = 0, t0 = performance.now();
    const ctx = canvas.getContext('2d');
    const SEA = [[0.55, 2600], [0.8, 2200], [1.05, 1850], [1.3, 1550]];   // [amplitude in rows, period ms] per level
    let amp = SEA[0][0], per = SEA[0][1];
    const reduced = () => document.documentElement.dataset.motion === 'reduced' || matchMedia('(prefers-reduced-motion: reduce)').matches;
    const draw = (now) => {
      const W = bar.clientWidth, H = 24, dpr = Math.min(2, devicePixelRatio || 1);
      if (canvas.width !== Math.round(W * dpr)) { canvas.width = Math.round(W * dpr); canvas.height = Math.round(H * dpr); canvas.style.width = W + 'px'; canvas.style.height = H + 'px'; }
      // ease the sea toward the level's state instead of jumping
      amp += (SEA[seaLevel][0] - amp) * 0.06; per += (SEA[seaLevel][1] - per) * 0.06;
      const t = (now - t0) / per;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, W, H);
      ctx.fillStyle = '#fff';
      for (let x = 3; x < W; x += 5) {
        const s = 2 + amp * Math.sin(2 * Math.PI * (x / 70 - t)) + amp * 0.35 * Math.sin(2 * Math.PI * (x / 31 - t * 1.7) + 1.3);
        for (let r = 0; r < 5; r++) {
          const d = s - r, crest = Math.exp(-(d * d) / 0.22);
          const a = 0.1 + 0.32 * Math.min(1, Math.max(0, d + 0.5)) + 0.58 * crest;
          ctx.globalAlpha = Math.min(1, a);
          ctx.beginPath(); ctx.arc(x, 22 - r * 5, 1 + 0.3 * crest, 0, Math.PI * 2); ctx.fill();
        }
      }
      ctx.globalAlpha = 1;
      if (this.picker === p && !reduced()) raf = requestAnimationFrame(draw);
    };

    // ---- slider input: a click jumps to the nearest level (animated); a drag makes the thumb follow the pointer and
    // picks the level under it; release settles on that level (WAI-ARIA APG slider)
    const frac = (x) => { const r = bar.getBoundingClientRect(); return Math.max(0, Math.min(1, (x - r.left - 13) / Math.max(1, r.width - 26))); };
    const pick = (f) => {
      const n = Math.round(f * (PRESETS.length - 1));
      if (PRESETS[n][0] !== this.presetKey()) { this.applyPreset(PRESETS[n][0]); sync(); }
    };
    let dragging = false, startX = 0;
    bar.addEventListener('pointerdown', (e) => {
      e.preventDefault(); bar.setPointerCapture(e.pointerId); bar.focus({ preventScroll: true });
      dragging = false; startX = e.clientX; pick(frac(e.clientX));
    });
    bar.addEventListener('pointermove', (e) => {
      if (!bar.hasPointerCapture(e.pointerId)) return;
      if (!dragging && Math.abs(e.clientX - startX) < 3) return;
      if (!dragging) { dragging = true; bar.classList.add('drag'); }
      const f = frac(e.clientX);
      pick(f);
      bar.style.setProperty('--pos', String(f));
    });
    const up = (e) => {
      if (bar.hasPointerCapture(e.pointerId)) bar.releasePointerCapture(e.pointerId);
      if (dragging) { dragging = false; bar.classList.remove('drag'); sync(); }
    };
    bar.addEventListener('pointerup', up); bar.addEventListener('pointercancel', up);
    bar.addEventListener('keydown', (e) => {
      const i = Math.max(0, PRESETS.findIndex((x) => x[0] === this.presetKey()));
      const n = e.key === 'ArrowRight' || e.key === 'ArrowUp' ? i + 1 : e.key === 'ArrowLeft' || e.key === 'ArrowDown' ? i - 1
        : e.key === 'Home' ? 0 : e.key === 'End' ? PRESETS.length - 1 : null;
      if (n == null) return;
      e.preventDefault(); e.stopPropagation();
      this.applyPreset(PRESETS[Math.max(0, Math.min(PRESETS.length - 1, n))][0]); sync();
    });

    // ---- place and open
    sync();
    document.body.appendChild(p);
    showCustom(this.presetKey() === 'custom', false);
    sync();
    const r = this.effortBtn.getBoundingClientRect(), w = p.offsetWidth, h = p.offsetHeight;
    p.style.left = Math.round(Math.max(8, Math.min(r.right - w, innerWidth - w - 8))) + 'px';
    // above the chip the card is held by its bottom edge, so folding Custom in grows it upward, away from the message box
    if (r.top - 16 >= h || r.top >= innerHeight - r.bottom) { p.style.bottom = Math.round(innerHeight - r.top + 8) + 'px'; p.style.maxHeight = Math.round(r.top - 16) + 'px'; p.style.transformOrigin = 'bottom right'; }
    else { p.style.top = Math.round(r.bottom + 8) + 'px'; p.style.maxHeight = Math.round(innerHeight - r.bottom - 16) + 'px'; p.style.transformOrigin = 'top right'; }
    this.effortBtn.setAttribute('aria-expanded', 'true');
    draw(performance.now());   // size the canvas and paint the first frame now, then the loop runs
    requestAnimationFrame(() => { p.classList.add('in'); (onCustom ? modelRowBtn : bar).focus({ preventScroll: true }); });
    this.pickerStop = () => { cancelAnimationFrame(raf); closeSub(); };
    this.pickerOff = (e) => {
      const inSub = sub && sub.el.contains(e.target);
      if (e.type === 'keydown') {
        if (sub && (inSub || e.key === 'Escape')) {
          const i = sub.items.indexOf(document.activeElement);
          if (e.key === 'Escape' || e.key === 'ArrowLeft') { e.preventDefault(); e.stopPropagation(); closeSub(true); }
          else if (e.key === 'ArrowDown') { e.preventDefault(); sub.items[(i + 1) % sub.items.length]?.focus(); }
          else if (e.key === 'ArrowUp') { e.preventDefault(); sub.items[(i - 1 + sub.items.length) % sub.items.length]?.focus(); }
          return;
        }
        const rows = [...p.querySelectorAll(onCustom ? '.mm5-custom, .mm5-subrow, .mm5-switch' : '.mm5-bar, .mm5-custom')], i = rows.indexOf(document.activeElement);
        if (e.key === 'Escape') { e.preventDefault(); this.closePicker(); this.effortBtn.focus(); }
        else if (e.key === 'ArrowDown' && document.activeElement !== bar) { e.preventDefault(); rows[(i + 1) % rows.length]?.focus(); }
        else if (e.key === 'ArrowUp' && document.activeElement !== bar) { e.preventDefault(); rows[(i - 1 + rows.length) % rows.length]?.focus(); }
        else if (e.key === 'Tab') this.closePicker();
        return;
      }
      if (inSub) return;
      if (sub && p.contains(e.target) && !sub.row.contains(e.target)) closeSub();
      if (!p.contains(e.target) && !this.effortBtn.contains(e.target)) this.closePicker();
    };
    setTimeout(() => { document.addEventListener('pointerdown', this.pickerOff, true); document.addEventListener('keydown', this.pickerOff, true); });
  }

  closePicker() {
    if (!this.picker) return;
    document.removeEventListener('pointerdown', this.pickerOff, true); document.removeEventListener('keydown', this.pickerOff, true);
    if (this.pickerStop) this.pickerStop();
    const p = this.picker; this.picker = null;
    this.effortBtn.setAttribute('aria-expanded', 'false');
    // 2026-11-29 audit U7: closed with the focus inside it (a model chosen, Esc): the focus goes back to the chip that
    // opened it, not to <body> (WAI-ARIA APG Dialog pattern, "When a dialog closes, focus returns" to the invoking element)
    if (p.contains(document.activeElement) || document.activeElement === document.body) this.effortBtn.focus({ preventScroll: true });
    p.classList.remove('in'); p.classList.add('out'); setTimeout(() => p.remove(), 150);
  }

  /** + : Claude's "+" menu in the message box: add files, the folder, Research, skills, templates, connectors, and the
   *  switches that hold for this chat (memory off before the first message, ha-11817273:44-61; computer use,
   *  ha-14128542; the browser, ha-16607400). Each switch that is on shows as a chip in the box. */
  togglePlus(force) {
    if (force === false) { closeMenu(); return; }
    if (!this.plusLoadedAt || Date.now() - this.plusLoadedAt > 30000) { this.plusLoadedAt = Date.now(); this.loadConnectors(); }
    const items = [
      { label: 'Add files or photos', icon: 'paperclip', onClick: () => this.file.click() },
      // 2026-11-29 owner ("ethuku rendu work on folder?"): the folder is picked only from the chip under the box
      '-',
      { label: 'Research', icon: 'telescope', hint: 'Searches many sources, writes a cited report', checked: this.chatOpts.research,
        onClick: () => {
          this.chatOpts.research = !this.chatOpts.research;
          if (this.chatOpts.research && !this.web) { this.web = true; store.set('web', true); this.renderWeb(); }
          this.renderChips(); this.focus();
        } },
      // 2026-11-29 owner ("web on off settings la move panu dropdown la vendam"): no Web row here. Claude: "If you have
      // the new Claude experience, there's no web search toggle. Claude searches the web when it helps", and web search
      // is switched in Settings > Capabilities (ha-10684626:16-18). Web is Settings > Capabilities > Web search.
      // 2026-11-29 owner ("composer la use a skill eduthuru"): no "Use a skill" row; typing / in the box still lists skills
      // 2026-11-29 owner ("output vendam because model ye user prompt la kekrapa generate panum"): no Output row; the
      // model makes a document, deck, sheet or page when the message asks for one (its file skills), as in Claude, where
      // the "+" menu has no output picker and files are made when asked (ha-17153992: templates live in the gallery).
      { label: 'Connectors', icon: 'plug', sub: this.connectorItems() },
      // 2026-11-29 owner ("memory on off en inum dropdown la kaatuthu?"): no Memory row. Memory is Settings > Memory
      // (Claude: "Search and reference chats" / "Generate memory from chat history" are Settings switches,
      // ha-11817273:4-43); a chat with nothing saved is an incognito chat (the ghost on the home page, ha-11817273:82).
      ...(desktop ? ['-',
        { label: 'Use this computer', icon: 'monitor', hint: 'Sees the screen, uses mouse and keys (asks first)', checked: this.computerOn(),
          onClick: () => { this.tools.computer = !this.computerOn(); if (this.tools.computer === this.computerDefault()) this.tools.computer = null; this.renderChips(); this.focus(); } },
        { label: 'Use a browser', icon: 'globe', sub: [
          { label: 'Arcnave browser', hint: 'A browser pane inside the app', radio: true, checked: this.tools.browser === 'pane',   // one of a set: menuitemradio (APG Menu, audit U7)
            onClick: () => { this.tools.browser = this.tools.browser === 'pane' ? '' : 'pane'; this.renderChips(); this.focus(); } },
          { label: 'Your Chrome', hint: 'Through the Arcnave Chrome extension', radio: true, checked: this.tools.browser === 'chrome',
            onClick: () => { this.tools.browser = this.tools.browser === 'chrome' ? '' : 'chrome'; this.renderChips(); this.focus(); } },
          { label: "Don't use a browser", hint: 'For this chat', radio: true, checked: this.browserValue() === '',
            onClick: () => { this.tools.browser = this.browserValue() === '' ? '' : 'off'; this.renderChips(); this.focus(); } },
        ] }] : []),
    ];
    menu(this.attachBtn, items, { cls: 'menu-plus' });
  }

  /** Per-chat connector switches (Claude: connectors can be turned off for one chat from the "+" menu, ha-11176164:64-68). */
  connectorItems() {
    const rows = (this.connectors || []).filter((c) => c.enabled !== false);
    const out = rows.map((c) => ({ label: c.name, icon: 'plug', hint: c.error ? 'Not connected' : `${c.tool_count ?? c.tools ?? 0} tools`,
      checked: !this.mcpOff.has(c.name),
      onClick: () => { if (this.mcpOff.has(c.name)) this.mcpOff.delete(c.name); else this.mcpOff.add(c.name); this.renderChips(); } }));
    if (!out.length) out.push({ label: 'No connectors yet', icon: 'info', onClick: () => { location.hash = '#/connectors'; } });
    out.push('-', { label: 'Manage connectors', icon: 'settings', onClick: () => { location.hash = '#/connectors'; } });
    return out;
  }

  // 2026-11-29 owner: "arcnave ku design system option vendam, atha remove paniru": no design-system menu, chip or
  // default any more; messages send design: '' (the bridge/harness routes stay unused).

  async loadConnectors() {
    try { const d = await api('/api/connectors'); this.connectors = d.servers || []; } catch { this.connectors = []; }
  }

  /** Templates (Claude's template gallery for Docs / Slides / Design, ha-17153992:53-108): the box gets a starting
   *  request that names the skill that makes that kind of file. */
  useTemplate(k) {
    const t = TEMPLATES.find((x) => x[0] === k);
    if (!t) return;
    // 2026-11-28 (owner's screenshot: the box got "/frontend-design Make an HTML slide deck ... <section class=...>"):
    // the box keeps what the user typed; the output is a chip and the placeholder asks the next question
    if (this.basePlaceholder === undefined) this.basePlaceholder = this.input.placeholder;
    this.output = k; this.outputLabel = t[1];
    this.input.placeholder = t[4];
    this.renderChips(); this.focus();
  }

  /** 2026-11-29 owner: no permission chip; messages always ask for auto mode (see the constructor). Kept for main.js,
   *  which calls it when the harness reports a mode change. */
  renderPerm() {}

  renderChips() {
    this.chips.textContent = '';
    const chip = (ic, label, off, tip) => {
      const c = el('span', 'c-chip'); c.dataset.tip = tip || label;
      const x = iconBtn('x', `Turn off ${label}`, { size: 12, cls: 'ib c-chip-x' });
      x.addEventListener('click', () => { off(); this.renderChips(); this.focus(); });
      c.append(icon(ic, { size: 14 }), el('span', '', label), x);
      this.chips.appendChild(c);
    };
    if (this.output) {
      const t = TEMPLATES.find((x) => x[0] === this.output);
      chip(t ? t[2] : 'layoutTemplate', this.outputLabel || 'Output', () => this.clearOutput(), 'The answer is made as this kind of file');
    }
    // Web is a Settings switch now (see togglePlus): the chip only says the box works offline; × opens the switch
    if (!this.web) chip('wifiOff', 'Web off', () => { window.dispatchEvent(new CustomEvent('arcnave:settings', { detail: { section: 'capabilities' } })); }, 'Web is off in Settings: Arcnave works offline. × opens Settings');
    if (this.chatOpts.research) chip('telescope', 'Research', () => { this.chatOpts.research = false; }, 'Research: searches many sources and writes a cited report');
    if (!this.chatOpts.memory) chip('eyeOff', 'Memory off', () => {
      if (this.where === 'landing') this.chatOpts.memory = true; else toast('Memory is set when a chat starts.');
    }, 'Memory is off for this chat: nothing is used or saved');
    if (this.tools.computer === true) chip('monitor', 'Computer', () => { this.tools.computer = null; }, 'Arcnave may use this computer (it asks first)');
    if (this.tools.computer === false && this.computerDefault()) chip('monitor', 'No computer', () => { this.tools.computer = null; }, 'Computer use is off for this chat');
    if (this.tools.browser === 'pane' || this.tools.browser === 'chrome') chip('globe', this.tools.browser === 'chrome' ? 'Chrome' : 'Arcnave browser', () => { this.tools.browser = ''; });
    if (this.tools.browser === 'off') chip('globe', 'No browser', () => { this.tools.browser = ''; }, 'The browser is off for this chat');
    if (this.mcpOff.size) chip('plug', `${this.mcpOff.size} connector${this.mcpOff.size === 1 ? '' : 's'} off`, () => { this.mcpOff.clear(); });
    this.chips.hidden = !this.chips.childElementCount;
  }

  /** A new chat starts with the per-chat switches back at their defaults; an old chat shows what it was started with. */
  resetChatOpts({ memory = true } = {}) {
    this.chatOpts = { research: false, memory };
    this.tools = { computer: null, browser: '' };     // null / '' = what Settings > Capabilities says
    this.mcpOff = new Set();
    this.design = ''; this.designName = '';
    this.clearOutput(false);
    this.renderChips();
  }

  // ---- "/" skills picker (Claude: type "/" in the box to pick a skill, ha-12512180:70; Claude Code slash commands)
  async slashRows() {
    if (!this.skillRows || Date.now() - (this.skillAt || 0) > 60000) {
      try {
        const d = await api('/api/skills');
        this.skillRows = (d.skills || []).filter((x) => x.enabled !== false && x.user_invocable !== false);
        this.skillAt = Date.now();
      } catch { this.skillRows = this.skillRows || []; }
    }
    return this.skillRows;
  }

  async openSlash() {
    const valSnap = this.input.value;
    const m = /^\/([a-z0-9-]*)$/i.exec(valSnap.slice(0, this.input.selectionStart ?? valSnap.length));
    if (!m) { this.closeSlash(); return; }
    const q = m[1].toLowerCase();
    const rows = (await this.slashRows())
      .filter((x) => !q || x.name.toLowerCase().includes(q) || (x.description || '').toLowerCase().includes(q)).slice(0, 8);
    if (this.input.value !== valSnap) return;
    if (!this.slash) {
      this.slash = el('div', 'c-slash'); this.slash.setAttribute('role', 'listbox'); this.slash.setAttribute('aria-label', 'Skills');
      this.card.appendChild(this.slash);
    }
    this.slash.textContent = '';
    this.slashItems = rows;
    this.slashAt = 0;
    if (!rows.length) { this.slash.appendChild(el('div', 'c-slash-empty', q ? `No skill called “${q}”` : 'No skills')); return; }
    rows.forEach((r, i) => {
      const b = el('button', 'c-slash-item' + (i === 0 ? ' on' : '')); b.type = 'button'; b.setAttribute('role', 'option');
      b.append(el('span', 'c-slash-name', '/' + r.name), el('span', 'c-slash-desc', (r.description || '').slice(0, 110)));
      b.addEventListener('pointerdown', (e) => { e.preventDefault(); this.pickSlash(i); });
      this.slash.appendChild(b);
    });
  }

  pickSlash(i) {
    const r = this.slashItems && this.slashItems[i];
    if (!r) return;
    this.input.value = `/${r.name} ` + this.input.value.replace(/^\/[a-z0-9-]*\s*/i, '') + (this.slashRest || '');
    this.slashRest = '';
    this.closeSlash(); this.grow(); this.sync(); this.focus();
  }

  closeSlash() { if (this.slash && this.slashRest && this.input.value === '/') { this.setText(this.slashRest); } this.slashRest = ''; if (this.slash) { this.slash.remove(); this.slash = null; this.slashItems = null; } }

  slashKey(e) {
    if (!this.slash || !this.slashItems || !this.slashItems.length) {
      if (this.slash && e.key === 'Escape') { e.preventDefault(); this.closeSlash(); return true; }
      return false;
    }
    const items = [...this.slash.querySelectorAll('.c-slash-item')];
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      this.slashAt = (this.slashAt + (e.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length;
      items.forEach((b, j) => b.classList.toggle('on', j === this.slashAt));
      return true;
    }
    if (e.key === 'Enter' || e.key === 'Tab') { e.preventDefault(); this.pickSlash(this.slashAt); return true; }
    if (e.key === 'Escape') { e.preventDefault(); this.closeSlash(); return true; }
    return false;
  }

  // ---- dictation: microphone -> 16 kHz mono WAV -> /api/transcribe (local whisper.cpp, nothing leaves the computer)
  async toggleDictation() {
    if (this.rec) { this.stopDictation(); return; }
    if (this.recStarting) { this.recCancel = true; return; }
    this.recStarting = true;
    this.recCancel = false;
    let stream;
    try { stream = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true } }); }
    catch (e) { this.recStarting = false; toast('Could not use the microphone: ' + (e.message || e.name)); return; }
    this.recStarting = false;
    if (this.recCancel) { this.recCancel = false; stream.getTracks().forEach((t) => t.stop()); return; }
    let ac, src, proc;
    try {
      ac = new AudioContext();
      src = ac.createMediaStreamSource(stream);
      proc = ac.createScriptProcessor(4096, 1, 1);
    } catch (e) {
      stream.getTracks().forEach((t) => t.stop());
      if (ac) { try { ac.close(); } catch { /* ignore */ } }
      toast('Could not start audio recording: ' + (e.message || e.name));
      return;
    }
    const chunks = [];
    // 2026-11-28 (owner: "mike enable aagalanu nenaikren"): the button shows the live input level, and the loudest
    // moment is kept, so a take with no speech is not sent to Whisper (Whisper writes "you" for silence)
    const level = { max: 0 };
    proc.onaudioprocess = (ev) => {
      const d = ev.inputBuffer.getChannelData(0);
      chunks.push(new Float32Array(d));
      let e = 0; for (let k = 0; k < d.length; k += 2) e += d[k] * d[k];
      const rms = Math.sqrt(e / (d.length / 2));
      if (rms > level.max) level.max = rms;
      this.micBtn.style.setProperty('--lvl', Math.min(1, rms * 14).toFixed(2));
    };
    src.connect(proc); proc.connect(ac.destination);
    const t0 = Date.now();
    const dev = (stream.getAudioTracks()[0] || {}).label || 'microphone';
    this.dictationGen = (this.dictationGen || 0) + 1;
    this.rec = { stream, ac, proc, src, chunks, rate: ac.sampleRate, level, dev, gen: this.dictationGen,
      timer: setInterval(() => { this.hint.textContent = `Listening… ${Math.round((Date.now() - t0) / 1000)}s`; }, 500) };
    this.hint.textContent = 'Listening…';
    this.hint.title = `Microphone: ${dev}`;
    this.micBtn.classList.add('is-rec'); this.micBtn.setAttribute('aria-pressed', 'true'); this.micBtn.dataset.tip = 'Stop and turn into text';
    this.recLimit = setTimeout(() => this.stopDictation(), 120000);   // two minutes at most per take
  }

  async stopDictation() {
    const r = this.rec; if (!r) return;
    this.rec = null; clearTimeout(this.recLimit); clearInterval(r.timer);
    r.proc.disconnect(); r.src.disconnect(); r.stream.getTracks().forEach((t) => t.stop()); r.ac.close();
    this.micBtn.classList.remove('is-rec'); this.micBtn.setAttribute('aria-pressed', 'false'); this.micBtn.dataset.tip = 'Dictate (speak, then click again)';
    this.micBtn.style.removeProperty('--lvl');
    const wav = toWav16k(r.chunks, r.rate);
    if (wav.byteLength < 16000) { this.hint.textContent = ''; return; }       // under half a second: nothing said
    if (r.level.max < 0.012) {
      this.hint.textContent = '';
      toast(`I could not hear you. The microphone in use is “${r.dev}”: check it is the right one and not muted (Windows Settings > Sound > Input).`, { ms: 7000 });
      return;
    }
    this.recTranscribing = true;
    this.hint.textContent = 'Turning speech into text…';
    this.micBtn.disabled = true;
    try {
      const d = await api('/api/transcribe', { method: 'POST', raw: true, body: wav, headers: { 'Content-Type': 'audio/wav' } });
      if (r.gen !== this.dictationGen) return;
      const text = (d && d.text || '').trim();
      if (text) {
        const v = this.input.value, at = this.input.selectionStart ?? v.length;
        const pre = v.slice(0, at), post = v.slice(at);
        this.input.value = pre + (pre && !/\s$/.test(pre) ? ' ' : '') + text + post;
        this.grow(); this.sync(); this.focus();
      } else toast('No speech was heard.');
    } catch (e) { if (r.gen === this.dictationGen) toast('Dictation failed: ' + e.message); }
    finally { this.recTranscribing = false; this.micBtn.disabled = false; this.hint.textContent = ''; this.sync(); }
  }

  togglePlusOld(force) {
    const open = force ?? this.plusList.hidden;
    this.plusList.hidden = !open;
    this.attachBtn.replaceChildren(icon(open ? 'x' : 'plus', { size: 20 }));
    this.attachBtn.setAttribute('aria-expanded', String(open));
    if (!open) return;
    const row = (ic, label, { checked, hint, onClick } = {}) => {
      const b = el('button', 'c-plus-item'); b.type = 'button'; b.setAttribute('role', 'menuitem');
      b.append(icon(ic, { size: 16 }), el('span', 'c-plus-label', label));
      if (hint) b.appendChild(el('span', 'c-plus-hint', hint));
      if (checked) { const c = icon('check', { size: 16 }); c.classList.add('c-plus-check'); b.appendChild(c); }
      b.addEventListener('click', () => { this.togglePlus(false); onClick(); });
      return b;
    };
    this.plusList.textContent = '';
    for (const [k, m] of Object.entries(MODES)) this.plusList.appendChild(row(m.icon, m.label, { hint: m.hint, checked: k === this.mode, onClick: () => { this.setMode(k); this.focus(); } }));
    this.plusList.appendChild(el('div', 'c-plus-sep'));
    this.plusList.appendChild(row('paperclip', 'Upload files or images', { onClick: () => this.file.click() }));
    this.plusList.appendChild(row('globe', 'Web search', { checked: this.web, hint: this.web ? 'On for this message' : 'Off: works offline',
      onClick: () => { this.web = !this.web; store.set('web', this.web); this.renderWeb(); this.focus(); } }));
    if (desktop && !this.folderLocked) this.plusList.appendChild(row('folder', 'Work in a folder…', { hint: this.folder ? folderName(this.folder) : '', onClick: () => this.openFolders() }));
    const first = this.plusList.querySelector('.c-plus-item');
    if (first) first.focus({ preventScroll: true });
    const off = (e) => {
      if (e.type === 'keydown' && e.key !== 'Escape') return;
      if (e.type === 'pointerdown' && (this.plusList.contains(e.target) || this.attachBtn.contains(e.target))) return;
      document.removeEventListener('pointerdown', off, true); document.removeEventListener('keydown', off, true);
      if (!this.plusList.hidden) { this.togglePlus(false); if (e.type === 'keydown') this.focus(); }
    };
    setTimeout(() => { document.addEventListener('pointerdown', off, true); document.addEventListener('keydown', off, true); });
  }

  renderMode() {
    const kind = this.kind();
    for (const [k, b] of Object.entries(this.modeBtns)) {
      const on = k === kind;
      b.classList.toggle('on', on);
      b.setAttribute('aria-checked', String(on));
      b.tabIndex = on ? 0 : -1;
    }
    this.el.classList.toggle('is-agent', kind === 'agent');
    // the model + effort chip (Claude desktop: "Sonnet 5.5" beside Send)
    const m = this.modelRow(this.model);
    const eff = (EFFORTS.find((e) => e[0] === this.mode) || EFFORTS[1])[1];
    this.effortBtn.hidden = false;
    this.effortBtn.textContent = '';
    // a preset shows its name ("Standard"), a custom choice the model and effort ("Qwen 3.8 Flash · High")
    const pk = m ? this.presetKey() : 'custom', pre = PRESETS.find((x) => x[0] === pk);
    if (pre) this.effortBtn.append(el('span', 'cm-name', pre[1]), el('span', 'cm-effort', shortName(m)), icon('chevronDown', { size: 14 }));
    else this.effortBtn.append(el('span', 'cm-name', shortName(m)), el('span', 'cm-effort', this.thinking ? eff : 'No thinking'), icon('chevronDown', { size: 14 }));
    this.effortBtn.setAttribute('aria-label', `${pre ? pre[1] + ' mode: ' : ''}model ${m ? m.label : 'not chosen'}, effort ${eff}. Change`);
    this.effortBtn.dataset.tip = 'Model and effort';
    if (this.where) this.setPlaceholder(this.where);
  }

  /** Web on/off (the + menu's Web row). Off shows a "Web off" chip in the box, so the offline state stays visible. */
  setWeb(on) {
    this.web = !!on; store.set('web', this.web);
    // Claude: "You must have web search turned on for research to function" (ha-11088861:4)
    if (!this.web && this.chatOpts.research) { this.chatOpts.research = false; toast('Research needs Web, so it is off too.'); }
    this.renderWeb();
  }

  renderWeb() { if (this.chips) this.renderChips(); }

  /** The folder the next new chat works in (desktop app). Locked inside a chat: a chat keeps its folder. */
  setFolder(p, { locked = false } = {}) {
    this.folder = p || null; this.folderLocked = locked;
    this.renderFolder();
    if (this.where) this.setPlaceholder(this.where);
  }

  renderFolder() {
    const b = this.folderBtn;
    b.textContent = '';
    b.hidden = !this.folder && (!desktop || this.folderLocked);
    this.tray.hidden = b.hidden || this.folderLocked;
    this.tray.classList.toggle('has-folder', !!this.folder);
    this.folderPill.hidden = !(this.folderLocked && this.folder);
    this.folderPill.textContent = '';
    if (!this.folderPill.hidden) {
      this.folderPill.append(icon('folderOpen', { size: 15 }), el('span', '', folderName(this.folder)));
      this.folderPill.dataset.tip = this.folder;
    }
    if (b.hidden) return;
    b.disabled = this.folderLocked;
    b.append(icon(this.folder ? 'folderOpen' : 'folder', { size: 16 }),
      el('span', 'c-folder-label', this.folder ? folderName(this.folder) : 'Work in a folder'));
    if (!this.folderLocked) b.appendChild(icon('chevronDown', { size: 14 }));
    b.classList.toggle('on', !!this.folder);
    b.dataset.tip = this.folder || 'Pick a folder on this computer for the agent to work in';
    b.setAttribute('aria-label', this.folder ? `Folder: ${folderName(this.folder)}` : 'Choose a folder');
  }

  openFolders() {
    if (this.folderLocked) return;
    const use = (p) => { this.setFolder(p); this.onFolder(p); this.focus(); };
    const choose = async () => { const f = await pickFolder(); if (f) use(f.path); else this.focus(); };
    if (!folders().length && desktop) { choose(); return; }
    // anchor to whatever is on screen: the tray button is hidden in Quick mode (then the + button)
    const anchor = this.folderBtn.offsetParent ? this.folderBtn : this.attachBtn;
    menu(anchor, [
      ...folders().slice(0, 8).map((f) => ({ label: f.name, hint: f.path, icon: 'folder', radio: true, checked: f.path === this.folder, onClick: () => use(f.path) })),   // menuitemradio (APG Menu, audit U7)
      ...(desktop ? ['-', { label: 'Choose a folder…', icon: 'folderPlus', onClick: choose }] : []),
      ...(this.folder ? [{ label: 'No folder', icon: 'x', onClick: () => use(null) }] : []),
    ], { cls: 'menu-modes' });
  }

  addFiles(files) {
    for (const f of files) {
      if (this.atts.length >= MAX_FILES) { toast(`Up to ${MAX_FILES} files per message.`); break; }
      if (f.size > MAX_MB * 1024 * 1024) { toast(`${f.name} is larger than ${MAX_MB} MB.`); continue; }
      if (!f.size) { toast(`${f.name} is empty.`); continue; }
      const a = { id: Math.random().toString(36).slice(2), file: f, name: f.name, size: f.size, mime: f.type, status: 'uploading', progress: 0, hash: null };
      this.atts.push(a);
      this.start(a);
    }
    this.renderAtts(); this.sync(); this.focus();
  }

  start(a) {
    a.status = 'uploading'; a.progress = 0;
    a.ctrl = new AbortController();
    upload(a.file, (p) => { a.progress = p; this.renderAtt(a); }, { signal: a.ctrl.signal })
      .then((d) => {
        a.ctrl = null;
        if (!this.atts.includes(a)) return;
        a.status = 'ready'; a.hash = d.hash; a.pages = d.pages; this.renderAtt(a); this.sync();
      })
      .catch((e) => {
        a.ctrl = null;
        if (e.name === 'AbortError' || !this.atts.includes(a)) return;
        a.status = 'error'; a.error = e.message;
        // a refused file (password-protected, unsupported) gets no "try again": only a dropped connection or a server
        // error can go better on a second try
        a.retryable = !!e.retryable || e.code === 'NETWORK' || (e.status || 0) >= 500;
        this.renderAtt(a); this.sync();
      });
  }

  renderAtts() {
    this.attRow.hidden = !this.atts.length;
    const ids = new Set(this.atts.map((a) => a.id));
    [...this.attRow.children].forEach((n) => { if (!ids.has(n.dataset.id)) n.remove(); });
    for (const a of this.atts) this.renderAtt(a);
  }

  renderAtt(a) {
    if (!this.atts.includes(a)) return;
    // ARCNAVE: Claude-style square cards (owner 2026-11-01: "attached files konjam modern ah"); an image shows its own
    // thumbnail from the local file, nothing is uploaded for it
    if (!a.thumb && a.file && /^image\//.test(a.mime || '')) a.thumb = URL.createObjectURL(a.file);
    // after the last byte the harness still reads the file (a 300-page book: ~15 s), so 100% must not look stuck
    const reading = a.status === 'uploading' && a.progress >= 0.999;
    const err = a.status === 'error' ? attError(a) : null;
    const sub = reading ? 'Reading the pages…' : a.status === 'uploading' ? `Uploading ${Math.round(a.progress * 100)}%`
      : err ? err.short : '';
    const card = attCard(a, { sub, thumb: a.thumb });
    card.classList.add('c-att');
    card.dataset.id = a.id; card.dataset.status = a.status;
    if (reading) card.classList.add('is-reading');
    if (a.status === 'uploading') { const bar = el('span', 'c-att-bar'); const f = el('span'); f.style.width = Math.round(a.progress * 100) + '%'; bar.appendChild(f); card.appendChild(bar); }
    if (!a.thumb) {
      // 2026-11-28 owner (screenshot of the Claude desktop app's message box: "intha mari irukanum"): a square tile with
      // the file name wrapped over a few lines (a long name keeps its end, "Noti…ce Draft.pdf") and a small type badge
      // at the bottom, no coloured icon. The line under the name is used only for progress or an error.
      card.classList.add('sq');
      const nm = card.querySelector('.att-tname');
      if (nm) nm.textContent = midTrim(a.name || 'File', 64);
      const tsub = card.querySelector('.att-tsub');
      if (tsub && !sub) tsub.remove();
      const ext = (a.name || '').includes('.') ? a.name.split('.').pop() : '';
      const pill = el('span', 'att-pill' + (err ? ' is-err' : ''));
      if (err) pill.appendChild(icon(err.locked ? 'lock' : 'fileWarning', { size: 11 }));
      pill.appendChild(el('span', '', ext && ext.length <= 5 ? ext.toUpperCase() : 'FILE'));
      card.appendChild(pill);
    }
    if (err) {
      // 2026-11-28 owner ("oru neat card ila ... looks like pure beta"): the reason in words under the name, the whole
      // reason on hover, the remove button always shown and never over the text
      card.classList.add('is-error');
      card.title = `${a.name}\n${err.full}`;
      card.setAttribute('role', 'group');
      card.setAttribute('aria-label', `${a.name}: ${err.full}`);
    }
    if (err && a.retryable) {
      const r = iconBtn('refresh', 'Try the upload again', { size: 14, cls: 'ib c-att-x c-att-retry' });
      r.addEventListener('click', () => { this.start(a); this.renderAtt(a); this.sync(); });
      card.appendChild(r);
    }
    const x = iconBtn('x', `Remove ${a.name}`, { size: 14, cls: 'ib c-att-x' });
    x.addEventListener('click', () => {
      if (a.ctrl) a.ctrl.abort();
      if (a.thumb) URL.revokeObjectURL(a.thumb);
      this.atts = this.atts.filter((y) => y !== a); this.renderAtts(); this.sync(); this.focus();
    });
    card.appendChild(x);
    const old = this.attRow.querySelector(`[data-id="${a.id}"]`);
    if (old) old.replaceWith(card); else this.attRow.appendChild(card);
  }

  /** The options a message goes with (the box's switches). Voice mode sends through this too (audit 2026-11-28: it lost
   *  the folder, memory and the other switches). */
  messageOpts(text) {
    return {
      text, mode: this.mode, web: this.web, folder: this.folder,
      thinking: this.thinking, research: this.chatOpts.research, memory: this.chatOpts.memory, permission_mode: this.perm,
      // like Claude, the browser is there without a per-message switch (built-in browser by default, ha-16607400:1-8)
      // and computer use follows the Settings toggle (ha-14128542:58-59); the + menu can change both for the chat
      computer_use: this.computerOn(), browser: this.browserValue(),
      mcp_off: [...this.mcpOff], design: this.design || '', output: this.output || '',
    };
  }
  computerDefault() { return !!desktop && store.get('computerUse', false) === true; }
  computerOn() { return this.tools.computer === null || this.tools.computer === undefined ? this.computerDefault() : !!this.tools.computer && !!desktop; }
  browserValue() {
    const b = this.tools.browser;
    if (b === 'off' || !desktop) return '';
    if (b === 'pane' || b === 'chrome') return b;
    return store.get('browserUse', true) !== false ? 'auto' : '';
  }
  clearOutput(render = true) {
    this.output = ''; this.outputLabel = '';
    if (this.input && this.basePlaceholder !== undefined) this.input.placeholder = this.basePlaceholder;
    if (render) this.renderChips();
  }

  submit({ later = false } = {}) {
    if (this.send.disabled) return;
    const ready = this.atts.filter((a) => a.status === 'ready');
    let text = this.input.value.trim();
    if (!text && ready.length) text = ready.length === 1 ? 'Please look at the attached file.' : 'Please look at the attached files.';
    const ok = this.onSubmit({ ...this.messageOpts(text), later, attachments: ready.map((a) => ({ hash: a.hash, name: a.name, size: a.size, mime: a.mime })) });
    if (ok === false) return;
    for (const a of this.atts) { if (a.ctrl) a.ctrl.abort(); if (a.thumb) URL.revokeObjectURL(a.thumb); }
    this.input.value = ''; this.atts = []; this.renderAtts(); this.grow(); this.sync();
    // Research stays on until its chip is turned off ("Click the indicator again to disable research", ha-11088861:5);
    // an Output applies to the message it was picked for
    this.clearOutput();
  }
}

/** [key, label, icon, hint, placeholder]: Claude's "Output" in the message box (ha-17153992:54-60): picking one is a
 *  starting point shown as a chip; the user's words stay as they are. How each output is made (which skill, which file)
 *  is the harness's per-message note (harness api/manage.rs OUTPUT_NOTES), never text in the box. */
export const TEMPLATES = [
  ['doc', 'Document', 'fileText', 'A Word document', 'What should the document be about?'],
  ['deck', 'Slides', 'presentation', 'Edit any slide, present in the app', 'What is the deck about?'],
  ['slides', 'PowerPoint', 'presentation', 'A .pptx file', 'What is the PowerPoint about?'],
  ['sheet', 'Spreadsheet', 'sheet', 'An Excel workbook', 'What should the spreadsheet do?'],
  ['pdf', 'PDF', 'fileText', 'A PDF file', 'What should the PDF contain?'],
  ['page', 'Web page', 'layoutTemplate', 'One HTML page, opens in Preview', 'What is the page for?'],
  ['dash', 'Dashboard', 'gauge', 'An HTML dashboard from your data', 'What should the dashboard show?'],
  ['diagram', 'Diagram', 'gitBranch', 'A Mermaid diagram', 'What should the diagram show?'],
  ['react', 'React app', 'code', 'A .jsx component, runs in Preview', 'What should the app do?'],
];

/** [mode, label, icon, hint]: Claude Code's permission modes in Cowork's words (ha-13345190:65-89). */
export const PERM_MODES = [
  ['ask', 'Ask permissions', 'shield', 'asks before each action that changes something'],
  ['accept_edits', 'Auto-accept edits', 'pencil', 'edits files in the folder without asking; still asks for commands'],
  ['plan', 'Plan mode', 'listChecks', 'only reads and plans; changes nothing'],
  ['auto', 'Auto', 'zap', 'does not stop to ask; deny rules, deletes outside the folder and sending still ask'],
];

/** Float32 chunks at `rate` Hz -> 16 kHz mono 16-bit PCM WAV (the input whisper.cpp reads). */
export function toWav16k(chunks, rate) {
  let n = 0; for (const c of chunks) n += c.length;
  const all = new Float32Array(n); let o = 0; for (const c of chunks) { all.set(c, o); o += c.length; }
  const ratio = rate / 16000, len = Math.floor(n / ratio);
  const buf = new ArrayBuffer(44 + len * 2), v = new DataView(buf);
  const w = (off, str) => { for (let i = 0; i < str.length; i++) v.setUint8(off + i, str.charCodeAt(i)); };
  w(0, 'RIFF'); v.setUint32(4, 36 + len * 2, true); w(8, 'WAVE'); w(12, 'fmt '); v.setUint32(16, 16, true);
  v.setUint16(20, 1, true); v.setUint16(22, 1, true); v.setUint32(24, 16000, true); v.setUint32(28, 32000, true);
  v.setUint16(32, 2, true); v.setUint16(34, 16, true); w(36, 'data'); v.setUint32(40, len * 2, true);
  for (let i = 0; i < len; i++) {
    // the mean of the source samples in this output sample: a simple low-pass before dropping the rate
    const a = Math.floor(i * ratio), b = Math.min(n, Math.floor((i + 1) * ratio)); let sum = 0;
    for (let j = a; j < b; j++) sum += all[j];
    const x = Math.max(-1, Math.min(1, sum / Math.max(1, b - a)));
    v.setInt16(44 + i * 2, x < 0 ? x * 0x8000 : x * 0x7fff, true);
  }
  return buf;
}

/** What a failed upload card says: a short reason for the card (no file name, it is the line above) and the whole
 *  reason for the hover text. The harness says "<name> is password-protected, so it cannot be read. Upload a copy ..."
 *  (ingest.rs pdf_open_error); the card line showed only the name again, cut off (owner's screenshot 2026-11-28). */
function attError(a) {
  let full = String(a.error || 'Upload failed').trim();
  if (a.name && full.startsWith(a.name)) full = full.slice(a.name.length).trim();
  const locked = /password/i.test(full);
  let short;
  if (locked) short = 'Password-protected';
  else if (/^has no pages/i.test(full)) short = 'Could not be opened';
  else if (a.retryable) short = 'Upload failed';
  else short = full.replace(/^(is|has)\s/i, '').replace(/^./, (c) => c.toUpperCase());
  const whole = a.name && /^(is|has)\s/i.test(full) ? `This file ${full}` : full;
  return { short, full: whole, locked };
}

/** A long name keeps its start and its end ("Section 138 Noti…ce Draft.pdf"), as Claude's attachment tiles show it. */
function midTrim(s, max) {
  if (s.length <= max) return s;
  const tail = Math.min(14, Math.floor(max / 3));
  return s.slice(0, max - tail - 1) + '…' + s.slice(-tail);
}
