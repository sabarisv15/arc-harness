// Settings: one dialog, a list of pages on the left. Every control here changes something real: a preference kept on
// this computer (state.js), the harness's memory, or the desktop shell.
import { h, icon, toast, baseName } from './util.js';
import { dialog, toggle, select, confirmBox } from './ui.js';
import { db, EFFORTS, skillTitle, skillBlurb, skillIcon , MODEL_NAME } from './state.js';
import * as api from './api.js';

const TABS = [['general', 'gear', 'General'], ['keys', 'keyboard', 'Keyboard Shortcuts'], ['skills', 'plug', 'Skills'], ['memory', 'brain', 'Memory'], ['library', 'books', 'Library'],
  ['permissions', 'shield', 'Permissions'], ['notifications', 'bell', 'Notifications'], ['computer', 'sliders', 'Working'], ['model', 'spark', 'Model'], ['about', 'info', 'About']];

const KEYS = [
  ['New chat', 'Start a new chat', 'Ctrl + N'], ['Focus prompt', 'Move the cursor to the prompt input', 'Ctrl + K'],
  ['Toggle incognito', 'Turn incognito mode on or off', 'Ctrl + ;'],
  ['Open settings', 'Open the settings screen', 'Ctrl + ,'], ['Search chats', 'Open the search palette', 'Ctrl + E'],
  ['Toggle sidebar', 'Show or hide the sidebar', 'Ctrl + .'], ['Back', 'Go back in navigation history', 'Ctrl + ['], ['Forward', 'Go forward in navigation history', 'Ctrl + ]'],
  ['Previous chat', 'Select the previous chat in the sidebar', 'Ctrl + Up'], ['Next chat', 'Select the next chat in the sidebar', 'Ctrl + Down'],
  ['Send', 'Send the message', 'Enter'], ['New line', 'Add a line to the message', 'Shift + Enter'], ['Stop', 'Stop the answer (when the input is empty)', 'Esc'], ['Focus prompt', 'Move the cursor to the prompt input', '/']];

const row = (ic, title, sub, control) => h('div', { class: 'set-row' }, ic ? h('i', {}, icon(ic, 18)) : null, h('div', {}, h('b', { text: title }), sub ? h('small', { text: sub }) : null), control || null);
const head = (t, lead) => [h('h2', { text: t }), lead ? h('p', { class: 'set-lead', text: lead }) : null];
const sub = (t) => [h('h3', { text: t }), h('div', { class: 'set-rule' })];

let openDlg = null;

