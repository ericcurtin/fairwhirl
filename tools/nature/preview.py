# SPDX-License-Identifier: Apache-2.0
"""Blender: sunlit previews of the bundle on the GPU (Eevee).
CPU=1 in the environment renders without a GPU.
blender -b -P preview.py -- line OUT.png [lod] name...   | grove OUT.png | ground OUT.png tex | rocks OUT.png name..."""
import json, math, os, random, sys
import bpy
import numpy as np
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import OUT, TMP, load, save

A = sys.argv[sys.argv.index("--") + 1:]
S = None


def scene(w, h, sky="day", sun=(38, 60), samples=24):
    global S
    bpy.ops.wm.read_factory_settings(use_empty=True)
    S = bpy.context.scene
    S.render.engine = "BLENDER_EEVEE_NEXT"
    S.eevee.taa_render_samples = samples
    S.eevee.use_shadows = True
    S.render.resolution_x, S.render.resolution_y = w, h
    if os.environ.get("CPU"):
        S.render.engine = "CYCLES"
        S.cycles.device = "CPU"
        S.cycles.samples, S.cycles.max_bounces, S.cycles.transparent_max_bounces = 16, 3, 48
        S.cycles.use_denoising = False
        S.render.resolution_percentage = 70
    S.view_settings.view_transform = "Khronos PBR Neutral"
    p = f"{TMP}/{sky}_full.png"
    if not os.path.exists(p):
        a = load(f"{OUT}/sky/{sky}_low.jpg")
        save(p, np.concatenate([a, np.ones_like(a) * [0.50, 0.50, 0.42]]))
    W = bpy.data.worlds.new("w")
    S.world = W
    W.use_nodes = True
    t = W.node_tree
    e = t.nodes.new("ShaderNodeTexEnvironment")
    e.image = bpy.data.images.load(p)
    m = t.nodes.new("ShaderNodeMapping")
    c = t.nodes.new("ShaderNodeTexCoord")
    m.inputs["Rotation"].default_value = (0, 0, math.radians(120))
    t.links.new(c.outputs["Generated"], m.inputs[0]); t.links.new(m.outputs[0], e.inputs[0]); t.links.new(e.outputs[0], t.nodes["Background"].inputs[0])
    t.nodes["Background"].inputs[1].default_value = 1.0
    l = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    l.data.energy = 4.2
    l.data.color = (1, 0.95, 0.86)
    l.data.angle = 0.02
    el, az = map(math.radians, sun)
    d = Vector((-math.cos(el) * math.sin(az), math.cos(el) * math.cos(az), -math.sin(el)))
    l.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()
    S.collection.objects.link(l)


def camera(eye, at, fov=40):
    c = bpy.data.objects.new("c", bpy.data.cameras.new("c"))
    c.data.angle = math.radians(fov)
    c.location = eye
    c.rotation_euler = (Vector(at) - Vector(eye)).to_track_quat("-Z", "Y").to_euler()
    c.data.clip_end = 5000
    S.collection.objects.link(c)
    S.camera = c


def fix_leaf(m):
    """As the game shades leaves: no normal flip on back faces, vertex B as occlusion, some light through the leaf."""
    t = m.node_tree
    img = next((n for n in t.nodes if n.type == "TEX_IMAGE" and n.outputs[0].links and "ormal" not in n.image.name and "_n." not in n.image.name), None)
    nrm = next((n for n in t.nodes if n.type == "NORMAL_MAP"), None)
    leaf = m.name.startswith("leaves")
    out = next(n for n in t.nodes if n.type == "OUTPUT_MATERIAL")
    b = t.nodes.new("ShaderNodeBsdfPrincipled")
    b.inputs["Roughness"].default_value = 0.75
    b.inputs["Specular IOR Level"].default_value = 0.25
    a = t.nodes.new("ShaderNodeVertexColor")
    a.layer_name = "Color"
    s = t.nodes.new("ShaderNodeSeparateColor")
    r = t.nodes.new("ShaderNodeMapRange")
    r.inputs["To Min"].default_value = 0.22
    v = t.nodes.new("ShaderNodeVectorMath"); v.operation = "SCALE"
    L = t.links.new
    L(a.outputs[0], s.inputs[0]); L(s.outputs[2], r.inputs[0]); L(img.outputs[0], v.inputs[0]); L(r.outputs[0], v.inputs["Scale"]); L(v.outputs[0], b.inputs["Base Color"])
    if not leaf:
        if nrm:
            L(nrm.outputs[0], b.inputs["Normal"])
        L(b.outputs[0], out.inputs[0])
        return
    g = t.nodes.new("ShaderNodeNewGeometry")
    k = t.nodes.new("ShaderNodeMath"); k.operation = "MULTIPLY_ADD"; k.inputs[1].default_value = -2; k.inputs[2].default_value = 1
    n = t.nodes.new("ShaderNodeVectorMath"); n.operation = "SCALE"
    L(g.outputs["Backfacing"], k.inputs[0]); L(g.outputs["Normal"], n.inputs[0]); L(k.outputs[0], n.inputs["Scale"]); L(n.outputs[0], b.inputs["Normal"])
    tr = t.nodes.new("ShaderNodeBsdfTranslucent"); L(v.outputs[0], tr.inputs[0]); L(n.outputs[0], tr.inputs[1])
    ad = t.nodes.new("ShaderNodeMixShader"); ad.inputs[0].default_value = 0.22
    L(b.outputs[0], ad.inputs[1]); L(tr.outputs[0], ad.inputs[2])
    tp = t.nodes.new("ShaderNodeBsdfTransparent")
    c = t.nodes.new("ShaderNodeMath"); c.operation = "GREATER_THAN"; c.inputs[1].default_value = 0.45
    mx = t.nodes.new("ShaderNodeMixShader")
    L(img.outputs[1], c.inputs[0]); L(c.outputs[0], mx.inputs[0]); L(tp.outputs[0], mx.inputs[1]); L(ad.outputs[0], mx.inputs[2]); L(mx.outputs[0], out.inputs[0])


