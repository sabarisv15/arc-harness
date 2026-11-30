# Arcnave — current status (2026-11-29)

One page, rewritten (not appended) when things change. Everything before 2026-11-29 morning, word for word:
`apps\docs\status-history-to-20261129.md` (1,724 lines). Older history: `apps\docs`.

## Where things stand
- **Git:** branch `security-audit-20261125`; the 2026-11-29 evening fixes are committed on top of 73b25e4 (the 11-29
  morning and afternoon work); the ~17:00 and ~18:00 sections below are commit 066a0e7 and the ~18:40 one ccdc4d1, and the ~19:00 DeepSeek change after it, on top; everything from 2026-11-29 ~22:15 to the 2026-11-30 dead-code cleanup is 232c23b (owner 2026-11-30: "commit pani push panu github ku") (owner: "commit pannu
  push pannu"). All pushed to github.com/sabarisv15/arc-harness. Not in git: `.claude\` (launch.json, worktrees) and
  the test kit in `D:\Testing arcnaves\reply-tests`.
- **Installed app:** 2026-11-29 ~18:16 (owner: "Install pannu", ran the installer and approved UAC himself; runs started
  from this session are cancelled at UAC, exit 1223): both sections below. 44 UI modules parsed as ESM, `npm run dist`
  (old installers kept as `...before-pagedesign-20261129.exe` and `...before-noclaude-20261129.exe`), harness exe
  sha1 771f270 (old kept as `arc-harness.old-20261129-noclaude.exe`). Checked: /health 200 with page-design,
  :47861/:47866/:18100 up, picker shows "Sonnet 5.5", an old chat's answer shows in Source Serif 4. The ~17:00 page
  flow was also seen in the real app (chat t_dff0b43783: load_skill, one write, page ran with no error).
  Re-installed ~18:50 for Lora (UI only, harness exe unchanged; old installer `...before-lora-20261129.exe`): an old
  chat's answer shows in Lora on screen.

## 2026-11-30 ~00:40: realistic scenes + check_page back (built in target\release only; NOT copied to tools, NOT installed, committed 232c23b)
Owner: "romba artificial ah iruku outputs konjam realistic ah irukanum", then "rendum pani, realism um seru output
pakalam".
- **check_page back** (`fixes.page_check`, on in config.desktop.yaml; `pytext::page_check_on` = claude_tools_only +
  page_check + browser.python): the tool joins the chat's list (api.rs agent_tools), harness texts keep its name
  (`cto_text_for`), the system prompt's sentence becomes "look at the page with check_page at most once, one pass of
  fixes, stop", and the tool's own description says the same. Tests 379 passed (new assertions in pytext.rs).
- **Skill:** part B "Scenes that look real" from the owner's realism.md, corrected by a review against the three r170
  copy the app serves and by five small renders (skytest folder): sky + environment light line, exposure 0.4-0.6 with
  the Sky object, night light raised (the old 0.05-0.2 moonlight renders black), textures, shadows, camera under
  "subject in view", overcast and indoor paths; part C spells out the import map. Skill is now 30 KB.
- **Review workflow** (3 reviewers, each finding checked by a second agent): 20 findings, 17 confirmed, fixed.
- **Test** (new build on :47952, DeepSeek V4.1 Flash, high, one run per prompt): the pages are clearly better. Truck:
  midday blue sky, textured houses and walls, palms, bystanders, cones, birds, the truck in clear view with the
  firefighter holding the cat on the ladder. Dunk: player at the rim, textured court, chain-link fence, trees, city
  blocks. Eagle: a large readable bald eagle with the fish in its talons over textured water, rocks and forested
  hills. All three in daylight (the low-sun habit is gone in this run). Screenshots:
  `data\scene-shots-20261130\`, pages `D:\Testing arcnaves\reply-tests\scene-vary-20261129\real-*.html`.
- **NOT acceptable yet: the one-look rule is ignored.** check_page calls: truck 7, dunk 10, eagle 14; time 17 min, 30
  min, and the eagle chat was still looking after 33 min when the test harness was stopped (before: 5-8 min with no
  look). Output tokens 105K-134K per chat. The rule is only text (system prompt, tool description, skill); nothing in
  code limits the looks. Owner to decide the limit before this is installed.
- Seen at 00:40: nothing listens on :47900 (the app's harness); not stopped from this session (only the test harness
  pids were stopped). Another session's dead-code removal (next section) is in the same tree and in this build.

## 2026-11-29 night: dead code and stale files removed (source only; committed 232c23b, NOT built, NOT installed)
Owner: "dead code stale lines elam paathu remove panu". No behaviour change intended; the installed exe is unchanged.
- **Rust:** unreachable queue folder watches (`add_watch`, `poll_watches`, `glob_files`, the `watches` table; the live
  queue.sqlite had 0 rows), and uncalled `netguard::only_local` / `any_private`, `Workspace::diff_stat`,
  `parsers::paddle_result_to_parse`, `skills::skill_names_json`, `LlmClient::with_model`; `civil` is `cfg(unix)`,
  `RunHandle.done` and an unused import are gone; the parser error no longer points to the Python harness.
- **Bridge / desktop:** the unused direct title-model call (`title_model`, `BRIDGE_LLM_URL/MODEL/KEY_FILE`) and the
  two env entries in `apps/desktop/local.cjs` (takes effect at the next `npm run dist`).
- **Web UI:** the old Artifacts dialog, the home "Recent artifacts" strip (off since 2026-11-18) with their CSS, and
  7 more unused functions (`dayGroup`, `hydrate`, `isLive`, `uploadAttachment`, `mediumName`, `phi`,
  `prefersStillMotion`); `fmtSecs` in `harness/ui` and its copy in `tools/arc-harness/ui`.
- **Files:** `harness-backup-20261122-tools\`, `harness\skills-removed-20261122\` and `bench\tb\arcnave_agent_p2.py`
  deleted (staged; in git history); 4 tracked `*.bak-*` files untracked (local copies kept).
- **Checked:** `./build.sh test` 379 passed, 0 failed, 2 ignored; bench tests 20 passed; edited JS parsed as ESM;
  bridge and helper scripts compile. Not checked in the running app.
- **Left alone (owner's call):** `tools/search.rs` `stop_backend` has no caller, so `web.search_stop_cmd` never runs
  (wire it to shutdown, or remove both?); Android `Api.rename/delete/approve/resume` and `Prefs.userName` look unused
  (no Android build here to check).

## 2026-11-29 ~22:40: past-chat search held in code on a new chat's first message (installed ~22:40, committed 232c23b)
Owner: "fix panu" (the open item below). `tools/pastchats.rs` `new_chat_hides_search`: on a new chat's first message
(no earlier user turn in the session, past-chat search on, not a fresh session after an edit) conversation_search and
recent_chats are left out unless the message asks about an earlier chat (`asks_about_earlier_chat`: English, Tanglish
and Tamil words such as "earlier chat", "last time", "continue", "munnaadi", "palaya", "vitta edathula"; unsure = yes).
apply_switches offers them again from the next message. The `NEW_CHAT_NOTE` from ~22:15 is removed (it did not work).
379 tests pass (tests_parity updated: first message hidden, second message offered). Test harness, old chats copied in:
both "still lagging … enhance the scene" chats were sent without the two tools and did not search (one asked for the
file, one said the folder is empty and asked for it); "munnaadi voxel fire truck chat-la … continue pannu" searched and
listed the old fixes. Installed: app closed, exe copied (hash checked), app reopened, :47900 /health 200, :47861 200.

## 2026-11-29 ~23:00: three.js pages all came out in one look (skill text only, live on the next load_skill, committed 232c23b)
Owner: "three.js files paaru same pattern la iruku elame, prompt poruthu thana model mudivu edukanum", then "Aama, fix
pannu". Five pages of four app chats since the page-design skill (t_588986c114, t_399a6e9cc4, t_59fc9cbe29,
t_554d2c7344; DeepSeek V4.1 Flash, effort high): night or dusk 4 of 5 (1 dawn), near-black ground + cream text + one
warm accent 5 of 5, a corner title card or name plate 5 of 5 ("Ladder 7", "Engine 7", "Rim 3.05 m"), Archivo / Barlow
Condensed 4 of 5. None of it was in the prompts. The saved reasoning (state.json) shows the look settled in its first
lines from the skill: "dark theme commit okay" (the one-look rule's only example was "a neon arcade screen") and "The
ask is a scene; keep the HUD minimal, maybe none", then a plate anyway ("a showcase scene" sat under the editorial
treatment).
- **Changed** (`harness/skills/page-design/SKILL.md`, sources in `skills/SOURCES.md`): (1) section 1 "Do not repeat
  yourself from page to page" (Anthropic prompting best practices, Frontend design sample prompt: vary light and dark
  themes, fonts, aesthetics); (2) the one-look rule has a light example too and says it is no reason to choose dark;
  (3) a 3D scene or canvas animation is its own treatment: open choices (time of day, weather, palette, camera) from
  the subject, overlay only what operates the scene, no title card unless asked. (2) and (3) are bugs read from the
  logs; no vendor document states (3), owner approved it.
- **Test** (test harness :47952 on the installed exe, scratch data, same three prompts twice each, same model and
  effort): title card 0 of 6 (was 5 of 5); fire truck = golden-hour day (Fraunces, light controls) and dusk (Space
  Grotesk); eagle = hazy daylight lake (Spectral) and bright sea (Instrument Sans, light controls); the reasoning cites
  the new lines ("The scene is the page", "The skill says don't default to dark"). **Not changed:** both dunk pages
  are again a dark gym with cream text and Barlow Condensed. Five pages seen running in the browser pane; dunk-1 had a
  duplicate-variable error in its first write, fixed by the model in the chat, but its file was overwritten by dunk-2
  (the test's six chats shared one folder), so its final page was not seen. Pages kept in
  `D:\Testing arcnaves\reply-tests\scene-vary-20261129`. Two runs per prompt is a small sample; not tried in the real
  app window or on another model.

## 2026-11-29 ~23:20: page-design: the place first, then the whole skill as steps (skill text only, committed 232c23b)
- **Place first** (owner: "antha scene enga nadakum environment epadi irukum nu oru reasoning oda irukanum ... eagle
  fish pudikuthu enga pudikum? suthi ena irukum?"): the skill asks where the subject really happens, what is around it
  (ground / near / middle / far / sky), what else moves, the moment, written as a PLACE / AROUND / ALIVE / MOMENT
  comment at the top of the script and then built. Method from the owner's removed cinematic-visuals skill ("Subject
  -> Place -> Light -> Moment", brief as a comment in the file). Test, same three prompts twice each (:47952, DeepSeek
  V4.1 Flash, high, one folder per chat): the comment is in 6 of 6 pages and the surroundings are built (eagle: tidal
  river mouth with a pine islet, shore treeline, gulls; dunk: a neighbourhood court with chain-link fence, palms,
  flats with lit windows, floodlight; truck: bungalow, picket fence, lamp, hydrant, a dog). Seen in the browser pane
  while 3 of the 6 chats were still fixing their page. Still weak: 2 pages too dark to read (dunk 2, eagle 2), the
  camera crops the truck in one and a tree trunk stands in front of it in the other, and all 6 picked a low sun
  (sunset, twilight, first light, late afternoon). Pages: `D:\Testing arcnaves\reply-tests\scene-vary-20261129\place-*`.
- **Skill reorganised** (owner: "unkita oru user prompt kudutha ne enena ellam panuva? antha mari antha skill ye
  redesign panu"): part A = eight steps in working order (read the ask, know the subject, what the viewer gets,
  treatment and look, plan in the file, check the plan, write once and read it back as the browser would, reply);
  B = craft rules, C = panel rules, both unchanged. Every earlier sentence is still there or reworded (checked by
  script). 17 KB -> 23 KB.
- **Reorganised skill run once per prompt** (~23:25, owner "Aama, odu"; same harness, model, effort): the plan comment
  is in 3 of 3 pages, now with CAMERA and timed beats ("1.90-3.16 jump: apex at 2.53, body rises 1.28 m ... rim
  3.05 m"; "11 s loop ... 4.2 s the strike"). Seen in the browser pane: dunk = a neighbourhood court at golden hour
  with neighbours on the wall, fence, trees, houses with water tanks, the camera following the player to the rim
  (best page of the night); truck = a Tamil Nadu street at dusk (compound wall, tiled houses, neem tree, kolam); eagle
  = a cold lake with a pine bank and ridges. Still weak: the neem trunk stands in front of the truck again (3rd time),
  the eagle is small until it comes close, all 3 again chose a low sun (9 of 9 since the place step), and the chats
  ran 5-13 bash calls (flight-path and syntax checks in node) although the skill allows one check.
- **Seen in the test, not caused by the skill as far as the log shows:** the eagle chat ended at step 15 with the
  provider's HTTP 400 `data_inspection_failed` ("Input text data may contain inappropriate content", Alibaba Token
  Plan) -> the harness answered 500 and the chat got no reply; the page was already written and runs. Not looked into.
- Test harness on :47952 stopped. Pages: `...\scene-vary-20261129\steps-*.html`.

## 2026-11-29 ~22:15: past chats in a new chat, reply font weight (installer built ~22:17, committed 232c23b)
- **New chat carrying an old chat on** (owner: "puthu chat la palaya chat memory vantha ok but palaya chat oda
  continuation varuthu"). App chat t_a6aeb09faa: first message "still lagging in few details, try fixing and enhance
  the scene"; DeepSeek ran conversation_search + recent_chats by itself, found the fire-truck chat t_399a6e9cc4 and
  tried to rebuild it. Proven rule (Help Center ha-11817273:5, 11-15): past-chat search runs when the user asks for an
  earlier chat; memory (:30) is what carries over. Done: both tool texts say "only when the user asks"
  (tools/pastchats.rs), and the first message of a new chat gets `NEW_CHAT_NOTE` (prompts_p0b.rs; not after an edit,
  whose fresh session starts with "Earlier in this chat"). 379 tests pass. **Not fixed**: on a test harness with the
  old chats copied in, the note reached the model in all 3 chats and DeepSeek still searched in both "still lagging"
  chats (the explicit "munnaadi ... continue pannu" chat searched, as it should). Open, owner to decide: hide the two
  tools on a new chat's first message unless it asks about an earlier chat (a word check, own method, like the
  Tanglish line).
- Memory itself checked like Claude's current memory (topics saved during the chat, ha-11817273:29-30; the 24-hour
  summary is the legacy one): a deadline said in passing was saved unasked and a new chat with search off knew it.
- **Reply font** (owner: "reply fonts um thick ah irukanum ... romba ila light ah claude reply font alavuku"): Lora
  answer text 400 -> 515, bold 650 -> 700 (look.css), measured: canvas ink of one sample line, claude.ai answers
  (anthropic-serif 400/600, from a live chat's computed style) 0.206/0.270, Lora 400 0.167, 500 0.200, 650 0.246.
- Installed: harness exe copied to tools\arc-harness (app closed first, hash checked); `npm run dist` ~22:17 (look.css
  515 inside); installer opened for the owner to finish.

## 2026-11-29 ~21:00: line-by-line audit of what a Claude Code desktop session loads vs Arcnave (rounds 1-4; installed ~21:25, committed and pushed)
Owner: "tools,skills,orchestrator etc elam arambi", "na nee load panratha line by line paaka sonen". Source = the tools,
skills and instructions this Claude Code session loads (not the Piebald copy, which was copied to
`docs/reference/anthropic-raw/piebald-v2.1.331` for later). Arcnave side = the exact request its model gets (traced with
fixes.full_trace on a test harness: 19 tools + 13 deferred, 44,350-char system prompt). Reports (own words) in
`docs/reference/anthropic-rules/audit-20261129/` (01 tools, 02 orchestration, 4 skill files from read-only subagents).
- **Tool texts** (fs.rs, shell.rs, claude.rs, misc.rs, subagents.rs, search.rs, web.rs, memory.rs + both schema golden
  fixtures): read only the part you need, no re-read after edit/write; bash output is not seen by the user, wait with
  an until-loop; PowerShell 5.1 rules (operators, 2>&1, encodings, Unix-command equivalents, interactive cmdlets,
  ErrorAction, here-strings, aliases); Monitor (one note -> background bash, line-buffered, match failures, filter);
  ask_user (Recommended first, questions stand alone, not for plan approval); load_skill (kinds of work too);
  TaskCreate (with the first tool call, no list in the answer); run_subagent (do small work yourself, ruled-out list,
  material not conclusion for reviews, no double work, relay the report, check claims); web_search (date in recent
  queries, parallel searches); web_fetch (signed-in pages fail, do not refetch a failed site); memory (what to save,
  Why/How to apply, not chat-only or file-derived facts, absolute dates, check stale memories).
- **System prompt** (prompts_rw.rs): "Anthropic" removed twice (owner's no-vendor-names rule); `<safety>` adds untrusted
  downloads, no personal details in URLs/outside requests, ask before purchase/account/terms/consent/web-form data;
  `<conduct>` adds they/them for unknown pronouns.
- **Skills:** docx/pptx unpack and repack with Python zipfile (`zip` exists neither in Git Bash nor WSL, `unzip` not in
  WSL; round-trip of a real docx byte-identical, both validators pass); pdf: `check_fillable_fields.py` name, Pillow
  crop instead of magick/convert, pypdfium2 `get_textpage().get_text_range()`, lowercase forms.md/reference.md links;
  deep-research: no `wide_research` (not in the app), one folder per research, Web-off and no-subagent fallbacks, one
  extra round at most; computer-use: trades/gambling/investment advice a hard no, money needs amount + payee, no clicking
  on-screen links, no screen-click fallback; skill-creator: "Cowork" removed.
- **Code:** browser tool now accepts workflows_list / workflow_get (the broker served them; the harness list refused).
- Tests: 354 passed after the tool/prompt changes (rerun after the skill and browser changes in progress).
- **Round 2 (done, ~22:00, owner "Aama, round 2"):** 4 subagents, each on its own folder, then checked here.
  - xlsx: newer Apache recalc.py (LibreOffice recalculates a temporary copy, only values go back; reports not_computed),
    soffice.py (cuts local/network links before rendering), validate.py + helpers; SKILL.md own words: number format
    for every formula, chart settings, saving drops shapes/text boxes/slicers, rich_text and malformed-workbook
    gotchas, recalc works only in the WSL sandbox (native Windows Python has no AF_UNIX: tested, file left unchanged).
    WSL test: A3=A1*A2 -> 6, #DIV/0! and not_computed reported, only sheet1.xml values added.
  - pptx: deck content and flow, 14/10 pt floor, style rules, slide_text.py instead of markitdown, two visual checks,
    apply_theme.js + structured decks (node is in WSL), gotchas, validator-pass-is-not-proof; docx: fitting a page
    limit, style every heading level; both: newer office/ scripts (UTF-8 parsing, drive-letter guard, link blanking,
    folder-entry repair). Sample deck and Tamil docx round-trips validate.
  - New skills: chart-design (own words; Arcnave's own 6-colour palette, contrast 3.16-8.08:1; own checker
    scripts/check_palette.py: WCAG contrast, CIEDE2000, colour-vision simulation, self-test matches published values)
    and memory-tidy (user-asked pass over /memories with the memory tool; backup folder backup-YYYY-MM-DD since dotted
    names are refused). page-design: Diagrams block + load chart-design for charts. browser-use: panel pages, http(s)
    only, no sign-out, tabs_list first, close own tabs, no page dialogs, stop after 2-3 failures, recorded workflows.
  - Output notes (api/manage.rs): Web page / Dashboard now load page-design (were frontend-design only, so the panel
    rules were skipped) and chart-design; Spreadsheet loads chart-design for charts; Diagram gets the diagram rules.
  - Bridge: the daily consolidate_memory job is cancelled when the memory tool is on (it only answered "skipped");
    the memory mode is learned before scheduling.
  - deep-research examples name no vendor.
  - Tests: 354 pass; web_fetch_end_to_end_on_a_stub failed once in the full run and passes alone twice (flaky under
    parallel tests). Traced chat on the new build: "bar chart page" -> load_skill page-design, chart-design, one write,
    page with hover tooltips and a table view, reply in Tanglish.
- **Round 3, orchestrator + code (done, ~23:30, owner "4 um panu"):** 3 subagents on separate files, then checked here.
  - System prompt (prompts_rw.rs), line by line against this session's instructions: git (commit/push only when
    asked, no secret files, no interactive -i), no re-arguing a user's decision or describing options not pursued,
    "done and checked" said plainly, look at a file before deleting/overwriting, a user's hook that blocks a call is
    their instruction, when to call wrap_up. Kept on purpose: "recommend and get a yes" (earlier P1_CLARIFY rule).
  - Loop (orchestrator.rs + shell.rs, fixes.cwd_job_progress_notes, on in config.desktop.yaml): bash cd carries over
    in the main chat while inside the folder (failure/outside/timeout resets, `[cwd reset]` line); a background job that
    exits gives a note between steps (exit code, time, output file, last 20 lines); after 8 silent tool steps or 90 s a
    note asks for a few words to the user (thresholds are Arcnave's choice); a message sent while the model works is
    labelled with how to take it. Deletes are never auto-allowed while a carried directory is in use (approvals read
    relative paths from the folder root).
  - Computer use (desktop.rs): per-app limits checked before each action: web browsers read-only, terminals and code
    editors click/scroll only, others full; keys check the foreground app, clicks the window under the point (Win32 in
    the existing C# helper). Unit-tested; not yet tried live on a browser or terminal.
  - Turn-end box: new wrap_up tool (claude.rs; recap <= 300, one question <= 100, 1-2 buttons) + UI (reducer.js,
    runview.js, main.js, look.css: box under the answer, first button primary, click sends the label) + bridge
    forwards next_step. Not seen in the real app yet.
  - Audit files 03-loop-and-subagents.md. Tests 369 passed; release built. Traced: "create src, cd, write and run
    hello.py" -> one bash call + wrap_up; next message "pwd" -> .../src (carried). Replies still come in Tamil script for
    Tanglish input (DeepSeek, earlier issue p19).
- **Round 4 (owner "elame paniru, memory um ithe mari paniru"):**
  - Cross-turn wake-up + background subagents (fixes.background_wake, on in config.desktop.yaml): main-chat bash jobs
    outlive the turn (2 h limit, stopped by Stop/delete/quit); when one ends and the chat is idle the bridge starts a
    turn with the job note (harness GET/POST /sessions/{id}/wake, POST stop_background; one wake per item); run_subagent
    run_in_background returns an id at once and the report arrives as a note. UI: bridge SSE GET /api/events with
    thread.run_started; the open chat shows the turn live under "Background task finished". Tested with a fake harness.
  - Memory (04-memory.md): new memory files get front matter (name, description, metadata.type user/feedback/project/
    reference), [[links]], "ask what was non-obvious", no memory details in outside requests; start-of-chat block
    (prompts.rs memory_tool_block) says recalled memory is background and to check named files still exist. Settings
    -added memories still go to MEMORY.md as plain lines (memory-tidy moves them).
  - Tanglish: a Tanglish message (no Tamil letters, >= 2 common Tanglish words) gets a script line last in the message
    (prompts_p0b::tanglish_line). Before: 2 of 3 traced Tanglish chats answered in Tamil script; after: 3 of 3 in
    English letters.
  - Tests 378 passed (cjp_background_job_exit_note flaky once, timing). Release built. Installer rebuilt (old kept as
    Arcnave-Setup-0.1.0.before-audit-20261129.exe).
- **Installed ~21:25** (owner "Install pannitten"): harness exe 56C57F6B in toolsrc-harness (old kept as
  arc-harness.old-20261129-audit.exe), installer 21:22 (old kept as Arcnave-Setup-0.1.0.before-audit-20261129.exe).
  Checked on the installed exe (test port, scratch data): a background job "sleep 20; echo build-done" -> wake poll
  due after ~21 s -> wake turn got the job note and answered "Job1 mudinjadhu ... build-done" in Tanglish. Not
  checked in the window (the screen was locked): recap box, live wake-up turn, computer-use app limits.
- **Open:** a read-only planning subagent kind; approvals reading the carried directory instead of refusing auto-allow;
  live checks in the real app (recap box, app limits, wake-up turn).

## 2026-11-29 ~20:00: page panel does what the page rules say; page-design rewritten line by line (installed ~21:25)
Owner: "claude artifact skill ah ila guidelines?", "ama seru elathaum line by line padichu seru", "panel la velai
seiyatha rule ah harness la intro panu aprm atha rule ah seru".
- **Panel probe** (frame with the panel's `sandbox="allow-scripts"` + CSP, built-in browser): submit events never fired,
  localStorage threw SecurityError, clipboard.writeText NotAllowedError, requestFullscreen TypeError, pointer lock
  SecurityError, link clicks went nowhere (frame navigation and popups blocked). Already fine: blob workers, file
  picker, sound after a click, CDN scripts, no device APIs, print/alert do nothing.
- **Panel fixes** (`artifacts2.js` pageFrame / panelShim / attachPageBridge, `panel.js` HTML and JSX frames,
  `sandbox.js` CSP `form-action 'none'`, `main.cjs` clipboard-sanitized-write for the main window's subframes): sandbox
  `allow-scripts allow-forms allow-pointer-lock`, `allow="fullscreen; clipboard-write"`; a trusted http(s) link click
  goes to the app, which opens it (system browser / Arcnave browser per Settings) only while the click's user
  activation is live, the MCP Apps ui/open-link route; in-memory localStorage/sessionStorage, localStorage of a chat's
  page kept per page in the app's own localStorage (2,000,000 chars max). Re-probed: submit fires, storage set/get/
  property/keys work and reach the parent, the link reached the parent with activation true, fullscreenEnabled true.
  Copy, full screen and pointer lock not yet seen working (the built-in browser pane was hidden, no focus): to check in
  the real app after install.
- **page-design skill rewritten** (`harness/skills/page-design/SKILL.md`, 15 KB): every point of the artifact-design
  skill this Claude Code session loads, checked against page-design + frontend-design; added treatment choice,
  existing design system, subject detail, type defaults, tinted neutrals, layout (`gap`, `min-width: 0`), repeated
  items, cards by role, charts to scale, dashboards, complete at rest, build cleanly, copy, title naming, plan in
  `:root`, chart/logic checks; section 4 now matches the panel (forms, copy, links, storage, workers, no device APIs)
  and tells the model about the page API that existed but no prompt mentioned (`window.storage`,
  `window.arcnave.complete`). No vendor names; sources in `skills/SOURCES.md`. Takes effect on the next load_skill.
- Installer built from this (old kept as `...before-panelrules-20261129.exe`); install needs the owner (UAC).

## 2026-11-29 ~18:40: Lora answers, DeepSeek V4.1 Flash checked (installed ~18:50, committed)
- **Lora** (owner: "vera font", "pudhu download", picked from a 15-font side-by-side of 8 downloaded + 7 bundled):
  `@fontsource-variable/lora` 5.3.0 (OFL) normal + italic woff2 copied unchanged into `apps/web/brand/fonts`
  (`Lora-OFL.txt`), `@font-face` in `brand/fonts.css`, `html[data-afont="lora"]` in `harness/look.css`, Settings >
  Answer font > "Lora" (default; `answerFont3`; Classic/Modern/Reading/Legible kept). Tamil falls back to Noto Serif
  Tamil. The other 7 downloads stay in the session scratchpad only.
- **DeepSeek V4.1 Flash, not 1017** (~19:00, owner: "deepseek 4.1 flash connect panu, not 1017"): new picker row
  `deepseek-v4.1-flash` (plain model, same Token Plan SG key, window 1,000,000) in `harness/config.desktop.yaml`, now
  `default_model` (was `tess-4.5-26b-a3b-vm`); the 1017 row stays, relabelled "DeepSeek V4.1 Flash 1017". Checked:
  direct call 0.95 s, 32x32 red image -> "Red", a tool call; a test harness on :47933 with this config listed it as
  default and answered a Tanglish chat in 6.5 s (VM tunnel :18000 was down, so no other model could). Config only, no
  rebuild; app restarted ~19:10 (owner: "Restart pannu", launched through Explorer), picker shows "DeepSeek V4.1
  Flash · Medium". Committed and pushed (owner: "commit pannu push pannu").

## 2026-11-29 ~18:00: no "Claude" in what the model or user sees, page look, short replies (installed ~18:16)
Owner: "fonts maathu, chat UI maathu, romba plain", "model en thevai ilathatha soluthu", "claude ngra word arcnave la
vara kudathu", "ethaum invent panatha, proven method mattum".
- **No vendor names in model/user text:** the 10 skills that named Claude/claude.ai/Anthropic (6 Apache Anthropic
  skills reworded; skill-creator lost its claude.ai/Cowork sections; algorithmic-art template `--anthropic-*` ->
  `--brand-*`), the skill footer "Tool names in this skill are Claude's" (misc.rs), the skill upload error
  (skillmgr.rs), model labels "Claude X" -> "X" (config.desktop.yaml), Word comment author default -> "Arcnave", page
  API `window.claude` -> `window.arcnave`. Sources of the Arcnave-written skills moved to `harness/skills/SOURCES.md`
  (the model does not read it). Left on purpose: code comments (source citations), `CLAUDE.md`/`.claude/` file-name
  support (reads the user's files), and two skill-creator scripts that call the `claude -p` CLI (never run here). The
  model line still says the model's maker ("a model made by Anthropic", owner's 11-28 "Picker label sollu"); owner
  kept it on 11-29 ("Irukkattum").
- **Page look:** page-design now loads frontend-design with it (`metadata.arcnave-depends`) and asks for Google Fonts
  typefaces with a fallback (Claude docs: fonts from Google Fonts only). Test ps2: Bricolage Grotesque title, styled
  controls; its bug (read-only `position`) was fixed in one edit from the page-error note.
- **Reply:** REPLY_STYLE_NOTE (per message) gets "a page you wrote: at most one sentence, then controls that are not
  obvious; do not describe it or explain how pages run" (Claude's page contract; the same rule only in the skill was
  not followed). The skill and the tools-only line no longer ask to say "not seen it run", only never to claim it works.
- **Answers in a serif:** Settings > Answer font defaults to Classic (Source Serif 4, bundled) under a new key
  `answerFont3` (owner picked it, as Claude's app sets replies in a serif). The chat's file card is unchanged: no
  documented source for Claude's artifact card was found.
- Tests 354/354; test server runs ps1/ps2 with the app's tool set: no "Claude"/"Anthropic" in anything the model got.

## 2026-11-29 ~17:00: pages like Claude's artifacts, summarize bug (installed ~17:15, committed 066a0e7)
Owner asked why Claude built a three.js storm scene with "Loaded claude-artifacts / Listed artifact types" steps and
Arcnave in one write. Research: official Claude docs (code.claude.com/docs/en/artifacts "Improve the visual design",
"Page constraints"; support article 17153992) plus Claude Code's extracted prompts (Piebald repo, v2.1.331, read for
behaviour only, nothing copied). Templates, hosting and sharing were left out (they need a host).
- **page-design skill** (`harness/skills/page-design`, own words): look first, then the panel's rules (one file;
  Web off = only the local three.js; storage throws in the `allow-scripts` frame; no alert/confirm; title; theme
  tokens; 400 px; resize) and "check once, no loops". The `write` description says to load it before an HTML page.
- **No page tests in bash** (bug from chat t_184efc2ca9: 4 steps of CORS errors): `pytext.rs` cto_text told the model
  to run Playwright in bash, where the CDN is blocked; it now says the page runs in the panel, not to test it in bash,
  and to say it has not seen it run.
- **Panel page errors reach the model**: an error a chat's own page throws in the panel goes with the next message
  (`artifacts2.js` takePageErrors -> main.js `page_errors` -> bridge `page_errors_note`, marked as page output).
- **Bug: "Summarize from here" dropped the user's messages**: the summarizer was told they were "kept separately"
  while they were only inside the text (`context.rs` USERS_INSIDE_*; test `p4_summarize_from_and_upto` fails without
  the fix).
- Tests: 354/354. Sonnet 5.5 runs: storm prompt = load_skill page-design + one write (62 s), page ran with no error
  under the panel's sandbox + CSP; Tanglish cube prompt the same; a real injected bug fixed from the page-error note; a
  fake one checked against the code and not trusted; Summarize-from after 3 turns kept both requests in the summary.
- Gap list from the extracted prompts (50+ items: git rules, plan-exit note, learning mode, dataviz, memory dates,
  Monitor rules, native read limits...) was reported in chat only.

## 2026-11-29 evening: live line, scrolling, narration, research cards, dictation, Inter (installed ~16:20, committed)
- **Live line while text pauses** (owner: "loading animations kaanom"): the status line hid for as long as answer text
  was on screen, so while the model built a tool call nothing moved. It now hides only while words arrive and comes
  back after 1.5 s of quiet (runview.js syncWriting; Claude Code keeps its spinner line all turn).
- **Scroll glide** (owner, touchpad: "jumping at end ... fast scrolling"): a scroll recorder on the owner's touchpad
  showed the page following the fingers 1:1; the only self-moves were the stick-to-bottom spring gliding ~3,000 px when
  the thread changed height (window/pane resize, a picture iframe settling 525->422 px). Not streaming = keep the bottom
  instantly (main.js ResizeObserver; use-stick-to-bottom's separate `resize` animation).
- **Narration shift**: text written before a tool call moved from the answer (16.5/1.65) into the steps (15/25 px) and
  rose in again; narration now uses the answer's type and no rise (look.css). Fake run: 4 px instead of a re-wrap.
- **Research cards**: the subagents' notes in `research/` no longer get file cards (bridge is_deliverable); the report
  in `outputs/` does. Chat t_9dc04e621f had 5 equal .md cards and no Files line.
- **Mic = dictation, voice mode removed** (owner, reversing the morning's "dictation vendam"): the mic beside Send
  records and puts the words in the box (local Whisper); voice.js deleted.
- **Fonts**: composer text weight 500; UI and answers in Inter (owner picked from the bundled fonts), headings Bricolage.

## 2026-11-29 afternoon: answers shaped by the kind of question, picture place() fix (installed 13:20, committed 73b25e4)
Owner: "ellathukume ore mari behave panuthu" (JOLT chat vs Claude's reply). Test kit `D:\Testing arcnaves\reply-tests`
(cases.py 45 cases: greeting, facts, sums, trick/riddle, false premises, fake book, sycophancy, code, poem/story,
translation, feelings, advice, explanations, how-to, comparison, format override, Tamil script, refusal, identity,
injection, web current/unknown/research, markdown/ASCII/LaTeX render, multi-turn; run.py on a test port, compare.py,
render.html draws replies with the app's own answer.js + CSS via `.claude\launch.json` "reply-render").
- **Found (baseline, Haiku 5.5 and Qwen 3.8 Flash):** one study-note template on everything ("> 💡" takeaway on a ₹5
  bat-and-ball sum, a riddle, a code fix; emoji headings on "exam-la fail aaiten"; 6 emoji in a refusal), "Web off,
  not verified" notes on Einstein's Nobel and a planet table, arcnave.in for iPhone prices, bullets in a refusal,
  "Naan Perplexity use pannala, naan Arcnave..." for "jolt perplexity ethuku use panranga?".
- **Fixed (sources in the code comments):** `prompts_rw.rs` <final_answer> picks the shape per kind of message, study
  look (takeaway, emoji headings) only for explanations / steps / comparisons; emoji rule; memory-figure note only when
  unsure (Claude Opus 5.5 system prompt <lists_and_bullets> + knowledge section; Anthropic prompting best practices
  "Control the format of responses"); arcnave.in only for Arcnave questions; model named only when asked
  (`with_model_line`, `MODEL_ASK`). `prompts_p0b.rs` REPLY_STYLE_NOTE says the same near the question, plus
  "Tanglish ... no Tamil script". Auto shape flags 10 -> 0 (Haiku) and 13 -> 0 (Qwen) of 45; read by hand: sums, riddles,
  code and feelings plain; explanations keep the study look; refusal in prose; "change friend to sister" now says the
  word was not there. Harness tests 354/354.
- **Picture "breaks" (owner's screenshot, chat "AI na ena with illustration"):** the model put id and position on one
  element (`<g id="outBox" transform="translate(470 255)">`); `Arcnave.place` replaced that transform, so the box went
  to the top-left corner and cat/dog left the frame (the checker saw "cut off" 3 rounds and could not fix it). place()
  now keeps the authored transform and adds the motion after it (`apps\web\js\widgetkit.js` and the checker's copy
  `harness\harness\tools\widget_kit_head.html`; backup `.bak-20261129-place`). Checked: box stays at (470,255) while
  it scales, cat moves and comes back to x=140. A picture drawn before the install keeps its saved code but plays
  through the new kit, so the old "AI na ena" chat should now show right (not looked at in the window).
- **Pictures still broke (owner's 2nd screenshot, "AI Pathi Ena?" t_c79af51ad9, uncertainty step) — root cause, built
  ~14:10, installed 14:20:** three faults. (1) `Arcnave.place` scaled about the drawing's 0,0 corner, so parts drawn at
  their place (arrows at x 380-530) flew off the edge or to the top when scaled; now it scales about the part's own
  centre (CSS Transforms `transform-box: fill-box; transform-origin: center`), or about ox,oy. (2) Models write
  place() two ways on a part that has its own `transform="translate(..)"`: motion from there (AI picture) or the
  position itself (`place('#mag',{x:100,y:180})` on translate(100 180)); the first fix broke the second kind. Now:
  if the first x or y given equals the drawn translate, x/y are positions, otherwise motion added to it. (3) The
  checker (`harness\harness\tools\picture_probe.py`) only checked labels for being cut off, so this picture passed
  with "problems: []" and got no repair round; now a shape the script moves past the edge (inside in the drawing
  without its script) is reported at the end of each step. Measured on 42 past pictures with the new checker:
  16 had parts off the picture with the original kit, 3 with the new one (a road driven off by its own script, a wave
  circle, and a needle translated twice in its drawing, which the old kit hid by accident; the checker now reports it
  for a repair round). Screenshots in `D:\Testing arcnaves\reply-tests` (old-step5.png = owner's screenshot reproduced,
  final-*.png). The uncertainty picture is now inside the frame but its lines still scatter: the model's own code.
- **Picture pacing (owner: "1st slide padikrakula 2nd ku poguthu"):** a step now lasts at least its caption's reading
  time (Netflix Timed Text Style Guides, children's programmes: Tamil up to 18 characters/s, English (USA) 17) and the
  player stops at the end of each step with a Next button (Mayer's segmenting principle: learner-paced segments).
  Checked in Chromium: after step 1 it waits on "1/4 · Next step"; Next plays step 2. A Tanglish question now asks the
  picture for Tanglish captions (make_picture lang "tanglish"; was "ta" = Tamil script). Prompt says scale is about the
  part's centre (Rust-side wording, external.rs PIC_SCALE_*). Harness tests 354/354.
- **Table gap, picture idea, research cards (owner's screenshots ~14:40; installed ~15:00, committed 73b25e4):**
  - Table "empty space": the streaming light (`comet.css` `.blk-in::after`) sits inside the table's own scroll box and
    ends at translateX(55%), so the scroll width grew 718 -> 1126 px (+2 px height = a 2nd scrollbar). Measured in the
    app's CSS with the owner's answer; `.table-scroll.blk-in::after { content: none }` -> 718/718. Source: CSS
    Overflow 3 (positioned, transformed descendants count in a scroll container's scrollable overflow).
  - Picture idea ("vera mari idea pani kamikanum think and decide"): the solar plan drew the topic (8 planets on
    rings) and redrew the answer's table. make_picture's `plan` now starts with "Claim:" = the one idea words and the
    table cannot show (how it works, cause/effect, change over time, true scale, two cases side by side), not the
    topic's name or the table (Anthropic artifact-diagramming: "Depict the mechanism, not its name", "If a sentence
    says it faster, write the sentence", "One figure, one claim"; put in the tool field, Anthropic tool-use "detailed
    descriptions ... most important factor"; same line in <visual_explain> as PICTURE_PLAN_*). Qwen 3.8 Flash: claim
    stated 3/3 (before 1/2: system-prompt line only). The solar drawing is still a top-down orbit view, now with
    correct labels, distances and "closer = faster" motion; a different form is not guaranteed.
  - Research cards ("research result la ethuku ivalo .md files?", t_684e5be92e): the bridge's `offer_files` gave a card
    to every .md the run wrote (subagent notes research/01-paper.md ...) even though the Files line named only the
    report. Now the Files line alone decides when there is one (the bridge's own docstring and <final_answer>); the
    notes stay in the Files panel. Bridge change takes effect on app restart.
  - Harness tests 354/354; release build 7166448 (`harness\target\release`).
- **Still open:** "jolt perplexity ethuku use panranga?" is read right in about 1 of 3 runs on Haiku 5.5 (it searches
  "Perplexity AI what is it used for" and leaves out "jolt"), 2 of 3 on Qwen; a short-query line from the Anthropic
  research cookbook was tried and removed (no gain). Tanglish questions still sometimes get Tamil script on Haiku (m04,
  l01, x01 picture captions). Qwen facts slip (Thirukkural "155 adhigaram"). The safety screen's injection refusal says
  "questions from your textbooks for your class" (`safety\...\messages\refuse_injection.*.txt`, marked DRAFT for human
  review) though the app is general-purpose: not changed, owner's call. A stray `**` in a Qwen answer is the model's
  text, not the renderer.
- **Orchestrator + cheaper executor (owner asked):** report `D:\Testing arcnaves\reply-tests\orchestrator-executor-options.md`.
  Subagents on another `models:` row already work (subagents.rs `model`). Anthropic's advisor tool (beta; Haiku/Sonnet
  executor calls Opus) is the documented pattern; its docs call it a weak fit for single-turn Q&A and user-picked
  models and measured +1.7 pts for 2.1x cost on coding. Suggested order: baseline cost/score per effort level first,
  then an advisor pilot on Claude rows only in the adapter behind a flag. Nothing built.
- **Model:** default row Tess 4.5 26B A3B on the GPU VM `arcnave-gpu` (idle-stops after 30 min; was down at the last
  install). Pick another row (e.g. Qwen 3.8 Flash) when it is down; the banner follows the picked model.
- **Backup of the tree before the 11-29 fix pass:** `data\backups\pre-fix-20261129.tgz` (+ `.list`) and
  `data\backups\arc-harness.pre-fix-20261129.exe`.

## 2026-11-29 look pass (fonts, answers, project page, toasts, computer-use dock)
Harness tests 353/353 pass (prompt change). UI checked in the browser pane against a fake API and in the installed
window; NOT committed. Sources are in the code comments (proven-fix rule).
- **"+" menu:** no Web, Output or Memory rows. Web is Settings > Capabilities > Web search (takes effect at once; the
  box shows a "Web off" chip that opens Settings). Claude: web search is a Capabilities setting (ha-10684626:16-18).
- **Project page = Claude's project page:** its own message box under the name, its chats under the box, Instructions /
  Files / Memory on the right; "New chat in project" and the chat crumb open this page; "← All projects" sits at the
  start of the window bar (where a chat's back arrow is). A refused first message goes back to the page with its text.
- **Top gap:** Windows pages start 4 px under the 48 px window bar (was 24 px).
- **Right bar:** its X is back on wide windows (file view had no close).
- **Answers:** prompt (prompts_rw.rs FINAL_ANSWER + per-message REPLY_STYLE_NOTE) asks for a "> 💡" takeaway, bold
  key words, numbered steps, bullets, short ## headings, one emoji per heading or key line; look.css draws them as a
  study note (takeaway card, step badges, teal dots, framed tables); answer.js wraps emoji so they pop in and bounce
  on hover/tap (CSS, offline). Owner saw it with Qwen 3.8 Flash ("current work is good"). Refined after: the
  highlighter stroke only under bold of up to 4 words (answer.js .kw; long bold phrases stay plain bold, NN/g), a
  stronger thin band, none inside the takeaway card.
- **Fonts:** Inter replaced. The owner compared four pairs on one answer (`apps\web\brand\font-options-20261129.jpg`)
  and chose Figtree (UI + answers) + Bricolage Grotesque (display); Tamil = Noto Sans Tamil at size-adjust 92 %.
  Catamaran / Anek Tamil (first pick) removed: old-style numbers read badly in maths. OFL, in `apps\web\brand\fonts`.
- **Picture "could not be drawn":** the owner's chat log showed the picture job timed out at 300 s with no round back
  (past pictures 20-35 s, spikes to 265 s). The draw call now streams; no token for 60 s = dropped and sent once more;
  first-token time and stalls are written in the trajectory's rounds (external.rs pic_call). Root cause found by
  reproducing it with qwen3.8-flash: the dashscope template dropped the call's thinking budget (3,000), so the picture
  call thought uncapped. llm.rs build_dashscope now sends it as `thinking_budget`. Same question after the fix: picture
  drawn in 59 s (first token 0.7 s, 6,412 tokens). Tests 354/354. Seen: for a Tanglish question the picture's
  captions came in Tamil script (the model's `lang` choice), not Tanglish.
- **Live picture card:** while a picture is drawn, a card under the answer shows a self-drawing sketch, the step
  (Planning / Drawing · N tokens / Checking it in a browser / Fixing a detail (try N)) and the seconds; the picture
  replaces it. Harness `picture_progress` events (external.rs PicProg) -> bridge `picture.*` -> reducer `run.picture`
  -> runview `renderPicture`. Checked in the real app with "faraday law in illustration": card went Planning ->
  Drawing 1.0k -> Fixing (try 2), interactive picture arrived at 1m36s (that test chat "Faraday's Law Visualized"
  is in the owner's Recents).
- **Answer text around a tool call** is a new paragraph ("lamp.Pedalling" bug; reducer answerBreak). Block gaps after
  lists, tables and the takeaway card fixed (a `margin: 0` cancelled them). First paragraph of a longer answer is
  set as a lead (1.07em).
- **Answer font choices:** Settings > Appearance > Answer font: Modern (Figtree), Reading (Lexend), Legible (Atkinson
  Hyperlegible Next), Classic (serif); live, answer text only.
- **Web on but no search (root cause):** <knowledge> in the system prompt told the model, whatever the switch, to give
  what it knows and "suggest turning Web on"; the per-message Web note spoke only of sandbox hosts. Now <knowledge>
  and the web line search when Web is on (Claude web search tool docs, TOOLS-20-02) and a "[Web search: ...]" note goes
  next to the question (prompts::WEB_SEARCH_WHEN_NOTE). Same question "jolt perplexity ethuku use panranga?" on Haiku
  5.5: before, "turn the Web switch on"; after, 8 sources and a cited Tanglish answer (22 s).
- **Pictures that miss the plan:** PICTURE_SYSTEM said "at most 4" labels in a side column with dashed lines; now every
  object the plan names is drawn and labelled on or beside itself, the moving thing too (Anthropic diagramming
  guidance). "mobile tower ... illustration-oda" on Haiku: Phone, radio waves, Tower antenna, Base station, Fibre link,
  Exchange, Other phone all labelled in place (50 s).
- **"Files: none"** no longer shown: the closing Files line is hidden on screen (the bridge still reads it for download
  cards) and the prompt says never "Files: none".
- **Stop button:** a plain square like the other box buttons, no circle.
- **Message box:** one calm surface everywhere; focus only darkens the edge (no lift, no glow halo).
- **Toasts:** removed where the screen already shows the result (pin, delete, theme, feedback thanks, every memory
  save, reconnect, unqueue, memory on); one at a time; problems show as a light InfoBar with an icon and Close.
- **Computer use:** the window docks to the right edge of the screen, on top, while the agent works, with the "using
  your computer · Stop" bar along its bottom, and goes back to its size after (main.cjs cuDock). NOT tested with a real
  computer-use run.
- Test helper: `.claude\launch.json` "ui-fake" points at a fake API script in a session scratchpad (may be gone).

## 2026-11-29 composer, auto mode, pages, connectors (owner's requests in one session)
Harness tests 353/353 pass. UI checked in the browser pane against a fake API (layout only); installed (above), NOT
committed. Gmail / Drive sign-in NOT tried end to end (needs the owner's Google OAuth client).
- **Auto mode like Claude Code** (`harness\src\automode.rs`, `Mode::Auto`; permission-modes.md:327-356, 444-600): a
  call that would ask is reviewed by one extra model call (the chat's model) that sees the user's messages, the agent's
  non-lookup tool calls and the project instructions, never tool results; allow runs it, block tells the model why;
  3 blocks in a row or 20 in a chat pause auto mode and the user is asked; approving resumes it; no verdict = blocked.
  Edits in the working folder run unreviewed. Ask rules, critical deletes, must-ask tools, `send` / uploaded-document
  deletes still ask the user. Picker "auto" now means this (was bypassPermissions); needs no WSL isolation.
  Not ported: dropping broad allow rules on entering auto, subagent spawn/report review, browser-action review.
- **Composer** (`composer.js`, `composer-tidy.css`): no permission chip (every message sends `auto`); model + effort
  chip under the box on the right; Web is a + menu row with an On / Off sub-menu and a "Web off" chip; Dictate button
  and its code gone, the one microphone is voice mode.
- **Pages** (`page-tidy.css`, `pages.js`): no line under the window bar on Recents / Projects / Artifacts / Scheduled /
  Customize (comet.css border won over harness.css); room above page titles; project star beside the name; project
  cards raised with a bold name; incognito ghost in the window bar's row, left of the window buttons.
- **Connectors**: directory = Gmail, Google Drive (Google's Workspace MCP servers, `gmailmcp` / `drivemcp
  .googleapis.com/mcp/v1`, OAuth with the user's own client ID + secret) and GitHub (token). New page: three service
  cards, "Your connectors" rows, Connect dialogs with steps and the redirect URI. Harness: `oauth.clientId` +
  `client_secret` (secret kept with the sign-in, not in the config; mcp.md:1146-1190), Google `access_type=offline`.
- **Memory**: no on/off switch on the Memory page; Settings > Memory "Memory from chats" asks Pause or Reset when
  turned off (Claude ha-11817273:38-44); the + menu's per-chat Memory row stays (Claude has it).

## 2026-11-29 fix pass: the stability-to-theme audit (owner: "stability to theme ella fix um proven source vechu")
Audit and research of the previous session ("Arcnave app stability, UI/UX research": 62 code findings + 25 verified
web claims). Four agents, one area each; every change has a source comment in the code. Tested on scratch ports,
NOT in the real app window, NOT installed, NOT committed.
- **Harness** (`harness\src`): H1 own log `<data>\debug\harness.log` (UTC time, level; start, 5xx, model retries, run
  end, panics; 10 MiB then `.1`) — Claude Code per-session debug log. H2 panic hook + a crashed run ends as an error,
  not "[stopped by the user]" (`applog.rs`, `api.rs` JoinError::is_panic, `Orchestrator::on_crashed`) — Agent SDK
  `error_during_execution`, Rust std. H3 all 475 lock unwraps recover from poisoning (`PoisonError::into_inner`).
  H8 chat state `sync_all` before rename. H9 command output kept bounded in memory (head + tail, same truncation
  text) — Claude Code `BASH_MAX_OUTPUT_LENGTH`. `llm_requests.jsonl` (4.4 GB, from Nov 7) is no longer written
  (`fixes.full_trace` off) and rotates at 200 MB if turned on; not deleted.
- **Desktop** (`apps\desktop`): H4 harness / bridge / adapter restart on exit, at most 3 within 60 s, then "failed"
  (`local.cjs` supervise; UI toast in `main.js`) — Electron crash-reporting tutorial. crashReporter local dumps only
  (`uploadToServer: false`) + bounded reload on renderer crash. U6 sender check on folder / vm / theme / power IPC.
  U5 CSP header `object-src 'none'; base-uri 'self'; frame-ancestors 'none'` (a script-src would also block the
  artifact previews' inline scripts, which inherit the page's policy — tested). X1 plain start-up error text; dead
  Python-harness fallback removed (60 s less splash). T11 title bar colours read from `theme.css`. U9 `*.bak*` /
  `*.old*` kept out of the installer. X8 version passed to the page (`arcnaveDesktop.version`).
- **Web UI** (`apps\web\harness\js`): U1 `boot-guard.js` — a module that fails to load shows "Arcnave could not
  start: <error>" + Try again instead of the logo forever. U3 long chats (300 answers: 36.7 s -> ~5-7 s). U4
  listener leak. U7 dialog pattern for lightbox / voice (`modalKeys`), menu checkbox / radio roles. X2 live answers
  keep reconnecting (1-15 s backoff) and a 409 THREAD_BUSY re-attaches. X3 no `navigator.onLine` send block.
  X4 textbook-era labels -> general ("Library", "Web"). X6 every delete uses the styled dialog, focus on Cancel.
  X8 version in Settings > About.
- **Theme** (`theme.css` + the 6 sheets, `THEME.md`, `sheet.html`): T2 composer / answer colours from tokens, the
  focus ring shows (dark 2.2 -> 4.53:1). T3 placeholder 3.33 -> 4.97:1. T4 one 2 px `--focus-ring`, focus distinct
  from hover. T5 THEME.md matches the motion code. T6 old token passes folded in, dark aliases one value. T7 5 unused
  tokens removed. T8 `--color-on-brand`, field borders >= 3:1. T10 forced-colors block, targets >= 24 px, dead
  `.ds-*` removed. T11 `sheet.html` loads the app's sheets. Sources: WCAG 2.2 (1.4.3, 1.4.11, 2.4.7, 2.5.8), MDN.
- **Tests:** harness `build.sh test` 353 passed, 0 failed, 1 ignored (with the other session's auto-mode work in the
  tree); UI: 19 modules parse, 204 named imports resolve;
  desktop browser 73/73, chrome-extension 30/30, main integration 32/32 (+6 new checks) on a scratch port; Playwright
  before/after screenshots light / dark / forced colours.
- **Not done, with the reason:** H5 step / wall caps and H6 retries / timeouts — already Claude Code's documented
  values (no main-loop cap, 10 retries, 10 min; 600K token budget, subagent maxTurns 30). T1 `@layer` migration and
  T9 font sizes — no visual baseline yet / design choice. H11 removing `fixes.*` off-paths, H12 CI + clippy, U2 UI
  smoke test, U8 empty catches, X5 Tamil UI, X7 composer density (owner: "wait") — larger work, not started.

## Owner decisions open
- **Fallback model** (H7): `llm.fallback_models` is empty, so a VM preemption mid-answer has no fallback (Claude Code
  `--fallback-model` is opt-in). Which row, if any?
- **Chat retention** (H10): Claude Code deletes transcripts after `cleanupPeriodDays` (30 days default); Arcnave keeps
  everything (data\harness ~800 trajectories). Turn on, and how many days?
- **Old files:** 208 backups ~3.2 GB (`apps\desktop\dist` old installers 2.67 GB, `tools\arc-harness` old exes 522 MB)
  and the 4.4 GB `llm_requests.jsonl` — delete?
- **Auto-update / crash upload** (X8): electron-updater on the NSIS target needs a download and a hosted feed.
- **OS reduced motion** is ignored by design (6 `@media not all` blocks); WCAG 2.3.3 expects it honoured.
- **Dark switch knob** white on teal = 2.47:1 (owner's white knob).
- **Real-window check** of everything above, after install.

## Still open from earlier (details in the history file)
- Forget in spoken Tamil 5/8 on Qwen3.8-Flash-Next (memory tool); no proven fix.
- GAIA val 132/165, TB 2.1 61/89 on the Rust harness (2026-11-26); BACKLOG M / L items and owner items.
- Not checked in the real window: browser pane, computer use, voice mode, OAuth sign-in, tray, memory notice,
  deck preview, approvals in Auto.
