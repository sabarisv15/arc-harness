# Realistic look ("as the naked eye sees it")

Use this instead of the film look when the user wants it to look **real**: "realistic", "live", "like a photo",
"like I'm standing there", "naked eye", "not cartoon". A film look (letterbox, title cards, strong grade, saturated
palette, swooping camera) reads as an animation; realism is the opposite on almost every choice. All the settings
below are three.js r170 features that are documented in its manual and examples (the files are in
`three/addons/...`, kept on this machine).

## What makes a scene read as a cartoon (avoid all of these)
- Flat colours: one colour per object, no texture, no roughness variation.
- Saturated palette and a strong grade; pure black shadows; no atmosphere.
- Few, identical, perfectly shaped objects (10 cone trees, all the same size, upright, evenly spaced).
- A camera that flies, orbits or cuts like a trailer; letterbox bars, titles, captions.
- Fire or glow as a solid emissive blob; stars as large dots.

## Renderer and light (the physically based setup)
- `renderer.outputColorSpace = THREE.SRGBColorSpace; renderer.toneMapping = THREE.ACESFilmicToneMapping;`
  `renderer.toneMappingExposure` 0.6-1.2. Since r155 lights use physical units: keep intensities realistic and let
  falloff (`decay = 2`) do the work.
- `renderer.shadowMap.enabled = true; renderer.shadowMap.type = THREE.PCFSoftShadowMap;` shadow map 2048, a small
  `shadow.radius`, and `shadow.bias` about -0.0005 to stop acne.
- Daylight or dusk: `Sky` from `three/addons/objects/Sky.js` (physically based sky; set turbidity 2-10, rayleigh 1-3,
  sun elevation) and build the environment from it with `PMREMGenerator.fromScene(sky)` so every material is lit by
  the same sky. Night: a very dark blue sky, a weak cool `HemisphereLight` as moonlight (intensity 0.05-0.2), and the
  real light sources (fire, lamp) as `PointLight`s with `castShadow` and warm colour (1800-2200 K ≈ #ff8a3c).
- Atmosphere: `scene.fog = new THREE.FogExp2(skyColour, 0.015-0.05)` with the fog colour taken from the sky near the
  horizon, so distant trees fade into air instead of into black.
- Ambient occlusion: `GTAOPass` (or `SAOPass`) after the render pass, then `OutputPass` last; contact shadows under
  objects are a large part of why things look grounded.

## Materials and surfaces
- `MeshStandardMaterial` everywhere (or `MeshPhysicalMaterial` for wet, glossy or translucent things); never
  `MeshBasicMaterial` or `MeshLambertMaterial` for lit surfaces.
- Every large surface gets variation from a texture made in code: draw value noise (2-4 octaves) on a canvas and use
  it as `map` (colour), `roughnessMap` and a `normalMap`/`bumpMap` (`CanvasTexture`, `RepeatWrapping`, repeat it).
  Ground: dirt and leaf litter colours, roughness 0.9-1.0. Bark: dark brown-grey, vertical streaks. Stone: grey with
  darker cracks. Colours are desaturated and close to each other; real nature is mostly muted browns, olives, greys.
- Bright parts come only from real light sources; emissive is for the fire, embers and lamps, not for scenery.

## Geometry and variety
- Many objects, never identical: `InstancedMesh` with a random scale (0.6-1.4), rotation, a slight lean (±4°) and a
  slight colour shift per instance (`setColorAt`). A forest is 300-2000 trees with undergrowth, fallen branches,
  rocks and grass tufts, denser away from the clearing.
- Break perfect shapes: displace vertices with noise (trunks not perfect cylinders, rocks not spheres, ground not
  flat: a gentle height field).
- Fire: many small additive-blended sprites or a shader with noise that rise, shrink and fade from yellow-white at the
  base to orange to dark red, plus smoke (grey, low opacity, slow, growing) and sparks; the fire's `PointLight`
  flickers by small random amounts (±10-20 %) every frame and moves slightly, so shadows breathe.

## Camera ("being there")
- Eye level: the camera at about 1.6 m above the ground, `fov` 50-65, looking roughly level.
- Human motion only: a slow look-around or a very slow walk, with a tiny hand-held sway (a few millimetres, low
  frequency). No orbits, fly-throughs, cuts or zooms. Pointer drag to look around is fine.
- No letterbox, titles, captions or vignette from the film overlay. Grain at most 0.01-0.02; contrast and saturation
  near 1.0; no chromatic aberration. With three-cinema-kit use the `clean` look, or skip the grade and use
  `OutputPass` alone.


## Honest limit
Code alone (noise textures, simple meshes) gets a believable, natural-looking scene, not a photograph. Photographic
realism needs scanned material textures, HDRI skies and real 3D models. Say this in the answer when the user asks for
"like a photo"; do not claim the scene is photorealistic.

## Check before you answer
Run check_page and look at the screenshot as the user would: does any part look flat, uniform, too saturated, too
clean or too dark to see? Fix those first; they are what make a scene look like a cartoon.
