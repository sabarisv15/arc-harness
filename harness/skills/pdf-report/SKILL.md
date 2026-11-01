---
name: pdf-report
description: Turns an HTML page into a PDF with headings, tables, images and CSS, using the first engine that works (weasyprint, wkhtmltopdf, LibreOffice), or a plain text-only PDF when none is available. Use this skill whenever the user asks for a PDF to be made, or for a printable or fixed-layout report, handout, certificate or worksheet to print or share. Do not use when the user wants an editable Word file; use docx-writer instead. Do not use for slides (pptx-deck) or for reading an existing PDF (pdf-tools).
compatibility: python3; weasyprint, wkhtmltopdf (skipped for Tamil text) or libreoffice for real layout, otherwise a Latin-only text PDF; pdfinfo, pdftotext and pdftoppm (poppler) for the checks
---
# pdf-report

Write the content as one HTML file, then convert it to PDF.

## Steps
- [ ] Write `/work/<name>.html` as a full page: `<meta charset="utf-8">` in `<head>`, then `<h1>`, `<h2>`, `<p>`, `<ul>`, `<table>` and an inline `<style>` block. Add `img { max-width: 100%; } table { width: 100%; border-collapse: collapse; }` to the style.
- [ ] Reference images by absolute path, e.g. `<img src="/work/chart.png">` (make charts first with the chart skill).
- [ ] Run: `python3 /work/.skills/pdf-report/scripts/html2pdf.py /work/<name>.html /work/<name>.pdf`
- [ ] Read the engine named on the printed line: `(weasyprint)`, `(wkhtmltopdf)`, `(libreoffice)`, or `(N pages, stdlib text fallback — Latin only; ...)`.
- [ ] Run the checks in Verify, then give the user the path.
- [ ] The commands here are the scripts' full usage: run them, do not read their source.

## Gotchas
- The text fallback keeps only text. It drops images, table borders and columns (cells of a row run together), bold and font sizes; it does not wrap long lines, so they run off the right edge; and it prints only Latin characters, so Tamil and other scripts turn into `?`. If the fallback ran on content with Tamil, images or tables, do not present that PDF as finished: tell the user, and offer a .docx with docx-writer instead.
- Pages that contain Tamil text skip wkhtmltopdf on purpose, because its Tamil shaping is broken. They go to weasyprint or LibreOffice if installed, otherwise to the fallback.
- Only the wkhtmltopdf route adds a print stylesheet that fits images and tables to the page. With the other engines, the `max-width`/`width` rules in your own `<style>` are what stop wide images and tables from spilling off the page.
- Relative image paths are resolved from the HTML file's folder; absolute `/work/...` paths are the safest. Images from `http(s)` URLs fail when Web is off.
- wkhtmltopdf and LibreOffice are skipped after 180 seconds without a result, so a very large page can end up in the fallback. Split very long reports into several files.
- The PDF is overwritten without asking.

## Verify
1. `pdfinfo /work/<name>.pdf | grep Pages` prints the page count. A pass is a count that fits the content (not 0, no unexpected blank pages).
2. `pdftotext -l 2 /work/<name>.pdf - | head -20` prints the first pages' text. A pass shows readable words; Tamil must read as whole words, not split letters (broken shaping extracts like "வண க") or `?` marks.
3. Look at the layout. Render the pages: `rm -rf /work/<name>_render && mkdir -p /work/<name>_render && pdftoppm -r 100 -png /work/<name>.pdf /work/<name>_render/page` writes one PNG per page (`page-1.png`, or `page-01.png` from 10 pages up). Look at every page image (`view_pages` on each PNG, or `read` when it shows images; `view_pages` also takes the PDF itself with `pages=[...]`), asking "Is any text cut off or overlapping? Are tables and images inside the margins? Is any page blank? Does Tamil show as letters, not boxes?". A pass is none of these faults on any page.
4. If a check fails, fix the HTML (or the cause the engine line points to), then run the whole chain again: convert, page count, text, render, look. Stop after 2 fix rounds and tell the user which engine ran and what is still wrong.
