// Answer text -> DOM, incrementally. Markdown + KaTeX + ArcNave widgets (shared web/js/markdown.js and vendor/widgets.js),
// plus what the harness UI adds: citation pills [n], code blocks with a language label, copy button and light syntax colour.
// Segments that did not change keep their DOM nodes; widgets are drawn once.
import { splitSegments, streamSafeText, renderTextInto, hasTamil } from '../../js/markdown.js';
import { el, copyText, toast, spinner, menu } from './util.js';
import { icon } from './icons.js';
import { drawSvgPicture } from '../../js/svgpicture.js';   // ARCNAVE: animated picture (```widget:svg)
import { drawSandbox } from '../../js/sandbox.js';         // ARCNAVE: interactive picture (```widget:html), locked iframe
import { drawLab } from '../../js/labpicture.js';         // ARCNAVE: hand-built simulation (```widget:lab), same sandbox
import { upgradeMermaidBlocks, visualTools } from './artifacts2.js';   // 2026-11-28 parity: Mermaid, visual tools

const CITE_RE = /\[(\d{1,2}(?:\s*[,–-]\s*\d{1,2})*)\]/g;

export class AnswerView {
  constructor(root, { onCite } = {}) {
    this.root = root;
    this.segs = [];
    this.onCite = onCite;
    this.sourceNs = new Set(); this.sourceBy = new Map();
  }

  setSources(sources) { this.sourceNs = new Set(sources.map((s) => s.n)); this.sourceBy = new Map(sources.map((s) => [s.n, s])); }

  /** streaming=true: only the safe prefix (no half-typed math, table or widget) is shown. */
  set(text, streaming) {
    // 2026-11-29 owner ("files:none nu varuthu?"): the answer's closing "Files: a.pdf, b.xlsx" line is for the bridge,
    // which turns the named files into download cards (offer_files); on screen it repeated the cards, and "Files: none"
    // was noise. Claude shows file cards, not a file list in the text. The last such line is not drawn.
    text = String(text || '').replace(/(?:^|\n)[ \t]*\**Files\**:[^\n]*\s*$/i, '');
    let segs = splitSegments(text || '', streaming);
    if (streaming) {
      const last = segs[segs.length - 1];
      if (last && last.kind === 'text') {
        const safe = streamSafeText(last.src);
        if (safe) last.src = safe; else segs.pop();
      }
    }
    segs = segs.filter((s) => s.kind !== 'text' || s.src.trim());
    segs.forEach((seg, i) => {
      const key = seg.kind + '|' + (seg.type || '') + '|' + (seg.src || '') + '|' + (streaming && i === segs.length - 1 ? 's' : 'f');
      const old = this.segs[i];
      if (old && old.key === key) return;
      let node;
      if (seg.kind === 'text') {
        node = old && old.kind === 'text' ? old.node : el('div', 'md');
        if (streaming && i === segs.length - 1 && window.marked && window.marked.lexer) this.renderBlocks(node, seg.src);
        else {
          node._blocks = null;
          renderTextInto(node, seg.src);
          this.decorate(node, !(streaming && i === segs.length - 1));
        }
        if (hasTamil(seg.src)) node.lang = 'ta'; else node.removeAttribute('lang');
      } else if (seg.kind === 'widget') {
        node = old && old.kind === 'widget' && old.src === seg.src ? old.node : drawWidget(seg);
      } else {
        node = old && old.kind === 'pending' ? old.node : pendingNode(seg.type);
      }
      if (old) { if (old.node !== node) old.node.replaceWith(node); } else this.root.appendChild(node);
      this.segs[i] = { key, kind: seg.kind, node, src: seg.src };
    });
    while (this.segs.length > segs.length) this.segs.pop().node.remove();
    this.placeDot(streaming);
  }

