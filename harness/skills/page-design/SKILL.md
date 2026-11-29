---
name: page-design
description: Load before writing any new HTML page or restyling one - a web page, game, interactive tool, dashboard, canvas animation, three.js 3D scene, chart page or landing page. Sets the design direction and the rules a page must follow to run in Arcnave's page panel.
metadata:
  arcnave-depends: frontend-design
---

# Page design

Use this for a new page, or for a restyle the user asked for. An edit to an existing page keeps its look, its colours
and its theme code; only the panel rules below apply to it.

## 1. Decide the treatment and the look before writing

- **Pick the treatment from the ask.** Designing is always part of the job; how far to go depends on the page.
  - A plan, a memo, a demo, a study sheet or a quick tool gets a working treatment: polished, with real type
    hierarchy, considered spacing and a proper palette, but no giant hero and few flourishes.
  - A landing page, a game, a showcase scene, or an app or tool the user will keep or share gets the editorial
    treatment in section 3.
  - When unsure, make a well-composed page. Over-designing is the bigger risk.
- **Respect what already exists.** Before choosing anything, look in the user's folder for a design system: a tokens
  or theme file, a stylesheet the other pages share, colours or fonts written in a README or notes file. Apply it when
  it exists. The order is always: the user's own words, then the project's existing system, then your choices.
- **Ground it in the subject.** If the subject is not clear, settle one concrete subject, its audience and the page's
  single job. Take the look from the subject's own world (its materials, tools, terms). Put at least one detail on the
  page that only this subject would have, as content and not ornament: its real units and scales, its document
  conventions, its terms of art. Use real content; never lorem ipsum.
- Follow the frontend-design skill (it loads with this one) for the direction, the type, the palette and motion. Where
  this skill and frontend-design differ, this skill wins inside Arcnave.

## 2. Craft rules for every page

**Type**
- When nothing in the ask or the subject calls for other faces, Inter for text and Space Grotesk for headings are
  safe defaults for a working page; an editorial page chooses its own pair.
- Keep running text near 65 characters a line. Set a type scale and keep to it. Give headings
  `text-wrap: balance`, body text comfortable line spacing, and any uppercase label a little letter-spacing.
- Use `font-variant-numeric: tabular-nums` wherever digits line up in columns.

**Colour**
- Choose the neutrals on purpose. A pure mid-grey looks unconsidered; a grey leaning slightly toward the accent's hue
  looks intended. White or near-black grounds are fine when chosen, not inherited.
- If the accent clashes with the ground, move it toward a neighbouring hue or lower its saturation; do not swap it for
  another colour.

**Layout**
- Lay out groups of siblings with flex or grid and `gap`, not margins on each element (margins collapse or double).
- Give a flex or grid child that holds running text, code or a table `min-width: 0` so long content wraps or scrolls
  inside it instead of widening the page.
- Give images and any `aspect-ratio` box `max-width: 100%`; give nothing a `min-width` wider than the screen. Only
  tables, diagrams and code may be wider, each in its own `overflow-x: auto` box.
- Set the side gutter with `padding-left` / `padding-right` and the vertical padding with `padding-block`; a `padding`
  shorthand on the same element silently resets the gutter.
- Use relative units for type and spacing.

**Repeated items**
- Cards in a row, label/value lists and badges on sibling items share the same edges, baselines and inner padding,
  and a recurring element sits in the same place on each.
- Let content set a container's height. Pick a column count the items fill: nothing stretched over empty space, no
  item alone in a last row. Text that can outgrow its box wraps or scrolls inside it; clipped text is a bug.
- Border, fill, radius and shadow each mark something as a separate object: use them by role, on the element that
  needs setting apart, not on every block. Open with big-number tiles only when those numbers are the point.

**Charts**
- Place marks, ticks and labels with one scale, and label only values the chart actually reaches.
- Colour chart text and lines from the theme variables so they read in light and dark.
- Keep marks, labels and edges clear of one another and inside the drawing; in SVG leave room in the `viewBox` for
  the outermost labels and give every shape an explicit `fill`.
- A page whose job is a chart, graph, dashboard chart, stat tile or sparkline: also load the chart-design skill and
  follow it (form, palette and checker, labels, hover, table view).

**Diagrams** (flows, architectures, state changes, before and after)
- Draw only when a picture shows how something works faster than a sentence would; otherwise write the sentence.
- Show the mechanism: the path data or a request takes, the boundary it crosses, what moves. A row of boxes that
  only name the parts adds nothing to the text.
- Comparing options: draw them side by side and make the difference visible (the step, link or store each one adds
  or removes). Draw as much as the choice depends on, no more.
- Label every arrow with what it does ("sends marks", "checks every 30 s"). A legend only for a style that repeats.
- One flow direction: left to right for a process, top to bottom for layers. Align boxes to a grid with even gaps.
- Hand-written inline SVG with plain shapes first; a library only for real layout work. Set `viewBox` to fit the
  drawing and let CSS scale it (`max-width: 100%; height: auto`); scroll sideways only if labels would get too small.
