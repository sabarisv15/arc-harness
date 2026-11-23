# ===================== BLENDER CINEMA KIT (bpy, tested on Blender 5.3; uses only long-stable APIs) =====================
# Paste after `import bpy`, together with cinema_kit.py (palette + film_finish).
#   P = make_palette(...)                                  ← from your BRIEF
#   cinema_setup(P, samples=64, agx_look="AgX - Medium High Contrast")
#   light_setup(P, hero_objects, "golden-rim")              ← lighting setup name from the playbook
#   make_emissive(obj, P["accent"]["linear"], 8)            ← the 1-3 focal lights only
#   cam = direct_camera(hero_objects, SHOTS, hold=6)        ← same shot schema as the web director (no roll/shake/cut)
#   render_still("raw.png", frame=40) → film_finish("raw.png", "final.png", look="teal-orange", frame="scope")
# Colors: Blender inputs are LINEAR → always pass P[...]["linear"], never ["rgb"].
import bpy, math
from mathutils import Vector

def cinema_setup(P, engine="CYCLES", samples=64, res=(1920, 1080), agx_look="AgX - Medium High Contrast",
                 exposure=0.0, world_strength=0.6, mist=0.0, fps=24):
    s = bpy.context.scene
    s.render.engine = engine                       # 'CYCLES' (quality, works headless on CPU) or 'BLENDER_EEVEE'
    if engine == "CYCLES":
        s.cycles.samples = samples
        s.cycles.use_denoising = True
        s.cycles.device = "CPU"                    # switch to 'GPU' after enabling a device in preferences
    s.render.resolution_x, s.render.resolution_y = res
    s.render.fps = fps
    s.view_settings.view_transform = "AgX"         # filmic highlight roll-off: the base of the film look
    s.view_settings.look = agx_look                # 'AgX - Punchy' (neon/kids) … 'AgX - Low Contrast' (dream/pastel)
    s.view_settings.exposure = exposure
    w = s.world or bpy.data.worlds.new("World"); s.world = w
    w.use_nodes = True
    nt = w.node_tree; bg = nt.nodes.get("Background") or nt.nodes.new("ShaderNodeBackground")
    bg.inputs[0].default_value = (*P["bg"]["linear"], 1); bg.inputs[1].default_value = world_strength
    out = nt.nodes.get("World Output") or nt.nodes.new("ShaderNodeOutputWorld")
    nt.links.new(bg.outputs[0], out.inputs["Surface"])
    if mist > 0:                                   # atmospheric depth (volume scatter); keep 0.002-0.02
        vol = nt.nodes.new("ShaderNodeVolumePrincipled")
        vol.inputs["Density"].default_value = mist
        vol.inputs["Color"].default_value = (*P["fill"]["linear"], 1)
        nt.links.new(vol.outputs[0], out.inputs["Volume"])
    return s

def _bounds(objs):
    pts = [o.matrix_world @ Vector(c) for o in objs for c in o.bound_box]
    lo = Vector((min(p.x for p in pts), min(p.y for p in pts), min(p.z for p in pts)))
    hi = Vector((max(p.x for p in pts), max(p.y for p in pts), max(p.z for p in pts)))
    return (lo + hi) / 2, max((hi - lo).length / 2, 0.01)

def _area(name, color, energy, loc, target, size):
    d = bpy.data.lights.new(name, "AREA"); d.color = color; d.energy = energy; d.size = size
    o = bpy.data.objects.new(name, d); bpy.context.collection.objects.link(o); o.location = loc
    o.rotation_euler = (target - loc).to_track_quat("-Z", "Y").to_euler()
    return o

# Blender is Z-up: az is around Z (0 = front/-Y toward camera side, 90 = +X), el is up from the ground plane.
def _orbit(center, r, az, el, dist):
    a, e = math.radians(az), math.radians(el)
    return center + Vector((math.sin(a) * math.cos(e), -math.cos(a) * math.cos(e), math.sin(e))) * dist

