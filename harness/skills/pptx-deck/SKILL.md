---
name: pptx-deck
description: Builds a PowerPoint deck (.pptx) from a Markdown outline, with a title slide, one slide per level-2 heading, bullets, paragraphs, speaker notes and PNG or JPG images, then checks every slide for overflow and overlap and renders the slides to images to look at. Use this skill whenever the user asks for slides, a deck, a presentation or a .pptx file, even a single slide. Do not use for a printed handout or report; use pdf-report (PDF) or docx-writer (Word) instead.
compatibility: python3 with python-pptx (without it, images become text and speaker notes are dropped); LibreOffice (soffice) and poppler (pdftoppm) for render.py
---
# pptx-deck

Write the deck as a short outline file, convert it to .pptx, then check and look at every slide.

## Steps
- [ ] Write `/work/<name>.outline.md` in this shape:
      ```
      # Deck title
      Optional subtitle line
      ## Slide title
      - bullet
        - sub-bullet (2 spaces of indent per level)
      1. numbered point
      A plain sentence.
      > speaker note line
      ![](/work/chart.png)
      ```
- [ ] For a chart, make the PNG first with the chart skill, then add its `![](/work/...png)` line under the slide.
- [ ] Run: `python3 /work/.skills/pptx-deck/scripts/outline2pptx.py /work/<name>.outline.md /work/<name>.pptx`
- [ ] Read the printed line, e.g. `wrote /work/<name>.pptx: 9 slides, 31 text paragraphs, 2 images (python-pptx)`, then run the Verify loop.
- [ ] The commands here are the scripts' full usage: run them, do not read their source.

## Gotchas
- The `# ` line becomes a separate title slide (the title is "Deck" if it is missing), and lines between it and the first `## ` become its subtitle. The slide count is the number of `## ` headings plus one.
- Under a slide every non-empty line is kept: `- `, `* ` or `+ ` bullets, `1.` numbered lines (shown with their number, no bullet), plain sentences (no bullet), `> ` speaker notes and whole-line `![](path)` images. `**bold**` becomes bold; other Markdown stays literal.
- Text is a fixed 20 pt (18 pt for sub-bullets) and is never shrunk, so many or long bullets run past the bottom of the box. Keep to about 6 one-line bullets per slide and split a fuller slide into two. `overflow.py` flags the slides that do not fit.
- On a slide with text and images, the text box takes the left half and the images are fitted, aspect kept, into the right half, stacked when there are several. A slide with only images gives them the whole body area. Keep text on an image slide short, since the box is half as wide.
- Images must be existing PNG or JPG files. An SVG or a missing file prints `image skipped <path> <error>`, and the slide gets no picture. If the chart skill fell back to SVG, the deck cannot show that chart.
- Without python-pptx (the line ends `(stdlib; images listed as text)`), images appear as `[image: path]` text, speaker notes are dropped, and slides are plain text boxes.
- `overflow.py` estimates from average character widths; it can miss a tight slide or flag a borderline one. The rendered images decide.
- Size the deck to the content and the time the user has, one idea per slide. Ask about length only if the user gave no hint.
- Tamil and English text both work (UTF-8); check in the render that Tamil shows as letters, not boxes.

## Verify
1. Content: `grep -c '^## ' /work/<name>.outline.md` plus one must equal the slide count the script printed, the paragraph count must equal the number of text lines you wrote under the `## ` headings, and the output must contain no `image skipped` line.
2. Layout estimate: `python3 /work/.skills/pptx-deck/scripts/overflow.py /work/<name>.pptx` prints JSON with `status` (`ok` or `issues_found`), `issues` (each with `slide` and `kind`: `overflow` with `needed_in` against `box_in`, `image_overlap`, or `off_slide`) and `per_slide` text fill percentages. A pass is `"status": "ok"`.
3. Render: `python3 /work/.skills/pptx-deck/scripts/render.py /work/<name>.pptx --dpi 150` converts to PDF with LibreOffice and writes one PNG per slide; it prints JSON with `pages` (must equal the slide count) and the `images` paths. An `error` key means nothing was rendered.
4. Look at every slide image (`view_pages` on each PNG, or `read` when it shows images), the flagged slides first, asking "Does any text run past its box or the slide edge, overlap a picture, or show as boxes?". Look as a fresh reader, not as the author: a separate `view_pages` question per slide works well. A pass is no cut-off or overlapping text on any slide.
5. If any check fails, fix the outline (split slides, shorten bullets), then re-run the whole chain: convert, overflow.py, render, look at every slide again, since a fix can push text onto another slide. Stop after 2 fix rounds and tell the user what is still wrong.
