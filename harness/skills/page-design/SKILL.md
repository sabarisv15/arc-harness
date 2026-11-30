---
name: page-design
description: Load before writing any new HTML page or restyling one - a web page, game, interactive tool, dashboard, canvas animation, three.js 3D scene, chart page or landing page. Sets the design direction and the rules a page must follow to run in Arcnave's page panel.
metadata:
  arcnave-depends: frontend-design
---

# Page design

Use this for a new page, or for a restyle the user asked for. An edit to an existing page keeps its look, its colours
and its theme code; only the panel rules (part C) apply to it.

Three parts. **A** is how to work the request, step by step: follow it in order, every time. **B** is the craft rules
and **C** the rules of Arcnave's page panel; the steps in A send you to them.

## A. How to work a page request

Weak pages come from writing too early: the look and the content get filled in from habit instead of from this
request. Do the thinking before the first line of code, in these steps. It stays in your reasoning; none of it goes in
the reply.

### Step 1. Read the ask

- **What did the user pin down?** Every word they gave is a requirement: the subject, a style ("voxel"), a library, a
  colour, a time of day, a language. Their words win over everything in this skill.
- **What did they leave open?** Everything else is yours to decide, and you decide it for this ask. A short prompt is
  not a reason to reuse what you made last time; it means more of the deciding is yours.
- **What kind of thing is it?** Something to read (a memo, a study sheet, a report), to use (a tool, a tracker, a
  dashboard), to play (a game), or to watch (a 3D scene, an animation). The kind sets the treatment in step 4.
- **What already exists?** Look in the user's folder for a design system: a tokens or theme file, a stylesheet the
  other pages share, colours or fonts written in a README or notes file. Apply it when it exists. The order is always:
  the user's own words, then the project's existing system, then your choices.

### Step 2. Know the subject before you design

Answer these from what you know of the real thing, as specifically as you can. A page built on a vague idea of its
subject comes out generic, however well it is coded.

- **Where does it really happen?** Name one specific place in the real world, from the subject's habitat, workplace,
  sport or street. Not "water" but which water: an eagle takes a fish from a river mouth, a mountain lake edge or a
  sea inlet, near the trees or cliffs it perches and nests on.
- **What is around it there?** List what a person standing in that place would see:
  - the ground or surface, with its own texture and edges (a shore, a kerb, court markings);
  - near things the subject uses, sits on, comes from or goes to;
  - the middle distance (trees, buildings, stands, rocks, other people or animals);
  - what closes the horizon, and a sky with its own light and weather;
  - what else is alive or moving there besides the subject (wind in leaves, ripples, birds, a crowd, traffic).
- **How does it really work or move?** The order of events, the real sizes and proportions, the units and the words
  people in that world use (the eagle circles, sights the fish near the surface, comes in on a shallow glide, swings
  its feet forward, climbs away with heavy wingbeats; a basketball rim is 3.05 m up).
- **For a page to read or a tool to use:** who uses it, for what task, with what real content. If the subject is not
  clear, settle one concrete subject, its audience and the page's single job. Use real content, never lorem ipsum.
  Put at least one detail on the page that only this subject would have, as content and not ornament: its real units
  and scales, its document conventions, its terms of art.

### Step 3. Decide what the viewer gets

- **The one job of the page**, and what the viewer sees first: the most characteristic thing in the subject's world.
- **For a scene or a game, the moment.** What happens just before, during and after, and why here. What the viewer
  watches and what they can do. Time of day and weather follow from the place and the moment.
- **What is on screen at load**, with no click and no scroll: the subject itself, or the tool in a working state.

### Step 4. Choose the treatment and the look, from steps 2 and 3

