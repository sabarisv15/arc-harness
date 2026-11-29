---
name: xlsx
description: "Use this skill any time a spreadsheet file is the primary input or output. This means any task where the user wants to: open, read, edit, or fix an existing .xlsx, .xlsm, .xltx, .csv, or .tsv file (e.g., adding columns, computing formulas, formatting, charting, cleaning messy data); create a new spreadsheet from scratch or from other data sources; or convert between tabular file formats. Trigger especially when the user references a spreadsheet file by name or path — even casually (like \"the xlsx in my downloads\") — and wants something done to it or produced from it. Also trigger for cleaning or restructuring messy tabular data files (malformed rows, misplaced headers, junk data) into proper spreadsheets. The deliverable must be a spreadsheet file. Do NOT trigger when the primary deliverable is a Word document, HTML report, standalone Python script, database pipeline, or Google Sheets API integration, even if tabular data is involved."
license: Complete terms in LICENSE.txt
---

# XLSX creation, editing, and analysis

| Task | Approach |
|---|---|
| **Create** or **edit** with formulas/formatting | `openpyxl` — see gotchas below |
| **Bulk data** in or out | `pandas` (`read_excel`, `to_excel`) |
| **Quick look** at a sheet | `markitdown file.xlsx` — `## SheetName` per sheet; reads `.xlsm` too. No cell coordinates, so don't plan edits from it |
| **Read** a model (formulas *and* values) | two `load_workbook` passes — see gotchas |

> `openpyxl`, `pandas`, and `markitdown` are preinstalled — do not run `pip install` first; write the script and import directly. Only if an import fails (or the `markitdown` command is missing): `pip install` the missing package.

> Script paths below are relative to this skill's directory.

## Requirements for every output

- **Professional font** (Arial, Times New Roman) throughout, unless the user says otherwise.
- **Zero formula errors.** Do not hand over a file while `recalc.py` reports `errors_found`; the only allowed exception is described under `not_computed` below. If you think an error predates you, prove it: load the *original* with `data_only=True` and look at that cell. An error you introduced looks exactly like one you inherited.
- **Use formulas, never hardcoded results.** Write `sheet['B10'] = '=SUM(B2:B9)'`, not the Python-computed total. The sheet must recalculate when its inputs change.
- **Follow the user's spec literally.** Exact tab names, exact column headers, and the formula they spelled out. A redesign that computes something else fails, however elegant.
- **Document every assumption and hardcoded number** where the reader will see it — a cell comment, or an adjacent cell at a table's end. Cite a real source when one exists (`Source: Company 10-K, FY2024, Page 45, Revenue Note, [SEC EDGAR URL]`); when the number came from the user, say so plainly.
- **A workbook *you create* for someone to fill in** needs a short legend naming which cells to edit, and one example row of realistic values showing the expected format. Never add such a row to a file you were asked to edit.
- **Editing an existing file: match its conventions exactly.** They override every guideline here. Find its designated input cells first — a distinct font color, fill, or shading marks them — write only there, and leave every existing formula untouched.

## Recalculate (mandatory whenever the file contains formulas)

openpyxl writes formulas as strings with **no cached values**. Until you recalculate, every
formula cell reads back as `None` to anything reading cached values — `pandas`,
`load_workbook(data_only=True)`, and most previewers.

```bash
python scripts/recalc.py output.xlsx [timeout_seconds]   # default 30
```

**Run it inside the WSL sandbox (Ubuntu, where LibreOffice is installed).** From Git Bash with
Windows Python it cannot start LibreOffice (Windows Python has no AF_UNIX sockets, which the
`scripts/office/soffice.py` helper needs), so nothing gets recalculated. Outside the sandbox, tell
the user the workbook was not recalculated and do not report computed values.

LibreOffice recalculates **a temporary copy** of the workbook; only the values it computed are then
written into the formula cells of your file. LibreOffice never saves over your file, so the rest of
the workbook stays as it was. You get JSON:
`status` (`success` | `errors_found`), `total_formulas`, `total_errors`, and an
`error_summary` naming up to 100 cells per error type (`locations_truncated` says how many it
withheld — trust `total_errors`, not the length of the list). Fix what it names and run it
again. **JSON with an `error` key instead of a `status` means nothing was recalculated**, and
only that case exits non-zero — `errors_found` exits 0, so never treat a clean exit as a clean
workbook.

**A green recalc proves your formulas *evaluate*, not that they are *right*.** An off-by-one
range or a reference to the wrong row yields a clean, error-free file with wrong numbers.
Write 2–3 formulas first and check they pull the values you expect, before building out a grid.

**Check `not_computed` even when `status` is `success`.** It names formulas LibreOffice could
not evaluate, for one of two reasons: a function this LibreOffice lacks (`_xlfn.XLOOKUP`,
`_xlfn.LET` …), or a reference into another workbook (`='[1]Returns Analysis'!$B$2`, where `[1]`
points to a separate file on disk, not a sheet). Such a cell keeps whatever cached value it
already had, and after an openpyxl save that is nothing until someone opens the file in Excel.
If you need those numbers now, read them from the original with `data_only=True`, and leave the
formulas in place.
- A correct formula that depends on a listed cell, directly or through other cells, also shows
  `#NAME?`. Do not rewrite it; tell the user why it shows the error.