- Strokes, text and arrowheads in `currentColor` or theme variables, so they read in light and dark; one accent hue
  for the one part the point is about. Arrowheads from a `<marker>` in the same SVG's `<defs>`, never images.
- Labels of a few words at about 11-13px; sentences go in a `<figcaption>` under the drawing.
- Wrap it in a `<figure>`; give the `<svg>` `role="img"` and a `<title>` (or `aria-label`) that states what it shows.
  Keep the SVG self-contained: no script, style or `foreignObject` inside, ids referenced only within it.

**Dashboards and tools** (pages that are scanned and operated, not read top to bottom)
- Summary before detail.
- Show state in form as well as in numbers (a pill, a chip, a coloured stripe) so what needs attention shows at a
  glance. Good / warning / critical colours are separate from the accent.
- Give sparklines and small charts the same care as type: an area fill, a faint grid, a marked last point.
- Controls look clickable.

**Complete at rest**
- Everything meant to be read is visible once the page loads, with no scroll needed to trigger it. A section may
  animate in, but from a visible state; never leave content at `opacity: 0` waiting for a scroll observer.
- Size a hero to its content, not to `100vh`; a full-height opener pushes the rest out of the first view.
- A tool opens in a working state: the user's real data where it exists, otherwise example rows or a filled sample,
  marked as examples and never presented as the user's own figures.

**Build cleanly**
- Close every element, double-quote attributes, give keyboard focus a visible state, respect
  `prefers-reduced-motion`, and give every form control a stable `id`.
- Watch for overlapping elements, rules that cancel each other, and fonts that silently fall back.
- Draw generative or decorative graphics with canvas or WebGL, not long hand-written SVG paths.
- A diagram on its own (flowchart, sequence, timeline) can be a `.mmd` Mermaid file instead of a page: the panel draws
  it. Inside an HTML page there is no built-in Mermaid; draw it with SVG or a library.

**Words on the page**
- Write from the user's side: name things by what people recognise, not how the system is built.
- Active voice; a button says exactly what happens, and the message after it uses the same word ("Save" -> "Saved").
- Errors say what went wrong and how to fix it, without apology.
- Short, plain sentences. Avoid em-dash asides, "not X, but Y" framing, colon-then-reveal lines, scare quotes around
  made-up labels, and stock phrases.

**Title**
- The `<title>` is the page's name in the panel and the tab: a short noun phrase, usually two to four words,
  specific enough to pick this page out from many others. A page that answers one question may use that question.
- When the user already calls the thing by a name, use that name.
- Stop at the name: no explanation after a dash or colon, and never a bare category ("Dashboard", "Game", "Notes").
  When shortening a title that pairs a name with a generic word, keep the name. Keep the title the same across edits.

## 3. When the ask is editorial

- Write a short design plan before the code, into the file itself as the `:root` block at the top of the `<style>`:
  4-6 named colour variables, font variables for at least two roles (a display face used with restraint, a body face,
  a utility face if needed), and a one-line comment above them naming the layout idea. Build every colour and type
  choice from those variables.
- Check the plan against the subject before building. If any part reads like the default you would give any similar
  page, change it in the plan. Do not narrate this in the reply.
- Open with the most characteristic thing in the subject's world, let the type treatment itself be memorable, use one
  orchestrated moment of motion rather than many, and put the boldness in one place with everything around it quiet.
- Match the execution to the idea: a maximal direction needs elaborate work; a minimal one needs exact spacing, type
  and detail.

## 4. Rules the page must follow (Arcnave's panel)

The page runs in the app's side panel inside a locked frame with a strict content policy. Break these and the page
fails without a visible error.

**Files and loading**
- **One file.** All of the page's own CSS and JS inline; images as `data:` URIs or drawn with canvas/SVG. No
  `fetch`, XHR or WebSocket to any host, no remote images, no iframes, `<object>` or `<embed>` of other sites.
- **Libraries.** With Web off, the only library that loads is three.js from
  `https://cdn.jsdelivr.net/npm/three@0.170.0/` (`build/three.module.js`, addons under `examples/jsm/`), through an
  import map; the app serves it from this computer. With Web on, scripts and their stylesheets may also come from
  cdnjs.cloudflare.com (preferred), cdn.jsdelivr.net/npm/, unpkg.com, cdn.tailwindcss.com and code.jquery.com.
  - Pin every URL to an exact version (`react@18.3.1`, `react/18.3.1/...`), never `react`, `react@18` or `@latest`.
    Pick a version at least two weeks old; one you already knew is old enough.
  - Load a library with one `<script src>` of its UMD build (it defines a global), placed before the inline script
    that uses it. Do not paste a library's source into the page or hand-write a stand-in.
  - Use a library only when it does real work for the page; most pages need none.
