# Art direction playbook

You are the director, not a template filler. Every decision below follows from the SUBJECT and the
FEELING. Two different requests should almost never get the same palette, light, camera and title.
If the user names colors, a style, a brand or a reference, that wins over everything here.

Contents: 1 Upgrade the idea · 2 Hue from meaning · 3 Scheme & vividness · 4 Time of light ·
5 Lighting setups · 6 Camera languages · 7 Grade looks · 8 Frame & typography · 9 Signature moment ·
10 Genre lookbook · 11 Anti-sameness rules

---

## 1. Upgrade the idea: Subject → Place → Light → Moment

A plain request ("a 3D car") becomes cinematic when you put the subject **in a place, in a light, at a moment
where something happens**. Pick the most emotionally interesting version that still answers the request.

| They ask for | Weak version | Director's version |
|---|---|---|
| a car | car on grey floor, orbit | sports car on wet asphalt at night, neon reflections, rain, low hero angle, headlights flare on |
| a planet | sphere with texture | dawn breaking over the planet's rim, thin atmosphere glow, moon slides into frame |
| a coffee cup | cup on table | steam curling in a shaft of morning window light, dust floating, macro close-up |
| a tree | green cone | lone ancient tree on a hill at golden hour, leaves drifting, wind sway, slow push-in |
| a robot | robot standing | robot powering on in a dark hangar, eyes ignite, sparks, dutch angle reveal |
| a house | box with roof | cozy cabin in blue-hour snow, warm windows glowing, chimney smoke |
| a logo / text | spinning text | letters assemble from particles, light sweep across, settle, title holds |
| a city | grid of boxes | city at dusk from a rooftop, lights switching on block by block |
| an ocean | blue plane | storm sea at night, lightning reveals a lighthouse |
| a flower | static mesh | flower blooming in time-lapse, petals opening, backlit translucent |
| a dragon / creature | posed model | silhouette against a huge moon, wings unfold, embers rise |
| a product (phone, shoe) | turntable | studio dark, single rim light sweeps the edges, hero rotation, specular glints |
| solar system / science | planets on circles | camera rides past the planets in scale, sun flares, labels fade in |
| a game character | T-pose | character turns to camera, wind in cloth, ground fog, epic low angle |

Write this as the STORY line of your brief: *what changes during the first 10 seconds*.

## 2. Hue from meaning (base `hue` for makePalette)

| Hue | Feels like | Use for |
|---|---|---|
| 0-10 red | danger, passion, power | action, horror, sports, fire |
| 15-35 orange/amber | warmth, nostalgia, energy | sunset, food, cozy, desert, retro |
| 40-55 gold | luxury, glory, harvest | awards, premium product, epic fantasy |
| 85-150 green | nature, growth, eerie (if desaturated) | forest, garden, toxic/alien, money |
| 160-190 teal/cyan | tech, cold clarity, ocean | sci-fi UI, underwater, medical, ice |
| 200-225 blue | calm, night, trust, melancholy | night scenes, corporate, sea, sadness |
| 230-260 indigo/violet | mystery, dream, cosmic | space, magic, music, night city |
| 270-300 purple/magenta | fantasy, luxury, neon | synthwave, nightlife, fashion |
| 320-345 pink/rose | romance, softness, playful | love, kids, pastel, cherry blossom |
| any hue + vivid ≤ 0.25 | serious, documentary, war, noir | grit, realism, drama |

Use the subject's **natural** color first (lava = red-orange, glacier = cyan). Then pick a scheme for contrast.

**Which color will people actually see?** In `night`, `dusk` and `studio-dark`, the base `hue` only tints the darkness;
the color that reads on screen is the **accent** (glows, buttons, highlights, rim light). In `day`, `golden`, `dream`
and `studio-light`, the base hue fills the frame. So if a specific color must be visible (a brand green, a red car,
a gold logo) in a dark scene, pass it as `accentHue` and choose `hue` as the mood of the darkness around it
(e.g. brand green on night: `hue: 220, accentHue: 150`).

## 3. Scheme & vividness (by feeling)

| Feeling | scheme | vivid |
|---|---|---|
| epic, conflict, energy | complementary | 0.7-0.9 |
| calm, harmony, nature | analogous | 0.4-0.6 |
| mysterious, elegant | mono (one hue + light) | 0.3-0.6 |
| playful, kids, festive | triad | 0.8-1.0 |
| sophisticated, editorial | split | 0.4-0.6 |
| gritty, sad, documentary | analogous or mono | 0.1-0.3 |

## 4. Time of light (`light` for makePalette)

| light | Feeling |
|---|---|
| night | mystery, danger, loneliness, neon |
| dusk (blue hour) | melancholy, magic, transition |
| golden | hope, nostalgia, warmth, triumph |
| day | clarity, optimism, everyday, kids |
| overcast | drama, realism, grief, documentary |
| studio-dark | luxury product, tech reveal, focus |
| studio-light | clean product, medical, minimal brand |
| dream | memory, heaven, softness, romance |

