#!/usr/bin/env python3
"""Minimal Markdown -> DOCX converter (uses python-docx when available, a stdlib writer otherwise).

usage: md2docx.py IN.md OUT.docx          build (exit 2 if an image could not be embedded)
       md2docx.py --check OUT.docx [IN.md]  exit 1 with the reasons when the document is broken
"""
import sys, re, zipfile, html, os

IMAGE = re.compile(r'\s*!\[([^\]]*)\]\(\s*<?([^)>]+?)>?\s*\)\s*')   # a whole line: ![alt](path)
SEP = re.compile(r':?-+:?')

def esc(t): return html.escape(t, quote=False)

# ARCNAVE-UI: inline Markdown in Word. Before this, **bold**, *italic* and `code` reached the .docx as literal
# asterisks and backticks, "---" became a paragraph of dashes, and "1." lists were plain text.
INLINE = re.compile(r'(\*\*[^*]+\*\*|__[^_]+__|(?<![\w*])\*[^*\s][^*]*\*(?!\w)|`[^`]+`)')
def inline(par, text):
    for part in INLINE.split(text):
        if not part:
            continue
        if part.startswith(('**', '__')) and len(part) > 4:
            par.add_run(part[2:-2]).bold = True
        elif part.startswith('`') and len(part) > 2:
            r = par.add_run(part[1:-1]); r.font.name = 'Consolas'
        elif part.startswith('*') and part.endswith('*') and len(part) > 2:
            par.add_run(part[1:-1]).italic = True
        else:
            par.add_run(part)
    return par
def plain(text):
    return re.sub(r'\*\*|__|`', '', text)

def para(text, style=None):
    ppr = f'<w:pPr><w:pStyle w:val="{style}"/></w:pPr>' if style else ''
    return f'<w:p>{ppr}<w:r><w:t xml:space="preserve">{esc(text)}</w:t></w:r></w:p>'

def table(rows):
    out = ['<w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/><w:tblW w:w="0" w:type="auto"/><w:tblBorders>'
           '<w:top w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/>'
           '<w:right w:val="single" w:sz="4"/><w:insideH w:val="single" w:sz="4"/><w:insideV w:val="single" w:sz="4"/></w:tblBorders></w:tblPr>']
    for i, r in enumerate(rows):
        trpr, rpr = ('<w:trPr><w:tblHeader/></w:trPr>', '<w:rPr><w:b/></w:rPr>') if i == 0 else ('', '')
        out.append(f'<w:tr>{trpr}' + ''.join(f'<w:tc><w:p><w:r>{rpr}<w:t xml:space="preserve">{esc(c)}</w:t></w:r></w:p></w:tc>' for c in r) + '</w:tr>')
    out.append('</w:tbl>')
    return ''.join(out)

