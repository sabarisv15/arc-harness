#!/usr/bin/env python3
"""Check chart colours against a background: contrast and colour-vision separation.

Arcnave's own checker, written from the published formulas named below. Standard library only.

Usage:
  python3 check_palette.py "#1f7a5c,#c2410c,#3366cc" --bg "#ffffff"
  python3 check_palette.py "#..." --bg "#16191a" --all-pairs     # scatter, maps, small multiples
  python3 check_palette.py "#..." --bg "#ffffff" --text          # colours used as text: 4.5:1
  python3 check_palette.py --selftest

Checks, one line each, PASS / WARN / FAIL:
  contrast  each colour against the background, WCAG 2.x contrast ratio.
            Marks (bars, lines, dots) need 3:1 (WCAG 2.1 SC 1.4.11 non-text contrast); text needs 4.5:1
            (SC 1.4.3). A mark under 3:1 is a WARN: legal only with visible value labels or a table view.
  normal    colour difference between paired colours as seen with typical colour vision.
  deutan    the same pairs after a deuteranopia simulation.
  protan    the same pairs after a protanopia simulation.
Pairs are neighbours in the given order (bars, stacks, lines) unless --all-pairs.
Exit code 1 when any line FAILs, else 0.

Formulas and sources:
  * Relative luminance and contrast ratio: W3C WCAG 2.x definitions. sRGB channel c in 0..1 is linearised as
    c/12.92 when c <= 0.04045, else ((c+0.055)/1.055)**2.4; L = 0.2126 R + 0.7152 G + 0.0722 B;
    ratio = (L_lighter + 0.05) / (L_darker + 0.05).
  * Colour difference: CIEDE2000 (CIE 142-2001), implemented as in Sharma, Wu & Dalal, "The CIEDE2000
    color-difference formula: implementation notes...", Color Research & Application 30(1), 2005. sRGB to CIELAB
    uses the IEC 61966-2-1 sRGB-to-XYZ matrix and the D65 white point.
  * Dichromat simulation: Vienot, Brettel & Mollon, "Digital video colourmaps for checking the legibility of
    displays by dichromats", Color Research & Application 24(4), 1999. Linear RGB goes to LMS; the missing cone's
    response is replaced by a linear mix of the other two, chosen so that white and the blue primary keep their
    colour (the paper's invariants); then back to RGB, clipped to the gamut.
  * Thresholds are Arcnave's choice, not part of any standard. CIEDE2000 near 1-2 is a just-noticeable difference
    for large flat patches; chart marks are small and thin, and published work on small marks (Szafir, "Modeling
    color difference for visualization design", IEEE VIS 2017) shows the needed difference grows several-fold as
    marks shrink. So: >= 12 PASS, 8-12 WARN (ship direct labels or a second encoding), < 8 FAIL.
"""
import argparse
import itertools
import math
import re
import sys

PASS_DE, WARN_DE = 12.0, 8.0
MARK_RATIO, TEXT_RATIO = 3.0, 4.5

# --- sRGB and WCAG ------------------------------------------------------------------------------------------------


def parse_hex(s):
    s = s.strip()
    if not re.fullmatch(r"#?[0-9a-fA-F]{6}", s):
        raise ValueError(f"not a #rrggbb colour: {s!r}")
    s = s.lstrip("#")
    return tuple(int(s[i:i + 2], 16) / 255.0 for i in (0, 2, 4))


def to_linear(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def rel_luminance(rgb):
    r, g, b = (to_linear(c) for c in rgb)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contrast_ratio(a, b):
    la, lb = rel_luminance(a), rel_luminance(b)
    hi, lo = max(la, lb), min(la, lb)
    return (hi + 0.05) / (lo + 0.05)

# --- small 3x3 helpers --------------------------------------------------------------------------------------------


def mat_vec(m, v):
    return tuple(sum(m[i][k] * v[k] for k in range(3)) for i in range(3))


def mat_inv(m):
    (a, b, c), (d, e, f), (g, h, i) = m
    det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)
    adj = [[e * i - f * h, c * h - b * i, b * f - c * e],
           [f * g - d * i, a * i - c * g, c * d - a * f],
           [d * h - e * g, b * g - a * h, a * e - b * d]]
    return [[x / det for x in row] for row in adj]

# --- CIELAB and CIEDE2000 -----------------------------------------------------------------------------------------


SRGB_TO_XYZ = [[0.4124564, 0.3575761, 0.1804375],
               [0.2126729, 0.7151522, 0.0721750],
               [0.0193339, 0.1191920, 0.9503041]]
D65 = (0.95047, 1.0, 1.08883)


