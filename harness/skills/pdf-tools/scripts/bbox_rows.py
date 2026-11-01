#!/usr/bin/env python3
"""Turn `pdftotext -bbox-layout` output (poppler, one or more pages) into rows of cells with x/y coordinates.

    pdftotext -bbox-layout -f 3 -l 3 /work/f.pdf /work/p3.html
    python3 bbox_rows.py /work/p3.html                      # one visual line per row: y, then [x0-x1] text cells
    python3 bbox_rows.py /work/p3.html --csv -o cells.csv   # one cell per CSV row: page,line,y,x0,x1,text
    python3 bbox_rows.py /work/p3.html --bounds 80,210,330  # grid CSV: a cell goes to the column its centre falls in

Words with the same vertical position form a line; words on a line closer than --gap points (default 5) join into one
cell, so "Opening Balance" stays one cell and a column gap starts a new one. x and y are PDF points from the top left.
Column boundaries come from the header row: print the header line's cells, then pass the x positions between its
columns as --bounds (numbers right-aligned under a header sit left of its right edge, so use centres or the gaps
between header cells, not the header's x0). Standard library only; generic, no document-specific columns.
"""
import argparse
import csv
import sys
from html.parser import HTMLParser


class _Words(HTMLParser):
    """Collects (page, x0, y0, x1, y1, text) for every <word> in the file."""

    def __init__(self):
        super().__init__()
        self.words = []
        self.page = 0
        self._attrs = None
        self._buf = []

    def handle_starttag(self, tag, attrs):
        if tag == "page":
            self.page += 1
        elif tag == "word":
            self._attrs = {k.lower(): v for k, v in attrs}      # html.parser lower-cases attribute names
            self._buf = []

    def handle_data(self, data):
        if self._attrs is not None:
            self._buf.append(data)

    def handle_endtag(self, tag):
        if tag == "word" and self._attrs is not None:
            try:
                a = self._attrs
                self.words.append((self.page or 1, float(a["xmin"]), float(a["ymin"]), float(a["xmax"]),
                                   float(a["ymax"]), "".join(self._buf).strip()))
            except (KeyError, ValueError):
                pass
            self._attrs = None


def parse_words(text):
    p = _Words()
    p.feed(text)
    p.close()
    return [w for w in p.words if w[5]]


def rows(text, y_tol=3.0, gap=5.0, first_page=1):
    """-> list of (page, line_no, y, [(x0, x1, text), ...]); lines in reading order, cells left to right."""
    out = []
    allw = parse_words(text)
    for pg in sorted({w[0] for w in allw}):
        ws = sorted((w for w in allw if w[0] == pg), key=lambda w: (w[2] + w[4]) / 2)
        lines, cur, cur_y = [], [], None
        for w in ws:
            yc = (w[2] + w[4]) / 2
            if cur and abs(yc - cur_y) > y_tol:
                lines.append(cur)
                cur = []
            cur.append(w)
            cur_y = sum((x[2] + x[4]) / 2 for x in cur) / len(cur)
        if cur:
            lines.append(cur)
        for n, line in enumerate(lines, 1):
            line.sort(key=lambda w: w[1])
            cells = []
            for _, x0, _, x1, _, t in line:
                if cells and x0 - cells[-1][1] < gap:
                    cells[-1] = (cells[-1][0], max(cells[-1][1], x1), cells[-1][2] + " " + t)
                else:
                    cells.append((x0, x1, t))
            y = sum((w[2] + w[4]) / 2 for w in line) / len(line)
            out.append((pg + first_page - 1, n, round(y, 1), [(round(a, 1), round(b, 1), t) for a, b, t in cells]))
    return out


def column_of(cell, bounds):
    """Index of the column whose x range holds the cell's centre; bounds are the x positions between columns."""
    c = (cell[0] + cell[1]) / 2
    return sum(1 for b in bounds if c >= b)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("html", help="file written by pdftotext -bbox-layout")
    ap.add_argument("--csv", action="store_true", help="one cell per CSV row: page,line,y,x0,x1,text")
    ap.add_argument("--bounds", help="comma-separated x positions between columns: write one CSV row per line, page,line,y,col0,col1,...")
    ap.add_argument("--gap", type=float, default=5.0, help="words closer than this many points join into one cell (default 5)")
    ap.add_argument("--y-tol", type=float, default=3.0, help="words within this many points vertically are one line (default 3)")
    ap.add_argument("--first-page", type=int, default=1, help="number of the first page in the file (default 1)")
    ap.add_argument("-o", "--out", help="write here instead of stdout")
    a = ap.parse_args(argv)
    with open(a.html, encoding="utf-8", errors="replace") as f:
        rs = rows(f.read(), a.y_tol, a.gap, a.first_page)
    out = open(a.out, "w", encoding="utf-8", newline="") if a.out else sys.stdout
    try:
        if a.bounds:
            bounds = sorted(float(b) for b in a.bounds.split(","))
            w = csv.writer(out, lineterminator="\n")
            w.writerow(["page", "line", "y"] + [f"col{i}" for i in range(len(bounds) + 1)])
            for pg, n, y, cells in rs:
                cols = [""] * (len(bounds) + 1)
                for c in cells:
                    i = column_of(c, bounds)
                    cols[i] = (cols[i] + " " + c[2]).strip()
                w.writerow([pg, n, y] + cols)
        elif a.csv:
            w = csv.writer(out, lineterminator="\n")
            w.writerow(["page", "line", "y", "x0", "x1", "text"])
            for pg, n, y, cells in rs:
                for x0, x1, t in cells:
                    w.writerow([pg, n, y, x0, x1, t])
        else:
            for pg, n, y, cells in rs:
                out.write(f"p{pg} L{n} y={y}\t" + "\t".join(f"[{x0}-{x1}] {t}" for x0, x1, t in cells) + "\n")
    finally:
        if a.out:
            out.close()
    if a.out:
        print(f"{len(rs)} lines, {sum(len(r[3]) for r in rs)} cells written to {a.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
