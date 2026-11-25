# Arcnave desktop UI/UX audit + premium plan (2026-11-25)

Owner's ask: "page break scroll pana, ella drop down um system default theme ah iruku, dark theme la words not visible,
find all bugs in UI and UX ... premium features like Claude, Perplexity, ChatGPT ... plan for implementation".

**What was audited:** the UI the installed app runs (`C:\Program Files\Arcnave`, served on :47861). Its files are
byte-identical to `apps/web` at git HEAD 27e3e42 (checked file by file). The working tree also holds an unshipped
"nature" pass (`nature.css` + edits in dialogs/main/pages/runview.js) from another session; that is NOT what the app
runs and was not audited. A copy of HEAD was served against the test bridge (:47867 → harness :47911, Sonnet 5.5) at
1400×880 and 900×700, light and dark, and two real test chats were run to reproduce the streaming bugs.

Sources: the competitor catalogue with a URL for every line is `apps/docs/ui-ux-research-20261125.md` (official help
centers / release notes; `[secondary]` marks the rest). Where none of the three apps documents a behaviour, the row
says so and names the standard tool or spec used instead (CLAUDE.md "proven fixes only").

Severity: **P0** = owner-reported or hides content, **P1** = clearly wrong, **P2** = polish.

## A. Bugs found (all reproduced in the browser unless marked "code")

