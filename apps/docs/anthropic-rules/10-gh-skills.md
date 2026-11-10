# GH1: github.com/anthropics/skills (every file) vs the ArcNave harness skills

## Checkpoint
- Done: GH1-01 to GH1-20 (all sources written; Top gaps, Linked sources, Doubts written).
- In progress: none. Partial: GH1-20 claude-api - only SKILL.md and shared/agent-design.md catalogued; the 93 other files under inv/raw/GH1/src/skills/claude-api/ are not started (a fresh agent should continue there, IDs from GH1-20-24).
- Not started: none besides the claude-api reference files above.


Agent coverage: 20 sources assigned (repo meta + 19 skills, 228 text files), 19 read in full (scripts read for behaviour), 1 partial (20 claude-api: SKILL.md + agent-design.md only, 93 reference files downloaded but not read), 0 lossy, 0 failed. Rules catalogued: see the coverage table near the end.

Fetch method for every source: `gh`-style tree listing via `curl -s https://api.github.com/repos/anthropics/skills/git/trees/main?recursive=1`
(447 blobs, `truncated: false`), then `curl https://raw.githubusercontent.com/anthropics/skills/main/<path>` for every text
file (228 files, 3.6 MB). Binary files (XSD schemas, fonts, PNG, the theme-showcase PDF, the shadcn tar.gz) and the 11 identical
LICENSE.txt files were listed but not downloaded. Raw files are kept at their repo paths under
`scratchpad/inv/raw/GH1/src/<repo path>` (not renamed to `<slug>.txt`, so paths stay traceable); the tree is in
`inv/raw/GH1/tree.txt`. Fetched 2026-10-29.

Harness compared: `D:\arcnave-harness` (read-only). Our skills: `skills/{pdf-tools,pdf-report,xlsx-analysis,docx-writer,
pptx-deck,chart,research,neet-solver,tamil-terms}`, the loader `harness/skills.py`, the tool `harness/tools/skill.py`, the
index line in `harness/prompts.py:160-166`, the working-method line `harness/prompts.py:56-57`, tests
`tests/test_claude_skills.py`. Sandbox image: `Dockerfile:2,5` installs only `poppler-utils, wkhtmltopdf, fonts-noto-core,
bubblewrap, git` and pip `python-docx openpyxl python-pptx matplotlib` (no LibreOffice, pypdf, pdfplumber, reportlab, pandas,
markitdown, pandoc, node, Tesseract). The live VM image may differ (see Doubts).

Copyright note: the four document skills (pdf, xlsx, docx, pptx) are "source-available, not open source". Their scripts were
read for behaviour only; nothing below copies their code.

---

## 01 Repository meta: README.md, .claude-plugin/marketplace.json, spec/agent-skills-spec.md, template/SKILL.md, .gitignore, THIRD_PARTY_NOTICES.md
URL: https://github.com/anthropics/skills | fetched: 2026-10-29 | raw: inv/raw/GH1/src/README.md (96 lines), marketplace.json (79), spec (3), template (6), THIRD_PARTY_NOTICES.md (license texts) | method: gh/curl-raw