- **Pick the treatment from the kind of thing.** Designing is always part of the job; how far to go depends on it.
  - A plan, a memo, a demo, a study sheet or a quick tool gets a working treatment: polished, with real type
    hierarchy, considered spacing and a proper palette, but no giant hero and few flourishes.
  - A landing page, a game, or an app or tool the user will keep or share gets the editorial treatment ("Editorial
    pages" in part B).
  - A 3D scene or a canvas animation: the scene is the page, and the place from step 2 is half of it. A subject on an
    empty stage (bare water, a black void, one flat sky colour) is unfinished. Put on top of the scene only what the
    user needs to operate it: a control the scene needs and a short hint for controls that are not obvious. No title
    card, name plate or caption unless the user asks for one. Unless the user asked for a stylised look, the scene
    should read as a real place seen with the naked eye: follow "Scenes that look real" in part B. The rest of part B
    applies only to the overlay.
  - When unsure, make a well-composed page. Over-designing is the bigger risk.
- **Take the look from the subject's own world**: its materials, tools, light and terms. For a scene, the palette and
  the light come from the place, the hour and the weather you settled; night or dusk is one option, not the starting
  point.
- **Do not repeat yourself from page to page.** Left alone you settle on the same few choices every time: the same
  ground, the same kind of typeface, the same layout. Vary them on purpose (light and dark grounds, different
  typefaces, different layouts and moods), each picked for this ask. If the look you are about to use is the one you
  would give any similar request, pick again.
- Follow the frontend-design skill (it loads with this one) for the direction, the type, the palette and motion. Where
  this skill and frontend-design differ, this skill wins inside Arcnave.

### Step 5. Write the plan into the file

Put a short plan at the top of the file, before the code it governs, and build everything it names.

- **A scene or a game:** a comment at the top of the script with PLACE, AROUND (ground / near / middle / far / sky),
  ALIVE (what else moves), MOMENT (the beats, with rough timings), CAMERA (where it starts and what it follows).
- **An editorial page:** the `:root` block at the top of the `<style>`: 4-6 named colour variables, font variables
  for at least two roles (a display face used with restraint, a body face, a utility face if needed), and a one-line
  comment above them naming the layout idea. Build every colour and type choice from those variables.
- **A working page:** its colour and type variables on `:root` are plan enough.
- **Spend the effort where the viewer looks.** The subject and the moment get the detail. Far and repeated things are
  built cheaply (instanced meshes, simple shapes) so the page still runs smoothly.
- **Name the hard part, and pick a way that will look right.** When something is hard to make convincing with the
  means at hand (a human figure, wings, hands, water), choose a deliberate style for it that you can carry through
  the whole page, instead of a half-real version.

### Step 6. Check the plan before writing

Change the plan, not the reply, when any of these fails:

- **Against the ask:** is every word the user gave honoured, and nothing they did not ask for forced on them?
- **Against habit:** would any line of the plan fit a different subject just as well, or is it what you would give
  any similar request? Redo that line.
- **Against the place:** does everything belong there, in true proportion to the subject? Do the surroundings support
  the subject without hiding or shrinking it?
- **Against the panel:** does part C allow everything the plan needs (libraries, fonts, storage, sound)?

### Step 7. Write it once, then read it back

- Write the whole page in one `write` call.
- Order the script so nothing is used before it exists: imports, constants, helpers, the things built, the animation
  loop, resize handling, then the start.
- **Read it back once as the browser would**, before you answer:
  - *Loading:* every name is declared once and before its first use; every import matches the import map and its
    version; every element the script looks up exists in the HTML.
  - *The first frame:* where the camera or the first screen is, and what it shows. The subject is in view, clear of
    anything in front of it, and large enough to read. The background is the place, not a void.
  - *The moment:* the action stays in frame from start to finish, and controls and hints sit clear of the subject.
  - Make one pass of fixes for what you find.
- The page runs in the app's panel, not in the sandbox. Do not try to open it in bash (there is no browser there, and
  the sandbox cannot reach the CDNs), and do not retry variations of a check.
- If a page-checking tool is in your tools, look at most once, make one pass of fixes, and stop. A page that charts
  real numbers should take that look and spend it on the chart. For a scene or a game, ask in that one call for the
  first frame and for the moment too (click the control or wait until it happens, then a screenshot), and judge the
  screenshots as the user would: is the subject in view, clear and large enough; does any part look flat, uniform,
  more saturated than the real thing, too clean, or too dark to see. Fix those first.
- A page whose point is logic (dates, money, scoring, parsing), or one with a long script (a scene, a game), may get
  one more check: one run of a pure function on a sample input, or one syntax check of its script. Nothing more.
