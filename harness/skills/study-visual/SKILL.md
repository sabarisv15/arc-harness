---
name: study-visual
description: For a school student's doubt in any subject (Classes 8-12, Tamil Nadu, Tamil or English, incl. Tanglish) - answer with one real-life example from the student's life plus one short animated explainer (plays like a video, with steps, subtitles and a control to play with). Use this skill whenever a student asks a study doubt (why / how / what is) or asks to animate or picture a concept. Not for greetings or charts of the user's data (chart).
compatibility: no scripts; the picture is written straight into the final answer as a widget fence
---
# study-visual (real-life example + video-like explainer)

Sources: Claude's custom visuals in chat (support 13979539; docs/anthropic-rules/09 APP-23) and the inline-visual
rules Claude is given (route on the verb; draw the mechanism; give the picture the control the real thing has; text
goes in the answer, not in the drawing; pre-styled controls and colour classes; layout checks); Manim, the tool behind
3Blue1Brown-style explainer videos (a scene = steps played one after another, each with a run time); video-player
conventions (play-pause, chapter scrubber, subtitles under the picture). The app runs the picture in a locked sandbox
and supplies the player, the styled controls and the colours (web/js/widgetkit.js), so write bare tags.

## What every study-doubt answer contains (in this order)
1. The explanation, in simple words, in the student's language (Tanglish asker -> Tamil script answer). If textbook
   pages were used, cite them as usual.
2. **Real-life example:** one paragraph that starts with "Real-life example:" (Tamil: "அன்றாட உதாரணம்:"), from a
   Tamil Nadu student's everyday life (home, school, bus, kitchen, farm, market, festival, cricket, phone), that says
   HOW the example shows the idea. Not the question's own situation again; pick a new one.
3. **One picture** as a fenced block (below), then 2 to 4 sentences: what to watch for while it plays, and one thing
   to try with the control afterwards ("set the speed to 60 and replay"), with the same numbers as the picture.
4. Optional: one short "Remember:" line for the exam.
The example and the picture are your own, not from the textbook; never say they come from the book.

## Plan it like a 30-second explainer video (before writing code)
- **The one idea.** What must the student see that words cannot show? Usually an invisible quantity or a hidden
  cause: the body still moving while the bus stops, current the same all round the loop, the land heating faster
  than the sea. That is the "aha" step; build the video around it.
- **3 to 5 steps**, 2-4 s each (total 8-15 s): set the scene -> the cause happens -> the effect, with the hidden
  quantity made visible -> back to normal or "now try it". Each step has one subtitle line (under 90 characters) that
  says what is happening now, in the answer's language. The subtitles carry the story; the drawing carries the motion.
- **The hidden quantity as a live readout**: 1-3 `.stat` cards under the picture that change while it plays
  (bus speed 40 -> 0 km/h next to "Your upper body: keeps going"). Numbers come from the formula in the explanation,
  rounded for display (`Arcnave.fmt(x, 1)`); never invent per-unit figures you cannot derive.
- **One control the real thing has** (speed, voltage, angle, season): moving it updates the picture at once and the
  next replay uses it. Route on the verb:

