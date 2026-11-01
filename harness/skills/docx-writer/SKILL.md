---
name: docx-writer
description: Creates an editable Word document (.docx) from a Markdown-style text file, with title, headings, paragraphs, lists, bold, italic, tables and PNG or JPG images, then checks it and renders its pages to images to look at. Use this skill whenever the user asks for a Word file or a .docx, or for an editable document such as a letter, report, notes, minutes or worksheet, even if they do not name the format. Do not use when the user wants a PDF or a fixed printable layout; use pdf-report instead. Do not use for slides; use pptx-deck.
compatibility: python3 with python-docx (without it, a plain writer with no images, bold, italic or list styles); LibreOffice (soffice) and poppler (pdftoppm) for render.py
---
# docx-writer

Write the content as a simple Markdown file, convert it to a real .docx, then check it and look at the rendered pages.

## Steps
- [ ] Write `/work/<name>.md` in UTF-8 using only these markers:
  - `# Title`, `## Heading`, `### Subheading`
  - one paragraph per line, with blank lines between blocks
  - `- bullet` or `* bullet`; `1. item` for numbered lists
  - `**bold**`, `*italic*` and `` `code` `` inside a line
  - tables as `| a | b |` rows; the first row is the header; a `|---|---|` separator row is allowed and skipped
  - `![short description](/work/chart.png)` alone on its own line for a PNG or JPG image (make charts first with the chart skill)
  - `---` on its own line for an empty spacer paragraph
- [ ] Run: `python3 /work/.skills/docx-writer/scripts/md2docx.py /work/<name>.md /work/<name>.docx`
- [ ] Read the printed lines: `wrote ... (python-docx)` means full formatting; `wrote ... (N blocks)` means the stdlib fallback ran (see Gotchas). An `image skipped` line and exit code 2 mean an image was not embedded.
- [ ] Run the Verify loop, then give the user the path.
- [ ] The commands here are the scripts' full usage: run them, do not read their source.

## Gotchas
- Each line becomes its own paragraph; wrapped lines are not joined. Write every paragraph on a single line.
- Other Markdown is not understood: `####` headings and links come through as literal text, and nested bullets lose their indentation.
- An image must be the whole line. An image written inside a sentence stays as literal `![...](...)` text. Images are scaled down to the page width (A4 page by default) and never enlarged. SVG files cannot be embedded; use the PNG from the chart skill. Relative image paths are read from the .md file's folder; absolute `/work/...` paths are the safest.
- Give every table row the same number of cells. The first row is printed bold and repeats at the top of each page when the table spans pages; columns get equal widths across the page.
- In the stdlib fallback, `**`, `*` and backticks stay as literal characters, `1.` lines and `---` stay plain text, bullets become paragraphs starting with "•", and images are not embedded. If the fallback ran, remove the inline markers from the source and convert again, and deliver images separately.
- The output file is overwritten without asking. Tamil and other UTF-8 text is fine; check in the render that Tamil shows as letters, not boxes.

## Verify
1. Run `python3 /work/.skills/docx-writer/scripts/md2docx.py --check /work/<name>.docx /work/<name>.md`. A pass prints `<path>: N text paragraphs, M tables, K images — OK`. It exits 1 and prints `FAIL:` with the reasons when the document has no text, the table count differs from the source, an image is missing or was not embedded, or `**` or `![` markup is left in the text.
2. Render the pages: `python3 /work/.skills/docx-writer/scripts/render.py /work/<name>.docx` converts to PDF with LibreOffice and writes one PNG per page; it prints JSON with `pages` and the `images` paths (`/work/<name>_render/page-1.png`, ...). An `error` key means nothing was rendered.
3. Look at every page image (`view_pages` on each PNG, or `read` when it shows images), asking a layout question such as "Is any text cut off, overlapping or shown as boxes? Do tables fit the page width? Is every image visible?". A pass is no cut-off text, no boxes, tables inside the margins, and each image where the source puts it.
4. If a check fails, fix the .md, then run the whole chain again: build, `--check`, render, look. Stop after 2 fix rounds and tell the user what is still wrong.