export function openSettings(app, tab = 'general') {
  if (openDlg) { openDlg.show(tab); return; }
  const pane = h('div', { class: 'set-pane' });
  const nav = h('div', { class: 'set-nav' }, h('div', { class: 'set-title', text: 'Arcnave — Settings' }));
  const btns = {};
  for (const [id, ic, label] of TABS) { btns[id] = h('button', { class: 'set-tab', type: 'button', 'aria-label': label, onclick: () => show(id) }, icon(ic, 17), h('span', { text: label })); nav.append(btns[id]); }
  const d = dialog({ body: h('div', { class: 'set' }, nav, pane), cls: 'settings', onClose: () => { openDlg = null; } });
  d.body.style.padding = '0'; d.body.style.overflow = 'hidden';
  const closeBtn = () => h('button', { class: 'ib set-close', type: 'button', 'aria-label': 'Close settings', onclick: d.close }, icon('x', 18));

  const pages = {
    general() {
      const dk = window.arcnaveDesktop;
      return [...head('Appearance'), h('div', { class: 'set-rule' }),
        row('sun', 'Theme', 'Choose how Arcnave looks on this device.', select(db.prefs.theme, [['light', 'Light'], ['dark', 'Dark'], ['system', 'System']], (v) => app.setTheme(v))),
        ...sub('System'),
        row('bolt', 'Keep computer awake', dk ? 'Prevents your computer from sleeping while Arcnave is running. The display may still turn off.' : 'Only in the desktop app: a browser tab cannot keep the computer awake.',
          dk ? toggle(db.prefs.awake, (on) => { db.pref('awake', on); try { dk.setKeepAwake(on); } catch (e) { toast('This version of the desktop app cannot do that.'); } }, 'Keep computer awake') : h('span', { class: 'tag', text: 'Desktop app' }))];
    },
    keys() {
      return [...head('App shortcuts'), h('div', { class: 'set-rule' }), ...KEYS.map(([t, s, k]) => row(null, t, s, h('div', { class: 'keycap', text: k })))];
    },
    skills() {
      const names = (app.health && app.health.skills) || [];
      return [...head('Skills', 'Ready-made ways of working that Arcnave can pick up.'),
        h('div', { class: 'set-box' }, ...(names.length ? names.map((n) => row(skillIcon(n), skillTitle(n), skillBlurb(n), toggle(app.composer.skills.has(n), () => app.composer.toggleSkill(n), 'Use ' + n))) : [row('spark', 'No skills found', 'The harness is not answering, or none are installed.')])),
        h('p', {}, h('button', { class: 'btn', type: 'button', onclick: () => { d.close(); app.go('#/skills'); } }, 'Open the Skills page', icon('right', 15)))];
    },
    memory() {
      const list = h('div', {}, h('p', { class: 'set-lead', text: 'Opening…' }));
      const count = h('span', { class: 'tag', text: '…' });
      const find = h('input', { class: 'field', type: 'search', placeholder: 'Search', 'aria-label': 'Search memories', style: 'width:200px;height:34px' });
      const input = h('input', { class: 'field', type: 'text', placeholder: 'Add something to remember, e.g. “I am in Class 10, Tamil medium”', 'aria-label': 'Something to remember' });
      let facts = [];
      const draw = () => {
        const q = find.value.trim().toLowerCase();
        const shown = facts.filter((f) => !q || f.toLowerCase().includes(q));
        count.textContent = String(facts.length);
        list.replaceChildren(...(shown.length ? shown.map((f) => h('div', { class: 'mem' }, h('p', { text: f }),
          h('button', { class: 'ib sm', type: 'button', 'aria-label': 'Delete this memory', 'data-tip': 'Delete', onclick: async () => { try { await api.send('POST', '/memory', { forget: f.replace(/ \([^()]*\)$/, '') }); toast('Forgotten.'); load(); } catch (e) { toast('Could not delete: ' + e.message); } } }, icon('trash', 15))))
          : [h('p', { class: 'set-lead', style: 'padding:14px', text: facts.length ? 'Nothing matches.' : 'Nothing yet. Arcnave keeps short notes here about you and your work, on this computer only.' })]));
      };
      const load = async () => {
        let text = '';
        try { text = String(await api.get('/memory')); } catch (e) { list.replaceChildren(h('p', { class: 'ans-note bad', text: 'Memory could not be read: ' + e.message })); return; }
        facts = text.split('\n').map((l) => l.trim()).filter((l) => /^[-*•] /.test(l)).map((l) => l.replace(/^[-*•] +/, ''));
        if (!facts.length && text.replace(/^#.*$/gm, '').trim()) facts = text.split(/\n{2,}/).map((x) => x.replace(/^#.*$/gm, '').trim()).filter(Boolean);
        draw();
      };
      const add = async () => { const v = input.value.trim(); if (!v) return; try { await api.send('POST', '/memory', { fact: v }); input.value = ''; toast('Remembered.'); load(); } catch (e) { toast('Could not save: ' + e.message); } };
      input.addEventListener('keydown', (e) => { if (!e.isComposing && e.key === 'Enter') add(); });
      find.addEventListener('input', draw);
      load();
      return [...head('Memory'),
        h('div', { class: 'set-box' },
          row(null, 'Use memory', 'Use what Arcnave remembers to answer future questions, and let it add to it. Incognito turns this off for one chat.', toggle(db.prefs.memory, (on) => db.pref('memory', on), 'Use memory'))),
        h('div', { class: 'mem-top' }, h('h2', { text: 'Memories' }), count, find,
          h('button', { class: 'btn sm', type: 'button', style: 'color:var(--danger)', onclick: async () => { if (!facts.length || !(await confirmBox({ title: 'Delete all memories?', text: 'Arcnave will forget all ' + facts.length + ' notes. This cannot be undone.', ok: 'Delete all' }))) return; for (const f of facts) { try { await api.send('POST', '/memory', { forget: f.replace(/ \([^()]*\)$/, '') }); } catch (e) { /* keep going */ } } toast('All memories deleted.'); load(); } }, icon('trash', 14), 'Delete all')),
        h('div', { class: 'set-rule' }), list,
        h('div', { style: 'display:flex;gap:8px;margin-top:14px' }, input, h('button', { class: 'btn dark', type: 'button', onclick: add }, 'Remember'))];
    },
    library() {
      const box = h('div', { class: 'set-box' }, row('books', 'Opening your library…', ''));
      api.get('/docs').then((r) => {
        const docs = r.documents || [];
        box.replaceChildren(...(docs.length ? docs.map((x) => row('note', baseName(x.doc), x.chunks + ' searchable parts',
          h('button', { class: 'btn sm', type: 'button', onclick: () => { d.close(); app.go('#/'); app.composer.setText(`From “${baseName(x.doc)}”: `); } }, 'Ask about it'))) : [row('books', 'Your library is empty', 'Files you attach to a chat are read and added here.')]));
      }, (e) => box.replaceChildren(row('books', 'The library could not be opened', e.message)));
      return [...head('Library', 'Books and documents Arcnave can search and cite. Attach a file in any chat to add it.'), box];
    },
    permissions() {
      const hl = app.health;
      return [...head('Permissions'), h('div', { class: 'set-rule' }),
        row('globe', 'Web access', hl && hl.offline_mode ? 'This computer is set to offline mode: Web stays off.' : 'Start new messages with Web on. You can still switch it for each message beside the send button.', toggle(db.prefs.web, (on) => { db.pref('web', on); app.composer.web = on; app.composer.paint(); }, 'Web access')),
        row('folder', 'Local file system access', 'Arcnave works in a folder only after you choose it from the + menu. It asks before risky actions.', h('span', { class: 'tag ok', text: hl && /native/i.test(hl.sandbox || '') ? 'Enabled' : 'Sandboxed' })),
        row('term', 'Sandbox', (hl && hl.sandbox) || 'Unknown', null),
        row('brain', 'Memory', 'Let Arcnave use and add to its memory.', toggle(db.prefs.memory, (on) => db.pref('memory', on), 'Memory'))];
    },
    notifications() {
      const can = 'Notification' in window;
      return [...head('Notifications'),
        h('div', { class: 'set-box' },
          row('bell', 'Activity and updates', can ? 'Get a desktop notification when a task finishes while you are looking elsewhere.' : 'This window cannot show desktop notifications.',
            can ? toggle(db.prefs.notify && Notification.permission === 'granted', async (on) => {
              if (on && Notification.permission !== 'granted') { const p = await Notification.requestPermission(); if (p !== 'granted') { toast('Notifications are blocked for Arcnave in this window.'); db.pref('notify', false); show('notifications'); return; } }
              db.pref('notify', on);
            }, 'Activity notifications') : null),
          row('note', 'Needs your answer', 'A note inside the app when a task is waiting for you. Always on.', h('span', { class: 'tag ok', text: 'On' })))];
    },
    computer() {
      return [...head('Working', 'How Arcnave thinks and takes your messages.'),
        h('div', { class: 'set-box' },
          row(null, 'Thinking', 'How much Arcnave thinks and checks. Deeper is slower.', select(db.prefs.effort, EFFORTS, (v) => { db.pref('effort', v); app.composer.effort = v; app.composer.paint(); })),
          row(null, 'Queue messages while Arcnave works', 'Follow-ups are held until the current task finishes. Turn off to hand each one to the running task right away.', toggle(!db.prefs.sendNow, (on) => db.pref('sendNow', !on), 'Queue messages')),
          row(null, 'Folders', db.folderList.length ? db.folderList.map((f) => f.path).join('  ·  ') : 'No folder chosen yet.', db.folderList.length ? h('button', { class: 'btn sm', type: 'button', onclick: () => { db.folderList = []; db.save('folderList'); show('computer'); } }, 'Forget list') : null))];
    },
    model() {
      const hl = app.health;
      const box = h('div', { class: 'set-box' },
        row('spark', MODEL_NAME, hl ? 'Runs on ' + hl.model : 'The harness is not answering.', h('span', { class: 'tag ' + (hl && hl.ok ? 'ok' : 'bad'), text: hl && hl.ok ? 'Ready' : 'Not answering' })),
        row('shield', 'Offline mode', hl && hl.offline_mode ? 'On: nothing leaves this computer.' : 'Off: the Web switch decides, message by message.', null),
        row('clock', 'Open chats', hl ? String(hl.sessions) : '–', h('button', { class: 'btn sm', type: 'button', onclick: async () => { await app.checkHealth(); show('model'); toast('Checked.'); } }, 'Check again')));
      return [...head('Model', 'The model is chosen in the harness configuration on this computer (config.desktop.yaml), not here.'), box,
        h('div', { class: 'set-note' }, icon('info', 17), h('span', { text: 'To change the model, edit the configuration file and restart Arcnave.' }))];
    },
    about() {
      return [...head('About'), h('div', { class: 'set-rule' }),
        row('info', 'Arcnave', 'The super intelligent library. This screen is served by the Arcnave harness on this computer.'),
        row('layout', 'Interface', 'Build of 16 Nov 2026 · no data leaves this computer unless Web is on.'),
        row('books', 'Open fonts', 'Onest, Source Serif 4, Noto Sans/Serif Tamil, JetBrains Mono (SIL Open Font License).')];
    },
  };

  function show(id) {
    if (!pages[id]) id = 'general';
    for (const k in btns) btns[k].classList.toggle('on', k === id);
    pane.replaceChildren(closeBtn(), ...pages[id]().flat().filter(Boolean));
    pane.scrollTop = 0;
  }
  openDlg = { show };
  show(tab);
}
