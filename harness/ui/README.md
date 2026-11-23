# Arcnave app (`ui/`) — side-bar design, 2026-11-16 evening

This folder now holds the second design (owner: like the Perplexity desktop app). The pond design described
further down is kept in `../ui-pond-20261116`; its notes on the harness routes, the safety screen, pictures and
the desktop shell still hold. Files: `js/main.js` (shell, side bar, palette, keys), `js/composer.js`,
`js/page.js` (a thread), `js/views.js` (Computer, Automations, Artifacts, Skills, a project), `js/settings.js`,
`js/state.js` (what is kept in localStorage), `js/ui.js` (menus, dialogs), `app.css`, `fonts.css`.
What was checked and what was not: `STATUS.md` in the Arcnave working folder. After a change, copy this folder
to `tools/arc-harness/ui` there.

---

# Arcnave app (`ui/`) — written from nothing on 2026-11-16

The app the Rust harness serves by itself: `GET /` is `index.html`, `GET /static/<path>` is a file of this folder.
One process, one port, no bridge, no Node, no framework, no build step. Owner's brief: "not a refurbished old version,
your own invention, must mingle with the Rust harness and be fast".

## The idea
A kulam, a still pond.
- **The pond** (`#/`): a Tamil greeting, one ask bar on still water (a canvas that draws only while a ring is alive).
  Example questions type themselves into the empty bar (Tamil, Tanglish, English); Tab takes the one on show. The last
  chats lie beside it as pebbles.
- **A page** (`#/c/<id>`): one chat, read top to bottom. A question is a heading, not a bubble. Under it: one line for
  the work (opens into the steps), a card when Arcnave needs an OK or an answer, the answer, the files it made.
  `[book p.12]` in an answer shows as a bookmark. Dots on the left edge jump between questions.
- **The shelf** (Ctrl+K): every chat, stacked like books; search, remove, the model's state, the memory.
- **The ask bar** is one element; it glides from the pond to the foot of the page (View Transitions).

## Files
| File | What |
|---|---|
| `index.html`, `app.css` | the page and every style (day pond / night pond) |
| `js/main.js` | the app: pond, ask bar, shelf, reader, theme, keys |
| `js/page.js` | a chat: turns built from saved records or from live events; follow-the-bottom; files |
| `js/api.js` | the only place that calls the harness |
| `js/md.js` | Markdown to safe DOM (allow-list), maths (KaTeX, loaded on first use), citations, streaming cut |
| `js/picture.js`, `widget.html` | a model-drawn picture in a locked frame, with the "not from your textbook" label |
| `js/pond.js`, `js/util.js`, `js/boot.js` | the water; helpers and icons; theme before first paint |
| `vendor/` | marked, KaTeX, `widgetkit.js` (the harness's picture kit, Arcnave.film; copied from `D:\arcnave\apps\web\js`) |
| `fonts/` | Onest, Source Serif 4, Noto Sans/Serif Tamil, JetBrains Mono (OFL, offline) |

## What it uses from the harness
`/health`, `/sessions`, `/sessions/<id>` (GET, DELETE, `/cancel`), `/v1/chat/completions` (start a run; its response
is read to the end, which keeps the run alive), `/events/<id>` (everything drawn comes from here), `/approve`,
`/ingest`, `/files`, `/memory`. Added to `src/api.rs` for this app: `/files`, `DELETE /sessions/<id>`,
`ARCNAVE_UI_DIR`, cache headers, the locked-frame header for `widget.html`, and the safety screen (`src/screen.rs`).

## Rules it keeps (D:\arcnave CLAUDE.md)
- **Screen first**: the harness runs the safety screen (`ARCNAVE_SCREEN_CMD`) before any model call and the app shows
  its fixed reply; if the screen cannot run, the message is refused (fail closed).
- **Label what is not from the book**: every picture carries the label.
- **Stay offline**: Web is off unless the user turns it on; nothing here loads from the internet (CSP `default-src 'self'`).
- Model text is untrusted: sanitised, and the page's CSP allows no inline script.

## Run (test instance)
Run `target/release/arc-harness.exe serve` from `D:\arcnave\harness` with `ARCNAVE_PORT=47921`, `ARCNAVE_UI_DIR`
pointing here and a data folder of its own (`ARCNAVE_DATA_DIR`); the old start script in Testing arcnaves was deleted
2026-11-22. Then open http://127.0.0.1:47921/ . `/?debug` puts the app object on `window.arcnaveApp`.

## Checked on 2026-11-16 (live, Qwen 4 Max preview, this laptop)
Ask from the pond, streamed answer with formula and table, steps, a second question in the same chat, a file the agent
wrote (chip, reader), an upload and a question about it (cited), a picture in the locked frame, reopen from the shelf,
stop, remove a chat, the injection test (fixed reply, model not called), day / night, 375 px wide.
First load: 118 KB over the wire, DOM ready in about 70 ms, 5 MB of JS heap; the app's own code is 113 KB.

## Not done / not checked
- The OK card and the question card (approval_request) are written but no run asked for one during the checks.
- A message added while it answers (queued) and a run's error line: written, not exercised.
- No sign-in: the harness answers only this computer (loopback, Origin and Host checked); `X-User` is not a login.
- Folders on this computer (the desktop app's "work in a folder"), projects, chat titles by the model, rename, pin,
  feedback buttons, the source-page viewer: the Python bridge has them, this API does not yet.
- An agent-made `.html` file opens with scripts off (the `/files` route sends `Content-Security-Policy: sandbox`).
- The safety screen is still the Python module run as a command (about 0.5 s, beside the chat's set-up); a Rust port
  with the Python outputs as fixtures would remove the Python step.
- A new chat's first message took about 3 s from send to `session_start` (measured twice: 2.9 s and 3.0 s), before
  the model is called; the time goes in the harness's set-up of a new chat (its workspace and sandbox), not in the app.
  Not measured: the same wait for a later message in a chat.

## In the desktop app (2026-11-16, owner: "desktop-la podu")
The desktop app runs COPIES, so after any change here copy three things to `D:\arcnave\tools\arc-harness\`
(git-ignored): `target\release\arc-harness.exe`, this `ui\` folder, and `tools\screen_cli.py`.
- `apps\desktop\local.cjs`: when the Rust harness starts and `tools\arc-harness\ui\index.html` + `screen_cli.py`
  exist, it sets `ARCNAVE_UI_DIR`, `ARCNAVE_SCREEN_CMD`, `ARCNAVE_SAFETY_PATH` and starts NO bridge. `config.json`
  `"local": {"ui": "old"}` (or a missing ui folder, or the Python fallback) gives the bridge and the old UI as before.
- `apps\desktop\main.cjs`: the window loads `http://127.0.0.1:47900/`; the harness's per-launch token and
  `X-User: owner` are added to that window's requests in the main process (the page never holds the token), so the
  harness still refuses every other program on this computer (checked: 401 without the token).
- The bar is the window's title bar (`html.desktop`: drags the window, keeps clear of the window buttons); the window
  buttons take the pond's colour (`setTheme('pond-light' | 'pond-dark')`).
- Checked by running the app from source with the saved Qwen 4 Max config: the pond, the shelf with the owner's older
  chats, a question answered in 9 s, the injection test blocked in 3.6 s, a model error shown on the page.
- Older chats (made through the bridge) open and read; their files do not show (the bridge named a chat's workspace
  after its thread, this app after its session). Folder picking, the VM switch pill, rename / pin, projects are not
  in this app.
- The installer was rebuilt (`apps\desktop\dist\Arcnave-Setup-0.1.0.exe`); installing it is the owner's step.