| # | Sev | Where | What happens | Cause | Fix and its source |
|---|-----|-------|--------------|-------|--------------------|
| B1 | P0 | Chat while working ("page break scroll") | Scroll up while a run works: the task-list card and the "Working…" line stay glued to the bottom of the thread and cover it. Text above the card is cut mid-line ("Updated the task list" / owner's "Thought for 2m 58s"), the last plan row is cut under the live line, and the ↓ button sits on the card. Same as owner screenshot 1. | `comet.css:636-637, 680-681`: `.plan-card` `position: sticky; bottom: 38px`, `.act-head` `sticky; bottom: 0`, inside the scroller, no reserved room. | Claude Cowork: plan first, then "progress indicators" in a Progress panel (support.claude.com/en/articles/13345190); scroll rules from MUI Chat docs (mui.com/x/react-chat/behavior/scrolling). Fix: no sticky inside the scroller. One slim status row docked just above the composer (outside the scroller) shows "Step 2 of 4 · Raw materials ›", opening the full list; the full list also lives in Details → Plan (already there). Jump button above that row. |
| B2 | P0 | Settings → Theme / Answer font / Text size | Native `<select>`: on Windows Electron the popup is the OS list (white box, Windows-blue highlight). In Dark the options inherit the light text colour on that white popup → "System" and "Light" invisible (owner screenshot 3). | `dialogs.js:147` native select; `harness.css:1004` styles only the closed box. | None of the three documents its dropdowns. Spec: WAI-ARIA APG Radio Group (3 choices) / Listbox pattern for keyboard; reuse the app's own popover (the model picker is already one and looks right in both themes). |
| B3 | P0 | Text the model writes between tool calls | Run 1 ("4-step task list, two paragraphs per step"): the 8 paragraphs never showed. They were folded inside "Updated the task list ›" as a small inner scroll box among 9 identical rows; the answer only said "I wrote two paragraphs for each step". | The text did not arrive as a `narration` notice, so `runview.js segments()` put it inside a step group. Run 2's short notes did show. Root cause (harness event type vs UI) still to confirm. | The rule `runview.js:577` already cites (Claude Code transcript: notes to the user stay in the chat, only steps fold). Fix at the source + a test with text and tool calls in one message. |
| B4 | P1 | Details → Sources | 5 `web_search` calls ran, the answer says "open the NASA fact sheets listed in the search results", but Sources = 0 and no list is shown. | web_search hits are not turned into sources. | Perplexity source list + labels (perplexity.ai/help-center/en/articles/20260806-understanding-source-labels); ChatGPT search sources (help.openai.com/en/articles/9237897). |
| B5 | P1 | Task list across turns | Turn 2's list kept turn 1's 4 finished rows (Plan 4/9 → 9/9). | Root cause to confirm (model rewrote old rows, or UI merges). | Claude Code TodoWrite sends the whole list each time; Cowork's Progress panel shows only the current exchange [secondary, claudeissues.com/issue/93910]. Show the current turn's list only. |
| B6 | P1 | Answer end | When the answer finishes, its last lines and the action row sit under the composer fade; you have to scroll. | the action row mounts after the last follow step. | use-stick-to-bottom (already cited at `main.js:305`): one more `scrollToEnd` after the action row mounts while `S.stick` is true. |
| B7 | P1 | Theme switch | For about 1 s after switching theme, labels are near-invisible (measured 1.1:1 contrast) while colour transitions run. Part of "dark theme la words not visible". | `harness.css:1269` transitions `color` / `background-color` on 30+ selectors. | next-themes `disableTransitionOnChange` (a standard tool): turn transitions off for one frame while `data-theme` changes. |
| B8 | P1 | Narrow window (≤ 900 px) | The Details panel opens over the chat by itself. | the open state carries over when the panel becomes an overlay. | No official doc from the three; standard responsive drawer practice (closed by default when it overlays). Needs owner OK. |
| B9 | P2 | Opening a chat | Header shows "New chat" and the composer chip "Model · Medium" for ~1 s before the real title / model. | placeholder text before data. | Not documented by the three; show a skeleton instead of wrong text. |
| B10 | P2 | Customize → Skills | Raw folder names ("algorithmic-art", "docx"), model-facing descriptions ("Use this skill whenever the user wants…"), one wrench icon for all. | file names used as titles. | ChatGPT `$` skills / Perplexity Skills marketplace show named skills (research §4, §2). Title-case names + one human line. |
| B11 | P2 | Activity rows | One turn showed 9 identical "Updated the task list" rows. | each todo write is its own row. | Same Claude Code folding rule as B3 ("Ran 2 commands, read a file"): repeated task-list writes fold into one row. |
| B12 | P2 | Long tables | A 6-column table scrolls sideways inside the column, no copy/expand. | — | Not documented by the three. Low priority. |
| B13 | P2 | Shortcuts | Correction after reading the code: Ctrl+K search, Ctrl+Shift+O, Ctrl+/ already existed. Missing: Ctrl+N, Ctrl+B, find in chat, size keys, actions in Ctrl+K; Ctrl+Shift+C was listed but had no handler. | — | ChatGPT desktop: Ctrl+K command menu, Ctrl+N / Ctrl+Shift+O new chat, Ctrl+B sidebar, Ctrl+Shift+M model, Ctrl+/ shortcuts page, Ctrl+F find in chat, Ctrl +/−/0 font size (learn.chatgpt.com/docs/reference/commands). |

**Checked and fine:** text contrast in light and dark on chat, Settings (all 6 tabs), Projects, Artifacts, Customize,
Search and the model picker (automatic WCAG 2.2 scan, 0 failures once animations settle); every icon button has a name;
no click target under 24 px; scroll-follow lets go as soon as you scroll up (no yanking) and the ↓ button works.
So "dark theme la words not visible" = the native dropdown popup (B2) plus the theme-switch fade (B7).

## B. Premium plan (phased; each phase ships alone via `npm run dist` + reinstall on the owner's word)

**Phase 0 — one decision first.** The unshipped "nature" pass in the working tree edits the same files (it already
swaps the Settings selects for a segmented control). Either finish/ship it first and build on it, or set it aside and
build on HEAD. Building on both at once would mean two writers on the same files.

**Phase 1 — fix what hides content (B1, B2, B3, B6, B7). ~1 day.** CSS + `runview.js` / `main.js` / `dialogs.js`,
plus the harness side of B3. Check: the two test prompts above, scrolled up mid-run, both themes, 1400 and 900 wide.

**Phase 2 — trust and sources (B4, B5, B11 + research #1, #3, #4).**
- Numbered inline citation chips with a hover card (title, site, snippet) and an "N sources" button opening Details →
  Sources; Perplexity-style labels for textbook / government / academic sources (Perplexity help 20260806).
- Thinking block: collapsed by default with live timer and a one-line summary (Claude extended thinking,
  support.claude.com/en/articles/10574485).
- Plan: "Completed N of M steps" row, current turn only (Claude Cowork; ChatGPT release notes).

**Phase 3 — answer and composer (research #5–#9, #11, #14, #15).**
- Retry keeps versions with ‹ 1/N › arrows; editing a past question makes a branch (ChatGPT release notes;
  Claude teardown [secondary]).
- Thumbs-down asks for a reason; read aloud; export answer as PDF / Markdown / DOCX (Perplexity thread help).
- Queued messages shown above the composer with Send now / edit / delete (Perplexity Computer, ChatGPT desktop
  "Follow-up behavior"). The app already queues with Ctrl+Enter; this makes the queue visible and editable.
- Select text in an answer → "Ask about this" quote chip in the composer (Claude release notes, Perplexity side chat).
- Long paste becomes a chip; paste/drag images (ChatGPT, Perplexity file uploads).
- Dictation with live transcript (ChatGPT, Claude) — needs an offline speech model: owner's OK for the download.

**Phase 4 — navigation and keyboard (B13 + research #12, #18, #19).** Ctrl+K command menu that also searches chats
(filters: chats / files / projects), Ctrl+/ shortcuts page, Ctrl+N new chat, Ctrl+B sidebar, Ctrl+F find in chat,
Ctrl +/−/0 text size, pin chats, table of contents for long chats (ChatGPT, 2026-06-08). Source:
learn.chatgpt.com/docs/reference/commands, help.openai.com/en/articles/10056348.

**Phase 5 — desktop app (research #16, #17).** Notification when a long task finishes (never / only in background /
always) and a small Activity list (running / needs your OK / done) — learn.chatgpt.com/docs/notifications. Global
quick-ask hotkey window with screenshot attach — Claude quick entry (support.claude.com/en/articles/12626668).

**Phase 6 — accessibility (research #20).** Answer finished announced through an `aria-live` region, Escape steps out
one level and focus returns where it came from, reduced motion respected everywhere (the claude.ai screen-reader audit
[secondary] lists exactly these gaps; WAI-ARIA APG dialog pattern).

Not proposed (no source or out of scope): custom accent-colour themes (ChatGPT has them, but the owner chose one
theme), floating pets, Comet-style browser control.

## C. What was built (2026-11-25 night, owner: "complete all phases")

Not installed: the app still runs HEAD until `npm run dist` + reinstall. The bridge change goes live on the next app
start even without a reinstall (the app runs `bridge/harness_bridge.py` from the repo), so install both together.
`nature.css` is no longer linked (the owner has not approved that palette); its small JS edits stay. All new CSS is in
`apps/web/harness/premium.css`. Tested on a private stack (own harness :47913, bridge :47869 with the new code, UI from
the working tree, Sonnet 5.5), light + dark, 1400 and 900 px wide.

| Item | Done | Checked how |
|------|------|-------------|
| B1 sticky task list / live line | no sticky; ↓ button becomes "Step 2 of 4 · …" / "Working" pill while a run works | scrolled up mid-run: plan + live line `position: static`, pill text "Step 7 of 7 · Search: Jupiter" |
| B2 dropdowns | segmented radio groups (from the nature pass) + readable `<option>` colours everywhere | Settings: System/Light/Dark, Classic/Modern, Small/Default/Large |
| B3 hidden text | cause: the model wrote it in its *thinking* (backend map). Thinking is now one block per model call in place, opens full height (no 220 px inner scroll), group label says "Thought, …" | reducer check: 3 calls → 3 blocks; group label "Thought, searched the web 3 times, updated the task list" |
| B4 web sources | bridge turns web_search hits into numbered sources (kind `web`): cards with title + site, "+N more", Details list opens the page | 3 searches → cards "Io: Facts - NASA Science · science.nasa.gov", +27 more |
| B5 old task rows | **not changed**: the harness keeps the todo list per chat like Claude Code's TodoWrite; the model chose to keep old rows | — |
| B6 end of answer | content shrinking is no longer taken as the reader scrolling up | gap 0 px after finish, action row above the composer |
| B7 theme fade | transitions off for one frame on theme change | 0 contrast failures 80 ms after switching |
| B8 narrow panel | Details closes when the window drops under 1200 px | 1400 → 900: panel closed |
| B9 placeholders | grey bars instead of "New chat" / "Model"; model list retries after a fresh sign-in | chip showed blank before the fix after sign-in |
| B10 skill names | from the nature pass (title case) | — |
| B11 repeated rows | consecutive task-list updates fold into one | — |
| Phase 3 | Regenerate keeps old answers as ‹ k/N › versions (bridge `versions`), thumbs rating saved on the message, Read aloud (system voices), Save answer as Markdown / PDF, select text → "Ask about this" quote, queued messages Edit / Remove | versions 2/2 + thumbs survive reload; quote put "> …" in the box; Markdown file built with sources; PDF frame reached print() |
| Phase 4 | Ctrl+K lists actions too; Ctrl+N, Ctrl+B, Ctrl+F find (CSS highlights, Enter / Ctrl+G next), Ctrl + / − / 0 size, Ctrl+Shift+C copy last answer, questions list button from 3 questions | find "venus" 11 matches; Ctrl+B, Ctrl+N, zoom 1.1 → reset |
| Phase 5 | Notifications Off / In background / Always; taskbar flash when an answer ends in the background; Quick ask shortcut Ctrl+Alt+Space (Settings → General → System, off by default) | **not tested**: needs the Electron app; Electron's single-instance lock means it can only be tried after install |
| Phase 6 | "Answer ready" / "Stopped" announced (role=status), `aria-busy` on a working answer, focus ring on buttons | DOM checked |

Not done, and why: edit → branch (the bridge deletes the tail on edit; keeping branches needs a bigger change), dictation
(needs an offline speech model download = owner's OK), screenshot capture in quick ask (Electron desktopCapturer +
permissions), OS-level reduced motion (owner decided 2026-11-18 that motion stays on by default), "Read aloud" for
Tamil needs a Tamil voice installed in Windows.
