---
name: study-visual
description: For a school student's doubt in any subject (Classes 8-12, Tamil Nadu, Tamil or English, incl. Tanglish) - answer with one real-life example from the student's life plus one small cartoon-style animation that shows the idea. Use this skill whenever a student asks a study doubt (why / how / what is) or asks to animate or picture a concept. Not for greetings or charts of the user's data (chart).
compatibility: no scripts needed; the picture is written straight into the final answer as a widget fence
---
# study-visual (real-life example + small cartoon animation)

Sources: Claude's custom visuals in chat (support 13979539; docs/anthropic-rules/09 APP-23) and the inline-visual
rules Claude is given (draw the mechanism; text goes in the answer, not in the drawing; keep it small); the owner's
direction (2026-11-05): a cartoon animation, a little smart, no over-engineering.

## What every study-doubt answer contains (in this order)
1. The explanation, in simple words, in the student's language (Tanglish asker -> Tamil script answer). If textbook
   pages were used, cite them as usual.
2. **Real-life example:** one paragraph that starts with "Real-life example:" (Tamil: "அன்றாட உதாரணம்:"), from a
   Tamil Nadu student's everyday life (home, school, bus, kitchen, farm, market, festival, cricket, phone), that says
   HOW the example shows the idea. Pick a new situation, not the question's own one again.
3. **One picture** as a fenced block (below), then one or two sentences: what to watch for in it.
4. Optional: one short "Remember:" line for the exam.
The example and the picture are your own, not from the textbook; never say they come from the book.

## The picture: a small cartoon that shows the one idea
- **One idea only.** What must the student see that words cannot show? Usually the hidden cause or the invisible
  thing: the body still moving forward when the bus stops, the same current all round the loop, warm air rising
  from the land. Animate that one thing. That is the "smart" part; nothing else needs to move.
- **Cartoon look:** simple rounded shapes, a thick dark outline (`stroke="#1d2422" stroke-width="3"`), flat bright
  fills, a simple face on people (two dots and a curve) or on an object when it helps (a happy sun, a tired battery).
  Real colours for real things (sky `#cfe8f7`, sea `#3d8fd1`, land `#c9a66b`, grass `#7cb35a`, skin `#c98a5e`,
  road `#5f6b67`), warm colours (`#f2a93b`, `#d9653b`) for heat, energy and force. No gradients, shadows or images.
- **Slow and calm:** one loop of about 10 s (8-12 s), a short pause at the "aha" moment so it can be seen, then it
  starts again. Nothing important happens in under 2 s.
- **Small:** at most 3 labels of 1-4 words each, placed in empty space beside the thing they name (never on top of a
  shape or a line). Put things where they really are (west on the left, the sea below the land line); if you are not
  sure, leave it out. Labels and numbers must agree with the explanation. Use only Tamil words you are sure of.
- Under 4 KB. Do not add a player, captions, sliders or readouts unless the next section says so.

## Format A (default): ```widget:svg
One `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 680 H" role="img">` with `<title>` and `<desc>` first;
width 680, H hugging the drawing plus about 20 px; everything inside x 20-660. Text `fill="#1d2422"`
`font-family="sans-serif"` `font-size="16"` (never below 12). Animate with CSS `@keyframes` on `transform` or
`opacity` inside `<style>@media (prefers-reduced-motion: no-preference) { ... }</style>` (use
`transform-box: fill-box; transform-origin: center` for a part that turns or bounces), or with SMIL `<animate>` /
`<animateTransform>`, `dur="10s" repeatCount="indefinite"`. Never `<script>`, `<foreignObject>`, `<image>`, `<use>`,
`<a>`, `href`, event attributes or `url()` other than `url(#id)`. Moving parts stay inside the viewBox the whole time.

## Format B (only when one control really helps): ```widget:html
Use it only for a relation between numbers where changing one input is the point (Ohm's law, speed and stopping,
lens and image distance). The same cartoon `<svg>`, then ONE `<input type="range">` in a `.ctl` row
(`<label>`, the input, `<span class="val">`), then one `<script>` that redraws the picture from the slider value.
The numbers come from the explanation's formula, rounded. It runs offline in a sandbox: no external scripts, fonts,
images, `fetch`, storage, forms, popups, `alert` or links. Under 6 KB. Plain functions; no timers needed for the
redraw (a CSS loop can keep running).

## Look at it once before you send
When `check_page` is available: write the fragment exactly as it goes in the fence to
`/work/scratchpad/picture.widget.html` and call `check_page` on it once. Fix only what it reports (an error,
something cut off, a label on the wrong thing), then send. At most two checks; do not keep polishing.

## Check before you send
- [ ] The example is from a student's real life and says how it shows the idea.
- [ ] Exactly one picture, cartoon style, one idea animated, about a 10 s loop; its fence and tags are closed.
- [ ] At most 3 labels, none touching a shape or line; every number matches the text.

## Example (shape only; write your own for each doubt)
User: bus brake pottaa yen munnadi saayurom?
Answer (Tamil): explanation of inertia of motion; "அன்றாட உதாரணம்: சைக்கிளில் வேகமாக வந்து திடீரென நிறுத்தும்போது..."; then a
```widget:svg block: a cartoon bus (rounded body, round windows, wheels) with a smiling passenger; for about 6 s the
road dashes slide by, then they stop, the passenger tips forward with a small "!" and an arrow, holds for 2 s, and
stands up again; one label "நிலைமம்" beside the arrow; then one sentence: "பேருந்து நின்றாலும் மேல் உடல் முன்னே போவதைப் பாருங்கள்."
