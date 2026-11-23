---
name: cinematic-visuals
description: Creative-director workflow for any visual output in any format. It covers 3D scenes (three.js, React Three Fiber, Blender, game engines), web UI (landing pages, dashboards, app screens), charts and data viz (matplotlib, plotly), SVG/CSS/canvas/p5/shader animation, posters and thumbnails, and video (ffmpeg, Remotion, manim). It turns each request into a tailored look (story, palette, light, camera or motion, grade, typography) and adds a tested film-quality finishing pass. Use it whenever the user wants something visual made or improved, e.g. "make a 3D X", "animate X", "landing page", "chart this", "render", "poster", "make it cinematic / beautiful / premium", even if they don't say cinematic.
---

# Cinematic Visuals: be the director, in any medium

Building the thing is usually the easy part. What separates a demo from a film-quality result is **direction**:
deciding what this subject should feel like, then making every choice serve that feeling. That means color, light,
framing, motion, type and finish. Direction is the same in every medium. Only the tools change.
So this skill has three layers:

1. **Brief + playbook** (`references/art-direction.md`): medium-independent decisions. Read it every time.
2. **Adapters** (`references/adapters/*.md`): how to execute those decisions in a specific medium.
3. **Kits** (`assets/snippets/*`): tested code for palette, grade, bloom, camera and particles, so you don't hand-write it.

## Step 1: Identify the medium and read its adapter

Use what the user asked for or what the project already uses. If they named nothing, pick the medium that best
serves the request. Use a single self-contained HTML file when they just want to see it.

| Request / project | Adapter | Kit |
|---|---|---|
| 3D scene, single HTML / no build step | `adapters/threejs-html.md` | palette.js, three-cinema-kit.js, cinema-overlay.html |
| 3D inside React / Next.js / Vite | `adapters/react-three-fiber.md` | cinema-r3f.jsx |
| Landing page, website, dashboard, app screen, HTML slides | `adapters/web-ui.md` | cinema-ui.css, palette.js |
| SVG, CSS animation, canvas, p5.js, GLSL shader | `adapters/web-2d.md` | palette.js, cinema-overlay.html, templates |
| Chart, data viz, matplotlib/plotly/seaborn, generated image, poster, thumbnail | `adapters/python-charts-images.md` | cinema_kit.py |
| Blender / bpy render or animation | `adapters/blender.md` | blender_cinema.py + cinema_kit.py |
| Video: edit/finish footage, Remotion, manim, export a scene to mp4 | `adapters/video.md` | ffmpeg chain, cinema_kit.py |
| Unity / Godot / Unreal | `adapters/game-engines.md` | settings mapping (untested) |
| Other (Processing, TouchDesigner, Figma plugin, PowerPoint…) | closest adapter above; apply the same brief, palette numbers and look values | cinema_kit.py `film_finish` for any rendered image |

When the user wants it to look real ("realistic", "live", "like a photo", "naked eye", "not cartoon"), also read
`references/realism.md`: realism reverses most film-look choices (no letterbox, titles or swooping camera; muted
colours, textured physically based materials, eye-level camera).

Read the adapter **before** writing code. If the user's project already has a stack, work inside it; do not rewrite it in another one.

## Step 2: Write the brief (think first, build second)

Read `references/art-direction.md`, then write the brief as a comment at the top of the main file, in that
language's comment syntax (`<!-- -->`, `/* */`, `"""`, `#`). Fill every line with a decision and a short reason:

```
BRIEF
STORY:     what the viewer experiences, what changes (scene: first 10 s; chart: the one insight; UI: the promise)
FEELING:   two words
GENRE:     one row of the genre lookbook, or a blend of two
PALETTE:   makePalette / make_palette(hue, scheme, light, vivid[, accentHue]) because …
LIGHT:     lighting setup (UI/2D: where the key light / brightest area sits)
CAMERA:    camera language (UI/2D/charts: "motion": what moves, in what order)
GRADE:     look name
FRAME:     aspect/letterbox + title style (or no title) + title text
PARTICLES: type or none, and why
SIGNATURE: the one memorable moment (scene/UI/video: when; still image/chart: the focal element)
```

- **The subject decides**: hue comes from meaning; light, camera and grade come from the feeling (playbook §1-§8).
- **The user decides first**: their colors, brand, style references and stack override the playbook.
- **Upgrade the idea** (playbook §1), but stay true to what was asked. For functional work (dashboards, charts),
  clarity beats spectacle. Cinematic there means focus, hierarchy and restraint.
- **No defaults**: never keep template colors or titles. Don't reach for the same dark purple-teal look out of habit.

## Step 3: Build, then apply the cinema pass from the adapter

Build the subject well first (geometry, layout, data, animation), with every color taken from the palette.
Then follow the adapter's cinema-pass steps exactly, using its kit code (pasted or imported, never edited).
Universal rules the adapters implement:
- **One focal point**: the brightest, sharpest, most saturated thing. Only 1-3 elements glow.
- **Background = fog/haze color**, so depth melts into atmosphere. Never use flat untextured voids.
- **Slow, eased motion**. FOV 22-40 for 3D. Linear starts and stops look cheap.
- **One grade look** across the whole piece, plus vignette and grain sized to the medium (low for data and UI).
- **A clean frame**: no stray UI, legends or debug text competing with the subject.

## Step 4: Director's review (answer honestly, fix, then answer again)

1. Could this exact palette, look and camera be reused unchanged for a totally different subject? If yes, it's generic. Push the brief.
2. Is there exactly one clear focal point?
3. Does the signature moment actually happen and read clearly?
4. Do grade, particles and typography all fit the FEELING?
5. Is the motion slow and eased, with the frame clean?
6. Does it still do its job (readable data, usable UI, correct requested format)?
7. Do any items in `references/pitfalls.md` apply?
8. Does it run? Use the medium's check: HTML → `python3 scripts/cinema_check.py file.html`; Python/Blender → run the script;
   React → build it.

Reply with the deliverable, then 2 lines: the director's intent (feeling + signature) and one easy tweak the user can make
(e.g. "set hue to 200 for a night version").
