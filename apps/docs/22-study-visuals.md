# Study doubts: real-life example + animated / interactive picture (2026-11-04)

Owner request (Tanglish): every student doubt, in any subject, must connect to a real-life example and must carry an
animated SVG illustration; then "more intelligent and interactive". Target (owner, 2026-11-04): only the **Arcnave
desktop app** (`desktop/` Electron + the harness at `D:\arcnave-local`), answering with **Qwen3.8-Flash-Next** (vLLM
on VM arcnave-train-v4, docker qwen38-tp1, reached through the harness: `config.desktop.yaml`, tunnel 127.0.0.1:18000).
The old student chat (`arcnave serve`, `web/` answer pipeline) is not the target: the changes first made there were
reverted on the owner's OK (see the end).

What the desktop app loads: `desktop/main.cjs:41` serves `web/` (dev: the repo's `web/`; packaged: `resources/web`,
from `desktop/package.json` extraResources). Entry `web/harness/index.html` -> `harness.css`, `js/main.js` ->
`js/answer.js`, `js/composer.js`, which import `web/js/markdown.js`, `web/js/sse.js`, `web/js/svgpicture.js`,
`web/js/sandbox.js`. It does not load `web/index.html`, `web/app.css`, `web/js/message.js`, `chat.js` or `i18n.js`.

## What was built

| Piece | Where | Source (CLAUDE.md: proven methods) |
|---|---|---|
| When and how the model answers a study doubt (example paragraph, route-on-the-verb picture choice, controls, tap-to-ask, sandbox limits, checklist) | `D:\arcnave-local\harness\skills\study-visual\SKILL.md` | Claude custom visuals in chat (support 13979539, `docs/anthropic-rules/09` APP-23-01/04/05/06) and the inline-visual rules Claude is given (draw the mechanism, give the picture the control the real thing has, 680-wide viewBox, `role="img"` + title/desc, few labels in clear space, transform/opacity animation under reduced-motion). Loaded on demand like Claude's visual guidance (read_me before the first visual). Not in SYSTEM: two harness tests keep SYSTEM role-free ("student" must not appear). |
| `widget:html` (interactive) in the desktop UI | `web/js/sandbox.js`, used by `web/harness/js/answer.js` | claude.ai runs interactive visuals as model HTML in a sandboxed iframe with a CSP. Here: `sandbox="allow-scripts"` only (opaque origin), CSP `default-src 'none'` first in the document, height and `arcnaveAsk(text)` the only messages accepted, checked against the frame's window. Same sandbox design as the raw mode's (`web/js/message.js`). Owner chose this over declarative widgets only (2026-11-04), reversing "no model HTML in the harness UI". |
| Tap-to-ask | `sandbox.js` -> `arcnave:ask` event -> `web/harness/js/composer.js` | Claude's `sendPrompt` from inside a visual (APP-23-06). Safer variant: the question is put in the message box, the user sends it. |
| `widget:svg` (animated, no script) | `web/js/svgpicture.js`, used by `answer.js` | Shown as `<img>` from a data: URL: SVG "secure animated mode" (W3C SVG Integration) runs SMIL/CSS animation, no script, no fetch (how GitHub/Wikipedia show untrusted SVG). Pre-check rejects script/link-like markup, DOCTYPE/entities, bad XML, no viewBox, > 16 KB. Failure = visible note. |
| Labels | `svgpicture.js`, `sandbox.js` | "Animated / Interactive picture · made by Arcnave · not from your textbook" (Tamil too) (CLAUDE.md "label what is not from the book"). |
| Mock runs for UI checks | `scripts/harness_mock.py` ("doubt", "olichearkkai", "interactive", "broken") | for `cd desktop; npm run mock` |

## Verified
- `uv run pytest -q`: 183 pass (after the revert).
- Harness `python -m unittest discover -s tests -t .`: the same 17 failures as before the change (Windows-env tests:
  VLM ingest, parsers, API checks), no new ones; the skill passes the skill-layout and catalog-size tests.
