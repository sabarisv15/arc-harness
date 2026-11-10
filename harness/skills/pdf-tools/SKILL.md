---
name: pdf-tools
description: Reads and rearranges existing PDF files with pdfplumber and poppler command-line tools - tables (including ruled grids, stacked cells and records over several rows), bank statements with column layout kept, text with page ranges, page counts, splitting, merging, rotating or unlocking files, OCR, and page images for scanned or visual pages. Use this skill whenever the user shares, uploads or mentions a PDF and wants anything from it - text, numbers, tables, lists or totals - or wants pages split, extracted or merged, even if they do not say "PDF". Do not use for creating a new PDF; use pdf-report. Do not use for Word, Excel or PowerPoint files.
paths: "docs/**/*.pdf"
compatibility: poppler-utils (pdfinfo, pdftotext, pdftoppm, pdfseparate, pdfunite); pdfplumber for table_rows.py; qpdf and pypdf for rotation, decryption, encryption and repair; tesseract (eng, tam) for OCR. The desktop sandbox (WSL2) has all of them; another sandbox may lack some, so check with `command -v` first
---
# pdf-tools

Pick the route for the task, run the command, and check the result against the page image when numbers matter.

## Routes
One default per kind of input; use the alternative only when the default fails its check.

| Task | Route |
|---|---|
| Uploaded document | grep `/work/docs/<id>/pages/NNN.md` to find the pages (its notice names the original file). Take tables from the table routes below, not from `NNN.md`, whose reading order can scramble columns |
| Page count, size, metadata | `pdfinfo /work/f.pdf` |
| Plain text of some pages | `pdftotext -f 3 -l 5 /work/f.pdf /work/f_p3-5.txt` |
| Table with ruled cells (grid lines): result sheets, mark lists, invoices, forms | **Default:** `python3 /work/.skills/pdf-tools/scripts/table_rows.py /work/f.pdf 3 9 -o /work/rows` (pdfplumber; one CSV per page, a cell that holds two stacked words keeps both, e.g. `Absent` and `RA` on two lines). If it says pdfplumber is missing or finds no table, use the bbox route |
| Table without grid lines: bank statements, aligned columns | **Default:** `NNN.layout.txt` (uploads) or `pdftotext -layout -f 3 -l 5 /work/f.pdf /work/f_p3-5.layout.txt`. When columns are ambiguous or shift between pages, use the bbox route |
| Bbox route (fallback for both) | `pdftotext -bbox-layout -f 3 -l 3 /work/f.pdf /work/p3.html`, then `python3 /work/.skills/pdf-tools/scripts/bbox_rows.py /work/p3.html` (see Steps) |
| Table or statement over many pages | Page-by-page CSV route in Steps: `/work/rows/page_NNN.csv` per page, one loader script, reconcile before answering |
| Question about a scanned document (which entries, dates, items, a value on some page) | **Default:** look at the pages yourself: `read(path="/work/f.pdf", pages=[1, ..., 20])`, then the next 20, so every page image is in front of you (pages are turned upright first), and answer from them with the page of each entry. Read a date or number off the image only where you can see it; name any page or entry you could not read |
| Scanned statement or table you must turn into data (every row into Excel/CSV, totals or balances over all rows) | Look at the pages with `read(path="/work/f.pdf", pages=[...])` a few at a time and write each page's rows to `/work/rows/page_NNN.csv` as you read it (the page-by-page CSV route in Steps). Then one Python script loads those files and checks the balance across page breaks |
| Scanned page, chart, stamp, handwriting, or text that comes out empty or garbled | If the pages are attached in the conversation (`[Attached pages]`), read them there and use `view_pages` only with `region` and `zoom`. Otherwise `view_pages(path="/work/f.pdf", pages=[3], question="...")`, or `read(path="/work/f.pdf", pages=[3])` when it shows page images |
| A page as a PNG (to look at closely or embed) | `pdftoppm -f 3 -l 3 -r 150 -png /work/f.pdf /work/f_page` (writes `f_page-3.png`, zero-padded in longer files) |
| Split into single pages | `mkdir -p /work/split && pdfseparate -f 1 -l 10 /work/f.pdf /work/split/page-%d.pdf` |
| Merge files, or keep some pages | `pdfunite /work/a.pdf /work/b.pdf /work/merged.pdf`; for pages 3-5 only: `qpdf /work/f.pdf --pages . 3-5 -- /work/f_p3-5.pdf` |
| Rotate pages in the file | `qpdf /work/f.pdf --rotate=+90:2,4 /work/f_rotated.pdf` (pages 2 and 4 clockwise; `--rotate=+90` alone turns every page) |
| Password-protected PDF (`Encrypted: yes`) | `qpdf --password=PASS --decrypt /work/f.pdf /work/f_open.pdf` with the password the user gave; if you do not have it, ask the user for it. To protect a file: `qpdf --encrypt USERPW OWNERPW 256 -- /work/f.pdf /work/f_locked.pdf` |
| PDF that tools refuse or report as damaged | `qpdf --check /work/f.pdf`; repair with `qpdf /work/f.pdf /work/f_fixed.pdf` and use the fixed copy |
| Searchable text from scanned pages (to grep many pages; the page image stays the source for numbers) | `pdftoppm -f 3 -l 3 -r 300 -png /work/f.pdf /work/ocr_p` then `tesseract /work/ocr_p-3.png /work/ocr_p3 -l eng+tam` (writes `ocr_p3.txt`) |
| Create a PDF | Use the pdf-report skill |

