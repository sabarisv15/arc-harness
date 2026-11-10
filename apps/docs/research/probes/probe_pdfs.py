"""Probe textbook PDFs: page count, text-layer coverage, Tamil Unicode ratio, sample text."""
import sys
import pypdfium2 as pdfium

TAMIL = range(0x0B80, 0x0C00)


def stats(text):
    letters = [c for c in text if c.isalpha()]
    tamil = sum(1 for c in text if ord(c) in TAMIL)
    latin = sum(1 for c in letters if c.isascii())
    pua = sum(1 for c in text if 0xE000 <= ord(c) <= 0xF8FF)
    return len(text), tamil, latin, pua


for path in sys.argv[1:]:
    pdf = pdfium.PdfDocument(path)
    n = len(pdf)
    sample_pages = sorted({min(n - 1, int(n * f)) for f in (0.1, 0.25, 0.4, 0.6, 0.8)})
    empty = 0
    tot = [0, 0, 0, 0]
    for i in range(n):
        t = pdf[i].get_textpage().get_text_range()
        s = stats(t)
        if s[0] < 50:
            empty += 1
        tot = [a + b for a, b in zip(tot, s)]
    print(f"\n=== {path.split('/')[-1]} pages={n} near-empty-pages={empty}")
    print(f"chars={tot[0]} tamil_unicode={tot[1]} latin_letters={tot[2]} private_use={tot[3]}")
    # Tamil prefix vowel signs (U+0BC6-0BC8) must follow a consonant; at word start they
    # indicate visual-order (broken) extraction.
    import re
    full = "".join(pdf[i].get_textpage().get_text_range() for i in sample_pages)
    bad = len(re.findall(r"(?:^|\s)[ெ-ை]", full))
    good = len(re.findall(r"[க-ஹ][ெ-ை]", full))
    print(f"vowel-sign check on sample pages: word-initial(bad)={bad} after-consonant(ok)={good}")
    for i in sample_pages[1:3]:
        t = pdf[i].get_textpage().get_text_range()
        snippet = " ".join(t.split())[:300]
        print(f"-- p{i + 1}: {snippet!r}")
