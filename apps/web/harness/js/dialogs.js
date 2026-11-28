// Modal dialogs on the native <dialog> element (focus trap, Esc, backdrop): Memory, Settings, Keyboard shortcuts, Confirm.
import { el, iconBtn, toast, store } from './util.js';
import { icon } from './icons.js';
import { api } from './api.js';
import { syncTitleBar, folders, forgetFolder, folderName } from './desktop.js';
import { setTheme, getTheme } from '../../brand/js/theme.js';

function shell(title, { wide = false, sub } = {}) {
  const d = el('dialog', 'dlg' + (wide ? ' dlg-wide' : ''));
  const head = el('div', 'dlg-head');
  const t = el('div', 'dlg-titles');
  const h = el('h2', 'dlg-title', title); h.id = 'dlg-' + Math.random().toString(36).slice(2);
  d.setAttribute('aria-labelledby', h.id);
  t.appendChild(h);
  if (sub) t.appendChild(el('p', 'dlg-sub', sub));
  const x = iconBtn('x', 'Close', { size: 18 });
  x.addEventListener('click', () => d.close());
  head.append(t, x);
  const body = el('div', 'dlg-body');
  d.append(head, body);
  d.addEventListener('click', (e) => { if (e.target === d) d.close(); });
  d.addEventListener('close', () => { setTimeout(() => d.remove(), 160); syncTitleBar(); });
  const show = d.showModal.bind(d);
  d.showModal = () => { show(); syncTitleBar(); };
  document.body.appendChild(d);
  return { d, body };
}

/* ------------------------------------------------------------------ memory */
export async function openMemory() {
  const { d, body } = shell('Memory', { wide: true, sub: 'What Arcnave remembers about you across chats. It is added to every new chat.' });
  d.showModal();
  let data = null;
  const top = el('div', 'mem-top');
  const toggle = el('label', 'mem-toggle');
  const sw = el('input', 'an-toggle'); sw.type = 'checkbox';
  toggle.append(el('span', '', 'Use memory'), sw);
  const meter = el('div', 'mem-meter');
  // Claude's memory controls (ha-11817273:40-43; ha-12123587): import from another assistant, export, reset all
  const tools = el('div', 'mem-tools');
  const imp = el('button', 'an-btn an-btn--secondary an-btn--sm', 'Import'); imp.type = 'button';
  const exp = el('a', 'an-btn an-btn--secondary an-btn--sm', 'Export'); exp.href = '/api/memory/export'; exp.setAttribute('download', 'arcnave-memory.md');
  const reset = el('button', 'an-btn an-btn--danger an-btn--sm', 'Reset memory'); reset.type = 'button';
  tools.append(imp, exp, reset);
  top.append(toggle, meter, tools);
  imp.addEventListener('click', async () => {
    const text = await promptDialog({ title: 'Import memory', multiline: true, ok: 'Import',
      text: 'Paste what another assistant remembers about you (ask it: "List everything you remember about me"). Each line becomes one memory.' });
    if (!text) return;
    try { data = await api('/api/memory/import', { method: 'POST', body: { text } }); render(); toast(`${data.imported} memories added`); }
    catch (er) { toast(er.message); }
  });
  reset.addEventListener('click', async () => {
    if (!await confirmDialog({ title: 'Reset memory?', text: 'Every memory is deleted, project memories too. This cannot be undone. Your Instructions stay.', confirm: 'Reset memory' })) return;
    try { data = await api('/api/memory/reset', { method: 'POST' }); render(); toast('Memory reset'); } catch (er) { toast(er.message); }
  });
  const list = el('ul', 'mem-list');
  const add = el('form', 'mem-add');
  const inp = el('input', 'an-input'); inp.placeholder = 'Add something to remember, e.g. “I teach Class 11 physics”'; inp.maxLength = 300;
  inp.setAttribute('aria-label', 'New memory');
  const addBtn = el('button', 'an-btn an-btn--primary', 'Add'); addBtn.type = 'submit';
  add.append(inp, addBtn);
  const foot = el('p', 'dlg-note');
  const footText = el('span', '', 'You can also say “remember that …” in a chat. Things you tell it are kept as your claims, not checked facts.');
  foot.append(icon('info', { size: 14 }), footText);
  body.append(top, list, add, foot);

  const render = () => {
    sw.checked = data.enabled;
    // 2026-11-28 UI audit: with the harness's memory tool the limit is 200 lines of the index, not 2,000 characters,
    // and a chat can change or remove a memory too (Claude help 11817273: "Tell Claude what you'd like it to
    // remember, change, or forget, and the update applies to your next conversation")
    const used = data.tool ? data.lines : data.chars, limit = data.tool ? data.line_limit : data.limit;
    const pct = Math.min(100, Math.round(100 * used / limit));
    meter.textContent = '';
    const bar = el('span', 'mem-bar'); const fill = el('span'); fill.style.width = pct + '%'; if (pct > 90) fill.classList.add('hot'); bar.appendChild(fill);
    meter.append(bar, el('span', 'mem-count', data.tool ? `${used} / ${limit} memories` : `${used} / ${limit} characters`));
    if (data.tool) footText.textContent = 'You can also tell Arcnave in a chat to remember, change or forget something; it applies from your next chat.';
    list.textContent = '';
    list.classList.toggle('off', !data.enabled);
    if (!data.items.length) list.appendChild(el('li', 'mem-empty', 'Nothing saved yet.'));
    for (const it of data.items) list.appendChild(row(it));
  };
  const row = (it) => {
    const li = el('li', 'mem-item');
    const text = el('span', 'mem-text', it.text);
    const acts = el('span', 'mem-acts');
    const edit = iconBtn('pencil', 'Edit', { size: 15 });
    const del = iconBtn('trash', 'Delete', { size: 15 });
    const read = iconBtn('eye', 'Read in full', { size: 15 });
    read.addEventListener('click', async () => { const r = await memoryTopicDialog(it); if (r) { data = r; render(); } });
    acts.append(read, edit, del);
    li.append(icon('bookMarked', { size: 16 }), text, acts);
    edit.addEventListener('click', () => {
      const e = el('input', 'an-input mem-edit'); e.value = it.text; e.maxLength = 300;
      text.replaceWith(e); e.focus(); e.select();
      let done = false;
      const fin = async (save) => {
        if (done) return; done = true;
        const v = e.value.trim();
        if (save && v && v !== it.text) {
          try { data = await api(`/api/memory/${encodeURIComponent(it.id)}`, { method: 'PATCH', body: { text: v } }); } catch (er) { toast(er.message); }
        }
        render();
      };
      e.addEventListener('keydown', (ev) => { if (ev.key === 'Enter') { ev.preventDefault(); fin(true); } if (ev.key === 'Escape') { ev.preventDefault(); ev.stopPropagation(); fin(false); } });
      e.addEventListener('blur', () => fin(true));
    });
    del.addEventListener('click', async () => {
      try {
        data = await api(`/api/memory/${encodeURIComponent(it.id)}`, { method: 'DELETE' });
        render();
        toast('Deleted from memory', { action: 'Undo', onAction: async () => { data = await api('/api/memory', { method: 'POST', body: { text: it.text } }); render(); } });
      } catch (er) { toast(er.message); }
    });
    return li;
  };
  sw.addEventListener('change', async () => {
    try { data = await api('/api/memory/settings', { method: 'PUT', body: { enabled: sw.checked } }); render(); }
    catch (er) { sw.checked = !sw.checked; toast(er.message); }
  });
  add.addEventListener('submit', async (e) => {
    e.preventDefault();
    const v = inp.value.trim(); if (!v) return;
    addBtn.disabled = true;
    try { data = await api('/api/memory', { method: 'POST', body: { text: v } }); inp.value = ''; render(); }
    catch (er) { toast(er.message); }
    finally { addBtn.disabled = false; inp.focus(); }
  });
  list.appendChild(el('li', 'an-skeleton mem-skel'));
  try { data = await api('/api/memory'); render(); }
  catch (e) { list.textContent = ''; list.appendChild(el('li', 'mem-empty', 'Could not load memory: ' + e.message)); }
}