| The doubt asks | Steps show | Control |
|---|---|---|
| "why / how does X work" (a mechanism) | the thing itself, simplified, with the moving part animated | slider for the one quantity that changes it |
| "what happens when / if" (cause and effect) | before -> cause -> after in the same scene | slider or `.seg` toggle for the cause |
| a process or a cycle (digestion, water cycle, mitosis, a history sequence) | one step per stage; for a cycle set `loop: true` | tap a stage to jump (`film.seek`) |
| a relation between numbers (Ohm's law, speed-time, interest) | the quantity picture with live `.stat` readouts | sliders for the inputs |
| parts of something (cell, flower, heart, map) | the drawing builds up part by part, one step per part | tap a part to ask about it |
| comparing two things | both side by side, same scale, played together | `.seg` toggle |
For a tiny idea with nothing to control, an animated `widget:svg` (no script) is enough.

## Format A (preferred): ```widget:html
Order: the `<svg>` first, then the `.stats` cards, then the `.ctl` controls, then one `<script>` last. No `<style>`
block is needed; at most a few lines for something the kit lacks. Under 10 KB.

The app gives you (do not restyle them):
- Bare `<button>` (pill), `<button class="primary">`, `<input type="range">` (brand track, live fill), `.seg` (a
  segmented toggle: buttons inside, the chosen one gets class `on`), `.ctl` (a control row: `<label>`, the input,
  `<span class="val">`), `.stats` > `.stat` > `<span class="k">label</span><span class="v">value</span>`.
- SVG text classes: `t` (14 px), `ts` (12 px, secondary), `th` (14 px bold). Every `<text>` gets one; never below 12 px.
- SVG colour classes on a shape or on the `<g>` that directly holds the shapes: `c-green`, `c-sky`, `c-marigold`,
  `c-terracotta`, `c-jamun`, `c-gray` (light fill + darker outline; text inside takes the dark shade); add `solid` for a
  filled shape (people, dots). They switch for dark mode by themselves. Colour = meaning: warm (marigold, terracotta)
  = energy, heat, force, active; sky = water, air, cool; green = living, plants; gray = structure. 2-3 colours per
  picture. No gradients, shadows, emoji, images.
- `class="arr"` (a line), `class="leader"` (dashed label line), `class="flow"` (marching dashes for current, wind,
  water: add to a path with `arr`), `class="ask"` (a tappable part).
- `window.Arcnave`: `film(...)` (below), `place(el, {x, y, r, ox, oy, s, o})` (move / rotate about ox,oy / scale /
  opacity, in SVG units), `label(el, text, {side})`, `text(el, s)`, `lerp(a, b, p)`, `ease(p)`, `fmt(n, digits)`, `ask(question)`.

The player (do not draw your own Play button, progress bar or captions; the app adds them under the picture):
```
var film = Arcnave.film({ after: '#pic', loop: false, scenes: [
  { dur: 3, say: 'The bus and you move together at 40 km/h', at: function (p) { /* set the picture for progress p */ } },
  { dur: 3, say: function () { return 'Brakes on at ' + speed() + ' km/h'; }, at: function (p, raw) { ... } },
  ...
]});
slider.addEventListener('input', function () { film.redraw(); });
```
- Keep the return value: `var film = Arcnave.film(...)`, then `film.redraw()`.
- `at(p, raw)` must SET the whole state for that moment (positions, angles, readouts, and the opacity of anything
  that appears or fades: start it at 0 in the first step) from p alone: p goes 0 -> 1
  eased (`raw` is linear: use it for steady motion; `ease: false` on a scene makes p linear too). The player calls every
  earlier step's `at(1)` first, so seeking backwards and forwards always shows the right picture. Never use
  `setTimeout`, `setInterval` or your own `requestAnimationFrame` loop; never count frames.
- It plays by itself once the picture is on screen, offers pause, seek, replay and 0.5x speed, and starts paused for
  reduced-motion users. `film.seek(seconds)`, `film.play()`, `film.redraw()` are there for your controls.
- For a gentle loop that needs no steps (a spinning fan, flowing water), CSS `@keyframes` on transform or opacity
  inside `@media (prefers-reduced-motion: no-preference)`, about 2-10 s per loop.

Make it look like the real thing (students asked for real-life pictures):
- A real scene, simplified: ground and sky for outdoor scenes, the object's real shape and parts (a bus has a body,
  windows, a door, a headlight, wheels with hubs; a person has a head, body, arms and legs; a leaf has a stalk and
  veins; mountains rise from the land, the sea has a wavy top). Recognisable at a glance, still flat shapes.
- Physical scenes use the colours the real thing has, as fixed hex (Claude's rule for physical-colour scenes: sky
  `#cfe8f7`, sea `#3d8fd1`, land `#c9a66b`, grass `#7cb35a`, forest hills `#4f8a55`, road `#5f6b67`, skin `#c98a5e`),
  never mixed with the `c-*` classes inside the same scene; `c-*` classes are for diagrams, arrows and labels.
- Put things where they really are relative to each other: west on the left, north at the top; the Western Ghats
  run along the west coast between the Arabian Sea and the land; the Bay of Bengal is east of Tamil Nadu. If you are
  not sure where something is, leave it out of the picture rather than guess.
- Name things with `Arcnave.label(el, 'மேற்குத் தொடர்ச்சி மலை', {side: 'top'})` (sides: right, left, top, bottom): it
  places the label beside that element with a leader line, so a label can never sit on the wrong object. Call it after
  the element is drawn (and again in `at()` if the element moves). Hand-placed `<text>` only for a title-like line.

