#!/usr/bin/env python3
"""Static check for a cinematic output in any medium. No dependencies.

Usage:  python3 cinema_check.py <file>   (.html .js .jsx .tsx .ts .vue .svelte .css .py)
HTML gets the full web checks; other files get brief/palette checks plus medium-specific ones.
Prints PASS/FAIL lines and exits 1 if any FAIL. Feed the FAIL lines back to the model
as "fix these" — small models fix a concrete list far better than a vague "improve it".
"""
import re, sys

def check(html: str, ext: str = ".html"):
    res = []
    def add(ok, msg, fix=""):
        res.append((ok, msg, fix))
    code = re.sub(r'//[^\n]*', '', html)          # ignore JS line comments (the kit's own docs)
    low = html.lower()
    is_html = ext in (".html", ".htm")
    is_three = is_html and "three" in low and ("three.module.js" in low or "three.min.js" in low or "from 'three'" in html or 'from "three"' in html)

    is_ui = is_html and "cine-root" in html
    if is_html:
        add(html.lstrip().lower().startswith("<!doctype html"), "starts with <!DOCTYPE html>", "add <!DOCTYPE html> as the first line")
        add(not re.search(r'src=["\'](?!https?:|data:)[^"\']+\.js', html), "no local .js files (self-contained)", "load libraries from cdn.jsdelivr.net")
        if not is_ui:
            add("cine-fade" in html and "cine-title" in html, "cinema overlay pasted (fade + title, or title deliberately removed)", "paste assets/snippets/cinema-overlay.html")
    if ext != ".py":
        add("vignette" in low or "<cinema" in low or "createcinema(" in low, "vignette / film layer present", "use the kit, overlay or cinema-ui.css")
    if ext == ".py":
        if "matplotlib" in low or "plotly" in low:
            add("apply_mpl_style(" in low or "plotly_template(" in low, "chart uses the cinematic style", "call apply_mpl_style(P) / plotly_template(P)")
            add("legend(" not in low or "glow_line(" in low, "hero series labelled directly (no legend hunting)", "label the focal series with annotate, mute the rest")
        if "import bpy" in low:
            add("cinema_setup(" in low and "light_setup(" in low, "Blender kit used (cinema_setup + light_setup)", "use blender_cinema.py")
            add("film_finish(" in low, "render finished with film_finish", "grade the render with film_finish")
    if ext in (".jsx", ".tsx") and "@react-three/fiber" in low:
        add("<cinema" in low and "<director" in low, "R3F kit used (<Cinema> + <Director>)", "use cinema-r3f.jsx")
    brief = re.search(r'BRIEF\s*\n(.*?)(?:-->|\*/|\"\"\"|\Z)', html, re.S)
    add(bool(brief), "BRIEF comment at top", "write the BRIEF (SKILL.md Step 2) before building")
    if brief:
        need = ["STORY", "FEELING", "PALETTE", "LIGHT", "CAMERA", "GRADE", "FRAME", "SIGNATURE"]
        miss = [k for k in need if k + ":" not in brief.group(1)]
        add(not miss, "brief has all fields" + (f" (missing {', '.join(miss)})" if miss else ""), "fill every brief line with a decision")
        add("EXAMPLE ONLY" not in brief.group(1), "brief is new, not the template's example", "write your own brief for this subject")
    add("makepalette(" in low or "make_palette(" in low or "--bg" in low, "colors come from makePalette / make_palette / CSS palette vars", "use the palette generator instead of hand-typed hex")
    leftovers = [x for x in ["<h1>Title</h1>", "Subtitle line", ">Genesis<", "Before the first light", ">Horizon<", ">Prism<", ">Currents<", ">Silk<"] if x in html]
    add(not leftovers, "no template placeholder text" + (f" (found {leftovers})" if leftovers else ""), "write a title for THIS piece, or remove the title div")

    if is_three:
        add("three/addons/" in html, "importmap maps three/addons/", 'add "three/addons/": ".../examples/jsm/" to the importmap')
        vers = set(re.findall(r'three@([\d.]+)', html))
        add(len(vers) <= 1, f"single three version ({', '.join(sorted(vers)) or 'n/a'})", "use the same version for three and three/addons")
        add("outputencoding" not in low and "srgbencoding" not in low, "no removed APIs (outputEncoding/sRGBEncoding)", "use outputColorSpace / THREE.SRGBColorSpace")
        add("createcinema(" in low and "cinema.render(" in low, "cinema kit used (createCinema + cinema.render)", "paste the kit and call cinema.render(t) in the loop")
        add(not re.search(r'renderer\.render\(\s*scene\s*,\s*camera\s*\)', code) or "createcinema(" not in low,
            "no leftover renderer.render(scene, camera)", "replace it with cinema.render(t)")
        fovs = [float(x) for x in re.findall(r'(?:PerspectiveCamera\(|camera\.fov\s*=)\s*([\d.]+)', code)]
        add("createdirector(" in low or not fovs or fovs[-1] <= 45, f"camera FOV <= 45 (last set: {fovs[-1] if fovs else 'n/a'})", "use FOV 28-40 (or let the director set it)")
        add("createdirector(" in low or "camera.position.x" in low or "camera.position.set" in low and "sin(" in low,
            "camera is directed (director or drift)", "add createDirector(...) or a slow sin() drift")
        ar = re.findall(r'autoRotate\s*=\s*(true|false)', code)
        director_owns = bool(re.search(r'createDirector\([^;]*controls', code))   # director turns autoRotate off itself
        add(director_owns or not ar or ar[-1] == "false", "autoRotate is not left on", "set controls.autoRotate = false")
        for m in re.finditer(r'new THREE\.PointsMaterial\(\{([^}]*)\}', code):
            body = m.group(1)
            tiny_pixels = "sizeAttenuation: false" in body or "sizeAttenuation:false" in body
            if "map" not in body and not tiny_pixels:
                add(False, "PointsMaterial without soft sprite map (square particles)", "add map: softDot()")
                break
        bg = re.search(r'scene\.background\s*=\s*new THREE\.Color\(\s*(0x[0-9a-fA-F]+)', html)
        fog = re.search(r'scene\.fog\s*=\s*new THREE\.Fog(?:Exp2)?\(\s*(0x[0-9a-fA-F]+)', html)
        if bg and fog:
            add(bg.group(1).lower() == fog.group(1).lower(), "fog color == background color", "set both to the mood bg color")
        boosts = len(re.findall(r'multiplyScalar\(\s*[2-9]', html)) + len(re.findall(r'emissiveIntensity\s*:\s*[2-9]', html))
        add(bool(re.search(r"look\s*:\s*['\"]", code)), "grade look chosen (createCinema look option)", "pick a look from the playbook genre lookbook")
        add(boosts <= 4, f"glow budget ok ({boosts} boosted objects)", "only 1-3 objects should be pushed past 1.0")
    panels = re.findall(r'id=["\'](ui|hud|panel|controls)["\']', html)
    if panels:
        add("cine-ui" in html, "UI panels auto-hide (cine-ui)", 'add class="cine-ui" to panels')
    return res

if __name__ == "__main__":
    if len(sys.argv) != 2:
        print(__doc__); sys.exit(2)
    import os
    results = check(open(sys.argv[1], encoding="utf-8").read(), os.path.splitext(sys.argv[1])[1].lower())
    bad = 0
    for ok, msg, fix in results:
        print(("PASS  " if ok else "FAIL  ") + msg + ("" if ok else f"  ->  {fix}"))
        bad += (not ok)
    sys.exit(1 if bad else 0)