/* ------------------------------------------------------------------ settings
   Laid out like the Perplexity desktop app's Settings: a list of sections on the left; on the right, section headings
   over rows of icon tile + title + one-line description, with the control at the right. Only what Arcnave has. */
// 2026-11-28 parity: Capabilities, Connectors, Data and Beta sections (Claude Settings, ha-16761823:44; ha-12111783:21)
const SECTIONS = [
  ['general', 'settings', 'General'], ['instructions', 'pencil', 'Instructions'], ['capabilities', 'zap', 'Capabilities'],
  ['memory', 'bookMarked', 'Memory'], ['connectors', 'plug', 'Connectors'], ['permissions', 'shieldCheck', 'Permissions'],
  ['data', 'download', 'Data'], ['keys', 'keyboard', 'Keyboard shortcuts'], ['beta', 'flask', 'Beta'], ['about', 'info', 'About'],
];

export function openSettings({ onChange, section = 'general' } = {}) {
  const { d, body } = shell('Settings');
  d.classList.add('dlg-settings');
  const nav = el('nav', 'set-nav');
  const pane = el('div', 'set-pane');
  body.append(nav, pane);
  const go = (key) => {
    nav.querySelectorAll('.set-navbtn').forEach((b) => b.classList.toggle('on', b.dataset.key === key));
    pane.textContent = '';
    ({ general, instructions, keys, memory, permissions, about, capabilities, connectors: connectorsAndBrowser, data, beta })[key]();
    pane.scrollTop = 0;
  };
  for (const [key, ic, label] of SECTIONS) {
    const b = el('button', 'set-navbtn'); b.type = 'button'; b.dataset.key = key;
    b.append(icon(ic, { size: 17 }), el('span', '', label));
    b.addEventListener('click', () => go(key));
    nav.appendChild(b);
  }

  const head = (t) => pane.appendChild(el('h3', 'set-head', t));
  const row = (ic, label, help, ctrl) => {
    const r = el('div', 'set-row');
    const tile = el('span', 'set-tile'); tile.appendChild(icon(ic, { size: 17 }));
    const t = el('div', 'set-text'); t.appendChild(el('span', 'set-label', label)); if (help) t.appendChild(el('span', 'set-help', help));
    r.append(tile, t, ctrl || el('span'));
    pane.appendChild(r);
    return r;
  };
  // 2026-11-25 nature theme: a segmented choice instead of <select>, whose popup is the OS's classic list in Electron on
  // Windows (owner: "windows xp mari iruku"). Claude desktop Settings > Appearance uses the same kind of control.
  // WAI-ARIA radio group: arrow keys move and choose, one tab stop.
  const select = (opts, cur, on) => {
    const g = el('div', 'set-seg'); g.setAttribute('role', 'radiogroup');
    const btns = opts.map(([v, l]) => {
      const b = el('button', 'set-seg-btn', l); b.type = 'button'; b.setAttribute('role', 'radio'); b.dataset.v = v;
      b.addEventListener('click', () => pick(v, true));
      g.appendChild(b);
      return b;
    });
    const pick = (v, fire) => {
      for (const b of btns) { const on1 = b.dataset.v === v; b.setAttribute('aria-checked', String(on1)); b.tabIndex = on1 ? 0 : -1; }
      if (fire) on(v);
    };
    g.addEventListener('keydown', (e) => {
      const i = btns.indexOf(document.activeElement); if (i < 0) return;
      const d = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
      if (!d) return;
      e.preventDefault(); const n = btns[(i + d + btns.length) % btns.length]; n.focus(); pick(n.dataset.v, true);
    });
    pick(cur, false);
    return g;
  };
  const toggle = (on, change) => {
    const t = el('input', 'an-toggle'); t.type = 'checkbox'; t.checked = on;
    t.addEventListener('change', () => change(t.checked, t));
    return t;
  };
  const desk = window.arcnaveDesktop || null;

  function general() {
    head('Appearance');
    row('sun', 'Theme', 'Choose how Arcnave looks on this device.', select([['system', 'System'], ['light', 'Light'], ['dark', 'Dark']], getTheme(), (v) => setTheme(v)));
    row('bookOpen', 'Answer font', 'Classic is the book-style serif; Modern is a clean sans.',
      select([['classic', 'Classic'], ['modern', 'Modern']], store.get('answerFont2', 'modern'), (v) => { store.set('answerFont2', v); applyMotion(); }));
    row('scanText', 'Text size', 'Size of answers and messages. Small fits the most on screen.',
      select([['sm', 'Small'], ['md', 'Default'], ['lg', 'Large']], store.get('textSize', 'md'), (v) => { store.set('textSize', v); applyMotion(); }));
    row('panelRight', 'Wide chat column', 'Use more of a large screen for answers and tables.',
      toggle(store.get('wide', false), (v) => { store.set('wide', v); document.documentElement.classList.toggle('wide-chat', v); }));
    head('Answers');
    row('brain', 'Open the thinking by default', 'Show what the model thought before answering, expanded under each answer.',
      toggle(store.get('showThinking', false), (v) => { store.set('showThinking', v); onChange && onChange(); }));
    row('zap', 'Reduce motion', 'Text appears at once instead of flowing in; the logo stays still.',
      toggle(store.get('reduceMotion', false), (v) => { store.set('reduceMotion', v); applyMotion(); }));
    if (desk && desk.setKeepAwake) {
      head('System');
      row('zap', 'Keep computer awake', 'Stops this computer from sleeping while Arcnave is open, so long agent tasks finish. The screen may still turn off.',
        toggle(store.get('keepAwake', false), (v) => { store.set('keepAwake', v); desk.setKeepAwake(v); }));
      // 2026-11-25 phase 5: a shortcut that brings Arcnave up from any app with a new chat ready (Claude desktop quick
      // entry, support.claude.com/en/articles/12626668; Windows: a shortcut set in Settings, Claude Academy)
      if (desk.setQuickAsk) {
        row('keyboard', 'Quick ask shortcut', 'Ctrl + Alt + Space opens Arcnave from any app with a new chat ready to type.',
          toggle(store.get('quickAsk', false), async (v, t) => {
            const ok = await desk.setQuickAsk(v);
            if (v && !ok) { t.checked = false; toast('Another app already uses Ctrl + Alt + Space.'); v = false; }
            store.set('quickAsk', v);
          }));
      }
    }
  }

  function keys() {
    const mac = /Mac|iPhone|iPad/.test(navigator.platform);
    const C = mac ? '⌘' : 'Ctrl';
    const groups = [
      ['App shortcuts', [
        ['New chat', 'Start a new chat', [C, 'N']], ['Search and commands', 'Find a chat, or run an action by name', [C, 'K']],
        ['Find in this chat', 'Next match with Enter or ' + C + '+G', [C, 'F']], ['Bigger / smaller / reset size', 'The whole app', [C, '+ − 0']],
        ['Model and effort', 'Open the model picker', [C, 'M']], ['Effort', 'Low, Medium, High, Max', [C, '1 – 4']],
        ['Open settings', 'This window', [C, ',']],
        ['Toggle sidebar', 'Show or hide the left list', [C, 'B']], ['Details panel', 'Show or hide the right bar', [C, 'Shift', 'F']], ['Copy last answer', 'Copy the newest answer', [C, 'Shift', 'C']],
      ]],
      ['In the message box', [
        ['Send', '', ['Enter']], ['New line', '', ['Shift', 'Enter']], ['Stop the answer', 'While an answer is coming in', ['Esc']],
        ['Focus the message box', 'From anywhere on the page', ['/']],
      ]],
    ];
    for (const [title, rows] of groups) {
      head(title);
      for (const [label, help, ks] of rows) {
        const box = el('span', 'set-keys');
        ks.forEach((k, i) => { if (i) box.appendChild(el('span', 'set-plus', '+')); box.appendChild(el('kbd', 'kbd', k)); });
        row('keyboard', label, help, box).classList.add('set-row--keys');
      }
    }
  }

  // 2026-11-15: Claude app "Instructions for Claude" (Settings): standing instructions for every chat, apart from
  // memory (the harness adds them to each new chat; a project's own instructions still apply on top)
  function instructions() {
    head('Instructions for Arcnave');
    pane.appendChild(el('p', 'set-help', 'Added to every new chat: how Arcnave should answer you, for example the language, the level or the style. A message in a chat can still ask for something else.'));
    const box = el('textarea', 'an-input pj-ins'); box.rows = 7; box.maxLength = 2000;
    box.placeholder = 'e.g. "Reply in Tanglish. I am a Class 10 student; explain with an everyday example first."';
    box.disabled = true;
    const count = el('span', 'set-help');
    const paint = () => { count.textContent = `${box.value.length} / 2000`; };
    box.addEventListener('input', paint);
    const save = el('button', 'an-btn an-btn--primary an-btn--sm', 'Save'); save.type = 'button'; save.disabled = true;
    save.addEventListener('click', async () => {
      save.disabled = true;
      try { const r = await api('/api/instructions', { method: 'PUT', body: { text: box.value } }); box.value = r.text; paint(); toast('Saved. New chats will follow these instructions.'); }
      catch (er) { toast(er.message); }
      save.disabled = false;
    });
    const bar = el('div', 'dlg-bar'); bar.append(count, save);
    pane.append(box, bar);
    api('/api/instructions').then((r) => { box.value = r.text || ''; box.disabled = false; save.disabled = false; paint(); })
      .catch((er) => { pane.appendChild(el('p', 'set-help', 'Could not load the instructions: ' + er.message)); });
  }

  function memory() {
    head('Memory');
    const t = toggle(true, async (v, el2) => {
      try { await api('/api/memory/settings', { method: 'PUT', body: { enabled: v } }); }
      catch (er) { el2.checked = !v; toast(er.message); }
    });
    t.disabled = true;
    row('bookMarked', 'Use memory', 'Add what Arcnave remembers about you to every new chat.', t);
    const open = el('button', 'an-btn an-btn--secondary an-btn--sm', 'Manage'); open.type = 'button';
    open.addEventListener('click', () => { d.close(); openMemory(); });
    const saved = row('pencil', 'Saved memories', 'See, edit or delete what is kept. You can also say “remember that …” in a chat.', open);
    // Claude: "Include sensitive topics in memory" (health, religion, politics ...), off by default (ha-11817273:70-77)
    // 2026-11-28 audit: the "Include sensitive topics" switch was saved but nothing in the harness reads it, so it
    // promised a filter that does not exist; it comes back when the memory tool filters those topics

    api('/api/memory').then((m) => {
      t.checked = m.enabled; t.disabled = false;
      const help = m.tool && saved && saved.querySelector('.set-help, .set-desc, p');
      if (help) help.textContent = 'See, edit or delete what is kept. You can also tell Arcnave in a chat to remember, change or forget something.';
    }).catch(() => {});
  }

  function permissions() {
    head('Permissions');
    const canNotify = 'Notification' in window;
    // 2026-11-25 phase 5: when to notify, as ChatGPT desktop's turn-completion alerts: never / only in background /
    // always (learn.chatgpt.com/docs/notifications). The old on/off toggle maps to "In background".
    const when = canNotify && Notification.permission === 'granted' ? store.get('notifyWhen', store.get('notify', false) ? 'background' : 'off') : 'off';
    row('info', 'Notifications', 'A notice when an answer finishes or Arcnave needs your OK.',
      select([['off', 'Off'], ['background', 'In background'], ['always', 'Always']], when, async (v) => {
        if (v !== 'off' && canNotify && Notification.permission !== 'granted' && (await Notification.requestPermission()) !== 'granted') {
          toast('Notifications are blocked for Arcnave in Windows settings.'); v = 'off';
        }
        store.set('notifyWhen', v); store.set('notify', v !== 'off');
      }));
    if (desk) {
      head('Folders Arcnave can use');
      pane.appendChild(el('p', 'set-help', 'Chats started in a folder can read and save files there. Only folders you pick are used. Removing one here stops new chats from using it; chats already in it keep it.'));
      const list = el('ul', 'share-list');
      const paintF = () => {
        list.textContent = '';
        const fs = folders();
        if (!fs.length) { list.appendChild(el('li', 'mem-empty', 'No folders yet.')); return; }
        for (const f of fs) {
          const li = el('li', 'share-item');
          const rm = el('button', 'an-btn an-btn--secondary an-btn--sm', 'Remove'); rm.type = 'button';
          rm.addEventListener('click', () => { forgetFolder(f.path); paintF(); });
          li.append(icon('folder', { size: 15 }), el('span', 'share-link', folderName(f.path)), el('span', 'set-help', f.path), rm);
          list.appendChild(li);
        }
      };
      paintF();
      pane.appendChild(list);
    }
  }

  // the bridge's capability switches (bridge settings.json)
  const capToggle = (key, cur) => toggle(!!cur[key], async (v, t) => {
    try { Object.assign(cur, await api('/api/settings', { method: 'PUT', body: { [key]: v } })); } catch (er) { t.checked = !v; toast(er.message); }
  });
  function capabilities() {
    head('Capabilities');
    api('/api/settings').then((cur) => {
      row('search', 'Search and reference chats', 'Arcnave can search your earlier chats when you ask about them, and link to them. Incognito chats are never searched.', capToggle('past_chats', cur));
      row('fileText', 'Create and edit files', 'Arcnave can write documents, pages, sheets and code, and run code in its sandbox. Off: it only answers in chat.', capToggle('file_tools', cur));
      row('globe', 'Web search by default', 'New messages start with Web on. The globe in the message box changes it for each message.',
        toggle(store.get('web', true) !== false, (v) => { store.set('web', v); toast('Applies to new chats'); }));
      row('brain', 'Extended thinking by default', 'The model thinks before it answers. The model menu changes it for each message.',
        toggle(store.get('thinking', true) !== false, (v) => { store.set('thinking', v); toast('Applies after a reload'); }));
      // 2026-11-28: Claude's built-in browser is on by default and computer use has its own Settings toggle, off
      // until the user turns it on (ha-16607400:1-8; ha-14128542:58-59). Desktop app only.
      if (desk) {
        row('globe', 'Browser use', 'With Web on, Arcnave can open sites in its browser (or your Chrome, set under Connectors and browser) when a task needs a real page. It asks before each new site and never types passwords.',
          toggle(store.get('browserUse', true) !== false, (v) => { store.set('browserUse', v); }));
        row('monitor', 'Computer use (Beta)', 'Arcnave can see the screen and use the mouse and keyboard in desktop apps when no connector or browser can do the job. It asks before it starts.',
          toggle(store.get('computerUse', false) === true, (v) => { store.set('computerUse', v); }));
      }
    }).catch((er) => pane.appendChild(el('p', 'set-help', 'Could not load: ' + er.message)));
  }
  function connectorsAndBrowser() { connectors(); browserRows(); }
  function connectors() {
    head('Connectors');
    pane.appendChild(el('p', 'set-help', 'Connectors give Arcnave tools from other apps and services (MCP servers): local programs or remote addresses. Each one can be turned off for a single chat in the + menu.'));
    const open = el('button', 'an-btn an-btn--primary an-btn--sm', 'Manage connectors'); open.type = 'button';
    open.addEventListener('click', () => { d.close(); location.hash = '#/connectors'; });
    row('plug', 'Your connectors', 'Add, turn off or remove connectors, and approve the ones a project folder brings.', open);
  }
  // the built-in browser's settings (desktop app; ha-12902446:28-41)
  async function browserRows() {
    const b = desk && desk.browser;
    if (!b || !b.getSettings) return;
    head('Browser');
    const st = await b.getSettings().catch(() => ({}));
    row('externalLink', 'Open links in', 'Where links in answers open.', select([['system', 'Your browser'], ['pane', 'Arcnave browser']], st.openLinksIn || 'system', (v) => b.setSettings({ openLinksIn: v })));
    row('globe', 'Browser for the agent', 'Which browser Arcnave uses for tasks (Browser use in Capabilities, or “Use a browser” in the + menu).', select([['pane', 'Arcnave browser'], ['chrome', 'Your Chrome']], st.preferredBrowser || 'pane', (v) => b.setSettings({ preferredBrowser: v })));
    const sites = await (b.sites ? b.sites() : Promise.resolve([])).catch(() => []);
    const list = el('ul', 'share-list');
    if (!sites || !sites.length) list.appendChild(el('li', 'mem-empty', 'No sites allowed yet. Arcnave asks the first time it opens a site.'));
    for (const s of sites || []) {
      const name = typeof s === 'string' ? s : s.site;
      const li = el('li', 'share-item');
      const rm = el('button', 'an-btn an-btn--secondary an-btn--sm', 'Remove'); rm.type = 'button';
      rm.addEventListener('click', async () => { await b.revokeSite(name); li.remove(); });
      li.append(icon('globe', { size: 15 }), el('span', 'share-link', name), rm);
      list.appendChild(li);
    }
    pane.append(el('p', 'set-help', 'Sites Arcnave may always use:'), list);
    const clear = el('button', 'an-btn an-btn--secondary an-btn--sm', 'Clear'); clear.type = 'button';
    clear.addEventListener('click', async () => { await b.clearData(); toast('Browsing data cleared; you are signed out of sites in the Arcnave browser.'); });
    row('trash', 'Clear browsing data', 'Cookies, sign-ins and history of the Arcnave browser.', clear);
    if (b.pairingInfo) {
      const p = await b.pairingInfo().catch(() => null);
      if (p) {
        const cp = el('button', 'an-btn an-btn--secondary an-btn--sm', 'Copy'); cp.type = 'button';
        cp.addEventListener('click', async () => { try { await navigator.clipboard.writeText(JSON.stringify(p)); toast('Copied. Paste it in the Arcnave Chrome extension.'); } catch { toast('Could not copy'); } });
        row('link', 'Chrome extension pairing', 'Load apps/chrome-extension in Chrome (Developer mode, Load unpacked), then paste this in its popup.', cp);
      }
    }
  }
  function data() {
    head('Your data');
    const exp = el('a', 'an-btn an-btn--secondary an-btn--sm', 'Export'); exp.href = '/api/export'; exp.setAttribute('download', '');
    row('download', 'Export your data', 'All your chats, projects and memory in one ZIP file.', exp);
    head('Sharing');
    api('/api/settings').then((cur) => {
      row('share', 'Share on my network', 'Shared chat links open for people on the same Wi-Fi or office network while Arcnave is open. Off: links open only on this computer.', capToggle('share_lan', cur));
    }).catch(() => {});
  }
  function beta() {
    head('Beta features');
    // 2026-11-28 audit: a "Show Beta labels" switch was stored but nothing showed labels; this page now just lists them
    pane.appendChild(el('p', 'set-help', 'Still being tested: Computer use, the Arcnave browser, the Chrome extension, scheduled tasks, voice dictation and shared links. They may change or not work every time.'));
  }

  function about() {
    head('About');
    row('info', 'Arcnave', 'The Super Intelligent Library: textbook-grounded learning that runs on your own machines.', el('span', 'set-badge', desk ? 'Desktop' : 'Web'));
    // 2026-11-28 UI audit: this said "Nothing is sent to a cloud AI service", which is false whenever a hosted model is
    // picked in the model menu (config.desktop.yaml `models:` has hosted rows) or Web search is on
    row('shieldCheck', 'Where your data goes', 'Chats, files and memory are kept on this computer. Your messages go to the model you pick in the model menu: a hosted model receives them, a model on your own machine keeps them here. Web search, when on, sends the search words out.', el('span'));
  }

  go(SECTIONS.some(([k]) => k === section) ? section : 'general');
  d.showModal();
}