Drawing rules (Claude's inline-visual guidance):
- `<svg id="pic" viewBox="0 Y 680 H" role="img">` with `<title>` and `<desc>` first. Width is always 680; set Y and H to
  hug the content plus about 20 px (no empty band above or below). Everything inside x 20-660.
- Draw the mechanism, not a poster: flat shapes (rect, circle, a path of at most ~6 segments). The picture should make
  sense with the labels removed.
- Only the kit's class names exist (listed above); any other class does nothing. A line or path needs `class="arr"`
  (or a stroke); a path with no fill is drawn as an outline.
- Parts that belong on a wire, pipe or road sit exactly on it: write the coordinates of the path's corners first and
  place every bulb, meter and switch on a segment between them. For dots moving along a path use the browser's
  `path.getTotalLength()` and `path.getPointAtLength(d)`; never parse path data yourself.
- **Nothing may hide anything.** Text never sits on a shape's edge, a line or another label: keep 8 px of clear air;
  put labels in empty space beside the object with a `leader` line, all on one side. At most 5 labels, at most 4 words
  each. Moving parts must stay inside the viewBox at every p of every step (check the extreme slider values) and must
  not cover a label. People or objects inside a container are drawn on top of it (later in the source).
- Tap to ask: up to 4 parts can call `Arcnave.ask('What does the stomata do?')` (answer's language, under 120
  characters). The app puts the question in the message box; the student sends it.
- It runs offline in a sandbox: no external scripts, fonts, images, `fetch`, storage, cookies, forms, popups, `alert`,
  links or `position:fixed`.
- The labels, subtitles and numbers must agree with the explanation and add no new facts. Use only Tamil words you
  are sure of; when unsure, use the English term in brackets after a simple Tamil one.

## Format B (no script): ```widget:svg
One `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 680 H" role="img">` with `<title>`, `<desc>`, flat shapes,
colours for a white background, text `#1d2422` with `font-family="sans-serif"`, and a slow (about 10 s) looping CSS
`@keyframes` (transform/opacity, inside `@media (prefers-reduced-motion: no-preference)`) or SMIL `<animate>`. Never
`<script>`, `<foreignObject>`, `<image>`, `<use>`, `<a>`, `href`, event attributes or `url()` other than `url(#id)`.

## Look at it once before you send (Claude Code checks UI work with a screenshot)
When `check_page` is available: write the fragment exactly as it will go in the fence to
`/work/scratchpad/picture.widget.html` (the `.widget.html` name makes check_page open it inside the app's kit) and call
`check_page` on it once. If it reports an uncaught error, a label on the wrong object, or something cut off, fix that
and check once more; then put the same fragment in the answer. At most two checks: do not keep polishing. Without
check_page, read your script once for unclosed brackets.

## Check before you send
- [ ] The example is from a student's real life and says how it shows the idea.
- [ ] Exactly one picture; its fence is closed; every tag is closed.
- [ ] 3-5 steps, 8-15 s in all; each subtitle says what is happening now; the "aha" step shows the hidden quantity.
- [ ] Every `at()` sets the full state from p (no timers); the control calls `film.redraw()`.
- [ ] viewBox width 680, hugging the content; no label touches a shape, line or another label at any step.
- [ ] Every number shown is computed from the explanation's formula and rounded; it matches the text.

## Example (shape only; write your own for each doubt)
User: bus brake pottaa yen munnadi saayurom?
Answer (Tamil): explanation of inertia of motion; "அன்றாட உதாரணம்: சைக்கிளில் வேகமாக வந்து..."; then a
```widget:html block: a bus with a passenger standing inside and road dashes that scroll; `.stats` "பேருந்தின் வேகம்"
and "உங்கள் மேல் உடல்"; a speed slider 10-60 km/h; `Arcnave.film` with 4 steps: (1) moving together at v km/h, (2)
brakes on: the floor stops the feet, bus speed falls to 0, (3) the upper body keeps going forward (the aha step, a
forward arrow fades in), (4) standing up again, "try 60 km/h"; tapping the passenger asks "நிலைமம் என்றால் என்ன?";
then 2-3 sentences: "பேருந்து நிற்கும்போது வேக அட்டையைப் பாருங்கள்... பிறகு 60 km/h வைத்து மீண்டும் ஓட்டுங்கள்".