  /** While an answer streams, re-render only the Markdown blocks that changed (in practice the last one). Vercel AI SDK
   *  cookbook "Markdown chatbot with memoization": split with marked.lexer into top-level blocks and keep the rendered
   *  blocks whose source did not change. Before, the whole answer went through marked + KaTeX on every frame, so long
   *  answers stuttered. When the stream ends, set() renders the whole text once (exact final layout). */
  renderBlocks(node, src) {
    let blocks;
    try { blocks = window.marked.lexer(src).filter((t) => t.type !== 'space').map((t) => t.raw); }
    catch (e) { blocks = null; }
    if (!blocks) { node._blocks = null; renderTextInto(node, src); this.decorate(node, false); return; }
    if (!node._blocks) { node.textContent = ''; node._blocks = []; }
    const cache = node._blocks;
    blocks.forEach((raw, i) => {
      const c = cache[i];
      if (c && c.raw === raw) return;
      const tmp = document.createElement('div');
      renderTextInto(tmp, raw);
      this.decorate(tmp, false);
      const nodes = [...tmp.childNodes];
      if (c) {
        const anchor = c.nodes.find((n) => n.parentNode === node) || null;
        // 2026-11-19 (owner: "answer varapa drag aagra mari iruku"; measured: frames over 50 ms while streaming 18 -> 4
        // with these entrances off): the block being written is replaced on every delta, and each replacement used to
        // restart its entrance (sweep + fade) as a new animated layer. web.dev "Stick to compositor-only properties and
        // manage layer count": a rewritten block takes no new entrance; only a brand-new block plays it, once.
        // 2026-11-20 (owner: the sweep is missed): the sweep now moves by transform/opacity only (comet.css), so a
        // block rewritten while its entrance still plays picks it up from where it is (negative delay via --age)
        // instead of restarting it, and only for the first 1.3 s of the block's life.
        const age = Date.now() - (c.born || 0);
        nodes.forEach((n) => {
          if (n.nodeType === 1 && age < 1300) { n.classList.add('blk-in'); n.style.setProperty('--age', `-${age}ms`); }
          node.insertBefore(n, anchor);
        });
        c.nodes.forEach((n) => n.remove());
        cache[i] = { raw, nodes, born: c.born };
      } else {
        // a block that just started streaming eases in (2026-11-18 owner: Claude's stream has motion); only new
        // blocks, so the block being rewritten on every delta does not flicker
        nodes.forEach((n) => { if (n.nodeType === 1) n.classList.add('blk-in'); node.appendChild(n); });
        cache[i] = { raw, nodes, born: Date.now() };
      }
    });
    while (cache.length > blocks.length) cache.pop().nodes.forEach((n) => n.remove());
  }

  /** The soft "still writing" dot at the end of the text while the answer streams. */
  /** 2026-11-18 evening, owner ("grey dot inume varuthu replies la"): no dot after the streamed text any more; Claude's
   *  and ChatGPT's text ends at the last word, and the live line already says it is working. Removes one left behind. */
  placeDot() {
    if (this.dot) { this.dot.remove(); this.dot = null; }
  }

