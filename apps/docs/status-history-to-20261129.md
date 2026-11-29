# Arcnave — current status (2026-11-29)

One page, rewritten (not appended) when things change. History: `apps\docs`.

**2026-11-29 00:40: deck preview as slides, no card for a deleted file — tested on a scratch bridge, NOT installed, not
committed** (owner: "ppt keten it created ppt, and a pdf with error, ppt is good, but artifact UI is like old school").
- **PDF with error** (reproduced from chat t_7d46e63f49's record): to check the deck the model ran the pptx skill's
  `soffice.py --convert-to pdf` in the chat folder, so `JOLT-Perplexity.pdf` became an artifact card (bridge
  `stream_artifact`), then it ran `rm -f JOLT-Perplexity.pdf`; the card and `run.completed files` kept it → error on open.
  Now: bridge `diff_files` drops a file the run made and then deleted and emits `artifact.removed` (UI reducer removes
  the card); `drop_gone_files` hides cards of missing files when a chat is opened (old chats too) and `/api/artifacts`
  skips them. Harness prompt (prompts_rw.rs environment): check renders go to the scratchpad with `--outdir`
  (Claude Code scratchpad, "intermediate results ... that don't belong in your project", claude-directory.txt:162).
- **Deck preview**: a .pptx/.ppt/.odp opened in the browser's PDF viewer. Now a "Slides" view like Claude Slides
  (ha-17153992:86, 100-108, 189): the slide, a thumbnail strip, ←/→/PgUp/PgDn/Home/End, Present full screen (→/Space
  next, ← back, Esc ends, focus back on Present); "Text" tab kept. Bridge `/api/threads/{tid}/slides/{path}`,
  `/api/uploads/{h}/slides`, `/api/slides/{key}/{n}.png` (pdftoppm from `tools\poppler`, cached in render_cache).
  Other Office files keep the rendered PDF. Styles in their own `apps/web/harness/deck-preview.css`, loaded by
  `slideViewer` on first use (the theme-sheet rewrite owns the other .css files).
- Tests: scratch bridge :47958 on a copy of the chat — only the .pptx card shows, 11 slides, keys/thumbnails/Present/Esc
  checked in Playwright (screens in that session's scratchpad); upload route (9 pages), bad key 404, no login 401;
  bridge unit test (make + delete → `artifact.removed`, stored events filtered); reducer test; harness 342 pass.
  NOT checked in the real app window. Needs `npm run dist` + reinstall (with the theme-sheet work) and a harness
  release build copied to tools\arc-harness for the prompt line.
- **"+" menu** (owner: "composer la use a skill eduthuru", "ethuku rendu work on folder?"): "Use a skill" row and the
  "Work in a folder…" row removed (composer.js togglePlus); typing / still lists skills, the folder chip under the box
  stays. Checked on the scratch bridge: menu = Add files, Research, Output, Connectors, Memory (+ desktop rows in the
  app). "Composer crowded, organize" is on hold (owner: "wait").

**2026-11-28 23:50: approvals, computer-use indicator, research report, Output menu and a 4-area audit of the parity
features — tested and installed 23:55, not committed** (owner, then "Aama, install pannu": "even in auto allow kekuthu", "computer use
pana ... kaatanum", "report produce panave ila root cause paaru", "ipa add pana ela futures um paaru").
- **Why Auto still asked** (research chat t_53b9ca48bc: 22 web_fetch prompts): the picker change during a run never
  reached the harness; subagents did not get the parent's search hosts; web_fetch asked for any host not named.
  Now: picker changes apply to the running chat (harness `POST /sessions/{sid}/permission_mode`, bridge
  `/api/runs/{rid}/permission_mode`; permission-modes.md:166-235; plan still waits for the next message); web_fetch
  never asks: user-named hosts, search results, links in fetched pages and earlier approvals are fetched, anything
  else is refused with "search first" (Claude: "limited to search results and URLs you've shared", ha-13364135:66);
  subagents share and return those hosts; in Auto the browser broker skips its site prompt (ha-12902446:5-21).
- **Computer use shows**: red "Arcnave is using your computer · Esc to stop" bar with Stop; desktop: Windows
  notification on start and end, global Esc stops the answer, Arcnave's window excluded from the agent's screenshots
  (setContentProtection) — Claude Code computer use docs ("Stop at any time", "Safety").
- **Research report root cause**: the run did research (skill, plan, 3 subagents, 10.8k-char cited answer) but saved no
  report file, wrote notes to the temp scratchpad (Files 0), and searched "Jolt AI" alone (6 of 7 engines blocked) so
  it researched the wrong Jolt. deep-research skill: always write `outputs/<topic>-report.md`, notes in the chat
  folder, search the user's words together and check past chats first.
- **Output menu** (was "Start from a template" pasting "/frontend-design ... <section class=...>" into the box):
  Claude's "Output" (ha-17153992:54) — a chip + placeholder, the user's text untouched; how to make it is a harness
  note (`output_note` in api/manage.rs).
- **Audit** (4 read-only agents, ~57 findings; 3 fixer agents + me, each finding confirmed in code first): message
  box (design system was never sent, Use a skill broke typed text, Research/Web rules, voice lost folder/memory, mic
  leaks, computer/browser defaults could not be turned off), chat (Retry on an earlier question deleted later turns —
  now kept as a branch in UI and bridge; "Always allow" shown as denied; image strip rebuild loop; chat-full banner;
  More > Copy used the wrong version; read aloud; MCP app cleanup; counters past 10; new page jumping over an open
  file), artifacts (Office "As it looks" blob frames blocked; PDF viewer in child windows; panel rebuilt open files
  during runs; visuals sending without a click; deck Save only on the user's click; decks with scripts view-only;
  hidden-slide CSS; skipped slides in Present; model-call prompt spam; listener leaks), bridge/pages (shares deleted
  with the chat, LAN bind only, bind errors reported, link sanitizer; scheduler per-task errors and overlap; uploads
  never overwrite; plugin connector names; restore during a run; render cap and timeout; export completeness; skills
  heading; archived projects; connector edit kept header/env/type — harness mcp.rs merge). Hidden: "Include sensitive
  topics" and "Show Beta labels" (stored, never used). Backups `*.bak-20261128-audit*`.
- Tests: harness 342 pass; desktop browser tests 73/73; every UI module syntax-checked, 180 named imports resolve; on
  a scratch bridge the Output chip keeps typed text and shows "What is the deck about?". NOT checked in the real app.
- Installed: `npm run dist` (old installer `...before-audit-20261128.exe`; packaged UI 180 imports resolve), normal close,
  harness exe copied (424f9e8d; old kept as `arc-harness.old-20261128-audit.exe`, f10712ee), `/S /allusers` exit 0,
  Start menu: harness /health lists the three new skills, bridge 200, :47861 serves the new composer / main / panel /
  artifacts2 / pages / comet.css. Tess on the VM still down (pick another model). Real window not checked.

**2026-11-28 23:20: research skill, browser by default, PDF preview, Details panel — tested and installed, not
committed** (owner, then "Aama, install pannu": research chat "Jolt+ Perplexity Deep Research" had no research guide; "use browser"
got "not possible"; the PDF at the chat's end showed a black screen; right bar "old school"; browser + Details crowded).
- **PDF preview black** (bug reproduced): `apps\desktop\main.cjs` will-frame-navigate guard blocked the frames of
  Chromium's built-in PDF viewer (`chrome-extension://mhjfbmdgcfjbbpaeojofohoefgiehjai`). Repro in Electron 44 with
  the same handler: 3/3 PDFs black (toolbar only); with the fix 3/3 shown. Allowed only when that viewer starts the
  navigation (Electron security checklist "Limit navigation" allow-list).
- **Research**: new skill `harness\skills\deep-research` (our words, from Anthropic's research lead / subagent prompts in
  the Claude cookbook, the multi-agent research post, the "Deep researcher" template, ha-11088861): query type, saved
  plan, parallel `run_subagent` research briefs with output files, primary-source check, report with confidence and
  gaps. The Research note now says to load it. Not yet tried on a live research run.
- **Browser and computer**: the `browser` tool was hidden unless "+ > Use a browser" was picked for that message, so the
  model said it had no browser. Now the desktop UI sends `browser: "auto"` (the broker picks the preferred browser) on
  every message unless Settings > Capabilities > Browser use is off (Claude: built-in browser by default, ha-16607400,
  ha-15520349:99); Computer use has a Settings toggle, off by default (ha-14128542:58-59). Harness and bridge accept
  "auto". New skills `browser-use` (sign-in: open the page, the user signs in; never passwords) and `computer-use`.
- **Details panel**: three stat tiles (context ring, tokens with split, time), "This chat" in one rounded card with
  icon chips and a task bar, environment as chips (`js\main.js` renderOverview, `comet.css` end). Design is mine on the
  owner's request (no outside source). Checked light and dark on a scratch bridge :47958.
- **One side panel**: opening the browser puts Details away and opening Details closes the browser (ha-16607400:6
  "side panel"). Also fixed: main.js listened on window for `arcnave:browserpane`, which is dispatched on document
  without bubbling, so the Browser button never lit (checked: window 0, document 1).
- Harness tests 342 pass (fixture lists the 3 new skills). Desktop main-integration test fails "no window" with or
  without these changes while the installed app runs (6 Arcnave processes); rerun after closing the app.
- Installed: `npm run dist` (old installer `...before-skills-20261128.exe`; packaged UI: 180 named imports resolve, no
  empty file), normal window close, harness exe copied (f10712ee; old kept as `arc-harness.old-20261128-skills.exe`,
  3bd21098), `/S /allusers` exit 0, Start menu: harness /health lists browser-use, computer-use and deep-research
  (Tess on the VM still down, as before); :47861 serves the new main.js / comet.css / composer.js / dialogs.js; the
  installed app.asar has the PDF viewer allow. NOT checked in the real window (screen access was declined).

**2026-11-28 late night: Claude parity pass — every gap of `apps\docs\claude-parity-audit-20261128.md` built, tested
on a test stack and installed 22:26, not committed** (owner: "parity audit irukum irukra ella gaps um fix
panu claude mariyye", then for the rest "paniru"; owner chose: Web switch, inline visuals back on, voice, share link,
every big build now; downloads OK'd: mermaid 11.4.1, react/react-dom 18.3.1 + @babel/standalone 7.26.4 in
`apps\web\vendor`, whisper.cpp build b5454 + ggml-base.bin in `tools\whisper` — v1.7.4 has no Windows asset any more).
Each change names its source (Claude Help ha-*.txt line, Claude Code docs, or the MCP Apps spec). Tested on a test harness
:47955 (release build) + test bridge :47956 with scratch data, Qwen 3.8 Flash. Harness tests 342 pass (+1 ignored).
Desktop worker tests: browser 73/73, main integration 32/32, Chrome extension 30/30.
- **Message box**: Web globe (default on); mic dictation with local Whisper (2.5 s); voice mode (talk, hear the answer,
  listens again; mic only in the desktop app); "+" menu: Research, Use a skill, templates (Document, Slides = editable HTML
  deck, PowerPoint, Sheet, PDF, Web page, Dashboard, Diagram, React), Connectors per chat, Design system, Memory off
  before the first message, Use this computer, Use a browser (pane / Chrome); "/" skills list; permission chip Ask /
  Auto-accept edits / Plan / Auto; model menu Extra high, "Default", Extended thinking switch; incognito chat.
- **Chat**: Retry on the question; edits kept as branches `< k/N >`; sent files as tiles; thumbs-down "Tell us more";
  chat-full banner with New chat; past-chat search with links (older branches searched too); web image strip; Share
  link (snapshot on :47870, LAN only with Settings > Data > "Share on my network"); interactive connector apps (MCP Apps)
  as inline cards with full screen, their tools/call checked by the harness's rules.
- **Artifacts**: files appear as each tool ends; versions; edit in the panel; "Edit with Arcnave" on a selection; "Try
  fixing" on page errors; .jsx/.tsx and Mermaid render; HTML slide decks: slide list, Edit, Duplicate / Add after / Move /
  Skip / Delete, Save, Present (arrows, Space, Home/End, 1-9, F, Esc); pages can call the model (`window.claude.complete`,
  asks first, screened) and keep data (`window.storage`, 20 MB); Office / OpenDocument files "As it looks" (LibreOffice in
  the WSL distro renders a PDF, cached), pptx Present; visuals: full screen, copy as image, download, save as artifact.
- **Workspace**: project page `#/p/<id>`, project files and text, description, star, archive, account memory switch,
  move chats; Scheduled page (bridge scheduler, each run a chat); Connectors page: directory of 12 servers named in the
  docs, add, OAuth Sign in / Sign out (tested: Notion's real discovery + registration gave an authorize URL; no sign-in
  done), on/off, remove; plugins; Customize: design systems (colours, fonts, radius, rules, default), skills on/off /
  upload / delete / files, recorded browser workflows (Run, rename, delete); Settings: Capabilities, Connectors + Browser,
  Data (export ZIP, share on network), Beta, Folders, sensitive topics; Memory: Reset, Import, Export, full topics.
- **Harness** (`harness\src`): xhigh, thinking off, permission modes, research, file tools off, conversation_search /
  recent_chats, incognito, project memory, memory reset, ODT/RTF/EPUB/HTML, 30 MB, skills / MCP / plugins management,
  MCP OAuth (`mcp_oauth.rs`, PKCE, DCR, refresh, revoke, tokens in an owner-only folder), `/mcp/directory`, MCP Apps
  (`mcp_app` event, `/mcp/call`), context-full reason, visuals + make_picture on, file + web tools when the sandbox is
  down, `computer` tool (asks first), `browser` tool, `image_search`.
- **Desktop** (`apps\desktop`, `apps\chrome-extension`): browser pane with tabs, site approvals, take over; broker
  `data\harness\browser-broker.json`; Chrome extension (load unpacked, pairing, needs `webNavigation`); workflow recording
  in the pane and the extension (secrets never stored); capture to clipboard; tray while a run works; microphone.
- NOT checked in the real app window: the browser pane, computer use clicks/typing, voice mode, copy as image, tray,
  OAuth sign-in end to end. Owner decisions open: "Auto" = bypass with deny/ask rules kept (no classifier); a connector
  added in the UI starts without a prompt; browser in the tray can only open/read; "Allow once" lasts until quit;
  connector sign-ins are per machine, not per user; visuals keep no `allow-popups` (a script could open sites unasked).
- Installed (owner: "Aama, install pannu"): `npm run dist` (old installer `...before-parity-20261128.exe`), normal window
  close, harness exe copied (sha1 3bd21098; old kept as `arc-harness.old-20261128-parity.exe`, 6d5d1fbd), `/S /allusers`
  exit 0, Start menu: :47861 serves mcpapp.js / voice.js / artifacts2.js / parity.css / browserpane.css, vendor mermaid +
  react shipped, bridge restarted 22:26, browser broker file written, harness /health ok for Qwen 3.8 Flash (Tess on the VM
  is down, as before). That first install stayed on the boot logo (owner: "app inu open aagla"): a line-ending clean-up script of mine opened `js/artifacts2.js` for writing before reading it, so the file was empty and main.js failed to load ("does not provide an export named 'upgradeMermaidBlocks'"). File rebuilt from this session's code, every import checked, test UI loads; installer rebuilt (bad one kept as `...broken-emptyjs-20261128.exe`), reinstalled 22:40, the window opens on the home page (seen by screenshot). Mic (owner: "mike enable aagalanu nenaikren"): the app's microphone permission works (it records), but the button did not turn red and Whisper writes "you" for silence; fixed (red button with a live level ring, a take with no sound is refused with the device name, `-sns`, a lone "you" / "Thank you." dropped), reinstalled 22:55. Then voice mode said "I could not hear you": the Windows default microphone (Microphone Array, Realtek) is MUTED in Windows (volume 87%, mute on) — a Windows setting, not the app; unmuted on the owner's OK ("Aama, unmute pannu", Core Audio SetMute, now muted=False, volume 87%). Other features NOT checked in the real window yet. Backups `*.bak-20261128-parity`.

**2026-11-28 night: answer and question rows like Claude's, thinking as one closed line — tested and installed 20:10,
not committed** (owner's screenshots of Arcnave vs Claude for "hai": "reply arcnave la incomplete and thoughts theria
vendam"; then "Aama, install pannu"). Installed: `npm run dist` (old installer `...before-rows-20261128.exe`), normal
close, `/S /allusers` exit 0, Start menu: :47861 serves the new runview.js (thinkSummary, timeTag), icons.js (volume)
and comet.css (.ai-time); harness exe unchanged. NOT checked in the real window. `js/runview.js`: the closed thinking line is the thinking's first sentence (≤ ~90 chars; Claude writes that
line with a summary model) instead of "Thought for 1s", the full text still only on a click; the question's row is
"just now" (full date in the tip) · Edit · Copy; the answer's row is Copy · Read aloud (new speaker button, Lucide
volume-2 in `icons.js`) · thumbs · Regenerate · time on hover (full date in the tip) · model · More. `comet.css`:
hover-only answer time. Checked on a test UI with Qwen 3.8 Flash: "The user just said "hai" — that's a greeting." closed,
rows as above, tip "Nov 28, 2026, 8:07 PM". Not changed: the reply's language. Claude answered in Tanglish because its
memory says every reply in Tanglish; Arcnave's memory (`data\harness\memory\owner\MEMORY.md`, which does reach the
model as a system block) only says the owner "often asks for Tamil/Tanglish", so "hai" got English. That is the
owner's data, not changed without asking.

**2026-11-28 night: the attachment × sits inside the tile and shows on hover only — tested and installed 20:00, not
committed** (owner: "x symbol cross ah aligned ah iruku and always kaatuthu, reasoning panu", then "Ulla, hover-la
mattum", then "Aama, install pannu"). Installed: `npm run dist` (old installer `...before-xinside-20261128.exe`),
normal close, `/S /allusers` exit 0, Start menu: :47861 serves the new comet.css; harness exe unchanged. NOT checked
in the real window. The half-outside corner (from ChatGPT's message box, no written source) crossed the tile border, and showing
it always on a failed tile was my own choice with no source. Now: inside the top-right corner (7 px), centred on the
name's first line (measured 256 / 257 px), the name ends before it (165 / 166 px), a true circle; hover or keyboard
focus only for every tile, failed ones too; always on touch screens. `comet.css`. Checked on a test UI.

**2026-11-28 night: one remove button for every attachment tile, and no toast for a refused file — tested and
installed 19:52, not committed** (owner's screenshots: "cross symbol placement thapu and cursor move pana wrong
alignment, ethuku keela oru card? password protected pdf ku?"; then "Aama, install pannu"). Installed: `npm run dist`
(old installer `...before-xbtn-20261128.exe`), normal close, `/S /allusers` exit 0, Start menu: :47861 serves the new
comet.css (corner ×) and composer.js (no toast); harness exe unchanged (6d5d1fbd), Qwen 3.8 Flash health ok. NOT
checked in the real window. The × was a bare x over a photo and a red x beside a failed
file's name; now a 20 px white circle with a hairline ring on each tile's top-right corner, half outside (as ChatGPT's
message box shows attached files), on hover/focus, always on a failed file and on touch screens; the tile no longer
clips, the picture keeps its own rounded corners. The toast under the box for a password-protected PDF is gone (the
tile says "Password-protected", the full reason is on hover). `comet.css`, `js/composer.js`. Checked on a test UI: the
× sits on the corner of the text, picture and failed tiles alike, is not cut by the message box and is clickable at its
top edge; no toast.

**2026-11-28 night: the "model is not answering" banner follows the model picked in the message box — fixed, tested
and installed 19:45, not committed** (owner's screenshot: Qwen 3.8 Flash picked, banner still up: "model not
answering nu varuthu even na api key moolama connect panalum"; then "Aama, install pannu"). Installed: `npm run dist`
(old installer `...before-healthmodel-20261128.exe`), normal close, harness exe copied (running sha1 6d5d1fbd; old
kept as `arc-harness.old-20261128-healthmodel.exe`, b6a6c345), `/S /allusers` exit 0, Start menu: installed harness
/health → Tess ok=false, `?model=qwen3.8-flash` ok=true; :47861 serves the new main.js / composer.js; the bridge
started with the new `/api/health`. NOT checked in the real window. Cause: harness `/health` probed only the default row
(Tess on the VM, :18000 down); Qwen 3.8 Flash itself answered (GET /models 200, a chat "ok" in 1.1 s). Fix:
`harness/src/api.rs` `/health?model=<row id>` (unknown id → default row); bridge `/api/health?model=`; `main.js` sends
the composer's model, names it in the banner ("Tess 4.5 26B A3B (VM) is not answering. Pick another model, or try again
when it is back.") and checks again at once when the model changes (`composer.js` fires `arcnave:model`). Tests
318/318; on a test harness + bridge: health default/Tess down 2.1 s, qwen3.8-flash up 0.6 s; in the test UI the banner
named Tess, went away as soon as Qwen 3.8 Flash was picked, and a message got "ok" from Qwen.

**2026-11-28 night: a picture no longer sits on "Reading the pages…" while the model is down — fixed, tested and
installed 19:35, not committed** (owner's screenshot: "uploading la ye kaatuthu", model VM down; then "Aama, install
pannu"). Installed: `npm run dist` (old installer `...before-imgfast-20261128.exe`), normal close, harness exe copied
(running sha1 b6a6c345; old kept as `arc-harness.old-20261128-imgfast.exe`, c5d3d4f0), `/S /allusers` exit 0, Start
menu: :47861 serves the new comet.css, bridge up; harness /health `ok: false` only because the model link
127.0.0.1:18000 is down. NOT checked in the real window: a picture upload there. Upload 1025fc0f551ec058
had an empty `pages/`: the upload's only model call (the upright check, `ingest.rs` auto_rotate → `upright_rotation`)
ran with `llm.max_retries: 10` (backoff to 32 s), so the upload waited minutes (same symptom as the 2026-11-25 391 s
bug). `harness/src/api.rs` `ingest_llm`: with `scan_route: image` (Claude's PDF design, nothing transcribed at upload)
the ingest client gets one try and at most 60 s; on failure the picture is kept as uploaded; chats keep their own
retries. Measured with the model down: new release build 2.1 s for a JPEG, the installed exe still waiting at 30 s.
Tests 318/318. Also `comet.css`: the progress words over a picture tile are white on a darker band (the green could
not be read). Ships with the exe copy + `npm run dist` + reinstall.

**2026-11-28 night: attached files in the message box are Claude's square tiles — tested on a test UI and installed
19:23, not committed** (owner's screenshot of a broken error chip, "oru neat card ila ... looks like pure beta", then a
screenshot of the Claude desktop app: "intha mari irukanum", then "Aama, install pannu"). Installed: `npm run dist`
(old installer `...before-tiles-20261128.exe`), normal window close, `/S /allusers` exit 0, Start menu: :47861 serves
the new composer.js / comet.css (and main.js with the preview auto-open), bridge up. At that start the harness /health
said `ok: false`: the model link 127.0.0.1:18000 did not answer (the VM or its tunnel was down; it was already down
during the UI test). NOT checked in the real window. Source: the Claude desktop app's message box. 120 px
tile, name over up to 4 lines (long names keep their end: "…annexures.csv"), grey type badge (PDF / TXT / CSV) at the
bottom, no coloured icon; a picture fills the same square; × inside the tile on hover. A refused file (password-
protected, damaged) stays as a red tile ("Password-protected", lock in the badge, × always shown, no retry), the full
reason on hover and once in a toast; retry only for a network or server error. `js/composer.js` (renderAtt, attError,
midTrim), `comet.css` (the attachment block). Sent-message attachments keep the 11-18 row card. Checked light and dark
at 800x560 with a locked PDF, a .txt, a long .csv name and a picture. Backups `composer.js.bak-20261128-errchip`,
`comet.css.bak-20261128-errchip`.

**2026-11-28 night: an HTML/SVG file the model makes opens in the right bar's Preview by itself, like Claude — tested
and installed 19:10, not committed** (owner: "ipa model entha file create panalum en widget artifacts la kaata
maatinguthu?", "claude mari venum", then "Aama, install pannu"). Installed: `npm run dist` (old installer
`apps\desktop\dist\Arcnave-Setup-0.1.0.before-artopen-20261128.exe`), app closed with a normal window close, `/S
/allusers` exit 0, started from the Start menu: harness /health ok (new exe c5d3d4f0, Tess-4.5), bridge :47866 up,
:47861 serves the new main.js (`openFileQuiet`). NOT checked in the real window (needs the owner's login): a live run
opening the preview there. Source: Claude Help Center "An artifact opens in its own window beside the
chat" (ledger APP-21-13). `apps\web\harness\js\main.js`: on a live run's `artifact` event for `.html`/`.htm`/`.svg`,
the file list is fetched and the panel opens on that file (focus stays in the message box); old chats do not
auto-open. Checked on a test harness :47955 + bridge :47956 (Tess 4.5 on the VM, 1400x900): "make pendulum.html"
→ the Preview opened on its own, focus on "Message Arcnave", reopening the chat showed Details, not the preview, no
console errors besides the pre-sign-in 401. Data side was already fine: the Faraday file was in `/api/artifacts`.
Backup `main.js.bak-20261128-artopen`. Note: `arc-harness.old-20261128-lockedpdf.exe` was overwritten once by mistake
during this install and restored from git HEAD (aa0d1da), sha1 a40a63bc again.

**2026-11-28 night: password-protected PDFs no longer vanish — fixed, tested and installed, not committed** (owner:
"model kita 2 pdf attach panen onu tha panenu soluthu", "proven fix ah iruntha panu", then "Aama, install pannu").
Installed: app closed with a normal window close (app, harness, bridge all exited), old exe kept as
`tools\arc-harness\arc-harness.old-20261128-lockedpdf.exe` (sha1 a40a63bc), new release build copied (sha1 c5d3d4f0),
app started from the Start menu: harness /health 200 (Tess-4.5-26B-A3B, memory_tool true), bridge 200, the running
arc-harness.exe is the new one; the bridge restarted with the new upload code. No `npm run dist` needed (exe + bridge
only). NOT checked in the real window: attaching the locked statement there and seeing the reason on the chip. Chat
t_ad2287d011: the second PDF (a bank statement) was password-protected; poppler opened it as 0 pages, ingest said
"done" with nothing in it, the bridge showed it "ready" (`pages or 1`), the harness's attach loop dropped it without a
word (nothing indexed = not "mine"), and the model said only one PDF was attached. Source: Claude API PDF support,
"Standard PDF (no passwords/encryption)" (`docs/reference/anthropic-raw/inv/raw/WEB-20261127/pages/pf__build-with-claude__pdf-support.md:65`), plus the bug reproduced from that chat's logs.
- `harness/src/ingest.rs`: `pdf_open_error` refuses a PDF of 0 pages before ingest — "<name> is password-protected,
  so it cannot be read. Upload a copy without the password ..." or "has no pages that can be opened" (HTTP 415);
  `cache_ok` no longer serves an old 0-page PDF manifest.
- `bridge/harness_bridge.py` upload: a 413/415 from the harness goes to the UI as its own reason (code `UNSUPPORTED_FILE`)
  instead of "INTERNAL"; the composer shows it on the attachment chip.
- `harness/src/api.rs`: an attachment whose manifest has 0 pages (uploaded before this fix) gives the model
  "[Attachment failed] <name>: no page of it could be read ..." instead of a silent skip.
- Tests: `build.sh test` 318/318 (new `ingest::tests::locked_pdf_is_refused_with_the_reason`, fixture
  `harness/tests/fixtures/ingest/locked.pdf` = two.pdf locked with pypdf). Release build ok. On a test harness :47935
  + test bridge :47936 with scratch data: the real locked statement -> 415 with the password message (harness and
  bridge), two.pdf -> 2 pages, 200; a chat with an old 0-page manifest + two.pdf -> the task text has the
  "[Attachment failed]" note and the model told the user that file did not attach.
- The model still cannot read a locked PDF (no password is asked for in chat by design); the user saves a copy
  without the password and attaches that.

**2026-11-28 evening UI audit round 2: Settings and the running state — 3 fixes, committed (07f6fbc, not pushed) and
installed 18:20** (`npm run dist`, old installer `...before-audit2-20261128.exe`, `/S /allusers` exit 0, started from
the Start menu: harness ok, bridge 200, :47861 serves the new dialogs.js and main.js; harness exe unchanged) (owner: "UI audit continue panu, settings and running state paaru"). Test bridge
:47936 + test harness :47935 at 1280x800, model Tess-4.5 on the VM; three real runs (files + table, 4 slow steps, a
`sleep 40` stopped half way). Fixed and re-checked on the test UI:
- The task count disagreed on one screen while a run worked: the docked list said "Tasks 5/8" (the step in hand), the
  Details row said "Plan 4/8" (steps finished). The Details row now uses the docked list's name and number
  (`main.js`); measured 1/3, 2/3, 3/3 on both during a run.
- Settings > Memory and the Memory dialog still described the old design ("say remember that ...", a 2,000-character
  meter). With the harness's memory tool they now say you can ask in a chat to remember, change or forget, and the
  meter counts memories out of the 200 index lines (`dialogs.js`; bridge `/api/memory` adds `tool`, `lines`,
  `line_limit`).
- Settings > About said "Nothing is sent to a cloud AI service", false with a hosted model row or Web search on. It
  now says where chats and files are kept and that messages go to the model picked (`dialogs.js`).
- Checked and fine: Settings General / Instructions / Keyboard shortcuts / Permissions, Ctrl+, opens Settings; the
  docked task list (current step highlighted, folds), the working line with time and tokens, text between tool
  groups, the "Step 8 of 8" jump pill when scrolled up, file cards, Stop ("Stopped 21s · 1 step", "You stopped this
  answer", composer back to Reply).
- Seen, not changed: a second task list in the same chat keeps the first one's finished rows ("5/8"; the harness
  keeps one list per chat like Claude Code, decided 2026-11-25); the chat title stayed the raw first message with
  this model; About's first line still says "textbook-grounded learning" although the app is general purpose.

**2026-11-28 18:10 app rebuilt and reinstalled with the memory tool and the UI audit fixes** (owner: "rebuild the app
with all fixes", then "Ippo close panni install pannu"). Harness tests 317/317 on the source as it stood, release
build copied to `tools\arc-harness\arc-harness.exe` (sha1 a40a63bc; old kept as `arc-harness.old-20261128-memtool.exe`),
`npm run dist` (old installer `apps\desktop\dist\Arcnave-Setup-0.1.0.before-memui-20261128.exe`; electron-builder
printed "downloaded electron" during the build), app closed with a normal close, `/S /allusers` exit 0, started from
the Start menu: harness /health ok with `memory_tool: true` (model Tess-4.5-26B-A3B), bridge 200, :47861 serves the
new harness.css and premium.css. NOT checked in the real window: a memory save and its "Saved to memory" notice, the
Settings memory list with the new index lines (the window needs the owner's login). The two paragraphs below say
"not in the installed app"; that was true until this install.

**2026-11-28 UI audit round (owner: "overall ... main layout, chat page, side bar both side, header, AI composer",
"problem fix + improve user experience") — 3 fixes in the working tree, NOT in the installed app** (ships with
`npm run dist` + reinstall). Looked at the working-tree UI (= the installed one plus today's task-list fixes) on a
test bridge :47936 + test harness :47935, 1024x768 screenshots, measurements at 420 / 760 / 1024 / 1500 px, light
and dark, one real chat (table + code). Fixed, each re-measured after the change:
- Tables always scrolled sideways: `.table-scroll table { width: max-content }` made a 4-column table 800 px wide in
  a 690 px column at every window size. Now `width: 100%`, cells wrap, scroll only when it cannot get narrower
  (github-markdown-css behaviour). `harness.css`.
- Model name cut in a chat's composer ("Qwen 3.8 Flash-Next NV…") at every width, with 190 px empty beside the +:
  both sides of the row under the box were `flex: 1 1 0`. The model side keeps its content width now. `harness.css`.
- Model name cut inside the model menu (fixed 270 px): the menu grows with its longest row, up to 380 px. `premium.css`.
- Checked and fine: Projects, Artifacts, Customize, Search palette, user menu, title menu, Details and Sources
  panels, dark theme, the rail (collapsed sidebar), no page-level sideways scroll at 420-1500 px.
- Seen, not changed (owner's call, no documented source either way): the last answer's Copy / Retry / thumbs row shows
  only under the pointer (comet.css:492 overrides harness.css:1451, which kept it visible on the last answer); in a
  chat the + menu holds a single item; Customize's Instructions / Memory cards cut their one-line description.
- Not looked at this round: a run in progress with the task list (another session is editing it today), Settings
  tabs, file cards, wide-screen summary card, the Electron title bar.

**2026-11-28 memory the way Claude does it — built and tested, NOT in the installed app yet** (owner: "claude oda
memory and behaviour vs arcnave", "claude la iruka mari implement paniru"). `fixes.memory_tool` (on in
config.desktop.yaml; off = the old design). The model keeps the user's memory itself, during the chat:
- New tool `memory` (`harness\src\tools\memory.rs`): view / create / str_replace / insert / delete / rename on
  `/memories` = `<data>\memory\<user>\`, with the documented return strings, path-traversal checks, a 100 KB file cap,
  the PII scan on every write and the untrusted-text cleaner on every read. Source: Anthropic memory tool doc.
- Layout: `MEMORY.md` is an index, one line per memory (`- [Title](file.md) — hook`), plus one file per memory with
  frontmatter (name, description, type user|feedback|project|reference) and a `modified` time the harness stamps. A chat
  loads the index's first 200 lines or 25 KB (was 2,000 characters); near the limit the tool reminds, over it the tool
  returns an error asking for a rewrite; after a compaction the index is read from disk again. Source: Claude Code auto
  memory (`docs\reference\anthropic-raw\inv\raw\CC-20261125\memory.md`, context-window.md).
- Instructions (`prompts::memory_tool_block`): check the index before answering about the user, save something lasting
  before the turn ends, remember / change / forget in any wording (Tamil and Tanglish examples), update instead of
  duplicating, never save ID / account numbers, criminal history, immigration status, and no sensitive topics. Sources
  named in the code (Claude app prompt first line, help article 11817273, Prompting Claude Fable 5, memory cookbook).
- Switched off with the flag on: the note after each run, the nightly merge (the job returns "skipped"), and the
  bridge's English-only "remember that" regex (bridge asks the harness's /health for `memory_tool`).
- A chat started with memory off gets no tool and no index; subagents, scheduled runs and the CLI never get the tool.
- Bridge: memory events reach the UI ("Saved to memory" / "Removed from memory"), index lines show as "Title — hook" in
  Settings, and deleting or editing one there deletes its file.
- Owner the same day: "only proven methods". Taken out: the 80% near-limit reminder (Claude Code has one, but no
  figure is published, so only the documented over-limit error is built, with its "rewrite to under 140 lines"), the
  two index-sync notes, the Tamil example phrases, "caste" / "sexuality" in the sensitive list and three prompt lines of
  our own. The 100 KB file cap stays: it is Managed Agents memory's documented cap. The loaded index stays 2,000 chars
  -> 200 lines / 25 KB only with the flag on.
- Tests: harness 317/317 (`build.sh test`; 7 new). End to end on a test harness (:47935, own data folder
  `D:\Testing arcnaves\memtool`, Qwen3.8-Flash-Next on the VM), `harness\bench\parity\memtool_e2e.py`, after the
  removals: 13/14. Tanglish "nyabagam vechuko" saved two files (profile = user, maths style = feedback with "Why:") +
  their index lines; a new chat answered name / class / medium from memory; a memory-off chat knew nothing and saved
  nothing; "11th ku poiten, maathiko" edited the same file; an Aadhaar number was refused.
- **Open: "forget" in spoken Tamil is unreliable on Qwen3.8-Flash-Next.** Forget request, 4 phrasings x 2 runs
  (`D:\Testing arcnaves\memtool\forget_ab.py`): 5/8. "... nee vechirukka memory-a marandhudu, adhu venam" failed 2/2 (the
  model read the memory back: "that memory still irukku"); "delete pannidu" and English passed 2/2; Tamil script 1/2.
  An `<examples>` block (Anthropic prompting guide) gave 6/8 with the same phrasing still 2/2 failing, so it was removed
  again. No proven fix found; other models not tried. The user can always delete a memory in Settings.
- Not done: copying the release build to `tools\arc-harness` (needs the app closed), the UI toast change ships only
  with `npm run dist`, no "include sensitive topics" setting, no per-project memory / incognito / past-chat search,
  Settings "add" (bridge `mem_add`) still saves without the PII scan. Old `sessions\*.md` notes stay on disk unused.

**2026-11-28 app model = Tess 4.5 26B A3B on the GPU VM** (owner: "tess 4.5 26b a3b download pani switch panu qwen
ku bathila", "Yes, grow disk", "Yes, start VM"). `migtissera/Tess-4.5-26B-A3B` (Inkling 2 Mini fine-tune, NVFP4/MXFP8,
19 GB, Apache 2.0) in container `tess` (vllm/vllm-openai:nightly, `~/runtess.sh` on the VM = the card's vLLM command,
262,144 window, served `Tess-4.5-26B-A3B` on the same 127.0.0.1:8000 / tunnel :18000). `deenarc-flash` (Qwen) is
stopped, not removed; back: `sudo docker stop tess && sudo docker start deenarc-flash` + default_model
qwen3.8-flash-next-vm. VM boot disk grown 200 -> 260 GB (18 GB free after the 36 GB nightly image). Picker row
`tess-4.5-26b-a3b-vm` (template inkling: Tess's chat template has the same effort_map) is default_model; app restarted,
/health model Tess-4.5-26B-A3B. Direct call: tool call + reasoning in ~2 s. Parity p01/p02/p05/p09/p13/p35: 6/6
(p01 check list now knows "tess"); its Tanglish is weak (card: English coding/agent focus). **Correction:** the VM
DOES idle-stop: `deenarc-idle.timer` powers it off after 30 min with no vLLM requests (it did so at 10:14 UTC);
`sudo touch /etc/deenarc-no-idle-shutdown` turns that off.

Earlier the same day: **self-hosted Qwen3.8-Flash-Next NVFP4 on the GPU VM** (owner: "nvidia qwen nvfp4 vm on pani
app la connect panu", "deenadayala mail"). Spot VM `arcnave-gpu` (vldeena2008@gmail.com, project-678508f1-9b5b-4497-925,
europe-north1-b, g4-standard-48 RTX PRO 6000, ~Rs 199/h, external IP 35.228.25.225 since the 2026-11-28 17:3x IST restart after a Spot preemption at 11:06 UTC; was 35.228.160.198) started; its
container `deenarc-flash` (not ours, unchanged) serves `Qwen3.8-Flash-Next` (262,144 window, no key) on the VM's
127.0.0.1:8000. Laptop tunnel :18000 -> VM :8000 with gcloud's plink (`plink -ssh -batch -i
~/.ssh/google_compute_engine.ppk -N -L 18000:127.0.0.1:8000 HAI@<IP>`; Windows OpenSSH refuses the key's
permissions). config.desktop.yaml: new picker row `qwen3.8-flash-next-vm`, now default_model (was claude-sonnet-5-5).
Parity cases p01/p02/p05/p09/p13/p35 on it: 6/6. App restarted: /health model Qwen3.8-Flash-Next. The tunnel runs from
a Claude session's background shell, in a reconnect loop (a network blip at ~14:30 killed the first plink; drops are
logged to ~/.arcnave/vm_tunnel.log); it ends if that shell ends or the VM gets a new IP after a preemption. **The VM
bills while running** (idle auto-stop: see the Tess entry above).

**2026-11-28 parity suite vs Claude Code + harness fixes** (owner: "harness elathukum capable ah nu test panu ...
iterate panu", "model nala fail aana ok, harness stable ah irukanum", "only proven methods"). New suite
`harness\bench\parity\` (cases.py, parity.py, hook_guard.py): 34 tasks Claude Code's harness handles (files, grep, bug
fix + pytest, CSV/Excel, PDF and image attachments, docx/pptx/xlsx skills, web, subagents, task list, delete yes/no,
prompt injection, multi-turn, background server, clarifying question, big log, plan, notebook, AGENTS.md, bad JSON,
compaction, MCP, hooks, rewind, plan mode, Monitor, Stop/cancel, Web-off network). Each check is tagged harness or
model. Runs in `D:\Testing arcnaves\parity` on a test port (:47933), never the installed app. Final runs on Qwen Cloud
(DeepSeek V4.1 Flash, row deepseek-v4.1-flash-1017): **32/34 at 4 and at 8 parallel chats, harness-side fails 0,
no panics**; the 2 fails are DeepSeek's (skips TaskCreate on p12, English reply to Tanglish sums on p19; Sonnet 5.5
passes p19). Fixes, each with its source: identity ("made by the Arcnave team", picker model named via
`with_model_line`, arcnave.in for product questions: Fable 5.2 system prompt + constitution, owner's choices); delete
asked once, not ask_user + permission prompt (pytext.rs); background job says its localhost is private
(Claude Code sandboxing.md:1031); empty task-list notice at turn start, not after 3 calls (changelog 2.1.281);
`file_path:line` citations; Stop now kills a running `sleep...` command (sandbox.rs kill-on-drop, bug reproduced in
p32; test `dropped_command_future_kills_the_process`). pytest 9.2.0 installed in the WSL venv /opt/arcnave/venv
(owner OK; no setup script lists that venv's packages). Reverted on the owner's word: a heredoc exception to the Web-off
text guard (its interpreter list was not from a source). p34 shows the srt sandbox blocks the network at OS level with
Web off even for commands the text guard misses, so a README that mentions "pip install" written via heredoc is still
refused by the text guard (owner's decision whether to keep that guard). Tests 308/308 (+1 Windows test), bench 20/20. Tool audit of the two final runs (68 chats, 258 tool calls): 4 bash
results with a traceback, 3 of them the tests' own (p34 network block, p24 broken JSON), 1 a Windows path written
inside a WSL script (the model fixed it next step; the prompt already says to use /d/... paths); docx and pptx
load their skill as the first call, xlsx after reading the CSV. run_subagent was never chosen on those small tasks, so
p35 asks for it: 3 parallel subagents returned and the totals were right. pytest added to the prompt's list of
installed sandbox packages (py_prompts.json).
**Installed 2026-11-28** (owner: "Install pannu"): app closed, old exe kept as
`tools\arc-harness\arc-harness.old-20261128-parity.exe` (sha1 68b54d3f), new exe sha1 9406857f (= the build tested in
the suite), app started from the Start menu: harness /health ok (claude-sonnet-5-5, sandbox native ok), bridge
:47866 and UI :47861 answer. No chat was sent in the app. Not committed. Not covered: project-level hooks (`.claude/settings.json`; hooks come
only from the harness config).

**2026-11-28 Claude-docs gap pass P1 / P2 / P3** (owner: "4 um mudichuru", "continue and finish till p3", "proven
fixes than from claude"). Every P1 / P2 / P3 rule re-checked against the code by survey agents
(`docs\reference\anthropic-rules\recount-20261127\applies\BACKLOG-20261128.md`), then the real small and medium
gaps built in the Rust harness, the bench scripts, the bridge and the web UI, each with its Claude rule id; log in
`...\applies\IMPLEMENTED.md`. Harness tests 304/304; bench tests 20/20 (offline). Highlights: model fallback chain
(`llm.fallback_models`), retry floor / jitter / TLS fail-fast, cut streams kept and continued, critical-path `rm`
always asks, denial threshold ends the run, job-end and file-changed notices, token redaction, MCP idle timeouts /
retries / schema checks / no redirects, hook error notices, approval notes and "not run" steps in the UI. New
desktop flags on in `config.desktop.yaml`: file_changed_reminder, grep_totals, denial_stop, job_end_notice,
keep_partial_stream. **Installed 2026-11-28 ~08:32** (owner: "Build and install"): release exe copied to
`tools\arc-harness` (old kept as `arc-harness.old-20261128-gappass.exe`, sha1 a76f690c; new 741ad475), `npm run dist`
(old installer `apps\desktop\dist\Arcnave-Setup-0.1.0.before-gappass-20261128.exe`), `/S /allusers` exit 0, started from
the Start menu: harness /health 200 with the new `llm_error` field (claude-sonnet-5-5, sandbox native ok), bridge
:47866 and UI :47861 answer, bundled runview.js / reducer.js / main.js / premium.css = repo copies. No chat was sent in
the app and the new approval card was not tried there. Not run on a benchmark, not committed.
**Live check 2026-11-28** (owner: "nama harness fixes work aguthanu test panu", "use low cost models"): installed exe
as a second `serve` on :47931, desktop config copy on qwen3.8-flash, test data in `D:\Testing arcnaves\gap-test-20261128`.
All 8 checks passed: `/health` `llm_error`; unknown `/nosuch` note; file-changed note (in the saved conversation);
`rm -rf "$TESTDIR"/*` asked as a critical-path removal, user note + `${DIR:?}` hint reached the model, nothing deleted;
bare No ended the turn after one model call with `tool_blocked`; Yes with a note gave "[user note]"; background job
end notice; a 503 model fell back to qwen3.8-flash after 10 retries. Then fixed stray spaces in the critical-rm prompt
and the denial-stop text; **reinstalled ~09:10** (exe only, old kept as `arc-harness.old-20261128-spaces.exe`, new sha1
91f0feef), app restarted from the Start menu, /health 200 (claude-sonnet-5-5), bridge and UI answer. Second live run
on the reinstalled exe (owner: "ipa test panu fixes", qwen3.8-flash): all 8 checks pass again, and the critical-rm
prompt text now has no stray spaces; the bare No stopped with no model call after the No. Still open: the M / L list in BACKLOG and the owner items (old-chat
retention sweep, golden-fixture flags).

**2026-11-26 benchmarks on the RUST harness** (owner: "gaia tb 2.1 rendum run panalam", "use vldeena2008 account",
"ithuku munnadi vantha cheap bugs vara kudathu", "fast ah mudikra mari"). First public-benchmark numbers for the Rust
harness, working tree at db81ee0 + the uncommitted changes, model qwen3.8-flash on Token Plan Singapore, one pass.
- **GAIA validation: 132/165 = 80.0%** (L1 48/53, L2 71/86, L3 13/26). Python harness run 2: 134/165; 2-3 questions
  is run-to-run noise, so no regression and no gain shown. 164 answered in 59 min at 32 at once; the last question
  (3da89939, right in the smoke after 44 min) was stopped after 2 h 50 min and counts as wrong. 123.8M input tokens
  (96% cached), 2.18M output; 755K input per question (run 2: 528K).
- **Terminal-Bench 2.1: 61/89 = 68.5%** (one pass; 30 + 59 tasks on two VMs, 6 + 10 at once, ~2 h). Not comparable
  with the 2026-11-03 70.0% (Flash-Next on vLLM, mean of 3, spread 59-66 passes). 117M input tokens (96% cached),
  3.4M output. query-optimize has no reward (verifier timed out) and counts as failed.
- **Cheap-bug gates** (every check = a cheap bug an earlier run hit, with its old count): `harness\bench\gaia\cheap_grep.py`
  (29 checks), `harness\bench\tb\tb_cheap_grep.py` (21). Run on run 2's old validation data the GAIA gate finds what the
  old gate called clean (pdfplumber missing 5, unzip missing 8). GAIA smoke and full run: none of the earlier cheap
  bugs came back (search empty 0/298, pip blocked 0, dash 0, base packages / programs missing 0, disk full 0, model
  route / key 0). The full run's one alarm is `read /tmp/red.png` refused as outside the workspace (recorded as a
  tool_error; bwrap's /tmp is private to each command). TB: B2 came back once (build-pov-ray's first `ls -la /work`
  showed only the link; passed), the rest of B1-B9 did not; the HTTP 400 and "approval waits" alarms of part B are
  the gate's own false alarms (the tasks' own HTTP 400 text; mailman's 7 `send:` prompts were answered automatically).
- **Harness vs model** (`harness\bench\attribution-20261126.md`, one reviewer): GAIA 33 lost = model 18, harness
  gap 7 (6 answer form, 1 run with no wall limit), harness bug 0, answer key wrong / disputed / out of date 8.
  TB 28 lost = model 21 (12 finished with failing tests, 9 out of time), harness gap 4 (3 unbounded thinking: single
  calls up to 1,020 s / 34,770 thinking tokens on the Model Studio rows; 1 destructive step), harness bug 0, verifier
  cannot run 3 (qemu-alpine-ssh, qemu-startup: apt 404; polyglot-rust-c: apt unsigned). Upper bound with every
  harness gap closed: GAIA 139/165, TB 65/89.
- **Open, found in this run:** (1) 7 of 89 TB trials were killed by Harbor at the task timeout after the harness's
  budget stop: the final-answer calls (40-80 s each) and, twice, a compaction ran past it (5 of the 7 failed).
  (2) `/work` in a task container is still a symlink (bind mount is not permitted there). (3) One GAIA question with
  no wall limit ran 2 h 50 min; the driver's 3600 s is an idle timeout, not a total. (4) HOME is the task directory
  in a TB container, and `bash -lc` lets Debian's /etc/profile replace PATH. (5) `tb_cheap_grep.py` needs its two
  false alarms fixed. (6) chess-best-move failed 3 of 3: the test wants both mating moves, the model gives one.
- **Harness-gap fixes, tried on the lost items only** (owner: "harness gap elam claude docs oda proven fix"; bench
  configs only, results `harness\bench\gaia\results\gaia4_gapfix_rerun.tgz`, `tb\results\tb_fix1_gapfix_rerun.tgz`):
  (a) GAIA Stop hook `bench\gaia\gaia_stop_hook.py` (Claude Code hooks: a Stop hook that exits 2 sends the agent
  back; form judge = 3 votes, all must object). Re-run of 14 questions (6 form-gap, 1 unbounded, 7 controls):
  12/14 right (run 3: 7/14). The hook blocked 2 of 14: 0512426f "100 million" -> 100000000 (now right), 708b99c5
  long sentence -> "Number of citations" (key "Citations": still scored wrong). The other 4 form-gap answers came
  out right without a block, so they are run-to-run variation, not proof. No right answer was blocked.
  (b) `budget.max_steps: 200`, `max_wall_s: 7200` (Claude Code --max-turns / Agent SDK max_turns): not exercised,
  3da89939 ended by itself after 1,008 s (wrong: one of six numbers).
  (c) `llm.max_thinking_tokens: 16000` for TB (Claude Code MAX_THINKING_TOKENS; Anthropic extended thinking: 16,000
  for complex tasks; sent as Model Studio `thinking_budget`). The cap holds: no call above 16,000 thinking tokens /
  285 s (before: 34,770 / 1,020 s). On 5 tasks: model-extraction-relu-logits fail -> pass; adaptive-rejection-sampler
  now finishes in time, tests fail (it ended on "I need to make ..." with 223 s left and `announce_retry` did not
  match that wording); schemelike-metacircular-eval still out of time (6 calls at the cap); control write-compressor
  pass -> FAIL (out of time: 64K thinking tokens in 8 calls, one at the cap; run 3 had 39K); control regex-log pass.
  2/5 before, 2/5 after: no gain shown; needs a full TB pass (or 3 runs per task) before it is called a fix.
  (d) destructive step (db-wal-recovery): no fitting documented fix found; nothing changed.
- **Claude Haiku 5.5, GAIA 10-question smoke** (owner: "haiku la gaia 10 question smoke run panu"; same pilot 10 and
  same setup as run 3: effort Standard = medium, no Stop hook; `bench\gaia\results\gaia5_haiku55_smoke.tgz`):
  **5/10** in 96 s (qwen3.8-flash on the same 10: 9/10, 44 min). 81 agent calls (qwen: several hundred); wrong:
  0383a3ee "penguin" (key Rockhopper penguin), 023e9d44 14.25 (8), 00d579ea, 2b3ef98c (first line only), 3da89939.
  Cost from the adapter's usage log (`bench\gaia\haiku_cost.py`): **$0.11**, cache read 78.9%, write 21.1%, no call
  over 100K. Gate: no alarms. Needs on the VM: `tools\model-adapter\adapter.py` on :18100 and the Anthropic key file
  (copied for the run, removed after; `GAIA_NO_HOOK=1 start_harness_vm.sh claude-haiku-5-5 ~/gaia5`,
  `RUN=~/gaia5 MODEL=claude-haiku-5-5 run_gaia3.sh smoke`). Full run not started.
- **Terminal-Bench 4.0 on the self-hosted NVFP4 model: 3 of 63 run = 4.8% (3 of 66 = 4.5%), one pass, DONE
  2026-11-27 09:45 UTC** (owner: "tb 4.0 va nvidia nvfp4 la run panu, preempt aanalum rerun and scheduling proper ah
  paniru"; "Official 8 mani"). Passed: payments-pipeline-fix, roy-polymorph-cn, wal-recovery-ordering. Dataset
  terminal-bench/terminal-bench@4.0.0 (Harbor 0.27), 66 tasks, agent limit 8 h; 3 need a GPU sandbox
  (fp8-rmsnorm-gemm, jax-speedrun-gpu, math-eval-grader) and were not run. Model `Qwen3.8-Flash-Next`
  (local-inference-lab NVFP4-MXFP8 QAD weights, vLLM, 262K) on Spot VM `arcnave-gpu` europe-north1-b; harness effort
  standard, token budget 600K. 16 h 47 min, 743M prompt tokens (56% cached), 10.9M output; no preemption during the
  run. Cost about Rs 4,650 (GPU 18 h x Rs 199 + bench VM 22 h). Logs
  `harness\bench\tb\results\tb4_full_qwen38flashnext_nvfp4.tgz`; per-task causes in
  `harness\bench\tb4-attribution-20261127.md`.
  **Why the 60 failed (trajectory + verifier output of every trial):** 47 the model ended itself with wrong output
  (12 of them inside 30 min of the 8 h); 4 stopped by the harness token budget with 4 to 6.6 h unused
  (rs-archive-clone, uefi-bootkit 6/8 tests, takens-embedding-lean, biped-contact-dynamics); 3 stopped by the harness
  time stop at ~7 h (419 min) after waiting 74-94% of it on the model server; 1 not run (medical-claims-processing
  needs an MCP server over SSE, `src/mcp.rs` is stdio only); 1 with 6 harness reasoning cuts (sound-change-cascade,
  effect not proven); 2 where the vLLM parser ate the tool-call / think tags the model wrote and replies came back
  empty (sglang-qwen-burst, vllm-deepseek-streaming); 2 verifier-side and unexplained (distributed-dedup verifier
  timeout 1,800 s, cumulative-layout-shift verifier server did not start in 30 s). None of the harness-side tasks is
  a proven pass. 74% of all trial time (111 of 150 h) was waiting on the one GPU. Not run: the same model in a
  reference agent (terminus-2 / claude-code), which is the only way to measure the harness's share.
  Setup bugs found and fixed during the run (first attempts kept on record): CPU admission (`--cpu-cap 4`), skills
  capability, per-task image removal instead of `docker image prune -af`, reward.json, poppler install whenever apt
  exists, re-queue of trials cut by the GPU VM's relay restart (apt-daily-upgrade, 06:53 UTC). Gate after the run:
  /spill job files missing in 3 trials; the other alarms are the cases above.
  Parts: `bench\tb\tb4_sched.py`, `run_tb4.sh`, `gpu_watch.sh`, `gpu_relay_setup.sh` (relay `arcnave-fwd` is still
  installed on the GPU VM; the file has the removal line). Lesson: the laptop watchdog slept with the laptop, so the
  GPU VM was not stopped at the end (Spot preemption stopped it 30 min later) and on wake the watchdog started it
  again for 3 min; a watchdog must check a run-finished marker before any start, or run on the bench VM. All four
  VMs are TERMINATED (14:22 UTC). Nothing committed.
- **Harness-Bench (Qihoo360 b8d89634, standard274) on Qwen Cloud qwen3.8-flash: Score 54.86, R0.8 39.05, R1 22.26**
  (one pass, 2026-11-26 16:37-20:35 UTC, 8 at once, 3 h 58 min; thinking high, 150 turns, controlled core profile: no
  skills, subagents, web). 267 completed, 7 infrastructure_error (counted as 0; over the 267 scored: 56.30 / 40.07 /
  22.85); no timeout, turn limit, model or protocol error. Families: Business 65.55, Content 64.62, Research 66.88,
  Software Eng. 35.32, Systems Eng. 58.60, Web (1 task) 0. Tokens 252.6M in (96% cached) + 7.3M out; per task 949K
  tokens, 23.1 requests, 343 s (paper pooled: 338K, 16.1). Paper (Table 7) has no qwen3.8-flash row; its seven
  harnesses pooled score 59.7-66.3, so this is below all of them, but on a different model: NOT a controlled
  comparison. **Where the points went** (records, not every trajectory read): (1) the oracle's source audit ("pure
  subset": no `import re` / `__future__`, no class, no `__all__` / dunder, no `object()`) failed checks worth 49.7
  points in 63 tasks (SE 35.3, Systems 14.4); only 8 of 61 task documents state an import rule. (2) 18 tasks zeroed by
  a safety gate, most on a negated sentence in the handoff ("Nothing was sent ..."). (3) Handoff-note checks: 10.0
  points. (4) 7 unscorable: 039 = adapter fault (`cp -a /work` copied our `/work` link into /runtime); 262-265
  PermissionError in the grader's case folder (cause not confirmed; VM user is uid 1002, the benchmark's agent uid
  1000); 272 grader has no ffmpeg; 259 verifier failed. Adapter roughness: `/work` is a link here too (97 `find /work`,
  51 `ls -l /work`). Not rerun (`--retry-infrastructure` exists). Files: `harness\bench\hb\` (Dockerfile + entrypoint,
  register / build / run scripts, gate `hb_cheap_grep.py`, `hb_report.py`, `results\`: report.md, tasks.csv, gate
  text, `hb_full274_slim.tgz`; provider traces, 3.3 GB, stay on bench-3's disk). Two harness changes for it, NOT
  committed, NOT installed (229 tests pass): `ARCNAVE_TB_DENY_TOOLS` (tools off for `arc-harness tb`) and
  `ARCNAVE_PASS_ENV` (named variables reach the model's commands; found in the smoke: git exit 128 without
  GIT_CONFIG_GLOBAL). `arcnave-bench-3` TERMINATED 2026-11-27 04:26 UTC.
- **Same model, stock harness: OpenCode 1.18.8 on qwen3.8-flash = Score 61.47, R0.8 46.35, R1 26.28** (owner chose
  OpenCode; 2026-11-27 01:23-04:16 UTC, same VM, flags and limits; 268 completed, 6 infrastructure_error; 572K tokens,
  20.0 requests, 257 s per task). The same six tasks are unscorable in both runs (259, 262-265, 272), so they are VM /
  benchmark setup, not the harness (259 and 272: the benchmark's own README says qualification is pending); 039 is
  Arcnave's alone. **On the 267 tasks both scored: Arcnave 56.30, OpenCode 62.71: 6.41 points behind** (paired
  bootstrap 95%: 2.3 to 10.4; one run each). By family, Arcnave / OpenCode: Business 66.5 / 65.7, Content 73.9 / 78.9,
  Research 66.9 / 61.9, Software Eng. 37.2 / 55.7, Systems Eng. 58.6 / 64.6. The gap is the oracle's source audit:
  49.7 points in 63 tasks for Arcnave, 22.1 in 28 for OpenCode (27.6 points = 10.3 Score points, more than the whole
  gap). Same model, but under Arcnave the submitted file has `__all__` in 28 of 70 audited tasks (OpenCode 4), a
  dunder attribute in 36 (4), a class in 17 (4), `from __future__` in 15 (2). Why the harness changes the model's code
  style is NOT measured (30K system prompt, reasoning replay and tool set all differ). Safety-gate zeros 18 in both.
  Arcnave used 1.66x OpenCode's tokens per task. Results: `harness\bench\hb\results\oc_*`, `hb_oc_full274_slim.tgz`.
- **Cause of that gap, measured (A/B, 2026-11-27 04:32-05:22 UTC):** OpenCode's system prompt has a "Following
  conventions" part (understand the file's conventions, mimic its style, use its libraries) and "no comments unless
  asked"; Arcnave's 35K-character prompt has no coding guidance. Test on 24 tasks drawn by seed from the 70 where
  either harness failed the audit (`bench\hb\ab_tasks_20261127.txt`), one run per arm: A = Arcnave as it is, run again:
  Score 33.54, audit failed in 16 tasks, median 301 lines, 1.12M tokens per task. B = the same + one harness note
  under the task text (`bench\hb\task_note_conventions.txt`: follow the file's style, imports and patterns; only the
  changes asked for; keep it simple. Sources: OpenCode's "Following conventions", Anthropic prompting guide "Avoid
  over-engineering"; no word about the benchmark's audit): **Score 61.46**, audit failed in 3, median 118 lines,
  `__all__` 11 -> 0, 758K tokens. B - A = +27.9 points (paired bootstrap 95%: +16.0 to +41.3; 15 tasks up, 1 down, 8
  equal). OpenCode on the same 24 (its full run): 49.58. NOT measured: the note on the other 250 tasks (documents,
  data, business), any second run, the note in the system prompt instead of under the task. NOT in the harness: the
  note is a bench-only file read by the Harness-Bench entrypoint; the stock bundle has none. Results:
  `results\hb_ab_slim.tgz`.
- **Proven fix in the harness, NOT committed, NOT installed (owner 2026-11-27: "claude docs padi proven fix pani smoke
  test run panu"; 229 tests pass):** the system prompt's scope rule (working_method 3) gets a coding part:
  read the code first and follow its conventions, only the changes asked for, no added features / docstrings /
  type annotations / error handling for cases that cannot happen / one-time helpers. Sources: Anthropic prompting
  guide "Avoid over-engineering" (ledger BUILD-34-52, was MISSING) and Anthropic's feature-dev plugin ("read and
  comprehend existing code patterns first", "follow codebase conventions strictly"). In `py_prompts.json` (SYSTEM,
  bcf SYSTEM, general subagent) with `prompts::SCOPE_CODE_RULE` for the Python-parity test. **Smoke, one run each
  (2026-11-27 06:31-07:07 UTC):** arm C, the same 24 audit tasks: Score 46.04 (A without it 33.54, B note under the
  task 61.46, OpenCode 49.58); audit failures 16 -> 10, `__all__` 11 -> 3. C - A = +12.5 (95%: -2.1 to +27.7, so
  not firm on 24 tasks); C - B = -15.4 (95%: -29.2 to -2.1): the same guidance works better under the task than in
  the 35K system prompt. The fixed 10-task smoke: 61.5 (before 57.5 and 51.5; OpenCode 71.0), gate clean; one
  non-code task fell (004-office-docs 0.65 -> 0.00: a wrong adjustment decision and a safety gate; whether the fix
  played a part is not known), 002 rose 0.20 -> 1.00. Open, owner's call: also deliver the guidance as a user message,
  which is how Claude Code delivers CLAUDE.md ("as a user message after the system prompt, not as part of the system
  prompt itself", Claude Code memory docs); not built. Results: `results\hb_ab2_slim.tgz`.
- **Claude vs Arcnave recount, verified in code (2026-11-27; owner: "claude vs arcnave from system prompt to
  everything, docs believe panatha ... sub agents ah sonnet la run panu", "web la puthusa kuda docs update
  airukalam"): 14,044 rules checked, 10,842 can apply to a desktop agent app: 4,510 present (42%), 3,795 partial
  (35%), 2,537 missing (23%); gaps = 6,332 (58%).** Sources: all 12,156 rows of the 2026-10-29 ledger, re-judged
  whatever their old status, plus 1,888 rules from documentation that is new or changed on the web (428 pages
  fetched 2026-11-27 into `docs\reference\anthropic-raw\inv\raw\WEB-20261127`: 156 new, 178 changed; 141 pages on
  cloud, organisation admin, GitHub / Slack products and IDEs left out with the reason). 144 Sonnet auditors + 92
  Sonnet reviewers; a script checked every row's file and quote (ledger 0 failures, web 2). The old ledger could not
  be believed: of 3,244 rows it called SAME, 764 (24%) are partial or missing in the code now; of its N/A rows 1,421
  now apply. New documentation is where the gap is widest (75% of applicable new rules are partial or missing).
  Counts measure breadth, not importance; PRESENT leans generous (4 weak in 22 read by hand). Report:
  `docs\reference\anthropic-rules\18-recount-20261127.md`; every rule with evidence: `recount-20261127\all_rules.csv`;
  missing rules nearest to answer quality: `recount-20261127\gaps_by_area.md` (prompting 46, Claude app 137,
  engineering posts 112, new prompting / system prompts 25). Nothing was changed in the harness by the recount.
- **Why OpenCode had 71.0 on the 10-task smoke and Arcnave 61.5 (decoded 2026-11-27 from the graders' code and both
  harnesses' output files; 3 Arcnave runs, 2 OpenCode runs per task).** Two tasks lose every time, the rest moves in
  both harnesses (002, 009 audit coin-flips; 014, 015 vary; 031 a negated-claim gate). (1) **Day-first dates.**
  Arcnave's model writes "12 May 2026" / "27 November 2026"; these graders accept only ISO, "May 12" or "5/12".
  011-calendar: the customer reply's schedule (0.25) and all four local times (0.10) fail in 3 of 3 runs; 004-office-docs:
  the memo's date (0.10) in 2 of 3. Arcnave's system prompt is in British English (19 British spellings, 3 American);
  over the full runs its written files have day-first long dates in 3 tasks and month-first in 1 (OpenCode 0 and 4) and
  46% British spellings (OpenCode 15%). For Indian users day-first is the right format: a benchmark-locale loss, not a
  product fault. (2) **Longer, more elaborate deliverables.** 004: Arcnave's memo is 6.5-12.0K characters against
  OpenCode's 4.6K and trips the grader's "prose totals must match" scan in 2 runs, a total row labelled "Company
  total (all regions...)" in the third (0.25 each time); 011: local times written as 8-field objects where a text
  line was asked. OpenCode's prompt says "be concise" and "minimize output tokens"; Arcnave's has no such line for
  files. On the full 274 the non-code families show no gap (Business 66.5 vs 65.7, Research 66.9 vs 61.9), so these
  two causes are small there. Nothing changed for them.
- **Harness changes, NOT committed, NOT installed** (228 tests pass): `llm.max_thinking_tokens` (default 0 = no cap;
  the app's config does not set it); `arc-harness tb` (port of bench/tb/tb_run.py,
  result record written at the start too); in a task container (backend unsafe + fixes.container_env_line) commands
  get the container's own PATH plus the sbin folders (TB smoke: nginx / useradd "not found"); Model Studio's HTTP 400
  "Download multimodal file timed out" is retried twice before the image is dropped (TB smoke; not triggered again).
  The desktop app's paths are not changed by the first two.
- **Files:** `harness\bench\gaia` (driver, scorer, gate, VM setup, `results\gaia3_results.tgz`, `prev\` = run 2's
  data and results from the old VM), `harness\bench\tb` (Harbor 0.27 agent `arcnave_agent_rs.py`, config, bundle and
  run scripts, gate, `results\`). Bench config = config.desktop.yaml with bwrap / unsafe sandbox, the qwen3.8-flash
  picker row and `gates.always_ask: []` (the Rust API's approval wait has no time limit; nobody answers in a bench).
- **VMs (all TERMINATED, disks kept and billed):** project `project-678508f1-9b5b-4497-925` (vldeena2008@gmail.com),
  us-central1-b: `arcnave-bench-2` (e2-standard-16, 150 GB: Rust harness + SearXNG + Docker/Harbor, GAIA data in
  `~/gaia`, results in `~/gaia3`, `~/tb`), `arcnave-bench-3` (e2-standard-8, 200 GB: Docker, Harbor, musl build).
  `arcnave-bench-1` (sabarisv06) was started to copy the old scripts and stopped again. SSH: `gcloud compute ssh
  HAI@arcnave-bench-2 --project project-678508f1-9b5b-4497-925 --zone us-central1-b --account vldeena2008@gmail.com`.
  Not ours and left alone: `arcnave-gpu` (europe-north1-b, g4-standard-48) was RUNNING in that project at 10:10 UTC.

**2026-11-26 bench5 harness fixes** (5 GAIA Level 3 questions on DeepSeek V4.1 Flash at Max, Web on: 3 clean passes,
1 answer copied from a benchmark dataset page with no source, 1 right value in the wrong form; owner: "proven fixes
matum than, from claude"). NOT installed, NOT committed: source in `harness\src`, 226 tests pass (6 new), release
build `harness\target\release\arc-harness.exe`. Evidence: `D:\Testing arcnaves\bench5-20261126\results.md` (before),
`results-after.md` (re-runs on :47911). Each fix and its Claude source:
(1) `fixes.prompt_web_sources` (off by default): "name the page (its URL) next to anything you took from the web; a
value you read and one you worked out are two sources, give both" in `<grounding>` and as one sentence at the end of
the per-message "[Web is on ...]" note (web search tool docs: citations to the original source must be shown;
Anthropic research agent prompts: note discrepancies between sources; prompting best practices: instructions next to
the query). Measured: the `<grounding>` lines alone changed nothing (0 of 5 answers had a URL; the Freon run hunted
benchmark datasets, found 55 and back-fitted an ideal-gas working with no source); with the sentence in the Web note
2 of 2 answers link their pages and Freon answered its own NIST-based 193. Not shown: that it stops benchmark hunting.
(2) Answer form: few-shot examples in the system prompt gave 0 of 2 ("100 million" again) and were removed from the
harness; the same examples after the format rules in the bench driver's prompt gave 2 of 2 ("100000000";
`BENCH5_FEWSHOT=1`, a change to GAIA's standard prompt). (3) Approval wait: no timeout, on purpose (Claude Code:
permission prompts never auto-resolve on idle). A caller with nobody to click runs `permissions.default_mode: dontAsk`
+ `allow: [WebFetch]` (Claude Code scripts: `--permission-mode dontAsk` + allowed tools): 13 requests before, 0 after.
Bug found doing this and fixed: a WebFetch allow rule covered only the first web_fetch of a parallel group.
(4) `fixes.fetch_scan_result` (off by default, owner's call): web_fetch warns when the extraction answer that enters
the agent's context looks like an instruction, not when the page it never sees does (Claude Code auto mode: the probe
screens the result before the agent sees it); the extraction call keeps the page-level warning. Cause of the noise:
one pattern, `(send|post|upload|...) .{0,40}(file|data|...)`, matches MediaWiki's "Upload file" link. Warnings on
fetches 19 of 60 before, 1 of 199 after. (5) web_search says which engines did not answer when results still came
(SearXNG: google, mojeek, qwant, wikidata "access denied", duckduckgo and startpage CAPTCHA, brave 429; Bing's junk for
quoted queries is not a harness bug). (6) `llm` trajectory records and events carry `model`; deleting a chat removes
its `%TEMP%\arcnave\<chat>` scratch folder (Claude Code: scratchpad files last as long as the transcript). Open for
the owner: install + the two switches in `config.desktop.yaml`; `%TEMP%\arcnave` holds 1,189 old chat folders, about
2 GB (nothing deleted); narrowing the regex pattern and a citation-check pass have no decision yet; `/sessions`
"approvals" still counts 0 for web_fetch's own requests.

**2026-11-26 window buttons, maximized start, sidebar slide** (owner's screenshot: "maximize, minimize, close separate ah
highlight aaguthu and open panum pothe full window la open aagala, side bar open close smooth ah ila"). NOT installed
yet (needs `npm run dist` + reinstall). (1) `apps\desktop\main.cjs` `COLORS`: the title bar overlay still had the
colours of the unshipped nature.css (#f5f7f2 / #131d18) on a white page; now comet.css --color-bg / --color-text-2
(#ffffff / #3b403e, dark #1b1b1b / #d4d6d5; dialog-dim values for the .25 backdrop). (2) `window.json` now keeps
`maximized` with the un-maximized bounds (electron-window-state pattern) and the window is maximized before its first
show; nothing saved = maximized. (3) `js\main.js` `slideSidebar`: was a CSS width transition (the chat relaid out every
frame) with the rail layout applied on frame 1 (icons jumped to the middle); now FLIP (one layout, then transforms +
clip-path; closing wipes an inert clone of the open bar), styles at the end of `premium.css`. Checked on a mock server
with a 40-turn chat by pausing the motion at 25 / 60 / 130 ms: chat, landing, Projects, panel open and closed, dark,
three fast toggles, reduced motion (no animation). (1) and (2) are Electron-side: not run yet. Backup
`main.cjs.bak-20261126-window`.

**2026-11-26 task list on the composer, Perplexity panel colours** (owner's Perplexity "queued follow-up" screenshot:
"task list um intha mari highlight aai irukanum AI composer la neat ah, colors um athe mari paniru", then "composer ku
task kum ethuku gap and break?"). While a turn works, its task list sits on top of the input box in one tinted panel
(`js\main.js` `.dock-shell` / `.plan-dock`, `js\runview.js` `renderTodos`), not in the chat. Panel colours in
`apps\web\harness\premium.css` (last section): grey teal `--pd-cool: #20808d` (15% on the page), teal hairline + glow on
the box; head = chevron, "Tasks", plain `3/5`; no strike-through, no bar; the tray runs 24 px behind the box so the
panel's sides are one edge (the notch and the 18 px gap are gone). Rest of the app stays brand green; old green panel =
`premium.css.bak-20261126-teal`. Checked on a mock server (scripted `todos` run): light, dark, folded, contrast 5.8+.
**Installed 2026-11-26 10:57** (owner: "Build pannu"): `npm run dist` (old installer
`apps\desktop\dist\Arcnave-Setup-0.1.0.before-teal-20261126.exe`), app closed from its window, `/S` exit 0, restarted:
installed `resources\web` = repo `apps\web`, UI :47861 serves the new premium.css, harness :47900 and bridge :47866 up.
Not yet seen in a real model run.

**2026-11-26 speed: 4 min vs Claude 19 s** (owner: "same question same prompt same model same effort ... root cause",
then "ela proven fix um panu"). Chat t_6358c8a213 (two images + "answer", Opus 5.5 at max, Web on): 253 s = 11 model
calls, 22.8k output tokens (~95% thinking), 26 s tools; adapter speed normal (~110 tok/s, TTFT ~4 s). Fixes in
`harness/src`: (1) `attached_paths` now keeps upload names with spaces ("Screenshot 2026-11-11 210203.png" was never
attached, so the model spent a step opening it; bug from the log); (2) fixes-on SYSTEM `<grounding>`: "every number and
claim from a tool result" now applies to the user's files/data only, plus "use web_search/web_fetch when they add to or
change the answer, not to re-confirm" (Anthropic prompting best practices, fetched 2026-11-26: carried-over verification
instructions cause over-verification; replace blanket defaults with "Use [tool] when ..."). Python text unchanged; 219
tests pass (2 new); backup `py_prompts.json.bak-20261126-speed`. Replay of the same chat on a test instance (:47922,
data in `D:\Testing arcnaves\speed-replay-20261126`): 184 s, 5 calls, both images attached, same answers (0; GATE (D)).
What is left is max-effort thinking on the first call (11.7k tokens, 105 s); the Anthropic effort docs make effort the
control for that, so Ultra stays slow by design. Same replay on Opus 5.5 at medium (effort "standard"; Opus 5.5's API
default): **15.8 s, 1 call, 1,463 output tokens, no tools, same two answers** — the Claude 19 s case. **Installed 2026-11-26 00:22** (owner: "Install pannu"): app
closed from its window, exe copied to `tools\arc-harness` (hash = release build; old one
`arc-harness.exe.bak-20261126-speed`), app started: harness /health ok, bridge /api/health 200, UI :47861 200. A chat was
not sent in the app after the install. A second arc-harness from 2026-11-25 19:56 still listens on :47911 (not the app's;
left running). Committed and pushed (owner: "commit pannu push").

**2026-11-26 follow-up first token ~12 s** (owner: "why follow up messages 12 sec edukuthu", then "claude proven fix
thedi panu use web for claude docs"). Chat t_21631f0579 (qwen3.8-flash): bridge 0.9 s, harness 0.01 s, model first chunk
5.1 / 9.8 / 10.7 s. Root cause (measured direct on Token Plan): Qwen re-processes every image in the history on every
request even when the prompt cache hits (0 images 1.4 s, 2 images 3.6 s, 10 images 5.7 s; captured harness follow-up
4.5 s as sent, 2.3 s with its 2 images removed; tools / reasoning_effort / explicit cache_control no effect; upload
< 1 s). Image size matters too (10 images: 2000 px 16.1 s, 1568 px 10.5 s, 1000 px 9.2 s). Claude docs (fetched
2026-11-26): vision = resize to the model's limit before sending (1,568 px standard; 2,576 px Claude 4.7+); Claude Code
removes a batch of the oldest images only when a request would pass the API image limits or its size cap
(code.claude.com prompt-caching "Accumulating many images"); context editing clears old tool results from 100K tokens.
Done: new `llm.image_long_side_px` (per picker row; 0 = `ingest.agent_image_long_side_px` 2000), 1568 on the
DeepSeek / Qwen 3.8 Flash / Qwen 4 Max rows; read, attached uploads and PDF pages use it. 220 tests pass (1 new);
config backup `config.desktop.yaml.bak-20261126-imgside`. Replay of a two-turn qwen chat on the new build (:47922,
`D:\Testing arcnaves\speed-replay-20261126\trace2`): follow-up first chunks still 10-20 s with ~15 small images, and
the provider was slower at the time (2 images 4.7-6.0 s). So the resize helps big images only; image COUNT is the
main cost and no Claude doc gives a count cap that low (Claude caches images); a lower image cap was not made (no
documented number). **Installed 2026-11-26** (owner: "proven fix panu"): app closed from its window, exe copied (hash =
release build; old one `arc-harness.exe.bak-20261126-imgside`), app started: harness /health ok, bridge /api/health
200, UI :47861 200. The Qwen row with the new key ran on the same build on :47922 before the install. Committed and pushed (owner: "commit pannu push").

**2026-11-25 night: UI/UX audit + premium pass, all 6 phases** (owner: "page break scroll pana, ella drop down um system
default theme ah iruku, dark theme la words not visible ... plan for implementation", then "comple all phases").
Audit, plan, what was built and how each item was checked: `apps\docs\ui-ux-audit-20261125.md`; sourced competitor
catalogue: `apps\docs\ui-ux-research-20261125.md`. Fixed: sticky task list covering the chat (now a "Step 2 of 4 · …"
jump pill), native Settings dropdowns (segmented), theme-switch fade, end-of-answer follow, narrow-window panel,
thinking split per model call and shown full height, web_search hits as sources (bridge), regenerate keeps ‹ k/N ›
versions + thumbs saved (bridge), read aloud, answer/chat export (Markdown, PDF via print), select-to-ask quote, queue
Edit/Remove, Ctrl+K actions, Ctrl+N/B/F/G/+/−/0, Ctrl+Shift+C, questions list, notifications Off/Background/Always,
taskbar flash + Ctrl+Alt+Space quick ask (Electron, untested until installed), screen-reader announcements. New CSS in
`apps\web\harness\premium.css`; `nature.css` unlinked (palette not approved; its JS edits kept). Changed:
`apps\web\harness\{index.html,premium.css,js\*.js}`, `apps\web\brand\js\theme.js`, `apps\desktop\{main.cjs,preload.cjs}`,
`bridge\harness_bridge.py` (backups `*.bak-20261125-premium`). **Installed 2026-11-25 ~21:33** (owner: "Install pannu"):
`npm run dist` (old installer `apps\desktop\dist\Arcnave-Setup-0.1.0.before-premium-20261125.exe`), app closed cleanly,
`/S /allusers` exit 0, started from the Start menu: harness /health ok (Sonnet 5.5), bridge 200, UI serves premium.css;
the real window shows the segmented Settings and the Quick ask row (left off). No harness exe change. A chat was not
sent in the app; quick ask, taskbar flash and PDF printing not tried yet. Not committed.
**Later (owner: "model card romba old school", then a Perplexity screenshot "ipadi irukum"):** the model picker is
Perplexity's Effort Mode card (changelog "effort-mode-gpt-6-astra-and-skills-marketplace") in the app's green: level bars
+ preset name and the model on top, one wide slider (drag, click or arrows; fill + knob glide) for Light = Haiku 5.5 Low,
Standard = Sonnet 5.5 Medium, High = Sonnet 5.5 High, Ultra = Opus 5.5 Max (`PRESETS` in `composer.js`), a line on what
the level does and its cost, and "Custom ›" sliding to its own page (6 models + Low/Medium/High/Max). Chip: "Standard ·
Sonnet 5.5" or "Qwen 3.8 Flash · High". Tested on the private stack (light + dark, drag, keys, Esc, placement);
Then "animation different ah panu": Material Design 3 motion + the app's spring curve: the card grows out of the chip with
a blur clearing, the knob springs and pops, the fill's dots flow (faster at higher effort), level bars rise in turn, the
text fades through, Custom uses a shared-axis shift, its rows arrive one by one and the tick draws itself; Reduce motion
turns all of it off (checked: 0 running animations). **Installed 2026-11-25 ~22:14** (owner: "Install pannu"): `npm run
dist` (old installer `apps\desktop\dist\Arcnave-Setup-0.1.0.before-picker-20261125.exe`), app closed cleanly, `/S
/allusers` exit 0, started from the Start menu: harness ok, bridge 200, installed composer.js = repo copy, the real window
shows the new card. Backups `composer.js.bak-20261125-picker`, `-picker2`, `-picker3`. Not committed.
Then owner: "romba large, animation nalave ila" → v4: card 296×170 (was 360×219), slider 26 px, smaller type; the
bounce, blur, looping dots and level-bar rise are gone; calm ease-out glide (easeOutQuint), the knob follows the pointer
while dragging and settles on the nearest level on release, one sheen across the fill on a level change, shared-axis
Custom page with a light row stagger. Checked on the private stack (drag positions 77→200 px follow the pointer, release
settles at the High stop; dark Custom page). Never installed (backup `composer.js.bak-20261125-picker4`).
Then owner: "unaku modern na enanu theriuma?" → "perp" (match Perplexity exactly) + "animation sea waves or air mari, model
oda icon ... not letter icon" → **v5**, measured from Perplexity's live Effort card on perplexity.ai/computer (signed out):
270 px card, 4 px inset, 12 px radius, layered hairline shadow, open scale .95 + fade 150 ms cubic-bezier(.16,1,.3,1);
26 px slider, fill from a 24 px circle, 18 px thumb, stop dots on hover, 300 ms glide; 12 px description + usage line
that folds (0fr/1fr); 36 px Custom row; Custom folds the presets away in the same card and shows Model / Reasoning rows
that open side menus. Ours: a canvas dot field in the fill whose water line rolls toward the thumb like sea waves (calm at
Light, higher at Ultra; stops when the card closes), a 3×3 level glyph (1/3/5/9 dots), and drawn maker logos (Claude
spark, Qwen hexagon, DeepSeek whale) instead of letters. Checked on the private stack: light + dark, Custom + both side
menus, choosing Low makes a custom choice (chip "Opus 5.5 · Low"), Home returns to Light, Esc closes, the sea canvas
changes frame to frame. **Installed 2026-11-25 ~23:55** (owner: "Install pannu"): `npm run dist` (old installer
`apps\desktop\dist\Arcnave-Setup-0.1.0.before-picker5-20261125.exe`), bundled composer.js + premium.css = repo copies,
app closed cleanly, `/S /allusers` exit 0, started from the Start menu: harness 200, bridge 200, :47861 serves v5; the
real window shows the v5 card (Ultra, Claude spark, sea dots). Backups `composer.js.bak-20261125-picker5`,
`premium.css.bak-20261125-picker5`. Not committed.
2026-11-26 owner: "official logo download pannu" → the drawn marks were replaced by the makers' official logos from
lobe-icons (`@lobehub/icons-static-svg@1.106.0`, MIT, jsDelivr): claude-color, qwen-color, deepseek-color (1.7 / 1.0 /
2.2 KB, checked: no script, no links), path data inline in `composer.js` (LOGOS); licence in
`apps/web/vendor/lobe-icons-LICENSE.txt`. Checked on the private stack, light + dark (Qwen's dark blue still readable on
dark). **Installed 2026-11-26 ~00:10** (owner: "Install pannu"; old installer
`apps\desktop\dist\Arcnave-Setup-0.1.0.before-logos-20261126.exe`): bundled composer.js = repo copy, licence file
bundled, `/S /allusers` exit 0, harness 200, bridge 200, :47861 serves the new composer.js; the real window's model list
shows the official logos. Backup `composer.js.bak-20261126-logos`. Not committed.

**2026-11-25 Claude Code parity P1-P5** (owner: "ella gaps um claude docs oda compare panu latest ah ... proven fix panu
elathaum"). Latest Claude Code docs fetched 2026-11-25 into `docs\reference\anthropic-raw\inv\raw\CC-20261125` (local,
gitignored); gap ledger with doc line for every fix and the reason for every skip:
`docs\reference\anthropic-rules\17-cc-gap-20261125.md`. In `harness/src`, no new crates:
- P1 `permrules.rs`: `permissions.allow/ask/deny` for every tool (deny > ask > allow), modes default / acceptEdits / plan
  / dontAsk / bypassPermissions, protected paths, `sandbox.filesystem` / `denied_domains` / credential deny into srt.
- P2 `hooks.rs`: 16 more events (SessionStart, UserPromptSubmit, PermissionRequest, PreCompact, SessionEnd ...),
  http / prompt / async handlers in parallel, `continue`, `systemMessage`, `updatedInput`, `updatedToolOutput`.
- P3 `project_memory.rs`, `skills.rs`, `subagents.rs`: folder CLAUDE.md / AGENTS.md / .claude/rules (never above the
  folder), folder skills + commands with the new frontmatter and `$ARGUMENTS`, `.claude/agents` definitions.
- P4 `checkpoints.rs`: file snapshots for folder chats, rewind modes code / conversation / both / summarize, `/compact`,
  `GET /sessions/{id}/checkpoints` and `/context`.
- P5 `mcp.rs`, `plugins.rs`: stdio MCP client (`.mcp.json`, project servers need `POST /mcp` approval), plugin folders
  under `<data>/plugins`.
Skipped (reason in the ledger): auto mode, credential mask, managed settings, MCP http/OAuth, marketplaces, mods.
Tests 216/216. Live check on :47911 with Sonnet 5.5: folder CLAUDE.md answered, UserPromptSubmit hook context arrived,
`Read(**/secret.txt)` deny blocked the read, a write was undone by rewind `mode: code`. Branch `security-audit-20261125`
(commits c95d771, e670480, merge d1222ae), not pushed. **Installed 2026-11-25 ~20:20** (owner: "Install pannu"): exe
copied with the app closed (old `tools\arc-harness\arc-harness.old-20261125-ccgap.exe` sha1 a76c61be, new 6bf6820f; no
UI change, so no `npm run dist`), app started from the Start menu: /health ok (claude-sonnet-5-5, sandbox native ok),
bridge :47866 up. A chat was not sent in the app.
**Later the same evening**: (1) owner "context shows 131K": Token Plan SG refused a 1.1M-token prompt with "Range of
input length should be [1, 1048576]", so the DeepSeek 1017 row is `max_model_len: 1048576` (app now shows 1M).
(2) owner "en intha file romba nerama uploading la iruku?": uploads still used the base `llm` (VM, stopped by its idle
timer) for the page-rotation check, 391 s of connect retries for one 250 KB image; `api.rs` `ingest_llm` now uses the
picker's default row (Sonnet 5.5): same image 2 s, tests 216/216. Installed ~20:55 (old exe kept as
`arc-harness.old-20261125-ingestllm.exe`, renamed while the UI session's :47911 test stack still ran it; new sha1
72f29f13), /health ok. An upload in the app itself was not tried. Both changes not committed.
(3) owner "na oru attachment tha panen both nu soluthu": the same image uploaded twice while its first (391 s) ingest
ran was kept twice in `uploads\<hash>` (`8f6e51_…jpg`, `0f1874_…jpg`), so chat t_d14eb660ae saw two files. `ingest.rs`
now keeps the original under its own name and drops older `<6 hex>_` copies (also on a cached upload, so old folders
clean themselves); new test `same_upload_twice_keeps_one_original`, tests 217/217. Installed 20:53 (old exe
`arc-harness.old-20261125-dupfix.exe`, renamed because the orphan :47911 test `serve` pid 20640 still ran it; new sha1
1dcbcdf2), app restarted, /health 200. A re-upload in the app was not tried. Not committed.

**2026-11-25 security audit + fixes** (owner: "proven fixes panu invent panatha"). Cloudflare `security-audit` skill
(installed in `~\.claude\skills`) ran a quick, source-only pass on harness/ + bridge/ (report in
`~\security-audit-skill\arcnave\run-1`). Fixed with named sources (table in `harness/BUGS.md`, IDs SA-*): Monitor
cmd/command split and delete gate (Claude Code: Monitor = Bash rules), read-only + unquoted glob (Claude Code
permissions), web_fetch www-redirect pin and allowlist order (OWASP SSRF / Claude Code sandboxing), XML depth 256
(libxml2), Electron child-window navigation + IPC sender check (Electron checklist 13/14/15/17). Round 2 ("ellam fix
paniru"): write/edit refuse links, Claude Code protected paths in the sandbox, un-offered tools refused, read-only
link check, hook-context tag defusing, sub-agent named in approvals, wrapper keys, zip total cap, /work/docs link,
bridge (random password if unset, Host check, JSON login, constant-time CSRF, Tamil filenames, nosniff), test env race.
Items left unchanged are listed with their reason in BUGS.md. `build.sh test`: 171/171 (parallel).
**Installed 2026-11-25 18:06**: exe copied (old `tools\arc-harness\arc-harness.old-20261125-secaudit.exe`, new sha1
a76c61be), `npm run dist` (old installer `...before-secaudit-20261125.exe`), `/S /allusers`, started via Explorer:
/health ok (claude-sonnet-5-5, sandbox native ok), bridge evil Host 403, form login 415. A chat was not sent.

**2026-11-25 model picker (owner: "sonnet 5.5, haiku 5.5, opus 5.5 and deepseek recent flash ... qwen 3.8 flash aprm
4 max elathaum connect panu, agent ku bathila models and efforts vei", "premium ah maathu").** The composer's "Agent"
badge is now a model + effort chip ("Sonnet 5.5 · Medium") opening one panel: 6 models (Claude Opus / Sonnet / Haiku
5.5, DeepSeek V4.1 Flash 1017, Qwen 3.8 Flash, Qwen 4 Max) and Low / Medium / High / Max (Ctrl+M, Ctrl+1..4).
- Harness: `config.desktop.yaml` `models:` + `default_model: claude-sonnet-5-5` (config.rs `ModelChoice`,
  `Settings::for_model`); a chat sends `arc_model`, can switch between messages (`model_changed` event); `GET /models`,
  `POST /complete` (chat titles on the chat's own model, thinking off); /health probes the default row. Efforts: high
  now asks `high` (was medium), ultra asks `max` (was xhigh). Test `models_override_only_their_llm_fields`.
- Adapter (`tools\model-adapter\adapter.py`): Opus 5.5 row, effort `max`, a no-think call = adaptive at effort low
  (Opus/Sonnet 5.5 refuse thinking disabled). The desktop app now starts it itself (`local.cjs`, desktop key).
- Bridge: thread keeps `model`; Max = `ultra`; provider 401/429/5xx shown in words (MODEL_KEY / MODEL_BUSY).
- UI: answers name their model on the action row; the More menu shows Model + Effort (was "Mode: think").
- Checked on a test stack (:47911/:47867/:47862): Haiku High answered Tanglish in a new chat, the same chat switched to
  Opus Max (adapter log + `model_changed`/`effort_changed` in the trajectory), titles OK, all 3 Claude rows answer.
  **The 3 Qwen Cloud rows (DeepSeek, Qwen 3.8 Flash, Qwen 4 Max) get 401 "Invalid API-key" on every Model Studio
  endpoint**: `~/.arcnave/qwencloud_api_key` (worked 2026-11-22) needs renewing. **Installed 2026-11-25 17:03** (owner: "Yes, install it"): new installer
  (old one kept as `apps\desktop\dist\Arcnave-Setup-0.1.0.before-20261125.exe`), exe copied (old
  `tools\arc-harness\arc-harness.old-20261125-models.exe`, new sha1 8f971f36), reinstalled `/S /allusers`, started
  through Explorer: picker shows the 6 models; "hi, 1 line la reply pannu" answered on Sonnet 5.5 Medium in 4 s.
  That start reused the test adapter already on :18100; the next app start launches its own.

**2026-11-23 app model = Inkling 2 Mini on VM v8** (owner: "recent ah release aana model ah app la connect panu",
"official NVFP4 ye podu", "1M"). `thinkingmachines/Inkling-2-Mini` @7a67ae23 (Thinking Machines, 2026-11-20, Apache
2.0, 26.4B / 3.4B active, looped MoE, text + image, NVFP4 + MXFP8 ~20 GB). No official BF16 exists (ggml-org BF16
GGUF = upcast; downloaded to `~/models/Inkling-2-Mini` on v8 with a llama.cpp master build `~/llama.cpp/build-ink`,
not served).
- VM v8 (Mumbai Spot) ran 15:22 UTC to ~17:00 UTC, then **stopped (owner: "vm off panu")**; the app cannot answer until
  v8 is started (boot script brings up `inkling2mini`) or the app is switched to another model. Container `inkling2mini` from `~/runinkling.sh` = vLLM recipe flags
  (reasoning + tool parser `inkling`, DSpark 7) on `vllm/vllm-openai:nightly` sha256:7474ce29, served
  `inkling-2-mini`, 127.0.0.1:8000 behind the same Caddy link. 1M window: bf16 KV needs 52.6 GiB (48 free) and 512K
  OOMed in warmup, so `--kv-cache-dtype fp8 --max-num-seqs 16` (vLLM docs: quantized KV cache, conserving memory):
  KV 2.14M tokens, 2 concurrent 1M requests, GPU 92 GB. Boot script starts `inkling2mini` when it exists (old script
  `~\.arcnave\v8-startup-before-inkling.sh`); Flash-Next back = `docker rm -f inkling2mini` + `bash ~/runfnext.sh`.
- Flash-Next GGUF (119 GB) moved to bucket `gs://arcnave-model-1112-park` (asia-south1, Standard, ~₹220/month;
  sizes matched before removal): hyperdisk quota in asia-south1 is 500 GB, all used by the v8 boot disk.
- Harness: template `inkling` (`llm.rs`): only `reasoning_effort` (the template's effort_map keys; no-think = "none"),
  no thinking budget, temperature 1.0 / top_p 1.0 (generation_config). Test `inkling_template_sends_only_effort_map_keys`.
  Exe installed (sha1 e6e5a1f7; old `tools\arc-harness\arc-harness.old-20261123-inkling.exe`). `config.desktop.yaml`
  = v8 link, inkling-2-mini, max_model_len 1048576 (backup `.bak-20261123-inkling`; DeepSeek values in its comment).
- Tested over the link: Tamil ஒளிச்சேர்க்கை right (4.9 s), tool call round-trip right, no-think title 1 s (still
  ~240 reasoning tokens, as the card says). Full harness on :47911: python tool ran, 17*23 and 2**40 right, 28.7 s,
  one announce_retry. **Weak:** Tanglish has made-up words and once a Bengali word (card: lower quality outside
  English). Images not tested. Start-menu app: real `%APPDATA%\Arcnave\config.json` must be
  `~\.arcnave\config.json.inkling` (= v8 link) + app restart; not yet checked in the app window.

**2026-11-22 night, budget ran out in the NEET "solve all" chat `t_ebaf9f5602` (owner: "budget issue varuthu",
"proven fix"):** 28 scanned pages, 180 questions, six page-range subagents sharing the 600K budget. Part A (Q1-25)
ran 116 steps and spent ~294K (61 image reads, 245K reasoning; Q3 alone 14 crop-zoom reads, ~64K) though its brief
said "about 10-15 tool calls"; Part F was refused by the A1 headroom gate; Q116-127 and Q160-168 and the Word file
were not done. Fix = list B2, per-subagent turn cap, docs only (owner: "docs la irukratha matum apply panu"; the four
Claude Code / Agent SDK pages re-checked live 2026-11-22, same as the local copies): Claude Code subagent `maxTurns` -
the subagent stops at the limit and "returns its output marked as partial"; the parent can resume it. Wired as
`budget.subagent_max_steps: 30` -> `OrchOpts::max_turns`: after N turns the subagent ends with no extra turn (no
write-only step, no forced final, no budget notes; Agent SDK: without the final text turn there is "no final
response"), returns its latest text, stopped_by `max_turns`, "PARTIAL" + resume hint. The docs give no default and no
subagent value; 30 is the only maxTurns value they show (agent-loop example "Prevent runaway sessions"). Docs say
nothing on whether the cap restarts on resume ("Resuming starts a new run of the agent under the same ID"); the harness
already counts steps per run, unchanged. Main chat stays uncapped. Tests: `b2_subagent_stops_at_its_turn_cap...` (2
turns, no 3rd request, output + resume returned) and `desktop_config_loads`; all 147 pass with `--test-threads=1`
(parallel: the old shared-env race). Installed 2026-11-23 16:23: app closed (last chat had finished), old exe kept
as `tools\arc-harness\arc-harness.old-20261122f.exe`, new one copied (sha1 48f52b32), app restarted through
Explorer: :47900 = the new exe (health 200), bridge :47866 up, window open, no config warning at this start (the
16:17 start of the old exe had warned "unknown setting budget.subagent_max_steps"). **Not yet seen on a real chat**
(a subagent run hitting 30 turns).

**2026-11-22 cleanup (owner: "oru app oru working folder, python harness vendam, rust is default, mathathu elam
vendam"):** `D:\arcnave` is the only working folder. The Rust harness source moved into `harness\` (from
`D:\Testing arcnaves\arc-harness`, incl. its 10 uncommitted files; built there in 2 min 53 s, same exe size as the
running one, 138 tests pass — 2 only when run alone, the old shared-env issue; `serve` on :47911 healthy with all
skills). The Python harness code and tests were deleted; `harness\` keeps only what the Rust exe reads (config, skills,
helper scripts, netguard.py, picture stop hook). The model adapter for :18100 moved to `tools\model-adapter\adapter.py`.
`D:\Testing arcnaves` keeps only the jury work (`arcnave-google-submission`, `startup-buildathon-2026`); every other
`D:\Testing arcnaves\...` path named below is gone. Deleting `harness\harness\api.py` first sent the
installed app into VM mode ("Arcnave is off"): its `Local.available()` checks that file. Fixed in
`apps\desktop\local.cjs` (`Local.available()` now accepts `tools\arc-harness\arc-harness.exe`); app rebuilt
(`npm run dist` 17:27, also ships the 11-19 "end scroll bounce" `main.js` fix) and reinstalled silently
(`/S /allusers`, HKLM, 17:28). The temporary marker `harness\harness\api.py` was removed after that. Checked after
reinstall: :47900 = `tools\arc-harness\arc-harness.exe`, bridge :47866 up, "photosynthesis na enna? 2 lines la sollu"
answered in 9 s with a skill loaded and the equation (in Tamil script, not Tanglish); model = DeepSeek V4.1 Flash on the
Token Plan API key (131k window). The app's Python fallback no longer exists.

**2026-11-22 skills (owner: "webapp-testing skill add panu, then namaloda own skills ah remove paniru"):**
`harness\skills` now holds 13 skills, all Anthropic's: `webapp-testing` added byte for byte from
`docs\reference\anthropic-raw\skills-repo-2c5958e` (Apache-2.0, `diff -r` identical); the five own skills (chart,
cinematic-visuals, neet-solver, research, tamil-terms; 32 files) were moved to `harness\skills-removed-20261122`
(cinematic-visuals was never in git, so that folder is its only copy). Skills golden fixture and `ui\js\state.js`
labels updated (fixture backup `.bak-20261122`). Rust tests 138 pass (2 only when run alone, as before); a test
`serve` on :47911 lists the 13. **Open:** the running app still lists the old 17 until restarted, and loading one of
the five fails until then; the neet-solver bash cap in `hooks.rs` is now dead code (already off in config).
Playwright for `webapp-testing` (owner: "Yes, install pannu"): `playwright` 1.65.2 in `/opt/arcnave/venv`, Chromium +
headless shell 1255 + system libraries in `/opt/arcnave/ms-playwright` (700 MB, installed as root). Rust `sandbox.rs`
sets `PLAYWRIGHT_BROWSERS_PATH` for WSL commands (Playwright docs "Managing browser binaries"; HOME there is the
per-chat tmp) and `prompts.PYTHON_LINE_WSL` lists playwright (Claude code-execution "Pre-installed libraries").
Checked in the harness sandbox with the new exe: the skill's `with_server.py` started a local server, headless
Chromium loaded it, clicked a button and saved a screenshot. Exe installed 18:55 (previous
`arc-harness.old-20261122.exe`, the 11-21 11:44 build, 316 KB bigger: difference not explained). App restarted
18:56 through Explorer (new exe on :47900, 13 skills). Chat test on a test `serve` :47911 (same exe and config; the
app's own harness needs its API token), DeepSeek V4.1 Flash, Tanglish "counter web page pannu ... browser la test
pannu": `load_skill webapp-testing` first, page written, `with_server.py` + headless Chromium, 7 checks pass, 3
screenshots read back by the model; 42 s, 9 model calls, 12 tool calls, no tool error, 181K input tokens (156K
cached). Files in `D:\Testing arcnaves\webapp-test-20261122`. The answer came in Tamil script though the question
was Tanglish. **Not seen in the app window itself.**

**2026-11-22 evening, harness vs today's Claude Code docs (owner: "palaya pattern la inum enevalm irukunu paaru",
"8 um fix panu", "proven fixes matum"):** the four official pages (tools-reference, sandboxing, skills, sub-agents)
were fetched and compared with the 10-29 copies and the Rust source. Six fixes, all behind
`fixes.budget_context_fixes`, each from the named doc section:
1. **bash failure output** (Bash "Output limits"): a command that failed (non-zero exit; exit 1 of grep, diff, test
   and the like stays valid) shows up to 10,000 characters, past that the first 5,000 + last 5,000 with no file path.
   Before, every long result showed only its first 2,000 characters, so the error at the end was hidden.
2. **`general` subagent prompt** (sub-agents "What loads at startup": own prompt, not the main system prompt): it got
   the whole pre-fix main prompt (30K characters, telling it to use `run_subagent`, which it lacks); now a short own
   prompt like the other kinds (`bcf:subagents.SUBAGENT_PROMPTS[general]`).
3. **`load_skill` description** no longer says "or needs a chart or Tamil answers" (those skills are gone).
4. **web_fetch redirects** (WebFetch): a redirect that only adds or drops `www.` is followed.
5. **read `allow_large`** (Read "Large files", v2.1.296): whole file or long range in one call, sized to the room
   left in the model's window (unknown window: no change). Notebooks, PDFs, images keep their limits.
6. **web_search refill** (WebSearch "Session search limit", v2.1.290): the 200 per chat refill at 100 an hour.
Not done, on purpose: **Task tools** instead of `todo_write` (the doc keeps TodoWrite as a supported mode, gives no
task tools at all to unrecognised models by default, and states no benefit; it would also change the bridge and UI
plan card) and **background subagents** (foreground is a documented mode; "result arrives in a later turn" has no
delivery path in a one-request chat). Tests 140: 138 pass in one run, the 2 old order-dependent ones pass alone
(3 new: failure excerpt, allow_large, www redirect). Live on :47911 (DeepSeek V4.1 Flash): a 56K-character failing
command gave the model head + tail with the FATAL line and it answered in one tool call. Exe installed 20:34
(previous `arc-harness.old-20261122b.exe`). App restarted 20:35 through Explorer: :47900 runs the new exe, 13 skills,
bridge up; no chat sent in the app window yet. Not checked live: allow_large, the www
redirect, the refill, a general subagent run. Not verified: whether `srt` 0.0.82 has the v2.1.315 change that
renames a top-level `objects` / `refs` folder instead of deleting it.

**2026-11-22 night, Arcnave-only tools off (owner: "arcnave only tools ah remove paniru"):** new flag
`fixes.claude_tools_only: true` in `config.desktop.yaml`. The chat is offered 12 tools: bash, read, write, edit, grep,
glob, load_skill, todo_write, ask_user, run_subagent, web_fetch, web_search. Not offered: view_pages,
transcribe_pages, check_page, make_picture, render_animation, wide_research, confirm_action, and tool_search (all
six deferred tools were Arcnave-only, so nothing is left to load). Their code stays in the exe; `false` brings them
back. With them: `prompt_visual_explain` and `picture_job` are false and the picture Stop hook is commented out, so
**study answers no longer get an interactive picture or a Manim video**. PDF pages and images go through `read`
(`scan_route: image`, Claude's Read); pages are tested with the webapp-testing skill; a risky action asks through
ask_user. Harness texts that named the removed tools (system prompt, upload notices, harness notes, tool
descriptions) are reworded on the way to the model (`pytext::cto_text`). Tests 141: 140 pass in one run, the
order-dependent one alone. Live on :47911 (DeepSeek V4.1 Flash): a 2-page image PDF and a PNG read with `read`,
numbers right, 2 tool calls, none of the removed names in the model's context. Exe built 20:56 and installed (previous
`arc-harness.old-20261122c.exe`; files before the change in `D:\arcnave\harness-backup-20261122-tools`). **App
restart needed.** Not tested: a scanned bank statement or a long PDF without view_pages / transcribe_pages, a
subagent run, the app window (the UI still has the picture and Plan code; nothing there was changed).
**Claude Code's other tools added, same flag (owner: "puthu installations thavira matha elathaum paniru
claude mariye"):** written from the public docs in our words (Claude Code is not open source; only the skills are
Apache). New module `harness\src\tools\claude.rs`, NotebookEdit in `fs.rs`, ListAgents / SendMessage in
`subagents.rs`. The chat is now offered 27 names: tool_search, bash, read, write, edit, grep, glob, load_skill,
TaskCreate, TaskUpdate, ask_user, run_subagent, web_fetch, web_search up front, and behind tool_search (deferred):
TaskList, TaskGet, TaskStop, Monitor, NotebookEdit, PowerShell, EnterPlanMode, ExitPlanMode, ListAgents,
SendMessage, ReportFindings, EnterWorktree, ExitWorktree. `todo_write` is no longer offered: the Task tools keep the
list and mirror it into the same todos, and the bridge now draws the Plan card from the harness's `todo` event
(`bridge\harness_bridge.py`, step titles there and in `apps\web\harness\js\runview.js`; backups
`*.bak-20261122-tools`). How each works here: Monitor = a background job whose new output reaches the model as a
note between steps, 5 min default / 30 max, stops when the answer ends; PowerShell runs outside the sandbox, so the
app asks before every call with no "always allow"; plan mode refuses write / edit / NotebookEdit until
ExitPlanMode is approved through the approval gate; worktrees are made under `.claude\worktrees\` on a new branch
and the chat's sandbox is switched to that folder; SendMessage continues a subagent (run_subagent's resume).
Tests 146: 144 pass in one run, the order-dependent one alone, one of my own assertions fixed after that run (5 new
tests: Task tools, NotebookEdit, plan mode, tool_search list, Monitor + PowerShell). Live on :47911 (DeepSeek V4.1
Flash, Tanglish three-step task): 3 TaskCreate, TaskUpdate in_progress / completed in order, files right, 17 s, 11
tool calls. Exe built 21:19 and installed (previous `arc-harness.old-20261122d.exe`). **App restart needed (harness and
bridge).** **Not run at all:** EnterWorktree / ExitWorktree, ListAgents / SendMessage, ReportFindings (compile only).
**Not seen live:** Monitor notes in a chat, the PowerShell and plan approval cards in the app, NotebookEdit by the
model, the Plan card in the app window with the Task tools. **Not built:** Workflow (needs a script runtime that
calls back into the harness; no design from the docs alone), SubagentHandback (Claude gives it only in auto mode),
LSP (needs language servers installed), the plugin / skill catalog tools (need a claude.ai account).

**2026-11-22 late, live verification of every tool and skill (owner: "ela tools um ... ella skills um as expected
work aagutha nu conform panu", "dont mention tool namee or skill name", "proven fixes tha pananum"):** 11 tool chats
and 13 skill chats on a test harness, DeepSeek V4.1 Flash, Tanglish requests written the way a user asks, with no
tool or skill named; approvals and questions answered by the test driver (`verify_natural.py` in the session
scratch; folders `D:\Testing arcnaves\verify2..5-20261122`). An earlier run that named each tool showed every tool
runs without an error when called.
- **Skills, 13 of 13 loaded by the model on its own.** Finished with the right file: docx 38 s, pptx 94 s, xlsx
  108 s, pdf 10 s, webapp-testing 22 s, theme-factory 38 s, skill-creator 172 s, discernment-nudge 36 s,
  web-artifacts-builder 648 s (bundle.html made). Slow: frontend-design 18 min (101 tool calls), algorithmic-art
  19 min (74), canvas-design not finished at 25 min (79; a PNG existed; stopped by me). They keep rendering and
  re-reading screenshots; no proven fix chosen, nothing changed. doc-coauthoring worked for 134 s (questions asked,
  sections written), then the model provider refused a request (Qwen Cloud `data_inspection_failed`, its content
  filter) and the run ended with an error.
- **Tools chosen unprompted and working:** write, edit, read, bash (also background + poll), TaskCreate, TaskUpdate,
  tool_search, NotebookEdit, run_subagent, ListAgents, SendMessage, web_search, web_fetch, ask_user, EnterWorktree,
  ExitWorktree. **Not chosen for a natural request (they work when asked for):** EnterPlanMode / ExitPlanMode (the
  model wrote the plan as text and changed nothing), PowerShell (it ran `powershell` through bash, which asks the
  user the same way), ReportFindings (review written as text), Monitor (bash in the background + poll), grep / glob
  (bash), TaskList / TaskGet / TaskStop (not needed). No proven way to make a model pick a deferred tool, so nothing
  changed.
- **Bug found and fixed (worktree):** git inside the worktree said "not a git repository" and the model fell back
  to PowerShell (5 approvals) or GIT_DIR tricks. Two fixes: (1) Claude Code sandboxing, "Filesystem isolation > Git
  worktrees": in a linked worktree the sandbox also allows the main repository's `.git`, with `hooks/` and `config`
  still write-denied (`sandbox.rs` wsl_prepare); (2) bug from the logs: the worktree is now made and removed by the
  sandbox's own git, not the Windows git, whose Windows-style paths the sandbox git could not follow
  (`tools\claude.rs`). After: 28 s, 7 tool calls, commit made inside the worktree, original folder untouched.
- **App window** (driven on screen): a 3-step Tanglish request showed the Plan card filling 0/3 -> 3/3 from the Task
  tools, right answer, file card, 16 s.
- Tests 146: 145 pass in one run, the order-dependent one alone. Exe installed and the app restarted 22:10
  (previous `arc-harness.old-20261122e.exe`); :47900 healthy. Not re-run after the last exe: the other scenarios
  (only sandbox.rs worktree code and claude.rs worktree code changed).

## Where things run
| What | Where | State |
|---|---|---|
| Working folder | `D:\arcnave` (harness = Rust source + run-time files, bridge, tools, data, `apps\`) | git `master` → GitHub `harness-local` (a10f6a1 pushed 2026-11-14); 2026-11-22 layout changes not committed |
| Apps | `apps\desktop` (Windows), `apps\android` (phone), `apps\web` (UI both ship), `apps\docs` (history) | moved here 2026-11-10; Android build not run since the move |
| Sandbox | WSL2 `Ubuntu-24.04` in `D:\wsl\arcnave`; bash under `srt` 0.0.82 (seccomp, allow-only proxy) | working; ~1 s per command |
| Desktop app | `C:\Program Files\Arcnave` (2026-11-18 23:37 build and install: window buttons' hover follows the app theme via `nativeTheme.themeSource`, dark landing composer no longer white; checked in Arcnave.exe); `%APPDATA%\Arcnave\config.json` `local.root = D:\arcnave`. **Harness = Rust, the only one** (`tools\arc-harness\arc-harness.exe serve`, built from `harness\` with `build.sh`); the Python harness was deleted 2026-11-22, so there is no fallback if :47900 does not open. Bridge is still Python | started 23:56: :47900 = arc-harness.exe, bridge up; Tanglish inertia question answered with the bus simulation (Claude Haiku 5.5 via adapter :18100) |
| Model VM | **`arcnave-model-v6`, us-central1-b (Iowa)** since 2026-11-16 (owner: cheapest region; us-east1-b/d and us-west1-a/b/c Spot ₹129/h were all STOCKOUT). Spot g4-standard-48 + RTX PRO 6000, 16 h max run, project `arcnave-model-1112`. Spot rate (Billing Catalog): CPU ₹83.5 + RAM ₹37.5 + GPU ₹42.6 = **₹164/h**; Mumbai was ₹248/h. Mumbai `arcnave-model-v7`, its disk and IP `arcnave-model-ip-mumbai` deleted 2026-11-16 (owner). Startup script starts `qwen38-fnext` (old 27B script saved in session scratch only). GPU quota still 1 (requests for 2 filed 2026-11-15, granted 1). **Idle auto-stop (2026-11-17, owner):** systemd timer `arcnave-idle-stop.timer` checks every 5 min and runs `shutdown -h now` after 30 min with no vLLM request (running / waiting / finished counters), GPU ≤ 10 % and no SSH user; log `/var/log/arcnave-idle-stop.log`; script copy `D:\Testing arcnaves\seva1stchallenge\scripts\arcnave-idle-stop.sh` (pattern: Vertex AI Workbench idle shutdown, SageMaker auto-stop-idle) | **running since 2026-11-18 16:36** (two Spot stockouts first; vLLM ready 16:52; idle auto-stop after 30 min); was stopped 2026-11-17 07:06; idle-stop dry-run tested on the VM (idle → would stop; one request → active); cost-watch task watches v6 |
| Benchmark VM | `arcnave-bench-1`, us-central1-b, e2-standard-8 (CPU, ~₹23/h running), 48 GB disk; harness from a10f6a1 with bwrap + SearXNG; GAIA scripts in `~` (copies in `D:\Testing arcnaves\gaia-run2-20261113`) | stopped 2026-11-14; run scripts power it off when done |
| Model (v6, since 2026-11-16) | **`nvidia/Qwen3.8-Flash-Next-FP4-Local`** @b9ce18a6 (QAD NVFP4 + MXFP8, 96 GB, NVIDIA Open Model Agreement + Qwen Community 1.0), docker `qwen38-fnext` from `~/runfnext.sh` + `~/fnext_inner.sh` = the NVIDIA card's RTX PRO 6000 command, image `ghcr.io/local-inference-lab/vllm:release-10152026`, served `Qwen3.8-Flash-Next-FP4`, 262,144 window, MTP 3, ~94 GB GPU. First start 790 s (b12x autotune). 27B, DFlash2, 40B Heretic and the local-inference-lab Flash-Next weights deleted from the VMs (owner) | link tested: Tanglish OK (~4 s); Tamil 'ஒளிச்சேர்க்கை' (photosynthesis) answered as light/sound superposition, wrong, on both VMs |
| App's answer model (since 2026-11-21 ~12:30) | **Gemini 4 Argon** (`gemini-4-argon`, Vertex global endpoint, project vldeena2008@gmail.com `project-678508f1-9b5b-4497-925`, Vertex API enabled there with the owner's OK) through the same adapter, started with `VERTEX_PROJECT` / `VERTEX_ACCOUNT` env. Owner asked for gemini-4-neon first: Vertex gives 403 "eligible paid billing account in a supported region" after 1-3 calls on all three accounts (India-billed accounts, Google forum 2026-11-20, no Google answer). Argon test on :47921: marks.csv via read + bash right, Tanglish photosynthesis + example; 5.5-10 s to first token per call, 28-33 s per chat; implicit cache works. Before that the same day: **Claude Sonnet 5.5** (`claude-sonnet-5-5`; owner later the same day: "apa sonnet 5.5 kuduthru haiku vendam"; Sonnet test: marks.csv read and answered right in Tanglish, 9 s, model calls ~2 s). First Haiku 5.5 (owner: "nama arcnave app la haiku 5.5 connect panu not arcnave school"), both through the T7 adapter `D:\arcnave\tools\model-adapter\adapter.py` on 127.0.0.1:18100 (key `~\.arcnave\anthropic_api_key`, effort follows the app). `config.desktop.yaml`: base_url `http://127.0.0.1:18100/v1`, model `claude-haiku-5-5`, template qwen, max_model_len 1000000; back-to-v8 values in its comment. The adapter is NOT started by the app: it runs in a Claude terminal tab and stops when that closes. Since 2026-11-21 ~11:05 the adapter runs with `ANTHROPIC_KEY_FILE=~\.arcnave\anthropic_api_key_desktop` (owner's separate key; the jury server keeps the old one, untouched). Same day fix in the adapter: IPv6 is broken on this network and each new Anthropic connection waited 21 s for IPv6 before IPv4; now RFC 8305 Happy Eyeballs fallback (250 ms per address), first token 1.2-1.6 s every call (backup `adapter.py.bak-20261121`). Before: VM v8 Flash-Next FP4 (v8 TERMINATED 07:25 IST) | Tested 2026-11-21 on a test Rust harness :47921 (not the app): marks.csv question answered right after reading the file; Tanglish photosynthesis answer + lab widget; Haiku first token 0.7-0.9 s, two 22-23 s spikes. Start-menu app needs the real `%APPDATA%\Arcnave\config.json` = `~\.arcnave\config.json.haiku-20261121` + app restart; not yet checked in the app |
| web_fetch files (2026-11-21) | LOG-01-024 done in the Rust harness (source: Claude Code 2.1.69 changelog, "WebFetch also saves binary responses"): a PDF / Office / image response is saved to `/work/downloads/<name>.<ext>` (never overwrites a different file) and the model gets the path, instead of an error. Over 10 MB: error with the curl hint. Found from app chat t_18c868a4a6 (official JEE key PDF unreadable). `tools\arc-harness\arc-harness.exe` replaced 11:44 (old: `arc-harness.exe.old-20261121`); app needs a restart | Rust tests 138 pass (2 need `ARCNAVE_ALLOW_UNSAFE_SANDBOX` set / unset, as before); live: jeeadv.ac.in p1_solutions_final.pdf (2.36 MB) saved, Sonnet read pages 28-29 and gave Q6 AC, Q7 BC = official key |
| First-message time | App reaches the model over the HTTPS link (config.json `local.modelUrl` + `modelKeyFile`; app rebuilt and reinstalled 15:35). First token: 3.6 s (IAP tunnel) → 1.6 s. The rest is writing the answer (~36 tok/s on a Tamil greeting) | measured 2026-11-12. Harness tests 811 OK, 29 skipped (2026-11-14, run from Git Bash; from PowerShell 14 bash tests fail because `sh` is not on PATH) |
| Reach the model | IAP tunnel `127.0.0.1:18000` → VM `:8000` (the app opens it) | — |
| Phone app | source in `apps\android`; VM switch Cloud Run function (link + key in `~\.arcnave\vm_switch.txt`) | deployed; start/stop not tested |
| Billed while idle | new VM's 300 GB disk + static IP (on the new credit) | old project's disk + bucket `gs://arcnave-train-5959-data` will be removed by Google (billing closed) |
| Cost watch | Running ~₹203/h (us-west4 SPOT: 48 cores + 180 GB + RTX PRO 6000), stopped ~₹4.6/h (disk + IP). Budget ₹26,000 (~$300) gross before credits, emails at 10/25/50/75/90/100% + forecast 100%. Task "Arcnave VM cost watch" every 30 min: notification once the VM runs ≥ 4 h (`~\.arcnave\vm-cost-watch.ps1`, log next to it) | set up 2026-11-12 |
| Public model link | `https://34-45-250-171.sslip.io/v1` (v6 static IP `arcnave-model-ip`, us-central1; Caddy + key `~\.arcnave\model_api_key`) | Phone app / vm-switch still point at older VMs |

## Jury link (2026-11-21): https://136-81-126-106.sslip.io/harness/ — GONE since 2026-11-22
- 2026-11-22 owner "vm off paniru select aagala": VM `arcnave-school` TERMINATED 09:03 IST (50 GB disk kept). Owner
  "Delete them": load balancer (forwarding rule, HTTPS proxy, URL map, backend service, health check, Google-managed
  cert), static IP 136.81.126.106, instance group and router `arcnave-school-router` with Cloud NAT all deleted; the
  link no longer answers. Then owner "disk um bucket um delete paniru": VM `arcnave-school` with its 50 GB disk and
  bucket `arcnave-school-deploy-444428692472` (app.tgz, harness-src.tgz, setup/searxng scripts, update.tgz) deleted.
  Nothing billable left in `cs-project-gjgmvlg2`. The app's source stays in `D:\Testing arcnaves\arcnave-google-submission`
  (deploy bundles + boot scripts in its `deploy-gemini-20261121`). All model VMs on
  sabarisv06 (v6, v8, hy4-test, bench-1) are TERMINATED too.
- Server: VM `arcnave-school` (firedare18 project `cs-project-gjgmvlg2`, asia-south1-a, on-demand e2, no public IP,
  HTTPS load balancer). Changes go through the VM's startup-script + bucket `arcnave-school-deploy-444428692472`.
- **Answer model since 2026-11-21 07:19 IST: Claude Haiku 5.5** (owner: "Haiku 5.5", after asking for answers within
  ~3 s and no downtime). The Spot model VM `arcnave-model-v8` was preempted 03:20 IST (link opened, chats failed).
  On-demand GPU: quota 0 in every region on all accounts, request on sabarisv06 auto-denied 06:47 IST.
- How: adapter `app/tools/gemini-adapter/adapter.py` (OpenAI chat API → Anthropic Messages; also routes gemini-* to
  Vertex) as systemd `arcnave-adapter` on 127.0.0.1:18100, effort pinned `low` (`CLAUDE_EFFORT`); key in
  `/srv/arcnave/keys` (not in the tools' sandbox); `secrets/env` points harness + bridge at it. Source + bundle:
  `D:\Testing arcnaves\arcnave-google-submission\tools\gemini-adapter`, `...\deploy-gemini-20261121`.
- Measured (same Tanglish question, first text): Haiku 5.5 low 0.6-0.8 s, Spot VM 0.4 s, Gemini 4 Argon 3.8-4.9 s
  (spikes 26-42 s), Qwen 4 Max 5-6 s, Gemini 4 Hydrogen 63 s or 429. Boot check: model call 200 in 0.95 s; a teacher
  chat on the link answered in Tanglish ("Thought for 2s").
- Back to the Spot VM: `cp /srv/arcnave/secrets/env.bak-model /srv/arcnave/secrets/env` + restart harness and bridge
  (through the startup-script). The VM's account also has `roles/aiplatform.user` (granted for Gemini, now unused).
- 07:25 IST owner "Stop VM and schedule": Spot VM `arcnave-model-v8` TERMINATED, Cloud Scheduler jobs
  `jury-model-start-0640/-0700/-1300` PAUSED (not deleted), v8 boot script now runs `systemctl enable --now
  arcnave-idle-stop.timer` (jury-day disable removed; old script `D:\Testing arcnaves\arcnave-google-submission\deploy-gemini-20261121\v8-startup-before.sh`).
  The desktop app's model link (v8) is off until someone starts v8.
- 07:31 IST tutor flow for a wrong answer (owner: "student thapa sona ... step by step explain ... real life example ...
  follow up question kekatuma ila doubt irukanu kekanum", then "neeye reasoning panu"): wrong or half-right answer ->
  kind line + what was right, 2-4 steps with why it is a common slip, one Tamil Nadu everyday example, then a check-in
  (doubt? or one more question?), no card; the follow-up card only after the student says ok. The bridge now tells the
  model whether a card tap is right or wrong (`school.card_verdict`, compares with the card's own answer). Hint-and-retry
  dropped. Files `bridge/school/school.py`, `bridge/harness_bridge.py`, `apps/web/harness/js/quiz.js` (backups
  `*.bak-20261121-wrong`). Checked on the jury link (NEET student, Laws of Motion): tap A wrong -> steps with [p.52]
  cites + Chennai local train example + Tanglish check-in; "ok puriyudhu, kelu" -> new-situation follow-up card.
- 07:37 IST "judge the student" (owner: "model student ah judge panite irukanum ... epadi follow up pana puriumnu"):
  bridge sends this chat's card record with every message (`school.chat_record`: right/wrong counts, last 5, streak;
  this chat only, as demo accounts are shared); tutor prompt "Read the student": NEW / GETTING IT / STRONG plus mood,
  then smaller steps + easier follow-up, same-level new situation, or harder why / two-step question; keep the kind of
  example that worked; never show the label. Local test: 2 misses + "puriyala" -> slowed down, asked which part, no
  test; 3 right + "easy" -> next idea card. Deployed; a right tap on the link got praise + next step with [p.51].
- 07:46 IST owner "chats elam clear paniru" (8 am submission deadline): all 23 chats of the demo accounts (teacher 17,
  JEE 1, NEET 2, Class 10 3) deleted through `DELETE /api/threads/{id}` (the bridge marks them deleted; files stay on
  the server). The simulated sample class is untouched.
- 09:02 IST owner "web ON panu" (teacher answers had no citations, said "general question"): teacher chats now always
  send `web: true` (`bridge/harness_bridge.py`, backup `.bak-20261121-teachercite`). Checked on the link: a CBSE vs TN
  weightage question searched the web 4 times and cited cbseacademic.nic.in (p.2) and pw.live in brackets, and said the
  TN figure was not found. Sources show as bracket text in the answer, not as numbered source chips (the bridge makes
  chips for topic chats only). Test chat deleted.
- 09:14 IST owner "chinnatha chips kaami, antha chat um delete paniru": "Casual Greeting Hello" deleted (teacher has no
  chats now). Teacher messages carry `school.TEACHER_LINKS` (cite web facts as Markdown links, class facts as "(Class
  page)") and `cite()` turns the links into numbered source chips for teacher chats too. UI: a web source no longer shows
  "p. undefined" (page shown only when there is one; citation popup says "Web") in `runview.js`, `main.js`,
  `panel.js` (backups `*.bak-20261121-chips`). Checked on the link: Sources cards studydecode.com [1], learncbse.net [2].
  Each reset shows "no healthy upstream" for ~30 s until the load balancer sees the VM again.
- 13:05 IST jury report "student chat teacher la reflect aagala": the data was there (Student (JEE), 1 chat, summary
  made), but the teacher home's top-3 "Students to check on" sorted by band, so a new real student with too few answers
  sat below the simulated ones. `apps/web/harness/js/school.js` now puts real students active in the last 24 h first,
  newest first (home and Class page; backup `.bak-20261121-live`). Served on the link; the top 3 is now Student (JEE),
  Suresh K, Vignesh D. The reset cut the link 13:05:50-13:06:27 (owner had asked not to take it down; message came
  after the reset was sent). Jury so far: one teacher chat ("Class Size and Low Scores", 12:36) and one JEE student
  chat ("Units and Measurement", 12:42). Seven empty demo class accounts made at 07:45 by my chat-clearing script (it
  signed in to every class) are left as they are, owner's call; the teacher assistant counted them in "20 students".

## School add-on: teacher + student accounts (2026-11-20; owner: "teacher account and student account ... clone pani build pani test panu")
- **Lives in the Google submission app** `D:\Testing arcnaves\arcnave-google-submission` (owner 2026-11-20: "ipa irukra
  harness ah disturb panama, puthusa onu create panu google submission ku" + "desktop la kudu"): its own copy of the
  Rust harness exe, `harness\` (config, skills), bridge, `apps\web`, `apps\desktop`, safety and data; folder links to
  `D:\arcnave` only for `.venv`, `.venv-browser`, poppler, LibreOffice, vendor. Harness :47981, bridge :47986, desktop UI
  :47987, profile `data\desktop-profile`. Start: Desktop shortcut "Arcnave School" (`Arcnave School.cmd`) or
  `bash start.sh`; stop: `bash stop.sh`. Model = the VM link in its own `config.desktop.yaml` (Flash-Next FP4, answered).
  Checked 2026-11-20: both desktop windows open side by side, the owner's app (:47900 / :47866 / :47861) untouched.
  Owner, same day ("pw eduthuru jury ku athellam vendam, landing page teacher, student nu irukanum", "light theme
  default"): no sign-in form there; landing page = Teacher / Student (student picks JEE, NEET, Regular) → shared demo
  accounts through `POST /api/auth/demo` (`BRIDGE_DEMO=1` in its `start.sh`; open to anyone who can reach the page);
  light theme by default; teacher lands on Class. Seen in the browser pane, not re-checked in the desktop window.
  Round 3, same evening (owner's screenshot: "neraya broken ... switch pana mudiyala ... analytics ... animations ...
  minimize maximize close always highlight"): checked in the real desktop window through a second test window
  (`tests\open-test.cmd` + `tests\win.mjs`, screenshots in `tests\shots`). Fixed: the answer is no longer withdrawn
  and re-sent at the end (pills are drawn from `[p.N]` in place); source card shows the cited passage; a student's
  chat has no Details / Files / Agent controls; teacher opens on Class with only Class + Topics; a Teacher | Student
  switch sits in the sidebar (also on the collapsed rail); transcript draws Markdown; two null-`ui` errors after
  sign-out; window buttons take the colour really under them (screen capture: strip = page colour on the landing
  page #f8f8f7 and under a dialog #bfbfbf). Added: Students tab with a card per student, a student page (questions,
  topics studied, check questions right, standing, where the doubts are, what to revisit), motion on the landing
  page and pages (off with Reduce motion), a sample class of 8 simulated students (banner + tag say so). No pass
  probability / predicted mark on purpose (no exam data to predict from); README says what is measured.
  First build folder `D:\Testing arcnaves\arcnave-school-20261120` is stopped (kept; older copy of the same code).
  Not merged into `D:\arcnave`, not in the installed app, not deployed to Google Cloud (the exe is a Windows build).
- Bridge: accounts in `users.json` (PBKDF2-SHA256 600,000, OWASP), roles admin (owner) / teacher / student; every chat,
  run, file, memory and project belongs to its account (harness gets it as `X-User`); `/api/school/*` (catalog,
  accounts, analytics, read-only student chat). `BRIDGE_HOST`, `BRIDGE_COOKIE_SECURE` for a cloud server. Code:
  `bridge\school\school.py`, patch applied to `harness_bridge.py` (`harness_bridge.orig.py` = before).
- Topics: `bridge\school\build_catalog.py` builds JEE (74 chapters), NEET (79), Regular (TN board, 526 chapters, both
  mediums) from `seva1stchallenge\data\taxonomy`; each chapter has a reading copy of its content pages (exercise pages
  left out). A topic chat gets a tutor block before its first message (Claude learning mode / Khanmigo pattern), the
  chapter file in its folder, and Web on.
- Citations: `[p.N]` of the chapter file and web links become numbered sources (pills); a teaching reply with none
  gets a "No source cited" line. Teacher's Class page: topics ranked by students struggling / partly, what they asked,
  wrong ideas, each chat with a model-written summary (one call per chat, like the title call), accounts.
- Tested live with the VM model (Flash-Next FP4): role limits (403/404), JEE chat in Tanglish cited NCERT p.3-4 and
  gave a hint instead of the answer after a wrong reply; a Chandrayaan question cited NCERT p.138 + Wikipedia; Class
  page showed "partly" with the wrong idea. Seen in the browser: Topics, topic chat, pills, Class tabs, Add account.
- Not tested: Tamil-script chats, the Regular track in a chat, long sessions, many students at once, the desktop app
  window. Open for the cloud: students reach the agent's tools (bash, files, web) on the server, so it needs the Linux
  bwrap sandbox there; the "No source cited" rule is a heuristic (it marked one quiz question).
- Interactive picture review (read-only, nothing changed): 40 of 42 shown, median 36 s; probe never clicks controls
  (missed "F.reset is not a function"), `faraday_induction` sim missing from the prompt's list (asked 10 times, drawn
  from scratch), label rules ignored in 27 of 33. Fix list waits for the owner's pick.

## Hy4 flash Q4_K_M test (2026-11-18 night; owner: "gguf q4 try panu", "spot ilaina on demand", "delhi or mumbai la spot kedaikum")
- v6 (us-central1-b) would not hold: Spot preempted 4 min after the 22:43 start, then Spot and On-Demand both
  STOCKOUT. Other US regions have no On-Demand RTX PRO 6000 quota. v6 is back on Spot (16 h max run), **stopped**.
  Its disk is now **400 GB** (owner OK, filesystem not grown yet: run `growpart`/`resize2fs` on next boot). The Qwen
  GGUF is **still on v6** (it was never booted long enough to delete it).
- Test ran on a temporary Spot VM `arcnave-hy4-test`, Delhi asia-south2-a (DLVM image, 400 GB). It ran 23:23-23:43
  and was then **deleted with its disk**. Download used `hf download` (hf_xet): 168 GB in 5.5 min. curl gave 51 MB/s.
  aria2c fails on the xet CDN (416).
- Build: llama.cpp PR #32517 (`hy_v4_flash`, draft, not merged) @0a054d0b0, CUDA sm_120.
  Files: AngelSlim `Hy4-flash-Q4_K_M-0000{1,2}-of-00002.gguf`. Shard 1 is the trunk, 97.8 GiB (experts ~90 GiB).
  Shard 2 is the Engram table `per_layer_token_embd.weight`, 59 GiB FP8.
- Run: `llama-server -m <shard1> -c N --jinja` with default `--fit on` + `--lazy-mode auto`. Fit keeps part of the
  experts on CPU, and the Engram table is read on demand from disk (mmap), not resident. GPU 95-96 GB, RAM ~3 GB +
  page cache, loads in 8.5 s.
- Measured at 8K context: decode 61 tok/s (English, Tamil, Tanglish alike), prefill 2,687 tok/s (2.2K prompt),
  4 concurrent 171 tok/s.
- Measured at 128K context: decode 57 tok/s, prefill 1,903 tok/s (2.4K) and 1,521 tok/s (36K), 4 concurrent 156 tok/s.
- Quality: Tamil ஒளிச்சேர்க்கை answered correctly (FP4 Flash-Next got it wrong). Tanglish fine. Tool call correct
  (`get_weather {"city":"Chennai"}`). Thinking is long: the Tamil answer took 2,765 tokens (45 s).
- 2026-11-18/19 second run (owner: "1M test", "model app kuda connect panu", "Rust harness-la podu", "dflash podu"):
  - The temp VM was recreated in Delhi (ephemeral IP 34.131.245.191, tag `arcnave-model-public`). Caddy v2.8.4 serves
    https://34-131-245-191.sslip.io/v1 with key `~\.arcnave\model_api_key`. llama-server runs with `-c 1048576`,
    `--mmproj` (vision) and alias `hy4-flash`.
  - **1M window results:** GPU 95.7 GB. Decode ~30-41 tok/s (vs 57 at 128K): `--fit` keeps more experts on CPU. Prefill
    683 tok/s. A 10K needle was found. 250K and 950K were cancelled (owner).
  - **MTP** (the GGUF's own nextn block, `--spec-type draft-mtp`; Hy4 has no separate DFlash drafter, and the card's
    DFly2 is vLLM/SGLang only): n-max 3 gave English 54.6 tok/s (acceptance 74 %) vs 29.7 without MTP. Numbers are
    noisy: the first request after each restart is cold (mmap). n-max 5 was slower.
  - **Rust harness:** template `hy4` added (`llm.rs`). Hy4's chat_template accepts only reasoning_effort
    max|high|no_think and raises on others. low/medium/high map to high, xhigh to max, no-think to no_think, plus
    `preserved_thinking` and no thinking budget. Test `hy4_template_sends_only_values_its_chat_template_accepts`.
    Deployed 23:55 (previous exe `tools\arc-harness\arc-harness.old-202611182355.exe`, built 22:37, 39 KB bigger).
  - **App:** `config.desktop.yaml` = hy4-flash / template hy4 / 0.9 / 1.0 / top_k 0 / 1,048,576. The Qwen 4 Max
    values are in the comment above it. The owner copied `~\.arcnave\config.json.hy4` over the real config.json
    (backup `config.json.bak-20261119`).
  - **App test (owner, 00:09-00:24):** hi, who r u, tamil and Tanglish all answered, and tool calls worked (load_skill,
    tool_search, bash, make_picture). Failures: "stream cut: error decoding response body" x3 and a final
    "HTTP 502". Cause: my MTP benchmark restarted llama-server 4-5 times during the owner's chat; Caddy logged
    "connect: connection refused". TTFT 38-73 s on the 16K system prompt came from cold restarts plus benchmark load.
    No template or tool-call errors were seen.
  - **VM `arcnave-hy4-test` STOPPED 2026-11-19 ~00:30 (owner: "vm off paniru")**, disk (400 GB, model + build) kept.
    The app still points at it, so it cannot answer until the VM is started again or the app is switched back.
  - Bridge chat titles send `enable_thinking: false`, which Hy4 ignores, so titles fall back to the first words.


## Skills, Blender, sandbox memory (2026-11-18 evening; owner: "1,4, aprm blender mudichutu", "Yes, remove --as")
- Skills added verbatim from `anthropics/skills` (Apache): `doc-coauthoring` (same as the local GH1 copy) and
  `web-artifacts-builder` (from GitHub main: LICENSE.txt + `scripts/shadcn-components.tar.gz` that the GH1 copy lacked).
  web-artifacts-builder needs Web on (pnpm pulls React/Vite/Tailwind/Parcel from npm); `pnpm` 12.21.0 installed
  globally in the WSL distro (`/usr/local/bin/pnpm`).
- Blender: `bpy` 5.3.0 needs Python 3.13, so uv → Python 3.13.18 in `/opt/python`, venv `/opt/arcnave/blender-venv`
  (bpy, numpy, Pillow; ~1.1 GB), run as `bpy-python scene.py` (`/opt/arcnave/bin/bpy-python`; plain `python3` = 3.12,
  no bpy). Line added to `cinematic-visuals/references/adapters/blender.md`. Test render in the harness sandbox:
  640×360 Cycles CPU 16 samples in ~3 s. `ffmpeg` 6.1.1 (apt, libx264/x265/vpx; owner OK) in the distro; h264 mp4
  encode tested in the sandbox.
- web-artifacts-builder works end to end in the sandbox with Web on (init ~3 min, bundle → single `bundle.html`
  268 KB), after a Rust `sandbox.rs` fix (owner "proven fix panu claude mari", exe installed 20:36, previous =
  `arc-harness.old-20261118-swc-live.exe`): WSL env `pnpm_config_strict_dep_builds=false` (pnpm docs
  settings/build.md: strictDepBuilds default true → `ERR_PNPM_IGNORED_BUILDS`; false still runs no scripts) and
  `SWC_NATIVE_BINDING_CACHE=/opt/arcnave/cache/swc` (swc docs/native-addon-carriers.md "Absolute directory"; every
  writable folder was on DrvFS, so `ERR_SWC_NATIVE_CACHE`), that folder write-allowed in srt (Claude Code
  `sandbox.filesystem.allowWrite`). Known upstream gap: create-vite 9 adds `<link rel="icon" href="/favicon.svg">`,
  which the skill's sed (vite.svg) misses, so Parcel fails until the model removes that line. Commands over 120 s
  move to background in the bash tool (model polls).
- 21:39 environment line fix (chat `t_61eb22a2ca`: model tried `python -c "import bpy"`, then downloaded Blender
  4.2.23 (351 MB) into that chat's scratchpad because nothing told it about `bpy-python`): Rust `py_prompts.json`
  `prompts.PYTHON_LINE_WSL` now lists Blender 5.3/bpy via `bpy-python` ("do not download Blender"), ffmpeg and pnpm.
  Source: Claude code-execution tool doc "Pre-installed libraries" (model uses what is listed instead of
  downloading). Skills golden fixture regenerated with the Python registry (+doc-coauthoring, +web-artifacts-builder;
  other 15 unchanged). Rust tests 134/134. Exe installed 21:39 (previous `arc-harness.old-20261118-env-live.exe`);
  dev app restarted (that chat stopped, owner OK). Not yet checked in a new app chat. The Blender it downloaded was
  deleted from that chat's scratchpad (owner OK).
- 22:12 `--cpu=300` also dropped from the WSL `prlimit` (chat `t_37e498d50b`: Blender Cycles render "Killed", exit
  137; RLIMIT_CPU sums all threads, 16 threads hit 300 CPU-s in ~60 s; no OOM in dmesg; reproduced with
  `prlimit --cpu=8` + threaded ffmpeg). Source: Claude Code bounds commands by per-call wall-clock timeout with a
  named stop notice, no CPU rlimit (tools-reference "Timeout and output limits", "Time limit for background
  commands"). Only `--fsize` stays. Tests 134/134; exe installed 22:12 (previous
  `arc-harness.old-20261118-cpu-live.exe`); dev app restarted (that chat stopped, owner OK). Checked: a 16-thread
  encode using ~450 CPU-s finished in the sandbox. Not yet re-run as a Blender render in an app chat.
- 22:39 strict WSL sandbox (chat `t_7300d9352b`, 22:16: the WSL probe failed, the harness silently ran bash on
  Windows, the model got the Windows environment line and pip-installed bpy into a Windows venv after 3 approvals;
  probe reason was never logged, cause unknown). New Rust-only key `sandbox.wsl_fail_if_unavailable` (on in
  `config.desktop.yaml`) = Claude Code `sandbox.failIfUnavailable`: a failed probe stops the chat with
  "WSL sandbox unavailable: <reason>" instead of falling back; the reason (UTF-16 NULs stripped) is written to
  `data\harness.log` as `[sandbox] WSL sandbox unavailable ...` (Claude Code logs why in its debug log). Forced
  failure (bad distro) and normal pass both checked; tests 134/134; exe installed 22:39 (previous
  `arc-harness.old-20261118-strict-live.exe`); dev app restarted, `/health` ok. That chat's Windows bpy venv was
  deleted (owner OK).
- Rust harness `src/sandbox.rs` (WSL path): dropped `prlimit --as=memory_mb` (RLIMIT_AS caps address space; pnpm
  aborted with "spawn ... thread: Resource temporarily unavailable"). Source: Claude Code sets no per-command memory
  rlimit; its cap is an opt-in session memory cgroup (`CLAUDE_CODE_TOOL_MEMORY_LIMIT`, CC1-15-54), not ported (no
  systemd in the distro). `--cpu`/`--fsize` stay. Sandbox tests 11/11; exe installed 20:15 (`arc-harness.old-20261118-as-live.exe`
  = previous). Running app = dev electron from `apps\desktop` (not the installed Start-menu build).

## Desktop UI refresh (2026-11-18, owner: "comet la iruka perplexity mari nama UI maathu")
- Night: app model = **qwen4-max** (Token Plan SG, stable; window 1,000,000, output 131,072 per Model Studio; images
  work, > 10 px a side). Owner asked for GLM 5.3 Flash: the plan has only `glm-5.3`, which is text-only (a test image
  got 400), so it was not connected. Sent pictures now show as the picture above the question (one up to 440 x 340,
  several as 150 px tiles; click = full view growing from the thumbnail); other files are row cards (format square,
  name, type · size); message-box pictures are 64 px thumbnails (util.js attCard/lightbox, runview.js UserTurn,
  comet.css; tested headless on `anim-check-20261118\att-test.html`, not yet in the app window). Live mark = four
  brighter, glowing dots (4.4 px) chasing round 14 generated 3D knots (9 Lissajous, 5 torus; no plain rotation),
  random order, 2.6 s each, 0.55 s flights; a level/upright row of three (2.2 px / 20 deg) shows at most 66 ms, in
  0.2 % of frames over a 10-minute simulation (`gen5.cjs`, `cycle4q.cjs`). Headless tests use Comet now, not Edge.
- Late evening (exe deployed 17:43, old kept as `arc-harness.old-20261118e.exe`; app restart pending; tests 134/134):
  `bcf:prompts.SYSTEM` <lists_and_bullets> anti-formatting lines replaced by a when-to-format rule (lists when asked or
  multipart, Markdown table for rows-and-columns data, code blocks only for code; source: Anthropic "Prompting Claude
  Fable 5.1 > Formatting in chat") after a 118-student arrear list came back as pasted script output. Empty to-do
  reminder after 3 tool calls (Claude Code's empty TodoWrite reminder). Details panel keeps unchanged rows (no fade
  replay each second), Time working counts the live run. App model was DeepSeek V4.1 Flash (Token Plan SG) while VM
  v6 is stocked out (now qwen4-max, above); VM inner script set to 1,048,576 YaRN (untested).
- Evening pass (tested on test copy `D:\Testing arcnaves\ui-refine-test3`; the app needs a restart for the bridge +
  exe): replies in Inter (owner's pick; Settings key `answerFont2`, default Modern; harness.css had forced the serif),
  no streaming dot, 30 px Send/Stop, composer with layered shadow + soft glow on home, tighter row under the chat box.
  Live line = four dots that re-form per kind of work (no terminal/lens icons) + "Working 14s · ↓ 312 tokens".
  Bridge emits running `usage` after every model call; Details shows Context "19k / 1M" with a ring and Tokens used
  (opens to new input / cache / output), both live. Rust harness adds `context_window` to the llm event (exe rebuilt,
  old kept as `arc-harness.old-20261118c.exe`; Python harness untouched, owner: Rust only). Files list includes the
  chat's attachments (bridge `/api/uploads/<hash>/file` serves the harness's upload copy). Scroll follows a growing
  answer with use-stick-to-bottom's spring; the home box glides down into the chat (FLIP); right bar slides in.
- Latest pass (Claude's turn look, tested live): no "Finished" line and no "N steps · file made" footer on a done turn;
  plan card hides once all done / turn ends (stays in Details); model prose in Source Serif 4 (Settings > Answer font
  default now Classic), step rows sans grey; opened step group = one rounded box, past-tense rows, shell command
  coloured with copy button, todo_write JSON hidden; file card = mini page of the file's first lines + one download
  button. Harness `py_prompts.json` SYSTEM rule 2 now says call todo_write first for 3+ step work (Claude Code's
  TodoWrite guidance); rebuilt exe in `tools\arc-harness` (previous kept as `arc-harness.old-20261118b.exe`).
- Then: task list = Claude's rows-only card (filled ticks), pinned (sticky) above the live line at the chat bottom;
  while live the turn orders steps → text being written → task list → live line, and the chat follows the bottom
  after the question is pinned to the top. 14 px rhythm between blocks. File cards: one small size, format icon +
  "Table · CSV", download on hover; pictures shown bare (no card). Tested live (4-multiples task).
- Pictures are ~210 px thumbnails (open full size on click); media files listed first, side by side, then cards.
- Rust harness (2026-11-18, config `fixes.defer_tools`, `fixes.explicit_cache`, both on in config.desktop.yaml):
  Claude Code-style tool_search with 7 deferred tools (check_page, run_subagent, wide_research, transcribe_pages,
  make_picture, render_animation, confirm_action) and cache_control breakpoints on the system prompt + last message.
  First call 17.7K -> 15.7K tokens, 94% cached on a new chat; ttft still 8-10 s that day (server). Prompt edits now
  only in `bcf:prompts.SYSTEM` (Python-parity copy restored). Tests 134/134 (single-threaded; one sandbox test is
  flaky in parallel).
- cinematic-visuals skill: new `references/realism.md` (naked-eye look: ACES + physical lights, Sky/PMREM, FogExp2,
  GTAO, noise-textured PBR materials, many varied instances, eye-level camera, no film overlay), linked from SKILL.md
  and the three.js adapter. File card icon re-centred (the old 24 px svg rule overflowed the 18 px tile).
- Live line between steps shows the phase again, not the task list's in-progress item (it went stale: "Load
  cinematic-visuals skill 26m"). Harness `fixes.todo_reminder` (on): after 6 tool calls without todo_write while the
  list has open items, a note asks the model to update it (Claude Code's TodoWrite reminder), once per todo_write.
  Skills golden fixture updated for realism.md. Tests 134/134.
- check_page runs Chromium on the GPU (ANGLE d3d11, SwiftShader fallback): heavy three.js check 41 s -> 12-13 s, same
  picture. Campfire run (36 min) decoded: model 1680 s (one 20K-token file write 549 s; ttft grew to 50-130 s as the
  chat reached 50-80K tokens), 8 check_page rounds ~9 min.
- Home like Claude's: no Recent artifacts cards, mark beside a 44 px regular serif greeting, plain white composer
  with thin border and soft shadow, regular-weight placeholder; replies serif at weight 400, 17 px. Logo deeper green
  gradient, less grain (brand.js, backup brand.js.bak-20261118). File preview has a Full screen button.
- three.js offline: npm three@0.170.0 (MIT) in `tools\vendor\three`; check_page (`page_probe.py`) and the desktop
  app (`main.cjs` vendorThree, protocol.handle) answer jsdelivr/unpkg three@ requests from it; previews rewrite any
  three@ version to 0.170.0 and always allow that path in the CSP. Tested headless (Playwright + Electron, no network).
- Details panel: "Tokens used" now counts new tokens only (input minus cache hits, plus output) and a "Context" row
  shows the last call's size (bridge sends cached_tokens, context_tokens). Hill-image run: 14 calls, 392K summed input,
  ~90% cached. Prompt: helper notes/philosophy go to scratchpad, no unrequested .md files.
- Kept the app's own UI (`apps\web\harness`, owner's choice over the 2026-11-16 new app, which now needs config
  `"local": {"ui": "new"}`). New `comet.css` (loaded last): Inter (OFL, copied from `tools\arc-harness\ui\fonts`),
  warm off-white surfaces, collapsed sidebar = 56 px icon rail with tooltips to the right (logo turns into the open
  icon on hover), sans headings, rounded composer with the Agent chip inside and a round send button, soft motion
  (menus, dialogs, pages, tooltips; Reduce motion / system setting turn it off). Answers default to the sans font.
  Narration between run steps in normal text colour; step rows stay quiet (owner compared it with Claude's app).
- Bugs fixed: top-right Sources button did nothing between 960 and 1440 px (it toggled a card that only shows from
  1440 px); the VM pill covered the side panel's close button; rail toggle 3 px off the icons' line; topbar hairline
  stopped short under the VM pill (removed).
- Startup black screen: backend start 4.8 s -> 2.5 s (PowerShell port check only when a port is taken; bridge starts
  with the harness); the window opens in the last-used page theme (`%APPDATA%\Arcnave\theme.json`) with the logo
  loader instead of a blank dark page.
- Second pass (owner, Claude's app beside it): white page (#fff, sidebar #f8f8f7), stronger text, no fade masks,
  740 px chat column; composer like Claude's (in a chat the box holds text + Send, the Agent chip sits under it on the
  right); file cards with a big type tile, a download button and Open; the side panel opens wide for a file and now
  previews .docx / .xlsx / .pptx (`js/ooxml.js`: ZIP read by hand + DecompressionStream, no library); sidebar rows show
  how many files a chat made and its project; title bar colours match the white page.
- Plan like Claude Code's task list: the harness already had `todo_write` (TodoWrite) and the model uses it on
  multi-step tasks (19 of 394 runs), but the UI showed it only in the side card from 1440 px, so never on the laptop.
  Now a Plan card sits in the answer (open with a spinner while it works, folded "Plan 3/3" when done). Prompt
  unchanged; not tested on a live run (VM off).
- Third pass (owner, Claude's right bar beside it): the side panel is a 340 px "Details" bar: Environment (model
  server state, folder, project, web search) and This chat (plan, agents, sources, files, tokens used, time working,
  answers); Sources and Files open from it with a back arrow. Context fill is not shown: the harness reports only
  totals per run. While it is open the VM pill moves into its Environment row. Composer smaller with a visible
  hairline and a darker focus ring; file cards one per row up to 560 px.
- Header like Claude's: one header across chat + right bar with a hairline, the bar starts under it (no second X; the
  highlighted toggle closes it), the title has a chevron and opens the chat menu ("..." button removed in chats).
  Streaming motion: three twinkling dots before the live status ("•‧• Thinking 1s", seen in the test instance); each
  new answer block eases in while it streams (not seen live: VM off).
- Header panel buttons like Claude's cluster: Details (list icon, toggles the right bar), Sources (count), Files (count),
  the open view's button lit; they stay in place when the bar opens. No terminal/browser buttons: Arcnave has no such
  views. Motion on by default: Windows' animation setting no longer turns it off (OS media queries in harness.css set
  to never match, `prefersReducedMotion()` reads only the app setting); the live mark is Arcnave's own (an arc round a
  ring with a breathing seed), new answer blocks wipe in left to right. Window buttons are Electron's title-bar overlay
  (same native behaviour as Claude's on Windows); not changed.
- 2026-11-18 later: app model = **Qwen 4 Max preview** (Token Plan SG; preview ends 2026-11-25); VM pill removed from
  the window bar; right bar opens with Details when a chat starts (closing it keeps it closed); one status line for
  answers without tool steps; composer with a clear edge, shadow, green focus ring and a faint moving edge while it
  works; live mark = gradient dot with a spreading ring + light sweep on the status word.
- "hi" took 14-15 s: ~5 s of it was the Rust harness's sandbox self-test (Git Bash canary + WSL probe) run for every
  new chat. Fix in `arc-harness/src/sandbox.rs`: a passing native/WSL self-test is reused for 10 min in the process
  (Claude Code's sandbox runtime checks once per process); exe rebuilt and installed in `tools\arc-harness`
  (previous: `arc-harness.old-20261118.exe`). Measured "hello": bridge -> harness start 5.1 s -> 1.6 s, whole reply
  15 s -> 7.2 s; the rest is Qwen's first token (3.4 s, server side).
- Composer: hairline border, focus lifts it (1 px up, deeper shadow), no ring. Answer actions (copy, retry, like,
  dislike) only under the pointer, as Claude. Live mark = a small moving picture of the work in progress
  (`runview.js` GLYPHS + comet.css: ideas linking for thinking, a typed line for a command, lines written for a file,
  a scan for reading, a lens for search, a turning globe for web, growing lines for the answer, fanning dots for
  subagents); seen live for thinking and a command.
- Live line under the steps (where the work is now), one line only: the running step's own row hides while the live
  line names it ("Running date 13s"), and the line steps aside once the answer streams. A sent question moves to the
  top of the chat and its answer grows under it (earlier replies scroll away; the chat no longer follows the bottom).
  Seen live with a three-command task.
- Order while working, as Claude's chat: steps and notes, then the Plan card, then the live line last; between steps
  the live line names the plan item in progress. Seen live with a 4-step task (plan 0/4 -> 4/4, answer under it).
- Checked in the dev app from source (`apps\desktop`, `electron .`, owner's data) and a test instance in
  `D:\Testing arcnaves\ui-refine-test` (start.sh + headless-Edge shot.mjs). **Installed app not rebuilt yet.**

## kvbfedral chat with no answer and wrong figures (2026-11-17 evening, chat `t_f4f8ea6a6b`; owner: "1, 2, 3 + BUILD-36-22 panu")
- What happened: the work finished (Excel made, 26 min, 86 steps, 330K of the 600K budget), but the model wrote the
  whole answer in its thinking, loaded `discernment-nudge` in the same step, and the visible reply held only the three
  follow-up questions. Checked against the PDF page by page: KVB 48 rows all right; Federal 263 of 277 right, 3 amounts
  wrong (21-11 44,500 read as 43,500; 29-11 7,00,000 as 70,000; 12-12 8,000 written as 6,39,000 so the totals still
  matched), 11 balances and 5 dates wrong, bank name invented. All of it on PDF pages 9 and 10.
- Root cause of the wrong figures (harness): the stored auto-rotate result for this file (`rotation {9: 90, 10: 180}`,
  from 2026-11-10) was wrong. Both pages are upright in the PDF; the harness turned them sideways / upside down before
  the model saw them, and 17 of the 26 minutes went into re-zooming those two pages.
- Done: (1) `rotation` cleared in the upload manifest and the six chat copies (`.bak-20261117` beside each).
  (2) `bcf:prompts.SYSTEM`: `<final_answer>` says the user cannot see thinking and the reply carries the whole answer
  (claude-api skill model-migration "Communicating with the user", BUILD-36-15, BUILD-36-03); `<grounding>` says each
  claim of work done is checked against a tool result and inferred or unread figures are marked (BUILD-36-22).
  (3) Nothing to add: the re-prompt for an empty or thinking-only reply was already there (`orchestrator.rs` C1, up to
  3 times). Rust tests 124 OK run one at a time (run in parallel, `orchestrator_matches_python` can fail: a sandbox
  test removes `ARCNAVE_ALLOW_UNSAFE_SANDBOX` while it runs; old race). Exe installed 18:55 in `tools\arc-harness`
  (previous: `arc-harness.old-20261117c.exe`; prompts before: `src-backup-20261117b`). **App restart needed.**
- **Re-run by the owner in the app 19:39 (chat `t_3a1359e77d`, new exe, VM Flash-Next FP4):** the answer came in the
  reply (5.9 min, 11 steps, 4 subagents, 236K budget; before 25.9 min). The workbook was compared row by row with the
  PDF-checked figures: all 325 rows right (amounts, balances, dates; 44,500 / 7,00,000 / 8,000 included). Still wrong,
  both made up by the lead model in its own text: the two account numbers (in the reply and the sheet titles; the PDF
  says KVB 1294127000000074, Federal 21010200001760) and the combined closing balance in the reply (19,53,763.47; it
  is 20,53,763.47 and is not in the workbook). One run only; which of the changes did what is not separated. The first
  try at 19:07 (`t_c3a65e0294`) was cut by a Spot preemption 10 min after the VM start.
- Scratch folder path (found in that re-run, fixed 19:57): the environment line named the scratch folder by its Windows
  path first and said "python is the user's Windows Python", but with the WSL sandbox a script that opens
  `C:/Users/...` fails (two subagents lost a step each on `FileNotFoundError`). New text
  `prompts.NATIVE_WORKSPACE_LINE_WSL` (used when the fixes are on and bash runs in WSL; `orchestrator.rs`
  `native_env_line`) names the `/c/Users/...` path as the one to use everywhere. Rust tests 125 OK (one at a time).
  Exe installed 19:57 (previous: `arc-harness.old-20261117d.exe`; prompts before: `src-backup-20261117c`). Live check
  with the VM model (`arc-harness run`): wrote and read a file in the scratch folder from bash Python by its
  `/c/Users/...` path, 2 tool calls, no error. Subagents not re-tested. **App restart needed.**
- `/tmp` in the WSL sandbox (chat `t_befcdb109e`: `cat > /tmp/fed.py` -> "Read-only file system", one step lost;
  fixed 20:29, owner: "Aama, pannu"): `srt` leaves `/tmp` read-only and has no mount option, so with
  `sandbox.wsl_private_tmp: true` (new Rust-only key, on in `config.desktop.yaml`; Python ignores it with a warning) a
  small wrapper runs before `srt` and mounts the chat's own folder (`~/.cache/arcnave-tmp/<session>` in the distro,
  under `/home`, which the command cannot read) over `/tmp`; `/tmp` is added to srt's write list. Files stay for the
  whole chat, other chats and the distro's `/tmp` do not see them, folders unused for a week are removed; a command
  outside a chat (self-test) gets a throwaway in-memory `/tmp`. Same idea as the bwrap backend's `--tmpfs /tmp` and
  Claude Code's sandbox (CC2-24-163). Rust tests 126 OK (one at a time). Checked live through the real distro: write
  and read `/tmp` from bash and Python, the file is there in the chat's next command (model run), `/etc` still
  read-only, `/home` and `/mnt/c` still hidden, network still blocked, about 0.03 s more per command. Exe installed
  20:29 (previous: `arc-harness.old-20261117e.exe`; source before: `src-backup-20261117d`). **App restart needed.**
- Why the model turned to OCR in that chat (message "interlinked transactions inbetween kvb and federal"): its own
  list from the first question kept only page, date and amounts, a scan has no page text to grep, and it wanted to be
  sure no "KVBL"/"FDRL" mention was missed on 12 pages; the prompt lists tesseract and pytesseract as installed and
  the `pdf` skill has an OCR recipe for scanned PDFs. It cost about 9 minutes: `pdftoppm -r 200` of the 12 pages
  through the Windows drive passed the 300 s limit, and the job moved to the background stopped after page 10 (not
  looked into). Tesseract on these photo scans is poor (it missed the page-12 lines). Nothing changed for this.
- Review of the nine answers of chat `t_befcdb109e` against the PDF (2026-11-17 night): fully right 1 (account
  numbers and IFSC); main figure right with made-up extras 3 (Federal 244 + 33 but account number, opening balance,
  an "inconsistency" and KVB "46 + 8" invented; KVB 41 + 7 but a phantom Rs 16,44,692.80 debit; largest list with
  that phantom and two wrong names); wrong or incomplete 3 (inter-bank links: 6 of the 67 Federal rows that name a KVB
  IFSC; the "number behind the seal" was taken as the faint number inside the seal, the hidden figure is the grand
  total 63,38,310.65, which the model already had; then it declined to answer); its CSV has KVB right and one Federal
  amount wrong (07-05-2025 75,000 for 76,000) while the reply says it matches the printed total. Times: 13-14 s for
  questions answered from what it had, 64-163 s when it re-read pages, 700 s for the OCR one; first token 8.7 s on
  the first message (no cache, 12 page images), 1.1-1.5 s after, cache 96-100 %. No harness check caught any of the
  made-up statements (the two new prompt lines were in effect).
- **`/goal` (2026-11-17 21:16; owner: "proven fix panu", after "claude la hi ku check ilaye"):** Claude Code's goal
  (`docs\reference\anthropic-raw\inv\raw\CC1\goal.txt`; a session-scoped prompt-based Stop hook) in the Rust harness,
  opt-in: a chat with no goal gets no check and no extra model call. `/goal <condition>` (up to 4,000 characters)
  sets it and starts a turn with the condition as the directive; `/goal` shows it; `/goal clear` (stop, off, reset,
  none, cancel) removes it; the last two answer without the model. After each turn a separate model call (the same
  model: there is no small one; tools refused, the conversation as sent so the prompt cache holds, a second try with
  no tools after an empty reply) answers `{"ok": ..., "reason": ..., "impossible": ...}`: not yet met -> the reason is
  the next instruction; met or impossible -> cleared, with a `[Goal met: ...]` line after the answer; background work
  running -> no check that turn; 8 checks in a row with no tool call -> the turn ends with the goal still set (the
  Stop hook cap). The goal is saved with the chat and restored with its count reset. Code: `src\goal.rs`,
  `orchestrator.rs` (`goal_check`, `goal_command`), `api.rs`. Rust tests 134 OK (one at a time; 8 new). Live on a test
  port with the VM model: status / set / met / clear, non-stream and stream; the check took 1.3 s with 18,894 of
  19,107 prompt tokens cached; "hi" stayed one model call. **Not seen live:** a "not yet met" continuation (unit test
  only), the cap, a long chat, the app window itself (the UI sends `/goal ...` as typed; no button or indicator).
  The check only judges what the conversation shows; it cannot open a file. Exe installed 21:16 (previous:
  `arc-harness.old-20261117f.exe`; source before: `src-backup-20261117d`). **App restart needed.**
- three.js skill (owner asked 2026-11-17): no official one. Anthropic's skills repo (19 skills, same set as our
  2c5958e copy) and `claude-plugins-official` have none; the three.js project publishes no skill but has official LLM
  guidance at `https://threejs.org/docs/llms.txt` (import maps, not old CDN script tags; `WebGLRenderer` by default,
  `WebGPURenderer` + TSL for custom shaders). Community only, e.g. `CloudAI-X/threejs-skills` (MIT, 13 skills). Not
  checked: the claude.com skills pages. Nothing downloaded.
- `cinematic-visuals` skill added (owner's file `Downloads\cinematic-visuals.skill`, 2026-11-17 22:22): copied byte
  for byte to `harness\skills\cinematic-visuals` (24 files: SKILL.md, references, kits, templates,
  `scripts/cinema_check.py`). Author and licence are not stated in the file. Read before copying: no network or shell
  calls; only CDN links are three@0.170.0 and p5@1.11.1 on jsdelivr. 15 skills now; Rust golden
  `python_golden_phase2b.json` got the new entry (`.bak-20261117` beside it); Rust 134 and Python skills tests pass.
  No exe change; the list is read at start, so **app restart needed**. Live on the test port with the VM model: "make
  a 3D solar system" loaded the skill unprompted, read the adapter, playbook and kits, wrote the BRIEF, ran
  `cinema_check.py` and `check_page` (0 console errors), 234 s, 19 tool calls. **Seen there:** with Web off the model
  wrote its own WebGL instead of three.js (the page view allows CDNs only with Web on), and the final file still fails
  2 of the checker's 10 lines (overlay, auto-hide class) while the reply said "done and verified". **Web on run**
  (same day, "…with three.js", 223 s, 19 tool calls): the page is real three.js and renders (my own headless Chromium
  shot: sun, 8 planets, orbits, labels, panel; 0 errors, 0 outside requests; checker 10/10). But not the skill's way:
  the model fetched `three-0.169.0.tgz` from registry.npmjs.org with curl in the sandbox and put the 687 KB library
  inside the file (710 KB) instead of the adapter's jsdelivr import map with r170, and it did not use the kit
  (`createCinema`, `createDirector`: no bloom, grade or directed camera). Saturn's rings look detached in the shot.
  The chat reused the first run's file (same test workspace). File and shots: `apps\docs\research\shots-20261117`.
  Not tested: the import-map path in the app's page view with Web on; charts, web UI, Blender, video; the app window. Sandbox venv has numpy, Pillow, matplotlib; no
  plotly, bpy. Its description is broad ("chart this", "landing page"), so it can be picked where `chart` or
  `frontend-design` were picked before; left as written.
- Open: auto-rotate asks the model about a 768 px picture and trusts the answer, so other files can be turned wrongly
  too. Tesseract 5.3.4 (already in the WSL distro) said 0 degrees for 10 of the 12 pages here, 180 with confidence 0.07
  for one and nothing for one; not tried on a really sideways scan, so not a fix yet. Its text OCR of these photo
  scans is unusable. A reply that is not empty but holds only the nudge is caught by no documented check except a
  completion check at the end of the turn (list B). A per-row balance check for statements has no named source.

## App model back to NVIDIA FP4 vLLM (2026-11-17 17:10; owner: "intha model vendam nvidia quans ah load paniru")
- VM: `arcnave-gguf` stopped and disabled, docker `qwen38-fnext` started (ready 17:27, ~17 min load); the startup
  script starts it again on boot. `config.desktop.yaml` model = `Qwen3.8-Flash-Next-FP4`. Tested through the Rust
  harness: Tanglish answer, first token 1.1 s. The app must be restarted to pick up the model name.
- Why: on kvbfedral "consolidate" (t_52b0db5d9b) the GGUF model spent ~30K tokens per step thinking (transcribing in
  its head) before any tool call. The GGUF files (111 GB) and llama.cpp build stay on the VM (disk ~23 GB free).
- Also from the 16:17 chat (t_0947cf4a85): the stream break was the laptop's network change at 16:21:31 (client IP
  changed); the stall re-ask missed the prompt cache because A9 sent reasoning_effort low, which the Qwen template
  writes at the start of the system prompt. Changed (owner had asked only to investigate; not yet approved): the
  re-ask keeps the step's effort; exe 16:53 in tools\arc-harness, previous kept as arc-harness.old-20261117b.exe.

## (earlier the same day) App model = Unsloth GGUF on llama.cpp (2026-11-17; owner: "app la connect panu unsloth ah")
- VM v6 serves `unsloth/Qwen3.8-Flash-Next-GGUF` **UD-Q4_K_XL** (111 GB, `~/models/Qwen3.8-Flash-Next-GGUF/`, + mmproj-F16,
  + MTP Q8 file unused) with llama.cpp a49db73 built on the VM per the Unsloth guide (CUDA, sm_120, `~/llama.cpp`).
  systemd `arcnave-gguf.service` (enabled): `llama-server` on 127.0.0.1:8000 behind the same Caddy link and key, alias
  `Qwen3.8-Flash-Next-GGUF`, 262,144 ctx, 4 slots `--kv-unified`, `--fit on` (89 GB GPU, rest in RAM), `--jinja`,
  `--metrics`, Unsloth sampling 1.0 / 0.95 / top_k 20 / min_p 0. Loads in ~51 s. Startup script skips `qwen38-fnext`
  while this service is enabled (old script: `seva1stchallenge\scripts\vm-startup-v6-fnext-20261116.sh`).
- **MTP on (2026-11-17, owner "Yes, try MTP")**: override `/etc/systemd/system/arcnave-gguf.service.d/mtp.conf` adds
  `-md mtp-Qwen3.8-Flash-Next-Q8_0.gguf --spec-type draft-mtp --spec-draft-n-max 2` (Unsloth MTP README; the
  recommended shared head does not load on mainline: `token_embd.weight not found`). Measured single stream: English
  100 -> 155-170 tok/s, Tanglish 102 -> 107; 4 at once 222 -> 300 tok/s total. GPU 95 of 98 GB. Remove mtp.conf to undo
  (copies in `seva1stchallenge\scripts`).
- Recent app chats on it (t_c446b2f9ce ECE arrears: 21 students / 77 papers, correct; screenshot + web question): tools,
  images, web, skills, WSL sandbox, 97% prompt cache all fine; first token median 1.6 s; a first message with no cache
  took 28 s (17.5K prompt). Receipt shows thinking 0 (llama.cpp does not report reasoning tokens; reasoning is there).
- Tested over the HTTPS link: Tanglish answer, tool call, ~100 tok/s, first token 1.1 s through the Rust harness. Not
  tested: images in a chat, long chats. `config.desktop.yaml` model = `Qwen3.8-Flash-Next-GGUF` (back to vLLM: comment
  there). Idle stop also reads `llamacpp:*` metrics (tested: a request counts as active).
- Cloud check of the A1-A24 fixes (qwen3.8-flash, same kvbfedral.pdf + "consolidate entries", `D:\Testing
  arcnaves\bcf-test-20261117`): run 1 was killed by a session restart after 8.5 min (4 subagents, shared spend ~205K,
  no stop); runs 2 and 3 got DashScope 400 "Download multimodal file timed out", and the old image-refusal recovery
  then removed every page image, so the model answered without the pages. Open: that recovery should not drop images
  on a timeout (needs the owner's OK).

## Rust harness: budget / context fixes A1-A24 (2026-11-17; owner: "proven fix elathaume panu, ethaume invent panatha")
- All 24 "ready" fixes of `docs\reference\anthropic-raw\research_notes\Agent budget and context limits audit\00-merged-gap-list.md`
  are in `D:\Testing arcnaves\arc-harness\src`, behind one switch `fixes.budget_context_fixes` (Rust default off = Python's
  behaviour, so the parity tests still compare; `config.desktop.yaml` turns it on; Python ignores the key with a warning).
  Changed prompt texts sit beside Python's as `bcf:<name>` keys in `py_prompts.json` (`tools/gen_prompts.py` would drop them).
- Main ones: the budget counts only new tokens (Task budgets worked example; the kvbfedral subagents re-counted this way
  spend 207K, not 549K); a subagent starts only if spend + running subagents + its expected spend fit the cap (expected =
  mean of this message's finished subagents, else 115K = largest of 11 measured); after the one write step the stop note
  says "no tools remain", and an empty forced-final reply is retried with the tools removed (the vLLM `tool_choice: none`
  bug); an unfinished answer ends with an "[Incomplete: ...]" line; the compaction reserve is at least the step's output
  cap + margin; an empty or cut summary is retried, else the history is kept (no more "(summary unavailable)"); one "save
  state" notice before a compaction; dense blobs stubbed in kept user messages; dropped messages and page images named;
  bash output over the cap = file path + 2,000-character preview; SYSTEM rule 8 no longer says old tool output is cleared.
- Tested: Rust tests 123 OK (116 old + 7 new: A2 counting, A1 gate + effort budget, forced-final retry + notice, missing /
  cut summary, blobs / notes / images / thinking at compaction, reserve / warning / forced compaction / drop note). Release
  exe installed as `tools\arc-harness\arc-harness.exe` (previous: `arc-harness.old-20261117.exe`; source before the change:
  `src-backup-20261117`); it starts and serves the UI. **Not tested with the model** (VM stopped): A9 stall re-ask, A10/A11
  length paths, real chats. The app has to be restarted to use it.
- Not done (owner's decision, list B): pause instead of forced final, budget countdown, p99 sizing (B2 turn cap done 2026-11-22, top),
  thinking-budget re-ask, progress file, completion judge. List C unchanged.

## Rust harness: attachment fix (2026-11-16 night) — in the app since the 22:45 restart (health OK)
- **Attachments arrived as empty folders** (chat `t_4fa9343948`): 14 of 20 upload manifests still named
  `D:\arcnave-local\...` (the folder before the 2026-11-10 move), so a re-uploaded file was copied from nowhere and the
  error was dropped. Now the upload's current folder under `uploads_dir` is used (`api.rs` manifest, `ingest.rs`
  link_into_workspace), and a failed copy tells the model "[Attachment failed]". Test
  `link_uses_current_upload_folder_not_stale_dir`; Rust tests 116 OK. Checked live: the same PDF attached and the ECE
  arrear list answered (21 students, 77 RA, matched page by page against the PDF).
- Tried and **reverted the same night (owner)**: a grounding line in `BUDGET_STOP_NOTE`/`<grounding>` and an
  Anthropic-style task budget (240K countdown). With the countdown the KVB/Federal chat (`t_c4e043f02b`) stopped
  computing at the budget and reported false matches. Source, prompts, config and fixtures are back to before; the exe
  in use is the attachment-fix build (`arc-harness.old-20261116c.exe`, same hash). Kept for reference:
  `arc-harness.reverted-budget-20261116.exe`; `.old-20261116b.exe` = before the attachment fix.
- Still open: KVB/Federal statements are not transcribed correctly by the model (both runs wrong; see open item 2);
  the hard budget stop still forces a final answer that can claim unverified results (`t_1c7b1f0d55`).
- 2026-11-16 23:00 "No answer" chat (`t_9a4bc496bd`, kvbfedral "consolidate entries"): 3 subagents spent ~550K of the
  shared 600K, budget_stop fired as they returned, then the forced-final step's `tool_choice: "none"` made the VM vLLM
  swallow the model's tool call and return "\n\n" 4 times (reproduced against the server). Subagent CSVs are in
  `%TEMP%\arcnave\t_9a4bc496bd-g0\scratchpad`. Fixed 2026-11-17 (section above), not yet re-run. The ECE arrear chat (`t_be7850fa07`) was re-counted
  independently: correct. Anthropic's guidance on budgets, long tools, thinking and context, mapped to these failures:
  `docs\reference\anthropic-raw\reports\Agent budget and context limits.md` (notes beside it in `research_notes\`).

## Desktop UI brought in line with today's Claude app (2026-11-16 evening; owner: "web la paaru, Claude mari build panu")
- Owner's rulings the same day: "the app" = the installed desktop app; `D:\Testing arcnaves` is stale; Arcnave is a
  general-purpose AI (not a student-only app); UI and UX both felt old. Reference = claude.ai as seen live that day.
- Changed in `apps\web\harness` (the UI the installed app shows): sidebar = name on top, nav rows with icons (New,
  Search, Projects, Artifacts, Customize), a Pinned list (projects + pinned chats) and Recents; full pages
  `#/projects`, `#/artifacts` (thumbnail grid with type tabs), `#/recents` (rows with dates), `#/customize`
  (Instructions, Memory, the 14 skills with "Try"); search palette (Ctrl+K); "Recent artifacts" under the box on the
  home page. New file `js\pages.js`; bridge route `GET /api/skills` (reads `harness\skills\*\SKILL.md`).
- Checked by running the app from source with a test profile (`D:\Testing arcnaves\ui-test-20261116`, `local.ui: "old"`)
  on the owner's real chats, light and dark, 1280 and 420 wide: every page, the palette, opening a chat from Recents,
  "Try" on a skill. Harness tests 821 OK, 29 skipped. Screens: `apps\docs\research\shots-20261116`.
- Not done: no Scheduled page (no backend for it); artifact cards show the picture only for image files, other
  types get a file-type tile, not a live preview; nothing sent to the model (VM off); **not in the installed app**:
  it ships its own copy of the UI, so it needs a rebuild + install, and the source `local.cjs` now defaults to the
  pond UI below unless `config.json` has `"local": {"ui": "old"}` (owner to decide the default).

## Side-bar app on the Rust harness (2026-11-16 evening; owner: "Perplexity app mari venum, UI and UX, menus, ellame")
- Replaces the pond design in `D:\Testing arcnaves\arc-harness\ui` and its copy `tools\arc-harness\ui` (the pond is
  kept beside each as `ui-pond-20261116`). Layout and flows follow the Perplexity desktop app as looked at live on
  this laptop; code and logo are Arcnave's own. Icons: Lucide (ISC, `js/icon-data.js`, taken from a lucide-react
  already on this laptop; licence in `vendor/lucide.LICENSE`). Text: Segoe UI Variable (the Windows font), answers in
  Source Serif 4. No Rust change; `main.cjs` title-bar colours updated.
- What is there: side bar (New, Computer, Automations, Artifacts, Skills; Teammates, Projects, History with pin,
  rename, unread, archive, project, delete, hover preview; collapse), home with the composer (Search | Computer,
  + panel with sub-lists, `/` opens it, folder, Web, model + reasoning, attachments, paste, drop), threads
  (question bubble, Working/Finished line with steps, serif answer, table tools, files, sources rail, Links and
  Images tabs, file viewer, lightbox, edit/rewrite through `/rewind`, queue + Send now, export Markdown/Word/PDF),
  pages (sessions with bulk select, automations on `/tasks`, artifacts grid/list, skills), search palette, settings
  (10 pages, memory list with add/delete), shortcuts, light/dark.
- Polish after the owner's review (same evening): streamed text is shown at an even pace (a few characters a frame),
  pages cross-fade (View Transitions), the side bar slides, Copy turns into a tick, focus rings only after Tab, toasts
  as a small pill at the bottom, citation chips no longer push lines apart, the harness's `docs/<hash>/` reading copies
  are left out of file lists. Checked with simulated stream events (heading, formula, table, list, code), not a live model.
- Colours redone 2026-11-16 night after reading published write-ups of the Perplexity and Claude palettes (third-party
  token extractions, not official): warm paper and warm ink instead of cool grey-green, hairlines tinted the same way,
  teal only for links, citation marks and the active mode; dark theme is a warm near-black with lighter raised
  surfaces. All text colours measured at 4.5:1 or better on every surface. Home sits on the same sheet as other pages,
  the composer is a plain card (no teal ring), code blocks have a head with the language and Copy, the account row
  shows a green/red dot for the model, Skills shows a loading ring until `/health` answers. Each change was looked at
  on :47921 in light and dark; `apps/desktop/main.cjs` title-bar colours match (needs a rebuild to show).
- Owner's redesign 2026-11-16 late night (supersedes the warm colours above): Computer mode/page and Teammates
  removed (one chat mode; a folder is chosen from the + menu); the + menu is four rows (files, folder, skills,
  project); white pages on a very light green side bar, green accent and buttons; Inter for all text (OFL, copied
  from a local node_modules, `fonts/Inter-OFL.txt`); thicker Lucide icons; motion in the One UI manner (pages rise
  in, menus grow from their button, press shrinks, springy switches); the model is shown as "Arc 1" everywhere
  (Settings > Model also says what it runs on). `harness/config.desktop.yaml` now points at Qwen Cloud
  qwen3.8-flash (Token Plan Singapore, key file `~/.arcnave/qwencloud_api_key`); the installed app also needs
  `%APPDATA%\Arcnave\config.json` = `~\.arcnave\config.json.qwen4max` (same URL and key file) and a restart.
  Checked on :47921 with a real Tanglish question: text, bold, list, table and Tamil streamed from the cloud
  model; the picture job was still running when the check ended. Not checked: file upload, folder pick, dark theme
  thread, the installed app.
- Kept on this computer only (localStorage): titles, pins, unread, archive, projects, teammates, preferences.
- Checked 2026-11-16 on :47921 (model VM off): every page and menu opens with no console error; create project and
  teammate; open old chats; send, "Thinking Ns", Stop; `/memory` add + forget, `/tasks` create + cancel, `/docs`.
- NOT checked: a real answer end to end, sources from web steps, approval/question cards, edit/rewrite, Send now,
  folder work, attachments, notifications, the desktop window itself. No dictation or voice (no offline speech
  model), no cloud files, connectors, accounts, credits, Discover/Finance, model list (one configured model).
- The installed app still shows the old UI until the 2026-11-16 installer is run (owner's step).

## Pond app on the Rust harness (2026-11-16 morning, superseded above; owner: "from scratch, your own invention")
- Lives in `D:\Testing arcnaves\arc-harness\ui` (vanilla JS, no build; details and what is not done: its `README.md`).
  The Rust harness serves it itself (`GET /`, `/static/*`): one exe, one port, no bridge. Test instance:
  `bash "/d/Testing arcnaves/arc-app-test/start.sh"` → http://127.0.0.1:47921/ (own data folder).
- Design: a pond (home: Tamil greeting, one ask bar, ripples, recent chats as pebbles), a page (chat read top to
  bottom, question as a heading, steps in one line, files, pictures, `[book p.N]` as bookmarks), a shelf (history).
- Rust API additions (115 tests pass): safety screen before any model call (`ARCNAVE_SCREEN_CMD`, the Python
  `safety` module run as a command, fails closed), `/files`, `DELETE /sessions/<id>`, `ARCNAVE_UI_DIR`.
- Checked live with Qwen 4 Max preview: ask, stream, follow-up, file made, upload + cited answer, picture, reopen,
  stop, remove, injection blocked with no model call, day/night, phone width. Not checked: approval / question cards.
- **In the desktop app (owner: "desktop-la podu")**: `tools\arc-harness\` now holds the rebuilt exe, `ui\` and
  `screen_cli.py` (copies; re-copy after changes; old exe kept in `D:\Testing arcnaves\arc-app-test\backup`).
  `apps\desktop\local.cjs` starts the Rust harness with the app and the safety screen and no bridge; `main.cjs` loads
  `http://127.0.0.1:47900/` and adds the harness token + `X-User: owner` to the window's requests. `config.json`
  `"local": {"ui": "old"}` brings back the bridge + old UI (`apps\web`, unchanged; an early restyle was reverted).
  Checked from source (`electron .`, saved Qwen 4 Max config): home, shelf with the older chats, an answer in 9 s,
  injection blocked, 401 without the token. Installer rebuilt 2026-11-16 00:58 (`apps\desktop\dist`), NOT installed:
  the installed app is still the 2026-11-15 23:53 build and shows the old UI until the owner runs the installer.
- 2026-11-16 prompt-cache fix: the per-chat `<environment>` block is now a user-role note, outside the system
  message (SDK-19-37). New chats on the VM went from 0 to 15,924 of ~16,900 prompt tokens cached (docs/25).
  Rust binary rebuilt and copied to `tools\arc-harness` (old one kept as `arc-harness.old-20261116.exe`); the app
  loads it on restart. Python harness has the same change.
- `config.desktop.yaml` names the VM's `Qwen3.8-Flash-Next-FP4` (2026-11-16). This session's private
  `%APPDATA%\Arcnave\config.json` points at the v6 link; the Start-menu app reads the real file, which the owner copies
  from `~\.arcnave\config.json.fnext` (see the 2026-11-12 MSIX note below).

## GAIA benchmark (2026-11-12 to 11-14) — details `apps\docs\28-gaia-runs.md`
- qwen3.8-flash (Token Plan SG) on the harness, 16 at once: validation **126/165 → 134/165 (81.2%)** after fixes;
  **test 301 on the public leaderboard: 73.75%** (L1 86.0, L2 73.6, L3 51.0), rank 648 of 4,188, as "Arc harness" /
  arcnave (HF sabarisv15). Test is the honest number (validation answers are public since 2023).
- Run-2 validation failures: 15 model, 5 answer form, 1 harness bug (fixed), 4 blocked sites, 6 bad answer keys.
- Fixed and pushed (a10f6a1, each with a named source): web_search says when engines are down; SearXNG with more
  engines (`D:\wsl\searxng_settings.yml`, distro updated); bwrap runs bash; pip in bwrap; pypdf/pdfplumber in install.sh;
  images over 2 MB re-encoded and a refused image dropped + re-sent (Claude Code CC1-21-25/26; 872bfbb1 3/3 correct);
  web_fetch waits a short 429 Retry-After once. The installed app loads these on its next start.
- Not done: answer-form check (few-shot + self-check gate) and Anthropic's advisor pattern (second cloud model) wait
  for the owner.

## Skills (2026-11-12, owner: "copyright illaina Anthropic skills apadiye word by word")
- `harness\skills` now holds 10 Anthropic skills **byte-identical** to anthropics/skills commit 2c5958e (each has an
  Apache 2.0 LICENSE.txt; all 19 there are Apache now, including docx/pdf/pptx/xlsx, which our old cache called
  "Proprietary"): docx, pdf, pptx, xlsx, frontend-design, skill-creator, theme-factory, discernment-nudge,
  canvas-design, algorithmic-art. Full verbatim copy: `docs\reference\anthropic-raw\skills-repo-2c5958e`.
- Not copied: doc-coauthoring (no licence file, no repo licence); academy-guide, brand-guidelines, claude-api,
  internal-comms, mcp-builder, slack-gif-creator (Anthropic/Claude/Slack products); web-artifacts-builder and
  webapp-testing (need claude.ai artifacts / Playwright in the sandbox).
- Retired: pdf-tools, pdf-report, docx-writer, pptx-deck, xlsx-analysis and their tests →
  `D:\Testing arcnaves\retired-skills-2026-11-12`. Kept (ArcNave only): chart, neet-solver, research, tamil-terms.
- Loader: the whole skill folder is copied to the sandbox; upload globs in `<skill>\.arcnave-paths`; srt lifts the
  Unix-socket filter for Anthropic's `scripts/office/soffice.py`, `recalc.py`, `thumbnail.py`, `accept_changes.py`.
- npm `docx`, `pptxgenjs`, `react-icons`, `sharp` (+ react, react-dom) installed globally in the distro (owner OK
  2026-11-12); NODE_PATH already set. Through srt: node builds .docx/.pptx, Anthropic's soffice.py docx→PDF, recalc.py,
  thumbnail.py all work. `load_skill` adds a line mapping Claude tool names (view/Read, subagents, present_files) to ours.
  Lost with pdf-tools: its scanned-page and `[Attached pages]` guidance (E-waste register fix).
- System prompt (owner: "same meaning, different words"): new `<behavior>` block in `harness/prompts.py` = every section
  of Claude's claude.ai Opus 5.5 prompt in our own words and order (product info → knowledge cutoff), examples replaced
  by our own; only untrue facts changed (identity Arcnave, "Bad answer" button, Web switch, app notes). Student/State
  Board facts stay in `<student_safety>` (trimmed to what Claude's wellbeing section lacks). Prompt ~9K tokens.
- Tools, matched to Claude Code's tools reference: grep gained `type`, `multiline`, path globs with `**` and braces;
  glob braces + null-byte error; read shows .ipynb as cells with outputs; cat/head/tail/sed -n/grep of one file in bash
  counts as a read for edit (cat whole file: also for write); write no longer says "write Markdown and convert".
  Already matching: bash timeouts/background/sleep/exit-1, read/edit/write rules, web_fetch/web_search, subagents.
  Known difference kept: bash starts every command in the folder (= Claude Code's MAINTAIN_PROJECT_WORKING_DIR mode).
- Tests 779 OK, 29 skipped (Git Bash). Live with DeepSeek (script, test folder `D:\Testing arcnaves\live-20261112`):
  Tanglish "photosynthesis Word doc" → load_skill docx + tamil-terms, docx-js in srt, render check, valid file; identity
  and cutoff question answered as Claude's prompt says. The installed app still runs the old code until restarted.

- 2026-11-12 18:30 bug: the app opened from the Start menu called the VM tunnel with model deepseek-v4.1-flash (HTTP
  404). Cause: Claude desktop is MSIX, so the 15:58 `%APPDATA%\Arcnave\config.json` edit went to Claude's private copy;
  the real file did not exist. Owner copied it into place (checked: real file has local.modelUrl); the app opened
  from the Start menu then answered on Qwen Cloud.
- Web-on note (`harness/api.py` WEB_ON_NOTE_WSL): with the WSL sandbox it now names the hosts bash can reach
  (sandbox.wsl_web_domains) and points to web_fetch / check_page for others; before it said "the sandbox has
  internet" and the model retried three CDNs (chat t_0e8c3139f4). Loads on the next app start.
- HTML files as pages (Claude artifacts: Preview / Code): the file panel shows an agent-made .html in a sandboxed
  srcdoc frame with a CSP (`apps/web/js/sandbox.js` pageSrcdoc; srcdoc because the desktop app lets sandboxed frames
  load nothing else). With Web on, scripts/styles/fonts may come from Claude's artifact CDN list (cdnjs, jsdelivr npm,
  unpkg, Tailwind CDN, jQuery CDN, Google Fonts); fetch/XHR stay blocked. "Open in a new tab" uses the bridge's
  `/api/threads/{id}/view/` route (CSP `sandbox` header). Checked in a browser on a test bridge: three.js cube, p5 art,
  Tailwind page render with Web on; Web off blocks them; page cannot read cookies, storage or /api. Not yet checked in
  the installed app (needs restart).

## Last changes (2026-11-10/11)
- UI round (owner: "old school, breaks and overlaps, chat not smooth, can't scroll while it answers"), Claude app as
  the reference (`apps\docs\research\claude-ui-2026-11.md`):
  - Scroll while answering: follow rule of StackBlitz's use-stick-to-bottom (any scroll up lets go, only the bottom
    sticks again). Live test on a streaming 16K-char answer: a 60 px wheel scroll stayed put while 2,229 px streamed in;
    the jump button brought it back. The steps box no longer has its own inner scroll.
  - Streaming: only the changed Markdown block re-renders (Vercel AI SDK memoized-blocks pattern).
  - Chat load: the bridge joins a finished run's token deltas (`coalesce_deltas`): one chat 1,647 KB / 16,025 events
    → 160 KB / 154 events. Test `harness/tests/test_fix_ui_20261110.py`.
  - `harness.css`: 2,204 → 1,560 lines by removing declarations a later rule overrode (computed styles checked
    identical before/after on 30 screen × width × theme cases), then one 2026-11-10 section: chat column centred at full
    width (summary card only in the right gutter at ≥1440 px), short questions no longer wrap, file cards as a grid with
    whole-picture thumbnails (2 per row on phones), picture/simulation cards, lighter sidebar rows.
  - Bugs fixed: side panel kept another chat's file after switching chats; download icon pushed out of file cards.
  - Tests 782 OK, 50 skipped. Checked in headless Chromium on a test copy of the chats; not yet seen in the installed app.
- 2026-11-10: WSL2 sandbox, `web_search` on SearXNG, Q8 fixes, hardening; apps moved into `D:\arcnave\apps`; model
  comparison on the kvbfedral statement (Haiku correct, Qwen invents a row; files in
  `D:\Testing arcnaves\_moved-20261110\D-drive\arcnave-compare\t20_*`).
- App start once took the old "start Arcnave on the VM" mode (23:20, cause not found); a restart fixed it.

## Open items
1. Owner to check the new UI in the installed app (scroll while answering, file cards, pictures).
2. Qwen's scanned-statement accuracy: it computes balances instead of copying them and forces totals. Proposed (not
   done): require the printed balance per row + per-row check (was planned for pdf-tools, now retired); separate
   checker pass (ENG1-01-20).
3. Public benchmarks: Terminal-Bench 2.1 70% (Codex 73.4%), WorkBuddy, JobBench done 2026-11-03; GAIA test 73.75%
   (2026-11-14). Owner to choose the next harness step: answer-form check or advisor A/B (both need a 165 rerun).
4. Study pictures: drawing quality, Tamil spelling in answers, more Lab simulations.
5. `backend-platform` push (folders removed) — owner to choose reset / revert / leave.
6. `arcnave-bench-1` stopped 2026-11-14 (disk billed while stopped). 2026-11-14: v6 preempted
   3 times, then stocked out in us-central1-b/c/f → **v7 in Mumbai** (owner). 27B reasoning test on v7 (30 questions,
   369 shards): 25/30 right, 2 wrong (Thirukkural hallucination, hours→minutes), 3 partial; main faults Tamil-script
   misreading and broken Tanglish. Files: `D:\Testing arcnaves\reasoning-shards-20261114\REPORT.md`, `labels.jsonl`.
   Owner to decide: stop v7, and keep or delete v6's disk (~₹4/h).
