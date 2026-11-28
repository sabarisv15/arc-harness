# Arcnave in Chrome

A Chrome extension (Manifest V3) that lets the Arcnave desktop app work in **your own Chrome**: open tabs, read pages,
click, type and take screenshots, the way Claude in Chrome does (Claude Help Center, "Get started with Claude in
Chrome"). The app's built-in browser can do the same things without the extension. This one is for work on pages you
already have open, with the accounts you are already signed in to.

## Load it (unpacked)

1. Open `chrome://extensions` in Chrome.
2. Turn on **Developer mode** (top right).
3. Click **Load unpacked** and choose this folder (`D:\arcnave\apps\chrome-extension`).
4. Pin it: puzzle-piece icon, then the pin next to **Arcnave in Chrome**.

## Pair it with the app

The Arcnave desktop app must be open. It runs a small local server (the *browser broker*) on `127.0.0.1`, by default
port 47910.

1. In the Arcnave app, open the browser settings and copy the **address** and the **pairing code**
   (preload `arcnaveDesktop.browser.pairingInfo()` gives `{url, token}`).
2. Click the extension's icon, paste both, then click **Pair**. The status turns to **Connected**.

The extension only accepts an address on this computer (`127.0.0.1`, `localhost` or `[::1]`), so the pairing code is
never sent anywhere else. A new code is made each time the app starts: pair again after a restart.
**Disconnect** forgets the pairing.

## What it can do

The same actions as the app's built-in browser (target `"chrome"` in the broker's `POST /browser`):

| Action | What happens |
|---|---|
| `navigate {url}` | opens an http/https address in the agent's tab (never `file:`, `chrome:` and so on) |
| `back`, `forward`, `reload` | as the toolbar buttons |
| `screenshot` | a PNG of the visible page, at most 1280 px wide, with `width`, `height`, `scale` |
| `click {x, y}` or `{ref}` | a real mouse click (DevTools protocol), at screenshot pixels or on an element from `read_page` |
| `type {text}` | types at the caret |
| `key {keys}` | keys like `Enter`, `Tab`, `ctrl+a`, `shift+Tab Tab` |
| `scroll {direction, amount, x?, y?}` | mouse-wheel scroll |
| `read_page`, `find {query}`, `get_text` | the page's text and the elements it can act on, each with a `ref` |
| `tabs_list`, `tab_new {url}`, `tab_select {id}`, `tab_close {id}` | tabs; tabs the agent opens go in a green **Arcnave** tab group |

When the agent has no tab of its own yet, it uses the tab you are looking at.

## What it will not do

- **Your sign-ins are yours.** The extension uses the accounts you are already signed in to. It never signs you out,
  never clears cookies or site data, and never changes account settings. The agent must not do any of that either.
- It never types into a password, payment-card or one-time-code field. When a page asks you to sign in, the agent is
  told to ask you to sign in yourself.
- The first time the agent opens or acts on a site, the Arcnave app asks you: **Allow once**, **Always allow** or
  **Don't allow**. Sites you always allow can be removed in the app's settings.
- While it acts, Chrome shows "Arcnave in Chrome started debugging this browser". Clicking **Cancel** on that bar stops
  the agent in Chrome until you press **Let Arcnave use Chrome again** in the extension's popup.

## Record a workflow

As in Claude in Chrome ("Record a workflow": click the record icon, do the steps, stop, save it): open the popup on the
page the task starts from and press **Record**. Do the steps in that tab (tabs you open in the same window are
recorded too); the toolbar icon shows **REC**. Open the popup again and press **Stop recording**, name it and **Save**.
The recording goes to the Arcnave app (it needs the pairing), which keeps it with the built-in browser's recordings in
`workflows.json`; rename or delete it there. While you record, the agent does not use Chrome.

What is recorded: clicks (the element's role, name and a CSS selector, and the page address), what you typed in each
field (one step when you leave the field or press Enter / Tab), choices in drop-downs, Enter / Tab / Escape and
shortcut keys, and pages you open from the address bar, back / forward and reload. Typing in a password, payment-card
or one-time-code field is recorded only as "<the user types their secret here>", never the text.

## Permissions and why

| Permission | Used for |
|---|---|
| `tabs`, `tabGroups` | open, switch and close tabs, and keep the agent's tabs in their own group |
| `scripting` | read the page's text and its elements |
| `debugger` | real clicks, typing, keys and screenshots (Chrome DevTools Protocol) |
| `storage` | the pairing (address + code) and the status shown in the popup |
| `alarms` | restart the connection if Chrome stopped the extension's background worker |
| `webNavigation` | while you record a workflow: the pages you open from the address bar, back / forward and reload |
| host access to all sites | read and act on the pages you let it use, and reach the app on `127.0.0.1` |

## Not included

Scheduled tasks, shortcuts typed with "/" and the side-panel chat of Claude in Chrome are not part of this
extension. Reading the browser console and network requests is not either.

## Test

`apps/desktop/test/chrome-extension.test.cjs` loads this folder into a headless Chrome with a throwaway profile
(Chrome DevTools protocol `Extensions.loadUnpacked`) and runs every action against a local test page, then records a
workflow (Record, clicks and typing as real input events, a password field, Stop, Save) and reads it back from the
broker.
