# Adapter: Blender (bpy scripts) (tested headless: Blender 5.3 via `pip install bpy`, Cycles CPU)

Kit: `assets/snippets/blender_cinema.py` + `assets/snippets/cinema_kit.py` (palette + film_finish).

Run: `bpy-python scene.py` (Python 3.13 with bpy 5.3, numpy and Pillow). Plain `python3` is 3.12 and has no bpy.

```python
import bpy
from cinema_kit import make_palette, film_finish
exec(open("blender_cinema.py").read())          # or paste the kit here
bpy.ops.wm.read_factory_settings(use_empty=True)

P = make_palette(hue=28, scheme="complementary", light="golden", vivid=0.6)    # from the brief
cinema_setup(P, samples=64, res=(1920, 1080), agx_look="AgX - Medium High Contrast", world_strength=0.8)
# … build the subject; materials: material("stone", P["fill"]["linear"], roughness=0.7)
make_emissive(gem, P["accent"]["linear"], 10)    # focal glow only (5-15; higher clips to white)
light_setup(P, [hero], "golden-rim")            # golden-rim | rembrandt | backlit | top-noir | product | overcast
direct_camera([hero], SHOTS, hold=6)            # auto-framed keyframed shots (az/el/zoom/push/orbit/fov/aim)
render_still("raw.png", frame=40)
film_finish("raw.png", "final.png", look="warm-film", frame="scope")
```

- **Colors are LINEAR in Blender.** Use `P[...]["linear"]` for materials/world, and `P[...]["rgb"]` only for light colors (the kit does this).
- **AgX** is the filmic base. Pick the look by feeling: Punchy (kids/neon), Medium High Contrast (default drama),
  Base Contrast (natural), Low/Very Low Contrast (dream/pastel), Greyscale (noir).
- Blender is Z-up: in shots, az 0 = camera in front (-Y), 90 = +X side. Roll/shake/cut aren't in the Blender director;
  keyframe them by hand when the brief needs them.
- Grade, bloom and letterbox are done by `film_finish` on the rendered PNG. This works the same in every Blender
  version (the compositor API changed in 5.0).
- Atmosphere: `cinema_setup(..., mist=0.005)` adds volumetric depth (slow in Cycles; use EEVEE for previews).
- Animation: `render_animation("frames/")`, then grade + encode with the ffmpeg chain in video.md.
- Speed: CPU Cycles at 960×540 / 24 samples took ~10 s per frame in testing. Use GPU or EEVEE for long animations.