  decorate(node, final) {
    // citation pills (not inside code or maths)
    const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT, {
      acceptNode: (n) => (n.parentElement.closest('pre, code, .katex, .math-block, .math-inline, a') ? NodeFilter.FILTER_REJECT
        : /\[\d{1,2}\s*[\],–-]/.test(n.nodeValue) ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_SKIP),
    });
    const hits = [];
    while (walker.nextNode()) hits.push(walker.currentNode);
    for (const t of hits) {
      const text = t.nodeValue, frag = document.createDocumentFragment();
      let last = 0, m;
      CITE_RE.lastIndex = 0;
      while ((m = CITE_RE.exec(text))) {
        const nums = expand(m[1]).filter((n) => this.sourceNs.has(n));
        if (!nums.length) continue;
        if (m.index > last) frag.appendChild(document.createTextNode(text.slice(last, m.index)));
        // Perplexity-style pill: the first source's name and printed page, "+N" for the others in the same group
        const n = nums[0], s = this.sourceBy.get(n);
        const b = el('button', 'cite cite-pill'); b.type = 'button'; b.dataset.n = n;
        b.appendChild(icon(s && s.kind === 'upload' ? 'fileText' : 'bookOpen', { size: 11 }));
        b.appendChild(el('span', 'cite-name', s ? shortDoc(s.doc) : String(n)));
        if (s && s.page != null) b.appendChild(el('span', 'cite-page', `p.${s.page}`));
        if (nums.length > 1) b.appendChild(el('span', 'cite-more', `+${nums.length - 1}`));
        b.setAttribute('aria-label', nums.map((x) => { const y = this.sourceBy.get(x); return y ? `Source ${x}: ${y.doc}, page ${y.page}` : `Source ${x}`; }).join('; '));
        b.addEventListener('click', (e) => {
          e.stopPropagation();
          if (nums.length > 1) {
            menu(b, nums.map((x) => {
              const y = this.sourceBy.get(x);
              return {
                label: y ? `${shortDoc(y.doc)}${y.page != null ? ' · p.' + y.page : ''}` : `Source ${x}`,
                hint: y && y.snippet ? y.snippet.slice(0, 60) : '',
                icon: y && y.kind === 'upload' ? 'fileText' : 'bookOpen',
                onClick: () => this.onCite && this.onCite(x, b, 'click'),
              };
            }), { align: 'start' });
          } else {
            this.onCite && this.onCite(n, b, 'click');
          }
        });
        b.addEventListener('pointerenter', (e) => { if (e.pointerType !== 'touch') this.onCite && this.onCite(n, b, 'hover'); });
        frag.appendChild(b);
        last = m.index + m[0].length;
      }
      if (last === 0) continue;
      if (last < text.length) frag.appendChild(document.createTextNode(text.slice(last)));
      t.parentNode.replaceChild(frag, t);
    }
    // code blocks: header with language + copy, light syntax colour once the block is complete
    node.querySelectorAll('pre').forEach((pre) => {
      if (pre.parentElement.classList.contains('code-block')) return;
      const code = pre.querySelector('code');
      const lang = ((code && code.className.match(/language-([\w+-]+)/)) || [])[1] || '';
      const wrap = el('div', 'code-block');
      const head = el('div', 'code-head');
      head.appendChild(el('span', 'code-lang', lang || 'text'));
      const btn = el('button', 'code-copy'); btn.type = 'button';
      btn.append(icon('copy', { size: 14 }), el('span', '', 'Copy'));
      btn.addEventListener('click', async () => {
        if (await copyText(code ? code.textContent : pre.textContent)) {
          btn.lastChild.textContent = 'Copied'; btn.classList.add('ok');
          setTimeout(() => { btn.lastChild.textContent = 'Copy'; btn.classList.remove('ok'); }, 1600);
        } else toast('Could not copy');
      });
      head.appendChild(btn);
      pre.replaceWith(wrap);
      wrap.append(head, pre);
      if (final && code) highlight(code, lang);
    });
    // ```mermaid blocks become diagrams once the block is complete (Claude renders Mermaid, ha-12111783:137)
    if (final) upgradeMermaidBlocks(node);
    // links open outside the app
    node.querySelectorAll('a[href]').forEach((a) => { a.target = '_blank'; a.rel = 'noopener noreferrer'; });
    wrapEmoji(node);
    // 2026-11-29 owner ("chat replies UI inume refine pananum"): the highlighter stroke (look.css) went under whole
    // phrases ("current creates a circular magnetic field") and the page read heavy. NN/g, "How Users Read on the Web"
    // and "Formatting Long-Form Content": highlight a few key words, not phrases or sentences. Bold of up to 4 words
    // keeps the stroke (.kw); longer bold stays plain bold.
    node.querySelectorAll('strong').forEach((b) => {
      const words = (b.textContent || '').trim().split(/\s+/).filter(Boolean).length;
      b.classList.toggle('kw', words > 0 && words <= 4 && (b.textContent || '').length <= 32);
    });
  }
}

/** 2026-11-29 owner ("modern trendy ah maathu, interactive emojis, seikram purinjukra mari"): each emoji in an answer
 *  is its own span (.emo) that pops in once and bounces when hovered or tapped, like the animated emoji of Telegram and
 *  Google's Noto Animated Emoji, done here with CSS on the system emoji so nothing is downloaded (CLAUDE.md: offline).
 *  Not inside code, maths or links. The prompt asks for one emoji per heading or key point (prompts_rw.rs). */
const EMOJI_RE = /\p{Extended_Pictographic}(?:️|‍\p{Extended_Pictographic}️?|[\u{1F3FB}-\u{1F3FF}])*/gu;
function wrapEmoji(node) {
  const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT, {
    acceptNode: (n) => (n.parentElement.closest('pre, code, .katex, .math-block, .math-inline, a, .emo, button') ? NodeFilter.FILTER_REJECT
      : /\p{Extended_Pictographic}/u.test(n.nodeValue) ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_SKIP),
  });
  const hits = [];
  while (walker.nextNode()) hits.push(walker.currentNode);
  for (const t of hits) {
    const text = t.nodeValue, frag = document.createDocumentFragment();
    let last = 0, m;
    EMOJI_RE.lastIndex = 0;
    while ((m = EMOJI_RE.exec(text))) {
      if (/^[©®™‼⁉]$/u.test(m[0])) continue;      // ©, ®, ™, ‼, ⁉ stay text
      if (m.index > last) frag.appendChild(document.createTextNode(text.slice(last, m.index)));
      const s = el('span', 'emo', m[0]);
      s.addEventListener('click', () => { s.classList.remove('is-tap'); void s.offsetWidth; s.classList.add('is-tap'); });
      frag.appendChild(s);
      last = m.index + m[0].length;
    }
    if (last === 0) continue;
    if (last < text.length) frag.appendChild(document.createTextNode(text.slice(last)));
    t.parentNode.replaceChild(frag, t);
  }
}

