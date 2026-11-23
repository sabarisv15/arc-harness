# ===================== PALETTE GENERATOR (Python port of palette.js, same output) =====================
# Use in matplotlib / plotly / PIL / manim / Blender (bpy) / any Python visual.
#   P = make_palette(hue=205, scheme="complementary", light="night", vivid=0.7)
#   P["bg"]["css"] -> '#080e12'   P["bg"]["rgb"] -> (0.031, 0.055, 0.071)  (0-1 floats, sRGB)
#   Blender wants LINEAR color: use P["bg"]["linear"] for node/material inputs.
# Arguments mean exactly the same as in palette.js (see references/art-direction.md).

def _clamp(x, a=0.0, b=1.0):
    return max(a, min(b, x))

def _hsl(h, s, l):
    s, l = _clamp(s), _clamp(l)
    a = s * min(l, 1 - l)
    def f(n):
        k = (n + h / 30) % 12
        import math
        return int(math.floor(255 * (l - a * max(-1, min(k - 3, min(9 - k, 1)))) + 0.5))  # = JS Math.round
    r, g, b = f(0), f(8), f(4)
    to_lin = lambda c: (c / 255 / 12.92) if c / 255 <= 0.04045 else ((c / 255 + 0.055) / 1.055) ** 2.4
    return {
        "hex": (r << 16) | (g << 8) | b,
        "css": "#%02x%02x%02x" % (r, g, b),
        "rgb": (r / 255, g / 255, b / 255),
        "linear": (to_lin(r), to_lin(g), to_lin(b)),
    }

def make_palette(hue=210, scheme="complementary", light="dusk", vivid=0.6, temp="warm-key", accent_hue=None):
    wrap = lambda h: ((h % 360) + 360) % 360
    off = {"complementary": (180, 180), "analogous": (30, -30), "split": (150, 210),
           "triad": (120, 240), "mono": (0, 0)}.get(scheme, (180, 180))
    if accent_hue is not None:
        accent_h, second_h = wrap(accent_hue), wrap(hue + 25)
    else:
        accent_h, second_h = wrap(hue + off[0]), wrap(hue + off[1])
    L = {"night": (0.05, 0.55, 0.70, 0.5), "dusk": (0.16, 0.60, 0.68, 0.45), "golden": (0.58, 0.75, 0.72, 0.35),
         "day": (0.74, 0.50, 0.92, 0.55), "overcast": (0.58, 0.12, 0.85, 0.5), "studio-dark": (0.035, 0.25, 0.92, 0.6),
         "studio-light": (0.90, 0.10, 0.97, 0.85), "dream": (0.82, 0.45, 0.93, 0.8)}.get(light, (0.16, 0.6, 0.68, 0.45))
    s = _clamp(vivid)
    warm, cool = 35, 210
    key_h = cool if temp == "cool-key" else (30 if light == "golden" else warm)
    rim_h = hue if scheme == "mono" else accent_h
    tame = lambda h: 0.55 if 55 < h < 100 else 1
    acc_l = {"dream": 0.76, "studio-light": 0.5, "day": 0.5, "overcast": 0.55}.get(light, 0.6)
    acc_s = lambda h, base: min(1, (base + 0.45 * s) * tame(h) * (0.6 if light == "dream" else 1))
    return {
        "bg": _hsl(hue, s * L[1], L[0]),
        "ground": _hsl(hue, s * L[1] * 0.7, L[0] * L[3] + 0.02),
        "key": _hsl(key_h, 0.25 + 0.5 * s, L[2]),
        "rim": _hsl(rim_h, acc_s(rim_h, 0.4), max(0.55, acc_l)),
        "fill": _hsl(hue, 0.3 * s + 0.1, min(0.75, L[0] + 0.25)),
        "accent": _hsl(accent_h, acc_s(accent_h, 0.4), acc_l),
        "second": _hsl(second_h, acc_s(second_h, 0.3), acc_l - 0.04),
        "text": _hsl(hue, 0.3, 0.12) if L[0] > 0.5 else _hsl(hue, 0.15, 0.94),
        "is_light": L[0] > 0.5,
    }
# ================================= END PALETTE GENERATOR =================================

