#!/usr/bin/env python3
import sys, csv, zipfile, html, re
# A cell becomes a number only if it reads back the same: no leading zeros ("007", PIN and account codes),
# no "+" (phone numbers), at most 15 digits (Excel keeps 15 significant digits). Everything else stays text.
NUM = re.compile(r'-?(0|[1-9][0-9]*)(\.[0-9]+)?')
def number(c):
    s = c.strip()
    if not NUM.fullmatch(s) or len(s.replace('-', '').replace('.', '')) > 15:
        return None
    return float(s) if '.' in s else int(s)
def conv(src, dst):
    rows=list(csv.reader(open(src, encoding='utf-8-sig')))
    try:
        if __import__('os').environ.get('ARCNAVE_STDLIB_ONLY'): raise ImportError
        import openpyxl
        wb=openpyxl.Workbook(); ws=wb.active
        for r in rows:
            ws.append([c if number(c) is None else number(c) for c in r])
        wb.save(dst); print('wrote', dst, f'({len(rows)} rows, openpyxl)'); return
    except ImportError: pass
    def cell(ref, v):
        if number(v) is not None:
            return f'<c r="{ref}"><v>{v.strip()}</v></c>'
        return f'<c r="{ref}" t="inlineStr"><is><t xml:space="preserve">{html.escape(v)}</t></is></c>'
    def col(i):
        s=''; i+=1
        while i: i,r=divmod(i-1,26); s=chr(65+r)+s
        return s
    sheet='<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>'
    for ri,r in enumerate(rows,1):
        sheet+=f'<row r="{ri}">'+''.join(cell(f'{col(ci)}{ri}',v) for ci,v in enumerate(r))+'</row>'
    sheet+='</sheetData></worksheet>'
    wb='<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>'
    wbr='<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>'
    ct='<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>'
    rels='<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>'
    with zipfile.ZipFile(dst,'w',zipfile.ZIP_DEFLATED) as z:
        z.writestr('[Content_Types].xml',ct); z.writestr('_rels/.rels',rels); z.writestr('xl/workbook.xml',wb); z.writestr('xl/_rels/workbook.xml.rels',wbr); z.writestr('xl/worksheets/sheet1.xml',sheet)
    print('wrote', dst, f'({len(rows)} rows, stdlib)')
if __name__=='__main__': conv(sys.argv[1], sys.argv[2])