export function applyMotion() {
  if (store.get('reduceMotion', false)) document.documentElement.dataset.motion = 'reduced';
  else delete document.documentElement.dataset.motion;
  document.documentElement.classList.toggle('wide-chat', store.get('wide', false));
  // 2026-11-18 owner, later the same day ("original reply kum commands kum fonts difference aprm color difference
  // kaami", Claude's screenshot): the model's prose in a serif (Source Serif 4, bundled), steps in the sans UI font,
  // commands in mono, as Claude's app sets them apart. Modern (sans) stays one click away in Settings.
  // 2026-11-18 evening, owner picked Inter sans for replies ("app replies oda font matha sonen maarala"): Modern is the
  // default now, under a new key so an earlier saved "classic" does not keep the serif
  document.documentElement.classList.toggle('serif-answers', store.get('answerFont2', 'modern') === 'classic');
  const size = store.get('textSize', 'md');
  document.documentElement.classList.toggle('text-sm', size === 'sm');
  document.documentElement.classList.toggle('text-lg', size === 'lg');
}

/* ------------------------------------------------------------------ shortcuts */
export function openShortcuts() { openSettings({ section: 'keys' }); }


/* ------------------------------------------------------------------ confirm */
export function confirmDialog({ title, text, confirm = 'Delete', danger = true }) {
  return new Promise((resolve) => {
    const { d, body } = shell(title);
    body.appendChild(el('p', 'dlg-text', text));
    const bar = el('div', 'dlg-bar');
    const no = el('button', 'an-btn an-btn--secondary', 'Cancel'); no.type = 'button';
    const yes = el('button', 'an-btn ' + (danger ? 'an-btn--danger' : 'an-btn--primary'), confirm); yes.type = 'button';
    bar.append(no, yes);
    body.appendChild(bar);
    let val = false;
    no.addEventListener('click', () => d.close());
    yes.addEventListener('click', () => { val = true; d.close(); });
    d.addEventListener('close', () => resolve(val));
    d.showModal();
    yes.focus();
  });
}