def convert(md_path, out_path):
    lines = open(md_path, encoding='utf-8').read().splitlines()
    body = []; tbl = []; skipped = 0
    def flush_tbl():
        nonlocal tbl
        if tbl:
            body.append(table(tbl)); tbl = []
    for ln in lines:
        s = ln.rstrip()
        if s.startswith('|'):
            cells = [c.strip() for c in s.strip('|').split('|')]
            if all(re.fullmatch(r':?-+:?', c) for c in cells if c):
                continue
            tbl.append(cells); continue
        flush_tbl()
        if not s.strip():
            continue
        if IMAGE.fullmatch(s):
            print(f'image skipped {IMAGE.fullmatch(s).group(2)} (the stdlib writer cannot embed images)')
            skipped += 1
        if s.startswith('### '): body.append(para(s[4:], 'Heading3'))
        elif s.startswith('## '): body.append(para(s[3:], 'Heading2'))
        elif s.startswith('# '): body.append(para(s[2:], 'Title'))
        elif s.lstrip().startswith(('- ', '* ')): body.append(para('• ' + s.lstrip()[2:]))
        else: body.append(para(s))
    flush_tbl()
    doc = ('<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
           '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>'
           + ''.join(body) + '<w:sectPr/></w:body></w:document>')
    styles = ('<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
              '<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">'
              '<w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:rPr><w:b/><w:sz w:val="48"/></w:rPr></w:style>'
              '<w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:rPr><w:b/><w:sz w:val="32"/></w:rPr></w:style>'
              '<w:style w:type="paragraph" w:styleId="Heading3"><w:name w:val="heading 3"/><w:rPr><w:b/><w:sz w:val="26"/></w:rPr></w:style>'
              '<w:style w:type="table" w:styleId="TableGrid"><w:name w:val="Table Grid"/></w:style></w:styles>')
    ct = ('<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
          '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
          '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
          '<Default Extension="xml" ContentType="application/xml"/>'
          '<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>'
          '<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>')
    rels = ('<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
            '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
            '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>')
    drels = ('<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
             '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
             '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>')
    with zipfile.ZipFile(out_path, 'w', zipfile.ZIP_DEFLATED) as z:
        z.writestr('[Content_Types].xml', ct); z.writestr('_rels/.rels', rels)
        z.writestr('word/document.xml', doc); z.writestr('word/styles.xml', styles); z.writestr('word/_rels/document.xml.rels', drels)
    print(f'wrote {out_path} ({len(body)} blocks)')
    return skipped


def resolve(path, md_path):
    path = path.strip()
    return path if os.path.isabs(path) else os.path.join(os.path.dirname(os.path.abspath(md_path)), path)

def source_counts(md_path):
    """What the Markdown asks for: table blocks and whole-line images (with their resolved paths)."""
    tables = 0; images = []; in_tbl = False
    for s in open(md_path, encoding='utf-8').read().splitlines():
        if s.rstrip().startswith('|'):
            tables += 0 if in_tbl else 1; in_tbl = True; continue
        in_tbl = False
        m = IMAGE.fullmatch(s)
        if m: images.append(resolve(m.group(2), md_path))
    return tables, images

def with_docx(md_path, out_path):
    """python-docx route: real headings and lists, inline bold/italic/code, tables with a bold header row that
    repeats on every page, and whole-line images scaled to fit the page width."""
    if os.environ.get('ARCNAVE_STDLIB_ONLY'): raise ImportError
    from docx import Document
    from docx.oxml import OxmlElement
    from docx.oxml.ns import qn
    d = Document(); sec = d.sections[0]
    text_w = sec.page_width - sec.left_margin - sec.right_margin
    text_h = sec.page_height - sec.top_margin - sec.bottom_margin
    skipped = 0

    def add_table(rows):
        ncols = max(len(r) for r in rows)
        t = d.add_table(rows=len(rows), cols=ncols); t.style = 'Table Grid'
        col_w = int(text_w / ncols)
        for j in range(ncols):                      # Word needs the column width and every cell width
            t.columns[j].width = col_w
        for i, r in enumerate(rows):
            for j in range(ncols):
                cell = t.cell(i, j); cell.width = col_w
                inline(cell.paragraphs[0], r[j] if j < len(r) else '')
                if i == 0:
                    for run in cell.paragraphs[0].runs: run.bold = True
        trpr = t.rows[0]._tr.get_or_add_trPr()      # header row repeats at the top of each page
        h = OxmlElement('w:tblHeader'); h.set(qn('w:val'), 'true'); trpr.append(h)

    def add_image(alt, path):
        try:
            pic = d.add_picture(path)
        except Exception as e:                      # missing file, SVG, unreadable image
            print(f'image skipped {path}: {type(e).__name__} {e}'.rstrip())
            return False
        scale = min(1.0, text_w / pic.width, (text_h * 0.9) / pic.height)
        if scale < 1.0:
            pic.width, pic.height = int(pic.width * scale), int(pic.height * scale)
        if alt:
            pic._inline.docPr.set('descr', alt)
        return True

    tbl = []
    for s in open(md_path, encoding='utf-8').read().splitlines():
        if s.rstrip().startswith('|'):
            cells = [c.strip() for c in s.strip().strip('|').split('|')]
            if not all(SEP.fullmatch(c) for c in cells if c): tbl.append(cells)
            continue
        if tbl: add_table(tbl); tbl = []
        if not s.strip(): continue
        m = IMAGE.fullmatch(s)
        if m:
            if not add_image(m.group(1), resolve(m.group(2), md_path)):
                skipped += 1; d.add_paragraph(s.strip())   # left visible, so --check reports it
            continue
        if re.fullmatch(r'\s*(-{3,}|\*{3,}|_{3,})\s*', s): d.add_paragraph(); continue
        if s.startswith('### '): d.add_heading(plain(s[4:]), 3)
        elif s.startswith('## '): d.add_heading(plain(s[3:]), 2)
        elif s.startswith('# '): d.add_heading(plain(s[2:]), 0)
        elif s.lstrip().startswith(('- ', '* ')): inline(d.add_paragraph(style='List Bullet'), s.lstrip()[2:])
        elif re.match(r'\s*\d+[.)]\s', s): inline(d.add_paragraph(style='List Number'), re.sub(r'^\s*\d+[.)]\s+', '', s))
        else: inline(d.add_paragraph(), s)
    if tbl: add_table(tbl)
    d.save(out_path); print('wrote', out_path, '(python-docx)')
    return skipped