def light_setup(P, objs, setup="golden-rim", power=1.0):
    """Setups match references/art-direction.md §5. Energy scales with subject size."""
    c, r = _bounds(objs); k = power * (r * r) * 120
    S = {  # (az, el, distance×r, energy×k, color key, size×r)
        "golden-rim":   [(-150, 15, 6, 6, "key", 1.5), (30, 20, 6, 1.0, "rim", 3)],
        "rembrandt":    [(-45, 35, 5, 4, "key", 1.2), (60, 10, 6, 0.6, "fill", 3), (170, 25, 5, 2, "rim", 1)],
        "backlit":      [(175, 10, 6, 8, "key", 1.0), (20, 15, 6, 0.3, "fill", 3)],
        "top-noir":     [(0, 85, 4, 7, "key", 0.6)],
        "product":      [(-100, 15, 4, 5, "rim", 0.4), (100, 15, 4, 5, "key", 0.4), (0, 80, 4, 1.2, "fill", 3)],
        "overcast":     [(0, 75, 6, 2.5, "key", 6), (180, 20, 6, 0.8, "fill", 6)],
    }.get(setup, [])
    made = []
    for i, (az, el, dist, en, col, size) in enumerate(S):
        loc = _orbit(c, r, az, el, dist * r)
        made.append(_area(f"{setup}_{i}", P[col]["rgb"], en * k, loc, c, size * r))
    return made

def make_emissive(obj, color_linear, strength=8.0):
    m = bpy.data.materials.new(obj.name + "_glow"); m.use_nodes = True
    b = m.node_tree.nodes.get("Principled BSDF")
    b.inputs["Emission Color"].default_value = (*color_linear, 1); b.inputs["Emission Strength"].default_value = strength
    obj.data.materials.clear(); obj.data.materials.append(m)
    return m

def material(name, color_linear, roughness=0.5, metallic=0.0):
    m = bpy.data.materials.new(name); m.use_nodes = True
    b = m.node_tree.nodes.get("Principled BSDF")
    b.inputs["Base Color"].default_value = (*color_linear, 1); b.inputs["Roughness"].default_value = roughness
    b.inputs["Metallic"].default_value = metallic
    return m

def direct_camera(objs, shots, hold=6.0, fstop=2.8):
    """Auto-framed, keyframed camera moves. SHOT = {az, el, zoom, push, orbit, fov, aim} (same meaning as the web kit)."""
    s = bpy.context.scene; c, r = _bounds(objs)
    cam_d = bpy.data.cameras.new("DirectorCam"); cam = bpy.data.objects.new("DirectorCam", cam_d)
    bpy.context.collection.objects.link(cam); s.camera = cam
    aim = bpy.data.objects.new("CamAim", None); bpy.context.collection.objects.link(aim)
    con = cam.constraints.new("TRACK_TO"); con.target = aim; con.track_axis = "TRACK_NEGATIVE_Z"; con.up_axis = "UP_Y"
    cam_d.dof.use_dof = True; cam_d.dof.focus_object = aim; cam_d.dof.aperture_fstop = fstop
    fps = s.render.fps; f = 1
    ease = lambda x: x * x * (3 - 2 * x)
    for sh in shots:
        o = dict(az=0, el=10, zoom=1, push=0.12, orbit=6, fov=32, aim=(0, 0, 0)); o.update(sh)
        steps = 4
        for j in range(steps + 1):
            k = ease(j / steps); frame = f + round(j / steps * hold * fps)
            dist = (r / math.sin(math.radians(o["fov"]) / 2)) * o["zoom"] * (1 - o["push"] * k)
            look = c + Vector(o["aim"]) * r
            cam.location = _orbit(look, r, o["az"] + o["orbit"] * (k - 0.5), o["el"], dist)
            aim.location = look
            cam_d.angle = math.radians(o["fov"])
            cam.keyframe_insert("location", frame=frame); aim.keyframe_insert("location", frame=frame)
            cam_d.keyframe_insert("lens", frame=frame)
        f += round(hold * fps)
    s.frame_start, s.frame_end = 1, f - 1
    return cam

def render_still(path, frame=1):
    s = bpy.context.scene; s.frame_set(frame)
    s.render.filepath = path; s.render.image_settings.file_format = "PNG"
    bpy.ops.render.render(write_still=True)
    return path

def render_animation(folder):
    """Writes PNG frames; then grade + encode with ffmpeg (see references/adapters/video.md)."""
    s = bpy.context.scene; s.render.filepath = folder.rstrip("/") + "/f_"
    s.render.image_settings.file_format = "PNG"
    bpy.ops.render.render(animation=True)
# ================================= END BLENDER CINEMA KIT =================================