/* ------------------------------------------------------------------ projects (Claude Projects: a name, instructions for
   every chat in it, and knowledge; here the knowledge is a folder on this computer the project's chats work in) */
export function projectDialog({ project = null, pickFolder = null, folderName = (p) => p } = {}) {
  return new Promise((resolve) => {
    const { d, body } = shell(project ? 'Edit project' : 'New project',
      { sub: 'Chats in a project share its instructions and its folder.' });
    const form = el('form', 'pj-form');
    const name = el('input', 'an-input pj-name'); name.placeholder = 'Name, e.g. Class 10 Science'; name.maxLength = 80;
    name.value = project?.name || ''; name.required = true;
    const ins = el('textarea', 'an-input pj-ins'); ins.rows = 6; ins.maxLength = 8000;
    ins.placeholder = 'Instructions for every chat in this project, e.g. "Answer in Tamil and cite the textbook page."';
    ins.value = project?.instructions || '';
    const lab = (t, input, help) => { const w = el('label', 'pj-field'); w.append(el('span', 'pj-label', t), input); if (help) w.appendChild(el('span', 'pj-help', help)); return w; };
    const desc = el('input', 'an-input'); desc.maxLength = 500; desc.placeholder = 'What is this project about? (optional)'; desc.value = project?.description || '';
    const accMem = el('input', 'an-toggle'); accMem.type = 'checkbox'; accMem.checked = project ? project.account_memory !== false : true;
    const memRow = el('label', 'pj-field pj-inline'); memRow.append(el('span', 'pj-label', 'Use account memory'), accMem,
      el('span', 'pj-help', 'Chats here also use what Arcnave remembers from your other chats. Off keeps the project’s memory on its own.'));
    form.append(lab('Name', name), lab('Description', desc), lab('Instructions', ins, 'Added to the start of every chat in this project.'), memRow);
    let folder = project?.folder || null;
    if (pickFolder) {
      const row = el('div', 'pj-field');
      row.appendChild(el('span', 'pj-label', 'Folder'));
      const fb = el('button', 'an-btn an-btn--secondary pj-folder'); fb.type = 'button';
      const clear = el('button', 'an-btn an-btn--ghost pj-folder-clear', 'Remove'); clear.type = 'button';
      const paint = () => { fb.textContent = ''; fb.append(icon(folder ? 'folderOpen' : 'folderPlus', { size: 16 }), el('span', '', folder ? folderName(folder) : 'Choose a folder')); fb.title = folder || ''; clear.hidden = !folder; };
      fb.addEventListener('click', async () => { const f = await pickFolder(); if (f) { folder = f.path; paint(); } });
      clear.addEventListener('click', () => { folder = null; paint(); });
      paint();
      const line = el('div', 'pj-folder-line'); line.append(fb, clear);
      row.append(line, el('span', 'pj-help', 'Its files are the project’s knowledge: the chats read and work on them.'));
      form.appendChild(row);
    }
    const bar = el('div', 'dlg-bar');
    const no = el('button', 'an-btn an-btn--secondary', 'Cancel'); no.type = 'button';
    const yes = el('button', 'an-btn an-btn--primary', project ? 'Save' : 'Create project'); yes.type = 'submit';
    bar.append(no, yes);
    form.appendChild(bar);
    body.appendChild(form);
    let val = null;
    no.addEventListener('click', () => d.close());
    form.addEventListener('submit', (e) => {
      e.preventDefault();
      if (!name.value.trim()) { name.focus(); return; }
      val = { name: name.value.trim(), instructions: ins.value, folder, description: desc.value.trim(), account_memory: accMem.checked };
      d.close();
    });
    d.addEventListener('close', () => resolve(val));
    d.showModal();
    name.focus();
  });
}