LIB = {}


def lib(name, lod=0, d="plants"):
    k = (name, lod)
    if k not in LIB:
        old = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=f"{OUT}/{d}/{name}.glb")
        new = [o for o in bpy.data.objects if o not in old]
        me = {}
        for o in new:
            if o.type == "MESH":
                me[int(o.name.split(".")[0][3:])] = o.data
        for m in {s.material for o in new if o.type == "MESH" for s in o.material_slots}:
            if d == "plants":
                fix_leaf(m)
        for o in new:
            bpy.data.objects.remove(o)
        for l, x in me.items():
            LIB[(name, l)] = x
    return LIB[k]


def put(name, x, y, rot=0, s=1, lod=0, z=0, d="plants"):
    o = bpy.data.objects.new(name, lib(name, lod, d))
    # mesh data keeps the importer's Z up
    o.location, o.rotation_euler, o.scale = (x, y, z), (0, 0, rot), (s, s, s)
    S.collection.objects.link(o)
    return o


def ground_mat(name, tile):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    t = m.node_tree
    b = t.nodes["Principled BSDF"]
    co, mp = t.nodes.new("ShaderNodeTexCoord"), t.nodes.new("ShaderNodeMapping")
    mp.inputs["Scale"].default_value = (1 / tile,) * 3
    c, n, r = (t.nodes.new("ShaderNodeTexImage") for _ in range(3))
    for q, s, cs in ((c, "c", "sRGB"), (n, "n", "Non-Color"), (r, "r", "Non-Color")):
        q.image = bpy.data.images.load(f"{OUT}/ground/{name}_{s}.jpg")
        q.image.colorspace_settings.name = cs
        t.links.new(mp.outputs[0], q.inputs[0])
    t.links.new(co.outputs["Object"], mp.inputs[0])
    nm = t.nodes.new("ShaderNodeNormalMap")
    sp = t.nodes.new("ShaderNodeSeparateColor")
    v = t.nodes.new("ShaderNodeVectorMath"); v.operation = "SCALE"
    t.links.new(r.outputs[0], sp.inputs[0]); t.links.new(sp.outputs[1], b.inputs["Roughness"])
    t.links.new(c.outputs[0], v.inputs[0]); t.links.new(sp.outputs[0], v.inputs["Scale"])
    t.links.new(v.outputs[0], b.inputs["Base Color"]); t.links.new(n.outputs[0], nm.inputs[1]); t.links.new(nm.outputs[0], b.inputs["Normal"])
    return m


def plane(mat, size=400, x0=None, x1=None):
    x0, x1 = (-size, size) if x0 is None else (x0, x1)
    me = bpy.data.meshes.new("g")
    me.from_pydata([(x0, -size, 0), (x1, -size, 0), (x1, size, 0), (x0, size, 0)], [], [(0, 1, 2, 3)])
    me.uv_layers.new()
    me.materials.append(mat)
    o = bpy.data.objects.new("g", me)
    S.collection.objects.link(o)


def render(p):
    os.makedirs(os.path.dirname(p), exist_ok=True)
    S.render.filepath = p
    bpy.ops.render.render(write_still=True)


def info():
    from glob import glob
    out = {}
    for f in sorted(glob(f"{OUT}/plants/plants*.json")):
        out.update(json.load(open(f))["plants"])
    return out


def line(out, names, lod=None):
    I = info()
    scene(1800, 900)
    J = json.load(open(f"{OUT}/ground/ground.json"))
    plane(ground_mat("fairway", J["fairway"]["tile_m"]))
    x, items, top = 0, [], 1
    for n in names:
        i = I[n]
        w = i["crown_radius"] * 2 * 1.12 + 0.1
        items.append((n, x + w / 2)); x += w
        top = max(top, i["height"])
    for n, p in items:
        put(n, p - x / 2, 0, 0.6, lod=lod or 0)
    f = math.radians(38)
    dist = max(x / 2 * 1.04 / math.tan(f / 2), top * 0.62 / math.tan(f / 4)) 
    dist = max(x * 0.52 / math.tan(f / 2), top * 1.12 / 2 / math.tan(f / 2) * 2)
    camera((0, -dist - 1, max(top * 0.35, 0.8)), (0, 0, top * 0.47), 38)
    render(out)


