# Adapter: video — ffmpeg finishing, Remotion, manim, capturing web scenes

A film is time. The brief's STORY becomes a beat sheet: **0-2 s establish → 2-6 s build → signature beat → 1-2 s hold → out.**
Cut on action or on the beat of the music; hold shots 3-7 s (action: 1.5-3 s).

## ffmpeg film finish (tested, ffmpeg 6+)
Look → filter values (same intent as the kit's LOOKS):
```bash
# teal-orange, 2.39:1 letterbox, fade in/out
ffmpeg -i in.mp4 -vf "eq=contrast=1.12:saturation=1.1,\
colorbalance=rs=-0.05:gs=0.02:bs=0.05:rh=0.07:gh=0.02:bh=-0.05,\
vignette=angle=PI/4.5,noise=alls=6:allf=t,\
drawbox=x=0:y=0:w=iw:h=(ih-iw/2.39)/2:color=black:t=fill,\
drawbox=x=0:y=ih-(ih-iw/2.39)/2:w=iw:h=(ih-iw/2.39)/2:color=black:t=fill,\
fade=t=in:st=0:d=1" -c:v libx264 -preset veryfast -crf 20 -pix_fmt yuv420p out.mp4
```
| look | eq | colorbalance (shadows rs/gs/bs, highlights rh/gh/bh) | extra |
|---|---|---|---|
| warm-film | contrast=1.08:saturation=1.05 | -0.02/0.01/0.03, 0.05/0.02/-0.03 | noise alls=8 |
| teal-orange | contrast=1.12:saturation=1.1 | -0.05/0.02/0.05, 0.07/0.02/-0.05 | |
| noir | contrast=1.35:saturation=0 | 0 | noise alls=12, vignette=PI/3.5 |
| bleach | contrast=1.25:saturation=0.55 | 0/0.01/0.02, 0.02/0.02/0.01 | |
| cold-thriller | contrast=1.15:saturation=0.8 | -0.03/0.03/0.05, 0/0.02/0.02 | |
| pastel | contrast=0.9:saturation=0.85:brightness=0.05 | 0.03/0/0.05, 0.04/0.02/0.03 | no vignette |
| neon | contrast=1.15:saturation=1.3 | 0.02/-0.02/0.06, 0.03/0/0.04 | |
| vintage | contrast=0.95:saturation=0.65:brightness=0.04 | 0.03/0.01/-0.02, 0.06/0.04/0 | noise alls=14 |
Image sequences: `ffmpeg -framerate 24 -i frames/f_%04d.png -vf "…" out.mp4`. Single frames: `film_finish` from cinema_kit.py.

## Remotion (React video) — untested here, standard API
- Palette: import makePalette (palette.js with `export`) and use `P.bg.css` etc.
- Grade/vignette/grain: an `<AbsoluteFill>` overlay with the CSS from cinema-ui.css (`.cine-root::before/::after` styles),
  and `style={{ filter: 'contrast(1.12) saturate(1.1)' }}` on the scene layer.
- Motion: `interpolate(frame, [0, 30], [0, 1], { easing: Easing.bezier(0.16, 1, 0.3, 1), extrapolateRight: 'clamp' })`.
  Never use linear easing for camera or titles.
- Titles: the overlay's title styles (t-epic, t-scifi…) as React components with fade/blur-in.
- three.js inside Remotion: `@remotion/three`, drive time from `useCurrentFrame() / fps` instead of a clock.

## manim (math / explainer animation) — untested here, standard API
- `config.background_color = P["bg"]["css"]`; use `P["accent"]["css"]` for the ONE object being explained, `muted(P)` for the rest.
- `rate_func=smooth` (or `there_and_back_with_pause`) everywhere; `run_time` 1.5-3 s; `self.wait(1)` after each beat.
- Finish the rendered mp4 with the ffmpeg chain (use `clean` or `warm-film`, grain ≤ 4, so text stays sharp).

## Capturing a three.js / web scene to video
Render frames deterministically: drive `t` from a frame counter (`t = frame / 24`) instead of the clock, then capture
each frame (Playwright screenshot or `canvas.toDataURL`) and encode with ffmpeg as above.