/* ------------------------------------------------------------------ artifacts (Claude's Artifacts page: the files your
   chats made, newest first; open the chat or download the file) */
export async function openArtifacts({ onOpenChat, fileKind, fileTile, fmtBytes }) {
  const { d, body } = shell('Artifacts', { wide: true, sub: 'Files your chats made for you.' });
  d.classList.add('dlg-artifacts');
  d.showModal();
  body.appendChild(el('p', 'dlg-text', 'Loading…'));
  let rows = [];
  try { rows = (await api('/api/artifacts')).artifacts || []; } catch (e) { body.textContent = ''; body.appendChild(el('p', 'dlg-text', 'Could not load: ' + e.message)); return; }
  body.textContent = '';
  if (!rows.length) { body.appendChild(el('p', 'dlg-text', 'No files yet. Ask Arcnave to make a report, a chart or a document.')); return; }
  const grid = el('div', 'art-grid');
  for (const a of rows) {
    const name = a.path.split('/').pop();
    const card = el('div', 'art-card');
    const open = el('button', 'art-open'); open.type = 'button';
    const meta = el('span', 'art-meta');
    meta.append(el('span', 'art-name', name), el('span', 'art-sub', `${fileKind(a.path, a.mime).label}${a.size != null ? ' · ' + fmtBytes(a.size) : ''}`),
      el('span', 'art-chat', a.thread_title || 'Chat'));
    open.append(fileTile(name, a.mime, 40), meta);
    open.addEventListener('click', () => { d.close(); onOpenChat(a.thread_id); });
    const dl = el('a', 'ib art-dl'); dl.href = a.url + (a.url.includes('?') ? '&' : '?') + 'download=1'; dl.setAttribute('download', name);
    dl.setAttribute('aria-label', `Download ${name}`); dl.appendChild(icon('downloadLine', { size: 16 }));
    card.append(open, dl);
    grid.appendChild(card);
  }
  body.appendChild(grid);
}

