// ARCNAVE addition: the textbook page behind a citation. A citation chip or an inline page reference ("[p. 112]",
// "[பக். 112]") opens a sheet with the page image (GET /v1/pages/{book}/{pdf_page}) and the cited passage.
// No animation: the brand keeps the app shell still (tokens.css, Brand-Locked).
import { icon } from '../brand/js/brand.js';
import { t, citationLabel } from './i18n.js';
import { apiUrl } from './api.js';

const REF = /\[(?:p\.|பக்\.)\s*([^\]]+)\]/g;
let sheet = null;
let lastFocus = null;

function el(tag, cls, text) {
  const n = document.createElement(tag);
  if (cls) n.className = cls;
  if (text != null) n.textContent = text;
  return n;
}

function build() {
  const backdrop = el('div', 'page-backdrop');
  const box = el('aside', 'page-sheet');
  box.setAttribute('role', 'dialog');
  box.setAttribute('aria-modal', 'true');
  const head = el('div', 'page-head');
  const title = el('h2', 'page-title');
  title.id = 'page-sheet-title';
  box.setAttribute('aria-labelledby', title.id);
  const close = el('button', 'an-btn an-btn--secondary page-close');
  close.type = 'button';
  close.appendChild(icon('x', { size: 18 }));
  head.append(title, close);
  const img = el('img', 'page-img');
  img.decoding = 'async';
  const passageLabel = el('p', 'page-passage-label');
  const passage = el('blockquote', 'page-passage');
  box.append(head, img, passageLabel, passage);
  backdrop.appendChild(box);
  const hide = () => {
    backdrop.hidden = true;
    if (lastFocus && lastFocus.focus) lastFocus.focus();
  };
  close.addEventListener('click', hide);
  backdrop.addEventListener('click', (e) => { if (e.target === backdrop) hide(); });
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && !backdrop.hidden) hide(); });
  document.body.appendChild(backdrop);
  return { backdrop, title, close, img, passageLabel, passage };
}

/** c = a citation from the server (page_url, passage, label, ...). */
export function openPage(c) {
  if (!c || !c.page_url) return;
  sheet = sheet || build();
  lastFocus = document.activeElement;
  const label = citationLabel(c);
  sheet.title.textContent = label;
  sheet.close.setAttribute('aria-label', t('pageClose'));
  sheet.img.alt = t('pageImageAlt', { label });
  sheet.img.src = apiUrl(c.page_url);
  sheet.passageLabel.textContent = t('pagePassage');
  sheet.passage.textContent = c.passage || '';
  sheet.passage.lang = /[஀-௿]/.test(c.passage || '') ? 'ta' : 'en';
  sheet.passageLabel.hidden = sheet.passage.hidden = !c.passage;
  sheet.backdrop.hidden = false;
  sheet.close.focus();
}

/** Make the citation chips buttons. */
export function linkChips(listEl, citations) {
  const byLabel = new Map(citations.map((c) => [citationLabel(c), c]));
  listEl.querySelectorAll('li.chip').forEach((li) => {
    const c = byLabel.get(li.textContent.trim());
    if (!c || !c.page_url) return;
    li.classList.add('chip-link');
    li.tabIndex = 0;
    li.setAttribute('role', 'button');
    li.setAttribute('aria-label', t('pageOpen', { label: citationLabel(c) }));
    li.addEventListener('click', () => openPage(c));
    li.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); openPage(c); } });
  });
}

/** In the rendered answer: "[p. 112]" -> a page button; the example blockquote gets its own style. */
export function decorateAnswer(bodyEl, citations, exampleLabels) {
  const byPage = new Map();
  citations.forEach((c) => { if (!byPage.has(String(c.page_start))) byPage.set(String(c.page_start), c); });
  const walker = document.createTreeWalker(bodyEl, NodeFilter.SHOW_TEXT);
  const nodes = [];
  while (walker.nextNode()) if (REF.test(walker.currentNode.nodeValue)) nodes.push(walker.currentNode);
  nodes.forEach((node) => {
    const frag = document.createDocumentFragment();
    let last = 0;
    node.nodeValue.replace(REF, (m, pages, at) => {
      frag.appendChild(document.createTextNode(node.nodeValue.slice(last, at)));
      pages.split(/\s*,\s*/).forEach((p, i) => {
        const c = byPage.get(p.trim());
        if (i) frag.appendChild(document.createTextNode(' '));
        if (!c) { frag.appendChild(document.createTextNode(`[${p}]`)); return; }
        const b = el('button', 'page-ref', (/[஀-௿]/.test(m) ? 'பக். ' : 'p. ') + p.trim());
        b.type = 'button';
        b.setAttribute('aria-label', t('pageOpen', { label: citationLabel(c) }));
        b.addEventListener('click', () => openPage(c));
        frag.appendChild(b);
      });
      last = at + m.length;
      return m;
    });
    frag.appendChild(document.createTextNode(node.nodeValue.slice(last)));
    node.replaceWith(frag);
  });
  bodyEl.querySelectorAll('blockquote').forEach((q) => {
    const strong = q.querySelector('strong');
    if (strong && exampleLabels.includes(strong.textContent.trim())) q.classList.add('example-box');
  });
}
