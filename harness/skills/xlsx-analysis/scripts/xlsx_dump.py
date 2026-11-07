#!/usr/bin/env python3
"""usage: xlsx_dump.py BOOK.xlsx [--sheet NAME] [--rows N] [--formulas]
Default: cached values (what the cells last showed). --formulas: a second, separate load that shows each formula
cell's formula (=SUM(B2:B9)) instead of its value."""
import sys, zipfile, re, csv, io
from xml.etree import ElementTree as ET
NS='{http://schemas.openxmlformats.org/spreadsheetml/2006/main}'
def dump(path, sheet=None, rows=20, formulas=False):
    try:
        import openpyxl
        wb = openpyxl.load_workbook(path, read_only=True, data_only=not formulas)
        kind = 'formulas' if formulas else 'values'
        for ws in wb.worksheets:
            if sheet and ws.title != sheet: continue
            print(f'== sheet {ws.title} ({ws.max_row}x{ws.max_column}) {kind}')
            w = csv.writer(sys.stdout)
            for i, r in enumerate(ws.iter_rows(values_only=True)):
                if i >= rows:          # read_only workbooks may not know max_row (None)
                    print(f'... ({ws.max_row - rows} more rows)' if isinstance(ws.max_row, int) else '... (more rows)'); break
                w.writerow(['' if v is None else (getattr(v, 'text', None) or v) for v in r])
        return
    except ImportError:
        pass
    with zipfile.ZipFile(path) as z:
        shared=[]
        if 'xl/sharedStrings.xml' in z.namelist():
            for si in ET.fromstring(z.read('xl/sharedStrings.xml')).findall(NS+'si'):
                shared.append(''.join(t.text or '' for t in si.iter(NS+'t')))
        for n in sorted(x for x in z.namelist() if re.match(r'xl/worksheets/sheet\d+\.xml', x)):
            print('== sheet', n)
            root=ET.fromstring(z.read(n)); w=csv.writer(sys.stdout); cnt=0
            for row in root.iter(NS+'row'):
                vals=[]
                for c in row:
                    v=c.find(NS+'v'); t=c.find(NS+'is'); f=c.find(NS+'f')
                    if formulas and f is not None and f.text:
                        vals.append('='+f.text); continue
                    if v is None and t is None: continue
                    val=(v.text if v is not None else ''.join(x.text or '' for x in t.iter(NS+'t')))
                    if c.get('t')=='s' and val.isdigit() and int(val)<len(shared): val=shared[int(val)]
                    vals.append(val)
                w.writerow(vals); cnt+=1
                if cnt>=rows: print('... (more rows)'); break
if __name__=='__main__':
    a=sys.argv[1:]; sheet=None; rows=20
    if '--sheet' in a: i=a.index('--sheet'); sheet=a[i+1]; del a[i:i+2]
    if '--rows' in a: i=a.index('--rows'); rows=int(a[i+1]); del a[i:i+2]
    files=[x for x in a if not x.startswith('--')]
    if not files: sys.exit(__doc__)
    dump(files[0], sheet, rows, '--formulas' in a)
