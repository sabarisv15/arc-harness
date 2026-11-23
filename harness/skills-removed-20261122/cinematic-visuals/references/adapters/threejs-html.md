# Adapter: three.js in a single HTML file (tested, three r170)

Kit: `assets/snippets/palette.js` + `assets/snippets/three-cinema-kit.js` + `assets/snippets/cinema-overlay.html`.
Full worked example: `assets/templates/threejs-cinematic.html` (its brief and title are examples; replace them).

1. **importmap** with `"three"` and `"three/addons/"`, same version:
   ```html
   <script type="importmap">{ "imports": {
     "three": "https://cdn.jsdelivr.net/npm/three@0.170.0/build/three.module.js",
     "three/addons/": "https://cdn.jsdelivr.net/npm/three@0.170.0/examples/jsm/" } }</script>
   ```
   Old global THREE (a `three.min.js` script tag, `outputEncoding`) → convert to `<script type="module">` + `import * as THREE from 'three'`.
2. **Paste** palette.js then three-cinema-kit.js right after the imports. Do not edit them.
3. **Palette**: `const P = makePalette({...})` from the brief. `scene.background` and fog color both use `P.bg.hex`;
   lights use `P.key.hex`, `P.rim.hex`, `P.fill.hex`; ground uses `P.ground.hex`; glows use `P.accent.hex`.
4. **Cinema**: `const cinema = createCinema(renderer, scene, camera, { look: '<GRADE>' });` and in the loop
   `cinema.render(t)` replaces `renderer.render(scene, camera)`. Remove the scene's own resize handler.
5. **Glow budget**: push only 1-3 focal lights past 1.0 (`new THREE.Color(P.accent.hex).multiplyScalar(2.5)` or
   `emissiveIntensity: 2-3`). Metal/glass anywhere → `addStudioEnv(renderer, scene, 0.5)`.
6. **Camera**: `const director = createDirector(camera, heroGroup, SHOTS, { controls })`, then `director.update(t)` in the loop.
   SHOTS come from the camera language in the playbook §6. Fixed-view scenes get a slow sin() drift instead.
7. **Particles** (if the brief says so): `const fx = addParticles(scene, 'snow', { area, center, color })`, then `fx.update(t, dt)`.
8. **Overlay**: paste cinema-overlay.html. Body classes + title classes from FRAME. Panels get `class="cine-ui"`.
9. **Signature**: `const beat = THREE.MathUtils.smoothstep(t, 4, 6);` drives the one big change.
10. Run `scripts/cinema_check.py file.html`; fix every FAIL.
11. **Realistic request** ("realistic", "live", "naked eye", "not cartoon"): follow `references/realism.md` instead
    of steps 6, 8 and 9 (eye-level camera, no overlay or signature beat) and use the `clean` look.
