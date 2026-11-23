---
name: chart
description: Draws a bar, line, pie or scatter chart from a CSV file and saves it as a PNG with matplotlib, or as a simple SVG bar chart when matplotlib is missing. Use this skill whenever the user asks for a chart, graph, plot or any figure of numbers, even when they only ask to show the numbers visually, and whenever a report, document or slide deck needs a chart image. Do not use for reading, cleaning or summarising spreadsheet data or for writing .xlsx files; use xlsx instead, then chart for the picture.
compatibility: python3; matplotlib for PNG and all chart kinds (without it, an SVG bar chart of the first series only)
---
# chart

Turn a small table of numbers into a chart image that a report, document or deck can embed.

## Steps
- [ ] Write the data to `/work/chart_data.csv` from Python, using computed values rather than numbers typed from memory. Header row first; column 1 holds the labels (x values); each further column is one series, and its header becomes the legend name.
- [ ] Run:
      `python3 /work/.skills/chart/scripts/mkchart.py /work/chart_data.csv /work/chart.png --kind bar --title "..." --xlabel "..." --ylabel "..."`
      `--kind` is `bar` (default), `line`, `pie` or `scatter`. Put units in the axis labels, e.g. `--ylabel "Sales (INR lakh)"`.
- [ ] Read the line the script prints; it names the file actually written.
- [ ] Several charts: make the first one and run Verify on it, then make the rest the same way.
- [ ] Embed that file in the deliverable (an image in the PDF, Word file or slide built with the pdf, docx or pptx skill) or give the user its path.
- [ ] The commands here are the scripts' full usage: run them, do not read their source.

## Gotchas
- Every value cell must be a plain number. Empty cells are drawn as 0, and text such as `n/a`, `12%` or `1,200` stops the script with `ValueError`. Clean these in Python first.
- Without matplotlib the script writes an `.svg` with the same base name (e.g. `/work/chart.svg`) instead of the PNG. That fallback ignores `--kind`, `--xlabel` and `--ylabel`, draws only the first series as bars, cuts labels to 12 characters and cannot draw negative values. Use the `.svg` path it prints; convert it to PNG before a pptx or docx file uses it.
- `pie` uses only the first series. `line` and `scatter` treat column 1 as categories in file order, not as a numeric axis, so sort the rows before writing the CSV.
- The script uses matplotlib's default font, which has no Tamil glyphs: Tamil labels and titles come out as empty boxes, and matplotlib warns `Glyph ... missing from font(s)`. Write chart text in English and put the Tamil wording in the surrounding document.
- matplotlib picks the image format from the output extension (`.png`, `.svg`, `.pdf`).

## Verify
1. Check the printed line. A pass with matplotlib looks like `wrote /work/chart.png (2 series, 12 points, matplotlib)`: the series count equals the number of value columns, and the points count equals the number of data rows. The fallback prints `wrote /work/chart.svg (SVG fallback, no matplotlib)`.
2. If a count is wrong, a `Glyph ... missing` warning appears, or the script fails, fix the CSV or the labels and run it again. Stop after 2 fix rounds and tell the user what is still wrong.
3. When the layout matters, look at the PNG once with `view_pages` (it reads PNG, JPG and WEBP, not SVG).
