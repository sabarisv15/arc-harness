# 23. Arcnave Lab: interactive simulations for study doubts (2026-11-05)

Owner's goal (2026-11-05): "students oru kelvi keta avanga atha nama kudukra animations or illustrations vechu
purinjukanum" - the student must understand the doubt from the picture. Owner gave full freedom on the method.

## Why the earlier pictures fell short
Four runs on Qwen3.8-Flash-Next (t9, t11 cartoon SVG, t12 Manim; see `docs/22-study-visuals.md`):
- The model drew every picture from scratch, so quality varied: Tamil labels misspelt in 3 of 6 Tamil answers
  (cartoon), labels on top of shapes, captions cut at the frame edge, low contrast (dark Manim style read as
  "black and white" to the owner).
- A video can only be watched; the student cannot change anything and see what happens.

## The design (sources)
- **PhET Interactive Simulations** design guidelines (University of Colorado Boulder): the student moves the thing
  themself (sliders), the invisible made visible (current, force, air flow as moving marks), real-world look,
  little text, immediate feedback (readouts change while dragging).
- **Mayer's multimedia learning principles**: segmenting (learner-paced steps: Back / Play / Next, auto-play once),
  signalling (only the active part labelled), spatial contiguity (label next to its object with a leader line),
  coherence (nothing decorative), temporal contiguity (the caption says what moves now).
- **Claude's visuals in chat**: pick a ready-made, checked visual; keep the explanation in the text.

Split of work: Arcnave hand-builds and checks the simulations; the model only writes which simulation, the language
and starting values:
```widget:lab
{"sim": "ohms_law", "lang": "ta", "set": {"V": 6, "R": 4}}
```
No model code runs, so the picture is always the reviewed one and cannot break.

## Files
| What | Where |
|---|---|
| Engine: caption bar, stage, step dots, Back / Play / Next, sliders, readouts, labels with collision-free placement, "ask about this step", reduced motion | `web/js/lab/lab.js` |
| 10 simulations (Tamil + English): inertia_bus, photosynthesis, sky_colour, water_cycle, heart_flow, ohms_law, moon_phases, sea_breeze, circle_area, demand_price | `web/js/lab/sims.js` |
| Host: parses the JSON (id, lang, numbers only), inlines engine + sims into the locked sandbox (CSP default-src 'none') | `web/js/labpicture.js`, `web/js/sandbox.js` (labelText, maxSize for our own code) |
| Answer view: ```widget:lab fences | `web/harness/js/answer.js` |
| Dev page with every sim (`?sim=<id>&lang=en`, `&direct=1` runs without the sandbox to see errors) | `web/lab-preview.html` (served by `scripts/harness_mock.py`) |
| Mock scenario "ohm" (Lab answer) and "video" (Manim answer) | `scripts/harness_mock.py`, `scripts/mock_assets/` |
| Tamil check: every Tamil word in the sims is in the Tamil-medium textbooks (index), the glossary, or the hand-reviewed list at the end of sims.js | `scripts/check_lab_tamil.py` (333 words, 0 unchecked) |
| Skill: Lab first (catalogue table), Manim video when no sim fits, svg last | `D:\arcnave-local\harness\skills\study-visual\SKILL.md` |

Physics notes: sky_colour scatters each light dot with probability 1 − e^(−k·path), k ∝ 1/λ⁴ (blue 5.9× red),
path length from the Earth-curve geometry; ohms_law I = V/R, bulb brightness from P = V·I; moon_phases lit fraction
(1 − cos θ)/2 with the terminator ellipse; circle_area slices rearranged to πr × r. Numbers marked "example" (sea
breeze temperatures, mango price) are illustrative rules, labelled so.

## Manim fallback (`render_animation`, harness)
- Locked tool `harness/tools/animation.py` + runner `manim_run.py` in its own venv (`.venv-manim`, Manim Community
  0.22.1, PyAV brings ffmpeg, no LaTeX). AST allowlist (`manim_guard.py`: only manim/math/random/numpy; no files,
  eval, dunder, config), reduced builtins, temp folder, 120 s limit, 3 calls per message, three frames back to the
  model and the vision model. mp4 shown inline under the answer (`web/harness/js/runview.js`, label "not from your
  textbook"); bridge serves `video/mp4`.
- Fixed from runs: light background with dark-ink defaults (the dark look read as black and white); any Text wider
  than the frame is scaled to fit (captions were cut in every run); errors show the failing line; captions fade
  instead of morphing (morphing garbles Tamil letters).
- Tests: `harness/tests/test_render_animation.py` (guard + a real render + blocked runtime escape), 7 pass.

## Real-model results (Qwen3.8-Flash-Next, one run each)
| Run | Picture | Wall time per doubt | Notes |
|---|---|---|---|
| t11 cartoon SVG (10 doubts) | 10/10 rendered, logic right 10/10 | 39-127 s, mean 90 | Tamil labels wrong in 3 of 6 Tamil answers |
| t12 Manim (10) | 10/10 videos | 58-140 s, mean 106 | 2-3 render calls usually; dark style; captions cut |
| **t13 Lab (10 + 2 with no sim)** | **10/10 picked the right sim and language**; 2/2 fell back to Manim | **13-31 s for Lab**, 147 / 41 s for Manim | c11 made 6 render calls (cap now 3); the democracy fallback video was weak |
Still open: the model's answer text has Tamil spelling errors of its own (c01: "உருய்வு" for உராய்வு); only 10
sims exist, so most syllabus topics still get the Manim fallback; one run each (CLAUDE.md asks for 3).

## Next
1. More sims for the most-asked topics (student logs + textbook units), each with its Tamil checked.
2. A generic Lab scene (model places library parts by JSON) for topics without a sim, instead of Manim.
3. Average 3 runs; rebuild + reinstall the desktop app (installer 2026-11-05 11:36 has the Lab).