- A cell that tests a listed one (for example `IFERROR(B1,0)`) gets LibreOffice's fallback result,
  and a kept cached value may be out of date. Say both to the user.
- If you edit sheet XML by hand, delete the cached `<v>` of every formula you changed. Otherwise a
  broken formula keeps its old value and appears only in `not_computed`, not as an error.

## Choosing formulas that survive verification

LibreOffice implements fewer functions than Excel. A formula it cannot evaluate gets no value
(it is listed under `not_computed`) until the file is opened in Excel.

- **Prefer Excel-2007-era functions** — `SUMIFS`, `INDEX`, `MATCH`, `IFERROR`, `SUMPRODUCT` — which need no prefix.
- **Six post-2007 functions work, but only with an `_xlfn.` prefix**, because openpyxl writes your formula into the XML verbatim and Excel stores post-2007 names prefixed (its UI hides the prefix): `_xlfn.TEXTJOIN`, `_xlfn.CONCAT`, `_xlfn.IFS`, `_xlfn.SWITCH`, `_xlfn.MAXIFS`, `_xlfn.MINIFS`. Written bare, each yields `#NAME?`.
- **Never use `XLOOKUP`, `XMATCH`, `SORT`, `FILTER`, `UNIQUE`, or `SEQUENCE`.** The sandbox's LibreOffice cannot evaluate them, and even a build that can fills only the top-left cell of the result, because an openpyxl-written file carries no spill metadata. Use `INDEX`/`MATCH` for lookups, and sort, filter, and de-duplicate in Python before writing the cells.
- `recalc.py` reports a missing `)` as `unbalanced brackets`. It does not catch too few arguments (`=ROUND(A1)`): LibreOffice still returns a value, and Excel may later ask to repair the file.

## openpyxl gotchas

- **Reading a model takes two loads.** `data_only=True` yields cached values with the formulas gone; the default yields formula strings with no values. One pass cannot give you both.
- **`data_only=True` is destructive if you save.** That workbook has no formulas left, so saving replaces every one with a literal — permanently.
- **`data_only=True` on a file openpyxl just wrote returns `None` everywhere** — run `recalc.py` first. (A formula whose result is `""` also reads back as `None`.)
- **Merged cells: write the top-left anchor only.** Every other cell in the range is a `MergedCell` whose `.value` is read-only.
- **`.xlsm` loses its macros unless you pass `keep_vba=True`** to `load_workbook`.
- **A sheet name containing a space must be quoted** in a cross-sheet reference: `='Assumptions Inputs'!$B$5`. Unquoted, it evaluates to `#VALUE!`.
- **Saving a user's workbook with openpyxl drops its text boxes, shapes and slicers.** Before you save, search the files under `xl/drawings/` for `<xdr:sp ` (with the trailing space) and check whether an `xl/slicers/` folder exists. If either is there, warn the user before saving, or make the change in the sheet XML directly.
- **openpyxl does not repair a malformed workbook.** An unclosed quote in a number format (`'0.00 "USD'`), a defined name that starts with `=`, or blank or repeated table headers are saved exactly as they are, and Excel may then ask to repair the file.
- **Mixed formatting inside one cell (part bold, part italic) is lost** unless you load with `load_workbook(rich_text=True)`. The cell's `.value` is then a `CellRichText` object, not a `str`.
- **Give every new formula cell its own `number_format`** to suit its result (date, percentage, currency). openpyxl does not guess one, so a date shows as `45337` and 30% as `0.3`.
- **Chart settings for every new chart:** `chart.roundedCorners = False`; `.overlay = False` on the legend and on every title you set (`chart.legend`, `chart.title`, `chart.x_axis.title` …); and for a chart with axes (anything but pie or doughnut) `chart.x_axis.delete = False` and `chart.y_axis.delete = False`. Without them Excel may draw the title or legend over the plot, round the frame, or show no axes.
- **A chart with a `DateAxis` also needs `chart.y_axis.crossAx = 500`**; without it Excel may ask to repair the file.

## Financial models

Unless the user says otherwise, or the existing file already does something else.

**Color:** blue text (`0,0,255`) for hardcoded inputs and scenario levers · black for formulas ·
green (`0,128,0`) for links to another sheet · red (`255,0,0`) for links to another file ·
yellow fill (`255,255,0`) for key assumptions and cells the user should fill in.

**Numbers:** currency `$#,##0`, with the unit named in the header (`Revenue ($mm)`) · zeros
render as `-`, including in percentages (`$#,##0;($#,##0);-`) · negatives in parentheses ·
percentages `0.0%`, **stored as fractions** (`0.15` renders `15.0%`; storing `15` renders
`1500.0%`) · valuation multiples `0.0x` · years as text (`"2024"`, never `2,024`).

**Structure:** every assumption in its own labeled cell, referenced by the formulas that use it
(`=B5*(1+$B$6)`, never `=B5*1.05`) · formulas consistent across every projection period, since a
lone edited cell mid-row is the commonest silent error · guard denominators that can be zero.

## Dependencies

`openpyxl`, `pandas`, `markitdown` (pip, preinstalled — install only if an import fails or the command is missing) · LibreOffice (`soffice`, set up by `scripts/office/soffice.py`; works in the WSL sandbox only, see Recalculate). Before LibreOffice renders a file to PDF or images, the helper cuts the file's links to local or network files in a temporary copy, so outside files are not pulled in.