## 5. Lighting setups (pick one; values for ACES, intensities as a starting point)

- **Backlit silhouette**: key behind subject facing camera (3-4), rim strong, fill ≤ 0.2. Subject reads as shape. Epic, mysterious.
- **Rembrandt / side key**: key 45° side, slightly above (2.5), fill 0.3 opposite. Drama, character, portraits.
- **Golden rim**: low warm key from behind-side (3), cool fill from front (0.5). Hope, sunsets.
- **Top-down noir**: one hard key straight above (3) + nothing else; shadows black. Interrogation, mystery.
- **Practical-lit night**: no sun; light comes from things in the scene (windows, lamps, neon, screens) as PointLights + emissive. Cozy or urban.
- **Product rim**: dark studio, two strip rims left/right (cool + warm, 3 each), soft top (0.5), `addStudioEnv`. Luxury, tech.
- **Soft overcast**: hemisphere strong (1.0), key weak (0.8) from above. Realism, calm, documentary.
- **Underwater / god rays**: blue-green fog dense, key from above, caustic flicker on key intensity, particles 'dust'. Ocean, dream.
Shadows: only the key light casts them.

## 6. Camera languages (pick one)

Shot lists use one shared SHOT schema that works in three.js (`createDirector`), React Three Fiber (`<Director>`)
and Blender (`direct_camera`). Game engines: translate the angles. For UI, 2D, charts and video, the camera language
becomes **motion and editing**: epic means slow large reveals; intimate means small, close, gentle; thriller means
abrupt, offset, jittery; product means smooth orbiting/sliding; documentary means calm, mostly still.

**Epic / reveal**: wide, slow, low
```js
[{ az: -20, el: -8, zoom: 3, push: 0.35, fov: 28 }, { az: 30, el: 4, zoom: 1.4, fov: 30 }, { az: 160, el: 20, zoom: 2.4, push: -0.2, fov: 35 }]
```
**Intimate / emotional**: close, long lens, very slow
```js
[{ az: 25, el: 5, zoom: 0.6, push: 0.08, orbit: 3, fov: 24 }, { az: -35, el: 2, zoom: 0.45, aim: [0.2, 0.3, 0], fov: 22 }, { az: 10, el: 8, zoom: 1.0, fov: 28 }]
```
**Thriller / tension**: dutch angles, handheld, hard cuts
```js
[{ az: -60, el: 4, zoom: 1.15, roll: 8, shake: 0.03, fov: 30 }, { az: 40, el: -12, zoom: 0.5, roll: -10, shake: 0.04, cut: true, fov: 26 }, { az: 180, el: 30, zoom: 1.6, cut: true, fov: 35 }]
```
**Product commercial**: smooth orbit, macro details
```js
[{ az: -40, el: 12, zoom: 1.1, orbit: 25, push: 0.1, fov: 30 }, { az: 70, el: 5, zoom: 0.4, aim: [0.3, 0.2, 0], orbit: 12, fov: 24 }, { az: 200, el: 25, zoom: 1.3, orbit: 30, fov: 30 }]
```
**Documentary / observational**: static-ish, eye level, long holds (hold: 9)
```js
[{ az: -30, el: 3, zoom: 1.5, push: 0.03, orbit: 1, fov: 30 }, { az: 50, el: 3, zoom: 1.0, push: 0.03, orbit: 1, fov: 30 }]
```
**Dreamy / floating**: high, drifting, slow orbit
```js
[{ az: 0, el: 35, zoom: 1.6, orbit: 30, push: 0.1, fov: 35 }, { az: 120, el: 15, zoom: 1.0, orbit: 25, fov: 32 }]
```
**Action / energy**: low, fast push, cuts (hold: 3.5)
```js
[{ az: 60, el: -10, zoom: 0.8, push: 0.3, shake: 0.05, fov: 26 }, { az: -80, el: 5, zoom: 0.6, push: 0.3, cut: true, shake: 0.06, fov: 24 }, { az: 180, el: -5, zoom: 1.2, cut: true, fov: 30 }]
```
**God's eye / map**: top-down, slow rotate
```js
[{ az: 0, el: 70, zoom: 2.2, orbit: 40, fov: 35 }, { az: 90, el: 50, zoom: 1.4, orbit: 30, fov: 32 }]
```
Close shots (zoom < 0.8) must set `aim` at the interesting part (face, logo, detail), or the frame shows a random middle.
Fixed-view scenes (sky, eclipse, horizon): skip the director, use a slow sin() drift.

## 7. Grade looks (`look` option of createCinema)

clean · warm-film · teal-orange · noir · bleach · cold-thriller · pastel · storybook · neon · vintage
(see the genre lookbook for when to use each)

