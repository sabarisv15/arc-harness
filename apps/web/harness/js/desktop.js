// Desktop app glue (desktop/preload.cjs exposes window.arcnaveDesktop). In a browser `desktop` is null and every helper
// falls back, so web/harness stays one code base. Folders: the user picks a local folder; chats started there carry its
// path as `folder`, and the sidebar groups them under it (as Claude's desktop app groups sessions by folder).
import { store, el, menu, toast } from './util.js';
import { icon } from './icons.js';
import { getTheme } from '../../brand/js/theme.js';

// ARCNAVE 2026-11-07: the Android app (android/app, WebView) exposes the same object with platform 'android' for the
// VM switch only. Folders, the title bar overlay and "Disconnect" are laptop things, so `desktop` stays null there.
const host = window.arcnaveDesktop || null;
export const isAndroidApp = !!host && host.platform === 'android';
export const desktop = host && !isAndroidApp ? host : null;

export function initDesktop() {
  if (isAndroidApp) {
    const root = document.documentElement;
    root.classList.add('is-android-app');
    const sync = () => host.setTheme && host.setTheme((root.dataset.theme === 'dark' ? 'dark' : 'light') + (document.querySelector('dialog[open]') ? '-dim' : ''));
    dimSync = sync;
    new MutationObserver(sync).observe(root, { attributes: true, attributeFilter: ['data-theme'] });
    sync();
    return;
  }
  if (!desktop) return;
  const root = document.documentElement;
  root.classList.add('is-desktop', 'os-' + desktop.platform);
  // the preference goes too: the app sets the native theme from it, so the window buttons' hover shows (main.cjs theme:set)
  const sync = () => desktop.setTheme((root.dataset.theme === 'dark' ? 'dark' : 'light') + (document.querySelector('dialog[open]') ? '-dim' : ''), getTheme());
  dimSync = sync;
  new MutationObserver(sync).observe(root, { attributes: true, attributeFilter: ['data-theme'] });
  // Light -> System can leave data-theme unchanged while the native theme is still forced; theme.js says when the choice changes
  document.addEventListener('arcnave:themepref', sync);
  sync();
  if (desktop.setKeepAwake && store.get('keepAwake', false)) desktop.setKeepAwake(true);
  // quick ask (Settings > General > System): the shortcut is registered again at every start; main.js opens a new chat
  if (desktop.setQuickAsk && store.get('quickAsk', false)) desktop.setQuickAsk(true).then((ok) => { if (!ok) store.set('quickAsk', false); });
  if (desktop.onQuickAsk) desktop.onQuickAsk(() => document.dispatchEvent(new CustomEvent('arcnave:quickask')));
}

/** Folders the user opened, newest first: [{path, name}]. */
export function folders() { return store.get('folders', []); }

export function rememberFolder(f) {
  const list = folders().filter((x) => x.path !== f.path);
  list.unshift({ path: f.path, name: f.name });
  store.set('folders', list.slice(0, 20));
}

export function forgetFolder(p) { store.set('folders', folders().filter((x) => x.path !== p)); }

export function folderName(p) {
  if (!p) return '';
  const known = folders().find((x) => x.path === p);
  return known ? known.name : p.split(/[\\/]/).filter(Boolean).pop() || p;
}

/** Top-right VM switch (desktop app with the VM backend): on = VM + Arcnave + tunnel; off = close the tunnel, or stop
 *  the VM (desktop/vm.cjs; the app asks before stopping, the VM is shared). null when there is no VM backend. */
export function vmSwitch() {
  const desktop = host;                        // the Android app has the VM switch too (no tunnel there)
  if (!desktop || !desktop.vm) return null;
  const b = el('button', 'tb-vm'); b.type = 'button';
  b.hidden = true;
  let s = { state: 'none' };
  const LABEL = { on: 'VM on', off: 'VM off', starting: 'Turning on…', stopping: 'Stopping…', reconnecting: 'Reconnecting…', error: 'Reconnect' };
  const render = (next) => {
    s = next;
    b.hidden = s.state === 'none';
    b.dataset.state = s.state;
    b.textContent = '';
    b.append(el('span', 'tb-vm-dot'), el('span', 'tb-vm-label', LABEL[s.state] || 'VM'));
    b.dataset.tip = s.step || '';
    b.setAttribute('aria-label', `VM: ${LABEL[s.state] || s.state}${s.step ? '. ' + s.step : ''}`);
  };
  b.addEventListener('click', () => {
    if (s.state === 'off' || s.state === 'error') { desktop.vm.start(); render({ state: 'starting', step: 'Checking the VM' }); return; }
    if (s.state === 'starting' || s.state === 'stopping' || s.state === 'reconnecting') { toast(s.step || 'Working…'); return; }
    menu(b, [
      ...(isAndroidApp ? [] : [{ label: 'Disconnect', hint: 'Close the tunnel. The VM keeps running.', icon: 'wifiOff', onClick: () => desktop.vm.stop('tunnel') }]),
      { label: 'Stop the VM…', hint: 'Turn the VM off. Asks first: other sessions may use it.', icon: 'square', danger: true, onClick: () => desktop.vm.stop('vm') },
    ], { align: 'end', cls: 'menu-modes' });
  });
  desktop.vm.onState(render);
  desktop.vm.status().then(render);
  render(s);
  return b;
}

export async function pickFolder() {
  if (!desktop) return null;
  const f = await desktop.pickFolder();
  if (f) rememberFolder(f);
  return f;
}

let dimSync = null;
/** A dialog opened or closed: the window buttons (title bar overlay) take the backdrop's dim colour, or come back. */
export function syncTitleBar() { if (dimSync) setTimeout(dimSync); }