def grove(out):
    I = info()
    scene(1920, 1080)
    J = json.load(open(f"{OUT}/ground/ground.json"))
    plane(ground_mat("fairway", J["fairway"]["tile_m"]))
    r = random.Random(4)
    big = [n for n in I if I[n]["kind"] in ("tree", "palm")]
    small = [n for n in I if I[n]["kind"] == "shrub"]
    for k in range(120):
        d = 26 + 80 * r.random() ** 0.8
        a = r.uniform(-0.62, 0.62)
        put(r.choice(big), d * math.sin(a), d * math.cos(a), r.random() * 6, r.uniform(0.85, 1.1), lod=0 if d < 60 else 1)
    for k in range(70):
        d = 19 + 14 * r.random()
        a = r.uniform(-0.6, 0.6)
        if abs(a) > 0.1:
            put(r.choice(small), d * math.sin(a), d * math.cos(a), r.random() * 6, r.uniform(0.85, 1.15))
    camera((0, 0, 2.2), (0, 40, 4.6), 55)
    render(out)


def ground(out, names):
    scene(1600, 900)
    J = json.load(open(f"{OUT}/ground/ground.json"))
    w = 7.0
    for i, n in enumerate(names):
        x = (i - len(names) / 2) * w
        plane(ground_mat(n, J[n]["tile_m"]), 300, x if i else -300, x + w if i < len(names) - 1 else 300)
    camera((0, -9, 1.7), (0, 8, 0), 60)
    render(out)


def rocks(out, names):
    I = json.load(open(f"{OUT}/rocks/rocks.json"))["rocks"]
    scene(1800, 900)
    J = json.load(open(f"{OUT}/ground/ground.json"))
    plane(ground_mat("beach", J["beach"]["tile_m"]))
    x, items, top = 0, [], 0.5
    for n in names:
        w = I[n]["size"][0] * 1.15 + 0.2
        items.append((n, x + w / 2)); x += w
        top = max(top, I[n]["size"][1])
    for n, p in items:
        put(n, p - x / 2, 0, 0, d="rocks")
    f = math.radians(38)
    dist = max(x * 0.52 / math.tan(f / 2), top * 1.15 / math.tan(f / 2))
    camera((0, -dist - top * 0.3, top * 0.6 + 0.4), (0, 0, top * 0.42), 38)
    render(out)


def turf(out):
    """Grass tufts at the player's feet."""
    scene(1600, 900)
    J = json.load(open(f"{OUT}/ground/ground.json"))
    plane(ground_mat("rough", J["rough"]["tile_m"]))
    r = random.Random(2)
    for _ in range(5200):
        d = 0.8 + 9 * r.random() ** 1.3
        a = r.uniform(-0.75, 0.75)
        put(r.choice(["grass_tuft_a", "grass_tuft_b"]), d * math.sin(a), d * math.cos(a), r.random() * 6, r.uniform(0.7, 1.2))
    put("drygrass_a", 1.8, 6); put("reeds_a", -3, 9); put("reeds_b", 3.6, 9)
    camera((0, -0.4, 1.1), (0, 4, 0.2), 55)
    render(out)


def cliff(out, name="rock", lod=0):
    """A tall plain face with the tiling texture, as the worst case."""
    scene(1600, 900)
    J = json.load(open(f"{OUT}/ground/ground.json"))
    me = bpy.data.meshes.new("w")
    me.from_pydata([(-60, 0, -1), (60, 0, -1), (60, 8, 34), (-60, 8, 34)], [], [(0, 1, 2, 3)])
    u = me.uv_layers.new()
    for i, c in enumerate(((-60, 0), (60, 0), (60, 35), (-60, 35))):
        u.data[i].uv = c
    m = ground_mat(name, J[name]["tile_m"])
    t = m.node_tree
    co = next(n for n in t.nodes if n.type == "TEX_COORD")
    mp = next(n for n in t.nodes if n.type == "MAPPING")
    t.links.new(co.outputs["UV"], mp.inputs[0])
    me.materials.append(m)
    S.collection.objects.link(bpy.data.objects.new("w", me))
    plane(ground_mat("beach", 4))
    camera((-6, -48, 5), (0, 0, 15), 55)
    render(out)


if A[0] == "cliff":
    cliff(A[1])
elif A[0] == "turf":
    turf(A[1])
elif A[0] == "line":
    lod = int(A[2]) if A[2].isdigit() else None
    line(A[1], A[2:] if lod is None else A[3:], lod)
elif A[0] == "grove":
    grove(A[1])
elif A[0] == "ground":
    ground(A[1], A[2:])
elif A[0] == "rocks":
    rocks(A[1], A[2:])