- **Desktop app** (`cd desktop; npm run mock`, Electron) on `scripts/harness_mock.py`, with screenshots:
  - "photosynthesis doubt ..." (English) and "olichearkkai na enna? doubt" (Tamil): example paragraph + animated
    leaf SVG with the English/Tamil label; frames differ (it moves).
  - "... doubt broken" (an SVG with `<script>`): the note "The picture for this answer could not be shown."
  - "bus brake pottaa yen munnadi saayurom? interactive doubt": `widget:html` bus with Play and a speed slider; at
    60 km/h Play brakes the bus and the passenger leans forward; tapping the passenger put "What is inertia of
    motion?" in the message box (not sent).
- After the revert: all changed JS files pass `node --check`; `ui_preview.py` and `harness_mock.py` import.

## Not verified
- **No real model run.** The VM (Qwen3.8-Flash-Next) is stopped and was not started (owner's OK needed). Whether
  the model loads `study-visual` for every doubt, follows the format, and how good / correct its pictures are is
  unmeasured. Planned check: 3 subjects x formal / informal Tamil / Tanglish on the desktop harness, then count
  answers with an example, a valid picture, a working control.
- Cost on Flash-Next: not measured. A `widget:html` is roughly 2-4K output tokens; at the ~250 tok/s decode measured
  elsewhere that is on the order of 10-20 s extra, plus one more agent turn (~15 s) for `load_skill`. Estimate only.
- The sandbox's isolation was probed earlier in the browser (raw mode, `ui_preview.py raw` "probe"); not re-probed
  inside Electron with the new `arcnaveAsk` bridge.
- The model's picture labels are not fact-checked: the harness streams the answer straight to the UI.
- Dark mode of the desktop picture card: not checked.

## Real-model check (Qwen3.8-Flash-Next, 974K YaRN window, 2026-11-04 night)
Pictures from the owner's two electric-dipole chats and from test doubts on a separate harness (`D:\arcnave-compare\t9_visual`),
rendered with the real `svgpicture.js` / `sandbox.js` in Chromium: all drew with no console errors.
| Doubt | Picture | Logic | Problems |
|---|---|---|---|
| electric dipole (Tanglish) | html, q / d sliders, E field, Play | p = q·d in 10⁻¹¹ C·m right; the dipole turns to line up with E | the follow-up answer said the q slider moves the charges apart (only d does) and used மின்காந்தப்புலம் for electric field; garbled Tamil; comb written as "முடிக் கத்தி" |
| what is electric dipole (English) | html, q / 2a / θ sliders, Play | p = q·2a = 3.00×10⁻¹¹ C·m and τ = pE sinθ = 5.20×10⁻⁶ N·m right | the installed (old) app showed no picture, so the model "fixed" its code for 175 s; the re-sent answer had no real-life example |
| bus brakes | html, speed slider, Play | lean grows with speed; after the timing change a 10 s run in 4 captioned stages | — |
| ஒளிச்சேர்க்கை | html, light slider | O₂ : glucose = 6 : 1 | the per-minute numbers are invented |
| current in a circuit | html, voltage slider, switch | I = V/R, electrons − to + | Tamil labels wrong (விலக்கை, மின்ககவு) |
| sky blue | html, sun-altitude slider | path 1/sin(alt); red sky at low sun | — |
| பருவமழை | html, seasons | land/sea heating, wind turns in the NE monsoon | 421 s of self-debugging with check_page; garbled Tamil |
| electric dipole, after the timing change | html, sliders only | — | no animation; shows p = 2.4×10⁻⁸ where the text (right) says 2.4×10⁻⁷ C·m |

Timing change (owner, 2026-11-04: "1 s is too short, 10 s would be easier to follow"): `SKILL.md` now asks for a ~10 s
Play run in 2-4 captioned stages, ~10 s loops, and 2-3 s transitions for slider changes, plus a checklist line.

The installed desktop app (`C:\Program Files\Arcnave`, built 2026-11-01) has none of this: it shows the fences as
nothing/raw text. The 2026-11-04 build (`desktop\dist\Arcnave-Setup-0.1.0.exe`) has the renderers and the navigation fix.

## Reverted (old UI only, owner OK 2026-11-04)
Removed by hand (these files are not in git): `src/arcnave/illustrate.py`, `tests/test_illustrate.py`; the picture
step, labels and fence-typing in `src/arcnave/server.py`; the compulsory-example wording in `answer.py`
(`EXPLAIN_PROMPT`, `GENERAL_PROMPT`); the `illustrate*` settings in `config.py`; the fixture line in
`tests/test_server.py`; the canned picture in `scripts/ui_preview.py`; the svg/sandbox hooks in `web/js/message.js`
(its own raw-mode sandbox restored), the `drawing` phase in `web/js/chat.js`, the picture CSS in `web/app.css`.

## Sandbox navigation fix (2026-11-04)
Found in review: the interactive picture's iframe (`web/js/sandbox.js`, `sandbox="allow-scripts"` + CSP) blocked
`fetch`, but the model's script could still navigate the frame itself (`location.href = "https://..."`); the CSP does not
cover a frame's own navigation, and `desktop/main.cjs` guarded only the main frame (`will-navigate`). A loaded outside
page would keep the same `contentWindow`, so it could also post `arcnaveAsk` text into the message box.
Fix (`desktop/main.cjs`, `will-frame-navigate`; Electron security checklist "Limit navigation"): an opaque-origin
(sandboxed) frame may load only `about:srcdoc`; other subframes only the app's own origin.
Check: mock scenario "doubt escape test" (`scripts/harness_mock.py`, `ESCAPE_HTML`) tries https, `data:`, `file:` and the
backend URL in turn. Electron 44 on the mock, via the DevTools frame list:
- without the fix: the iframe went to `https://example.com/?escape`;
- with the fix: it stayed `about:srcdoc` through all four tries; a same-origin preview iframe still loaded and an
  outside iframe added by the page stayed `about:blank`.

## Video-style player and picture kit (2026-11-05)
Owner (Tanglish, 2026-11-05): the pictures look old-school, are not smooth like One UI, information gets hidden, and
should feel like watching a video, pushing the model's intelligence more.
Found on the 2026-11-04 real-model pictures (rendered in `D:\arcnave-compare\t9_visual`): browser-default buttons and
sliders, 12-13 px labels drawn on top of shapes (monsoon: sea and mountain labels over the drawing), stage captions
inside the SVG, a passenger drawn inside a filled bus, and nothing moves until Play is pressed.

| Change | Where | Source |
|---|---|---|
| Picture kit put in every `widget:html` frame before the model's markup: brand-coloured pre-styled `button`, `range` (live fill), `.seg`, `.ctl`, `.stats/.stat` readout cards; SVG classes `t/ts/th`, `c-green/sky/marigold/terracotta/jamun/gray` (+ `solid`), `arr`, `leader`, `flow`, `ask`; colours read from the app's tokens, so dark mode follows the app | `web/js/widgetkit.js` (`kitCss`, `KIT_JS`), `web/js/sandbox.js` (`theme()`) | Claude's inline-visual host: pre-styled form elements ("write bare tags"), colour-ramp classes on SVG shapes with automatic dark mode, transform/opacity animation, reduced motion |
| `Arcnave.film({scenes:[{dur, say, at(p, raw)}]})`: steps played in order (eased), subtitles under the picture, chapter scrubber (seek / drag / arrow keys), play-pause-replay, 0.5x speed, Space, autoplay once 60 % in view (IntersectionObserver), paused start under reduced motion; seeking replays every earlier step's `at(1)` so the state is always right; frame step capped at 0.1 s so a hidden page does not jump | `web/js/widgetkit.js` | Manim scene timeline (steps with run times); HTML5 video / YouTube player conventions (chapters, subtitles outside the picture, muted autoplay in view); Material 3 easing curves |
| Picture card: 20 px rounded card, soft label chip | `web/harness/harness.css` | Claude's card tokens (rounded card, hairline border) |
| Skill rewritten: plan a 30 s explainer (one "aha" idea, 3-5 steps of 2-4 s, a subtitle per step), show the hidden quantity in live `.stat` cards from the explanation's formula, one real control, use the kit (no own Play button / captions / timers), Claude's layout checks (viewBox 680 hugging the content, 8 px clear air round text, labels on one side with leaders, moving parts never cover labels), Tamil words only when sure | `D:\arcnave-local\harness\skills\study-visual\SKILL.md` (old copy: session scratchpad `SKILL.v1.md`) | as above |
| Mock bus picture rebuilt on the kit (scrolling road, braking pitch, brake light, speed cards) | `scripts/harness_mock.py` `BUS_HTML` | reference example |

Verified (2026-11-05): `node --check` on the JS; the kit script parses; `uv run pytest -q` 183 pass; harness unittest
the same 17 known Windows-env failures, none in skills. In the browser pane (harness mock UI and a test page using the
real `sandbox.js` at 720 px): the bus picture autoplays, subtitles change per step (1/4 to 4/4), the speed cards go
40 to 0 km/h, seek into step 2 plus the slider at 60 km/h redraws (31 km/h, bigger lean), replay icon at the end, light
and dark both readable. Bug found and fixed in testing: the subtitle could stick on step 1 because its fade used a
timer that background frames throttle; now set at once with a CSS fade-in.
Not verified: inside the Electron app itself (the browser pane ran the same files); old model pictures keep their own
inline styles (only the slider changes), so the gain needs the new skill.

### Real-model check of the new skill (Qwen3.8-Flash-Next, 2026-11-05, `D:\arcnave-compare\t10_film`)
Separate harness on :47950 (`t7/start_harness.sh t10 ...`), same model and config, three doubts; pictures rendered
with the real `sandbox.js` + kit.
| Doubt | Wall | Used the kit | Result |
|---|---|---|---|
| f1 bus brake (Tanglish -> Tamil) | 47 s | film with 4 steps, Tamil `.stat` cards, slider, tap-to-ask | **script syntax error** (three `stats(...)` calls missing `)`), so no player and no motion; no `say` subtitles |
| f2 series circuit (English) | 37 s | film with 4 steps, 3 ammeter cards (0.20 A = 6 V / 30 Ohm, right), voltage slider, switch | physics text right; drawing broken: invented class `gray` (default black fill covered the circuit), nested `c-gray` (black text on meters), wire stops before B3/A2/A3, own path-data parser, glow circles never faded in, `Arcnave.film.redraw` called on the function |
| f3 monsoon (Tamil) | 193 s | film with 5 steps, Tamil subtitles, 3 cards (land 42 C, sea 28 C, 14 hPa), slider | renders well, labels clear of the drawing; numbers not fact-checked |

Fixes from this check (kit, absorbs model slips; skill, new rules):
- Kit: paths and polylines with no `fill` are outlines, lines with no `stroke` get one (Claude's guidance: "connector
  paths need fill=none"), both at zero specificity so colour classes still win; colour classes reach nested groups
  (CSS variables inherit, Claude's guidance names this nesting trap); `Arcnave.film.redraw()` etc. also work on the
  function; the subtitle bar hides when no step has `say`.
- Script errors: the kit reports the first error to the app, which shows a note under the picture with an
  "Ask to fix it" button that puts the error into the message box (the student sends it). Source: Claude artifacts
  show the error with a "Try fixing" button that sends it to Claude.
- Skill: keep `var film`; `at()` sets opacity of anything that fades; only kit class names exist; parts sit exactly on
  their wire / pipe / road; use `getPointAtLength`, never parse path data.
After the kit fixes, f2 shows the circuit, bulbs and meters readable (the geometry mistake remains: model-side), f1
shows the Tamil error note with the fix button. Not re-run on the model after the skill additions; "Ask to fix it"
reaching the message box is not checked in the app (same `arcnave:ask` path as tap-to-ask).

### Real-life look, label helper, picture self-check (2026-11-05, second run `D:\arcnave-compare\t10_film2`)
Owner: pictures should look like real life; many things are wrong (Western Ghats label drawn over the sea); the bus
example did not work at all.
Changes:
- Kit `Arcnave.label(el, text, {side})`: the label is placed beside the element's bounding box with a leader (Claude's
  leader-line rule; d3-annotation anchors a note to its subject), so it cannot land on the wrong object.
- Skill: real scene parts and fixed real-world colours for physical scenes (Claude's physical-colour-scene rule),
  west-left / north-up and "leave it out rather than guess" for places, `Arcnave.label` for names, and one look with
  `check_page` before sending (at most two checks).
- Harness `check_page` picture mode: a `*.widget.html` file is opened inside the kit
  (`harness/tools/widget_kit_head.html`, exported by `scripts/export_widget_kit.mjs`) and the vision check also looks
  for misplaced or cut-off labels (Claude Code verifies UI work with a screenshot). Picture mode uses the file's own
  folder as the root, because `/work/scratchpad` is outside `/work` on the desktop.
- `web/js/markdown.js`: a doubled Tamil pulli (seen 7 times in f3 of the first run) is shown as one.
Results (same model and doubts; harness on :47951; headless screenshots via `page_probe.py`):
| Doubt | Wall (1st -> 2nd) | Checks | Picture |
|---|---|---|---|
| f1 bus (Tanglish) | 47 -> 118 s | 2 | **works now**: yellow bus with windows, door, headlight, road and sky; braking, lean, forward arrow, cards 40 -> 0 km/h; the "உங்கள் மேலுடல்" label sits on the bus stripe, away from the person |
| f2 circuit (English) | 37 -> 132 s | 4 (over the limit of 2) | clean: every part on the wire, moving dots, three equal 0.20 A cards; left its check file in the work folder, not the scratchpad |
| f3 monsoon (Tamil) | 193 -> 203 s | 2 | Western Ghats now on the land at the west coast with their label; Arabian Sea west, Bay of Bengal east; land drawn orange (not a real colour), sun cut at the right edge, second hill unlabelled |
Still wrong, not fixed by any picture change: the Tamil text is heavily garbled (f3: "ஏறபாடுறதா", "ஆணையா", "இட்லி
வர்ட்டி", "சிமனி"), and "6.5 °C per km" is the still-air lapse rate, not the ~10 °C/km of rising dry air. The
pictures are not fact-checked against the textbook: the desktop harness has no textbook search.

### Simplified to a small cartoon (owner, 2026-11-05)
Owner: "widget vanthu cartoon animation, konjam smart avlo than, over engineering pana vendam". The skill
(`D:\arcnave-local\harness\skills\study-visual\SKILL.md`, 151 -> ~75 lines) now asks for:
- **Default `widget:svg`**: one cartoon (rounded shapes, thick dark outline, flat real colours, simple faces) that
  animates the one hidden idea (the "smart" part), about a 10 s loop with a pause at the aha moment, at most 3 labels,
  under 4 KB, no script. Shown as an image by `web/js/svgpicture.js`.
- **`widget:html` only when one slider really helps** (a relation between numbers): the same cartoon, one range
  control and a small redraw script. No `Arcnave.film` storyboard, subtitles or `.stat` cards are asked for any more;
  the kit (`web/js/widgetkit.js`) stays in the app, so older answers still render.
- Answer text: explanation, the real-life example, the picture, one or two sentences on what to watch.
Check: a hand-written cartoon in the new format (bus braking, 2.5 KB) passed `checkSvg` (ok, animated, Tamil) and
rendered in the mock UI: the road moves for 6 s, then the passenger tips forward with an arrow and the label, then
stands up again. Not yet run on the real model (the VM is stopped).

### Real-model check of the cartoon skill (Qwen3.8-Flash-Next, 2026-11-05, `D:\arcnave-compare\t11_cartoon`)
Ten doubts, fresh chat each, separate harness (:47931), rendered with the app's own renderers in
`t11_cartoon/gallery/gallery.html` (copy of `web/`). All 10 answers: one picture, a real-life example paragraph,
render check ok and animated; 9 cartoon `widget:svg`, 1 `widget:html` slider (Ohm's law, the case the skill names).
Loops are 10 s. Wall time 39-127 s, mean 90 s.
| Doubt | Picture | Verdict |
|---|---|---|
| c01 bus brake (Tanglish) | cartoon bus, passenger at the door | ok |
| c02 photosynthesis (Tamil) | smiling sun, rays, CO2 bubbles into the leaf, O2 / உணவு | ok |
| c03 sky blue / red sunset (EN) | short noon path vs long sunset path, blue dots scattered out | right idea, diagram rather than a scene |
| c04 water cycle (Tanglish) | sun, sea, land, cloud, vapour up, rain down | **Tamil labels misspelt** (ஒடுங்கதல், மழைபபொழிவு); example paragraph muddled |
| c05 heart (Tamil) | smiling heart, blue side to lungs, red back and to body | correct, best of the set |
| c06 Ohm's law (Tanglish) | battery, resistor, electron dots, voltage slider | slider works: 4 V -> 1.00 A, 12 V -> 3.00 A at 4 ohm; **answer text has 18 soft-hyphen characters in place of pulli** |
| c07 moon phases (Tanglish) | moon circling Earth, lit side towards the sun | right, but the phase as seen from Earth is not shown; label close to the moon |
| c08 sea breeze (Tamil) | sinking air over sea, wind to land, rising air over land | physics right; main label garbled ("கடலூறு காறு" for கடல் காற்று) |
| c09 circle area (Tanglish) | 8 slices rearranged into a near-rectangle, πr by r | smart, right; slice shapes odd, overlap mid-animation |
| c10 demand and price (EN) | seesaw: buyers arrive, price tag ₹40 -> ₹80 | smart metaphor; empty band at the top, "Price" label on the beam, 5 KB (over the 4 KB guide) |
Still open: Tamil spelling (3 of 6 Tamil answers), six answers start with a line about reading the skill
("study-visual skill ஐ படிக்கிறேன்") that a student should not see, and no check compares picture text with the answer.

## Interactive again, no seconds (owner, 2026-11-06)
Owner, looking at an electromagnetic-induction answer in the app: "watch for la seconds vara vendam, aprm interactive
ah venum". On 2026-11-05 evening the study-visual skill had been replaced by a rule in the system prompt
(`VISUAL_EXPLAIN` in `D:\arcnave-local\harness\harness\prompts.py`, flag `fixes.prompt_visual_explain`): one
script-free `widget:svg` loop plus a numbered "watch for" list, which the model wrote with time stamps ("0:06-0:30").
Changes (harness only; the installed app build of 2026-11-05 11:36 already has all three renderers and the kit):
- `VISUAL_EXPLAIN` rewritten. Sources: PhET design guidelines (the learner moves the thing) and Mayer's segmenting
  principle (learner-paced steps instead of one continuous clip). A doubt gets (1) a Lab simulation (```widget:lab)
  when one of the 10 fits, else (2) one ```widget:html block: svg, an optional slider row, and a script that builds an
  `Arcnave.film` step player (3-6 steps, one caption each in the user's language; Play / Pause, tap a step, 0.5x).
  The answer text has no "watch for" list and no seconds; one line says what to try.
- Stop hook `harness/scripts/picture_stop_hook.py`, wired in `config.desktop.yaml` `hooks.Stop` (Claude Code hook
  protocol: exit 2 + reason keeps the agent working; `stop_hook_active` lets it block once). Reproduced bug: 2 of 3
  induction answers ended "the picture is below, press Play" with no picture (finish "stop", no tool call).
  Test: `tests/test_picture_stop_hook.py` (4 tests pass).
- The example in the prompt now shows svg, slider row and script in that order, with the slider read in `at(p)`.
  Reproduced bug: the straw answer's script used `#muslider`, which it never wrote, so the whole picture failed.

### Real-model check (Qwen3.8-Flash-Next, `D:\arcnave-compare\t14_interactive`, separate harness :47933)
| Doubt | Before the two fixes | After |
|---|---|---|
| e01 electromagnetic induction (Tanglish) | picture 1 of 3 | picture 3 of 3 (step player, slider: turns / speed); the hook ran on all 3 and let them pass |
| e02 Ohm's law (Tanglish) | Lab `ohms_law` | - |
| e03 photosynthesis (Tamil) | Lab `photosynthesis` | - |
| e04 seasons (Tanglish), e06 lever (Tanglish) | step player, renders | - |
| e05 straw in water (EN) | player broken (missing slider element) | 1 run renders with slider; 2 runs lost to tunnel resets (ConnectionRefused on :18000); see below |
No answer text contains seconds or time ranges. All rendered pictures ran without a script error in the app's own
sandbox (gallery `t14_interactive/gallery`, Playwright shots in `t14_interactive/shots`).
Still wrong (drawing quality, not fixed): labels overlap or are cut at the edge in 1 of 3 induction pictures; the
straw picture puts "raised 39 px" in a label; the player shows its own clock ("0:17 / 0:17", `web/js/widgetkit.js`,
needs an app rebuild to hide). The model sometimes ignores "no tools for the picture": it loads `tamil-terms` and
greps its glossary (an approval prompt on the desktop), and one straw run wrote a file and asked to `rm` it. The test
re-used one work folder per doubt at first, so one run edited the previous run's file; later runs used fresh folders.
