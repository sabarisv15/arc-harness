# Arcnave vs Claude apps — feature audit (2026-11-28)

Owner: "intha mari inum evalo features missing nu oru audit panu complete ah" (after the screenshot comparisons of the
attachment tiles, the thinking line and the message rows).

**What was compared.** Every feature a user can see or use in the Claude apps (claude.ai, Claude desktop, Cowork,
Claude in Chrome), taken from the 47 local Claude Help Center articles in
`docs\reference\anthropic-raw\inv\raw\APP\ha-*.txt` plus the owner's Claude desktop screenshots of 2026-11-28, against
the current working tree of `apps\web\harness` (UI), `bridge\harness_bridge.py`, `harness\src` (Rust harness),
`harness\config.desktop.yaml` and `apps\desktop` (Electron). Three read-only audits (chat screen; workspace; files,
artifacts and computer), each row checked in code with a file:line. The old ledgers in `docs\reference\anthropic-rules`
were not trusted. Nothing was run, nothing changed.

Status words: **HAVE** works; **PARTIAL** exists but less than Claude's; **MISSING** not there; **N/A** a plan, billing,
team or cloud-account feature with no meaning for a single-user local app. Source `ha-NNN:line` = the help article file
and line; "owner screenshot" = the Claude desktop screenshots sent on 2026-11-28.

## Totals

