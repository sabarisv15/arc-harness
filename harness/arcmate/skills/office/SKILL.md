---
name: office
description: Create or edit Word, Excel, PowerPoint and PDF files. Load for any document deliverable.
---

# Office files (DOCX, XLSX, PPTX, PDF)

Default deliverable format is Markdown. Make Word, Excel, PowerPoint or PDF only when the user asks for that format or sent a file of that type.

## Tooling (in the workspace via `bash`)
- Python: `python-docx`, `openpyxl`, `python-pptx`, `reportlab` or HTML-to-PDF via `weasyprint`; reading: `pypdf`, `pdfplumber`, `pandas`.
- Missing package: `workspace_install` {manager: "pip", packages: [...]}; it persists across turns.
- LibreOffice (`soffice --headless --convert-to pdf`) renders DOCX/PPTX to PDF for checking, when installed.

## Workflow
1. Plan the structure (sections / sheets / slides) in `update_plan` for anything over 3 parts.
2. Write a script `build_<name>.py` that generates the file; rerun it after edits rather than patching binaries.
3. Inspect the result: `doc_render` {path, pages: "1-5"} shows PDF/PPTX/DOCX pages as images (or `pdftoppm -png -r 60` and `read`). Check clipped or overflowing text, split words, overlaps, low contrast, empty placeholders.
4. `validate_files` {paths} before sharing; fix anything it reports.
5. `share_file` {path, message} (or `send_files` for several). Describe the outcome in one or two sentences; do not paste the content.

## Per format
- DOCX: real heading styles, list styles, tables with a header row; page numbers in the footer beyond 3 pages.
- XLSX: one table per sheet from A1, frozen header row, number formats (currency, %, dates), formulas where the user will edit; no merged cells in data ranges.
- PPTX: one idea per slide, title <= 8 words, <= 6 bullets, 16:9; detail in speaker notes; native charts or crisp PNGs.
- PDF: embedded fonts; A4 unless the user is in the US/Canada (Letter); selectable text.

## Citations inside files
Sourced facts carry the full URL (footnote, endnote or a Sources section with real links). A Sources heading without URLs is not acceptable.

## Editing a user's file
Work on a copy (`<name>_edited.<ext>`), keep their styles, and list what changed.
