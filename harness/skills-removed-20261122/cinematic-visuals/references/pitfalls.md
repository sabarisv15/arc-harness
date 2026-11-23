# Pitfalls (each of these was seen in real outputs)

1. **Washed-out white frame.** Cause: boosting a sun that already had an additive glow sprite, or bloom radius > 0.6,
   or exposure > 1.2. Fix: keep the kit's default bloomThreshold 1.0; push only 1-3 objects past 1.0; exposure 0.85-1.05.
2. **Subject cut off or tiny.** Cause: hand-typed camera coordinates. Fix: use `createDirector` with the subject; adjust only `zoom`.
3. **Square particles.** `PointsMaterial` without `map: softDot()`. Add the map, `transparent:true, depthWrite:false`.
4. **`Failed to resolve module specifier "three/addons/..."`**: the importmap is missing the `"three/addons/"` key.
5. **Mixed versions**, e.g. three@0.160 for the core and 0.170 for addons. Use the same version in both keys.
6. **Old API on new three**: `outputEncoding`, `sRGBEncoding`, `texture.encoding` do not exist after r152.
   Use `outputColorSpace` / `colorSpace` with `THREE.SRGBColorSpace`.
7. **Black screen, no error.** Usually the loop calls `renderer.render` after `cinema.render` (it overwrites the frame), or the
   camera is inside an object. Remove the old render call.
8. **Variable used before defined.** `const` declared below the first `animate()` call. Create cinema/director/dust
   before calling `animate()`.
9. **Fog color ≠ background.** A hard line at the horizon. Set both to `P.bg.hex` from makePalette.
10. **Title on top of the subject.** Keep the title bottom-left; frame the subject centre/right (rule of thirds).
11. **Literal tag text inside comments.** Writing script/style tag names inside an HTML comment or JS string can break
    the page. Describe them in words instead.
12. **Everything moves fast.** Wing flaps, wheels and pedals can be fast; camera, clouds, particles and lights must be slow.
13. **Huge shadow maps everywhere.** One shadow-casting light, mapSize 2048, tight shadow camera bounds. More costs FPS.
14. **Black metal / tiny square highlights.** Metal or clearcoat with no environment map. Call
    `addStudioEnv(renderer, scene, 0.5)` and keep roughness ≥ 0.25 on hero metal.
15. **Same look every time.** Template colors, "Title"/"Subtitle line" or a brief that would fit any subject.
    Re-derive hue from the subject and pick genre/camera/grade from the playbook.
16. **Particles that don't belong.** Snow in a desert, embers in an office. Choose by place, or use none.
17. **White objects glow like light bulbs.** White/very light materials under a strong key go above 1.0 and bloom.
    Keep albedo colors at or below ~0xe6e2da, keep key intensity ≤ 3 (spotlights ≤ 80), and only raise light on a
    signature beat briefly. If the hero glows and it isn't a light source, lower the key or exposure (0.85-0.95).
18. **Complementary hue looks wrong.** The math partner isn't always the genre's partner (magenta's complement is green,
    but synthwave wants cyan). Use `accentHue` to force the pair the genre expects.
19. **Glow turns yellow-green.** Bright orange/amber pushed past 1.0 shifts toward yellow (and green fringes in bloom)
    under ACES tone mapping. For warm glows use a deeper, more saturated base (`0xff6a1a`, not `0xffb35c`) and boost ×2-3.
20. **The brief's color never appears.** In dark scenes the base hue only tints the background. Put the must-see color
    in `accentHue` (see playbook §2).
