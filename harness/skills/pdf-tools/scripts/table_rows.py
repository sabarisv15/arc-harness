#!/usr/bin/env python3
"""Write the ruled tables of PDF pages to one CSV per page with pdfplumber (Anthropic pdf skill: extract_tables per page).

    python3 table_rows.py /work/f.pdf 241 255 -o /work/rows     # rows/page_241.csv ... rows/page_255.csv
    python3 table_rows.py /work/f.pdf 3 3                        # one page, to check the result first

Each CSV row is: table,row,c1,c2,... in the order printed on the page. A cell keeps pdfplumber's text, so stacked
words ("Absent" above "RA") stay on two lines inside one quoted cell (--join "/" puts them on one line). Empty cells
stay empty: a record that spans several rows has empty first cells on its continuation rows, so fill them down in your
loader, also across a page break.
Prints one line per page: tables found, rows, and the widest row. Exit 2 when pdfplumber is not installed (use the
bbox route in SKILL.md then); a page with no ruled table prints "no table" (try the -layout or bbox route).
"""
import argparse
import csv
import sys
from pathlib import Path


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("pdf")
    ap.add_argument("first", type=int, help="first page, 1-based")
    ap.add_argument("last", type=int, help="last page, 1-based (inclusive)")
    ap.add_argument("-o", "--out", default="/work/rows", help="folder for page_NNN.csv (default /work/rows)")
    ap.add_argument("--join", default="\n", help="separator for words stacked in one cell (default: keep the line break)")
    a = ap.parse_args(argv)
    try:
        import pdfplumber
    except ImportError:
        print("pdfplumber is not installed here; use the bbox route (pdftotext -bbox-layout + bbox_rows.py)")
        return 2
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    with pdfplumber.open(a.pdf) as doc:
        n = len(doc.pages)
        if not 1 <= a.first <= a.last <= n:
            print(f"page range {a.first}-{a.last} is outside 1-{n}")
            return 1
        for p in range(a.first, a.last + 1):
            tables = doc.pages[p - 1].extract_tables()
            if not tables:
                print(f"page {p}: no table")
                continue
            rows, width = 0, 0
            with open(out / f"page_{p:03d}.csv", "w", newline="", encoding="utf-8") as f:
                w = csv.writer(f)
                for t, table in enumerate(tables, 1):
                    for r, row in enumerate(table, 1):
                        cells = [(c or "").replace("\n", a.join).strip() for c in row]
                        w.writerow([t, r] + cells)
                        rows += 1
                        width = max(width, len(cells))
            print(f"page {p}: {len(tables)} table(s), {rows} rows, up to {width} cells -> {out / f'page_{p:03d}.csv'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
