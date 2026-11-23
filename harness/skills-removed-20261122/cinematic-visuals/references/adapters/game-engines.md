# Adapter: game engines — Unity, Godot, Unreal (NOT tested here; standard settings names)

The brief, palette and playbook work the same. Use the palette's hex/linear values for skybox, fog, lights and emissives.
Map the kit's look values onto the engine's post-processing stack.

| Kit concept | Unity URP (Volume + overrides) | Godot 4 (WorldEnvironment / Environment) | Unreal 5 (Post Process Volume) |
|---|---|---|---|
| ACES/filmic tone map | Tonemapping: ACES | Tonemap: ACES (or AgX in 4.4+) | Default (ACES-based filmic) |
| bloom, threshold 1 | Bloom: Threshold 1, Intensity 0.5-1.5, Scatter 0.6 | Glow: enabled, HDR Threshold 1.0, Bloom 0.1-0.3 | Bloom: Method Standard, Intensity 0.5-1.5, Threshold 1 |
| contrast / saturation | Color Adjustments: Contrast (+10…+35), Saturation | Adjustments: Contrast 1.05-1.35, Saturation | Color Grading → Global: Contrast, Saturation |
| shadows/highlights tint | Split Toning (shadows cool, highlights warm), or Shadows Midtones Highlights | Adjustments color correction (gradient/LUT) | Color Grading → Shadows / Highlights tint |
| lift (raised blacks) | Lift Gamma Gain: Lift up | LUT or Adjustments brightness | Color Grading → Shadows Offset |
| vignette | Vignette 0.25-0.55 | (shader or CanvasLayer TextureRect with radial gradient) | Image Effects → Vignette Intensity |
| grain | Film Grain: Medium, 0.2-0.5 | (CanvasLayer noise shader) | Image Effects → Grain Intensity |
| chromatic aberration | Chromatic Aberration 0.1-0.3 | (shader) | Chromatic Aberration 0.1-0.5 |
| fog = background color | Lighting → Environment Fog color = bg | Fog: Light Color = bg, Volumetric Fog for god rays | Exponential Height Fog: Inscattering color = bg |
| depth of field | Depth of Field: Bokeh, focus on hero | CameraAttributes: DOF Blur Far/Near | Depth of Field: Focal Distance on hero |

Camera: use Cinemachine (Unity), a Path3D + PathFollow3D with eased tween (Godot), or Sequencer + CineCameraActor (Unreal).
Translate the shot schema: az/el around the hero's bounds center, distance = radius / sin(fov/2) × zoom, ease in-out.
Glow budget: only emissive materials above 1.0 (HDR color intensity 2-4) bloom. Keep that to 1-3 focal objects.
Particles: engine particle systems with the playbook's particle choice (snow/rain/embers/dust/fireflies), slow and sparse.
Put the BRIEF as a comment block at the top of the main script / scene description.