## 8. Frame & typography (scenes, posters, video; for UI see adapters/web-ui.md)

| Genre | body classes | title classes | Title text style |
|---|---|---|---|
| Epic / fantasy / war | `cine-scope` | `t-epic p-c` (only if shot 1 is wide with empty sky) | 1-2 grand words |
| Sci-fi / tech | `cine-wide` | `t-scifi p-tl` | codename or coordinates feel |
| Action / sports | `cine-scope` | `t-bold p-bl` | short punchy verb/noun |
| Product / minimal brand | `cine-full` | `t-minimal p-c` or none | product name only |
| Kids / storybook | `cine-full cine-fade-white` | `t-storybook p-tl dark-ink` | "The Little …" style |
| Drama / documentary | `cine-wide` | `t-thin p-bl` | place and time ("Kerala, 1987") |
| Horror / thriller | `cine-scope` | `t-thin p-bl` or none | one word |
| Dream / romance | `cine-full cine-fade-white` | `t-storybook p-tl dark-ink` | soft phrase |
Centered titles (`p-c`) sit on top of a centered subject. Use them only when the first shot is a wide establishing
shot with empty space in the middle; otherwise put the title in a corner opposite the subject.
On light backgrounds (day, dream, studio-light) add `dark-ink` to the title.
Sometimes the best title is none: delete the title div when the image is strong.

## 9. Signature moment (every piece needs exactly one)

One beat around 3-8 s that makes people say "oh!": the light turns on, the sun breaks through, lightning flash,
eyes ignite, petals open, logo assembles, eclipse totality, camera reveals scale, color floods into a grey world,
rain stops and stars appear, bloom pulse on impact. Build it with a time check in the loop:
```js
const beat = THREE.MathUtils.smoothstep(t, 4, 6);   // 0 → 1 between 4 s and 6 s
lamp.material.color.copy(baseColor).multiplyScalar(0.2 + 2.8 * beat);
```

## 10. Genre lookbook (quick full recipes; adapt, don't copy blindly)

| Genre | makePalette | look | light setup | camera | particles | frame / title |
|---|---|---|---|---|---|---|
| Epic fantasy | hue 40, complementary, golden, 0.7 | warm-film | backlit silhouette | epic | embers | scope / t-epic |
| Hard sci-fi | hue 190, mono, studio-dark, 0.5 | cold-thriller | product rim | product | dust | wide / t-scifi |
| Cyberpunk / synthwave | hue 310, accentHue 185, dusk, 0.95 | neon | practical-lit night | action or thriller | rain | scope / t-bold |
| Cozy / storybook | hue 25, analogous, dusk, 0.7 | storybook | practical-lit night | intimate | snow or fireflies | full + white fade / t-storybook |
| Nature documentary | hue 110, analogous, overcast or golden, 0.45 | warm-film | soft overcast | documentary | dust | wide / t-thin |
| Horror | hue 150, mono, night, 0.2 | bleach | top-down noir | thriller | dust | scope / t-thin or none |
| Noir detective | any, mono, night, 0.1 | noir | top-down noir or practical | thriller | rain | scope / t-thin p-bl |
| Luxury product | hue 45, mono, studio-dark, 0.4 | clean | product rim + addStudioEnv | product | bokeh | full / t-minimal |
| Kids / playful | hue 200, triad, day, 0.9 | storybook | soft overcast + warm key | dreamy | bokeh | full + white fade / t-storybook p-tl dark-ink |
| Space / cosmic | hue 235, split, night, 0.6 | teal-orange | golden rim (star as key) | epic | dust (stars) | scope / t-thin |
| Underwater | hue 185, analogous, dusk, 0.6 | cold-thriller | underwater god rays | dreamy | dust | wide / none |
| Retro / nostalgia | hue 30, analogous, golden, 0.5 | vintage | golden rim | documentary | dust | wide / t-storybook |
| Action / sports | hue 5, complementary, dusk, 0.85 | teal-orange | Rembrandt | action | embers or dust | scope / t-bold |
| Romance / dream | hue 335, analogous, dream, 0.5 | pastel | backlit silhouette (soft) | dreamy | bokeh | full + white fade / t-storybook |
| Desert / western | hue 28, complementary, golden, 0.6 | bleach | golden rim | epic | dust | scope / t-epic |
| Winter / melancholy | hue 210, mono, overcast, 0.25 | cold-thriller | soft overcast | documentary | snow | wide / t-thin |

## 11. Anti-sameness rules

- Derive hue from the subject; never default to purple/teal space colors or the template's colors.
- Don't use letterbox + thin wide-spaced title on everything; pick frame and type from section 8.
- Vary the grade: a cozy scene in teal-orange or a horror scene in storybook looks wrong.
- Particles are optional; choose them for the place (snow for winter, rain for noir), or use none.
- If two requests are similar, pick a different time of light or camera language for the second.