# ===================== CINEMA KIT FOR PYTHON =====================
# Requires: numpy, pillow. matplotlib / plotly only if you use those functions.
#   P = make_palette(...)                       ← from your BRIEF
#   apply_mpl_style(P)                          ← before plotting (matplotlib)
#   fig.update_layout(template=plotly_template(P))   ← plotly
#   film_finish("in.png", "out.png", look="teal-orange", frame="scope")   ← ANY image: charts, renders, posters, frames
import numpy as np

LOOKS = {  # same names and meaning as the web kit
    "clean":        dict(contrast=1.05, saturation=1.0,  lift=0.0,  shadows=(0, 0, 0),           highlights=(0, 0, 0),          vignette=0.25, grain=0.02, bloom=0.25),
    "warm-film":    dict(contrast=1.08, saturation=1.05, lift=0.03, shadows=(-0.02, 0.01, 0.03), highlights=(0.05, 0.02, -0.03), vignette=0.4,  grain=0.05, bloom=0.3),
    "teal-orange":  dict(contrast=1.12, saturation=1.1,  lift=0.0,  shadows=(-0.05, 0.02, 0.05), highlights=(0.07, 0.02, -0.05), vignette=0.45, grain=0.04, bloom=0.3),
    "noir":         dict(contrast=1.35, saturation=0.0,  lift=0.0,  shadows=(0, 0, 0.01),        highlights=(0.01, 0.01, 0),    vignette=0.65, grain=0.08, bloom=0.25),
    "bleach":       dict(contrast=1.25, saturation=0.55, lift=0.0,  shadows=(0, 0.01, 0.02),     highlights=(0.02, 0.02, 0.01), vignette=0.5,  grain=0.06, bloom=0.2),
    "cold-thriller":dict(contrast=1.15, saturation=0.8,  lift=0.01, shadows=(-0.03, 0.03, 0.05), highlights=(0, 0.02, 0.02),    vignette=0.55, grain=0.05, bloom=0.25),
    "pastel":       dict(contrast=0.9,  saturation=0.85, lift=0.08, shadows=(0.03, 0, 0.05),     highlights=(0.04, 0.02, 0.03), vignette=0.2,  grain=0.03, bloom=0.35),
    "storybook":    dict(contrast=1.0,  saturation=1.15, lift=0.05, shadows=(0.02, 0, 0.04),     highlights=(0.05, 0.03, -0.01), vignette=0.35, grain=0.04, bloom=0.3),
    "neon":         dict(contrast=1.15, saturation=1.3,  lift=0.0,  shadows=(0.02, -0.02, 0.06), highlights=(0.03, 0, 0.04),    vignette=0.55, grain=0.04, bloom=0.5),
    "vintage":      dict(contrast=0.95, saturation=0.65, lift=0.07, shadows=(0.03, 0.01, -0.02), highlights=(0.06, 0.04, 0),    vignette=0.55, grain=0.09, bloom=0.2),
}

