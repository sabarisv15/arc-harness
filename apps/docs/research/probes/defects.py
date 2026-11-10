"""Per-book counts of Tamil text-layer defects and printed-page-number offset."""
import re
import sys
import pypdfium2 as pdfium

CHECKS = {
    "fffd": re.compile("�"),
    "double_pulli": re.compile("்்"),
    "double_vowel": re.compile(r"([ா-ௌ])\1"),
    "pua": re.compile("[-]"),
    "split_word": re.compile(r"[க-ஹ] [ா-்]"),  # consonant, space, dependent sign
}

for path in sys.argv[1:]:
    pdf = pdfium.PdfDocument(path)
    n = len(pdf)
    pages_hit = {k: 0 for k in CHECKS}
    bad_pages = 0
    offsets = {}
    for i in range(n):
        t = pdf[i].get_textpage().get_text_range()
        tamil = sum(1 for c in t if "஀" <= c <= "௿")
        hits = {k: len(rx.findall(t)) for k, rx in CHECKS.items()}
        for k, v in hits.items():
            pages_hit[k] += v > 0
        if tamil > 200 and (hits["double_pulli"] + hits["double_vowel"] + hits["split_word"]) > 10:
            bad_pages += 1
        m = re.match(r"\s*(\d{1,3})\s", t)
        if m:
            off = i + 1 - int(m.group(1))
            offsets[off] = offsets.get(off, 0) + 1
    top = sorted(offsets.items(), key=lambda kv: -kv[1])[:2]
    name = path.replace("\\", "/").split("/")[-1]
    print(f"{name}: pages={n} pages_with={pages_hit} heavily_broken_pages={bad_pages} "
          f"pdf_index_minus_printed={top}")