Counted from the tables below; one row can group several close features, and a few rows are split ("MISSING /
PARTIAL") where part exists.

| Area | Rows | HAVE | PARTIAL | MISSING | Split | N/A |
|---|---|---|---|---|---|---|
| A. Chat screen | 62 | 38 | 9 | 14 | 0 | 1 |
| B. Workspace (projects, memory, skills, connectors, schedules, settings) | 48 | 12 | 14 | 19 | 2 | 1 |
| C. Files, artifacts, sharing, agent work, browser, computer | 53 | 13 | 21 | 14 | 2 | 3 |

Some features appear in two areas (scheduled tasks, permission mode, edit branches, visuals); the priority list below
counts each once.

## Fixed today (2026-11-28), installed

Square attachment tiles with a type badge (Claude desktop); × inside the tile on hover; password-protected PDFs refused
with the reason; picture uploads no longer wait on a down model; the model-down banner follows the picked model; an
HTML/SVG file opens in the right bar's Preview by itself; thinking as one closed line; question row "just now" · Edit ·
Copy and answer row Copy · Read aloud · thumbs · Retry · "just now", both with the full date in the tip.

## Parity pass, 2026-11-28 late night (working tree, not installed)

Every row below now has a build: gaps 1-24, the smaller items, and the second round (MCP OAuth + directory,
interactive connectors, artifacts that call the model and keep data, Office rendered with LibreOffice, HTML slide
editor + Present, design systems, copy visual as image, voice mode, workflow recording). Details, tests and what was
not checked in the real window: STATUS.md, 2026-11-28 late night.

## The gaps that matter most (all three areas, each counted once)

Ranked by how often a daily user would hit them. "Owner decision" marks a gap that touches an earlier decision or a
CLAUDE.md rule, so it needs the owner's call before any work.

| # | Gap | Area | Evidence | Note |
|---|---|---|---|---|
| 1 | **A file the model makes shows only if the answer's "Files:" line names it.** The Preview auto-open of today and the Artifacts page follow the same rule | C #13, #37 | bridge/harness_bridge.py:739-751 (`offer_files`) | Claude shows every artifact as it is made (ha-17153992:60,65) |
| 2 | **No project page and no "Add to project / Move chat".** Clicking a project only opens a blank chat | B | main.js:391; harness_bridge.py:1480-1491 | Claude: project page with its chats and knowledge (ha-9519177:11,48-51) |
| 3 | **Retry missing from the question's hover row** | A | runview.js:57-62 | Claude: retry, edit, copy (owner screenshot) |
| 4 | **Editing an earlier question deletes everything after it**; no branch, files not rewound | A, C #24 | harness_bridge.py:1608-1614 | Regenerate already keeps versions; edit does not |
| 5 | **Thinking menu**: no thinking on/off switch, no Extra high, no "Default" mark on the effort list | A | composer.js:17-22, 385-386 | ha-8664678:9-34 |
| 6 | **Model cannot search past chats**; no past-chat citations; no incognito chat; no per-chat "memory off" | A, B | harness/src/tools/mod.rs:796-797; composer.js:603-607 | ha-11817273:5-22,44-61 |
| 7 | **Scheduled tasks have no UI.** The harness queue already has run_at / every_s / pause / run now | B, C #63 | harness/src/queue.rs:93,134,148; sidebar.js:50 | ha-13854387 |
| 8 | **Skills cannot be turned on/off, uploaded or deleted; no "/" picker** | B | pages.js:286-310; api.rs:2046-2056 | ha-12512180:10-30,70,87-96 |
| 9 | **No connector / MCP UI.** MCP works only from a hand-edited mcp.json; project .mcp.json servers are never approved, so they never start | B | harness/src/mcp.rs; api/tests.rs:282-304 | ha-11176164 |
| 10 | **Inline visuals are switched off** (prompt rule and make_picture off); no full screen, copy as image, download, save as artifact; a click inside a visual only fills the box | A, C #45-51 | config.desktop.yaml:417,419; sandbox.js:53-56 | ha-13979539:4-20. Owner decision: the owner turned the Arcnave-only tools off on 2026-11-22 |
| 11 | **Artifacts are read-only**: no editing in the panel, no "Edit with Claude" on selected text, no file versions | C #21-25 | panel.js:189-283 | ha-17153992:67-70 |
| 12 | **HTML files that fail show blank in the panel**; "fix it" exists only for inline pictures | C #26 | panel.js:236-240 | ha-17153992:83 |
| 13 | **Sent attachments still use the old row cards**; the message box uses the new square tiles | A | runview.js:43-46; util.js:111-128 | owner screenshot |
| 14 | **No permission-mode picker (Manual / Auto) in the message box**; folders cannot be listed or revoked | A, B, C #59, #64 | approvals.rs:287-293; dialogs.js:295 | ha-16761823:36-39; ha-13345190:65-89 |
| 15 | **Artifacts page is thin**: a card opens the chat, not the artifact; no rename / delete / pin | C #39-40 | pages.js:43-60 | ha-17153992:63 |
| 16 | **Projects are a folder only**: no file or text upload, no description, no archive, no project memory | B | dialogs.js:350-374 | ha-9519177; ha-14116274 |
| 17 | **Memory controls are thin**: no Reset all, no import flow, no sensitive-topics setting; editing a topic replaces its file | B | dialogs.js:30-114; harness_bridge.py:1105-1107 | ha-11817273:43,70-77; ha-12123587 |
| 18 | **No Research entry** ("+ Research" or /deep-research); research runs only when the model picks wide_research | A | composer.js:603-607; subagents.rs:892 | ha-11088861; ha-16761823:51 |
| 19 | **Web is always on; no switch, no globe** | A | composer.js:83 | Owner decision: "Web always on (no toggle)" 2026-11-01, but CLAUDE.md says the cloud is used only "while the user has Web on" |
| 20 | **No voice**: no microphone dictation, no voice mode | A | no SpeechRecognition / getUserMedia | Owner decision: offline speech needs a local model download |
| 21 | **No share link** (chat or artifact); Markdown/PDF export only | A, C #41-43 | main.js:421-422,1931-1962 | Owner decision: a share link needs a host, against "Stay offline" |
| 22 | **No built-in browser for the agent; no computer use; no Chrome extension** | C #76-90 | tools/mod.rs:796-802; main.cjs:312-315 | Large builds; check_page (headless) exists but is off |
| 23 | **No templates (Docs / Slides / Design), no slide editor or Present mode, Office previews are text only** | C #19, #27-31 | ooxml.js:5; composer.js:604-625 | ha-17153992:53-108 |
| 24 | Upload cap 25 MB (Claude 30 MB in chat, 500 MB in projects); ODT / RTF / EPUB refused; React (.jsx) and Mermaid not rendered | A, C #17-18 | composer.js:73-74; ingest.rs:25,29,72; panel.js:205 | ha-8241126:3-33; ha-12111783:137 |

Also noticed, smaller: thumbs-down has fixed reasons but no free-text box; context-full ends as plain text with no "New
chat" action; no Beta / research-preview labels; settings has no Capabilities, Connectors or Beta sections; no
account-wide data export.

---

## A. Chat screen

Arcnave files are in `apps\web\harness\js\` unless noted; `bridge` = `bridge\harness_bridge.py`, `hs/` =
`harness\src\`.

| Feature | Claude source | Arcnave | Evidence | Note |
|---|---|---|---|---|
| Model menu next to Send | ha-8664678:1,4-5 | HAVE | composer.js:119-123, 220-221, 651-661 | Chip shows preset or model + effort |
| Model list from the server | ha-8664678:5-6 | HAVE | composer.js:278-298, 407-416 | Retries if the first load fails |
| Change model/effort mid-chat | ha-8664678:8 | HAVE | composer.js:319-326; main.js:1352 | Each chat reopens on its last model |
| Effort Low/Medium/High/Extra high/Max | ha-8664678:9-20 | PARTIAL | composer.js:17-22 | Four levels, no Extra high |
| "Default" mark on the recommended effort | ha-8664678:16 | MISSING | composer.js:417-425 | |
| Thinking on/off switch | ha-8664678:27-34 | MISSING | composer.js:385-386 | "Reasoning" row is effort only |
| Live "Thinking" with timer | ha-8664678:37 | HAVE | runview.js:554, 564-569 | Counts tokens live too |
| Expandable thinking | ha-8664678:38-39 | HAVE | runview.js:687-693 | Setting "Open the thinking by default" (dialogs.js:194) |
| Thinking as one closed summary line | owner screenshot | HAVE | runview.js:1378-1385 | First sentence, not a model-written summary |
| "+" Add files or photos | ha-8241126:24-25 | HAVE | composer.js:601-607 | Plus "Work in a folder" |
| Drag and drop / paste images | ha-8241126:27-28 | HAVE | main.js:1790-1799; composer.js:188-191 | |
| Up to 20 files per message | ha-8241126:33 | HAVE | composer.js:73, 720 | |
| File size per file | ha-8241126:32 | PARTIAL | composer.js:73; bridge:1707-1708 | 25 MB |
| Doc types incl. ODT/RTF/EPUB/HTML | ha-8241126:3-15 | PARTIAL | composer.js:74; hs/ingest.rs:25,29,72 | ODT/RTF/EPUB refused |
| Image types JPEG/PNG/GIF/WebP | ha-8241126:16-21 | HAVE | hs/ingest.rs:596-606 | |
| PDF text + visual reading | ha-8241126:42 | HAVE | hs/ingest.rs; view_pages | |
| Composer tiles with type badge | owner screenshot | HAVE | composer.js:765-777 | Installed today |
| Same tiles in the sent question | owner screenshot | PARTIAL | runview.js:43-46; util.js:111-128 | Still row cards |
| Sent images inline, click to enlarge | ha-8241126:16-28 | HAVE | runview.js:26-41 | Lightbox |
| Inline interactive visuals | ha-13979539:1-5 | HAVE | answer.js:193-196 | Renderer only; the prompt rule is off |
| Click in a visual sends a follow-up | ha-13979539:14 | PARTIAL | js/sandbox.js:49-55 | Fills the box only |
| Visual full screen / copy image / download / save as artifact | ha-13979539:5,18-20 | MISSING | sandbox.js, svgpicture.js | |
| Web search switch | ha-10684626:17-23 | MISSING | composer.js:83,142 | Always on (owner decision 11-01) |
| Globe in the header | owner screenshot | MISSING | main.js:254 | |
| "Searching the web" indicator | ha-10684626:28 | HAVE | runview.js:161 | |
| Web citations with links | ha-10684626:25,30-33 | HAVE | runview.js:1022-1031 | |
| Fetch a pasted URL | ha-10684626:35 | HAVE | hs/api.rs:60 | |
| Image results from web search | ha-10684626:37-44 | MISSING | — | |
| Research mode chosen by the user | ha-11088861:5 | PARTIAL | hs/subagents.rs:892 | Model chooses wide_research |
| Slash commands in the box | ha-16761823:51 | MISSING | composer.js:181-187 | `/skill` text works, no picker |
| Citation pills with hover card | ha-10684626:25 | HAVE | answer.js:112-124 | |
| "N sources" chip and strip | ha-10684626:31-32 | HAVE | runview.js:995-1019 | |
| Tool steps as folded rows | ha-16761823:7 | HAVE | runview.js:595-740 | |
| Stop button and Esc; partial text kept | ha-16761823:39 | HAVE | composer.js:150-154; runview.js:1246-1249 | |
| Redirect / queue while it works | ha-16761823:39 | HAVE | main.js:1055-1057; runview.js:79-99 | |
| Several tasks at once | ha-16761823:7 | HAVE | bridge:1006, 1627 | |
| Edit your question | owner screenshot | HAVE | runview.js:102-133 | |
| Edit keeps the old branch | ha-16761823:56 | MISSING | bridge:1608-1612 | Later turns deleted |
| Retry in the question's row | owner screenshot | MISSING | runview.js:57-62 | |
| Copy question / answer / code block | owner screenshot | HAVE | runview.js:57, 1302; answer.js:144-158 | |
| Regenerate + versions < k/N > | owner screenshot | HAVE | runview.js:1287-1300 | Last 10 kept |
| Read aloud | owner screenshot | HAVE | runview.js:1309-1313 | Installed today |
| Thumbs up/down | owner screenshot | PARTIAL | runview.js:1314-1324; main.js:1371-1391 | No free-text box |
| "just now" + full date on question and answer | owner screenshot | HAVE | runview.js:56, 1389-1403 | Installed today |
| Share button | owner screenshot; ha-9547008 | MISSING | main.js:254 | Export MD/PDF exists |
| Footer "can make mistakes" | owner screenshot | HAVE | composer.js:167 | |
| Microphone / voice mode | owner screenshot | MISSING | — | Needs a local speech model |
| Chat title menu, automatic title | ha-16761823:41 | HAVE | main.js:207-212, 1191 | |
| Search chats (Ctrl+K), find in chat (Ctrl+F) | ha-9797557:29-34 | HAVE | main.js:183, 1865-1909 | |
| Model searches past chats | ha-11817273:5,15 | MISSING | — | |
| Incognito chat | ha-11817273:21-22,82 | MISSING | — | |
| Memory saved notice with Manage link | ha-11817273:1,26 | HAVE | runview.js:762-815 | |
| Instructions for every chat | ha-16761823:44 | HAVE | dialogs.js:240-261 | |
| Permission Auto/Manual in the box | ha-16761823:36-39 | PARTIAL | runview.js:841-992 | Per-action cards only |
| Files made appear beside the chat | ha-16761823:52 | HAVE | runview.js:1160-1222 | Only files the answer names (bridge:739-751) |
| Context gauge | ha-14552983:28,67 | HAVE | main.js:1644-1651 | Details panel only |
| Context-management notice | ha-8606394:84-85 | HAVE | bridge:645-649 | |
| Context-full handling | ha-11647753:15-21,33 | PARTIAL | hs/orchestrator.rs:922-925 | No "New chat" action |
| Usage limits / Settings > Usage | ha-9797557:50-58 | N/A | — | No plan limits |
| Busy / error banner with Try again, Switch model; reconnecting | ha-14552983:9; ha-8664678:8 | HAVE | runview.js:1250-1272 | |
| Jump to latest; keyboard shortcuts page | — | HAVE | main.js:276-302, 1966-2010 | |
| Beta labels | ha-14503520:2-12 | MISSING | — | |

## B. Workspace

| Feature | Claude source | Arcnave | Evidence | Note |
|---|---|---|---|---|
| Projects page, New project, name | ha-9519177:3-5 | HAVE | pages.js:168-202; dialogs.js:355-361 | |
| Project description | ha-9519177:5 | MISSING | dialogs.js:355-361 | |
| Project instructions | ha-9519177:17-20 | HAVE | harness_bridge.py:852-855 | |
| Project knowledge upload | ha-9519177:11-15 | PARTIAL | dialogs.js:363-374 | One local folder only |
| Project page (chats + knowledge) | ha-9519177:11 | MISSING | main.js:391 | Opens a blank chat |
| Move chat into / out of / between projects | ha-9519177:48-51 | MISSING | harness_bridge.py:1480-1491 | |
| Star a project | ha-9519177:38-47 | PARTIAL | sidebar.js:171-176 | All projects pinned |
| Archive project | ha-9519177:57-79 | MISSING | pages.js:192-197 | |
| Delete project | ha-9519177:80-91 | HAVE | main.js:428-434 | Chats kept |
| Project memory; "use account memory" toggle | ha-9519177:54; ha-14116274:25 | MISSING | harness_bridge.py:1048-1049 | One memory per user |
| Project knowledge search + indicator | ha-11473015:7,14 | PARTIAL | tools/mod.rs:796 | grep/read only |
| Project from an existing folder | ha-14116274:14-16 | HAVE | dialogs.js:363-374 | |
| Project context from a URL; project schedules | ha-14116274:20-21 | MISSING | — | |
| Project library view | ha-9517075:5 | PARTIAL | pages.js:205-228 | No per-project filter |
| Search chats in the UI | ha-16761823:58 | HAVE | pages.js:375-382 | |
| Model searches past chats + citations + toggle | ha-11817273:5-17,96-97 | MISSING | tools/mod.rs:796-797 | |
| Incognito; memory off for one chat | ha-11817273:19-22,44-61 | MISSING | composer.js:603-607 | |
| Memory on/off | ha-11817273:40-42 | HAVE | dialogs.js:264-271 | |
| Reset all memory | ha-11817273:43 | MISSING | dialogs.js:30-114 | |
| View / edit / delete / add memories | ha-11817273:93-94; ha-12123587:19 | HAVE | dialogs.js:41-110 | |
| Read a memory topic in full | ha-11817273:94 | PARTIAL | harness_bridge.py:1105-1107 | Index line only; edit replaces the file |
| "Remember this" from chat + notice | ha-11817273:30,75,95 | HAVE | tools/memory.rs:413; runview.js:762-813 | |
| Sensitive-topics setting | ha-11817273:70-77 | MISSING | — | |
| Never-saved categories | ha-11817273:78 | PARTIAL | tools/memory.rs:232 | No message to the user |
| Memory import / export | ha-12123587:12-22 | MISSING / PARTIAL | dialogs.js:51-66,119-122 | |
| Account data export | ha-11817273:88 | PARTIAL | main.js:421-422 | Per chat only |
| Global instructions; Customize cards | ha-16761823:44; ha-12512176:40 | HAVE | dialogs.js:242-262; pages.js:284-286 | |
| Skills list; Anthropic skills used automatically | ha-12512180:10-21 | HAVE | pages.js:286-310; tools/misc.rs:572 | |
| Skill on/off, upload ZIP, delete | ha-12512180:11-30,87-96 | MISSING | pages.js:295-308 | |
| Create a skill with Claude | ha-12512198:113 | PARTIAL | skills/skill-creator | Not installed into the list |
| Skill details; edit skill files | ha-12512180:82-86 | PARTIAL / MISSING | pages.js:301-302 | |
| Invoke a skill with "/" | ha-12512180:70 | PARTIAL | api.rs:2046-2056 | No picker |
| Skills directory | ha-12512176:24,40 | MISSING | — | |
| Plugins UI | ha-16761823:34 | PARTIAL | harness/src/plugins.rs | Engine only |
| Connectors directory, OAuth connect, manage | ha-11176164:6-29,74-78 | MISSING | mcp.rs:15 | |
| Custom remote connector; local MCP | ha-11176164:79-91; ha-11725091 | PARTIAL | mcp.rs; mcp_http.rs | Config file only |
| Per-chat connector toggles; tool access mode | ha-11176164:64-68; ha-13730515 | MISSING | composer.js:603-607; mcp.rs:18 | |
| Per-tool permissions | ha-11176164:56-60 | PARTIAL | config.desktop.yaml:366 | Config only |
| Approve a project's .mcp.json | ha-11725091:7-11 | MISSING | api/tests.rs:282-304 | Servers never start |
| Interactive connectors (MCP Apps) | ha-13454812 | MISSING | — | |
| Scheduled page, create from chat, manual form, pause/run now, past runs | ha-13854387 | MISSING | queue.rs:93,117,134,148 | Engine ready |
| Sidebar: New, Search, Projects, Artifacts, Customize; Pinned; Recents; running markers | ha-16761823:7,41,58 | HAVE | sidebar.js:51-70,168-190,252 | |
| Chat menu Add to project | ha-9519177:49 | MISSING | sidebar.js:264-269 | Rename / Pin / Delete only |
| Settings: Capabilities, Connectors, Usage, Beta sections | ha-16761823:44 | MISSING | dialogs.js:119-122 | |
| Storage / trusted folders list | ha-16761823:52 | PARTIAL | dialogs.js:295 | "Enabled" badge only |
| Model picker; stop or redirect; feedback | ha-16761823:39,46 | HAVE | composer.js:280; main.js:1136,1371 | |
| Step away, task keeps running | ha-16761823:10 | PARTIAL | harness_bridge.py:1631-1641 | Stops when the app quits |
| Project sharing, roles, org skills, Dispatch, usage page | ha-9519177:22-37 etc. | N/A | — | Team / cloud |

## C. Files, artifacts, sharing, agent work, browser, computer

`web/` = `apps\web\harness\js\`.

| # | Feature | Claude source | Arcnave | Evidence | Note |
|---|---|---|---|---|---|
| 1 | Make docx/xlsx/pptx/pdf | ha-12111783:47,52 | HAVE | harness\skills; WSL sandbox | |
| 2 | Download created files | ha-12111783:44 | HAVE | web/runview.js:1171-1216 | |
| 3 | Save to Google Drive | ha-12111783:47 | MISSING | — | Cloud; offline rule |
| 4 | Sandboxed code execution | ha-12111783:129 | HAVE | config.desktop.yaml:166-170 | WSL2 + bwrap |
| 5 | "Create and edit files" toggle | ha-12111783:21 | MISSING | web/dialogs.js:119-121 | Always on |
| 6 | Network access setting | ha-12111783:22,27-30 | PARTIAL | config.desktop.yaml:185-190 | Config only |
| 7-10 | Upload for analysis, charts, convert formats, many files per chat | ha-12111783:48-59,114-133 | HAVE | composer.js:74; panel.js:172-187 | 25 MB cap |
| 11 | Project files in the sandbox | ha-12111783:61 | PARTIAL | web/pages.js:168-178 | Folder only |
| 12 | Action summaries, stop any time | ha-12111783:79-80 | HAVE | web/runview.js | |
| 13 | Artifact opens beside the chat as it is made | ha-17153992:60,65 | PARTIAL | main.js:1195-1201; bridge:739-751 | At run end; only files named in the answer |
| 14-16 | Preview/Code, copy, download, full screen; md/svg/image/pdf/csv previews | ha-17153992:74 | HAVE | web/panel.js:199-280 | |
| 17 | React (.jsx) artifacts | ha-12111783:137 | MISSING | web/panel.js:205 | Shown as code |
| 18 | Mermaid diagrams | ha-12111783:137 | MISSING | — | |
| 19 | Office previews | ha-15520349:59 | PARTIAL | web/ooxml.js:5 | Text and tables only |
| 20 | Edit an artifact by asking | ha-17153992:67 | HAVE | harness/src/tools/fs.rs:1614 | |
| 21-23 | Edit in the panel; "Edit with Claude" on selection; batched edits | ha-17153992:68-71 | MISSING | web/panel.js:189-283 | Read-only |
| 24 | Edit an earlier message as a branch | ha-17153992:70 | PARTIAL | bridge:1608-1614 | Deletes later turns |
| 25 | Artifact versions | ha-17153992:60,70 | MISSING | web/panel.js | |
| 26 | "Try fixing with Claude" | ha-17153992:83 | PARTIAL | sandbox.js:42-50 | Inline pictures only |
| 27-29 | Templates (Docs/Slides/Design/Dashboards/Motion), slide editor, Present | ha-17153992:53-108 | MISSING | composer.js:604-625 | |
| 30 | Export menu per artifact | ha-17153992:73 | PARTIAL | panel.js:200; main.js:421-422 | Raw file + chat MD/PDF |
| 31 | Design system | ha-17153992:61 | MISSING | skills/theme-factory | |
| 32-34 | Artifacts that call the model, connect apps, keep storage | ha-17153992:218-235 | MISSING | sandbox.js:9-17 | CSP blocks by design |
| 35 | Shared storage, build on a published artifact | ha-17153992:75-81 | N/A | — | |
| 36, 38 | Artifacts tab; filter and search | ha-17153992:63; ha-14729249:6 | HAVE | web/pages.js:22,205-214 | |
| 37 | Every artifact in one place | ha-17153992:63 | PARTIAL | bridge:1350-1369 | Named files only |
| 39-40 | Open the artifact from its card; rename / delete / pin | ha-17153992:63 | PARTIAL / MISSING | web/pages.js:43-60 | Opens the chat |
| 41 | Share link / publish / embed | ha-9547008:35-41,110-119 | MISSING | — | Needs a host |
| 42, 44 | Access levels, invites, comments; live artifacts | ha-9547008; ha-14729249 | N/A | — | |
| 43 | Share a chat | ha-13979539:26 | PARTIAL | main.js:421-422 | Export only |
| 45 | Model draws inline visuals by itself | ha-13979539:4 | PARTIAL | config.desktop.yaml:417,419 | Prompt rule off |
| 46, 52 | Interactive visuals; change by asking | ha-13979539:5,33 | HAVE | sandbox.js:90-117 | |
| 47-51 | Full screen, click sends, copy, download, save visual | ha-13979539:5-20 | MISSING / PARTIAL | sandbox.js | |
| 53-57 | Agent mode in the box; plan and progress; steer; sub-agents; local folder | ha-13345190:8-61 | HAVE | composer.js:105-133; runview.js | |
| 58-59 | Several folders; list / revoke folders | ha-13345190:117; ha-15520349:97 | PARTIAL | composer.js:129; dialogs.js:295 | |
| 60-61 | Folder instructions; global instructions | ha-13345190:92-100 | HAVE | project_memory.rs:2; dialogs.js:242-261 | |
| 62 | Projects with files, instructions, memory | ha-13345190:31 | PARTIAL | pages.js:168-202 | |
| 63 | Scheduled tasks | ha-13345190:103-105 | PARTIAL | api.rs:442-448 | API only, no page |
| 64 | Permission mode picker | ha-13345190:65-89 | PARTIAL | approvals.rs:287-293 | Config only |
| 65-67 | Allow / deny per action; ask before delete; isolated VM | ha-13345190:62,85; ha-14479288:22 | HAVE | runview.js:941-980; config.desktop.yaml:166-183 | |
| 68 | File and web tools work when the VM is down | ha-14479288:40 | PARTIAL | config.desktop.yaml:175-178 | Whole chat stops |
| 69-70, 72 | No time limit; done / needs-input notice; delete a task | ha-13345190:17,28; ha-15520349:107 | HAVE | config.desktop.yaml:203-204; dialogs.js:288-294 | |
| 71 | Memory off for one task | ha-13345190:23 | MISSING | composer.js:604-625 | |
| 73 | Plugins and connectors UI | ha-13345190:83,101 | PARTIAL | plugins.rs, mcp.rs | Engine only |
| 74 | Export task / all data | ha-15520349:32-35 | PARTIAL | main.js:421-422 | |
| 75 | Cloud sessions, runs with the app closed | ha-15520349:19-21 | N/A | — | |
| 76-81 | Built-in browser pane, links open in it, cookies, site approvals, preferred browser | ha-16607400; ha-12902446:38-41 | MISSING | tools/mod.rs:796-797; main.cjs:312-315 | |
| 77 | Headless page automation | ha-16607400:7 | PARTIAL | sandbox.rs:824-828 | Playwright skill |
| 82-83 | Computer use; per-app permission | ha-14128542 | MISSING | — | |
| 84 | Run dev tools on the PC | ha-14128542:1 | PARTIAL | tools/claude.rs:520 | PowerShell tool, asks first |
| 85-88 | Chrome extension, drive the user's Chrome, record workflows | ha-12012173 | MISSING | — | |
| 87 | Read console, network, DOM | ha-12012173:94-95 | PARTIAL | tools/external.rs:599 | check_page, off |
| 89-90 | Screen-region screenshot; allow per site | ha-12012173:106-107; ha-12902446:28-31 | PARTIAL | composer.js:74; runview.js:959-980 | |