def grade_array(a, look="warm-film", seed=0, **over):
    """a: float array HxWx3 in 0..1 (sRGB). Returns graded array. Same math as the web FilmGradeShader + bloom."""
    o = dict(LOOKS.get(look, LOOKS["warm-film"]), **over)
    from PIL import Image, ImageFilter
    h, w = a.shape[:2]
    if o["bloom"] > 0:   # glow from the brightest areas only
        bright = np.clip((a - 0.75) / 0.25, 0, 1) * a
        im = Image.fromarray((bright * 255).astype(np.uint8))
        glow = np.zeros_like(a)
        for r in (max(2, w // 200), max(4, w // 80), max(8, w // 30)):
            glow += np.asarray(im.filter(ImageFilter.GaussianBlur(r)), dtype=np.float32) / 255
        a = 1 - (1 - a) * (1 - np.clip(glow / 3 * o["bloom"] * 2, 0, 1))   # screen blend
    l = (a @ np.array([0.2126, 0.7152, 0.0722]))[..., None]
    a = l + (a - l) * o["saturation"]
    a = (a - 0.5) * o["contrast"] + 0.5
    lum = np.clip(l, 0, 1)
    a = a + np.array(o["shadows"]) * (1 - np.clip(lum / 0.5, 0, 1)) + np.array(o["highlights"]) * np.clip((lum - 0.5) / 0.5, 0, 1)
    a = o["lift"] + a * (1 - o["lift"])
    yy, xx = np.mgrid[0:h, 0:w]
    d = np.sqrt(((xx / w) - 0.5) ** 2 + ((yy / h) - 0.5) ** 2) * 1.4
    v = np.clip((d - 0.25) / 0.6, 0, 1); v = v * v * (3 - 2 * v)
    a = a * (1 - o["vignette"] * v)[..., None]
    rng = np.random.default_rng(seed)
    a = a + (rng.random((h, w, 1)) - 0.5) * o["grain"]
    return np.clip(a, 0, 1)

def film_finish(src, dst, look="warm-film", frame="none", seed=0, **over):
    """Grade any image file. frame: 'none' | 'wide' (1.85:1 bars) | 'scope' (2.39:1 bars)."""
    from PIL import Image
    im = Image.open(src).convert("RGB")
    a = np.asarray(im, dtype=np.float32) / 255
    a = grade_array(a, look, seed, **over)
    if frame in ("wide", "scope"):
        h, w = a.shape[:2]
        target = w / (2.39 if frame == "scope" else 1.85)
        bar = max(0, int((h - target) / 2))
        if bar: a[:bar] = 0; a[h - bar:] = 0
    Image.fromarray((a * 255 + 0.5).astype(np.uint8)).save(dst)
    return dst

def apply_mpl_style(P, font="DejaVu Sans"):
    """Cinematic matplotlib defaults from the palette: dark/light ground, quiet axes, palette color cycle."""
    import matplotlib as mpl
    from cycler import cycler
    ink = P["text"]["css"]
    mpl.rcParams.update({
        "figure.facecolor": P["bg"]["css"], "axes.facecolor": P["bg"]["css"], "savefig.facecolor": P["bg"]["css"],
        "axes.edgecolor": ink + "33", "axes.labelcolor": ink + "aa", "xtick.color": ink + "88", "ytick.color": ink + "88",
        "text.color": ink, "axes.titlecolor": ink,
        "axes.spines.top": False, "axes.spines.right": False, "axes.grid": True, "grid.color": ink + "14", "grid.linewidth": 0.8,
        "axes.prop_cycle": cycler(color=[P["accent"]["css"], P["second"]["css"], P["rim"]["css"], P["key"]["css"], P["fill"]["css"]]),
        "font.family": font, "font.size": 11, "axes.titlesize": 18, "axes.titleweight": "bold", "axes.titlelocation": "left",
        "axes.titlepad": 18, "figure.dpi": 110, "savefig.dpi": 200, "lines.linewidth": 2.2, "legend.frameon": False,
        "lines.solid_capstyle": "round",
    })

def glow_line(ax, x, y, color, width=2.4, glow=6, **kw):
    """Focal series: a line with a soft halo. Use for the ONE series the story is about; draw others muted."""
    for i, a in zip(range(glow, 0, -2), np.linspace(0.04, 0.12, len(range(glow, 0, -2)))):
        ax.plot(x, y, color=color, linewidth=width + i * 2, alpha=a, solid_capstyle="round", zorder=2)
    return ax.plot(x, y, color=color, linewidth=width, zorder=3, **kw)

def muted(P, alpha="55"):
    """Color for context series (everything that is not the focus)."""
    return P["text"]["css"] + alpha

def headline(ax, P, title, subtitle=None):
    """Insight headline + small subtitle, left-aligned, never overlapping."""
    ax.set_title(title, loc="left", pad=42 if subtitle else 18)
    if subtitle:
        ax.text(0, 1.03, subtitle, transform=ax.transAxes, va="bottom", ha="left", color=muted(P, "99"), fontsize=11)

def plotly_template(P):
    import plotly.graph_objects as go
    ink = P["text"]["css"]
    return go.layout.Template(layout=dict(
        paper_bgcolor=P["bg"]["css"], plot_bgcolor=P["bg"]["css"], font=dict(color=ink, size=13),
        colorway=[P["accent"]["css"], P["second"]["css"], P["rim"]["css"], P["key"]["css"]],
        title=dict(x=0.02, xanchor="left", font=dict(size=22)),
        xaxis=dict(gridcolor=ink + "14", zeroline=False, linecolor=ink + "33"),
        yaxis=dict(gridcolor=ink + "14", zeroline=False, linecolor=ink + "33"),
        margin=dict(l=70, r=40, t=90, b=60)))
# ================================= END CINEMA KIT FOR PYTHON =================================