/* ================================================================== 2026-11-28 parity pass dialogs */

/** One line or a few lines of text from the user (thumbs-down "Tell us more", project text). Resolves to the text or null. */
export function promptDialog({ title, text = '', placeholder = '', ok = 'Save', multiline = false, value = '' }) {
  return new Promise((resolve) => {
    const { d, body } = shell(title);
    if (text) body.appendChild(el('p', 'dlg-text', text));
    const inp = el(multiline ? 'textarea' : 'input', 'an-input'); inp.placeholder = placeholder; inp.value = value;
    if (multiline) inp.rows = 5;
    const bar = el('div', 'dlg-bar');
    const no = el('button', 'an-btn an-btn--secondary', 'Cancel'); no.type = 'button';
    const yes = el('button', 'an-btn an-btn--primary', ok); yes.type = 'button';
    bar.append(no, yes);
    body.append(inp, bar);
    let val = null;
    no.addEventListener('click', () => d.close());
    yes.addEventListener('click', () => { val = inp.value.trim() || null; d.close(); });
    inp.addEventListener('keydown', (e) => { if (e.key === 'Enter' && (!multiline || e.ctrlKey)) { e.preventDefault(); yes.click(); } });
    d.addEventListener('close', () => resolve(val));
    d.showModal();
    inp.focus();
  });
}