## Steps
- [ ] Run `pdfinfo` first: the page count bounds every `-f`/`-l` range, and `Encrypted: yes` means the tools may refuse the file.
- [ ] Extract only the pages you need into a file under `/work`, then grep or read the file. Print at most a page or two of text at a time.
- [ ] Scripts: run `python3 /work/.skills/pdf-tools/scripts/<script> --help` for the options; do not read their source.
- [ ] One page first. Extract ONE page with the chosen route, look at that page's image (`view_pages`), and compare a few rows cell by cell. Fix the route or your loader until they match, and only then run every page. A parser that is wrong on page 1 is wrong on all of them.
- [ ] Ruled table: `table_rows.py` writes `rows/page_NNN.csv` with `table,row,c1,c2,...`. Read the header row (it names the columns), then write one loader that maps columns by that header. A record that spans several rows (the first cells empty: more semesters, more lines of one entry) belongs to the row above: fill it down in the loader, also across a page break.
- [ ] Table without grid lines: write one Python script that reads the `-layout` text, splits each row into columns at runs of 2 or more spaces (or at fixed character positions taken from the header line), writes `/work/table.csv`, and prints the row count and the column totals. Use xlsx-analysis for the analysis after that.
- [ ] Bbox route: run `pdftotext -bbox-layout -f N -l N /work/f.pdf /work/pN.html` (xMin/xMax/yMin/yMax per word) and `python3 /work/.skills/pdf-tools/scripts/bbox_rows.py /work/pN.html -o /work/pN_lines.txt` to get each line as cells with their x ranges (`--csv` gives one cell per row: page,line,y,x0,x1,text). Read the header row's cells: their x ranges define the columns. Then assign cells to columns by x in your script, or pass the x positions between the columns as `--bounds 80,210,330` to get a grid CSV (a cell goes to the column holding its centre; check right-aligned numbers against the header's right edge). Do not count characters by hand.
- [ ] Table or statement over several pages: work page by page and keep the data in files, not in your reasoning or in script source.
  - Each page's rows go to `/work/rows/page_NNN.csv` (`table_rows.py` writes them; a script parses the `NNN.layout.txt` or bbox lines; for a scanned page you read as an image, write the rows you read into the CSV with the write tool or a shell heredoc: a data file, never script source). Keep the printed row order. One file per page means a re-read or a fix touches one page only.
  - Never type extracted rows or numbers into a Python script's source (lists, dicts, string literals). The script loads `/work/rows/*.csv` (`glob`, sorted) and computes from them. Old tool output is cleared from context as the chat grows, so the CSV files are what lasts.
  - A large document (hundreds of pages) whose every row must be extracted: split the page ranges across subagents, for example `wide_research`, each writing its own `rows/` files for its range (say, `rows/page_101.csv` to `rows/page_200.csv`) and returning the row counts. Merge by loading the files, not by pasting results.
  - Before answering, reconcile: the row count per page against the rows on the page, and, where the document prints opening and closing balances or totals, the opening balance plus credits minus debits against the closing balance, and your column totals against the printed totals. Report any page that does not match.
