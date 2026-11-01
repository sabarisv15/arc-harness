#!/usr/bin/env python3
"""Per-slide layout estimate for a .pptx: text that needs more height than its box, shapes past the slide edge,
and pictures that overlap a text box. A geometric estimate (average character widths), not a render: confirm
every flagged slide, and look at every slide anyway, in the rendered PNGs.

usage: overflow.py DECK.pptx
Prints JSON {"slides", "status": "ok" | "issues_found", "issues": [...], "per_slide": [...]};
{"error"} and exit 1 only when the file cannot be read.
"""
import json, math, sys, unicodedata

EMU_PER_PT = 12700
EMU_PER_IN = 914400
BODY_PT = {0: 32, 1: 28, 2: 24, 3: 20, 4: 20}       # default-template body sizes by level
TITLE_PT = 44
TEXTBOX_PT = 18
LINE = 1.2                                          # line height as a multiple of the font size
PARA_GAP = 0.2                                      # space before each paragraph, same unit


def char_em(ch):
    """Rough advance width in ems for a proportional sans font."""
    if unicodedata.category(ch) in ("Mn", "Me"):
        return 0.0
    if unicodedata.east_asian_width(ch) in ("W", "F"):
        return 1.0
    if ord(ch) >= 0x0900:                           # Indic scripts (Tamil, Devanagari ...): wider glyphs
        return 0.7
    if ch.isupper() or ch in "mwMW@%":
        return 0.65
    if ch in " il.,;:'|!":
        return 0.3
    return 0.52


def default_size(shape, level):
    try:
        t = shape.placeholder_format.type
        name = str(t)
        if "TITLE" in name:                         # TITLE, CENTER_TITLE
            return TITLE_PT
        if "SUBTITLE" in name:
            return 32
        return BODY_PT.get(level, 20)
    except Exception:                               # not a placeholder
        return TEXTBOX_PT


def para_size(shape, p):
    sizes = [r.font.size.pt for r in p.runs if r.font.size is not None]
    if sizes:
        return max(sizes)
    if p.font.size is not None:
        return p.font.size.pt
    return default_size(shape, p.level)


def font_scale(tf):
    """normAutofit fontScale (percent x 1000) when PowerPoint shrinks text on overflow."""
    bp = tf._txBody.bodyPr
    for el in bp:
        if el.tag.endswith("}normAutofit"):
            return int(el.get("fontScale", "100000")) / 100000.0
    return 1.0


def insets(tf):
    bp = tf._txBody.bodyPr
    g = lambda k, d: int(bp.get(k, d))
    return g("lIns", 91440), g("rIns", 91440), g("tIns", 45720), g("bIns", 45720)


def text_need(shape):
    """Height (EMU) the text needs and the height (EMU) the box offers."""
    tf = shape.text_frame
    li, ri, ti, bi = insets(tf)
    inner_w = shape.width - li - ri
    inner_h = shape.height - ti - bi
    is_ph = shape.is_placeholder
    scale = font_scale(tf)
    need = 0
    for i, p in enumerate(tf.paragraphs):
        size = para_size(shape, p) * scale
        indent = (0.3 + 0.5 * p.level) * EMU_PER_IN if is_ph and default_size(shape, 0) != TITLE_PT else 0
        avail = max(inner_w - indent, EMU_PER_IN * 0.5)
        lines = 0
        for seg in (p.text or "").replace("\v", "\n").split("\n"):
            width = sum(char_em(c) for c in seg) * size * EMU_PER_PT
            lines += max(1, math.ceil(width / avail)) if (width and tf.word_wrap is not False) else 1
        need += lines * size * LINE * EMU_PER_PT + (size * PARA_GAP * EMU_PER_PT if i else 0)
    return need, inner_h


def box(shape):
    return shape.left, shape.top, shape.left + shape.width, shape.top + shape.height


def overlap(a, b):
    w = min(a[2], b[2]) - max(a[0], b[0])
    h = min(a[3], b[3]) - max(a[1], b[1])
    return w * h if w > 0 and h > 0 else 0


def inches(emu):
    return round(emu / EMU_PER_IN, 2)


def main(path):
    try:
        from pptx import Presentation
        prs = Presentation(path)
    except Exception as e:
        print(json.dumps({"error": f"cannot read {path}: {type(e).__name__}: {e}"}))
        sys.exit(1)
    sw, sh = prs.slide_width, prs.slide_height
    issues, per_slide = [], []
    for n, slide in enumerate(prs.slides, 1):
        texts, pics, fill = [], [], 0
        for shp in slide.shapes:
            if shp.width is None or shp.height is None or shp.left is None or shp.top is None:
                continue
            b = box(shp)
            if b[0] < -sw * 0.01 or b[1] < -sh * 0.01 or b[2] > sw * 1.01 or b[3] > sh * 1.01:
                issues.append({"slide": n, "kind": "off_slide", "shape": shp.name,
                               "box_in": [inches(v) for v in b], "slide_in": [inches(sw), inches(sh)]})
            if shp.shape_type is not None and "PICTURE" in str(shp.shape_type):
                pics.append(shp)
            elif shp.has_text_frame and shp.text_frame.text.strip():
                texts.append(shp)
                need, have = text_need(shp)
                pct = round(100 * need / have) if have > 0 else 999
                fill = max(fill, pct)
                if need > have:
                    issues.append({"slide": n, "kind": "overflow", "shape": shp.name, "fill_pct": pct,
                                   "needed_in": inches(need), "box_in": inches(have),
                                   "paragraphs": len(shp.text_frame.paragraphs)})
        for pic in pics:
            for t in texts:
                a = overlap(box(pic), box(t))
                if a:
                    issues.append({"slide": n, "kind": "image_overlap", "image": pic.name, "shape": t.name,
                                   "overlap_pct_of_text_box": round(100 * a / (t.width * t.height))})
        per_slide.append({"slide": n, "text_fill_pct": fill, "pictures": len(pics)})
    print(json.dumps({"slides": len(prs.slides), "status": "issues_found" if issues else "ok",
                      "issues": issues, "per_slide": per_slide}, indent=1))


if __name__ == "__main__":
    if len(sys.argv) < 2:
        print(json.dumps({"error": "usage: overflow.py DECK.pptx"}))
        sys.exit(1)
    main(sys.argv[1])