/** "11th Physics Vol I (EM)" -> "11th Physics Vol I": short enough for an inline pill */
function shortDoc(d) {
  const s = String(d).replace(/\s*\((EM|TM)\)\s*$/, '').replace(/\.(pdf|docx?|pptx?|xlsx?|txt|md|csv)$/i, '');
  return s.length > 22 ? s.slice(0, 21) + '…' : s;
}

function expand(s) {
  const out = [];
  for (const part of s.split(',')) {
    const r = part.split(/[–-]/).map((x) => parseInt(x, 10));
    if (r.length === 2 && r[1] >= r[0] && r[1] - r[0] < 10) { for (let i = r[0]; i <= r[1]; i++) out.push(i); }
    else if (!isNaN(r[0])) out.push(r[0]);
  }
  return [...new Set(out)];
}

function pendingNode(type) {
  const n = el('div', 'widget-pending');
  n.appendChild(spinner(16));
  n.appendChild(el('span', 'shimmer', type === 'graph' ? 'Drawing the graph…' : 'Drawing the picture…'));
  return n;
}

function drawWidget(seg) {
  const slot = el('div', 'widget-slot');
  // full screen, download, save as artifact under each visual (Claude's visual tools, ha-13979539:5,18-20)
  if (seg.type === 'svg') { drawSvgPicture(slot, seg.src); visualTools(slot, seg.src, 'svg'); return slot; }   // an <img>: no scripts, no network
  if (seg.type === 'html') { drawSandbox(slot, seg.src, { label: true }); visualTools(slot, seg.src, 'html'); return slot; }
  if (seg.type === 'lab') return drawLab(slot, seg.src);         // study-visual skill: {"sim", "lang", "set"}
  let spec = seg.src;
  try {
    const parsed = JSON.parse(seg.src);
    spec = parsed && typeof parsed === 'object' && parsed.type === seg.type ? parsed : { caption: parsed && parsed.caption };
  } catch (e) { /* the renderer shows its fallback */ }
  try { window.ArcNaveWidgets.render(slot, spec); }
  catch (e) { slot.textContent = ''; slot.appendChild(el('p', 'widget-missing', 'This picture could not be drawn.')); }
  return slot;
}

/* ------------------------------------------------------------------ syntax colour (tiny, offline) */
const KW = {
  python: 'and as assert async await break class continue def del elif else except False finally for from global if import in is lambda None nonlocal not or pass raise return True try while with yield print self',
  js: 'async await break case catch class const continue default delete do else export extends false finally for from function if import in instanceof let new null of return super switch this throw true try typeof undefined var void while yield',
  bash: 'if then else elif fi for in do done while case esac function return export local echo cd ls rm cp mv mkdir python3 pip sudo',
};
const ALIAS = { py: 'python', python3: 'python', javascript: 'js', ts: 'js', typescript: 'js', json: 'js', sh: 'bash', shell: 'bash', zsh: 'bash', console: 'bash' };

export function highlight(codeEl, lang) {
  const l = ALIAS[lang] || lang;
  const kw = KW[l] ? new Set(KW[l].split(' ')) : null;
  const src = codeEl.textContent;
  if (!kw || src.length > 40000) return;
  const comment = l === 'js' ? /\/\/[^\n]*|\/\*[\s\S]*?\*\// : /#[^\n]*/;
  const re = new RegExp(`(${comment.source})|("""[\\s\\S]*?"""|'''[\\s\\S]*?'''|"(?:\\\\.|[^"\\\\\\n])*"|'(?:\\\\.|[^'\\\\\\n])*'|\`(?:\\\\.|[^\`\\\\])*\`)|(\\b\\d+(?:\\.\\d+)?(?:e[+-]?\\d+)?\\b)|([A-Za-z_][\\w]*)`, 'g');
  const frag = document.createDocumentFragment();
  let last = 0, m;
  const span = (cls, t) => { const s = document.createElement('span'); s.className = cls; s.textContent = t; return s; };
  while ((m = re.exec(src))) {
    if (m.index > last) frag.appendChild(document.createTextNode(src.slice(last, m.index)));
    if (m[1]) frag.appendChild(span('tk-com', m[1]));
    else if (m[2]) frag.appendChild(span('tk-str', m[2]));
    else if (m[3]) frag.appendChild(span('tk-num', m[3]));
    else if (m[4] && kw.has(m[4])) frag.appendChild(span('tk-key', m[4]));
    else if (m[4] && src[re.lastIndex] === '(') frag.appendChild(span('tk-fn', m[4]));
    else frag.appendChild(document.createTextNode(m[0]));
    last = re.lastIndex;
  }
  if (last < src.length) frag.appendChild(document.createTextNode(src.slice(last)));
  codeEl.textContent = '';
  codeEl.appendChild(frag);
}
