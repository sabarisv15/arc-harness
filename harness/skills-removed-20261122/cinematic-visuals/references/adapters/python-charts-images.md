# Adapter: Python — matplotlib, plotly, seaborn, PIL images, and finishing ANY image (tested)

Kit: `assets/snippets/cinema_kit.py` (copy next to the script, `from cinema_kit import *`, or paste it in).
Contains `make_palette` (same output as palette.js), `apply_mpl_style`, `glow_line`, `muted`, `headline`, `plotly_template`,
`grade_array`, `film_finish`.

## Charts: a cinematic chart is a story with one hero
BRIEF for a chart: STORY = the single insight; FOCAL = the one series/bar/point that proves it; FEELING drives hue.
```python
P = make_palette(hue=18, scheme="analogous", light="dusk", vivid=0.7)   # heat story → warm hue
apply_mpl_style(P)
fig, ax = plt.subplots(figsize=(12, 6.75))                              # 16:9
for name, y in others: ax.plot(x, y, color=muted(P, "40"), linewidth=1.4)   # context: quiet
glow_line(ax, x, hero_y, P["accent"]["css"])                            # hero: glowing accent
ax.annotate("Chennai  +2.3°C", (x[-1], hero_y[-1]), xytext=(-150, 18), textcoords="offset points",
            color=P["accent"]["css"], fontsize=13, fontweight="bold")   # label the hero directly, no legend
headline(ax, P, "Chennai is warming faster than any other metro",       # headline = the insight
         "Average annual temperature, °C · 1960–2025")                # small subtitle, never overlaps
fig.savefig("raw.png"); film_finish("raw.png", "chart.png", look="warm-film", vignette=0.25, grain=0.025)
```
Rules: label the hero directly instead of a legend, so nothing is matched by color. Grey everything else. One accent
color only. Headline states the finding. Use `light: 'day'`/`'studio-light'` for reports that will be printed.
Keep chart grain ≤ 0.03 and vignette ≤ 0.3 so data stays readable.
Plotly: `fig.update_layout(template=plotly_template(P))`, hero trace `line=dict(width=4, color=P["accent"]["css"])`, others `muted(P)`.

## Generated images / posters / thumbnails (PIL or HTML → PNG)
Compose on a grid (rule of thirds), use one light direction (radial gradient from the key side), give text a
scale contrast of 4-6×, then `film_finish(src, dst, look=…, frame="none"|"wide"|"scope")`.

## Finishing any image
`film_finish` works on any PNG/JPG: matplotlib output, Blender renders, screenshots, video frames, AI-generated images.
It applies bloom (from the brightest areas only), the grade look, vignette, grain and optional letterbox, with the same
look names as the web kit.

Put the BRIEF in a `"""BRIEF … """` docstring at the top of the script.