- When the page throws an error in the panel, the app sends that error with the user's next message; fix it then.
- When the user reports something visibly broken (a clipped column, unreadable text, a control that does nothing),
  fix that, look at most once more, and save once.

### Step 8. The reply

The user sees the page in the panel, so do not describe what it shows. Reply with at most one plain sentence about
the page or its design (no colour codes or font names unless the user asks), then the controls only if they are not
obvious (keys, a click for sound). Do not say the page works unless you saw it run, and do not explain where or how
pages run.

## B. Craft rules for every page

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

**Editorial pages**
- Open with the most characteristic thing in the subject's world, let the type treatment itself be memorable, use one
  orchestrated moment of motion rather than many, and put the boldness in one place with everything around it quiet.
- Match the execution to the idea: a maximal direction needs elaborate work; a minimal one needs exact spacing, type
  and detail.

**Scenes that look real** (a 3D scene, unless the user asked for a stylised look; a voxel, low-poly or toon scene
keeps its shapes and still takes the light, air, variety and camera rules)
- What makes a scene look artificial, so avoid it: one flat colour per object with no texture; colours more saturated
  than the real thing, pure black shadows and no air between near and far; a few identical, perfect shapes spaced
  evenly (ten cone trees of one size); a camera that flies, orbits or cuts on its own like a trailer; fire or glow as
  a solid bright blob.
- **Renderer.** `outputColorSpace = SRGBColorSpace`, `toneMapping = ACESFilmicToneMapping`, exposure 0.6-1.2; with
  the `Sky` object in the scene 0.4-0.6, because that sky is very bright. Lights are in physical units: a
  `PointLight` with `decay = 2` fades with the square of the distance, so intensity 1 lights almost nothing a metre
  away.
- **Sky and light, by the hour and weather you chose.** Pick them from the place, and do not let every scene drift
  to a low sun: midday, a grey morning and a lit room are as real as a sunset.
  - Clear day or dusk, outdoors: the `Sky` object from `three/addons/objects/Sky.js`, made large with
    `sky.scale.setScalar(450000)`. On `sky.material.uniforms` set `turbidity` 2-10, `rayleigh` 1-3 and `sunPosition`
    to the sun's direction at that hour; for a high sun keep them low (about 2 and 1) or the sky turns white. Light
    every material from that same sky, once, after the sun is set:
    `scene.environment = new THREE.PMREMGenerator(renderer).fromScene(sky).texture`. That gives soft, even light, so
    add the sun itself as one `DirectionalLight` along the same direction (about 3-5; it casts the shadows) and lower
    `scene.environmentIntensity` (0.3-0.6) if the shadows look weak. If a day sky looks white or the light looks
    flat, lower the exposure or raise the sun light; do not move the sun down.
  - Overcast, rain or mist: no `Sky` object; a flat pale grey background, a `HemisphereLight` (grey sky over the
    ground colour) as the main light, a weak sun with very soft shadows or none, and fog in that same grey.
  - Night: a very dark blue sky, a pale cool `HemisphereLight` as moonlight (about 0.6-1.5, so the ground and far
    shapes stay readable), and the real sources (a lamp, a fire, a window) as warm `PointLight`s of about 10-60 for
    a reach of a few metres. A night scene must still show its subject clearly.
  - Indoors: do not light the room from the sky; use `RoomEnvironment` from
    `three/addons/environments/RoomEnvironment.js` through `PMREMGenerator.fromScene` at low intensity, and put the
    real light at the windows and lamps.
- **Shadows.** One light casts them, with `PCFSoftShadowMap` and `shadow.bias` about -0.0005. By day or dusk it is
  the sun: a 2048 map and a shadow camera fitted closely around the subject. At night it is the main lamp or fire: a
  `PointLight` draws its shadow six times, so give it a 512-1024 map, or use a `SpotLight` when the light points one
  way.
- **Air.** `FogExp2` in the colour of the sky at the horizon, thin enough that the subject stays clear, so far things
  fade into air and not into black.