def lin_to_lab(lin):
    x, y, z = mat_vec(SRGB_TO_XYZ, lin)

    def f(t):
        d = 6 / 29
        return t ** (1 / 3) if t > d ** 3 else t / (3 * d * d) + 4 / 29
    fx, fy, fz = f(x / D65[0]), f(y / D65[1]), f(z / D65[2])
    return (116 * fy - 16, 500 * (fx - fy), 200 * (fy - fz))


def ciede2000(lab1, lab2):
    L1, a1, b1 = lab1
    L2, a2, b2 = lab2
    c_bar = (math.hypot(a1, b1) + math.hypot(a2, b2)) / 2
    g = 0.5 * (1 - math.sqrt(c_bar ** 7 / (c_bar ** 7 + 25 ** 7)))
    a1p, a2p = (1 + g) * a1, (1 + g) * a2
    c1p, c2p = math.hypot(a1p, b1), math.hypot(a2p, b2)
    h1p = math.degrees(math.atan2(b1, a1p)) % 360 if c1p else 0.0
    h2p = math.degrees(math.atan2(b2, a2p)) % 360 if c2p else 0.0
    dLp, dCp = L2 - L1, c2p - c1p
    if c1p * c2p == 0:
        dhp = 0.0
    else:
        dhp = h2p - h1p
        if dhp > 180:
            dhp -= 360
        elif dhp < -180:
            dhp += 360
    dHp = 2 * math.sqrt(c1p * c2p) * math.sin(math.radians(dhp / 2))
    Lbp, Cbp = (L1 + L2) / 2, (c1p + c2p) / 2
    if c1p * c2p == 0:
        hbp = h1p + h2p
    elif abs(h1p - h2p) <= 180:
        hbp = (h1p + h2p) / 2
    else:
        hbp = (h1p + h2p + 360) / 2 if h1p + h2p < 360 else (h1p + h2p - 360) / 2
    t = (1 - 0.17 * math.cos(math.radians(hbp - 30)) + 0.24 * math.cos(math.radians(2 * hbp))
         + 0.32 * math.cos(math.radians(3 * hbp + 6)) - 0.20 * math.cos(math.radians(4 * hbp - 63)))
    d_theta = 30 * math.exp(-(((hbp - 275) / 25) ** 2))
    rc = 2 * math.sqrt(Cbp ** 7 / (Cbp ** 7 + 25 ** 7))
    sl = 1 + 0.015 * (Lbp - 50) ** 2 / math.sqrt(20 + (Lbp - 50) ** 2)
    sc = 1 + 0.045 * Cbp
    sh = 1 + 0.015 * Cbp * t
    rt = -math.sin(math.radians(2 * d_theta)) * rc
    return math.sqrt((dLp / sl) ** 2 + (dCp / sc) ** 2 + (dHp / sh) ** 2 + rt * (dCp / sc) * (dHp / sh))

# --- dichromat simulation (Vienot, Brettel & Mollon 1999) ---------------------------------------------------------


RGB_TO_LMS = [[17.8824, 43.5161, 4.11935],
              [3.45565, 27.1554, 3.86714],
              [0.0299566, 0.184309, 1.46709]]
LMS_TO_RGB = mat_inv(RGB_TO_LMS)


def _projection(missing):
    """Coefficients that rebuild the missing cone from the other two, keeping white and blue unchanged."""
    w = mat_vec(RGB_TO_LMS, (1.0, 1.0, 1.0))
    bl = mat_vec(RGB_TO_LMS, (0.0, 0.0, 1.0))
    others = [i for i in range(3) if i != missing]
    # solve p*w[o0] + q*w[o1] = w[missing] and the same for blue (2x2, Cramer's rule)
    a, b, c = w[others[0]], w[others[1]], w[missing]
    d, e, f = bl[others[0]], bl[others[1]], bl[missing]
    det = a * e - b * d
    return others, ((c * e - b * f) / det, (a * f - c * d) / det)


PROJ = {"protan": _projection(0), "deutan": _projection(1)}


def simulate(lin, kind):
    if kind == "normal":
        return lin
    lms = list(mat_vec(RGB_TO_LMS, lin))
    (o0, o1), (p, q) = PROJ[kind]
    missing = 0 if kind == "protan" else 1
    lms[missing] = p * lms[o0] + q * lms[o1]
    return tuple(min(1.0, max(0.0, c)) for c in mat_vec(LMS_TO_RGB, lms))

# --- report -------------------------------------------------------------------------------------------------------


def grade_de(de):
    return "PASS" if de >= PASS_DE else "WARN" if de >= WARN_DE else "FAIL"


