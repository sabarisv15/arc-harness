---
name: chart-design
description: Load before making any chart, graph or plot, or the charts, stat tiles, meters and sparklines of a dashboard, in any medium - an HTML page, a matplotlib or plotly script, a rendered PNG, or a chart inside an xlsx or pptx file. Covers choosing the form, colour (Arcnave's own checked palette and a checker script), marks, labels, hover, light and dark, and accessibility.
---

# Chart design

Work through the steps in order. Colour is step 2 on purpose: most weak charts start from colours and fit the data
to them afterwards. For an HTML page, page-design's panel rules still apply; this skill adds the chart rules.

## 1. Pick the form from the question

Ask what the reader must do with the numbers, then pick the form that does exactly that.

| The reader must... | Use |
|---|---|
| Read one current value (maybe with its change) | A stat tile: label, value, signed change against a named period, optional sparkline. Not a chart |
| Read a few headline numbers | A row of stat tiles |
| See one ratio against a limit | A meter (a filled track) |
| Compare amounts across categories | Bars, sorted unless the categories have their own order; horizontal when names are long |
| Follow a trend over time | A line (an area only for a single series) |
| Tell several series apart | Grouped or stacked bars, or several lines |
| Care about one series among many | Highlight that one in colour, the rest in a quiet grey |
| See above or below a baseline or target | Diverging bars, or a line against a drawn baseline |
| See how one whole splits | Ranked bars of the parts; one stacked bar only for a quick glance at up to 6 parts |
| See before and after per item | Two dots per row joined by a line |
| Read more than about 7 classes that all matter | A table, or a table beside a small chart |

Forms that mislead, and what to do instead:
- **Two value axes on one plot** (two y-scales): never. The match between the scales is arbitrary and invents a
  relation. Use two charts one above the other, or index both series to 100 at the start on one axis.
- **A chart with one bar**, or a **pie with two slices**: show the number as a stat tile.
- **A pie or donut of close values**: ranked bars, or just the numbers.
- **A ninth series**: fold the tail into "Other" or split into small multiples; never invent another colour.
- Axes start at zero for bars. Lines may zoom in, but say so on the axis.

## 2. Colour by the job it does

Each colour in a chart does one of four jobs. Decide the job first, then take the colours from that job's set.

- **Identity** (which series): the categorical set below, taken **in its fixed order** from slot 1. Never cycle,
  never pick by taste. One series uses slot 1 for every bar; do not shade bars by their value.
- **Magnitude** (how much): one hue, light to dark (the sequential ramp). Never a rainbow.
- **Polarity** (which side of a baseline): two opposite hues with a neutral grey in the middle.
- **State** (good, warning, critical): the status set, always with an icon and a word, never colour alone, and never
  reused as "series 4". A chart uses series colours or status colours, not both.
- **Ordered categories** (stages, tiers, age bands) take steps of the one-hue ramp, so the order shows in the colour.
- **Colour follows the entity.** Once "Chennai" is green it stays green in every chart on the page, and filtering
  out other series never repaints it. Map colours by name, not by row position.
- When the user or the project has its own palette, use it, and run the checker on it.

### Arcnave chart palette (Arcnave's own, checked with scripts/check_palette.py)

Categorical, in this order. Light values are for a white chart ground (`#ffffff`), dark values for `#161a18`.

| Slot | Hue | Light | Dark |
|---|---|---|---|
| 1 | leaf green | `#1d7f5f` | `#3fae86` |
| 2 | burnt orange | `#d9620f` | `#f0803a` |
| 3 | blue | `#2f62c9` | `#6b95ec` |
| 4 | plum | `#a8327a` | `#d65fa3` |
| 5 | ochre | `#b98900` | `#d9a92a` |
| 6 | violet | `#7048b8` | `#a283e6` |

- Every slot clears 3:1 against its ground (light 3.16-6.35, dark 5.04-8.08).
- Neighbours in this order stay apart for typical vision and under deuteranopia and protanopia simulation.
- Where any two marks can sit side by side (scatter, maps, small multiples), use **at most slots 1-4**; slot 5
  collapses into slot 2 for deuteranopes. Past four there, fold into "Other" or facet.
- Sequential (light): `#d8efe3 #a9d9c0 #74bd9c #3f9c78 #1d7f5f #12614a #0a4434`.
  Sequential (dark, low to high): `#163a2c #1f5a43 #2a7d5c #3fae86 #74cba7 #b2e3cd`.
- Diverging: light `#2f62c9 #9db5e6 #eceeed #f0b48a #d9620f`; dark `#6b95ec #3a5482 #3a3f3c #8a5530 #f0803a`.
  Equal steps on each arm, grey in the middle.
- Status: light good `#2e8b47`, warning `#c08400`, critical `#a51d1d`; dark `#7ad69a`, `#e9b23c`, `#d64545`.
  Red, amber and green always crowd together for colour-blind readers, which is why the icon and word are required.
- Ink: light text `#1b211e`, secondary `#4f5a54`, axis labels `#66716b`, grid `#e3e8e5`, baseline `#b9c2bd`;
  dark text `#eef2ef`, secondary `#b7c1bb`, axis labels `#8d9892`, grid `#2a302d`, baseline `#46504b`.
  All label inks clear 4.5:1; grid and baseline are meant to be faint.

### Check any palette you use

```bash
python3 /work/.skills/chart-design/scripts/check_palette.py "#1d7f5f,#d9620f,#2f62c9" --bg "#ffffff"
python3 /work/.skills/chart-design/scripts/check_palette.py "#..." --bg "#161a18" --all-pairs   # scatter, maps
python3 /work/.skills/chart-design/scripts/check_palette.py "#..." --bg "#ffffff" --text        # text colours
```

Give the colours in series order and the real chart ground. Run it once per theme. FAIL: change a colour or reorder.
WARN on a pair: ship direct labels or a second encoding (shape, dash, position). WARN on contrast: values must be
readable another way (visible labels or the table view). A palette you made up and did not check is not done.

## 3. Marks and spacing

- Thin marks with air around them: bars at most about 24px thick with a small rounded end away from the baseline,
  lines 2px with round joins, dots at least 8px across, area fills as a light wash (about 10% opacity).
- Separate touching fills (stacked segments, adjacent bars) with a 2px gap in the ground colour, not an outline.
  Give dots that overlap lines a 2px ring in the ground colour.
- Grid and axes: solid 1px hairlines one step off the ground, never dashed. Fewer gridlines when labels carry values.
- Place marks, ticks and labels from one scale; round tick values (0, 500, 1,000; 10K, 20K).

## 4. Labels, legend and the table view

- Two or more series: always a legend, in the series order, with a swatch shaped like the mark (a square for bars,
  a short line for lines). One series: no legend box; the title names it.
- Label selectively: the last point, the peak, the one series the story is about. Never a number on every point.
- Text is never in the series colour. Values, labels and legends use the ink colours; the coloured swatch or mark
  beside them carries identity. Inside a filled block, use white or near-black, whichever reads.
- A label that does not fit inside its bar goes outside the end, or into the tooltip and the table; never clipped.
- When line end-labels would collide, use short leader lines or small multiples instead of nudging them apart.
- A big standalone number (hero figure, stat tile) uses the page's text face with normal figures; tabular figures
  only in columns that must line up (tables, axis ticks).
- **Every chart has a table view**: a toggle or a table right under it with the same numbers. In a static image,
  put the key numbers in the caption or the reply.

## 5. Hover in HTML charts

- An HTML chart ships with hover by default. Lines and areas: a vertical guide that snaps to the nearest x and one
  tooltip listing every series at that x. Bars, dots and cells: each mark shows its own tooltip and lifts slightly.
- Hit areas are bigger than the mark: at least about 24px, including the gap; for dense scatter, pick the nearest
  point to the pointer.
- In the tooltip the value is the strong text and the series name the quiet one; key rows with a short line of the
  series colour.
- Keyboard focus shows the same tooltip as hover (`tabindex="0"` on marks, or arrow keys on the chart).
- The tooltip adds; it never is the only way to read a value (labels or the table view cover it).
- Insert names from data with `textContent`, never by building HTML strings.
- Filters (date range first, then other dimensions) sit in one row above all the charts they control, and every
  chart, tile and table below follows them.
- With Web off no chart library loads, so draw HTML charts with SVG or canvas by hand; a library only with Web on,
  as page-design says.

## 6. Light, dark and accessibility

- Dark mode is chosen, not flipped: take the dark column, check it on the dark ground, keep the same order so each
  entity keeps its hue family.
- In HTML, set the chart colours as role-named CSS variables (`--series-1`, `--ink-axis`, `--grid`) on `:root` and
  redefine them in the dark block, so the chart body never holds a literal hex.
- Give the chart a title that states the finding, `role="img"` with an `aria-label` (or a `<figure>` with a
  `<figcaption>`) saying what it shows, and the table view for exact values.
- Hatching (45 degree lines) is a backup channel for print or forced colours, never decoration.

## 7. Other media

- **matplotlib / plotly:** set the palette explicitly in slot order (`prop_cycle`, `color_discrete_sequence`), remove
  the top and right spines, light solid grid, one y-axis (never `twinx`), label the end of lines, save at 2x scale,
  and write the key numbers in the reply or caption since a PNG has no hover or table view.
- **xlsx / pptx charts:** set each series colour from the palette by name, delete chart junk (3D, shadows, heavy
  borders), one value axis, data labels only where they help, and keep the source table on a sheet or in the notes.

## 8. Look before calling it done

Render it once (or use the page-checking tool once, as page-design says) and look for colliding labels, clipped
text, marks outside the frame and a missing axis band. Fix what you see in one pass.