- **Surfaces.** `MeshStandardMaterial` (or `MeshPhysicalMaterial` for wet or glossy things) on every lit surface,
  never `MeshBasicMaterial` or `MeshLambertMaterial`. Every large surface gets variation from a texture made in code:
  value noise of 2-4 octaves drawn on a canvas of 512 or less, with the noise wrapped so the edges match. Keep the
  noise light (grey about 0.75-1.0): `map` multiplies the material's colour and `roughnessMap` its `roughness`, so
  dark noise makes the surface dark and shiny. Make two `CanvasTexture`s from it, both with
  `wrapS = wrapT = RepeatWrapping` and a `repeat`: one with `colorSpace = SRGBColorSpace` as `map`, one left as it is
  for `roughnessMap` and `bumpMap` (a small `bumpScale`). Most natural surfaces (ground, bark, stone, water, walls)
  are muted and close to one another; where the real thing is vivid (a kingfisher, a jersey, a flower stall), keep
  its true colour and let the surroundings stay quiet. Brightness comes from the light sources; `emissive` is for
  lamps, fire and screens only.
- **Variety.** Many things, never identical: `InstancedMesh` with a different scale (0.6-1.4), turn, slight lean and
  slight colour shift (`setColorAt`) for each. The instance colour multiplies the material's colour, so keep the hue
  in one place: a white material with the full colour per instance, or a coloured material with near-white tints.
  Break perfect shapes with a little noise on the vertices: a trunk is not a cylinder, a rock is not a sphere, the
  ground is a gentle height field and not a flat plane. Take each vertex's offset from its own position (a noise
  function of x, y, z, never a random number per vertex, or the mesh tears open along its seams), then call
  `geometry.computeVertexNormals()` so the light follows the new shape.
- **Camera.** A viewpoint a person or a hand-held camera could really have for this subject (the shore, a boat, a
  balcony, crouched beside the flower), placed so the subject is in view and large enough to read: that comes first.
  For a person-sized subject nearby this is about eye height, `fov` 50-65, looking roughly level; for a small or far
  subject go closer or use a longer lens (a smaller `fov`) instead of leaving it small. Slow, human movement, and it
  may follow the subject; letting the user drag to look around is fine. No letterbox, vignette or film grade.
- **The honest limit.** Code alone gives a believable, natural-looking scene, not a photograph. Do not call it
  photorealistic.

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

## C. Rules the page must follow (Arcnave's panel)

The page runs in the app's side panel inside a locked frame with a strict content policy. Break these and the page
fails without a visible error.

**Files and loading**
- **One file.** All of the page's own CSS and JS inline; images as `data:` URIs or drawn with canvas/SVG. No
  `fetch`, XHR or WebSocket to any host, no remote images, no iframes, `<object>` or `<embed>` of other sites.
- **Libraries.** With Web off, the only library that loads is three.js from
  `https://cdn.jsdelivr.net/npm/three@0.170.0/`, through this import map (both keys, the same version; the addon
  files import `three` themselves):
  `<script type="importmap">{"imports":{"three":"https://cdn.jsdelivr.net/npm/three@0.170.0/build/three.module.js","three/addons/":"https://cdn.jsdelivr.net/npm/three@0.170.0/examples/jsm/"}}</script>`
  Then `import * as THREE from 'three'` and the addons as `three/addons/...`; the app serves it from this computer. With Web on, scripts and their stylesheets may also come from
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
  - A page that commits to one look on purpose (a sunlit paper map, a neon arcade screen) may skip the second theme,
    but still sets the background and every colour itself, plus `color-scheme: dark` on `:root` if that look is dark.
    The one look comes from the subject and is as often light as dark; this rule is not a reason to choose dark.
- **Width.** It must work at 400px wide and in the panel beside the chat, with no sideways page scroll: a side
  gutter of at least 16px, flex/grid rows that wrap or stack, wide tables or code in their own `overflow-x: auto` box.
- **Full-screen scenes.** A full-screen canvas or scene uses `html, body { height: 100%; margin: 0 }` (not `100vh`)
  and resizes with the window. In three.js, update the camera aspect and `renderer.setSize` on resize, and cap
  `setPixelRatio` at `Math.min(devicePixelRatio, 2)`.