- [ ] A question about scanned pages (which entries, which dates): read the pages 20 at a time and note only what the question asks for; do not copy out every row, and do not split the pages across subagents.
- [ ] Extracting a page by image (`view_pages`, `read`) into data: transcribe everything on it, in document order, with each table as a pipe table (`| a | b |`) and each chart's values read off. For a complex chart or table list every data point or row first, then answer. Do not summarise rows.
- [ ] Check the pages where the numbers matter against their image (see Verify) before reporting.

## Gotchas
- Without `-layout`, `pdftotext` follows reading order, which can scramble table columns (a debit lands in the balance column). With `-layout`, two-column prose comes out side by side on each line; use plain mode for prose.
- `pdftotext` gives an empty or near-empty file for a scanned page: it reads the text layer only. Fall back to OCR (tesseract route) to get searchable text, and check every number you report from it against the page image (Verify 3).
- A row that wraps onto a second line in the PDF wraps in the `-layout` text too; join continuation lines (no date or amount in the first column) to the row above in your script.
- In `-layout` text a cell with two stacked words (`Absent` above `RA`) lands on two lines, and a name can sit on the line above its row number. Use `table_rows.py` for ruled tables instead of guessing which line a word belongs to.
- Amounts keep their thousands separators and may carry `Cr`/`Dr` or a trailing `-`; strip these in Python, not by hand.
- Absence: if a name, row, page or value is not in what you read, say "not found in the pages read" and name those pages (or the file). Never write that the document "does not contain" or "does not exist" it; search all page files (grep) before saying even that much.
- Figures that disagree (two totals, a table against its caption, one page against another) are reported apart, each with its page and source. Never merge, average or pick one silently; keep the basis or definition each one states. When one side of the disagreement is your own reading of a scan, re-read it first (Verify 5).
- A bbox line is built from y positions: words of a wrapped cell sit on different lines, so join continuation lines by x range, as with `-layout`. Superscripts and small print can land a few points off; raise `--y-tol` (default 3) or lower it if two close lines merge.
- `pdfseparate` needs `%d` in the output name, and it overwrites existing files with the same names.
- To read a sideways scan you only need the image turned: render it with `pdftoppm` and turn the PNG with PIL (`Image.open(p).rotate(90, expand=True).save(p)`). Use the qpdf rotate route only when the user wants the PDF file itself fixed.
- qpdf writes a new file and never changes the input; `--pages . 3-5 --` means "pages 3 to 5 of the input file".
- `pdftoppm` pads page numbers with zeros to the width of the document's page count (`f_page-07.png` in a 10-page or longer file), so list the folder rather than guessing names.

## Verify
1. Ranges: the number of pages you extracted or split equals the range you asked for (`ls /work/split | wc -l`, or `pdfinfo /work/merged.pdf | grep Pages` equal to the sum of the inputs' pages).
2. Tables: the script's row count (and, over several pages, each `rows/page_NNN.csv`'s count) equals the rows on the page, and, where the document prints totals or a closing balance, your column totals or running balance match them. A pass is an exact match.
3. Look at the page image of every page whose numbers you report (`view_pages` or `read` with `pages=[N]`), comparing a few rows digit by digit with your extraction. A pass is no differing digit.
4. If a check fails, fix the range or the column split, re-run the extraction and re-check. Stop after 2 fix rounds and tell the user which pages or rows could not be read reliably.
5. On a scanned page, a check that fails (a running balance that breaks, a total that differs) points at your reading first: images that are skewed, rotated, stamped or small are misread, and on a skewed page a balance can sit a row away from its amount. Before saying the document is wrong, view that row again cropped and zoomed (`view_pages` with `region` and `zoom`), read the amount and the balances above and below it, and fix your CSV. Say the document itself is inconsistent only when the re-read printed figures still disagree, and quote them with the page; otherwise report the row as "could not be read reliably". A printed figure half covered by a stamp or fold is uncertain: give what you can see and what the other figures imply (opening + credits - debits), and do not present a guess as the printed value.
