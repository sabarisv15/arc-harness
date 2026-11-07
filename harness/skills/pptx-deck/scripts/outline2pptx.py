#!/usr/bin/env python3
"""Outline (markdown-ish) -> PPTX. python-pptx if available, else minimal stdlib PPTX.
usage: outline2pptx.py IN.outline.md OUT.pptx"""
import sys, re, zipfile, html

IMAGE = re.compile(r'!\[[^\]]*\]\(\s*<?([^)>]+?)>?\s*\)')
NUMBERED = re.compile(r'\d+[.)]\s')
BOLD = re.compile(r'(\*\*[^*]+\*\*)')
NL = chr(10)

def parse(path):
    """Every non-empty line is kept: '# ' deck title, text before the first '## ' becomes the title slide's
    subtitle, and under a slide: '- '/'* '/'+ ' bullets (2 spaces of indent = one level), numbered lines, plain
    paragraphs, '>' speaker notes and ![](path) image lines. Paragraph kinds: bullet, numbered, text."""
    title=None; subtitle=[]; slides=[]; cur=None
    for ln in open(path, encoding='utf-8-sig'):
        s=ln.rstrip()
        if not s.strip(): continue
        if s.startswith('# ') and title is None and cur is None: title=s[2:].strip(); continue
        if s.startswith('## '): cur={'title': s[3:].strip(), 'paras': [], 'notes': [], 'images': []}; slides.append(cur); continue
        t=s.lstrip(); level=min((len(s)-len(t))//2, 4)
        if cur is None: subtitle.append(t.lstrip('#').strip()); continue
        m=IMAGE.fullmatch(t)
        if m: cur['images'].append(m.group(1)); continue
        if t.startswith('>'): cur['notes'].append(t[1:].strip()); continue
        if t.startswith(('- ','* ','+ ')): cur['paras'].append((level, 'bullet', t[2:].strip()))
        elif NUMBERED.match(t): cur['paras'].append((level, 'numbered', t))
        else: cur['paras'].append((0, 'text', t.lstrip('#').strip()))
    return title or 'Deck', subtitle, slides

def runs(p, text, size):
    """'**bold**' parts become bold runs."""
    from pptx.util import Pt
    for part in BOLD.split(text):
        if not part: continue
        r=p.add_run(); bold=part.startswith('**') and part.endswith('**') and len(part)>4
        r.text=part[2:-2] if bold else part; r.font.size=Pt(size)
        if bold: r.font.bold=True

def no_bullet(p):
    from pptx.oxml.ns import qn
    pPr=p._p.get_or_add_pPr()
    for old in pPr.findall(qn('a:buNone')): pPr.remove(old)
    pPr.set('indent', '0'); pPr.set('marL', str(p.level*457200))
    pPr.insert(0, pPr.makeelement(qn('a:buNone'), {}))

def place_images(s, paths, left, top, width, height):
    """Fit each image (aspect kept) into its share of the box, stacked top to bottom."""
    from pptx.util import Inches
    placed=0; gap=Inches(0.15); n=len(paths); cell_h=int((height-gap*(n-1))/n) if n else 0
    for k,img in enumerate(paths):
        try: pic=s.shapes.add_picture(img, left, top)
        except Exception as e: print('image skipped', img, e); continue
        scale=min(width/pic.width, cell_h/pic.height)
        pic.width, pic.height=int(pic.width*scale), int(pic.height*scale)
        pic.left=int(left+(width-pic.width)/2); pic.top=int(top+k*(cell_h+gap)+(cell_h-pic.height)/2)
        placed+=1
    return placed

def with_pptx(title, subtitle, slides, out):
    if __import__('os').environ.get('ARCNAVE_STDLIB_ONLY'): raise ImportError
    from pptx import Presentation
    from pptx.util import Inches
    prs=Presentation()
    s=prs.slides.add_slide(prs.slide_layouts[0]); s.shapes.title.text=title
    if subtitle: s.placeholders[1].text=NL.join(subtitle)
    else: s.placeholders[1]._element.getparent().remove(s.placeholders[1]._element)
    n_par=0; n_img=0
    for sl in slides:
        s=prs.slides.add_slide(prs.slide_layouts[1]); s.shapes.title.text=sl['title']
        body=s.placeholders[1]; tf=body.text_frame; tf.clear(); tf.word_wrap=True
        left, top, width, height = body.left, body.top, body.width, body.height
        if sl['images'] and sl['paras']:          # text on the left, pictures on the right: no overlap
            # setting one dimension on an inherited placeholder zeroes the others, so set all four
            body.left, body.top, body.width, body.height = left, top, int(width*0.5), height
            n_img+=place_images(s, sl['images'], left+int(width*0.53), top, int(width*0.47), height)
        elif sl['images']:
            body._element.getparent().remove(body._element)
            n_img+=place_images(s, sl['images'], left, top, width, height)
        for i,(level,kind,text) in enumerate(sl['paras']):
            p=tf.paragraphs[0] if i==0 else tf.add_paragraph(); p.level=level
            runs(p, text, 20 if level==0 else 18)
            if kind!='bullet': no_bullet(p)
            n_par+=1
        if sl['notes']: s.notes_slide.notes_text_frame.text=NL.join(sl['notes'])
    prs.save(out); print(f'wrote {out}: {len(slides)+1} slides, {n_par} text paragraphs, {n_img} images (python-pptx)')

def esc(t): return html.escape(t, quote=False)
def slide_xml(title, bullets):
    body=''.join(f'<a:p><a:r><a:rPr lang="en-US" sz="2000"/><a:t>{esc(b)}</a:t></a:r></a:p>' for b in bullets) or '<a:p><a:endParaRPr/></a:p>'
    return ('<?xml version="1.0" encoding="UTF-8" standalone="yes"?><p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>'
            f'<p:sp><p:nvSpPr><p:cNvPr id="2" name="Title"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="457200" y="274638"/><a:ext cx="8229600" cy="1143000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/><a:p><a:r><a:rPr lang="en-US" sz="3600" b="1"/><a:t>{esc(title)}</a:t></a:r></a:p></p:txBody></p:sp>'
            f'<p:sp><p:nvSpPr><p:cNvPr id="3" name="Body"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="457200" y="1600200"/><a:ext cx="8229600" cy="4525963"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/>{body}</p:txBody></p:sp>'
            '</p:spTree></p:cSld></p:sld>')

def stdlib(title, subtitle, slides, out):
    allslides=[(title, subtitle)]+[(s['title'], [('• ' if k=='bullet' else '')+t.replace('**','') for _,k,t in s['paras']]+[f'[image: {i}]' for i in s['images']]) for s in slides]
    n=len(allslides)
    ct=('<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>'
        '<Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/>'
        '<Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/>'
        '<Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/>'
        +''.join(f'<Override PartName="/ppt/slides/slide{i}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>' for i in range(1,n+1))+'</Types>')
    rels='<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/></Relationships>'
    pres=('<?xml version="1.0" encoding="UTF-8" standalone="yes"?><p:presentation xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rIdM"/></p:sldMasterIdLst><p:sldIdLst>'
          +''.join(f'<p:sldId id="{256+i}" r:id="rId{i}"/>' for i in range(1,n+1))+'</p:sldIdLst><p:sldSz cx="9144000" cy="6858000"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>')
    prels=('<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdM" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="slideMasters/slideMaster1.xml"/>'
           +''.join(f'<Relationship Id="rId{i}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide{i}.xml"/>' for i in range(1,n+1))+'</Relationships>')
    master=('<?xml version="1.0" encoding="UTF-8" standalone="yes"?><p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst></p:sldMaster>')
    mrels='<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/></Relationships>'
    layout='<?xml version="1.0" encoding="UTF-8" standalone="yes"?><p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" type="blank"><p:cSld name="Blank"><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld></p:sldLayout>'
    lrels='<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="../slideMasters/slideMaster1.xml"/></Relationships>'
    srels='<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/></Relationships>'
    with zipfile.ZipFile(out,'w',zipfile.ZIP_DEFLATED) as z:
        z.writestr('[Content_Types].xml',ct); z.writestr('_rels/.rels',rels); z.writestr('ppt/presentation.xml',pres); z.writestr('ppt/_rels/presentation.xml.rels',prels)
        z.writestr('ppt/slideMasters/slideMaster1.xml',master); z.writestr('ppt/slideMasters/_rels/slideMaster1.xml.rels',mrels)
        z.writestr('ppt/slideLayouts/slideLayout1.xml',layout); z.writestr('ppt/slideLayouts/_rels/slideLayout1.xml.rels',lrels)
        for i,(t,b) in enumerate(allslides,1):
            z.writestr(f'ppt/slides/slide{i}.xml', slide_xml(t,b)); z.writestr(f'ppt/slides/_rels/slide{i}.xml.rels', srels)
    print(f'wrote {out}: {n} slides, {sum(len(s["paras"]) for s in slides)} text paragraphs (stdlib; images listed as text)')

if __name__=='__main__':
    if len(sys.argv) < 3:
        sys.exit('usage: outline2pptx.py OUTLINE.md OUT.pptx')
    title, subtitle, slides = parse(sys.argv[1])
    try: with_pptx(title, subtitle, slides, sys.argv[2])
    except ImportError: stdlib(title, subtitle, slides, sys.argv[2])
