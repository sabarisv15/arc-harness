#!/usr/bin/env python3
import sys, shutil, subprocess, re, html, zlib
src, dst = sys.argv[1], sys.argv[2]
# ARCNAVE-UI: a print-ready copy of the HTML. Agents write <img src="/work/x.png">: wkhtmltopdf rejects a bare path
# ("ProtocolUnknownError", exit 1, so the chain fell to LibreOffice: blank first page, chart cut off, squeezed
# tables). The copy uses file:// URLs and a print stylesheet (page-wide body, images and tables fit the page).
PRINT_CSS = """<style>
html, body { max-width: none !important; width: auto !important; margin: 0 !important; padding: 0 !important; }
img, svg { max-width: 100% !important; height: auto !important; page-break-inside: avoid; }
table { width: 100% !important; page-break-inside: auto; }
tr, img, pre, .formula { page-break-inside: avoid; }
h1, h2, h3 { page-break-after: avoid; }
</style>"""
Q = "[\"']"
def print_copy(path):
    import os, tempfile
    t = open(path, encoding='utf-8', errors='replace').read()
    base = os.path.dirname(os.path.abspath(path))
    def fix(m):
        url = m.group(3)
        if re.match(r'(https?|file|data):', url):
            return m.group(0)
        full = url if url.startswith('/') else os.path.join(base, url)
        return m.group(1) + '=' + m.group(2) + 'file://' + full + m.group(2)
    t = re.sub(r'(src)=(' + Q + r')(.*?)\2', fix, t)
    if re.search(r'</head>', t, re.I):
        t = re.sub(r'</head>', lambda m: PRINT_CSS + m.group(0), t, count=1, flags=re.I)
    else:
        t = PRINT_CSS + t
    fd, out = tempfile.mkstemp(suffix='.html', dir=base, prefix='.print-')
    os.close(fd)
    open(out, 'w', encoding='utf-8').write(t)
    return out
def try_cmd(cmd):
    try:
        r=subprocess.run(cmd, capture_output=True, text=True, timeout=180); return r.returncode==0
    except Exception: return False
if not __import__('os').environ.get('ARCNAVE_STDLIB_ONLY'):
  try:
    from weasyprint import HTML
    HTML(filename=src).write_pdf(dst); print('wrote', dst, '(weasyprint)'); sys.exit(0)
  except Exception: pass
# wkhtmltopdf's QtWebKit breaks Tamil shaping (text extracts as "வண க"); LibreOffice shapes it correctly
tamil = bool(re.search('[஀-௿]', open(src, encoding='utf-8', errors='replace').read()))
if not __import__('os').environ.get('ARCNAVE_STDLIB_ONLY') and not tamil and shutil.which('wkhtmltopdf'):
    pc = print_copy(src)
    try:
        ok = try_cmd(['wkhtmltopdf', '-q', '--enable-local-file-access', '--encoding', 'utf-8', '-s', 'A4',
                      '-T', '16mm', '-B', '16mm', '-L', '15mm', '-R', '15mm', pc, dst])
    finally:
        __import__('os').remove(pc)
    if ok and __import__('os').path.exists(dst) and __import__('os').path.getsize(dst) > 0:
        print('wrote', dst, '(wkhtmltopdf)'); sys.exit(0)
# ARCNAVE-DESKTOP: on Windows soffice.exe comes from LIBREOFFICE_PROGRAM (its folder is not on PATH) and the profile
# goes to the Windows temp folder (there is no /tmp)
_lo_prog = __import__('os').environ.get('LIBREOFFICE_PROGRAM') or ''
_lo_exe = __import__('os').path.join(_lo_prog, 'soffice.exe') if _lo_prog else ''
# one profile per run (tempfile.mkdtemp): parallel subagents collided on LibreOffice's profile lock (audit 2026-11-07 F29)
_lo_profile = __import__('pathlib').Path(__import__('tempfile').mkdtemp(prefix='arcnave-lo-')).as_uri()
for lo in [x for x in (shutil.which('libreoffice'), shutil.which('soffice'),
                       _lo_exe if _lo_exe and __import__('os').path.isfile(_lo_exe) else None) if x][:1]:
    # the default profile under HOME=/work crashes inside bwrap ("Unspecified Application Error"); keep it in /tmp
    import pathlib
    outdir = pathlib.Path(dst).parent
    if not __import__('os').environ.get('ARCNAVE_STDLIB_ONLY') and try_cmd([lo,'-env:UserInstallation='+_lo_profile,'--headless','--convert-to','pdf','--outdir',str(outdir),src]):
        # LibreOffice writes <outdir>/<src stem>.pdf; the old code looked in src's folder and reported a file that was not there
        p = outdir / (pathlib.Path(src).stem + '.pdf')
        if p.exists() and str(p) != dst: p.replace(dst)
        if pathlib.Path(dst).exists() and pathlib.Path(dst).stat().st_size > 0:
            print('wrote', dst, '(libreoffice)'); sys.exit(0)
        print('libreoffice ran but wrote no PDF; falling back', file=sys.stderr)
# stdlib fallback: text-only PDF (Latin glyphs via Helvetica)
text=re.sub(r'<(script|style)[^>]*>.*?</\1>', '', open(src,encoding='utf-8').read(), flags=re.S)
text=re.sub(r'</(p|h\d|li|tr|div)>', '\n', text); text=re.sub(r'<br\s*/?>', '\n', text); text=re.sub(r'<[^>]+>', '', text)
text=html.unescape(text)
lines=[l.rstrip() for l in text.splitlines()]
pages=[lines[i:i+55] for i in range(0,max(1,len(lines)),55)]
objs=[]
def add(o): objs.append(o); return len(objs)
font=add('<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>')
page_ids=[]
for pg in pages:
    y=800; parts=['BT','/F1 11 Tf']
    for l in pg:
        safe=l.encode('cp1252','replace').decode('cp1252').replace('\\','\\\\').replace('(','\\(').replace(')','\\)')
        parts.append(f'1 0 0 1 40 {y} Tm ({safe}) Tj'); y-=14
    parts.append('ET'); stream='\n'.join(parts).encode('cp1252','replace')
    c=add(f'<< /Length {len(stream)} >>\nstream\n'+stream.decode('cp1252')+'\nendstream')
    page_ids.append(add(f'<< /Type /Page /Parent PAGES /MediaBox [0 0 595 842] /Contents {c} 0 R /Resources << /Font << /F1 {font} 0 R >> >> >>'))
pages_obj=add('<< /Type /Pages /Kids ['+' '.join(f'{p} 0 R' for p in page_ids)+f'] /Count {len(page_ids)} >>')
cat=add(f'<< /Type /Catalog /Pages {pages_obj} 0 R >>')
out=b'%PDF-1.4\n'; offs=[]
for i,o in enumerate(objs,1):
    o=o.replace('PAGES', f'{pages_obj} 0 R'); offs.append(len(out)); out+=f'{i} 0 obj\n{o}\nendobj\n'.encode('cp1252','replace')
xref=len(out); out+=f'xref\n0 {len(objs)+1}\n0000000000 65535 f \n'.encode()+b''.join(f'{o:010d} 00000 n \n'.encode() for o in offs)
out+=f'trailer\n<< /Size {len(objs)+1} /Root {cat} 0 R >>\nstartxref\n{xref}\n%%EOF\n'.encode()
open(dst,'wb').write(out); print('wrote', dst, f'({len(pages)} pages, stdlib text fallback — Latin only; install weasyprint for full HTML/Tamil)')