def run(colours, bg, all_pairs, text):
    lines, failed = [], False
    need = TEXT_RATIO if text else MARK_RATIO
    bg_rgb = parse_hex(bg)
    rgbs = [parse_hex(c) for c in colours]
    for c, rgb in zip(colours, rgbs):
        r = contrast_ratio(rgb, bg_rgb)
        if r >= need:
            st = "PASS"
        elif not text and r >= 2.0:
            st = "WARN"   # needs visible labels or a table view
        else:
            st = "FAIL"
        failed |= st == "FAIL"
        lines.append(f"{st}  contrast  {c} on {bg}  {r:5.2f}:1  (needs {need}:1)")
    pairs = list(itertools.combinations(range(len(colours)), 2)) if all_pairs else [(i, i + 1) for i in range(len(colours) - 1)]
    lin = [tuple(to_linear(x) for x in rgb) for rgb in rgbs]
    for kind in ("normal", "deutan", "protan"):
        labs = [lin_to_lab(simulate(v, kind)) for v in lin]
        if not pairs:
            continue
        worst = min(pairs, key=lambda ij: ciede2000(labs[ij[0]], labs[ij[1]]))
        for i, j in pairs:
            de = ciede2000(labs[i], labs[j])
            st = grade_de(de)
            failed |= st == "FAIL"
            if st != "PASS" or (i, j) == worst:
                tag = " (worst pair)" if (i, j) == worst else ""
                lines.append(f"{st}  {kind:<8}  {colours[i]} vs {colours[j]}  dE00 {de:5.1f}{tag}")
    lines.append(("FAIL" if failed else "PASS") + f"  overall  {len(colours)} colours, "
                 + ("all pairs" if all_pairs else "neighbour pairs") + f", background {bg}")
    return lines, failed


def selftest():
    ok = True

    def check(name, got, want, tol):
        nonlocal ok
        good = abs(got - want) <= tol
        ok &= good
        print(f"{'PASS' if good else 'FAIL'}  selftest  {name}: got {got:.4f}, want {want:.4f}")
    check("contrast black/white", contrast_ratio((0, 0, 0), (1, 1, 1)), 21.0, 1e-9)
    check("contrast #777777/white", contrast_ratio(parse_hex("#777777"), (1, 1, 1)), 4.48, 0.01)
    # Sharma, Wu & Dalal 2005, Table 1, pairs 1, 7 and 17
    check("CIEDE2000 pair 1", ciede2000((50, 2.6772, -79.7751), (50, 0, -82.7485)), 2.0425, 1e-4)
    check("CIEDE2000 pair 7", ciede2000((50, 0, 0), (50, -1, 2)), 2.3669, 1e-4)
    check("CIEDE2000 pair 17", ciede2000((50, 2.5, 0), (73, 25, -18)), 27.1492, 1e-4)
    white, blue = (1.0, 1.0, 1.0), (0.0, 0.0, 1.0)
    for kind in ("protan", "deutan"):
        for name, v in (("white", white), ("blue", blue)):
            got = simulate(v, kind)
            check(f"{kind} keeps {name}", max(abs(g - w) for g, w in zip(got, v)), 0.0, 1e-3)
    # red and green collapse for a deuteranope: the simulated pair must be much closer than the real one
    red, green = (to_linear(0.8), to_linear(0.2), 0.0), (to_linear(0.2), to_linear(0.6), 0.0)
    real = ciede2000(lin_to_lab(red), lin_to_lab(green))
    sim = ciede2000(lin_to_lab(simulate(red, "deutan")), lin_to_lab(simulate(green, "deutan")))
    good = sim < real / 2
    ok &= good
    print(f"{'PASS' if good else 'FAIL'}  selftest  deutan red/green collapse: real dE00 {real:.1f}, simulated {sim:.1f}")
    return ok


def main(argv=None):
    ap = argparse.ArgumentParser(description="Contrast and colour-vision check for chart colours.")
    ap.add_argument("colours", nargs="?", help='comma-separated hex list, in series order: "#aabbcc,#112233"')
    ap.add_argument("--bg", default="#ffffff", help="chart background (default #ffffff)")
    ap.add_argument("--all-pairs", action="store_true", help="check every pair (scatter, maps, small multiples)")
    ap.add_argument("--text", action="store_true", help="the colours are used as text: require 4.5:1")
    ap.add_argument("--selftest", action="store_true", help="check the formulas against published values")
    a = ap.parse_args(argv)
    if a.selftest:
        return 0 if selftest() else 1
    if not a.colours:
        ap.error("give a colour list or --selftest")
    colours = [c.strip() for c in a.colours.split(",") if c.strip()]
    try:
        lines, failed = run(colours, a.bg.strip(), a.all_pairs, a.text)
    except ValueError as e:
        print(f"error: {e}", file=sys.stderr)
        return 2
    print("\n".join(lines))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