- **Fonts.** With Web on, take the typefaces from Google Fonts (headings, labels and controls included), chosen as
  frontend-design says, rather than leaving the page in system fonts; every face you name needs its stylesheet:
  `<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Name:wght@400;700&display=swap">`.
  - A face from anywhere else must be inlined as an `@font-face` with a `data:` URI.
  - Give every face a fallback stack: with Web off, the fallback is what shows.
- **Size.** Keep the file under 16 MB; embedded images count.

**What the frame allows**
- **Forms** work as page controls: handle `submit` in script with `preventDefault()`. A real submission has nowhere
  to go, so never point `action` at a site or a `mailto:`.
- **Copy buttons** work when `navigator.clipboard.writeText` is called inside the click handler. Catch a rejection
  and fall back to selecting the text. Reading the clipboard never works; the user's own Paste (`paste` event) does.
- **Links.** A real `<a href="https://...">` opens in the user's browser when clicked. Scripted `window.open` returns
  `null`, so always use real links. `mailto:`, `tel:` and other app links do nothing here: show the address or number
  as selectable text (a copy button helps) and never say a message was sent. `#name` links jump within the page.
- **No browser dialogs.** `alert`, `confirm`, `prompt` and `print` do nothing: build confirmations into the page and
  never offer a Print or Save as PDF button. A link cannot download a file.
- **Click first.** Sound, full screen and pointer lock start only from a click or key; catch failures and show a short
  hint such as "Click for sound".
- **No device access.** Camera, microphone, location and screen capture are refused. Take photos, audio and data as
  files instead: file inputs, drag and drop and `FileReader` work.
- **Workers.** Web Workers from `blob:` URLs work; service workers, shared workers and WebRTC do not.
- **localStorage** (and `sessionStorage`) work for small per-user conveniences: a remembered tab or filter, a
  collapsed section, a draft. localStorage of a page in this chat is kept on this computer between openings;
  sessionStorage lasts while the page is open. Either can come back empty, so the page must render correctly without
  it.
- **Data that must last, and the model.** A page made in this chat also has, after the user allows it once:
  - `window.storage.get(key, shared)`, `.set(key, value, shared)`, `.delete(key, shared)`, `.list(prefix, shared)`:
    text kept by the app for this page (up to 20 MB). `shared` true is one space for the page; false is the user's
    own space.
  - `window.arcnave.complete(prompt)`: asks the chat's model and resolves to its text answer; about 20 calls a
    minute at most.
  - Use these for records the user adds or changes over time (a tracker, a log, a quiz score history) and for pages
    that ask the model something. Both are promises; show a state while they run and handle refusal.

**Look and fit**
- **Theme.** The page follows the app's light/dark setting through `prefers-color-scheme`.
  - Define every colour as a CSS variable on a bare `:root` first.
  - Redefine only those variables under `@media (prefers-color-scheme: dark)`, with `color-scheme: dark` there so
    form controls and scrollbars follow.
  - Style components through the variables, never with a literal colour that reads in one theme only, and give
    `body` an explicit background from a variable.
  - A dark-first design mirrors this: dark values on `:root`, light ones under `(prefers-color-scheme: light)`.
  - Give the second theme the same care as the first; do not just invert it, and keep the accent readable on both.
  - A page that commits to one look on purpose (a neon arcade screen) may skip the dark block, but still sets the
    background and every colour itself, plus `color-scheme: dark` on `:root` if the look is dark.
- **Width.** It must work at 400px wide and in the panel beside the chat, with no sideways page scroll: a side
  gutter of at least 16px, flex/grid rows that wrap or stack, wide tables or code in their own `overflow-x: auto` box.
- **Full-screen scenes.** A full-screen canvas or scene uses `html, body { height: 100%; margin: 0 }` (not `100vh`)
  and resizes with the window. In three.js, update the camera aspect and `renderer.setSize` on resize, and cap
  `setPixelRatio` at `Math.min(devicePixelRatio, 2)`.

## 5. Write it, check once, no loops

- Write the whole page in one `write` call.
- The page runs in the app's panel, not in the sandbox. Do not try to open it in bash (there is no browser there, and
  the sandbox cannot reach the CDNs), and do not retry variations of a check.
- If a page-checking tool is in your tools, look at most once, make one pass of fixes, and stop. A page that charts
  real numbers should take that look and spend it on the chart.
- A page whose point is logic (dates, money, scoring, parsing) may get one more check: one run of a pure function on a
  sample input, or one syntax check of its script. Nothing more.
- When the page throws an error in the panel, the app sends that error with the user's next message; fix it then.
- When the user reports something visibly broken (a clipped column, unreadable text, a control that does nothing),
  fix that, look at most once more, and save once.

## 6. The reply

The user sees the page in the panel, so do not describe what it shows. Reply with at most one plain sentence about
the page or its design (no colour codes or font names unless the user asks), then the controls only if they are not
obvious (keys, a click for sound). Do not say the page works unless you saw it run, and do not explain where or how
pages run.
