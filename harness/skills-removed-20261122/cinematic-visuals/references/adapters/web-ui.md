# Adapter: web UI — landing pages, dashboards, app screens, portfolios, slides as HTML (tested)

Kit: `assets/snippets/cinema-ui.css` + `assets/snippets/palette.js`. Works in plain HTML, React/Next, Vue, Svelte, Tailwind.
"Cinematic" UI means **light, depth, hierarchy and choreography**. It does not mean dark mode everywhere. A cheerful kids'
app gets `light: 'day'`; a fintech dashboard might get `studio-light`.

1. **Palette**: `applyPaletteCSS(makePalette({...}))` once at startup (or paste the resulting `--bg … --text` values into `:root`).
   Brand color that must be visible → `accentHue` (playbook §2). Tailwind: map `colors: { bg: 'var(--bg)', accent: 'var(--accent)', … }`.
2. **Film layer**: `class="cine-root"` on body/app root gives grain + vignette. Tune with `--grain` (0.03-0.08) and `--vignette` (0.3-0.6);
   use lower values on light themes.
3. **One light source**: `cine-keylight` on the hero section (move it with `--kx/--ky` toward where the eye should go).
   Flat solid backgrounds look like a template.
4. **Depth**: 3 planes. Background (`cine-depth-far`, blurred/dim), content, and one hero element (`cine-depth-near`, shadow, slight float).
   `cine-glass` for cards that sit over imagery.
5. **Type**: one display size far bigger than everything else (`cine-display`), a small spaced eyebrow (`cine-eyebrow`),
   a calm lede (`cine-lede`). Max 2 font families, 3 weights. The headline states the promise, it is not a label.
6. **Choreography**: `data-reveal` + `style="--i:N"` on elements in reading order, and this script:
   ```js
   const io = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting) { e.target.classList.add('is-in'); io.unobserve(e.target); } }), { threshold: .15 });
   document.querySelectorAll('[data-reveal]').forEach(el => io.observe(el));
   ```
   React: same in a `useEffect`, or Framer Motion with `transition={{ ease: [0.16, 1, 0.3, 1], duration: 1.1, delay: i * 0.12 }}`.
7. **Signature moment**: one element does something memorable after load (product ring ignites, number counts up, map draws its route).
8. **Dashboards**: dark or light per brief. Exactly one hero metric with the glow/accent; other charts muted (same focal rule as charts,
   see python-charts-images.md). Keep grain ≤ 0.03 so numbers stay crisp.
9. Never sacrifice usability: contrast ≥ 4.5:1 for body text, hit targets ≥ 44px, respect `prefers-reduced-motion` (the CSS does).

Put the BRIEF in an HTML comment (or `/* */` in a component file). CAMERA becomes "motion": what moves, in what order, how fast.
