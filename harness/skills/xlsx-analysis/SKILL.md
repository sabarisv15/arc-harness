---
name: xlsx-analysis
description: Reads, cleans and analyses tabular data from .xlsx and .csv files (totals, averages, group-bys, pivots, reconciliations) with one Python script, and writes a .csv or an .xlsx whose totals and balances are live formulas, recalculated and error-checked with LibreOffice. Use this skill whenever a spreadsheet or CSV is the main input or output: the user shares one, asks about its numbers, or wants an Excel file, even when they only call it the sheet or the data. Do not use for charts; use chart after computing the numbers here.
paths: "docs/**/*.xlsx, docs/**/*.xlsm, docs/**/*.csv, docs/**/*.tsv"
compatibility: python3 with openpyxl; LibreOffice (soffice) for recalc.py. Without openpyxl, xlsx_dump.py gives a rough preview and csv2xlsx.py writes a plain sheet
---
# xlsx-analysis

Look at the data briefly, compute everything in one script, write the result file, then recalculate and check it.

## Steps
- [ ] Look at the data first:
  - XLSX: `python3 /work/.skills/xlsx-analysis/scripts/xlsx_dump.py /work/f.xlsx` prints each sheet's name and size and its first 20 rows of saved values as CSV. Add `--sheet NAME --rows 200` for one sheet or more rows, and `--formulas` to see the formulas instead of their values (a second, separate load).
  - CSV: `python3 -c "import csv;r=list(csv.reader(open('/work/f.csv',encoding='utf-8-sig')));print(len(r));print(r[:5])"`
- [ ] Data that arrives as several CSV files (for example `/work/rows/page_NNN.csv` from pdf-tools): `analyze.py` loads them all with `sorted(glob.glob('/work/rows/page_*.csv'))` and prints the row count per file. Never paste rows into the script source.
- [ ] Write ONE script, `/work/analyze.py`, that loads the data, cleans it, computes every number the answer needs, writes the result table to `/work/result.csv`, and prints a compact summary of about 40 lines at most. Old tool output is cleared from context as the chat grows, so the files are what lasts.
- [ ] Run it with `python3 /work/analyze.py`. On an error, fix and re-run the same script rather than writing new ones.
- [ ] For an Excel file, build the workbook with openpyxl inside `analyze.py`:
  - data rows (transactions, marks, readings) as plain values, copied from the source;
  - every total, subtotal, running balance and difference as a live formula over those cells, e.g. `=SUM(C2:C41)`, `=E2+C3-D3`, `=B44-B45`, so the sheet recalculates when an input changes;
  - every hardcoded input or assumption in its own labelled cell, with a note next to it saying what it is and where it came from (file and page or row), e.g. `Opening balance | 12500 | statement p.1`;
  - when editing the user's workbook, keep its layout and conventions and write only to the input cells it already has.
  For a plain table with nothing computed, `python3 /work/.skills/xlsx-analysis/scripts/csv2xlsx.py /work/result.csv /work/result.xlsx` is enough.
- [ ] Recalculate and check: `python3 /work/.skills/xlsx-analysis/scripts/recalc.py /work/result.xlsx` (see Verify).
- [ ] Report the totals with units and the number of rows used.
- [ ] The commands here are the scripts' full usage: run them, do not read their source.

## Gotchas
- Every number in the answer comes from the script's output, not from mental arithmetic or from the 20-row preview, which is only a sample.
- Never print thousands of rows. Write them to a file such as `/work/tmp.csv` and print a few rows or aggregates.
- openpyxl writes formulas without values. Until `recalc.py` has run, those cells read as empty in `xlsx_dump.py`, in openpyxl's `data_only=True` load, and in any viewer that does not recalculate. Run `recalc.py` last, after every edit; if you change the file again, run it again.
- Formulas and values need two loads: `load_workbook(f)` gives formulas, `load_workbook(f, data_only=True)` gives the last saved values. Never save a workbook loaded with `data_only=True`: every formula in it is replaced by its value. For `.xlsm` files, load with `keep_vba=True` or the macros are lost.
- A merged range keeps its value in the top-left cell only; the other cells read as empty. Fill them in Python when you need the value on every row.
- Use functions LibreOffice and Excel 2007 both evaluate (SUM, SUMIF, SUMIFS, COUNTIF, AVERAGE, IF, IFERROR, ROUND, VLOOKUP, INDEX, MATCH). Avoid dynamic-array functions (XLOOKUP, FILTER, UNIQUE, SORT, SEQUENCE, LET): filter and sort in Python and write the rows. Guard divisions, e.g. `=IF(C10=0,0,B10/C10)`.
- `recalc.py` exits 0 whenever it recalculated, even with formula errors; only the `error` case exits 1. Read `status` and `total_errors`, not the exit code.
- A clean recalculation proves the formulas evaluate, not that they are right: a wrong range sums without error.
- `recalc.py` refuses a workbook with external links (`xl/externalLinks/`), because their values cannot be refreshed here; `--force` recalculates anyway with the stale linked values. It rewrites the file through LibreOffice, so column widths and styles may shift slightly. A large workbook may need `--timeout 120` (default 30 s).
- Without openpyxl, `xlsx_dump.py` names sheets by file (`xl/worksheets/sheet1.xml`), ignores `--sheet`, skips empty cells so later values move left, and shows dates as serial numbers. Treat its output as a rough preview only.
- `csv2xlsx.py` writes one sheet with no formatting or column widths. A cell becomes a number only if it is a plain number without leading zeros and with at most 15 digits, so IDs such as `007`, PIN codes, `+91...` phone numbers and long account numbers stay text. `1,200`, `12%` and `₹50` stay text too; clean them in Python if they must be numbers. A cell starting with `=` becomes a formula (with openpyxl), which `recalc.py` then evaluates.
- CSV files exported from Excel often start with a byte-order mark; read them with `encoding='utf-8-sig'`, or the first header becomes `﻿name`.

## Verify
1. Have `analyze.py` print one cross-check, e.g. rows read = rows used + rows dropped, and the sum of group totals = the overall total. A pass is both sides equal.
2. For an .xlsx, run `python3 /work/.skills/xlsx-analysis/scripts/recalc.py /work/result.xlsx`. It prints JSON: `status` (`success` or `errors_found`), `total_formulas`, `total_errors` and `error_summary` (per error type such as `#DIV/0!` or `#REF!`: `count`, up to 100 `locations` like `Sheet1!C12`, and `truncated`, the locations not listed). A pass is `"status": "success"`, `total_errors` 0, and `total_formulas` equal to the number of formulas you wrote (not 0 when the sheet has totals). An `error` key means nothing was recalculated: read its message.
3. On `errors_found`, look at the listed cells (`xlsx_dump.py --formulas`), fix the formulas in `analyze.py`, rebuild the workbook and run `recalc.py` again.
4. Spot-check 2-3 formulas: `xlsx_dump.py /work/result.xlsx --rows 60` shows the recalculated values; a pass is each checked total equal to the number `analyze.py` printed. `xlsx_dump.py /work/result.xlsx --formulas --rows 60` must show those totals as formulas, not typed numbers.
5. If a check fails, fix `analyze.py`, re-run everything from it, and re-check. Stop after 2 fix rounds and tell the user what does not reconcile.