/** Share a chat (Claude: a snapshot link, later messages not included; links can be deleted, ha-9547008). */
export async function shareDialog({ tid }) {
  const { d, body } = shell('Share chat', { sub: 'A read-only snapshot of this chat as it is now. Messages you send later are not in it.' });
  d.showModal();
  const st = await api('/api/settings').catch(() => ({}));
  const note = el('p', 'dlg-note');
  note.append(icon('info', { size: 14 }), el('span', '', st.share_lan
    ? 'The link works for people on the same network as this computer, while Arcnave is open.'
    : 'The link works only on this computer. To let others on your network open it, turn on “Share on my network” in Settings > Data.'));
  const linkRow = el('div', 'share-row');
  const input = el('input', 'an-input share-url'); input.readOnly = true; input.placeholder = 'Make a link to share';
  const make = el('button', 'an-btn an-btn--primary', 'Create link'); make.type = 'button';
  const copy = el('button', 'an-btn an-btn--secondary', 'Copy'); copy.type = 'button'; copy.hidden = true;
  linkRow.append(input, make, copy);
  const list = el('ul', 'share-list');
  body.append(linkRow, note, el('h3', 'set-head', 'Your shared links'), list);
  const paint = async () => {
    list.textContent = '';
    let rows = [];
    try { rows = (await api('/api/shares')).shares || []; } catch { rows = []; }
    if (!rows.length) { list.appendChild(el('li', 'mem-empty', 'No links yet.')); return; }
    for (const r of rows) {
      const li = el('li', 'share-item');
      const a = el('a', 'share-link', r.title); a.href = r.url; a.target = '_blank'; a.rel = 'noopener';
      const when = el('span', 'set-help', new Date(r.at * 1000).toLocaleString(undefined, { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }));
      const del = iconBtn('trash', 'Delete this link', { size: 15 });
      del.addEventListener('click', async () => { try { await api(`/api/shares/${r.token}`, { method: 'DELETE' }); paint(); toast('Link deleted; it no longer opens.'); } catch (e) { toast(e.message); } });
      li.append(icon('link', { size: 15 }), a, when, del);
      list.appendChild(li);
    }
  };
  make.addEventListener('click', async () => {
    make.disabled = true;
    try {
      const r = await api(`/api/threads/${tid}/share`, { method: 'POST' });
      input.value = r.url; copy.hidden = false; input.select();
      try { await navigator.clipboard.writeText(r.url); toast('Link copied'); } catch { /* the field is selected */ }
      paint();
    } catch (e) { toast('Could not make a link: ' + e.message); }
    make.disabled = false;
  });
  copy.addEventListener('click', async () => { try { await navigator.clipboard.writeText(input.value); toast('Link copied'); } catch { input.select(); } });
  paint();
}

/** Create or edit a scheduled task (Claude "Set up manually": name, prompt, approval mode, how often, model, folder;
 *  ha-13854387). Resolves to the saved row or null. */
export function scheduleDialog({ schedule = null, models = [], pickFolder = null, folderName = (p) => p } = {}) {
  return new Promise((resolve) => {
    const s = schedule || { cadence: 'daily', time: '09:00', weekday: 0, approval: 'ask', model: '', mode: 'think' };
    const { d, body } = shell(schedule ? 'Edit scheduled task' : 'New scheduled task',
      { sub: 'Arcnave runs it on its own at the time you pick, as a new chat you can read later. It runs while the app is open.' });
    const form = el('form', 'pj-form');
    const lab = (t, input, help) => { const w = el('label', 'pj-field'); w.append(el('span', 'pj-label', t), input); if (help) w.appendChild(el('span', 'pj-help', help)); return w; };
    const name = el('input', 'an-input'); name.maxLength = 80; name.value = s.name || ''; name.placeholder = 'e.g. Morning news brief'; name.required = true;
    const prompt = el('textarea', 'an-input'); prompt.rows = 5; prompt.maxLength = 8000; prompt.value = s.prompt || '';
    prompt.placeholder = 'What should Arcnave do each time? e.g. "Search the news on Tamil Nadu education and write a short brief with links."';
    const sel = (opts, v) => { const x = el('select', 'an-input'); for (const [k, l] of opts) { const o = el('option', '', l); o.value = k; x.appendChild(o); } x.value = v; return x; };
    const cad = sel([['hourly', 'Every hour'], ['daily', 'Every day'], ['weekdays', 'On weekdays'], ['weekly', 'Every week'], ['manual', 'Only when I run it']], s.cadence);
    const time = el('input', 'an-input'); time.type = 'time'; time.value = s.time || '09:00';
    const wd = sel([['0', 'Monday'], ['1', 'Tuesday'], ['2', 'Wednesday'], ['3', 'Thursday'], ['4', 'Friday'], ['5', 'Saturday'], ['6', 'Sunday']], String(s.weekday || 0));
    const appr = sel([['ask', 'Ask me before actions that change things'], ['auto', 'Act without asking (hard rules still apply)']], s.approval || 'ask');
    const model = sel([['', 'The default model'], ...models.map((m) => [m.id, m.label])], s.model || '');
    const when = el('div', 'sch-when'); when.append(cad, time, wd);
    const syncWhen = () => { time.hidden = cad.value === 'manual'; wd.hidden = cad.value !== 'weekly'; time.title = cad.value === 'hourly' ? 'Minute past the hour' : 'Time of day'; };
    cad.addEventListener('change', syncWhen); syncWhen();
    form.append(lab('Name', name), lab('Instructions', prompt), lab('How often', when), lab('Approval', appr), lab('Model', model));
    let folder = s.folder || null;
    if (pickFolder) {
      const fb = el('button', 'an-btn an-btn--secondary pj-folder'); fb.type = 'button';
      const paintF = () => { fb.textContent = ''; fb.append(icon(folder ? 'folderOpen' : 'folderPlus', { size: 16 }), el('span', '', folder ? folderName(folder) : 'No folder (its own workspace)')); };
      fb.addEventListener('click', async () => { const f = await pickFolder(); if (f) { folder = f.path; paintF(); } });
      paintF();
      form.appendChild(lab('Folder', fb, 'Optional: a folder on this computer it works in.'));
    }
    const bar = el('div', 'dlg-bar');
    const no = el('button', 'an-btn an-btn--secondary', 'Cancel'); no.type = 'button';
    const yes = el('button', 'an-btn an-btn--primary', 'Save'); yes.type = 'submit';
    bar.append(no, yes);
    form.appendChild(bar);
    body.appendChild(form);
    let val = null;
    no.addEventListener('click', () => d.close());
    form.addEventListener('submit', async (e) => {
      e.preventDefault();
      const b = { name: name.value.trim(), prompt: prompt.value.trim(), cadence: cad.value, time: time.value || '09:00',
        weekday: Number(wd.value), approval: appr.value, model: model.value, folder };
      try {
        val = await api(schedule ? `/api/schedules/${schedule.id}` : '/api/schedules', { method: schedule ? 'PATCH' : 'POST', body: b });
        d.close();
      } catch (er) { toast(er.message); }
    });
    d.addEventListener('close', () => resolve(val));
    d.showModal();
    name.focus();
  });
}

