# Adapter: SVG, CSS 3D, canvas, p5.js, GLSL (tested templates in assets/templates/)

Always write the BRIEF first (SKILL.md Step 2). Then paste `assets/snippets/palette.js` and call
`applyPaletteCSS(makePalette({...}))`, so every color comes from `var(--bg)`, `var(--key)`, `var(--rim)`,
`var(--accent)`, `var(--second)`, `var(--text)`. In p5/GLSL, read `P.accent.css` etc. or convert hex to vec3.
Paste `assets/snippets/cinema-overlay.html` with the frame/title classes from the brief.
The templates in `assets/templates/` show working techniques; their colors and text are placeholders to replace.

The film grade looks also apply in 2D:
- noir → `filter: grayscale(1) contrast(1.35)` on the scene
- vintage → `filter: sepia(.35) saturate(.7) contrast(.95)`
- pastel → `filter: saturate(.85) brightness(1.06) contrast(.9)`
- neon → `filter: saturate(1.3) contrast(1.15)` + stronger glow

## SVG
- **Glow = bloom.** Put this in `<defs>` and add `filter="url(#glow)"` to the 1-3 brightest shapes:
  ```svg
  <filter id="glow" x="-50%" y="-50%" width="200%" height="200%">
    <feGaussianBlur stdDeviation="8" result="b"/>
    <feMerge><feMergeNode in="b"/><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge>
  </filter>
  ```
- **Depth with layers.** 3+ layers far→near; far layers are lighter, hazier (`feGaussianBlur stdDeviation="3"`), and move slower.
- **Grain + vignette** as the last two rects (see `svg-cinematic.html`).
- `viewBox="0 0 1600 900" preserveAspectRatio="xMidYMid slice"` = full-bleed 16:9 frame.
- Gradients everywhere instead of flat fills. Line art: animate `stroke-dashoffset` to draw it in.
- Repeated elements (stars, dots) are generated with a small JS loop, not typed by hand.

## CSS 3D
- `perspective: 1200-1600px` on the stage; `transform-style: preserve-3d` on every 3D parent.
- Glass: `backdrop-filter: blur(14px)`, gradient background with alpha 0.03-0.15, 1px white border at 0.18 alpha.
- Ambient light = two huge blurred colored blobs behind everything (`filter: blur(80px)`), slowly floating.
- Mouse tilt must be **smoothed** (`current += (target - current) * 0.06` in a rAF loop), never direct.
- Light sweep across cards with a moving `linear-gradient` pseudo-element.

## p5.js
- Trails: draw a translucent background rect each frame (`fill(bg, 10-20)`) instead of `background()`.
- `blendMode(ADD)` for light-like strokes; reset to `BLEND` after.
- Color from a palette gradient (`lerpColor`), driven by speed/age, never `random(255)` per channel.
- Fade every particle in and out over its life (`sin(PI * life / maxLife)`), so nothing pops.
- `pixelDensity(min(devicePixelRatio, 2))`; handle `windowResized`.

## GLSL (fullscreen fragment shader)
- Use domain-warped fbm (see `glsl-shader-cinematic.html`); it is the most reliable "beautiful" base.
- Finishing order: contrast push (`smoothstep`) → vignette → soft tone curve `c/(c+0.55)*1.4` → grain.
- Do NOT apply `pow(c, 1/2.2)` on top of colors you already chose in sRGB; it washes everything out.
- Keep `uTime * 0.05-0.1`; render at `devicePixelRatio ≤ 1.5` for performance.
- Show compile errors on screen (template does this), so a broken shader is visible, not a black page.
