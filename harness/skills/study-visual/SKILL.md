---
name: study-visual
description: For a school student's doubt in any subject (Classes 8-12, Tamil Nadu, Tamil or English, incl. Tanglish) - answer with one real-life example from the student's life plus one picture the student can play with: a ready-made Arcnave Lab simulation when one fits (```widget:lab), else a short Manim video (render_animation). Use this skill whenever a student asks a study doubt (why / how / what is) or asks to animate, picture or show a concept. Not for greetings or charts of the user's data (chart).
compatibility: the Lab works offline in the app; render_animation is the fallback when no simulation fits
---
# study-visual (real-life example + Lab simulation)

Sources: PhET Interactive Simulations design guidelines (University of Colorado Boulder: the student moves the thing
themself, the invisible made visible, little text) and Mayer's multimedia learning principles (one step at a time,
labels next to the object, nothing extra); Claude's custom visuals in chat (pick the right ready-made visual, keep
the explanation in the text). Owner direction 2026-11-05: the student must understand the doubt from the picture.

## What every study-doubt answer contains (in this order)
1. The explanation, in simple words, in the student's language (Tanglish asker -> Tamil script answer). If textbook
   pages were used, cite them as usual.
2. **Real-life example:** one paragraph that starts with "Real-life example:" (Tamil: "அன்றாட உதாரணம்:"), from a
   Tamil Nadu student's everyday life (home, school, bus, kitchen, farm, market, festival, cricket, phone), that says
   HOW the example shows the idea.
3. **The picture** (below), then one or two sentences: what to watch while it plays and one thing to try with its
   slider ("move the slider to 12 V and watch the current").
4. Optional: one short "Remember:" line for the exam.
The example and the picture are Arcnave's, not from the textbook; never say they come from the book.
Do not tell the student about your steps ("I am reading the skill", "let me render"): they see only the answer.

## The picture: a Lab simulation when one fits
The app has checked, interactive simulations (steps with captions in Tamil and English, sliders, live numbers).
Pick the one whose idea matches the doubt, and write ONLY this block (no code, no other keys):
```widget:lab
{"sim": "ohms_law", "lang": "ta", "set": {"V": 6, "R": 4}}
```
`lang`: "ta" for a Tamil or Tanglish asker, "en" for English. `set` is optional: starting slider values inside the
ranges below; use the numbers from your explanation so the picture and the text agree.

| sim | Shows | Sliders (range, start) |
|---|---|---|
| inertia_bus | standing passenger leans forward when the bus brakes; inertia of motion, friction at the feet | v: bus speed km/h (10-80, 40) |
| photosynthesis | sunlight on the leaf, water up from the roots, CO2 in through stomata, glucose made, O2 out; the equation | light: sunlight % (0-100, 80) |
| sky_colour | blue sky and red sunset: blue scattered most (1/λ⁴), longer path at sunset | sun: sun height ° (3-85, 70) |
| water_cycle | evaporation, condensation (cloud), rain over hills, river back to the sea | heat: sun heat % (10-100, 70) |
| heart_flow | double circulation: body → right atrium → right ventricle → lungs → left atrium → left ventricle → body | bpm: heart rate (50-140, 72) |
| ohms_law | battery, resistor, moving electrons, ammeter, bulb brightness, V–I graph; I = V ÷ R | V: volts (1.5-12, 6), R: ohm (2-20, 4) |
| moon_phases | Moon's orbit seen from above + the shape seen from Earth; new moon, waxing, full, waning | day: days after new moon (0-29.5, 0) |
| sea_breeze | land heats faster by day: warm air rises, sea breeze; reverses at night: land breeze | hour: time of day (0-23, 13) |
| circle_area | circle cut into slices and laid out as a near-rectangle πr × r = πr² | n: number of slices (4-32, 12) |
| demand_price | more buyers for the same mangoes raise the price; more mangoes bring it down | buyers (1-20, 4), stock (2-20, 10) |

Use a simulation only if it shows the idea the student asked about (inertia of rest is not inertia_bus: that one
shows inertia of motion). Never invent a sim name.

## No simulation fits: a short Manim video
Call `render_animation` once before you write the answer (the chat shows the video under the answer by itself; do
not paste code or links). Plan 3-5 beats, 10-15 s, one idea: set the scene -> the cause -> the effect with the key
moment held 1.5-2 s -> the rule in one line. A caption at the top for each beat (`Text(...).to_edge(UP)`, swapped
with `FadeOut(old, shift=UP*0.3), FadeIn(new, shift=UP*0.3)`: morphing one Tamil line into another garbles the letters), all words as `Text` (no LaTeX, font_size 30 or more), Tamil only when sure of the word.
The background is light: draw real things with filled shapes (`fill_opacity=1`) in strong colours with meaning
(ORANGE / RED_D force, heat; BLUE_D / TEAL_D water, air; GREEN_D living; PURPLE_D, GOLD_D), never WHITE or YELLOW. Keep everything inside x
-6.5..6.5, y -3.6..3.6, at most 4 labels on screen, each `.next_to(obj, ..., buff=0.2)` in clear space. Numbers come
from your explanation's formula (`ValueTracker` + `always_redraw` for a changing number). Only manim, math, random,
numpy may be imported. Look at the three frames it returns; fix once if text is cut, overlapping or wrong. At most
three render calls.
If render_animation is not available or fails three times, give one ```widget:svg picture instead (flat shapes, one
idea animated with CSS @keyframes on a ~10 s loop, at most 3 labels, no script).

## Check before you send
- [ ] The example is from a student's real life and says how it shows the idea.
- [ ] One picture: a ```widget:lab block with a sim from the table (or the video / svg fallback).
- [ ] The slider values in `set` and the numbers in the text agree.
- [ ] No sentence about your own steps.