/** Read and edit one memory topic in full (Claude: "Select any topic to read it, then use the edit icon to change it",
 *  ha-11817273:94). */
export async function memoryTopicDialog(item) {
  let r;
  try { r = await api(`/api/memory/${encodeURIComponent(item.id)}/full`); } catch (e) { toast(e.message); return null; }
  return new Promise((resolve) => {
    const { d, body } = shell(item.text.split(' — ')[0] || 'Memory', { wide: true, sub: r.file ? `Saved as ${r.file}` : 'One saved memory' });
    const ta = el('textarea', 'an-input mem-full'); ta.rows = 14; ta.value = r.text;
    const bar = el('div', 'dlg-bar');
    const no = el('button', 'an-btn an-btn--secondary', 'Close'); no.type = 'button';
    const yes = el('button', 'an-btn an-btn--primary', 'Save'); yes.type = 'button';
    bar.append(no, yes);
    body.append(ta, bar);
    let val = null;
    no.addEventListener('click', () => d.close());
    yes.addEventListener('click', async () => {
      try { val = await api(`/api/memory/${encodeURIComponent(item.id)}/full`, { method: 'PUT', body: { text: ta.value } }); toast('Saved. It applies from your next chat.'); d.close(); }
      catch (e) { toast(e.message); }
    });
    d.addEventListener('close', () => resolve(val));
    d.showModal();
    ta.focus();
  });
}

/** A design system (Claude: "Designs and decks can use a design system, so new work picks up your colors, fonts, and
 *  components", ha-17153992.txt:61): name, colours, fonts, corner radius, component rules. Resolves to the saved row. */
export function designSystemDialog(ds = null) {
  return new Promise((resolve) => {
    const cur = ds || { name: '', colors: { primary: '#134e45', accent: '#4fb585', background: '#ffffff', surface: '#f4f4f0', text: '#141615', muted: '#6a706d' },
      fonts: { heading: 'Inter', body: 'Inter', mono: 'JetBrains Mono' }, radius: '12px', notes: '', default: false };
    const { d, body } = shell(ds ? 'Edit design system' : 'New design system', { wide: true, sub: 'Pages, dashboards and slide decks made with it use these colours, fonts and rules.' });
    const form = el('form', 'pj-form ds-form');
    const lab = (t, input, help) => { const w = el('label', 'pj-field'); w.append(el('span', 'pj-label', t), input); if (help) w.appendChild(el('span', 'pj-help', help)); return w; };
    const name = el('input', 'an-input'); name.value = cur.name; name.maxLength = 60; name.required = true; name.placeholder = 'e.g. Arcnave brand';
    const colors = el('div', 'ds-colors');
    const cin = {};
    for (const k of ['primary', 'accent', 'background', 'surface', 'text', 'muted']) {
      const w = el('label', 'ds-color');
      const i = el('input'); i.type = 'color'; i.value = (cur.colors || {})[k] || '#888888'; cin[k] = i;
      w.append(i, el('span', '', k[0].toUpperCase() + k.slice(1)));
      colors.appendChild(w);
    }
    const fin = {};
    const fonts = el('div', 'ds-fonts');
    for (const k of ['heading', 'body', 'mono']) {
      const i = el('input', 'an-input'); i.value = (cur.fonts || {})[k] || ''; i.placeholder = k === 'mono' ? 'Code font' : `${k[0].toUpperCase() + k.slice(1)} font`; fin[k] = i;
      fonts.appendChild(i);
    }
    const radius = el('input', 'an-input'); radius.value = cur.radius || ''; radius.placeholder = 'e.g. 12px';
    const notes = el('textarea', 'an-input'); notes.rows = 5; notes.maxLength = 4000; notes.value = cur.notes || '';
    notes.placeholder = 'Components and rules, e.g. "Buttons: filled primary, 40 px tall. Cards: white on surface, 1 px line. Headings sentence case. Logo top left."';
    const def = el('input', 'an-toggle'); def.type = 'checkbox'; def.checked = !!cur.default;
    const defRow = el('label', 'pj-field pj-inline'); defRow.append(el('span', 'pj-label', 'Use by default for pages and decks'), def);
    const preview = el('div', 'ds-preview');
    const paint = () => {
      preview.style.cssText = `--p:${cin.primary.value};--a:${cin.accent.value};--bg:${cin.background.value};--s:${cin.surface.value};--t:${cin.text.value};--m:${cin.muted.value};--r:${radius.value || '12px'};font-family:${fin.body.value || 'inherit'}`;
      preview.innerHTML = '';
      const h = el('div', 'ds-prev-h', 'Heading'); h.style.fontFamily = fin.heading.value || 'inherit';
      const b = el('button', 'ds-prev-b', 'Button'); b.type = 'button';
      preview.append(h, el('div', 'ds-prev-t', 'Body text and a muted line.'), b, el('span', 'ds-prev-chip', 'Accent'));
    };
    form.addEventListener('input', paint);
    form.append(lab('Name', name), lab('Colours', colors), lab('Fonts', fonts, 'Font names; a page uses them if the font is on the computer or a font CDN is allowed (Web on).'),
      lab('Corner radius', radius), lab('Components and rules', notes), defRow, lab('Preview', preview));
    const bar = el('div', 'dlg-bar');
    const no = el('button', 'an-btn an-btn--secondary', 'Cancel'); no.type = 'button';
    const yes = el('button', 'an-btn an-btn--primary', 'Save'); yes.type = 'submit';
    bar.append(no, yes); form.appendChild(bar);
    body.appendChild(form);
    paint();
    let val = null;
    no.addEventListener('click', () => d.close());
    form.addEventListener('submit', async (e) => {
      e.preventDefault();
      const id = ds ? ds.id : 'ds_' + Math.random().toString(36).slice(2, 10);
      const colorsOut = {}; for (const k in cin) colorsOut[k] = cin[k].value;
      const fontsOut = {}; for (const k in fin) if (fin[k].value.trim()) fontsOut[k] = fin[k].value.trim();
      try { val = await api(`/api/design-systems/${id}`, { method: 'PUT', body: { name: name.value.trim(), colors: colorsOut, fonts: fontsOut, radius: radius.value.trim(), notes: notes.value, default: def.checked } }); d.close(); }
      catch (er) { toast(er.message); }
    });
    d.addEventListener('close', () => resolve(val));
    d.showModal();
    name.focus();
  });
}