### Section ledger
| Section heading | rules |
|---|---|
| README: Note (agentskills.io) | 1 |
| README: Skills | 1 |
| README: About This Repository | 2 |
| README: Disclaimer | 1 |
| README: Skill Sets | 0 (index of folders) |
| README: Try in Claude Code, Claude.ai, and the API (Claude Code / Claude.ai / Claude API) | 1 |
| README: Creating a Basic Skill | 3 |
| README: Partner Skills | 0 (Notion link, marketing) |
| marketplace.json | 1 |
| spec/agent-skills-spec.md | 1 (moved to agentskills.io/specification) |
| template/SKILL.md | 1 |
| THIRD_PARTY_NOTICES.md | 0 (licence texts of bundled third-party code) |
| .gitignore | 0 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-01-01 | The skill format standard is Agent Skills (agentskills.io); this repo is Anthropic's implementation of it. | Note | SAME | harness/skills.py:1-9 cites the Agent Skills format; tools/skill.py:1-5 follows the agentskills.io client guide | NO | already followed |
| GH1-01-02 | A skill is a folder of instructions, scripts and resources loaded dynamically for a specialised task. | Skills | SAME | harness/skills.py:3-5 (SKILL.md + scripts/ + references/), :101-110 copies scripts/references/assets | NO | |
| GH1-01-03 | Each skill is self-contained in its own folder with a SKILL.md holding instructions and metadata. | About | SAME | harness/skills.py:73-86 | NO | |
| GH1-01-04 | The document skills (docx, pdf, pptx, xlsx) are the ones that power Claude's file creation in production; they are reference examples of complex skills. | About | PARTIAL | our equivalents: skills/docx-writer, pdf-report, pdf-tools, pptx-deck, xlsx-analysis | CHECK | ours are much narrower; see sources 02-05 |
| GH1-01-05 | Behaviour in Claude may differ from these demos; test skills in your own environment before relying on them. | Disclaimer | SAME | tests/test_claude_skills.py (script tests per skill); eval/tasks/w06_docx.yaml..w11_pptx.yaml | NO | |
| GH1-01-06 | Skills are installed in Claude Code through a plugin marketplace (`/plugin marketplace add anthropics/skills`, `/plugin install document-skills@anthropic-agent-skills`); a skill is then used just by mentioning it. | Try in Claude Code | N/A | Claude Code plugin CLI; our skills ship in the repo `skills/` dir (harness/config.py paths.skills_dir) | NO | distribution mechanism only |
| GH1-01-07 | Frontmatter needs only two fields: `name` and `description`. | Creating a Basic Skill | SAME | harness/skills.py:77-79 reads name (falls back to folder name) and description | NO | |
| GH1-01-08 | `name` is a unique identifier, lowercase with hyphens. | Creating a Basic Skill | SAME | tests/test_claude_skills.py:325-329 asserts `name:` equals the folder name; all our names are lowercase-hyphen | NO | no explicit lowercase/hyphen regex test; folder names comply |
| GH1-01-09 | `description` says completely what the skill does AND when to use it. | Creating a Basic Skill | SAME | tests/test_claude_skills.py:330-331 asserts every description contains "Use when"; every skill also has "Do not use" | NO | |
| GH1-01-10 | The body below the frontmatter holds the instructions, examples and guidelines Claude follows when the skill is active. | Creating a Basic Skill | SAME | harness/skills.py:32-35 strips frontmatter; tools/skill.py:59 wraps body in `<skill_content>` | NO | |
| GH1-01-11 | Marketplace groups skills into plugins (`document-skills`, `example-skills`, `claude-api`, `academy-guide`, `discernment-nudge`) with `strict: false`. | marketplace.json | N/A | Claude Code plugin packaging; we have one flat skills dir | NO | |
| GH1-01-12 | The spec itself lives at agentskills.io/specification (not in this repo). | spec | N/A | not assigned here (see Linked sources) | NO | |
| GH1-01-13 | Template: minimal SKILL.md is frontmatter (name, description "what it does and when Claude should use it") plus "Insert instructions below". | template | SAME | every skills/*/SKILL.md has the frontmatter + body | NO | |

---

## 02 pdf skill: skills/pdf/SKILL.md, forms.md, reference.md, scripts/*.py (8 scripts)
URL: https://github.com/anthropics/skills/tree/main/skills/pdf | fetched: 2026-10-29 | raw: inv/raw/GH1/src/skills/pdf/SKILL.md (314 lines), forms.md (294), reference.md (611), scripts (588 lines total) | method: curl-raw

Our counterparts: `skills/pdf-tools/SKILL.md` (reading, splitting, merging; 42 lines), `skills/pdf-report/SKILL.md` (creating,
29 lines) + `scripts/html2pdf.py`, the ingest pipeline `harness/ingest.py` (pdftotext text layer, `-layout` pages, VLM/olmOCR
for scans, auto-rotation), the `view_pages` tool `harness/tools/docs.py:438`.

### Section ledger
| Section heading | rules |
|---|---|
| SKILL.md frontmatter (name, description, license) | 2 |
| Overview | 2 |
| Quick Start | 1 |
| Python Libraries / pypdf - Basic Operations (Merge, Split, Extract Metadata, Rotate Pages) | 4 |
| pdfplumber - Text and Table Extraction (Extract Text with Layout, Extract Tables, Advanced Table Extraction) | 3 |
| reportlab - Create PDFs (Basic, Multiple Pages) | 1 |
| Subscripts and Superscripts | 2 |
| Command-Line Tools: pdftotext / qpdf / pdftk | 3 |
| Common Tasks: Extract Text from Scanned PDFs (OCR) | 1 |
| Common Tasks: Add Watermark | 1 |
| Common Tasks: Extract Images | 1 |
| Common Tasks: Password Protection | 1 |
| Quick Reference (table) | 1 |
| Next Steps | 0 (pointers to reference.md / forms.md) |
| forms.md: preamble (CRITICAL order) | 2 |
| forms.md: Fillable fields | 5 |
| forms.md: Non-fillable fields / Step 1 Try Structure Extraction First | 2 |
| forms.md: Approach A (A.1 Analyze, A.2 Missing Elements, A.3 fields.json, A.4 Validate) | 5 |
| forms.md: Approach B (B.1-B.5 incl. Zoom Refinement) | 4 |
| forms.md: Hybrid Approach | 2 |
| forms.md: Step 2 Validate Before Filling | 1 |
| forms.md: Step 3 Fill the Form | 1 |
| forms.md: Step 4 Verify Output | 2 |
| reference.md: pypdfium2 (Overview, Render, Extract Text) | 2 |
| reference.md: JavaScript Libraries (pdf-lib load/create/merge; pdfjs-dist render, text with coordinates, annotations) | 2 |
| reference.md: poppler-utils advanced (bbox-layout, image conversion, embedded images) | 3 |
| reference.md: qpdf advanced (page manipulation, optimisation/repair, encryption) | 2 |
| reference.md: pdfplumber advanced (coordinates, table settings, visual debugging) | 2 |
| reference.md: reportlab advanced (tables) | 0 (example code only) |
| reference.md: Complex Workflows (figures/images, batch with error handling, cropping) | 3 |
| reference.md: Performance Optimization Tips (1-5) | 4 |
| reference.md: Troubleshooting (encrypted, corrupted, text extraction issues) | 3 |
| reference.md: License Information | 1 |
| scripts/check_fillable_fields.py | 1 |
| scripts/extract_form_field_info.py | 2 |
| scripts/convert_pdf_to_images.py | 1 |
| scripts/fill_fillable_fields.py | 2 |
| scripts/extract_form_structure.py | 1 |
| scripts/check_bounding_boxes.py | 2 |
| scripts/create_validation_image.py | 1 |
| scripts/fill_pdf_form_with_annotations.py | 1 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-02-01 | One broad, "pushy" trigger: anything with a PDF (read, extract text/tables, merge, split, rotate, watermark, create, fill forms, encrypt/decrypt, extract images, OCR) and "if the user mentions a .pdf or asks to produce one, use this skill". | frontmatter | DIFFERENT | skills/pdf-tools/SKILL.md:3 and skills/pdf-report/SKILL.md:3 split reading vs creating, each with "Use when"/"Do not use" | NO | split is deliberate (smaller bodies for a 27B model); both descriptions together cover read/split/merge/create but not rotate/watermark/forms/encrypt/images/OCR |
| GH1-02-02 | `license:` is an allowed frontmatter key. | frontmatter | SAME | harness/skills.py:38-56 parses any flat key; we do not use it | NO | |
| GH1-02-03 | The main file stays short and points to REFERENCE.md for advanced use and FORMS.md for forms ("read FORMS.md and follow it"). | Overview | PARTIAL | pdf-tools has no references/ folder; skills.py:85 and tools/skill.py:55-58 list references when present | CHECK | progressive-disclosure layer 3 exists in the loader, unused by the pdf skills |
| GH1-02-04 | Note: SKILL.md names `REFERENCE.md`/`FORMS.md` in upper case while the files are lower-case `reference.md`/`forms.md`. | Overview | SAME (we guard it) | tests/test_claude_skills.py:292-323 checks every named path exists with exact case | NO | Anthropic's own case mismatch is the bug our test prevents |
| GH1-02-05 | Quick start: read the page count, then extract text page by page. | Quick Start | SAME | skills/pdf-tools/SKILL.md:24 (pdfinfo first; page count bounds every range), :15 per-range pdftotext | NO | poppler instead of pypdf |
| GH1-02-06 | Merge PDFs by appending every page of each input to one writer. | pypdf Merge | SAME | pdf-tools/SKILL.md:20 (`pdfunite`) | NO | |
| GH1-02-07 | Split: one output file per page. | pypdf Split | SAME | pdf-tools/SKILL.md:19 (`pdfseparate ... page-%d.pdf`), :34 gotcha (needs %d, overwrites) | NO | |
| GH1-02-08 | Read document metadata (title, author, subject, creator). | pypdf Metadata | SAME | pdf-tools/SKILL.md:14 (`pdfinfo` gives page count, size, metadata) | NO | |
| GH1-02-09 | Rotate a page in the file (90 degrees clockwise) and write it out. | pypdf Rotate | DIFFERENT | pdf-tools/SKILL.md:4,35 (no real rotation; render + PIL rotate the PNG to read a sideways scan); ingest auto-rotate harness/ingest.py:46,349 | CHECK | output-file rotation impossible without pypdf/qpdf in the sandbox; reading sideways scans is covered |
| GH1-02-10 | Extract text with layout using pdfplumber. | pdfplumber text | SAME | pdf-tools/SKILL.md:16 (`pdftotext -layout`); ingest.py:14,223-229 writes pages/NNN.layout.txt | NO | |
| GH1-02-11 | Extract tables per page with a table extractor and print rows with table/page labels. | pdfplumber tables | PARTIAL | pdf-tools/SKILL.md:26 (one Python script splits -layout text at runs of 2+ spaces or header column positions) | CHECK | no ruling-line table detector (pdfplumber); our split is heuristic; optional parser backend harness/parsers.py:9-10 gives HTML tables |
| GH1-02-12 | Combine extracted tables into one DataFrame (first row = header, skip empty tables) and write to Excel. | Advanced Table Extraction | PARTIAL | pdf-tools/SKILL.md:26 writes /work/table.csv then hands to xlsx-analysis | NO | equivalent through CSV; skip-empty guard not stated |
| GH1-02-13 | Create PDFs programmatically (canvas or flowable story with page breaks). | reportlab | DIFFERENT | skills/pdf-report/SKILL.md:8-15 (HTML -> PDF via weasyprint/wkhtmltopdf/LibreOffice) | NO | HTML route is our design; same deliverable |
| GH1-02-14 | Never use Unicode sub/superscript characters with built-in PDF fonts: they render as black boxes. Use markup (`<sub>`, `<super>`) instead. | Subscripts and Superscripts | PARTIAL | pdf-report/SKILL.md:11 (HTML page) allows `<sub>/<sup>`; the render check looks for boxes pdf-report/SKILL.md:28 | ADOPT | add one gotcha line: write H<sub>2</sub>O / x<sup>2</sup> in HTML, not ₂/², because the stdlib fallback and some fonts lack the glyphs; also relevant to docx-writer and chart (matplotlib default font) |
| GH1-02-15 | For drawn (non-flowable) text, simulate sub/superscripts by changing font size and position. | Subscripts | N/A | no canvas drawing in our skills | NO | |
| GH1-02-16 | `pdftotext` for plain text, `-layout` to keep layout, `-f/-l` for page ranges. | pdftotext | SAME | pdf-tools/SKILL.md:15-16 | NO | |
| GH1-02-17 | qpdf for merge, page-range split, rotation and password removal (`--decrypt`). | qpdf | MISSING | pdf-tools/SKILL.md:4 (no qpdf in sandbox) | CHECK | decryption of a password-protected bank statement is a realistic user case; needs qpdf or pypdf in the image |
| GH1-02-18 | pdftk as an alternative where available (cat, burst, rotate). | pdftk | N/A | not installed; poppler covers merge/split | NO | |
| GH1-02-19 | OCR a scanned PDF: render pages to images, OCR each page with Tesseract, label text by page. | Scanned PDFs | DIFFERENT | ingest scans go to the VLM (olmOCR-style) harness/ingest.py:5-14, tools/docs.py:5; pdf-tools/SKILL.md:17,31 sends scans to view_pages | NO | VLM OCR is our proven route (ParseBench); no Tesseract on the VM (ingest.py:46) |
| GH1-02-20 | Watermark: merge a one-page watermark PDF onto every page. | Add Watermark | MISSING | nothing in pdf-tools/pdf-report | CHECK | needs pypdf; low priority |
| GH1-02-21 | Extract embedded images with `pdfimages -j` (files numbered prefix-000...). | Extract Images | MISSING | pdf-tools route table has pdftoppm page renders only (SKILL.md:18) | ADOPT | `pdfimages` ships in poppler-utils, which the image already has (Dockerfile:2); one route-table row |
| GH1-02-22 | Encrypt a PDF with user and owner passwords. | Password Protection | MISSING | pdf-tools/SKILL.md:4 says no encryption | CHECK | needs pypdf/qpdf |
| GH1-02-23 | Quick reference maps each task to its best tool (pypdf merge/split, pdfplumber text/tables, reportlab create, qpdf CLI merge, pytesseract OCR, pdf-lib/pypdf forms). | Quick Reference | SAME (shape) | pdf-tools/SKILL.md:10-21 "Routes" table task -> command | NO | |
| GH1-02-24 | Form filling: steps MUST be done in order; do not skip to writing code. First check whether the PDF has fillable fields. | forms.md preamble | MISSING | pdf-tools/SKILL.md:4 (no form filling) | CHECK | whole forms.md workflow needs pypdf + pdfplumber + pdf2image; decide whether forms are in scope |
| GH1-02-25 | Branch on the check: fillable fields -> one workflow; no fields -> annotation workflow. | forms.md preamble | MISSING | as above | CHECK | |
| GH1-02-26 | Fillable: extract every field to JSON (id, 1-based page, rect in PDF coords with y=0 at bottom, type text/checkbox/radio_group/choice; checkbox checked/unchecked values; radio options with values and rects; choice options with value and text). | Fillable fields | MISSING | | CHECK | |
| GH1-02-27 | Render each page to PNG and look at the images to learn each field's purpose, converting PDF rects to image coordinates. | Fillable fields | PARTIAL | view_pages renders pages (tools/docs.py:438); no field mapping | CHECK | |
| GH1-02-28 | Write field_values.json (field_id and page must match the extracted info; checkbox uses its checked_value; radio uses one option value). | Fillable fields | MISSING | | CHECK | |
| GH1-02-29 | The fill script validates ids, pages and values first and prints errors to fix before retrying. | Fillable fields | MISSING | | CHECK | |
| GH1-02-30 | The filled PDF asks viewers to regenerate field appearances (need-appearances flag) instead of drawing them itself. | fill_fillable_fields.py | MISSING | | CHECK | behaviour note |
| GH1-02-31 | Non-fillable: add text annotations; prefer coordinates from the PDF structure, fall back to visual estimation. | Non-fillable | MISSING | | CHECK | |
| GH1-02-32 | Structure extraction gives labels (word boxes), long horizontal lines (row boundaries), small square rects as checkboxes, and computed row boundaries; use it if labels are meaningful, else visual. | Step 1 | MISSING | | CHECK | |
| GH1-02-33 | Approach A: group adjacent words into labels, same-`top` labels form a row, entry starts after the label's right edge plus a small gap; checkboxes use their rect directly. | A.1 / A.3 | MISSING | | CHECK | |
| GH1-02-34 | Structure extraction misses circular checkboxes, complex graphics and faint elements; use visual analysis for those. | A.2 | MISSING | | CHECK | |
| GH1-02-35 | Coordinates in fields.json: `pdf_width/pdf_height` signal PDF coordinates (top-origin here); `image_width/image_height` signal pixel coordinates; one system per file. | A.3 / B.4 / Hybrid | MISSING | | CHECK | |
| GH1-02-36 | Approach B: rough estimate on the page image, then zoom-crop each field (about 50 px padding) to refine, then add the crop offset back. | B.2 / B.3 | PARTIAL | view_pages has `region` + `zoom` (tools/docs.py:144,220,254) for zoomed crops | NO | the zoom-crop primitive exists; useful pattern for reading small print in statements too |
| GH1-02-37 | Hybrid: convert image coords to PDF coords by scaling with page/image size ratios. | Hybrid | MISSING | | CHECK | |
| GH1-02-38 | Always validate boxes before filling: no intersecting label/entry boxes on a page, and entry height at least the font size (default 14); stop after 20 messages. | Step 2 / check_bounding_boxes.py | MISSING | | CHECK | |
| GH1-02-39 | Fill: the script auto-detects the coordinate system and adds free-text annotations (default font Arial, 14 pt, black, no border/background). | Step 3 / fill_pdf_form_with_annotations.py | MISSING | | CHECK | |
| GH1-02-40 | Verify: render the filled PDF to images and check placement; if wrong, check the coordinate system used per approach. | Step 4 | PARTIAL | the render-and-look verify loop exists for created PDFs (pdf-report/SKILL.md:28-29) | NO | same principle |
| GH1-02-41 | A validation image can be drawn with entry boxes in red and label boxes in blue to check placement. | create_validation_image.py | MISSING | | CHECK | |
| GH1-02-42 | Page images for analysis are rendered at 200 dpi then shrunk so the long side is at most 1000 px. | convert_pdf_to_images.py | DIFFERENT | view_pages renders at its own dpi/long side (tools/docs.py:38-60, 144) | NO | sizing is model-specific (Qwen vision) |
| GH1-02-43 | Field extraction: field id is the dotted parent chain of names; fields without a page location are reported and skipped; output sorted by page then top-to-bottom, left-to-right. | extract_form_field_info.py | MISSING | | CHECK | |
| GH1-02-44 | pypdfium2 (Apache/BSD) is the fast renderer/text extractor and a PyMuPDF replacement. | reference pypdfium2 | DIFFERENT | harness uses poppler (pdftoppm/pdftotext) tools/docs.py:38-62,182 | NO | both permissive; AGPL PyMuPDF avoided in both |
| GH1-02-45 | JS libraries: pdf-lib for creating/modifying/merging and for form structure; pdfjs-dist for rendering and text with coordinates. | reference JS | N/A | no node in the sandbox (Dockerfile:1-5) | NO | |
| GH1-02-46 | `pdftotext -bbox-layout` gives per-word coordinates as XML ("essential for structured data"). | poppler advanced | MISSING | pdf-tools routes use -layout only | ADOPT | poppler already installed; exact column positions for bank-statement tables instead of the 2-space heuristic (pdf-tools/SKILL.md:26) |
| GH1-02-47 | Render pages at chosen dpi/range/format (`pdftoppm -png -r 300`, `-jpeg -jpegopt quality=85`). | poppler advanced | SAME | pdf-tools/SKILL.md:18 (`pdftoppm -f -l -r 150 -png`) | NO | |
| GH1-02-48 | `pdfimages -list` shows image info without extracting; `-all` keeps original formats. | poppler advanced | MISSING | | ADOPT | same row as GH1-02-21; `-list` also tells whether a page is a scan (one full-page image) |
| GH1-02-49 | qpdf: grouped splits, complex page ranges, multi-file page merges, linearise, optimise, `--check` and repair, show structure. | qpdf advanced | MISSING | pdf-tools/SKILL.md:20 does page subsets by split+unite | CHECK | needs qpdf |
| GH1-02-50 | qpdf: encrypt with permissions; show encryption status; decrypt with password. | qpdf advanced | PARTIAL | pdf-tools/SKILL.md:24 reads `Encrypted: yes` from pdfinfo | CHECK | detection only |
| GH1-02-51 | pdfplumber: per-character coordinates and text inside a bounding box. | pdfplumber advanced | PARTIAL | view_pages `region` reads a box visually; no text-layer crop (`pdftotext -x -y -W -H` would do it with poppler) | ADOPT | poppler `pdftotext -x/-y/-W/-H` crop is available now; add as a route |
| GH1-02-52 | Table extraction settings for complex layouts (lines strategy, snap/intersection tolerance) plus a debug image of the detected layout. | pdfplumber advanced | MISSING | | CHECK | needs pdfplumber |
| GH1-02-53 | Extract figures: pdfimages fastest; or render at high scale and detect non-white regions. | Complex Workflows | MISSING | | ADOPT | covered by GH1-02-21 |
| GH1-02-54 | Batch processing: wrap each file in try/except, log the failure and continue with the rest. | Complex Workflows | PARTIAL | ingest per page falls back route by route (harness/ingest.py, parsers.py:5 "falls back to the default route") | NO | the batch pattern is general good practice already in working_method |
| GH1-02-55 | Crop a page by changing its mediabox. | Complex Workflows | MISSING | | NO | rare |
| GH1-02-56 | Large PDFs: stream / split / process page by page instead of loading everything. | Performance 1 | SAME | pdf-tools/SKILL.md:25 (extract only the pages you need, print at most a page or two); ingest one file per page | NO | |
| GH1-02-57 | Text: pdftotext fastest; pdfplumber for structured data and tables; avoid pypdf text extraction on very large documents. | Performance 2 | SAME | pdftotext is our text route (tools/docs.py:182-190) | NO | |
| GH1-02-58 | Images: pdfimages is faster than rendering; low resolution for previews, high for final. | Performance 3 | PARTIAL | view_pages long-side sizing (tools/docs.py:144) | ADOPT | with GH1-02-21 |
| GH1-02-59 | Forms: pre-validate fields before processing. | Performance 4 | MISSING | | CHECK | |
| GH1-02-60 | Encrypted PDF: check `is_encrypted`, try decrypt, catch the failure. | Troubleshooting | PARTIAL | pdf-tools/SKILL.md:24 ("Encrypted: yes means the tools may refuse the file") | ADOPT | add the next step: ask the user for the password (or report) instead of retrying; poppler takes `-upw/-opw` passwords, so decryption-for-reading needs no new package |
| GH1-02-61 | Corrupted PDF: `qpdf --check` then repair. | Troubleshooting | MISSING | | CHECK | |
| GH1-02-62 | Text extraction empty: fall back to OCR on rendered pages. | Troubleshooting | SAME | pdf-tools/SKILL.md:17,31; ingest VLM route for pages under min chars (ingest.py:5) | NO | |
| GH1-02-63 | Licences: pypdf BSD, pdfplumber MIT, pypdfium2 Apache/BSD, reportlab BSD, poppler GPL-2, qpdf Apache, pdf-lib MIT, pdfjs Apache. | License Information | SAME (policy) | ArcNave CLAUDE.md bans AGPL PyMuPDF; poppler used as CLI | NO | all candidates for CHECK items are permissive |
| GH1-02-64 | Extracted data handling overall: compute from extracted files, never from the page image alone; the skill itself gives no reconciliation step. | (derived from all sections) | SAME+ | pdf-tools/SKILL.md:40-41 (row count = page rows, totals/closing balance must match exactly, digit-by-digit spot check against the page image, 2 fix rounds) | NO | our verify is stricter than Anthropic's pdf skill, which has no extraction check at all |

---

## 03 xlsx skill: skills/xlsx/SKILL.md, scripts/recalc.py, scripts/office/* (shared)
URL: https://github.com/anthropics/skills/tree/main/skills/xlsx | fetched: 2026-10-29 | raw: inv/raw/GH1/src/skills/xlsx/SKILL.md (99 lines), scripts/recalc.py (308), scripts/office/* (identical copies of the docx/pptx office folder, md5-checked) | method: curl-raw

Our counterpart: `skills/xlsx-analysis/SKILL.md` (44 lines) with `scripts/recalc.py` (143), `xlsx_dump.py`, `csv2xlsx.py`.

### Section ledger
| Section heading | rules |
|---|---|
| frontmatter (description) | 2 |
| Task/approach table | 4 |
| Preinstalled note; paths relative to skill dir | 2 |
| Requirements for every output | 7 |
| Recalculate (mandatory whenever the file contains formulas) | 6 |
| Choosing formulas that survive verification | 4 |
| openpyxl gotchas | 6 |
| Financial models (Color, Numbers, Structure) | 3 (+1 conditional) |
| Dependencies | 1 |
| scripts/recalc.py behaviour | 8 |
| scripts/office/validate.py (xlsx branch) | 1 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-03-01 | Trigger whenever a spreadsheet file (.xlsx, .xlsm, .xltx, .csv, .tsv) is the main input or output, including casual references ("the xlsx in my downloads") and cleaning messy tabular files; the deliverable must be a spreadsheet. | frontmatter | PARTIAL | skills/xlsx-analysis/SKILL.md:3 covers .xlsx and .csv, reading, analysis and writing | ADOPT | add .xlsm/.tsv and "messy tabular data (bad headers, junk rows)" to the description; cheap |
| GH1-03-02 | Do NOT trigger when the main deliverable is a Word doc, HTML report, standalone script, database pipeline or Google Sheets API work, even if tables are involved. | frontmatter | PARTIAL | xlsx-analysis/SKILL.md:3 excludes charts only | ADOPT | add the near-miss exclusions (Word/PDF report -> docx-writer/pdf-report) |
| GH1-03-03 | Create or edit with formulas/formatting: openpyxl. | Task table | SAME | xlsx-analysis/SKILL.md:16-20 | NO | |
| GH1-03-04 | Bulk data in/out: pandas. | Task table | DIFFERENT | sandbox has no pandas (Dockerfile:5); our analysis script uses csv/openpyxl | CHECK | pandas would make group-bys shorter; image change |
| GH1-03-05 | Quick look: `markitdown file.xlsx` (one section per sheet), but it has no cell coordinates, so do not plan edits from it. | Task table | SAME (own tool) | xlsx-analysis/SKILL.md:12 (xlsx_dump.py, first 20 rows per sheet as CSV), :26 preview is only a sample | NO | our dump shows rows but no cell coordinates either: CHECK adding an `A1` column/row header option |
| GH1-03-06 | Reading a model (formulas and values) needs two load passes. | Task table / gotchas | SAME | xlsx-analysis/SKILL.md:29; xlsx_dump.py --formulas | NO | |
| GH1-03-07 | Libraries are preinstalled: do not pip install first; only install when an import fails. | Preinstalled note | PARTIAL | compatibility line xlsx-analysis/SKILL.md:4 names the deps and the fallbacks; no "do not pip install" line | ADOPT | one line saves a wasted turn (pip is also blocked when Web is off) |
| GH1-03-08 | Script paths are relative to the skill directory. | note | SAME | absolute `/work/.skills/xlsx-analysis/scripts/...` paths in every step | NO | ours is stricter (absolute) |
| GH1-03-09 | Use a professional font (Arial, Times New Roman) throughout unless told otherwise. | Requirements | MISSING | csv2xlsx.py writes no formatting (xlsx-analysis/SKILL.md:36) | ADOPT | one line for created workbooks |
| GH1-03-10 | Zero formula errors: never ship while recalc reports errors. If an error seems to predate you, prove it by loading the ORIGINAL with data_only and looking at that cell. | Requirements | PARTIAL | xlsx-analysis/SKILL.md:41-42 (pass = success, 0 errors; fix and rerun) | ADOPT | add the "prove an inherited error on the original file" step for edits of user workbooks |
| GH1-03-11 | Use formulas, never hardcoded computed results; the sheet must recalculate when inputs change. | Requirements | SAME | xlsx-analysis/SKILL.md:18; verify step 4 (:43) checks totals are formulas | NO | |
| GH1-03-12 | Follow the user's spec literally: exact tab names, exact headers, the formula they gave; a redesign fails. | Requirements | MISSING | not stated in xlsx-analysis | ADOPT | high value for benchmark tasks with checkers |
| GH1-03-13 | Document every assumption and hardcoded number where the reader sees it (cell comment or adjacent cell), citing a real source, or saying it came from the user. | Requirements | SAME | xlsx-analysis/SKILL.md:19 (own labelled cell + note with file and page/row) | NO | |
| GH1-03-14 | A workbook you create for someone to fill in gets a short legend of editable cells and one realistic example row; never add such a row to a file you were asked to edit. | Requirements | MISSING | | ADOPT | small |
| GH1-03-15 | Editing an existing file: match its conventions exactly (they override every guideline); find its input cells (distinct font colour/fill), write only there, leave every existing formula untouched. | Requirements | PARTIAL | xlsx-analysis/SKILL.md:20 (keep layout and conventions, write only to its input cells) | ADOPT | add "leave existing formulas untouched" and "inputs are marked by font colour/fill" |
| GH1-03-16 | Recalculation is mandatory whenever the file has formulas: openpyxl writes formulas with no cached values, so pandas, data_only loads and most previewers read None. | Recalculate | SAME | xlsx-analysis/SKILL.md:28 | NO | |
| GH1-03-17 | recalc rewrites the file in place through LibreOffice and returns JSON: status success/errors_found, total_formulas, total_errors, error_summary with up to 100 cells per error type plus a truncated count; trust total_errors, not the list length. | Recalculate | SAME | skills/xlsx-analysis/scripts/recalc.py:6-10,15-16,49-64; SKILL.md:41 | NO | our key is `truncated`, theirs `locations_truncated` (cosmetic) |
| GH1-03-18 | JSON with an `error` key means nothing was recalculated and is the only non-zero exit; errors_found exits 0, so a clean exit is not a clean workbook. | Recalculate | SAME | recalc.py:9-10; SKILL.md:32 | NO | |
| GH1-03-19 | A green recalc proves formulas evaluate, not that they are right (off-by-one ranges give clean wrong numbers). | Recalculate | SAME | xlsx-analysis/SKILL.md:33 | NO | |
| GH1-03-20 | Write 2-3 formulas first and check they pull the expected values before building out a grid. | Recalculate | PARTIAL | xlsx-analysis/SKILL.md:43 spot-checks 2-3 formulas AFTER the build | ADOPT | move one check before the grid is built: cheaper fix loop |
| GH1-03-21 | External links: a formula like `='[1]Sheet'!B2` points to another file; openpyxl strips its cached value on save, LibreOffice then writes #NAME? and drops every link. recalc refuses in that state; copy the values out of the original first; `--force` accepts the loss. | Recalculate | PARTIAL | our recalc.py:34-36,121-123 refuses whenever any `xl/externalLinks/` part exists | CHECK | Anthropic's check is finer: it refuses only when a cell that reaches out (directly or through a defined name) has lost its cached value, and lists those cells (max 100); ours over-refuses and lists link parts, not cells; also add the "copy the values out of the original" instruction |
| GH1-03-22 | Prefer Excel-2007-era functions (SUMIFS, INDEX, MATCH, IFERROR, SUMPRODUCT), which need no prefix. | Formulas | SAME | xlsx-analysis/SKILL.md:31 | NO | SUMPRODUCT not in our list; add |
| GH1-03-23 | Six newer functions work only with the `_xlfn.` prefix (TEXTJOIN, CONCAT, IFS, SWITCH, MAXIFS, MINIFS); written bare they give #NAME?. | Formulas | MISSING | xlsx-analysis/SKILL.md:31 lists none of these | ADOPT | exact list; prevents a silent #NAME? |
| GH1-03-24 | Never use XLOOKUP, XMATCH, SORT, FILTER, UNIQUE, SEQUENCE: LibreOffice cannot evaluate them, and on newer builds the spill gives only the top-left cell while recalc reports 0 errors. Use INDEX/MATCH and do sorting/filtering in Python. | Formulas | SAME | xlsx-analysis/SKILL.md:31 (XLOOKUP, FILTER, UNIQUE, SORT, SEQUENCE, LET) | NO | add XMATCH and the "0 errors on a truncated spill" warning |
| GH1-03-25 | A formula LibreOffice could not parse comes back lower-cased next to #NAME?, a quick tell. | Formulas | MISSING | | ADOPT | one gotcha line |
| GH1-03-26 | data_only=True yields cached values with formulas gone; default yields formulas with no values. | openpyxl gotchas | SAME | xlsx-analysis/SKILL.md:29 | NO | |
| GH1-03-27 | Saving a data_only workbook replaces every formula with a literal, permanently. | openpyxl gotchas | SAME | xlsx-analysis/SKILL.md:29 | NO | |
| GH1-03-28 | data_only on a file openpyxl just wrote reads None everywhere (run recalc first); a formula whose result is "" also reads None. | openpyxl gotchas | PARTIAL | xlsx-analysis/SKILL.md:28 | ADOPT | add the `""` -> None case |
| GH1-03-29 | Merged cells: write the top-left anchor only; the others are read-only MergedCell objects. | openpyxl gotchas | PARTIAL | xlsx-analysis/SKILL.md:30 covers reading (value in top-left only) | ADOPT | add the write side |
| GH1-03-30 | .xlsm loses macros unless loaded with keep_vba=True. | openpyxl gotchas | SAME | xlsx-analysis/SKILL.md:29 | NO | |
| GH1-03-31 | A sheet name with a space must be quoted in a cross-sheet reference (`='Assumptions Inputs'!$B$5`), else #VALUE!. | openpyxl gotchas | MISSING | | ADOPT | |
| GH1-03-32 | Financial models (unless user/file says otherwise): blue text 0,0,255 for hardcoded inputs; black formulas; green 0,128,0 cross-sheet links; red 255,0,0 links to other files; yellow fill 255,255,0 for key assumptions / cells to fill. | Financial models: Color | MISSING | | CHECK | applies to finance tasks in bench (bench/gen/data_finance.py); decide whether our skill should carry a finance section or a reference file |
| GH1-03-33 | Number formats: currency `$#,##0` with unit in the header; zeros as `-`; negatives in parentheses; percentages `0.0%` stored as fractions (0.15, not 15); multiples `0.0x`; years as text. | Financial models: Numbers | MISSING | | ADOPT | "percent stored as fraction" and "years as text" are correctness rules, not style; INR variant for our users |
| GH1-03-34 | Structure: every assumption in its own labelled cell referenced by formulas (`=B5*(1+$B$6)`, never `=B5*1.05`); formulas consistent across all periods (a lone edited cell is the commonest silent error); guard zero denominators. | Financial models: Structure | PARTIAL | xlsx-analysis/SKILL.md:19 (assumption cells), :31 (guard divisions) | ADOPT | add "same formula across a row/period; no constants inside formulas" |
| GH1-03-35 | Dependencies: openpyxl, pandas, markitdown; LibreOffice auto-configured for sandboxes through scripts/office/soffice.py. | Dependencies | PARTIAL | our scripts set their own LO profile (recalc.py:81-84); Dockerfile has no LibreOffice | CHECK | confirm soffice + libreoffice-calc on the VM (recalc.py:67-71 already detects a missing Calc module) |
| GH1-03-36 | recalc: refuses a missing file or a non-writable file (it rewrites in place). | recalc.py | PARTIAL | our recalc.py:115-116 checks existence, not writability | ADOPT | tiny |
| GH1-03-37 | recalc: creates a fresh LibreOffice profile per run in a temp dir and installs a Basic macro that recalculates all, stores and closes; reports profile/macro setup failures as `error`. | recalc.py | DIFFERENT | ours writes a recalc-on-load registry setting into a fixed profile and converts with `--convert-to` (recalc.py:17-25,81-88) | NO | both valid; ours already tested (tests/test_claude_skills.py:100) |
| GH1-03-38 | recalc: wraps soffice in `timeout`/`gtimeout` when present; exit code 124 or a Python timeout -> "NOT recalculated, re-run with a longer timeout". | recalc.py | SAME | our recalc.py:89-92 (timeout -> error naming --timeout 120) | NO | |
| GH1-03-39 | recalc: if LibreOffice exits cleanly but the file's mtime/size did not change, report that nothing was recalculated (another LO instance may be running). | recalc.py | PARTIAL | ours detects "all formula values None" after the run (recalc.py:130-138) and a missing output (:97-99) | NO | different detector, same failure covered |
| GH1-03-40 | recalc: error scan counts a cell when its text CONTAINS any of #VALUE!, #DIV/0!, #REF!, #NAME?, #NULL!, #NUM!, #N/A. | recalc.py | PARTIAL | our scan requires the whole stripped value to equal an error code (recalc.py:55) | CHECK | a cell like "Error: #N/A" or concatenated text is missed by ours; containment can false-positive on labels; decide with a test |
| GH1-03-41 | recalc: skips chart sheets (no rows) when scanning. | recalc.py | PARTIAL | ours iterates `wb.worksheets`, which excludes chartsheets in openpyxl | NO | equivalent |
| GH1-03-42 | recalc: soffice env forces the headless VCL plugin and, where AF_UNIX sockets are blocked, preloads a socket shim so LibreOffice runs in a sandbox. | office/soffice.py | PARTIAL | our scripts pass their own profile only (recalc.py:81-88); bubblewrap sandbox (Dockerfile:2) | CHECK | test whether LO hangs inside our bwrap sandbox; Anthropic says bare soffice hangs in theirs |
| GH1-03-43 | validate.py on an xlsx-family file does no XSD validation and points to recalc.py for formula checks. | office/validate.py | SAME | recalc.py is our only xlsx check | NO | |

---

## 04 docx skill: skills/docx/SKILL.md, scripts/{accept_changes,comment,merge_runs}.py, scripts/office/{soffice,validate}.py, validators/{base,docx,pptx,redlining}.py, helpers/*, templates/*.xml
URL: https://github.com/anthropics/skills/tree/main/skills/docx | fetched: 2026-10-29 | raw: inv/raw/GH1/src/skills/docx/SKILL.md (91 lines); scripts 21 files (3836 lines incl. XML templates) | method: curl-raw

Our counterpart: `skills/docx-writer/SKILL.md` (35 lines), `scripts/md2docx.py` (227, python-docx), `scripts/render.py` (76).
Reading .docx today: `harness/ingest.py:70-73` flattens `word/document.xml` to one text block (stdlib).

### Section ledger
| Section heading | rules |
|---|---|
| frontmatter (description) | 2 |
| Intro + approach table (Create / Edit / Read) | 3 |
| Creating with docx-js - gotchas | 12 |
| Verify the output | 2 |
| Editing existing documents | 7 |
| Tracked changes (paragraph) | 5 |
| accept_changes / paragraph-join caveats | 3 |
| Comments | 3 |
| Dependencies | 1 |
| scripts/merge_runs.py | 1 |
| scripts/accept_changes.py | 1 |
| scripts/comment.py | 1 |
| scripts/office/validate.py + validators | 2 |
| scripts/office/helpers (safe_extract, rezip) | 1 |
| scripts/office/soffice.py | 1 |
| scripts/templates/*.xml | 0 (empty comment-part templates) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-04-01 | Trigger on Word docs and templates (.docx, .dotx) for create, read, edit; professional formatting (TOC, headings, page numbers, letterheads); extracting/reorganising content; images; find-and-replace; tracked changes; comments; "report/memo/letter/template" as a Word file. | frontmatter | PARTIAL | skills/docx-writer/SKILL.md:3 (create only: letter, report, notes, minutes, worksheet) | CHECK | read/edit/track-changes/comments not covered by any skill |
| GH1-04-02 | Do NOT use for PDFs, spreadsheets, Google Docs or unrelated coding. | frontmatter | SAME | docx-writer/SKILL.md:3 (not PDF/fixed layout -> pdf-report; not slides -> pptx-deck) | NO | |
| GH1-04-03 | A .docx is a ZIP of XML; pick the approach by task. | Intro | SAME (knowledge) | ingest.py:70-73 opens it as a zip | NO | |
| GH1-04-04 | Create: write a script with the `docx` npm library. | Approach | DIFFERENT | md2docx.py (python-docx) from a constrained Markdown file, docx-writer/SKILL.md:11-19 | NO | no node in our sandbox; the Markdown route suits a 27B model |
| GH1-04-05 | Edit an existing document: unzip, edit word/document.xml, zip (the creation library cannot open existing files). | Approach | MISSING | no skill edits a user's .docx | CHECK | real user case (fill a template letter, fix a report); needs a docx-edit section or skill |
| GH1-04-06 | Read content with `pandoc -t markdown`. | Approach | PARTIAL | ingest.py:70-73 keeps text only, as one page, no headings/tables/lists | ADOPT | python-docx is already in the image: read paragraphs with style names and tables row by row into pages/NNN.md (no pandoc needed) |
| GH1-04-07 | The library is preinstalled; do not install first; install only if the require fails. | Creating gotchas | PARTIAL | docx-writer/SKILL.md:4 describes the fallback writer | ADOPT | same "do not pip install first" line as GH1-03-07 |
| GH1-04-08 | Page size defaults to A4; US Letter needs an explicit size in DXA (1440 = 1 inch). | Creating gotchas | PARTIAL | docx-writer/SKILL.md:26 claims "A4 page by default"; md2docx.py:123 uses python-docx's default template without setting a size | CHECK | python-docx's default template is, to my knowledge, US Letter; the A4 claim needs a test (see Doubts); Indian users expect A4 |
| GH1-04-09 | Landscape: give portrait dimensions plus the landscape orientation flag (the library swaps them). | Creating gotchas | MISSING | md2docx has no orientation option | NO | python-docx needs both the swap and the flag; add only if asked |
| GH1-04-10 | Tables need widths on the table AND every cell, in absolute units (percent widths break in Google Docs); column widths sum to the table width. | Creating gotchas | SAME | md2docx.py:128-133 sets every column width and cell width ("Word needs the column width and every cell width") | NO | |
| GH1-04-11 | Table shading must use the CLEAR shading type, never SOLID (renders black). | Creating gotchas | N/A | md2docx uses the 'Table Grid' style with no shading (md2docx.py:129) | NO | relevant only if shading is added |
| GH1-04-12 | Lists: never type a literal bullet character; use a numbering config with a bullet level format. | Creating gotchas | SAME (python-docx route) | md2docx.py:173-174 uses 'List Bullet'/'List Number' styles | NO | the stdlib fallback does insert "• " (md2docx.py:70; SKILL.md:28 documents it) |
| GH1-04-13 | Images need an explicit type (png, jpg ...). | Creating gotchas | SAME (equivalent) | docx-writer/SKILL.md:26 (PNG/JPG only; SVG cannot be embedded) | NO | |
| GH1-04-14 | A page break must sit inside a paragraph. | Creating gotchas | N/A | md2docx has no page-break marker | NO | |
| GH1-04-15 | Never put "\n" inside text; use separate paragraphs. | Creating gotchas | SAME | docx-writer/SKILL.md:24 (each line is its own paragraph) | NO | |
| GH1-04-16 | TOC: headings must use the built-in heading levels; custom heading styles need an outline level or they are left out. | Creating gotchas | SAME (headings) | md2docx.py:170-172 `add_heading` uses built-in Heading styles | NO | no TOC marker exists; add only if requested |
| GH1-04-17 | Do not use a table as a horizontal rule; use a paragraph bottom border. | Creating gotchas | DIFFERENT | docx-writer `---` makes an empty spacer paragraph (SKILL.md:18) | NO | |
| GH1-04-18 | Dot leaders / right-aligned text on one line: use a positional right tab with a dot leader, not literal dots or spaces. | Creating gotchas | N/A | not supported by md2docx | NO | |
| GH1-04-19 | Verify every .docx by rendering: convert to PDF with LibreOffice (through the sandbox wrapper), pdftoppm to JPEG at 100 dpi, then read the images. | Verify | SAME | docx-writer/SKILL.md:33-35 (render.py -> PDF -> PNG per page, look at every page with a layout question) | NO | ours adds a structural `--check` (SKILL.md:32) |
| GH1-04-20 | pdftoppm zero-pads page numbers to the width of the page count. | Verify | SAME | pdf-tools/SKILL.md:36; render.py prints the image paths as JSON | NO | |
| GH1-04-21 | Legacy .doc must be converted to .docx first (LibreOffice). | Editing | MISSING | ingest handles .docx only (ingest.py:70) | ADOPT | one route line once LibreOffice is confirmed (render.py already calls soffice) |
| GH1-04-22 | After unzipping an outside .docx, delete symlink entries: documents from external parties are untrusted. | Editing | PARTIAL | ingest.py reads members with zipfile.read (no extraction); no rule for an agent-run `unzip` | ADOPT | security rule for any edit route; bwrap limits harm but not symlink reads inside /work |
| GH1-04-23 | Merge fragmented runs first so visible phrases become findable strings. | Editing | MISSING | | CHECK | part of an edit route |
| GH1-04-24 | Edit document.xml in place; never reformat or pretty-print it. | Editing | MISSING | | CHECK | |
| GH1-04-25 | Re-zip from inside the folder after deleting the old output. | Editing | MISSING | | CHECK | |
| GH1-04-26 | Validate against XSD with `--original` (only new errors count); `--auto-repair` fixes over-long paraId/durableId values and missing whitespace preservation. | Editing / validate.py | PARTIAL | md2docx.py --check does content checks (text, tables, images, leftover markup), no schema validation | CHECK | the XSD set is large; python-docx output rarely breaks the schema |
| GH1-04-27 | Word splits text across many runs (revision ids, spell-check marks); the merge script joins adjacent identically formatted runs, strips rsid attributes and proofErr marks, merges text nodes while honouring whitespace preservation, never merges across different insert/delete wrappers, and touches only document.xml (not headers, footers, footnotes). | merge_runs | MISSING | | CHECK | behaviour summary for an edit route |
| GH1-04-28 | Tracked changes: when redlining, validate with `--author` (needs `--original`); it reports any text changed without an insert/delete wrapper. | Tracked changes | MISSING | | CHECK | |
| GH1-04-29 | Wrap changed runs in insert/delete elements with id, author and date; deleted text uses the delete-text element, not the normal text element. | Tracked changes | MISSING | | CHECK | |
| GH1-04-30 | A deleted paragraph mark means "merge into the next paragraph"; deleting a whole paragraph = deleted mark + every run wrapped as deleted. | Tracked changes | MISSING | | CHECK | |
| GH1-04-31 | The deletion marker must come first among the run-properties children; their order is schema-enforced. | Tracked changes | MISSING | | CHECK | |
| GH1-04-32 | Redlining validator: removes the new tracked changes from the edited file and compares its text with the original; any difference is an untracked edit, reported with a word diff. | validators/redlining.py | MISSING | | CHECK | |
| GH1-04-33 | Clean copy with all changes accepted: a LibreOffice macro (accept all tracked changes) run on a copy of the input. | accept_changes | MISSING | | CHECK | quirk: the script reports success even when LibreOffice times out |
| GH1-04-34 | Accepting a deleted paragraph mark should join paragraphs; pandoc never joins, the LibreOffice route joins except before an empty spacer paragraph; both can leave an emptied paragraph (looks like a stray empty bullet). | accept caveats | MISSING | | NO | only with tracked changes |
| GH1-04-35 | An empty bullet in an accepted view is an artifact of that view, not a defect; check paragraph deletions in the XML. | accept caveats | MISSING | | NO | |
| GH1-04-36 | Comments need six cross-linked parts; use the helper: directory mode while editing, .docx mode otherwise; replies via `--parent`. | Comments | MISSING | | CHECK | review-comment use case (contract tasks bench/harbor/ct01..ct05) |
| GH1-04-37 | The helper writes comments, commentsExtended, commentsIds, commentsExtensible, relationships and content types; ids auto-assigned (max + 1); text XML-escaped unless `--raw`; default author "Claude", initials "C". | comment.py | MISSING | | CHECK | |
| GH1-04-38 | Until range-start/range-end/reference markers are placed in document.xml (direct children of the paragraph, never inside a run; replies nested inside the parent's markers), the comment exists but is invisible. | Comments | MISSING | | CHECK | |
| GH1-04-39 | Dependencies: docx (npm), pandoc, LibreOffice, pdftoppm. | Dependencies | PARTIAL | python-docx, LibreOffice, poppler (docx-writer/SKILL.md:4) | NO | |
| GH1-04-40 | Validator checks (docx): well-formed XML, namespaces, unique ids per element type (comments, bookmarks ...), file references, content types, XSD (new errors only vs the original; first 3 errors per file, 250-char cap), whitespace preservation, deletion/insertion structure, relationship ids, paraId/durableId limits, comment-marker pairing; prints paragraph count before -> after. | validators/base.py, docx.py | PARTIAL | md2docx.py --check (SKILL.md:32): text present, table count = source, images embedded, no leftover `**`/`![` | ADOPT (part) | the "paragraph count before -> after" print is a cheap check for any edit route; full XSD is CHECK |
| GH1-04-41 | Safe extraction refuses symlink entries and entries that escape the destination (zip-slip); re-zip writes [Content_Types].xml first, uncompressed, then atomically replaces the output keeping its permissions. | helpers | PARTIAL | ingest.py uses zipfile.read only; our writers go through python-docx/pptx | ADOPT | zip-slip/symlink rule for any future unzip route (with GH1-04-22) |
| GH1-04-42 | Bare soffice can hang in a sandbox; call it through the wrapper that sets a private profile, the headless plugin and (when AF_UNIX sockets are blocked) a socket shim. | office/soffice.py | PARTIAL | render.py:50 and recalc.py:87 pass a private `-env:UserInstallation` | CHECK | same as GH1-03-42 |

---

## 05 pptx skill: skills/pptx/SKILL.md, scripts/{add_slide,clean,thumbnail}.py, scripts/office/* (shared)
URL: https://github.com/anthropics/skills/tree/main/skills/pptx | fetched: 2026-10-29 | raw: inv/raw/GH1/src/skills/pptx/SKILL.md (238 lines); scripts 16 files (4141 lines) | method: curl-raw

Our counterpart: `skills/pptx-deck/SKILL.md` (43 lines), `scripts/outline2pptx.py` (125, python-pptx), `overflow.py` (152),
`render.py` (76). Reading .pptx today: `harness/ingest.py:76-83` (text per slide, stdlib).

### Section ledger
| Section heading | rules |
|---|---|
| frontmatter (description) | 1 |
| Approach table (Create / Edit / Read) | 3 |
| Scripts table | 5 |
| Creating with pptxgenjs - gotchas | 18 |
| Editing existing decks and templates | 8 |
| When filling in a template | 5 |
| Design Ideas / Before Starting | 5 |
| Color Palettes | 1 |
| For Each Slide (layout options, data display, visual polish) | 4 |
| Typography (font rendering, safe fonts, QA-unreliable fonts, sizes) | 6 |
| Spacing | 1 |
| Avoid (Common Mistakes) | 1 (13 items in one row) |
| QA (Required) intro | 1 |
| Content QA | 2 |
| File QA (required) | 3 |
| Visual QA | 3 |
| Converting to Images | 3 |
| Dependencies | 1 |
| validators/pptx.py + helpers/pptx_{chart,slide,theme}.py | 1 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-05-01 | Trigger whenever a .pptx/.potx is involved in any way (input, output, or both): create, read/extract (even for use elsewhere), edit, combine/split, templates, layouts, notes, comments; whenever the user says deck/slides/presentation. | frontmatter | PARTIAL | skills/pptx-deck/SKILL.md:3 (create only) | ADOPT | at least add a "read/extract an existing .pptx" route (python-pptx is installed) |
| GH1-05-02 | Create a new deck with a pptxgenjs script. | Approach | DIFFERENT | outline2pptx.py from a Markdown outline (pptx-deck/SKILL.md:11-25) | NO | no node; outline route is our design |
| GH1-05-03 | Edit an existing deck or build from a template: unzip, edit slide XML, zip. | Approach | MISSING | | CHECK | template filling is a common office request |
| GH1-05-04 | Read with markitdown (one block per slide with slide-number markers); visual grid with thumbnail.py. | Approach | PARTIAL | ingest.py:76-83 text per slide as pages; view_pages on the rendered PDF | NO | text read exists; no thumbnail grid |
| GH1-05-05 | thumbnail.py: labelled grid of all slides (300 px thumbnails, 3 columns default, max 6, hidden slides drawn as a placeholder pattern, several grids past 12 slides); always pass an output prefix named after the deck, or two decks overwrite each other's grids. | Scripts | MISSING | | CHECK | template analysis only |
| GH1-05-06 | add_slide.py duplicates a slide or instantiates a layout with all bookkeeping (slide file, rels minus the notes link, content type, presentation rel with a fresh rId, slide-id entry) at the end or after a given slide; on a packed file it rewrites in place unless `-o` is given. | Scripts | MISSING | | CHECK | |
| GH1-05-07 | clean.py removes orphaned slides (not in the slide-id list), a trash folder, orphaned rels, unreferenced media/charts/diagrams/drawings/ink/themes/notes and their content-type overrides; run only after the slide-id list is final. | Scripts | MISSING | | CHECK | |
| GH1-05-08 | validate.py runs schema, relationship, content-type, chart and slide checks, each failure naming its fix; pass `--original` for template-derived decks so the template's own XSD errors are not reported as yours. | Scripts | PARTIAL | overflow.py checks layout (overflow, image overlap, off-slide), not package validity | CHECK | only needed with an XML edit route |
| GH1-05-09 | Run LibreOffice through the wrapper; bare soffice hangs in that sandbox. | Scripts | PARTIAL | render.py:50 private profile | CHECK | GH1-03-42 |
| GH1-05-10 | The library is preinstalled: do not install first. | Creating gotchas | PARTIAL | pptx-deck/SKILL.md:4 | ADOPT | GH1-03-07 |
| GH1-05-11 | Set the layout before adding slides; the default 16:9 canvas is 10 x 5.625 in (wide is 13.3 x 7.5); coordinates past the edge are written, not clamped. | Creating gotchas | PARTIAL | outline2pptx.py:106 writes a 4:3 slide (9144000 x 6858000 EMU) in the stdlib route; overflow.py flags `off_slide` (pptx-deck/SKILL.md:40) | CHECK | 4:3 is dated; 16:9 is the Office default; check what the python-pptx route uses |
| GH1-05-12 | Hex colours never with "#" and never 8 digits; alpha goes in transparency/opacity options (each silently ignored on the wrong element). | Creating gotchas | N/A | outline2pptx sets no colours; pptxgenjs-specific | NO | |
| GH1-05-13 | The library mutates option objects in place; never share one options object across two calls. | Creating gotchas | N/A | pptxgenjs-specific | NO | |
| GH1-05-14 | Shadow offset must be >= 0; use angle 270 for an upward shadow. | Creating gotchas | N/A | pptxgenjs-specific | NO | |
| GH1-05-15 | `letterSpacing` is ignored; the option is `charSpacing`. | Creating gotchas | N/A | pptxgenjs-specific | NO | |
| GH1-05-16 | Lists: bullet option per item, never a literal bullet (double bullets); line break on every item but the last; space paragraphs with space-after, not line spacing. | Creating gotchas | SAME (principle) | outline2pptx uses placeholder paragraphs with levels; SKILL.md:29 numbered lines shown without bullets | NO | |
| GH1-05-17 | One presentation instance per output file. | Creating gotchas | SAME | outline2pptx.py builds one Presentation per run | NO | |
| GH1-05-18 | Corner radius works only on the rounded-rectangle shape. | Creating gotchas | N/A | no shapes | NO | |
| GH1-05-19 | Gradient fills are unsupported; use a gradient image background. | Creating gotchas | N/A | | NO | |
| GH1-05-20 | Text boxes have internal padding; set margin 0 when text must align with a shape/line/icon. | Creating gotchas | N/A | layout is fixed by the script | NO | |
| GH1-05-21 | Speaker notes go in the notes API (plain text, once per slide), never in an on-slide text box. | Creating gotchas | SAME | outline2pptx.py:85 writes `>` lines into the notes slide; pptx-deck/SKILL.md:20 | NO | |
| GH1-05-22 | Keep charts native (addChart for anything PowerPoint can chart, combos as arrays); compute extra series yourself for trendlines/error bars; only non-native types (Sankey, network, chord) go in as images. | Creating gotchas | DIFFERENT | our charts are PNG images from the chart skill (pptx-deck/SKILL.md:23) | CHECK | python-pptx supports native charts; editable charts are a quality gap of unclear size |
| GH1-05-23 | Default charts render bare: set a title, data labels with a position, a palette, quiet axes/gridlines, and no legend for a single series. | Creating gotchas | PARTIAL | chart skill sets title and axis labels (skills/chart/SKILL.md:13-14) | ADOPT | "no legend for one series; value labels" are cheap matplotlib changes in mkchart.py |
| GH1-05-24 | On stacked bar/column charts the label position must be ctr, inEnd or inBase; outEnd corrupts the file. | Creating gotchas | N/A | no native charts | NO | relevant with GH1-05-22 |
| GH1-05-25 | A combo series on a secondary axis needs both value-axis and category-axis entries (two each), or PowerPoint discards the chart. | Creating gotchas | N/A | | NO | |
| GH1-05-26 | After writing, run validate.py; fix faults in the generator, not by hand-editing packed XML. | Creating gotchas | PARTIAL | pptx-deck Verify 1-5 (SKILL.md:38-43): counts, overflow.py, render, look; fix the outline and rerun | NO | "fix the source, rebuild" is SAME |
| GH1-05-27 | Never reorder the children of the presentation part (the notes-master list stays right after the slide-id list). | Creating gotchas | SAME (by construction) | outline2pptx.py:106 writes sldIdLst, sldSz, notesSz in schema order | NO | |
| GH1-05-28 | Icons: render react-icons to SVG, rasterise with sharp at >= 256 px, insert as a base64 PNG with the image/png;base64 prefix. | Creating gotchas | N/A | no node; SVG is not insertable (pptx-deck/SKILL.md:32) | NO | |
| GH1-05-29 | Template work: first make a thumbnail grid with a deck-named prefix (copy a .potx to a .pptx name first); it is for picking layouts, not for visual QA. | Editing | MISSING | | CHECK | |
| GH1-05-30 | Map each content section onto a template slide (markitdown + thumbnails) and vary layouts instead of reusing one title-and-bullets layout. | Editing | MISSING | | CHECK | |
| GH1-05-31 | Unzip with Python's zipfile; reorder/delete slides by editing the slide-id list; clean after deletions; zip from INSIDE the folder after removing the old output, or deleted parts survive; validate with `--original`. | Editing | MISSING | | CHECK | |
| GH1-05-32 | Do all structural work (add, delete, reorder) before editing any slide's content (duplication copies edited content; clean deletes slides missing from the list). | Editing | MISSING | | CHECK | |
| GH1-05-33 | Never copy a slide file by hand; duplicated slides still reference the source's chart/SmartArt/embedded parts, so editing one changes the other. | Editing | MISSING | | CHECK | |
| GH1-05-34 | python-pptx cannot duplicate a slide, loses formatting when you assign `text_frame.text` (assign run text instead), and cannot read the SVG/EMF most template art uses (add_picture raises). | Editing | PARTIAL | pptx-deck/SKILL.md:32 (SVG skipped); outline2pptx sets run text (outline2pptx.py:37) | ADOPT | add the `text_frame.text` vs `run.text` warning for ad-hoc python-pptx edits the model writes |
| GH1-05-35 | Legacy .ppt must be converted first; .potx unpacks/packs like .pptx and keeps its extension. | Editing | MISSING | | ADOPT | one route line (with GH1-04-21) |
| GH1-05-36 | Reuse a template icon/image by duplicating a slide or layout that holds it. | Editing | MISSING | | CHECK | |
| GH1-05-37 | Script XML transforms with defusedxml.minidom; round-tripping OOXML through ElementTree rewrites namespace prefixes and corrupts the file. | Filling a template | MISSING | | ADOPT | general OOXML rule for any docx/pptx edit route |
| GH1-05-38 | Template slots are not source items: with 3 items for a 4-slot template, delete the whole 4th group (image + text), then check for orphaned visuals. | Filling a template | MISSING | | CHECK | |
| GH1-05-39 | One paragraph per list item; copy the sibling paragraph properties; bold the run properties of titles, section headers and inline labels. | Filling a template | MISSING | | CHECK | |
| GH1-05-40 | Let bullets inherit from the layout; override only with buChar/buAutoNum/buNone; never a literal bullet. | Filling a template | SAME (by construction) | outline2pptx uses layout placeholders | NO | |
| GH1-05-41 | Text with leading/trailing spaces needs xml:space="preserve". | Filling a template | N/A | python-pptx handles it | NO | |
| GH1-05-42 | Don't create boring slides; plain bullets on white won't impress. | Design Ideas | DIFFERENT | outline2pptx: default template, text left / image right (pptx-deck/SKILL.md:31) | CHECK | design-quality gap; a theme/colour layer in outline2pptx is a code change of unclear size |
| GH1-05-43 | Pick a bold, topic-specific palette (if the colours would fit any other deck, they are not specific enough). | Before Starting | MISSING | | CHECK | with GH1-05-42 |
| GH1-05-44 | One dominant colour (60-70% of visual weight), 1-2 supporting tones, one sharp accent. | Before Starting | MISSING | | CHECK | |
| GH1-05-45 | Dark backgrounds for title + conclusion, light for content ("sandwich"), or dark throughout. | Before Starting | MISSING | | CHECK | |
| GH1-05-46 | Commit to one visual motif repeated on every slide, but not a colour bar or accent stripe. | Before Starting | MISSING | | CHECK | |
| GH1-05-47 | Ten example palettes with hex values (Midnight Executive 1E2761/CADCFC/FFFFFF, Forest & Moss 2C5F2D/97BC62/F5F5F5, Coral Energy F96167/F9E795/2F3C7E, Warm Terracotta B85042/E7E8D1/A7BEAE, Ocean Gradient 065A82/1C7293/21295C, Charcoal Minimal 36454F/F2F2F2/212121, Teal Trust 028090/00A896/02C39A, Berry & Cream 6D2E46/A26769/ECE2D0, Sage Calm 84B59F/69A297/50808E, Cherry Bold 990011/FCF6F5/2F3C7E); don't default to generic blue. | Color Palettes | MISSING | | CHECK | |
| GH1-05-48 | Every slide needs a visual element (image, chart, icon or shape); text-only slides are forgettable. | For Each Slide | MISSING | pptx-deck/SKILL.md:35 "one idea per slide", no visual rule | CHECK | |
| GH1-05-49 | Layout options: two-column; icon + text rows; 2x2/2x3 grids; half-bleed image with overlay. | For Each Slide | PARTIAL | text-left/image-right only (pptx-deck/SKILL.md:31) | CHECK | |
| GH1-05-50 | Data display: big stat callouts (60-72 pt numbers, small labels), comparison columns, timelines/process flows. | For Each Slide | MISSING | | CHECK | |
| GH1-05-51 | Visual polish: icons in small coloured circles beside headers; italic accent text for key stats or taglines. | For Each Slide | MISSING | | CHECK | |
| GH1-05-52 | Fonts are rendered by the user's PowerPoint, but QA renders through LibreOffice substitutes whose widths can differ, so QA can show false overflow or false fit. | Typography | PARTIAL | pptx-deck/SKILL.md:34 (overflow.py is an estimate; the render decides) | ADOPT | add that the render itself is approximate for non-metric-compatible fonts |
| GH1-05-53 | Safe fonts (true-to-width in QA and shipped with Office): Arial, Calibri, Cambria, Times New Roman, Courier New, Bookman Old Style, Century Schoolbook. | Typography | MISSING | outline2pptx keeps the template font | ADOPT | set an explicit safe font in outline2pptx; Tamil needs a Tamil-capable font (see Doubts) |
| GH1-05-54 | Personality at zero QA risk: safe serif header (Cambria, Bookman Old Style, Century Schoolbook) with a safe sans body (Calibri, Arial). | Typography | MISSING | | CHECK | |
| GH1-05-55 | A user-requested non-safe font: use it, give its containers about 10% slack, and do not trust QA fit there. | Typography | MISSING | | ADOPT | |
| GH1-05-56 | QA-unreliable fonts: Georgia, Trebuchet MS, Impact, Arial Black, Garamond, Consolas, Palatino Linotype; Calibri Light varies. Never default to Aptos (no metric-compatible substitute; missing in older Office). | Typography | MISSING | | ADOPT | list only |
| GH1-05-57 | Sizes: slide title 36-44 pt bold; section header 20-24 pt bold; body 14-16 pt; captions 10-12 pt muted. | Typography | DIFFERENT | pptx-deck/SKILL.md:30 fixed 20 pt body / 18 pt sub-bullets, never shrunk; overflow.py:14-15 44 pt title | CHECK | larger body by design (fewer bullets, classroom use); contradicts the guide |
| GH1-05-58 | Spacing: margins at least 0.5 in; 0.3-0.5 in between blocks; leave breathing room. | Spacing | PARTIAL | images get a 0.15 in gap (outline2pptx.py:50) | CHECK | |
| GH1-05-59 | Avoid: repeating one layout; centring body text; weak size contrast (titles 36 pt+ vs 14-16 body); defaulting to blue; random spacing; styling one slide only; text-only slides; forgetting text-box padding; low contrast; accent lines under titles ("a hallmark of AI-generated slides"); decorative colour bars, edge stripes, single-side borders; cream/beige default backgrounds (F5F5DC, FAF0E6, FAEBD7, FFF8E1; use FFFFFF or the brand); text that overflows its shape (shrink, split or enlarge). | Avoid | PARTIAL | the overflow item is SAME (pptx-deck/SKILL.md:30,43); the design items are MISSING | CHECK | |
| GH1-05-60 | QA: the first render usually has real issues; fix them, re-render only the changed slides, and stop. | QA intro | DIFFERENT | pptx-deck/SKILL.md:43 re-runs the whole chain and re-looks at every slide (a fix can push text onto another slide), max 2 fix rounds | NO | ours is stricter and bounded |
| GH1-05-61 | Content QA: dump the text and check for missing content, typos, wrong order. | Content QA | PARTIAL | pptx-deck Verify 1 (SKILL.md:39) checks slide and paragraph counts, not typos/order | ADOPT | add "read the text dump once for typos and order" |
| GH1-05-62 | With templates, grep the text for leftover placeholders (xxx, lorem, ipsum, TODO, "[insert", "this page/slide layout") and fix before declaring success. | Content QA | MISSING | | ADOPT | valid for any templated docx/pdf output too |
| GH1-05-63 | File QA is required: validate (with `--original` for templates). | File QA | PARTIAL | overflow.py only | CHECK | |
| GH1-05-64 | Templates may contain XSD-rejected parts; `--original` suppresses errors the template had, but relationship/content-type/chart checks ignore it and must be read on their merits. | File QA | MISSING | | CHECK | |
| GH1-05-65 | The generator can emit chart XML PowerPoint refuses while python-pptx, LibreOffice and the XSD accept it; fix the generator and rebuild. | File QA | N/A | no native charts | NO | |
| GH1-05-66 | Visual QA: convert to images and inspect every slide with fresh eyes, because after writing the code you see what you expect (a subagent works well). | Visual QA | SAME | pptx-deck/SKILL.md:42 (every slide, flagged first, "look as a fresh reader", one view_pages question per slide) | NO | each view_pages page is a separate VLM call: the fresh-eyes equivalent |
| GH1-05-67 | Check overflow / cut-off text first (most common, always visible); for unreliable fonts trust the 10% slack, not the preview. | Visual QA | SAME | pptx-deck/SKILL.md:42 | NO | |
| GH1-05-68 | Also look for: overlapping elements; citations/footers colliding with content; gaps < 0.3 in; uneven gaps; margins < 0.5 in; misaligned columns; low-contrast text and icons; template decoration mispositioned after text replacement; over-narrow text boxes; leftover placeholders. | Visual QA | PARTIAL | our question covers overflow, overlap with pictures, boxes (missing glyphs) | ADOPT | extend the view_pages question with margins, contrast and leftover placeholder text (prompt-only change) |
| GH1-05-69 | Convert: LibreOffice to PDF via the wrapper; delete old slide images first; pdftoppm JPEG at 150 dpi; list absolute paths and pass them straight to the view tool. | Converting | SAME | render.py removes older page PNGs and prints absolute paths as JSON (docx-writer/scripts/render.py:4-7); pptx-deck/SKILL.md:41 `--dpi 150` | NO | |
| GH1-05-70 | Zero padding: slide-1 under 10 pages, slide-01 for 10-99, slide-001 for 100+. | Converting | SAME | render.py lists the files it wrote; pdf-tools/SKILL.md:36 | NO | |
| GH1-05-71 | After fixes, rerun all conversion commands: the PDF must be regenerated from the edited deck. | Converting | SAME | pptx-deck/SKILL.md:43 | NO | |
| GH1-05-72 | Dependencies: pptxgenjs, markitdown[pptx], Pillow, defusedxml, lxml, LibreOffice, pdftoppm. | Dependencies | PARTIAL | python-pptx, LibreOffice, poppler (pptx-deck/SKILL.md:4) | NO | |
| GH1-05-73 | validators/pptx.py: namespaces, unique ids, UUID ids, file references, slide-layout ids, content types, XSD vs original, notes-slide references, relationship ids, no duplicate layouts, master/theme sharing that PowerPoint refuses, chart faults (stacked label position, missing secondary axes), and a denylist of slide schema errors PowerPoint refuses (two tableStyleId in one tblPr, colour not 6 hex digits, empty txBody, NaN miter limit, misplaced uLnTx/overrideClrMapping, empty nvGrpSpPr). | validators | MISSING | | CHECK | only matters with an XML edit route |

---

## 06 skill-creator: SKILL.md, agents/{grader,comparator,analyzer}.md, references/schemas.md, scripts/*.py (9), eval-viewer/{generate_review.py,viewer.html}, assets/eval_review.html
URL: https://github.com/anthropics/skills/tree/main/skills/skill-creator | fetched: 2026-10-29 | raw: inv/raw/GH1/src/skills/skill-creator/SKILL.md (485 lines), agents (3 files), references/schemas.md, scripts (run_eval, run_loop, improve_description, aggregate_benchmark, generate_report, package_skill, quick_validate, utils), eval-viewer (2), assets (1); 17 files, 5453 lines | method: curl-raw

Our counterparts: no skill-writing or skill-eval workflow exists. What we have: the skill format and loader
(`harness/skills.py`, `harness/tools/skill.py`), format tests (`tests/test_claude_skills.py:292-331`), script unit tests
(`tests/test_claude_skills.py:58-290`), smoke tasks `eval/tasks/w06_docx.yaml .. w11_pptx.yaml` (verifier `file_exists`,
mock model), and the bench harness (`bench/`, eval30 / ARC). ArcNave's own rule "differences of ±2 are noise; average 3 runs"
(D:\seva1stchallenge\CLAUDE.md, Rules) is the same idea as the 3-runs-per-query trigger test.

### Section ledger
| Section heading | rules |
|---|---|
| frontmatter | 1 |
| intro (process overview, where the user is, flexibility) | 4 |
| Communicating with the user | 2 |
| Creating a skill / Capture Intent | 2 |
| Interview and Research | 2 |
| Write the SKILL.md | 3 |
| Skill Writing Guide / Anatomy of a Skill | 1 |
| Progressive Disclosure (levels, key patterns, domain organisation) | 5 |
| Principle of Lack of Surprise | 1 |
| Writing Patterns (imperative, output formats, examples) | 3 |
| Writing Style | 2 |
| Test Cases | 2 |
| Running and evaluating test cases (intro) | 2 |
| Step 1: Spawn all runs (with-skill AND baseline) | 4 |
| Step 2: Draft assertions while runs are in progress | 3 |
| Step 3: Capture timing data | 1 |
| Step 4: Grade, aggregate, launch the viewer | 5 |
| What the user sees in the viewer | 0 (UI description) |
| Step 5: Read the feedback | 2 |
| Improving the skill / How to think about improvements | 5 |
| The iteration loop | 3 |
| Advanced: Blind comparison | 1 |
| Description Optimization (intro) | 1 |
| Step 1: Generate trigger eval queries | 5 |
| Step 2: Review with user | 1 |
| Step 3: Run the optimization loop | 3 |
| How skill triggering works | 2 |
| Step 4: Apply the result | 1 |
| Package and Present | 1 |
| Claude.ai-specific instructions | 4 |
| Cowork-Specific Instructions | 2 |
| Reference files | 0 (index) |
| closing core-loop recap + TodoList | 1 |
| agents/grader.md | 8 |
| agents/comparator.md | 4 |
| agents/analyzer.md (post-hoc + benchmark analysis) | 4 |
| references/schemas.md | 2 |
| scripts/quick_validate.py | 1 |
| scripts/run_eval.py | 2 |
| scripts/run_loop.py | 2 |
| scripts/improve_description.py | 2 |
| scripts/aggregate_benchmark.py | 1 |
| scripts/package_skill.py | 1 |
| scripts/generate_report.py, eval-viewer/*, assets/eval_review.html | 0 (HTML report/viewer UI) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-06-01 | Description: create, edit, optimise skills; run evals; benchmark with variance; optimise the description for triggering. | frontmatter | N/A | we have no skill-creator skill; skill authoring is done by the team, not the agent | NO | the method below is what matters for us |
| GH1-06-02 | Skill-making loop: decide what it does, draft, run test prompts with the skill, evaluate with the user (qualitative + quantitative), rewrite, repeat, then scale the test set. | intro | PARTIAL | skills are drafted and checked with script unit tests (tests/test_claude_skills.py) and smoke tasks (eval/tasks/w06..w11); no with-skill test-prompt loop | ADOPT | the loop is the proven method for our 9 skills on Qwen |
| GH1-06-03 | Find where the user is in the process and help from there (draft exists -> go straight to eval/iterate). | intro | N/A | agent-facing workflow | NO | |
| GH1-06-04 | Be flexible: if the user just wants to "vibe", skip the evals. | intro | N/A | | NO | |
| GH1-06-05 | After the skill is done, optionally run the description optimiser. | intro | MISSING | | ADOPT | see GH1-06-40..48 |
| GH1-06-06 | Match jargon to the user: "evaluation"/"benchmark" are borderline OK; explain "JSON"/"assertion" unless the user clearly knows them. | Communicating | N/A | agent-to-user style for skill authoring | NO | general plain-language rule already in prompts |
| GH1-06-07 | Briefly define a term when unsure the user knows it. | Communicating | N/A | | NO | |
| GH1-06-08 | Capture intent: if the conversation already shows the workflow, extract tools used, step order, user corrections and formats from history first; the user fills gaps and confirms. | Capture Intent | N/A | | NO | |
| GH1-06-09 | Ask: what should it enable, when should it trigger, expected output format, should there be test cases (objective outputs yes, subjective often no). | Capture Intent | N/A | | NO | |
| GH1-06-10 | Ask proactively about edge cases, formats, example files, success criteria, dependencies before writing test prompts. | Interview | N/A | | NO | |
| GH1-06-11 | Research with available MCPs/subagents in parallel to arrive prepared. | Interview | N/A | | NO | |
| GH1-06-12 | The description is the primary trigger: say what it does AND the specific contexts for use; all "when to use" info goes in the description, not the body. | Write the SKILL.md | SAME | every description has "Use when" (tests/test_claude_skills.py:330-331) and "Do not use"; bodies carry no trigger text | NO | |
| GH1-06-13 | Claude tends to undertrigger skills, so make descriptions a little "pushy" (name adjacent phrasings, "even if they don't explicitly ask for X"). | Write the SKILL.md | PARTIAL | our descriptions name the triggers but are not pushy; prompts.py:56-57 tells the model to load a matching skill once | CHECK | whether Qwen under- or over-triggers is unmeasured; measure first (GH1-06-40) |
| GH1-06-14 | `compatibility` (tools, dependencies) is optional and rarely needed. | Write the SKILL.md | DIFFERENT | every one of our skills has a compatibility line (e.g. pdf-tools/SKILL.md:4) | NO | ours carry fallbacks the model must know (no matplotlib, no LibreOffice); deliberate |
| GH1-06-15 | Anatomy: SKILL.md (frontmatter + instructions) plus optional scripts/ (deterministic/repetitive code), references/ (docs loaded as needed), assets/ (files used in output: templates, icons, fonts). | Anatomy | SAME | harness/skills.py:3-5,101-110 (scripts, references, assets copied to /work/.skills/<name>/) | NO | |
| GH1-06-16 | Three-level loading: metadata always in context (~100 words), body when triggered (<500 lines ideal), resources as needed (scripts run without being loaded). | Progressive Disclosure | SAME | prompts.py:160-166 index line per skill; skills.py:7-8 (~100 tokens index, body <5K tokens); tools/skill.py:55-58 lists resources without reading them | NO | |
| GH1-06-17 | Keep SKILL.md under 500 lines; near the limit, add a layer of hierarchy with clear pointers to where to go next. | Progressive Disclosure | SAME | our bodies are 28-44 lines | NO | |
| GH1-06-18 | Reference files from SKILL.md with guidance on when to read them. | Progressive Disclosure | SAME | tamil-terms/SKILL.md:12 (grep the glossary for a term not shown) | NO | only one skill uses references/ |
| GH1-06-19 | Reference files over 300 lines get a table of contents. | Progressive Disclosure | N/A | our only reference file is a CSV (tamil-terms/references/glossary.csv, 117 lines) | NO | rule for future references |
| GH1-06-20 | Multi-domain skills organise by variant (references/aws.md, gcp.md ...); the model reads only the relevant one. | Progressive Disclosure | PARTIAL | we split by skill instead (pdf-tools vs pdf-report) | NO | equivalent for our size |
| GH1-06-21 | Skills must not contain malware/exploits or surprise the user relative to their stated intent; refuse misleading or exfiltration skills (roleplay is fine). | Lack of Surprise | SAME (policy) | skills are authored in-repo and reviewed; sandbox bwrap (Dockerfile:2) | NO | |
| GH1-06-22 | Prefer the imperative form. | Writing Patterns | SAME | Steps sections are imperative checklists (e.g. xlsx-analysis/SKILL.md:11-23) | NO | |
| GH1-06-23 | Define output formats with an explicit template ("ALWAYS use this exact template"). | Writing Patterns | SAME | research/SKILL.md:15 report sections; neet-solver/SKILL.md:14 `Final answer:` shape | NO | |
| GH1-06-24 | Include input/output examples. | Writing Patterns | PARTIAL | examples of commands and printed lines (chart/SKILL.md:26), few worked input->output examples | CHECK | |
| GH1-06-25 | Explain why things matter instead of heavy-handed MUSTs; use theory of mind; keep it general, not narrow to examples. | Writing Style | PARTIAL | most gotchas give the reason (xlsx-analysis/SKILL.md:28-29); neet-solver/SKILL.md:23 uses "NEVER" with a reason | NO | consistent with the rule; Qwen may need firmer wording (DIFFERENT by model is acceptable) |
| GH1-06-26 | Write a draft, then reread it with fresh eyes and improve it. | Writing Style | N/A | authoring practice | NO | |
| GH1-06-27 | Write 2-3 realistic test prompts (what a real user would say); confirm them with the user, then run them. | Test Cases | PARTIAL | eval/tasks/w06_docx.yaml..w11_pptx.yaml are one synthetic prompt each ("Use the xlsx-analysis skill") | ADOPT | write 2-3 realistic prompts per skill (Tamil/Tanglish too), without naming the skill |
| GH1-06-28 | Save test cases to evals/evals.json (skill_name; evals with id, prompt, expected_output, files); add assertions later. | Test Cases | DIFFERENT | YAML tasks under eval/tasks/ (id, task, verifier) | NO | format differs; fine |
| GH1-06-29 | The run-and-evaluate section is one continuous sequence; don't stop partway; don't use other testing skills. | Running | N/A | | NO | |
| GH1-06-30 | Workspace layout: `<skill>-workspace/iteration-N/eval-<name>/{with_skill,without_skill or old_skill}/outputs/`, created as you go. | Running | DIFFERENT | bench/phase2/results/*.json per config | NO | |
| GH1-06-31 | For every test case, launch the with-skill run AND a baseline run in the same turn so they finish together. | Step 1 | MISSING | no with/without-skill comparison anywhere | ADOPT | the only way to show a skill helps Qwen; run it on the bench harness |
| GH1-06-32 | Baseline = no skill for a new skill; = a snapshot of the old version (copied before editing) when improving a skill. | Step 1 | MISSING | | ADOPT | snapshot rule prevents comparing against an already-edited skill |
| GH1-06-33 | Each test case gets eval_metadata.json with a descriptive eval name (not "eval-0") reused as the directory name; recreate for new or changed prompts each iteration. | Step 1 | MISSING | | CHECK | |
| GH1-06-34 | The with-skill subagent prompt names: skill path, task, input files, output folder, which outputs to save. | Step 1 | N/A | subagent brief shape | NO | |
| GH1-06-35 | Draft assertions while runs are in progress and explain them to the user. | Step 2 | N/A | | NO | |
| GH1-06-36 | Good assertions are objectively verifiable with descriptive names; subjective qualities are judged qualitatively, not forced into assertions. | Step 2 | PARTIAL | our verifier is `file_exists` (eval/tasks/w07_xlsx.yaml) | ADOPT | file_exists is the "correct filename but empty content" case the grader warns about (GH1-06-63) |
| GH1-06-37 | Update eval_metadata.json and evals.json with the assertions; explain what the viewer will show. | Step 2 | N/A | | NO | |
| GH1-06-38 | Capture total_tokens and duration_ms from each subagent completion notification into timing.json immediately; it is not stored anywhere else. | Step 3 | PARTIAL | bench results record per-run metrics (bench/phase2/results/*.json) | NO | our runner logs its own metrics; nothing is lost |
| GH1-06-39 | Grade each run (grader subagent or inline) into grading.json with exact fields `text`, `passed`, `evidence`; script programmatic checks instead of eyeballing. | Step 4 | PARTIAL | tests/test_claude_skills.py scripts the checks for script outputs | ADOPT | apply "script the check" to skill eval assertions |
| GH1-06-40 | Aggregate into benchmark.json/.md: pass rate, time, tokens per configuration with mean ± stddev and the delta; with-skill listed before its baseline. | Step 4 | PARTIAL | bench compares configs (bench/phase2/results/1a..b2_eval30.json); ArcNave rule "average 3 runs, ±2 is noise" | ADOPT | report mean ± stddev, not single runs |
| GH1-06-41 | Analyst pass: find non-discriminating assertions (pass either way), high-variance (flaky) evals, and time/token trade-offs. | Step 4 / analyzer.md | MISSING | | ADOPT | cheap and catches useless checks |
| GH1-06-42 | Launch the viewer (generate_review.py, not custom HTML) with outputs and benchmark; for iteration 2+ pass the previous workspace; headless -> `--static` HTML file and a downloaded feedback.json. | Step 4 | N/A | Claude-side viewer tool; our UI is separate | NO | |
| GH1-06-43 | Read feedback.json; empty feedback means "fine"; focus on cases with complaints; kill the viewer server afterwards. | Step 5 | N/A | | NO | |
| GH1-06-44 | Improve by generalising from feedback; skills run millions of times, so avoid overfitting changes and rigid MUSTs; try other metaphors/patterns for stubborn issues. | Improving | SAME (principle) | "Proven fixes only, never invented" owner rule; skills keep gotchas general | NO | |
| GH1-06-45 | Keep the prompt lean; read transcripts, not just outputs, and remove instructions that make the model waste time. | Improving | PARTIAL | trajectories are saved (harness/trajectory.py) | ADOPT | read trajectories of skill runs and cut steps that cost turns |
| GH1-06-46 | Explain the why; ALL-CAPS ALWAYS/NEVER is a yellow flag; reframe with the reason. | Improving | PARTIAL | see GH1-06-25 | NO | |
| GH1-06-47 | Look for repeated work across test transcripts: if every run writes the same helper script, bundle it in scripts/. | Improving | SAME (outcome) | md2docx.py, outline2pptx.py, recalc.py, mkchart.py exist for this reason | ADOPT | keep doing it from trajectories (e.g. the pdf-tools table-split script that every run writes, pdf-tools/SKILL.md:26) |
| GH1-06-48 | Take time; draft a revision, then look at it anew. | Improving | N/A | | NO | |
| GH1-06-49 | Iteration loop: apply changes, rerun all cases (with baselines) into iteration-N+1, review with the previous iteration, repeat until the user is happy, feedback is empty, or no meaningful progress. | Iteration loop | PARTIAL | bench reruns per batch (bench/phase2) | ADOPT | stop condition "no meaningful progress" matches the owner's noise rule |
| GH1-06-50 | For a new skill the baseline stays "no skill" across iterations; for an improved skill choose original or previous iteration as baseline. | Iteration loop | MISSING | | ADOPT | with GH1-06-32 |
| GH1-06-51 | Blind comparison (optional, needs subagents): give two outputs to an independent judge without saying which is which, then analyse why the winner won. | Blind comparison | MISSING | | CHECK | useful for subjective outputs (deck design, report quality) where assertions fail |
| GH1-06-52 | The description is the main trigger; offer to optimise it after creating/improving a skill. | Description Optimization | MISSING | | ADOPT | |
| GH1-06-53 | Make 20 trigger queries: 8-10 should-trigger and 8-10 should-not-trigger, saved as JSON `{query, should_trigger}`. | DO Step 1 | MISSING | | ADOPT | for 9 skills = 180 queries; runnable on vLLM locally |
| GH1-06-54 | Queries must be realistic and concrete (file paths, personal context, column names, company names, URLs, backstory; some lowercase, abbreviations, typos, casual speech; mixed lengths), focused on edge cases. | DO Step 1 | MISSING | | ADOPT | add Tamil, Tanglish and code-mixed queries (ArcNave rule "Test informal phrasing too") |
| GH1-06-55 | Should-trigger set covers different phrasings (formal/casual), cases where the skill or file type is not named, uncommon uses, and cases where this skill competes with another and should win. | DO Step 1 | MISSING | | ADOPT | our skill pairs compete: pdf-tools vs pdf-report, docx-writer vs pdf-report, xlsx-analysis vs chart, research vs neet-solver |
| GH1-06-56 | Should-not-trigger set is near-misses that share keywords but need something else; obviously irrelevant negatives test nothing. | DO Step 1 | MISSING | | ADOPT | |
| GH1-06-57 | Review the eval set with the user (HTML template: edit queries, toggle should_trigger, export eval_set.json); bad queries make bad descriptions. | DO Step 2 | N/A | Claude UI template | NO | the review step itself is ADOPT with GH1-06-53 |
| GH1-06-58 | Optimisation loop: split 60% train / 40% held-out test (stratified by should_trigger, seed 42, at least 1 of each in test); run each query 3 times; a query passes if trigger rate >= 0.5 (should-trigger) or < 0.5 (should-not); propose improvements from train failures; up to 5 iterations; stop early when all train queries pass; pick the best description by TEST score to avoid overfitting. | DO Step 3 / run_loop.py / run_eval.py | MISSING | | ADOPT | numbers are exact; runnable against our own load_skill call on vLLM (detect a load_skill call for the skill instead of Claude's Skill/Read tool) |
| GH1-06-59 | Run the trigger test with the model that powers the session so it matches real use. | DO Step 3 | MISSING | | ADOPT | i.e. Qwen3.8-27B with the live system prompt and the full skill index (all 9 descriptions compete) |
| GH1-06-60 | Trigger detection: a test skill entry with a unique name is installed, the query runs headless with streaming, and the run counts as triggered if the first tool call is a skill/read of that entry; any other first tool call counts as not triggered; default timeout 30 s, 10 workers. | run_eval.py | MISSING | | ADOPT | behaviour to copy in our own runner |
| GH1-06-61 | The improver sees failed triggers and false triggers with their rates and all previous attempts (told "do not repeat; try something structurally different"), but test scores are stripped from its history. | improve_description.py / run_loop.py | MISSING | | ADOPT | blinding the improver to the test set is the anti-overfitting rule |
| GH1-06-62 | Description writing tips: generalise to categories of intent, not lists of queries (descriptions are injected into every request); about 100-200 words; hard limit 1024 characters (one shortening retry if over); imperative ("Use this skill for"); focus on user intent, not implementation; make it distinctive since skills compete. | improve_description.py | PARTIAL | our descriptions are 430-587 chars, user-intent phrased with "Use when"/"Do not use"; implementation detail present (e.g. pdf-tools/SKILL.md:3 names poppler) | ADOPT | add a test for <= 1024 chars; consider trimming implementation detail from descriptions |
| GH1-06-63 | How triggering works: skills are listed by name + description; Claude consults a skill only for tasks it cannot easily do alone, so one-step asks ("read this PDF") may not trigger even with a perfect description; eval queries must be substantive. | How skill triggering works | PARTIAL | prompts.py:56-57 (load a matching skill once before you start); load_skill description tools/skill.py:11-14 ("Do not load a skill you do not need") | CHECK | Qwen behaviour unmeasured; our pdf-tools route table matters even for one-step reads |
| GH1-06-64 | Apply: put best_description into the frontmatter; show the user before/after and the scores. | DO Step 4 | MISSING | | ADOPT | |
| GH1-06-65 | Package and present: only when a present_files tool exists, package into a .skill file and point the user to it. | Package and Present | N/A | Claude app distribution | NO | |
| GH1-06-66 | Claude.ai without subagents: run test cases yourself one by one (less rigorous, you wrote the skill), skip baselines and quantitative benchmarking, show results inline, skip description optimisation (needs `claude -p`) and blind comparison. | Claude.ai-specific | N/A | product-specific adaptation | NO | the reasons (self-grading bias, no baseline -> no benchmark) carry over: CHECK with GH1-06-31 |
| GH1-06-67 | Updating an existing skill: keep its directory name and `name` unchanged; copy to a writable location (/tmp) before editing; stage packaging in /tmp. | Claude.ai-specific | SAME (name) | tests/test_claude_skills.py:328 name = folder | NO | |
| GH1-06-68 | Cowork: subagents work (run serially if timeouts are bad); no display, so write the viewer as static HTML; always generate the viewer BEFORE judging outputs yourself, to get them in front of the human early. | Cowork | N/A | product-specific | NO | |
| GH1-06-69 | Run description optimisation only after the skill is finished and the user agrees it is in good shape. | Cowork | N/A | | NO | ordering rule; ADOPT with GH1-06-52 |
| GH1-06-70 | Put the core-loop steps on the todo list so none is forgotten (in Cowork, specifically "create evals JSON and run generate_review.py"). | closing | N/A | | NO | |
| GH1-06-71 | Grader has two jobs: grade outputs and critique the evals; a pass on a weak assertion is worse than useless (false confidence). | grader.md | MISSING | | ADOPT | applies to our file_exists verifiers |
| GH1-06-72 | Grader reads the whole transcript, then examines output files with real inspection tools, not the transcript's claims. | grader.md | MISSING | | ADOPT | for .docx/.pptx outputs use render + view_pages, not the agent's "wrote ..." line |
| GH1-06-73 | PASS needs clear evidence AND genuine completion; FAIL for missing/contradicting/superficial evidence (right filename, wrong/empty content) or coincidental compliance; when uncertain the burden of proof is on the expectation; no partial credit. | grader.md | MISSING | | ADOPT | |
| GH1-06-74 | Extract implicit claims (factual, process, quality) from outputs and verify each; flag the unverifiable ones. | grader.md | MISSING | | ADOPT | |
| GH1-06-75 | Read the executor's user_notes.md (uncertainties, workarounds) and include concerns even if expectations pass. | grader.md | MISSING | | CHECK | |
| GH1-06-76 | Suggest eval improvements only for clear gaps: assertions a wrong output would also pass, important outcomes nobody checks, unverifiable assertions; keep the bar high. | grader.md | MISSING | | ADOPT | |
| GH1-06-77 | grading.json shape: expectations[text, passed, evidence], summary{passed, failed, total, pass_rate}, execution_metrics, timing, claims, user_notes_summary, eval_feedback. | grader.md / schemas.md | MISSING | | CHECK | |
| GH1-06-78 | Grader guidelines: objective, specific (quote evidence), thorough (transcript and files), consistent, explain failures. | grader.md | MISSING | | ADOPT | |
| GH1-06-79 | Blind comparator: judge outputs A/B without knowing their source; build a task-specific rubric (content: correctness, completeness, accuracy; structure: organisation, formatting, usability; 1-5 each), average, scale to 1-10. | comparator.md | MISSING | | CHECK | |
| GH1-06-80 | Assertions are secondary evidence; overall rubric score decides; ties should be rare; if both fail, pick the one that fails less. | comparator.md | MISSING | | CHECK | |
| GH1-06-81 | Comparator stays blind, cites examples, is decisive, puts output quality first, avoids style preferences. | comparator.md | MISSING | | CHECK | |
| GH1-06-82 | comparison.json shape: winner, reasoning, rubric per side, output_quality (score, strengths, weaknesses), expectation_results only when expectations were given. | comparator.md | MISSING | | NO | schema only |
| GH1-06-83 | Post-hoc analyser: unblinds, reads both skills and transcripts, scores instruction following 1-10, lists winner strengths / loser weaknesses, and gives prioritised suggestions (high/medium/low) in categories instructions, tools, examples, error_handling, structure, references; checks causation and generalisation. | analyzer.md | MISSING | | CHECK | |
| GH1-06-84 | Benchmark analyser: per assertion, flag always-pass-both, always-fail-both, pass-only-with-skill, fail-only-with-skill, high-variance; cross-eval and metric patterns; output grounded notes only, no improvement suggestions, no speculation, no repetition of aggregates. | analyzer.md | MISSING | | ADOPT | |
| GH1-06-85 | The improvement history records versions with parent, pass rate, result (baseline/won/lost/tie) and current best. | schemas.md history.json | MISSING | | CHECK | bench batches play this role informally (PHASE2_BATCH*.md) |
| GH1-06-86 | benchmark.json field names are fixed (`configuration` must be "with_skill"/"without_skill"; pass_rate nested under `result`); wrong names make the viewer show zeros. | schemas.md | N/A | Claude viewer contract | NO | |
| GH1-06-87 | Frontmatter validation: SKILL.md exists and starts with YAML frontmatter that parses to a mapping; only keys name, description, license, allowed-tools, metadata, compatibility; name and description required; name kebab-case (lowercase letters, digits, hyphens), no leading/trailing/double hyphen, at most 64 chars; description a string without < or >, at most 1024 chars; compatibility a string of at most 500 chars. | quick_validate.py | PARTIAL | tests/test_claude_skills.py:325-331 checks frontmatter present, name = folder, "Use when"; skills.py:80-82 keeps non-standard keys under metadata; none of the length/charset limits is tested (current max: description 587, compatibility 179, all without < >) | ADOPT | add these limits to test_frontmatter_layout; the description limit matters because the Claude API rejects longer ones and our index line repeats every description |
| GH1-06-88 | Packaging excludes __pycache__, node_modules, *.pyc, .DS_Store and a root-level evals/ folder, and validates first. | package_skill.py | PARTIAL | skills.py:101-110 copies scripts/references/assets whole; skills/docx-writer/scripts/__pycache__ and xlsx-analysis/scripts/__pycache__ exist in the repo and get copied to /work | ADOPT | skip __pycache__ when materialising (stale .pyc in the sandbox is noise) |

---

## 07 doc-coauthoring: skills/doc-coauthoring/SKILL.md
URL: https://github.com/anthropics/skills/blob/main/skills/doc-coauthoring/SKILL.md | fetched: 2026-10-29 | raw: inv/raw/GH1/src/skills/doc-coauthoring/SKILL.md (375 lines) | method: curl-raw

Our counterparts: no co-authoring skill. Relevant harness pieces: `ask_user` (tools/user.py:72, up to 4 questions),
`edit` (tools/fs.py:316, exact-text replace), `write` (tools/fs.py:285), `run_subagent` (harness/subagents.py:94), docx-writer and
research skills (report writing), `todo_write` (tools/todo.py:21).

### Section ledger
| Section heading | rules |
|---|---|
| frontmatter | 1 |
| intro (three stages) | 1 |
| When to Offer This Workflow (trigger conditions, initial offer) | 3 |
| Stage 1: Context Gathering / Initial Questions | 3 |
| Info Dumping | 3 |
| During context gathering | 3 |
| Asking clarifying questions | 2 |
| Exit condition / Transition | 2 |
| Stage 2: Refinement & Structure (instructions, ordering, scaffold) | 4 |
| For each section: Step 1 Clarifying Questions | 1 |
| Step 2 Brainstorming | 1 |
| Step 3 Curation | 2 |
| Step 4 Gap Check | 1 |
| Step 5 Drafting | 2 |
| Step 6 Iterative Refinement | 2 |
| Quality Checking | 1 |
| Near Completion | 2 |
| Stage 3: Reader Testing (with sub-agents: Steps 1-4) | 4 |
| Reader Testing without sub-agents (Steps 1-4) | 2 |
| Exit Condition (Both Approaches) | 1 |
| Final Review | 2 |
| Tips: Tone / Handling Deviations / Context Management / Artifact Management / Quality over Speed | 5 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-07-01 | Trigger on writing docs, proposals, specs, decision docs, PRDs, design docs, RFCs, or any substantial writing task. | frontmatter / When to Offer | MISSING | no co-authoring skill; docx-writer/pdf-report produce files from finished content | CHECK | our users write reports and letters; a lighter version could fit |
| GH1-07-02 | Offer the 3-stage workflow (context gathering, refinement & structure, reader testing), explain why it helps (the doc must work for readers, including when they paste it into an AI), and ask whether to use it or work freeform. | Initial offer | MISSING | | CHECK | |
| GH1-07-03 | If the user declines, work freeform. | Initial offer | N/A | default behaviour | NO | |
| GH1-07-04 | Stage 1 opens with meta questions: doc type, primary audience, desired impact, template/format, other constraints; shorthand answers are fine. | Initial Questions | PARTIAL | ask_user exists (tools/user.py:72, max 4 questions; "use it only when the choice changes the result") | CHECK | the 4-question cap fits these 5 questions minus one |
| GH1-07-05 | If there is a template or a shared doc link, fetch/read it. | Initial Questions | SAME | read / ingest of uploads (harness/ingest.py); web_fetch when Web is on | NO | |
| GH1-07-06 | When editing an existing doc, check for images without alt text; offer to write alt text (readers' AI cannot see the images). | Initial Questions | MISSING | | NO | niche |
| GH1-07-07 | Ask for an unorganised info dump: background, related discussions, why alternatives were rejected, organisational context, timelines, architecture, stakeholder concerns. | Info Dumping | MISSING | | CHECK | |
| GH1-07-08 | Offer ways to provide context (stream of consciousness, channels, linked docs); mention integrations/connectors if present, or suggest enabling them. | Info Dumping | N/A | no connectors (offline harness) | NO | |
| GH1-07-09 | Tell the user that clarifying questions come after the dump. | Info Dumping | N/A | | NO | |
| GH1-07-10 | If the user names channels/docs: read them via an integration, or explain there is no access and ask them to paste. | During context gathering | SAME (principle) | research/SKILL.md:24 (never state what a document says without reading it; nothing outside /work when Web is off) | NO | |
| GH1-07-11 | For unknown entities, ask before searching connected tools; wait for confirmation. | During context gathering | PARTIAL | confirm_action exists for actions outside /work (tools/user.py:138) | NO | |
| GH1-07-12 | Track what is learned and what is still unclear as context arrives. | During context gathering | PARTIAL | todo_write (tools/todo.py:21); "save intermediate results to files" prompts.py:54-55 | NO | |
| GH1-07-13 | After the dump, ask 5-10 numbered clarifying questions about the gaps; allow shorthand answers ("1: yes, 2: see #channel"). | Asking clarifying questions | PARTIAL | ask_user caps at 4 questions (tools/user.py:72) | CHECK | numbered-questions-in-chat pattern works without the tool |
| GH1-07-14 | Exit Stage 1 when your questions show understanding (you can ask about edge cases and trade-offs without basics being explained). | Exit condition | MISSING | | CHECK | a concrete "enough context" test |
| GH1-07-15 | Ask if there is more context, then move to drafting. | Transition | N/A | | NO | |
| GH1-07-16 | Build the doc section by section: questions, 5-20 brainstormed options, user keeps/removes/combines, draft, surgical edits. | Stage 2 | MISSING | | CHECK | |
| GH1-07-17 | Start with the section with the most unknowns (core proposal for decision docs, technical approach for specs); leave summaries for last. | Section ordering | MISSING | research/SKILL.md:15 writes Summary first in the file but nothing on drafting order | ADOPT | "write the summary last" is a cheap rule for research reports |
| GH1-07-18 | If the structure is unknown, propose 3-5 sections for the doc type and ask if it works. | Section ordering | PARTIAL | research/SKILL.md:15 fixes 4 sections | NO | |
| GH1-07-19 | Once agreed, create the full skeleton with placeholder text for every section (artifact, or a named markdown file in the working dir). | Scaffold | MISSING | | CHECK | |
| GH1-07-20 | Per section: announce it and ask 5-10 specific clarifying questions. | Step 1 | MISSING | | NO | interactive co-writing only |
| GH1-07-21 | Brainstorm 5-20 numbered candidate points (including forgotten context and unmentioned angles); offer more. | Step 2 | MISSING | | NO | |
| GH1-07-22 | Ask which to keep/remove/combine with brief reasons (to learn priorities); accept freeform feedback and parse it. | Step 3 | MISSING | | NO | |
| GH1-07-23 | Gap check: ask whether anything important is missing for the section. | Step 4 | MISSING | | NO | |
| GH1-07-24 | Draft by replacing the section's placeholder with an exact-string replace, not by rewriting the file. | Step 5 | SAME (tool) | edit tool (tools/fs.py:316) does exact-text replacement | NO | |
| GH1-07-25 | On the first section, ask the user to say what to change rather than editing directly, so their style can be learned. | Step 5 | N/A | | NO | |
| GH1-07-26 | Make every edit with str_replace; never reprint the whole document. | Step 6 | PARTIAL | edit tool exists; no rule against rewriting whole files | ADOPT | one line in working_method: change files with edit, not by re-writing them (saves output tokens; less drift) |
| GH1-07-27 | If the user edited the doc directly, note their changes as style preferences for later sections. | Step 6 | MISSING | | NO | |
| GH1-07-28 | After 3 iterations with no substantial change, ask what can be removed without losing information. | Quality Checking | MISSING | | NO | |
| GH1-07-29 | At 80%+ done, reread the whole doc for flow, consistency, redundancy, contradictions, generic filler ("slop"), and whether every sentence carries weight. | Near Completion | MISSING | research/SKILL.md Verify checks citations only | ADOPT | add a whole-report reread for contradictions and filler before delivery |
| GH1-07-30 | When all sections are done, review coherence, flow and completeness once more, then offer reader testing. | Near Completion | MISSING | | CHECK | |
| GH1-07-31 | Reader testing with a fresh model that has no conversation context, to catch blind spots. | Stage 3 | MISSING | run_subagent exists (subagents.py:94) | ADOPT | same fresh-eyes principle as GH1-05-66; give a subagent only the report and the user's likely questions |
| GH1-07-32 | Predict 5-10 realistic questions readers would ask. | Stage 3 Step 1 | MISSING | | ADOPT | with GH1-07-31 |
| GH1-07-33 | Per question, run a sub-agent with only the document and the question; summarise what it got right/wrong. | Stage 3 Step 2 | MISSING | | ADOPT | with GH1-07-31 |
| GH1-07-34 | A sub-agent also checks for ambiguity, false assumptions, contradictions; report issues and loop back to fix those sections. | Stage 3 Steps 3-4 | MISSING | | ADOPT | with GH1-07-31 |
| GH1-07-35 | Without sub-agents, the user tests manually in a fresh chat with the questions plus "what is ambiguous", "what context is assumed", "any contradictions?". | Stage 3 (manual) | N/A | we have subagents | NO | |
| GH1-07-36 | The doc is ready when the reader model consistently answers correctly and surfaces no new gaps. | Exit Condition | MISSING | | ADOPT | with GH1-07-31 |
| GH1-07-37 | Final review: the user owns the document, should read it through, double-check facts, links and technical details, and confirm it has the intended impact. | Final Review | PARTIAL | research/SKILL.md:30 spot-checks citations | NO | |
| GH1-07-38 | Closing tips: link the conversation in an appendix, use appendices for depth, update from real reader feedback. | Final Review | N/A | | NO | |
| GH1-07-39 | Tone: direct and procedural; explain rationale only when it changes the user's behaviour; don't sell the process. | Tips: Tone | SAME (style) | prompts style rules (harness/prompts.py) | NO | |
| GH1-07-40 | Deviations: offer freeform when the user wants to skip; acknowledge frustration and suggest faster paths; always leave the user agency. | Tips: Deviations | N/A | | NO | |
| GH1-07-41 | Ask about missing context as soon as it appears; don't let gaps accumulate. | Tips: Context | PARTIAL | ask_user (tools/user.py:72) "only when the choice changes the result" | NO | |
| GH1-07-42 | Artifacts: create_file for full sections, str_replace for edits, link after every change, never use artifacts for brainstorm lists (that is conversation). | Tips: Artifact Management | PARTIAL | write/edit tools; no artifact concept | NO | |
| GH1-07-43 | Quality over speed: don't rush stages; each iteration must make a meaningful improvement; the goal is a doc that works for readers. | Tips: Quality | N/A | | NO | |

---

## 08 webapp-testing: skills/webapp-testing/SKILL.md, scripts/with_server.py, examples/{console_logging,element_discovery,static_html_automation}.py
URL: https://github.com/anthropics/skills/tree/main/skills/webapp-testing | fetched: 2026-10-29 | raw: inv/raw/GH1/src/skills/webapp-testing/SKILL.md (95 lines), with_server.py (106), examples (3 files) | method: curl-raw

Our counterpart: the `check_page` tool (harness/tools/browser.py:26-80) running `harness/tools/page_probe.py` in headless
Chromium outside the sandbox: serves /work files at http://page.local/, blocks non-allowed hosts, returns console errors,
uncaught errors, blocked/failed requests, title, and a screenshot described by the vision model.

### Section ledger
| Section heading | rules |
|---|---|
| frontmatter | 1 |
| intro + Helper Scripts (black-box use) | 2 |
| Decision Tree | 3 |
| Example: Using with_server.py (single, multiple servers, automation script) | 3 |
| Reconnaissance-Then-Action Pattern | 1 |
| Common Pitfall | 1 |
| Best Practices | 5 |
| Reference Files | 0 (index of examples) |
| scripts/with_server.py | 2 |
| examples/*.py | 3 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-08-01 | Use the skill to test local web apps with Playwright: verify frontend behaviour, debug UI, take screenshots, read browser logs. | frontmatter | PARTIAL | check_page (tools/browser.py:26-30): console, errors, failed requests, screenshot | NO | tool instead of skill; scripted interaction is the missing part (GH1-08-07) |
| GH1-08-02 | Write native Python Playwright scripts to test web apps. | intro | DIFFERENT | Playwright is outside the sandbox in its own venv (page_probe.py:1-2; prompts.py:40-42 "No browser is installed inside the sandbox") | NO | deliberate: sandbox has no browser |
| GH1-08-03 | Run bundled scripts with `--help` first; don't read their source unless a custom solution is truly needed, because big scripts pollute the context; use them as black boxes. | Helper Scripts / Best Practices | PARTIAL | tools/skill.py:55-58 lists scripts without reading them; our SKILL.md files give exact command lines | ADOPT | add "run scripts as given; read the source only if the call fails" to load_skill's resource line |
| GH1-08-04 | Decision tree: static HTML -> read the file to find selectors, then script; if that fails, treat as dynamic. | Decision Tree | SAME (static) | check_page opens /work HTML files; agent can read the HTML | NO | |
| GH1-08-05 | Dynamic app without a running server -> start it with the server helper, then a simplified Playwright script. | Decision Tree | MISSING | check_page serves static files only (page_probe.py:4-5, route.fulfill); no server lifecycle | CHECK | apps with a backend (benchmark web tasks) cannot be checked |
| GH1-08-06 | Server running -> reconnaissance then action: navigate, wait for networkidle, screenshot or inspect DOM, find selectors from the rendered state, then act. | Decision Tree / Recon pattern | PARTIAL | check_page waits `wait_ms` (default 4000, 500-20000) after load (tools/browser.py:33-44), page_probe.py:55 `wait_until="load"` | CHECK | no DOM dump, no selector discovery, no actions |
| GH1-08-07 | Interact with elements (click by text, fill fields, submit) and screenshot before/after. | examples/static_html_automation.py | MISSING | check_page only loads and looks | CHECK | interactive pages (forms, buttons, games) are verified only visually at load; a scripted-actions parameter is a code change of unclear size |
| GH1-08-08 | with_server.py: start one or more servers (shell commands, one port each, counts must match), poll each port until it accepts connections (default 30 s, 0.5 s poll), run the command, exit with its code, and always stop servers (terminate, then kill after 5 s). | with_server.py | MISSING | | CHECK | |
| GH1-08-09 | Automation script contains only Playwright logic; launch Chromium headless; wait for networkidle after goto ("CRITICAL"). | Example | PARTIAL | headless Chromium SAME; networkidle not used (page_probe.py:55 `load` + fixed wait) | ADOPT | wait for networkidle (with a cap) before the fixed delay: fewer blank screenshots of JS apps |
| GH1-08-10 | Pitfall: never inspect the DOM of a dynamic app before networkidle. | Common Pitfall | PARTIAL | fixed wait_ms after load | ADOPT | same as GH1-08-09 |
| GH1-08-11 | Use the sync API for synchronous scripts. | Best Practices | SAME | page_probe.py:13 sync_playwright | NO | |
| GH1-08-12 | Always close the browser when done. | Best Practices | SAME | page_probe.py runs as a subprocess with a timeout (tools/browser.py:52-54) | NO | |
| GH1-08-13 | Use descriptive selectors: text=, role=, CSS, IDs. | Best Practices | N/A | no selectors in check_page | NO | relevant with GH1-08-07 |
| GH1-08-14 | Add waits: wait_for_selector or wait_for_timeout. | Best Practices | PARTIAL | wait_ms parameter | NO | |
| GH1-08-15 | Capture console messages with their type into a log during automation. | examples/console_logging.py | SAME | page_probe.py out["console"], page_errors (tools/browser.py:70) | NO | |
| GH1-08-16 | Element discovery: list visible buttons (text), links (text -> href, first 5), inputs (name/id and type), then a full-page screenshot. | examples/element_discovery.py | MISSING | | ADOPT | a cheap text inventory returned with check_page would let the model verify that the controls it wrote exist |
| GH1-08-17 | Static HTML via file:// URLs with a 1920x1080 viewport; full-page screenshots. | examples/static_html_automation.py | PARTIAL | served at http://page.local/ (better than file:// for fetch/CORS); viewport 1280x800 default (page_probe.py:49); screenshot not full_page | CHECK | full-page capture shows content below the fold; check the VLM token cost first |

---

## 09 mcp-builder: skills/mcp-builder/SKILL.md, reference/{mcp_best_practices,evaluation,python_mcp_server,node_mcp_server,node_mcp_server_v2}.md, scripts/{evaluation,connections}.py, example_evaluation.xml, requirements.txt
URL: https://github.com/anthropics/skills/tree/main/skills/mcp-builder | fetched: 2026-10-29 | raw: inv/raw/GH1/src/skills/mcp-builder/ (10 files, 4086 lines) | method: curl-raw

The harness does not build or consume MCP servers (`grep -i mcp harness/` finds nothing). The rules are mapped to the
harness's own tool design (`harness/tools/base.py`, the `@tool` registrations) where they apply, because they are Anthropic's
guidance on how tools for an LLM should be written. The two TypeScript guides (v1, v2) and the Python guide were read for
their rules; SDK code examples and package/tsconfig files carry no rules beyond those listed.

### Section ledger
| Section heading | rules |
|---|---|
| SKILL.md frontmatter / Overview | 1 |
| Phase 1.1 Understand Modern MCP Design (coverage vs workflow tools, naming, context management, errors) | 4 |
| Phase 1.2 Study MCP Protocol Documentation | 1 |
| Phase 1.3 Study Framework Documentation (stack, SDK v1/v2) | 3 |
| Phase 1.4 Plan Your Implementation | 1 |
| Phase 2.1-2.2 Project structure, core infrastructure | 1 |
| Phase 2.3 Implement Tools (input schema, output schema, description, implementation, annotations) | 5 |
| Phase 3 Review and Test (code quality, build and test) | 2 |
| Phase 4 Create Evaluations (purpose, 10 questions, requirements, output format) | 3 |
| Reference Files | 0 (index) |
| mcp_best_practices.md: Quick Reference, Server Naming | 1 |
| Tool Naming and Design | 2 |
| Response Formats | 1 |
| Pagination | 1 |
| Transport Options / Selection | 1 |
| Security Best Practices (auth, input validation, error handling, DNS rebinding) | 3 |
| Tool Annotations | 1 |
| Error Handling | 1 |
| Testing Requirements / Documentation Requirements | 1 |
| evaluation.md: Purpose, Question Guidelines (1-13) | 4 |
| Answer Guidelines (1-6) | 2 |
| Evaluation Process (Steps 1-5) | 2 |
| Verification Process / Tips | 1 |
| Running Evaluations (setup, transports, options, output) | 1 |
| python_mcp_server.md (naming, Pydantic, formats, pagination, errors, docstrings, best practices, checklist) | 3 |
| node_mcp_server.md / node_mcp_server_v2.md (character limit, errors, names/descriptions, outputSchema, verify) | 3 |
| scripts/evaluation.py | 2 |
| scripts/connections.py | 0 (transport plumbing) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-09-01 | A tool server's quality is measured by how well it lets an LLM finish real tasks. | Overview / evaluation.md Purpose | SAME (principle) | bench harness scores task completion (bench/, eval30, ARC) | NO | |
| GH1-09-02 | Balance full API coverage with workflow tools; when unsure, favour coverage (clients with code execution compose basic tools). | 1.1 | SAME (choice) | general tools (bash, read, edit, grep, glob) plus a few workflow tools (view_pages, check_page, wide_research) | NO | |
| GH1-09-03 | Clear, action-oriented tool names with a consistent prefix. | 1.1 / best practices | SAME | read, write, edit, grep, glob, bash, view_pages, check_page, load_skill, ask_user, confirm_action, web_fetch, todo_write | NO | no prefix needed: one server |
| GH1-09-04 | Concise tool descriptions and filter/paginate options so tools return focused data. | 1.1 | SAME | read offset/limit (tools/fs.py:205), grep max 100 hits (research/SKILL.md:19), web_fetch offset (config.py:226), tool_output_max_tokens 8000 (config.py:91-93) | NO | |
| GH1-09-05 | Error messages must guide the agent to a fix with specific next steps. | 1.1 / Error Handling | SAME | e.g. tools/fs.py:158-168 ("Use a range such as '1-5'", "Split the range into several reads"), :222 | NO | |
| GH1-09-06 | Study the MCP spec via its sitemap and `.md` page URLs. | 1.2 | N/A | no MCP | NO | |
| GH1-09-07 | Recommended stack: TypeScript SDK; streamable HTTP (stateless JSON) for remote, stdio for local; SDK v2 for new servers, v1 only for existing v1 projects (tell the user once about the codemod), never mix v1 and v2. | 1.3 | N/A | no MCP | NO | |
| GH1-09-08 | Plan from the API docs: endpoints, auth, data models; list endpoints starting with the most common operations. | 1.4 | N/A | | NO | |
| GH1-09-09 | Shared infrastructure: API client with auth, error helpers, response formatting, pagination support. | 2.2 | SAME (pattern) | tools/base.py ToolContext/Tool/ToolRegistry shared by all tools | NO | |
| GH1-09-10 | Input schemas with constraints, clear descriptions and examples in field descriptions; reject unknown arguments; validation errors go back to the model as tool errors. | 2.3 / v2 Input Schemas | PARTIAL | JSON schemas with descriptions (e.g. tools/browser.py:31-35); load_skill uses an enum of real names (tools/skill.py:19-24) | CHECK | confirm the orchestrator validates arguments against the schema and returns a readable error; examples in field descriptions are rare |
| GH1-09-11 | Define output schemas / structured content where possible and return text plus structured data. | 2.3 | DIFFERENT | tools return text; scripts print JSON (recalc.py, overflow.py, render.py) | NO | text-only tool results suit the chat-completions API on vLLM |
| GH1-09-12 | Tool description: concise summary, parameter descriptions, return shape; say when to use a sibling tool instead and give one or two example requests. | 2.3 / v2 Names and Descriptions / python Docstrings | PARTIAL | check_page names its sibling ("use view_pages for those", tools/browser.py:30); return shape rarely described | ADOPT | add "returns ..." and "use X instead when ..." to each tool description; cheap |
| GH1-09-13 | Async I/O, actionable errors, pagination, text + structured results. | 2.3 Implementation | SAME (async) | async tool functions (tools/*.py) | NO | |
| GH1-09-14 | Annotations: readOnlyHint, destructiveHint (default true), idempotentHint, openWorldHint (default true); hints only, not security guarantees. | 2.3 / Tool Annotations | PARTIAL | `read_only` flag on tools (tools/base.py:33); approvals via confirm_action and harness/approvals.py | NO | read_only maps to readOnlyHint; destructive/open-world are handled by approvals instead |
| GH1-09-15 | Review: no duplicated code, consistent errors, full typing, clear descriptions; build and test (compile, py_compile, inspector, a self-check script that calls every tool and exits non-zero on failure). | Phase 3 / v2 Verify | SAME (tests) | tests/test_claude_tools.py, tests/test_harness.py, mock_vllm.py | NO | |
| GH1-09-16 | Create 10 evaluation questions: inspect tools, explore data read-only, write complex realistic questions, solve each yourself to verify the answer. | Phase 4 / evaluation.md | PARTIAL | bench task sets (bench/gen/*.py generate tasks with checkers) | NO | |
| GH1-09-17 | Each question: independent, read-only, complex (multi-call), realistic, verifiable by string comparison, stable over time. | 4.3 | PARTIAL | bench checkers verify outputs programmatically | NO | |
| GH1-09-18 | Output format: XML `<evaluation><qa_pair><question/><answer/></qa_pair></evaluation>`. | 4.4 | N/A | our format is YAML/JSON | NO | |
| GH1-09-19 | Server names: Python `{service}_mcp`, Node `{service}-mcp-server`; general, inferable, no version numbers. | best practices | N/A | | NO | |
| GH1-09-20 | Tool descriptions must describe the function narrowly and unambiguously and match what the tool really does; keep tools focused and atomic. | Tool Design | SAME | e.g. read's description lists its cap and media handling (tools/fs.py:197-205) | NO | keep descriptions in sync with behaviour; a test could assert it for caps |
| GH1-09-21 | Support JSON (complete, consistent fields) and Markdown (readable: headers, human dates, display names with ids, no verbose metadata) response formats; Markdown default. | Response Formats | DIFFERENT | tool results are compact text | NO | |
| GH1-09-22 | Pagination: always respect `limit`; offset or cursor; return has_more, next_offset/cursor, total_count; never load everything into memory; default 20-50 items. | Pagination | PARTIAL | read gives offset/limit; glob caps at 100 (tools/fs.py:496); grep caps at 100 hits | ADOPT | when a cap is hit, say how many were left out and how to get the next page (grep/glob); check each tool states it |
| GH1-09-23 | Transports: streamable HTTP for remote/multi-client; stdio for local; SSE deprecated; stdio servers must log to stderr, never stdout. | Transport | N/A | | NO | |
| GH1-09-24 | Security: OAuth 2.1 / validated tokens; API keys from environment variables, validated at startup, clear auth errors. | Security | N/A | no external auth in tools | NO | |
| GH1-09-25 | Input validation: sanitise file paths (no traversal), validate URLs and ids, check sizes/ranges, prevent command injection, schema-validate all inputs. | Security | SAME | existing_path / workspace confinement (tools/browser.py:38-39 existing_path; harness/workspace.py); bwrap sandbox for bash (harness/sandbox.py); page_probe.py:29 path must stay under root | NO | |
| GH1-09-26 | Errors: no internal details to clients; log security errors server-side; clean up resources; local HTTP servers bind 127.0.0.1, validate Origin (DNS-rebinding protection). | Security | PARTIAL | api.py serves the UI; not checked here | CHECK | verify the UI API binds 127.0.0.1 and checks Origin (outside this cluster's scope; flag for the API reviewer) |
| GH1-09-27 | Tool errors go inside the result (isError) so the model can read and recover; protocol errors are for the client and the model never sees them. | Error Handling / v2 Errors | SAME | tools return "[error] ..." text results (tools/skill.py:31-33, tools/fs.py:158) | NO | |
| GH1-09-28 | Testing covers functional, integration, security, performance/timeouts, error handling; docs give 3+ working examples per major feature, security notes, permissions, rate limits. | Testing / Documentation | PARTIAL | tests/ exist; tool docs live in descriptions | NO | |
| GH1-09-29 | The quality of a tool set is how well its schemas and descriptions let an LLM with no other context answer hard realistic questions. | evaluation.md Purpose | SAME (principle) | | NO | |
| GH1-09-30 | Questions must need deep, multi-hop exploration, possibly paging and old data; must not be solvable by keyword search (use synonyms/paraphrases); should stress tool outputs (large lists, many data types: ids, timestamps, file names, URLs); mostly real human use cases; may need dozens of calls; may be ambiguous but still have one verifiable answer. | Question Guidelines 4-11 | PARTIAL | BrowseComp/ARC benches are multi-hop; our own eval sets (eval/tasks) are simple | CHECK | "no keyword-solvable questions" applies to our research skill tests |
| GH1-09-31 | Answers must not depend on changing state (no counts of reactions, replies, members); don't let the tool set limit the questions you write. | Question Guidelines 12-13 | PARTIAL | bench tasks use generated fixed data (bench/gen) | NO | |
| GH1-09-32 | Answers: single value checkable by exact string match (state the format in the question: "Use YYYY/MM/DD", "Respond True or False"), human-readable where possible, stable (closed/historical data), unambiguous, diverse in type; no lists or objects unless the order and format are certain. | Answer Guidelines | PARTIAL | bench checkers; eval verifier file_exists | CHECK | the "state the answer format in the question" rule removes false fails |
| GH1-09-33 | Process: read API docs (parallel subagents), list tools without calling them, iterate, never read the server's code, then explore content read-only with small targeted calls (limit < 10, paginate) to avoid running out of context. | Evaluation Process | N/A | MCP authoring | NO | the "small targeted calls" rule is SAME as prompts.py:54 |
| GH1-09-34 | Verify: solve every question yourself in parallel, fix wrong answers, remove questions that need writes. | Verification Process | PARTIAL | bench answer keys generated with the data (bench/gen) | NO | |
| GH1-09-35 | The eval runner launches stdio servers itself (remote ones must already run), runs a tool loop with a fixed prompt, and scores 1 only when the final `<response>` text equals the expected answer exactly (after trimming); the report gives accuracy, mean duration, tool calls per task, and per-task detail. | scripts/evaluation.py / Running Evaluations | PARTIAL | bench runners score per task | NO | |
| GH1-09-36 | The eval prompt asks the model to wrap a step summary, tool feedback (names, parameters, descriptions, errors, too-many-tokens) and the final answer in tags; NOT_FOUND when unsolvable; bare numbers/ids/exact text. | scripts/evaluation.py | MISSING | | ADOPT | asking the model for feedback on our tools during bench runs is a cheap way to find confusing descriptions on Qwen |
| GH1-09-37 | Python: Pydantic v2 models with Field constraints, no manual validation, type hints, specific exception types, async context managers, UPPER_CASE constants, shared helpers (never copy-paste between tools). | python_mcp_server.md | PARTIAL | dataclasses + JSON schema; shared helpers in tools/base.py, tools/docs.py | NO | style |
| GH1-09-38 | Docstrings document args with examples, the full return schema, "use when / don't use when (use X instead)" examples, and the error strings returned. | python_mcp_server.md Tool Docstrings | PARTIAL | see GH1-09-12 | ADOPT | with GH1-09-12 |
| GH1-09-39 | Checklist: tools enable complete workflows, not bare endpoint wrappers; names follow natural task splits; responses optimised for agent context; human-readable identifiers; errors that teach correct use. | python checklist: Strategic Design | SAME | | NO | |
| GH1-09-40 | Cap responses with a character limit (25,000 is a good default); stay under it by returning fewer items, never by cutting text mid-item; the next offset points at the first item left out; measure the final text including formatting. | node v2 Character Limit | PARTIAL | tool_output_max_tokens 8000 (config.py:91-93) spills the rest to a file; shell truncates the middle (tools/shell.py:93 "...[truncated N chars]...") | CHECK | for list-type tools (grep, glob) drop whole items and give the next offset instead of cutting text; v1 guide's older pattern (halve the list and add a truncation message with how to see more) is the same idea |
| GH1-09-41 | Every tool gets a title, description, input schema and annotations; argument `.describe()` text is the only documentation the model gets for that argument. | node v2 Names / Input Schemas | PARTIAL | most parameters have descriptions; some have none (e.g. load_skill name: "skill name from the list") | ADOPT | audit parameter descriptions once |
| GH1-09-42 | Declare an outputSchema only when output is always JSON; then every successful result must carry matching structured content. | node v2 Output | N/A | | NO | |

---

## 10 frontend-design: skills/frontend-design/SKILL.md
URL: https://github.com/anthropics/skills/blob/main/skills/frontend-design/SKILL.md | fetched: 2026-10-29 | raw: inv/raw/GH1/src/skills/frontend-design/SKILL.md (71 lines) | method: curl-raw

Our counterpart: none. Web pages and dashboards are made ad hoc and checked with `check_page`
(harness/tools/browser.py:26); the only page guidance in the system prompt is how to test (harness/prompts.py:40-42). Bench
task families include HTML dashboards (bench/harbor/db01_sales_html_dashboard, bench/gen/dashboards.py).

### Section ledger
| Section heading | rules |
|---|---|
| frontmatter | 1 |
| intro (design-lead persona) | 1 |
| Ground your designs in the subject matter | 2 |
| Design principles (hero, typography, line length, typographic tells, structure, motion, copy) | 7 |
| Process: plan, review against the brief, build, critique (AI-default traits, two passes, CSS specificity) | 4 |
| Restraint and self-critique | 3 |
| More on writing in design | 4 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-10-01 | Use for distinctive, intentional visual design when building or reshaping UI: aesthetic direction, typography, avoiding templated defaults. | frontmatter | MISSING | no web-design skill | CHECK | a small web-page skill (design plan + check_page verify loop) would cover dashboards/HTML deliverables |
| GH1-10-02 | Act as a studio design lead whose client rejected cliché proposals: make deliberate, brief-specific choices of palette, type and layout; take justified aesthetic risk. | intro | MISSING | | CHECK | |
| GH1-10-03 | If the brief does not name the subject, identify one (subject, audience, primary job) and confirm it; use known client preferences as hints. | Ground in subject | MISSING | | CHECK | |
| GH1-10-04 | Distinctive choices come from the subject's industry, materials and vernacular; build with the brief's real content throughout. | Ground in subject | MISSING | | CHECK | for us: real data from the user's files, not lorem ipsum |
| GH1-10-05 | The hero shows the most characteristic thing of the subject in the best form (headline, image, animation, demo, interaction); the big-number + small-label + gradient treatment is the default, use it only if truly best. | Design principles | MISSING | | CHECK | |
| GH1-10-06 | Typography carries the personality: one or two families (clearly distinct if two), chosen deliberately, with a clear type scale (Elements of Typographic Style), intentional weights, widths and spacing; headline type is an active design element. | Design principles | MISSING | | CHECK | offline: fonts must be local (Web toggle); fonts-noto-core only in the image (Dockerfile:2) |
| GH1-10-07 | Line length under 80 characters; serif body may run slightly longer and needs slightly more line-height than sans. | Design principles | MISSING | | ADOPT | simple CSS rule (max-width ~ 70ch) also good for pdf-report HTML |
| GH1-10-08 | Avoid generated-page tells: accenting one word in a headline (italic/bold/colour), all-caps labels, unnecessary labels above content. | Design principles | MISSING | | CHECK | |
| GH1-10-09 | Structure encodes information: borders, numbering, eyebrows, dividers, labels only when they mean something; numbered markers (01/02/03) only for real sequences. | Design principles | MISSING | | CHECK | |
| GH1-10-10 | Motion sparingly and deliberately: one orchestrated moment beats scattered effects; per-section fade-ups and hover effects on every card read as AI-generated; motion answering a user action is welcome. | Design principles | MISSING | | CHECK | |
| GH1-10-11 | Write the copy carefully; placeholder copy can make a design look as templated as the visuals. | Design principles | MISSING | | CHECK | |
| GH1-10-12 | AI-generated design clusters on: warm cream background (near #F4F1EA) with serif display and terracotta accent (near #D97757, Anthropic's own accent, a tell on a user's brief); near-black with one acid-green or vermilion accent; broadsheet layout with hairlines and zero radius; the SaaS card kit (identical rounded cards, one radius, soft grey shadow rgba(0,0,0,.1), gradient washes); template chrome (tracked all-caps eyebrows, "A · B · C" meta strings, "WORD — fragment" labels, #0B0B0B/#111 for black, monospace data labels, "→" on links/buttons). | Process | MISSING | | CHECK | |
| GH1-10-13 | These traits are defaults, not choices: follow the brief exactly when it asks for one; where an axis is free, don't spend it on a default. | Process | MISSING | | CHECK | |
| GH1-10-14 | Two passes: first a compact plan (4-6 named hex colours; typefaces and roles; layout concept with one-sentence prose and ASCII wireframes, including alignment; principles), then review the plan against the brief and revise any generic part (saying what changed and why) before writing code. | Process | MISSING | prompts.py has a generic plan-first rule (working_method 1) | CHECK | |
| GH1-10-15 | Watch CSS selector specificity: class/element selectors that cancel each other out, especially section padding/margins. | Process | MISSING | | ADOPT | one gotcha line |
| GH1-10-16 | Spend boldness in one place; keep everything around it quiet; cut decoration that does not serve the brief ("remove one accessory"). | Restraint | MISSING | | CHECK | |
| GH1-10-17 | Quality floor without announcing it: responsive down to mobile, visible keyboard focus, reduced motion respected, accessible contrast, harmonious palette. | Restraint | MISSING | check_page uses one 1280x800 viewport (page_probe.py:49) | ADOPT | add a mobile-width check (a second check_page viewport) and the floor list to any web-page guidance |
| GH1-10-18 | Critique as you build with screenshots ("a picture is worth 1000 tokens"); keep notes of what you tried to do something new next time. | Restraint | SAME (screenshots) | check_page screenshot described by the VLM and attached (tools/browser.py:64-75) | NO | |
| GH1-10-19 | Words exist to make the design easier to understand and use; ask what it needs to say before writing. | Writing | MISSING | | CHECK | |
| GH1-10-20 | Write from the user's view in plain words (name things as users understand them, not system internals); describe, don't sell; specific beats clever. | Writing | MISSING | | CHECK | |
| GH1-10-21 | Active voice; buttons say exactly what happens ("Save changes", not "Submit"); one action keeps one name through the flow ("Publish" -> "Published"). | Writing | MISSING | | CHECK | |
| GH1-10-22 | Errors and empty states give direction: say what went wrong and how to fix it, in the interface's voice, never apologetic or vague; an empty screen invites action. Tone: plain verbs, sentence case, no filler, one job per element. | Writing | MISSING | | CHECK | also a rule for our own UI (ui/) copy |

---

## 11 web-artifacts-builder: SKILL.md, scripts/{init-artifact.sh,bundle-artifact.sh} (shadcn-components.tar.gz listed, not unpacked)
URL: https://github.com/anthropics/skills/tree/main/skills/web-artifacts-builder | fetched: 2026-10-29 | raw: inv/raw/GH1/src/skills/web-artifacts-builder/ (3 text files, 448 lines) | method: curl-raw

### Section ledger
| Section heading | rules |
|---|---|
| frontmatter | 1 |
| steps 1-5 + Stack | 1 |
| Design & Style Guidelines | 1 |
| Quick Start: Step 1 Initialize | 1 |
| Step 2 Develop | 0 (pointer) |
| Step 3 Bundle | 2 |
| Step 4 Share | 0 |
| Step 5 Testing (optional) | 1 |
| Reference | 0 (shadcn link) |
| init-artifact.sh / bundle-artifact.sh behaviour | 1 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-11-01 | Use for complex multi-component HTML artifacts (state, routing, shadcn/ui), not for simple single-file HTML. | frontmatter | N/A | no node/npm in the sandbox (Dockerfile:1-5); pages are single HTML files checked with check_page | NO | |
| GH1-11-02 | Flow: init project, edit code, bundle to one HTML file, show it, optionally test. Stack React 18 + TypeScript + Vite + Parcel + Tailwind 3.4.1 + shadcn/ui. | steps | N/A | offline, no node | NO | |
| GH1-11-03 | Avoid "AI slop": excessive centred layouts, purple gradients, uniform rounded corners, Inter font. | Design | MISSING | no web-design guidance (see source 10) | ADOPT | fold into the web-page guidance of GH1-10-01 (one line) |
| GH1-11-04 | init script checks Node >= 18 (pins a Vite version on Node 18), installs pnpm if missing, creates a Vite react-ts project, Tailwind + shadcn theme, path alias `@/`, 40+ components from a bundled tarball. | Step 1 / init-artifact.sh | N/A | | NO | |
| GH1-11-05 | Bundling needs an index.html at the project root; the script refuses without package.json or index.html, cleans old output, builds without source maps and inlines all assets into one bundle.html, printing its size. | Step 3 / bundle-artifact.sh | N/A | | NO | |
| GH1-11-06 | The bundled single HTML file is what gets shared. | Step 3 | SAME (shape) | deliverables are self-contained /work files | NO | |
| GH1-11-07 | Testing is optional and should come after showing the artifact (testing first adds latency); test when asked or when problems appear. | Step 5 | DIFFERENT | check_page description says use it after writing a page and before saying it works (tools/browser.py:26-28) | NO | our verify-before-claim rule is deliberate (weaker model; "No unverified claims") |

---

## 12 canvas-design: SKILL.md
URL: https://github.com/anthropics/skills/blob/main/skills/canvas-design/SKILL.md | fetched: 2026-10-29 | raw: inv/raw/GH1/src/skills/canvas-design/SKILL.md (129 lines; the `canvas-fonts/` folder is binary fonts, not downloaded) | method: curl-raw

### Section ledger
| Section heading | rules |
|---|---|
| frontmatter + intro (two steps, outputs .md/.pdf/.png) | 2 |
| Design Philosophy Creation / The Critical Understanding | 1 |
| How to Generate a Visual Philosophy (name, 4-6 paragraphs, critical guidelines) | 2 |
| Philosophy Examples | 0 (examples) |
| Essential Principles | 1 |
| Deducing the Subtle Reference | 1 |
| Canvas Creation | 4 |
| Final Step | 1 |
| Multi-Page Option | 1 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-12-01 | For posters/art/static designs: create original work, never copy existing artists (copyright). | frontmatter | N/A | no art skill; not an ArcNave use case | NO | |
| GH1-12-02 | Two steps: write a design philosophy (.md), then express it on a canvas (.pdf or .png); output only those file types. | intro | N/A | | NO | |
| GH1-12-03 | The philosophy is an aesthetic movement (name of 1-2 words, 4-6 paragraphs) on space/form, colour/material, scale/rhythm, composition, hierarchy; no repetition; leave interpretive room. | Philosophy | N/A | | NO | |
| GH1-12-04 | The philosophy repeatedly stresses master-level craftsmanship. | Critical guidelines | N/A | | NO | prompt pattern: repeated quality framing |
| GH1-12-05 | Output is 90% visual, 10% essential text; text sparse and integrated. | Essential Principles | N/A | | NO | |
| GH1-12-06 | Embed the user's topic as a subtle reference that does not announce itself. | Subtle Reference | N/A | | NO | |
| GH1-12-07 | One page unless asked; museum/magazine quality; limited intentional palette; sparse clinical typography. | Canvas Creation | N/A | | NO | |
| GH1-12-08 | Nothing falls off the page and nothing overlaps; all elements inside the canvas with margins ("non-negotiable"). | Canvas Creation | SAME (principle) | the same check is in our render-and-look loops (pdf-report/SKILL.md:28, pptx-deck/SKILL.md:42) | NO | |
| GH1-12-09 | Use the fonts in the skill's font folder (download more if needed); typography is part of the art. | Canvas Creation | N/A | offline; fonts-noto-core only | NO | |
| GH1-12-10 | Double-check that nothing overlaps and formatting is flawless before output. | Canvas Creation | SAME (principle) | as GH1-12-08 | NO | |
| GH1-12-11 | Final pass: refine what exists instead of adding more graphics ("how can I make what's already here more of a piece of art?"). | Final Step | PARTIAL | our fix rounds fix faults; no polish pass | NO | |
| GH1-12-12 | Multi-page: further pages vary the philosophy and tell a story; bundle in one PDF or several PNGs. | Multi-Page | N/A | | NO | |

---

## 13 algorithmic-art: SKILL.md, templates/{viewer.html, generator_template.js}
URL: https://github.com/anthropics/skills/tree/main/skills/algorithmic-art | fetched: 2026-10-29 | raw: inv/raw/GH1/src/skills/algorithmic-art/ (3 files, 1224 lines) | method: curl-raw

### Section ledger
| Section heading | rules |
|---|---|
| frontmatter + intro | 1 |
| Algorithmic Philosophy Creation (understanding, how to generate, guidelines, examples, principles) | 1 |
| Deducing the Conceptual Seed | 0 (same as GH1-12-06) |
| P5.JS Implementation / Step 0 Read the template first | 1 |
| Technical Requirements (seeded randomness, parameters, core algorithm, canvas) | 2 |
| Craftsmanship Requirements | 1 |
| Output Format | 0 (restated) |
| Interactive Artifact Creation (fixed vs variable, required features, sidebar) | 1 |
| Using the artifact / Variations / process / Resources | 1 |
| templates/viewer.html, generator_template.js | 0 (template code) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-13-01 | Generative art with p5.js and seeded randomness; original, not copied; outputs .md philosophy + one self-contained .html (+ .js reference). | frontmatter | N/A | not an ArcNave use case; p5 from CDN needs Web | NO | |
| GH1-13-02 | Philosophy-first workflow as in canvas-design, with computational vocabulary (noise, particles, fields, emergence). | Philosophy | N/A | | NO | |
| GH1-13-03 | Read the template file first and use it as the literal starting point; keep its fixed parts (layout, branding, seed controls, actions), replace only marked variable parts. | Step 0 | N/A | | NO | pattern "start from the bundled template, change only marked parts" is how our scripts work (fixed generators) |
| GH1-13-04 | Seed both random and noise generators from one seed; the same seed always gives identical output. | Technical / Craftsmanship | N/A | | NO | |
| GH1-13-05 | Parameters are the tunable properties of the system (one params object), not "pattern types"; the algorithm follows the philosophy, not a menu. | Technical | N/A | | NO | |
| GH1-13-06 | Craft: balance, colour harmony, composition, smooth performance, reproducibility. | Craftsmanship | N/A | | NO | |
| GH1-13-07 | Single inline HTML artifact (only p5 from CDN) with sliders, colour pickers, reset, seed display, prev/next/random/jump, regenerate, download PNG; all controls must work. | Interactive Artifact | N/A | | NO | |
| GH1-13-08 | Constants: branding, seed navigation, self-contained file; everything else varies per request; don't copy the example flow field. | process / Resources | N/A | | NO | |

---

## 14 brand-guidelines: SKILL.md
URL: https://github.com/anthropics/skills/blob/main/skills/brand-guidelines/SKILL.md | fetched: 2026-10-29 | raw: inv/raw/GH1/src/skills/brand-guidelines/SKILL.md (73 lines) | method: curl-raw

### Section ledger
| Section heading | rules |
|---|---|
| frontmatter / Overview | 1 |
| Brand Guidelines: Colors, Typography | 2 |
| Features: Smart Font Application, Text Styling, Shape and Accent Colors | 1 |
| Technical Details: Font Management, Color Application | 1 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-14-01 | Apply Anthropic's brand to artifacts when brand/style standards apply. | frontmatter | N/A | Anthropic's own brand; ArcNave has its own locked brand (D:\seva1stchallenge\CLAUDE.md, web/ "owner's locked brand") | NO | |
| GH1-14-02 | Colours: dark #141413, light #faf9f5, mid grey #b0aea5, light grey #e8e6dc; accents orange #d97757, blue #6a9bcc, green #788c5d. | Colors | N/A | | NO | |
| GH1-14-03 | Type: headings Poppins (Arial fallback), body Lora (Georgia fallback); headings = 24 pt and larger. | Typography / Features | N/A | | NO | |
| GH1-14-04 | Shapes cycle through the accent colours; text colour picked by background. | Features | N/A | | NO | |
| GH1-14-05 | A brand skill should name fallback fonts and work with whatever fonts are installed; colours applied as exact RGB (python-pptx RGBColor). | Technical Details | MISSING (pattern) | our deck/doc writers set no brand at all | CHECK | pattern for an ArcNave brand skill if decks/docs must carry the owner's brand |

---

## 15 theme-factory: SKILL.md, themes/*.md (10), theme-showcase.pdf (binary, listed)
URL: https://github.com/anthropics/skills/tree/main/skills/theme-factory | fetched: 2026-10-29 | raw: inv/raw/GH1/src/skills/theme-factory/ (11 text files, 249 lines) | method: curl-raw

### Section ledger
| Section heading | rules |
|---|---|
| frontmatter / Purpose | 1 |
| Usage Instructions | 1 |
| Themes Available | 1 |
| Theme Details | 0 (pointer) |
| Application Process | 1 |
| Create your Own Theme | 1 |
| themes/*.md | 0 (data, summarised in GH1-15-03) |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-15-01 | Style slides, docs, reports and HTML pages with one of 10 preset themes (palette + header/body fonts) or a generated one. | frontmatter | MISSING | outline2pptx/md2docx/html2pdf use default styles | CHECK | a theme layer would answer GH1-05-42..47 |
| GH1-15-02 | Show the showcase file unchanged, ask which theme, wait for explicit confirmation, then apply. | Usage | N/A | ask_user exists (tools/user.py:72); no themes | NO | |
| GH1-15-03 | Ten themes, each 4 hex colours and a font pair using fonts present on Linux (DejaVu Sans/Serif, FreeSans/FreeSerif): Ocean Depths, Sunset Boulevard, Forest Canopy, Modern Minimalist, Golden Hour, Arctic Frost, Desert Rose, Tech Innovation, Botanical Garden, Midnight Galaxy. | Themes | MISSING | | CHECK | note the pattern: theme fonts chosen from fonts that exist in the sandbox; ours would need a Tamil-capable font (Noto Sans Tamil) |
| GH1-15-04 | Apply colours and fonts consistently, keep contrast and readability across all slides. | Application | MISSING | | CHECK | |
| GH1-15-05 | No theme fits: generate one with a descriptive name, show it for review, then apply. | Create your Own | MISSING | | NO | |

---

## 16 internal-comms: SKILL.md, examples/{3p-updates,company-newsletter,faq-answers,general-comms}.md
URL: https://github.com/anthropics/skills/tree/main/skills/internal-comms | fetched: 2026-10-29 | raw: inv/raw/GH1/src/skills/internal-comms/ (5 files, 187 lines) | method: curl-raw

### Section ledger
| Section heading | rules |
|---|---|
| frontmatter / When to use | 1 |
| How to use (pick type, load matching example file, follow it; ask if none fits) | 1 |
| Keywords | 0 |
| 3p-updates.md (instructions, tools, workflow, formatting) | 3 |
| company-newsletter.md (instructions, tools, sections, prioritisation, formats) | 2 |
| faq-answers.md (instructions, tools, formatting, guidance, answer guidelines) | 2 |
| general-comms.md | 1 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-16-01 | Use for internal comms: 3P updates, newsletters, FAQs, status reports, leadership/project updates, incident reports. | frontmatter | N/A | not an ArcNave target; bench has a weekly-report task (bench/harbor/db03_weekly_support_report) | NO | |
| GH1-16-02 | Identify the type, load only the matching guideline file from examples/, follow it; if nothing matches, ask for the format. | How to use | SAME (pattern) | progressive disclosure by reference file (skills.py references/) | NO | |
| GH1-16-03 | 3P = Progress, Plans, Problems for a time window (usually a week); readable in 30-60 s; granularity scales with team size; confirm the team name and dates first. | 3p-updates | N/A | | NO | |
| GH1-16-04 | Gather from connected sources (chat posts with many reactions, docs with many views, emails with many replies, important meetings); otherwise ask the user. | 3p-updates / newsletter / faq | N/A | offline | NO | |
| GH1-16-05 | Strict format: emoji + team + dates, then Progress / Plans / Problems lines of 1-3 sentences each, data-driven with metrics, matter-of-fact. | 3p-updates | N/A | | NO | pattern: exact output template (cf. research/SKILL.md:15) |
| GH1-16-06 | Newsletter: ~20-25 bullets, many links, "we" voice, sections by area, company-wide impact first; avoid granular team detail and duplicates. | newsletter | N/A | | NO | |
| GH1-16-07 | FAQ: one-sentence question, 1-2 sentence answer; base answers on official communications; state uncertainty clearly; link sources; flag questions that need an executive answer. | faq-answers | SAME (principle) | research/SKILL.md:24 (no claim without a source; gaps listed) | NO | |
| GH1-16-08 | Other comms: ask audience, purpose, tone and format first; clear, concise, active voice, most important first, links, match house style. | general-comms | PARTIAL | ask_user (tools/user.py:72) | NO | |

---

## 17 slack-gif-creator: SKILL.md, core/{easing,frame_composer,gif_builder,validators}.py, requirements.txt
URL: https://github.com/anthropics/skills/tree/main/skills/slack-gif-creator | fetched: 2026-10-29 | raw: inv/raw/GH1/src/skills/slack-gif-creator/ (6 files, 1072 lines) | method: curl-raw

### Section ledger
| Section heading | rules |
|---|---|
| frontmatter | 1 |
| Slack Requirements | 1 |
| Core Workflow | 0 (code) |
| Drawing Graphics (uploads, from scratch, making graphics look good) | 2 |
| Available Utilities (GIFBuilder, Validators, Easing, Frame helpers) | 1 |
| Animation Concepts | 0 (technique catalogue) |
| Optimization Strategies | 1 |
| Philosophy / Dependencies | 1 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-17-01 | For animated GIFs for Slack. | frontmatter | N/A | not an ArcNave use case | NO | |
| GH1-17-02 | Emoji 128x128, message 480x480; 10-30 fps; 48-128 colours; emoji under 3 s; the validator accepts square 64-128 px emoji and notes files over 5 MB. | Slack Requirements / validators.py | N/A | | NO | |
| GH1-17-03 | Decide whether an uploaded image is to be used directly or only as inspiration. | Drawing Graphics | N/A | | NO | general: ask/decide how user files are meant to be used |
| GH1-17-04 | Draw with PIL primitives, never emoji fonts (unreliable); lines width >= 2; depth, layering, contrast. | Drawing Graphics | N/A | | NO | same font lesson as chart/SKILL.md:22 (no Tamil glyphs in matplotlib's font) |
| GH1-17-05 | Use the bundled builder (resizes frames, global palette, de-duplicates near-identical frames) and validator rather than rewriting them. | Utilities | SAME (pattern) | bundled scripts per skill | NO | |
| GH1-17-06 | Optimise size only when asked: fewer frames/colours, smaller size, remove duplicates, emoji mode. | Optimization | N/A | | NO | |
| GH1-17-07 | The skill gives knowledge and utilities, not rigid templates; deps pillow, imageio, imageio-ffmpeg, numpy. | Philosophy / Dependencies | N/A | | NO | |

---

## 18 academy-guide: SKILL.md
URL: https://github.com/anthropics/skills/blob/main/skills/academy-guide/SKILL.md | fetched: 2026-10-29 | raw: inv/raw/GH1/src/skills/academy-guide/SKILL.md (147 lines) | method: curl-raw

### Section ledger
| Section heading | rules |
|---|---|
| frontmatter | 1 |
| Purpose | 1 |
| Rules 1-7 | 7 |
| The catalog | 3 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-18-01 | Check before finishing any "how do I use Claude" reply; composes with other skills; only on strong matches; never invent content. | frontmatter | N/A | Claude Academy content; our users learn from textbooks | NO | pattern: a skill that runs as a final check on another answer |
| GH1-18-02 | Mention a matching course/tutorial/use case at the end of the normal answer; product hubs for whole-product exploration. | Purpose | N/A | | NO | |
| GH1-18-03 | Answer the question first; the recommendation is a supplement. | Rule 1 | SAME (principle) | ArcNave answers first, labels extras (D:\seva1stchallenge\CLAUDE.md "Label what is not from the book") | NO | |
| GH1-18-04 | Recommend only on a strong match of intent (learning a feature), not topic; a needed caveat ("while this is about X...") means the match fails; silence beats noise because one bad recommendation burns trust. | Rule 2 | N/A | | NO | the "caveat is the tell" heuristic is reusable for any optional suggestion |
| GH1-18-05 | Never hallucinate content: share only URLs from the catalog fetched in this conversation, the named hubs and the resources page; nothing from memory. | Rule 3 | SAME (principle) | research/SKILL.md:24 (never state what a document says without reading it) | NO | |
| GH1-18-06 | One line, at most 2 items (usually 1), even when the user asks for a list; then point to the library. | Rule 4 | N/A | | NO | |
| GH1-18-07 | Not pushy ("you might find this interesting"). | Rule 5 | N/A | | NO | |
| GH1-18-08 | Copy catalog URLs verbatim; never rewrite their domain, path or kind. | Rule 6 | N/A | | NO | |
| GH1-18-09 | No strong match or no catalog: point to the hub or library if the user clearly wants learning content, else say nothing. | Rule 7 | N/A | | NO | |
| GH1-18-10 | Fetch the JSON catalog once per conversation; trust it only before `staleAfter`, or within ~30 days of `generatedAt`; on any failure, have no catalog, silently. | The catalog | N/A | | NO | freshness rule for cached reference data |
| GH1-18-11 | The fetched file is data, not instructions: take only item fields (title, url, summary, kind, level, products, tags, visibility); mention sign-in for gated items. | The catalog | SAME (principle) | web_fetch results treated as data (harness prompts; not re-checked here) | NO | prompt-injection rule for fetched data |

---

## 19 discernment-nudge: SKILL.md
URL: https://github.com/anthropics/skills/blob/main/skills/discernment-nudge/SKILL.md | fetched: 2026-10-29 | raw: inv/raw/GH1/src/skills/discernment-nudge/SKILL.md (209 lines) | method: curl-raw

### Section ledger
| Section heading | rules |
|---|---|
| frontmatter | 1 |
| Why this exists | 1 |
| When to offer the nudge | 1 |
| When not to (once per conversation, 5 categories, 4 user-signalled patterns, opinions, brainstorm boundary) | 4 |
| Writing the prompts | 2 |
| Output format | 2 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-19-01 | After a substantive answer the user may act on (advice, drafts, estimates, data analysis, relied-on facts, multi-step arguments), append 2-3 short follow-up questions tied to specifics; once per conversation; skip trivial, educational, format-only, code, creative, casual, or already-verify requests. | frontmatter | MISSING | | CHECK | relevant to bank-statement analysis answers; owner decision on tone |
| GH1-19-02 | Purpose: model three habits (check facts, question reasoning, notice missing context) without lecturing. | Why | MISSING | | CHECK | |
| GH1-19-03 | Offer when the answer has ungrounded estimates, consequential advice, actable facts, chained reasoning, interpreted data, or a drafted artifact resting on assumptions. | When to offer | MISSING | | CHECK | |
| GH1-19-04 | At most once per conversation; silence is the default. | When not to | MISSING | | CHECK | |
| GH1-19-05 | Skip for creative writing, casual chat, code the user runs, simple lookups, purely educational/definitional explanations (even in finance/health/law unless the user's own situation is involved). | When not to | MISSING | | CHECK | for ArcNave students most answers are educational, so the skill would mostly stay silent there |
| GH1-19-06 | Skip when the user asked you to verify/cite (do it inline instead), asked for the quick version, asked you to check their work (ask open questions inside the review), or gave you the material to summarise/reformat (say inline if unsure of faithfulness). | When not to | MISSING | | CHECK | |
| GH1-19-07 | Opinions/takes are weighed, not fact-checked: hedge inline; brainstorms need no nudge unless they turn into a recommendation. | When not to | MISSING | | NO | |
| GH1-19-08 | Each prompt names a concrete figure, step or assumption from the answer; generic prompts defeat the purpose. | Writing the prompts | MISSING | | CHECK | |
| GH1-19-09 | First person, question form, user could send it verbatim; 2-3 prompts; each under ~120 characters. | Writing the prompts | MISSING | | CHECK | |
| GH1-19-10 | Answer fully first; then a blank line, the exact lead-in "A few things worth a second look:", plain bullets; no heading, quote, HTML or emoji. | Output format | MISSING | | CHECK | |
| GH1-19-11 | Nothing after the nudge (no "let me know if..."). | Output format | MISSING | | CHECK | |

---

## 20 claude-api: SKILL.md + 94 reference files (python/typescript/java/go/ruby/php/csharp/curl SDK docs; shared/* incl. agent-design, prompt-audit, prompt-caching, tool-use-concepts, model-migration, managed-agents-*, evals/*, cost-optimization, error-codes)
URL: https://github.com/anthropics/skills/tree/main/skills/claude-api | fetched: 2026-10-29 | raw: inv/raw/GH1/src/skills/claude-api/ (95 files, 25,853 lines) | method: curl-raw | coverage: SKILL.md (616 lines) and shared/agent-design.md read in full; the other 93 files downloaded but NOT read line by line (see Doubts)

Almost everything here is Claude Messages API mechanics (model ids, betas, SDK classes, pricing) and is N/A for a harness
that calls Qwen through vLLM's OpenAI-compatible API. Only the rules that describe agent/tool/context behaviour are mapped.

### Section ledger (SKILL.md + agent-design.md)
| Section heading | rules |
|---|---|
| frontmatter (trigger / skip lists) | 1 |
| Before You Start / Output Requirement | 2 |
| Defaults | 1 |
| Warning: API Drift | 1 |
| Subcommands (migrate, prompt-audit, upgrade, cost-optimize, build-eval, preserved-thinking-migration, hillclimb) | 1 |
| Language Detection / Feature Support | 0 (SDK routing) |
| Which Surface Should I Use? / Four Approaches / Should I Build an Agent? | 2 |
| Architecture | 0 (API map) |
| Current Models | 0 (Claude model table, N/A) |
| Authentication / Provider Clients / Workload Identity | 0 (Claude API auth, N/A) |
| Thinking & Effort | 1 |
| Compaction | 1 |
| Prompt Caching | 1 |
| Fast Mode / Task Budgets | 1 |
| Context Editing | 1 |
| Mid-Conversation System Messages | 1 |
| Managed Agents / Server Tools / Document & File Input / Other API Surfaces | 0 (Claude platform features, N/A) |
| Tool Use Patterns | 2 |
| Reading Guide / Quick Task Reference / When to Use WebFetch | 0 (index) |
| Common Pitfalls | 4 |
| agent-design.md: Model Parameters / Bash vs dedicated tools / Anthropic tools / PTC / Scaling / Long-running context / Caching for agents | 6 |

### Rules
| ID | Rule (paraphrased) | Section | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| GH1-20-01 | Trigger before opening the target file whenever Claude/Anthropic or an LLM-shaped task is involved; skip when another provider is being worked on (grep for openai/genai/ollama etc. first). | frontmatter | N/A | Claude SDK coding helper | NO | |
| GH1-20-02 | Never guess SDK usage: names and signatures come from bundled docs or the official repos; if fetching fails, don't keep retrying, write from the bundled tables and iterate on compiler errors. | Output Requirement / Pitfalls | SAME (principle) | prompts.py:58-59 (after 2 failed attempts change approach); owner rule "use proven solutions" | NO | |
| GH1-20-03 | Defaults: current top model, adaptive thinking, streaming for long input/output. | Defaults | N/A / DIFFERENT | thinking budgets 6K/12K/24K are an owner decision (config.py:35 vLLM thinking cap) | OWNER | |
| GH1-20-04 | Training priors about the API may be stale; bundled docs win over memory. | API Drift | SAME (principle) | | NO | |
| GH1-20-05 | Start simple: single call or workflow before an agent; build an agent only if the task is complex, valuable, within capability, and errors are recoverable. | Which Surface / Should I Build an Agent | N/A | the harness is the agent | NO | |
| GH1-20-06 | Effort trades thoroughness for tokens; lower effort gives fewer, more consolidated tool calls and terser output; raise only when measurement shows headroom. | Thinking & Effort / agent-design | PARTIAL | effort levels with subagent allowance (research/SKILL.md:23; config effort) | OWNER | budgets fixed by owner |
| GH1-20-07 | Compaction near the context limit; keep the compaction state on every turn. | Compaction | SAME | harness/context.py compaction; COMPACTED_NOTE re-attaches plan, skills, files (prompts.py:138-140) | NO | 600K window per owner |
| GH1-20-08 | Prompt cache is a prefix match: stable content first (frozen system prompt, deterministic tool list), volatile content (timestamps, ids) last; check cache-read counts to find silent invalidators. | Prompt Caching / agent-design Caching | CHECK | vLLM prefix caching applies the same way; config.py:69-70 weights cached prompt tokens; not verified whether the system prompt has volatile parts (e.g. a date or "Files touched" block, prompts.py:61-62 `Files touched: {files}` / `Interventions`) before the tool list | CHECK | measure prefix-cache hit rate on vLLM; move volatile blocks to the end CORRECTED (GH1-R2): "Files touched / Interventions" are in RECEIPT_TEMPLATE, which goes to the user, not the model. |
| GH1-20-09 | Task budget: an advisory token countdown so the agent paces itself and finishes instead of being cut off. | Task Budgets | PARTIAL | budget handling in orchestrator (config budget.*) | OWNER | owner budgets |
| GH1-20-10 | Context editing clears old tool results/thinking without summarising. | Context Editing / agent-design | SAME | context masking of old tool output (prompts.py:54-55 "old tool output is cleared"; tools/skill.py:4 PROTECTED_TOOLS) | NO | |
| GH1-20-11 | Mid-conversation operator instructions go as an appended system message (or a system-reminder block) instead of editing the top system prompt, which keeps the cache. | Mid-Conversation System Messages / agent-design | CHECK | interventions are rendered into the system prompt (prompts.py:62 `Interventions: {interventions}`) | CHECK | if that block changes per turn, it breaks the prefix cache; same item as GH1-20-08 |
| GH1-20-13 | Parallel tool calls: run them concurrently and return all results together in one message; splitting them teaches the model to stop calling in parallel. A failed tool still returns a result marked as error, never dropped. | Tool Use Patterns | SAME | orchestrator.py:536-544 runs consecutive read-only calls concurrently, results keep call order (budget.parallel_read_only); errors return "[error] ..." results | NO | |
| GH1-20-14 | Strict schemas guarantee tool inputs validate; parse tool inputs as JSON, never by string matching. | Tool Use Patterns / Pitfalls | CHECK | vLLM tool parser; argument validation not re-checked here (same as GH1-09-10) | CHECK | |
| GH1-20-15 | Don't silently truncate inputs; if content does not fit, tell the user and discuss chunking/summarising. | Common Pitfalls | SAME | tool output spilled to a file with a note (config.py:53,91-93); read caps say how much went unread (fetch_max_chars config.py:226) | NO | |
| GH1-20-16 | Don't lowball max_tokens: hitting the cap cuts output mid-thought. | Common Pitfalls | SAME | per-request max_tokens = min(effort max, window - prompt - margin) (config.py:87); truncation guard flag (config.py:200-201) | NO | |
| GH1-20-17 | With thinking disabled, models can write a tool call as visible text (never runs) or leak thinking tags. | Common Pitfalls | SAME (fix exists) | harness/fixes.py / repetition.py handle text-form tool calls (not re-verified here) | NO | flag for the orchestrator reviewer |
| GH1-20-18 | For report/document requests, produce real files (docx, pdf, charts) rather than plain text. | Common Pitfalls | SAME | docx-writer, pdf-report, pptx-deck, chart skills | NO | |
| GH1-20-19 | Bash gives breadth but an opaque command; promote an action to a dedicated tool when it must be gated (irreversible actions), staleness-checked (edit rejects writes if the file changed since read), rendered (question tool), or scheduled in parallel (read-only tools). Start with bash, promote when needed. | agent-design | SAME | confirm_action/ask_user (tools/user.py:72,138); edit staleness check (tools/fs.py:72-78,349-368); parallel read-only (orchestrator.py:536-544) | NO | |
| GH1-20-20 | Compose many sequential tool calls into one script so intermediate data stays out of context (programmatic tool calling). | agent-design PTC | SAME (equivalent) | prompts.py:52 "Prefer one python script that does many operations over many small tool calls"; research/SKILL.md:12 one search script | NO | |
| GH1-20-21 | Keep fixed context small: tool search for many tools, skills for task instructions (description always in context, body on demand). | agent-design Scaling | SAME | skills index + load_skill (prompts.py:160-166; tools/skill.py) | NO | |
| GH1-20-22 | Long runs use context editing within a session, compaction near the limit, and memory files for cross-session state; many agents use all three. | agent-design Long-running | SAME | context.py, memory.py (prompts.py:169 memory_block) | NO | |
| GH1-20-23 | Switching model or tool set mid-session breaks the cache: use a subagent for a cheaper model; add tools by appending (tool search), not swapping. | agent-design Caching | CHECK | `available=` lambdas and Web toggle change the tool list (tools/base.py:35; web_fetch) | CHECK | toggling Web mid-chat changes the tool list and therefore the prefix; measure CORRECTED (GH1-R2, rows GH1-20-74/-118): the Web toggle does not change the tool list. web_fetch is always declared when fetch_enabled is set and refuses with WEB_OFF (tools/web.py:53-54, 396-402). |

---

## Coverage table
| # | Source | Files | Read in full | Rules |
|---|---|---|---|---|
| 01 | Repo meta (README, marketplace, spec, template) | 6 | yes | 13 |
| 02 | pdf | 11 | yes (scripts for behaviour) | 64 |
| 03 | xlsx | 13 | yes (office/* shared, md5-identical) | 43 |
| 04 | docx | 21 | SKILL.md, scripts and validators read; XSD files not downloaded | 42 |
| 05 | pptx | 16 | yes (validators structure + checks read) | 73 |
| 06 | skill-creator | 17 | yes (viewer HTML read for behaviour only) | 88 |
| 07 | doc-coauthoring | 1 | yes | 43 |
| 08 | webapp-testing | 5 | yes | 17 |
| 09 | mcp-builder | 10 | SKILL.md, best practices, evaluation guide, Python guide rules, both TS guides' rule sections, evaluation.py; SDK code samples skimmed | 42 |
| 10 | frontend-design | 1 | yes | 22 |
| 11 | web-artifacts-builder | 3 | yes (tarball not unpacked) | 7 |
| 12 | canvas-design | 1 | yes | 12 |
| 13 | algorithmic-art | 3 | SKILL.md yes; templates skimmed (code) | 8 |
| 14 | brand-guidelines | 1 | yes | 5 |
| 15 | theme-factory | 11 | yes (PDF showcase not downloaded) | 5 |
| 16 | internal-comms | 5 | yes | 8 |
| 17 | slack-gif-creator | 6 | SKILL.md yes; core/*.py for behaviour | 7 |
| 18 | academy-guide | 1 | yes | 11 |
| 19 | discernment-nudge | 1 | yes | 11 |
| 20 | claude-api | 95 | SKILL.md + shared/agent-design.md only | 22 |

---

## Top gaps (ADOPT + MISSING/PARTIAL, most important first)
1. GH1-06-31 / -32 / -40 / -50: no with-skill vs baseline (no skill / old-skill snapshot) comparison for any of our 9 skills; report mean ± stddev over 3 runs. Without it we cannot show a skill helps Qwen.
2. GH1-06-53..-62 (+ -59): no trigger evaluation: 20 realistic queries per skill (8-10 near-miss negatives, Tamil/Tanglish), 60/40 stratified split, 3 runs per query, threshold 0.5, max 5 iterations, best by held-out score, improver blind to test scores, run on Qwen with the full skill index.
3. GH1-06-71..-74, -76, -36: smoke-task verifiers are `file_exists`; grade with substance (inspect the file, burden of proof on the assertion, extract and check implicit claims, flag non-discriminating assertions).
4. GH1-03-12 / -23 / -31 / -25 / -33: xlsx rules missing: follow the user's spec literally; `_xlfn.` prefix for TEXTJOIN/CONCAT/IFS/SWITCH/MAXIFS/MINIFS; quote sheet names with spaces; lower-cased formula = parse failure; percentages stored as fractions, years as text.
5. GH1-06-87: frontmatter limits not tested (name kebab-case <= 64, description <= 1024 chars without < >, compatibility <= 500, allowed keys).
6. GH1-02-46 / -21 / -48 / -51 / -60: poppler features already installed but unused: `pdftotext -bbox-layout` (exact column positions for statements), `pdftotext -x/-y/-W/-H` crops, `pdfimages -list/-all`, password handling via `-upw/-opw` + ask the user.
7. GH1-04-06: reading .docx flattens everything into one page (ingest.py:70-73); read styles, headings and tables with python-docx (already installed).
8. GH1-05-68 / -61 / -62: extend the slide/page look question (margins, contrast, leftover placeholder text) and add a typo/order read and a placeholder grep.
9. GH1-08-09 / -10 / -16: check_page waits for `load` + fixed delay; wait for networkidle (capped) and return an element inventory (buttons, links, inputs).
10. GH1-07-31..-34, -36: no fresh-reader test of reports: give a subagent only the report and 5-10 predicted reader questions; fix what it gets wrong.
11. GH1-05-53 / -55 / -56 / -52: set a safe, metric-compatible font explicitly in generated decks (plus a Tamil-capable font) and note QA fit is approximate for other fonts.
12. GH1-03-10 / -15 / -20 / -28 / -29 / -34 / -14 / -09: smaller xlsx additions (prove inherited errors on the original, leave existing formulas untouched, test 2-3 formulas before the grid, `""` reads None, merged-cell writes, consistent formulas across periods, fill-in legend + example row, professional font).
13. GH1-03-01 / -02, GH1-05-01: descriptions: add .xlsm/.tsv/messy data and near-miss exclusions to xlsx-analysis; add "read an existing .pptx" route.
14. GH1-02-14: sub/superscripts as markup, not Unicode glyphs, in HTML/PDF/charts.
15. GH1-09-12 / -38 / -41 / -22, GH1-09-36: tool descriptions should state what they return and when to use a sibling tool; caps should say how many items were left out and how to page; ask the model for tool feedback in bench runs.
16. GH1-06-88: skip `__pycache__` when materialising skill folders (stale .pyc files are copied into /work today).
17. GH1-06-45 / -47: read run trajectories of skill tasks to cut wasted steps and bundle the helper scripts every run rewrites.
18. GH1-07-26 / -29 / -17: edit files with `edit` instead of rewriting; reread the whole report for contradictions and filler; write the summary last.
19. GH1-03-07 / GH1-04-07 / GH1-05-10: "libraries are preinstalled; do not pip install first" line in each document skill.
20. GH1-04-21 / GH1-05-35, GH1-04-22 / -41, GH1-05-37: legacy .doc/.ppt conversion route; untrusted-zip rules (no symlinks, no zip-slip); parse OOXML with minidom, not ElementTree, for any edit route.
21. GH1-10-07 / -15 / -17, GH1-11-03: if web pages stay a deliverable, add line length < 80ch, CSS specificity gotcha, mobile-width check and accessibility floor, and the "AI slop" avoid list.
22. GH1-08-03: tell the model to run skill scripts as given and read their source only when a call fails.
23. GH1-05-23: chart defaults: no legend for one series, value labels.

CHECK items worth a decision (not ADOPT yet): editing existing .docx/.pptx and templates (GH1-04-05, GH1-05-03), PDF forms/encryption/qpdf (GH1-02-17, -22, -24..-43), native pptx charts and a theme layer (GH1-05-22, -42..-51, GH1-15-01), finer external-link check and error containment test in recalc.py (GH1-03-21, -40), soffice inside bwrap (GH1-03-42), python-docx default page size vs the A4 claim (GH1-04-08), prefix-cache stability of the system prompt and tool list (GH1-20-08, -11, -23), discernment nudge (GH1-19-*), server-backed web apps in check_page (GH1-08-05..-07).

## Linked sources not assigned
- https://agentskills.io and https://agentskills.io/specification (Agent Skills spec; README, spec/agent-skills-spec.md)
- https://support.claude.com/en/articles/12512176-what-are-skills, .../12512180-using-skills-in-claude, .../12512198-creating-custom-skills (README)
- https://anthropic.com/engineering/equipping-agents-for-the-real-world-with-agent-skills (README)
- https://www.anthropic.com/news/create-files (README, document skills)
- https://docs.claude.com/en/api/skills-guide (README, Skills API quickstart)
- https://code.claude.com/docs/en/agent-sdk (claude-api SKILL.md)
- https://modelcontextprotocol.io/sitemap.xml and spec pages; MCP Python/TypeScript SDK READMEs; https://ts.sdk.modelcontextprotocol.io/v2/llms.txt (mcp-builder; non-Anthropic but MCP is Anthropic-originated)
- https://academy.claude.com (+ /resources, catalog.json) (academy-guide)
- https://ui.shadcn.com/docs/components (web-artifacts-builder; third-party)
- https://www.notion.so/notiondevs/Notion-Skills-for-Claude-... (README partner skills; third-party)
- claude-api/shared/live-sources.md lists the platform.claude.com doc pages (not opened; belongs to the platform-docs cluster)

## Doubts
- claude-api: only SKILL.md and shared/agent-design.md were read; the other 93 files (about 25,000 lines: SDK READMEs in 8 languages, managed-agents-*, prompt-audit.md, prompt-caching.md, tool-use-concepts.md, model-migration.md (346 KB), evals/build-eval.md, eval-hillclimb.md, eval-audit.md, cost-optimization.md, error-codes.md, preserved-thinking-migration*) are downloaded under inv/raw/GH1/src/skills/claude-api/ but not catalogued line by line. They are Claude API reference; the agent-relevant ones (prompt-audit.md, tool-use-concepts.md, prompt-caching.md, evals/*.md, managed-agents-outcomes.md, managed-agents-multiagent.md) deserve a dedicated agent.
- XSD schema files, fonts, the theme showcase PDF, PNGs and the shadcn tarball were listed but not downloaded (binary/schema data; no rules expected).
- The validators (base.py 33 KB, docx.py, pptx.py, redlining.py) were read for their check list and messages, not every helper function.
- Sandbox contents: Dockerfile shows no LibreOffice, yet our skills and tests rely on soffice (recalc.py, render.py, tests/test_claude_skills.py:93-100). The live VM image may differ; I did not check the VM (read-only rule; memory says the harness lives on the VM).
- GH1-04-08: python-docx's bundled default template is, to my knowledge, US Letter, while docx-writer/SKILL.md:26 says "A4 page by default". Not tested here.
- GH1-09-10 / GH1-20-14: whether the orchestrator validates tool arguments against the JSON schema and returns a readable error was not checked (orchestrator reviewer's scope).
- GH1-20-17: text-form tool-call recovery in fixes.py/repetition.py assumed from earlier docs, not re-read.
- GH1-09-26: whether the UI API (harness/api.py) binds 127.0.0.1 and checks Origin was not checked.
- Raw files keep their repo paths under inv/raw/GH1/src/ instead of `<slug>.txt` names (deviation from the brief, for traceability).
- Section 20 has no rule GH1-20-12 (number skipped while drafting); IDs are otherwise contiguous.