def check(path, md_path=None):
    """Exit 1 with reasons on a real fault; print counts and OK otherwise."""
    problems = []
    try:
        with zipfile.ZipFile(path) as z:
            x = z.read('word/document.xml').decode('utf-8')
    except Exception as e:
        print(f'{path}: FAIL: cannot open as .docx ({type(e).__name__}: {e})'); sys.exit(1)
    body = re.sub(r'<w:tbl[ >].*?</w:tbl>', '', x, flags=re.S)
    texts = [html.unescape(''.join(re.findall(r'<w:t(?:\s[^>]*)?>([^<]*)</w:t>', p)))
             for p in re.findall(r'<w:p[ >].*?</w:p>', body, flags=re.S)]
    paras = [t for t in texts if t.strip()]
    alltext = ' | '.join(html.unescape(''.join(re.findall(r'<w:t(?:\s[^>]*)?>([^<]*)</w:t>', p)))
                         for p in re.findall(r'<w:p[ >].*?</w:p>', x, flags=re.S))
    tables = len(re.findall(r'<w:tbl>|<w:tbl ', x))
    images = x.count('<w:drawing>')
    if not paras and not tables:
        problems.append('no paragraph with text')
    for mark in ('**', '!['):
        n = alltext.count(mark)
        if n:
            at = alltext.find(mark)
            problems.append(f'leftover {mark} markup x{n} near "{alltext[max(0, at - 20):at + 40]}"')
    if md_path:
        want_t, want_i = source_counts(md_path)
        if tables != want_t:
            problems.append(f'{tables} tables but the source has {want_t}')
        missing = [p for p in want_i if not os.path.isfile(p)]
        if missing:
            problems.append('missing image file(s): ' + ', '.join(missing))
        if images != len(want_i):
            problems.append(f'{images} images embedded but the source has {len(want_i)} image lines')
    head = f'{path}: {len(paras)} text paragraphs, {tables} tables, {images} images'
    if problems:
        print(f'{head} — FAIL: ' + '; '.join(problems)); sys.exit(1)
    print(f'{head} — OK')

if __name__ == '__main__':
    if len(sys.argv) < 3:
        sys.exit('usage: md2docx.py SOURCE.md OUT.docx   |   md2docx.py --check OUT.docx [SOURCE.md]')
    if sys.argv[1] == '--check':
        check(sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else None)
    else:
        try:
            skipped = with_docx(sys.argv[1], sys.argv[2])
        except ImportError:
            skipped = convert(sys.argv[1], sys.argv[2])
        if skipped:
            print(f'{skipped} image(s) not embedded; fix the path or convert the image to PNG/JPG, then run again')
            sys.exit(2)
