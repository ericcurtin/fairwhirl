# SPDX-License-Identifier: Apache-2.0
"""Small polygon kit used by the village and prop scripts (run inside Blender). Z is up, the front faces -Y (glTF +Z)."""
import bpy, json, math, random
import numpy as np
from mathutils import Vector, Matrix, noise
from mathutils.bvhtree import BVHTree

V = Vector; pi = math.pi
TEX = "/tmp/tex/"; SIZE = ""; ATLAS = {}; COL = {}
TILE = {"stucco": 3.0, "roof": 4.0, "stone": 2.4, "rubble": 2.4, "block": 2.6, "cobble": 2.4, "tilefloor": 2.4, "dome": 3.0, "hill": 16.0}   # metres per repeat

def setup(tex, colours, size=""):
    global TEX, SIZE, ATLAS, COL
    TEX, SIZE = tex, size; ATLAS = json.load(open(tex + "atlas.json")); COL = json.load(open(colours))

def lin(h):
    c = [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return [(x / 12.92 if x <= .04045 else ((x + .055) / 1.055) ** 2.4) for x in c] + [1.0]
def T(x=0, y=0, z=0): return Matrix.Translation((x, y, z))
def R(a, ax="Z"): return Matrix.Rotation(a, 4, ax)
def S(x, y=None, z=None): return Matrix.Diagonal((x, x if y is None else y, x if z is None else z, 1))

class Geo:
    """Collects polygons as (points, uvs, material, normals). Tiled materials keep their uvs in metres."""
    tiny = False                                        # with far: thinner shutters and sills, for whole towns from 150 m
    fine = False                                        # with far: keeps thin and colourful parts, for one building from 150 m
    def __init__(g, seed=1, far=False): g.p = []; g.m = [Matrix()]; g.rng = random.Random(seed); g.far = far
    def push(g, m): g.m.append(g.m[-1] @ m); return g
    def __enter__(g): return g
    def __exit__(g, *a): g.m.pop()
    def poly(g, pts, mat, uv=None, nrm=None):
        pts = [V(p) for p in pts]; M = g.m[-1]
        if uv is None: uv = g.planar(pts) if mat.split(":")[0] in TILE else g.box01(pts)
        w = [M @ p for p in pts]; q = M.to_3x3()
        if M.determinant() < 0: w.reverse(); uv = list(uv)[::-1]; nrm = nrm and list(nrm)[::-1]
        g.p.append((w, [tuple(u) for u in uv], mat, [(q @ V(n)).normalized() for n in nrm] if nrm else None))
    @staticmethod
    def normal(p):
        n = V((0, 0, 0))
        for i in range(len(p)): a, b = p[i], p[(i + 1) % len(p)]; n += V(((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y)))
        return n.normalized() if n.length > 1e-12 else V((0, 0, 1))
    def planar(g, p):
        n = g.normal(p)
        if abs(n.z) > .9: return [(q.x, q.y) for q in p]
        u = V((-n.y, n.x, 0)).normalized(); w = n.cross(u); return [(q.dot(u), q.dot(w)) for q in p]
    def box01(g, p):
        if len(p) == 4: return [(0, 0), (1, 0), (1, 1), (0, 1)]
        u = g.planar(p); a = [min(q[i] for q in u) for i in (0, 1)]; b = [max(q[i] for q in u) for i in (0, 1)]
        return [((q[0] - a[0]) / max(b[0] - a[0], 1e-6), (q[1] - a[1]) / max(b[1] - a[1], 1e-6)) for q in u]
    def quad(g, a, b, c, d, mat, uv=None, nrm=None): g.poly([a, b, c, d], mat, uv, nrm)
    def box(g, x0, y0, z0, x1, y1, z1, mat, bevel=0, skip="", front=None):
        """Faces: f -y, b +y, l -x, r +x, t +z, d -z. front = other material for f."""
        c = lambda i, j, k: V(((x0, x1)[i], (y0, y1)[j], (z0, z1)[k]))
        F = {"f": ((0, 0, 0), (1, 0, 0), (1, 0, 1), (0, 0, 1)), "b": ((1, 1, 0), (0, 1, 0), (0, 1, 1), (1, 1, 1)), "l": ((0, 1, 0), (0, 0, 0), (0, 0, 1), (0, 1, 1)),
             "r": ((1, 0, 0), (1, 1, 0), (1, 1, 1), (1, 0, 1)), "t": ((0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)), "d": ((0, 1, 0), (1, 1, 0), (1, 0, 0), (0, 0, 0))}
        if g.far: bevel = 0
        if not bevel:
            for k, f in F.items():
                if k not in skip: g.poly([c(*i) for i in f], front if front and k == "f" else mat)
            return
        b = min(bevel, (x1 - x0) * .45, (y1 - y0) * .45, (z1 - z0) * .45); N = {"f": (0, -1, 0), "b": (0, 1, 0), "l": (-1, 0, 0), "r": (1, 0, 0), "t": (0, 0, 1), "d": (0, 0, -1)}
        def ins(i, k):                                  # corner i pulled in, staying on face k
            q = c(*i)
            for ax in range(3):
                if not N[k][ax]: q[ax] += b if i[ax] == 0 else -b
            return q
        for k, f in F.items():
            if k not in skip: g.poly([ins(i, k) for i in f], front if front and k == "f" else mat, nrm=[N[k]] * 4)
        ks = list(F)
        for i, k in enumerate(ks):
            for l in ks[i + 1:]:
                e = [q for q in F[k] if q in F[l]]
                if len(e) != 2 or (k in skip and l in skip): continue
                a, d = e; pts = [ins(a, k), ins(d, k), ins(d, l), ins(a, l)]; nn = [N[k], N[k], N[l], N[l]]
                if g.normal(pts).dot(V(N[k]) + V(N[l])) < 0: pts.reverse(); nn.reverse()
                g.poly(pts, mat, nrm=nn)
        for i in ((a, d, e) for a in (0, 1) for d in (0, 1) for e in (0, 1)):
            fs = ["lr"[i[0]], "fb"[i[1]], "dt"[i[2]]]; pts = [ins(i, k) for k in fs]; nn = [N[k] for k in fs]
            if any(k in skip for k in fs): continue
            if g.normal(pts).dot(V(nn[0]) + V(nn[1]) + V(nn[2])) < 0: pts.reverse(); nn.reverse()
            g.poly(pts, mat, nrm=nn)
    def lathe(g, prof, seg, mat, a0=0, a1=2 * pi, sharp=35, mats=None, uvs=None, rfun=None):
        """prof: (radius, z) from bottom to top. Uv in metres, or 0..1 for painted cells."""
        n = len(prof); sn = []
        for i in range(n - 1): dr, dz = prof[i + 1][0] - prof[i][0], prof[i + 1][1] - prof[i][1]; L = math.hypot(dr, dz) or 1; sn.append((dz / L, -dr / L))
        def nr(i, j):                                   # profile normal at end j of span i
            k = i - 1 if j == 0 else i + 1
            if 0 <= k < n - 1 and sn[i][0] * sn[k][0] + sn[i][1] * sn[k][1] > math.cos(math.radians(sharp)): a, b = sn[i][0] + sn[k][0], sn[i][1] + sn[k][1]; L = math.hypot(a, b); return a / L, b / L
            return sn[i]
        L = [0]
        for i in range(n - 1): L.append(L[-1] + math.hypot(prof[i + 1][0] - prof[i][0], prof[i + 1][1] - prof[i][1]))
        rm = max(p[0] for p in prof)
        for i in range(n - 1):
            m = mats[i] if mats else mat; tiled = m.split(":")[0] in TILE
            for s in range(seg):
                t0, t1 = a0 + (a1 - a0) * s / seg, a0 + (a1 - a0) * (s + 1) / seg
                P = lambda r, z, t: V((r * math.sin(t), -r * math.cos(t), z)) if not rfun else V((rfun(r, t, z) * math.sin(t), -rfun(r, t, z) * math.cos(t), z))
                NN = lambda q, t: (q[0] * math.sin(t), -q[0] * math.cos(t), q[1])
                (r0, z0), (r1, z1) = prof[i], prof[i + 1]; n0, n1 = nr(i, 0), nr(i, 1)
                if tiled: rep = max(1, round(rm * (a1 - a0) / TILE[m.split(":")[0]])) * TILE[m.split(":")[0]]; u0, u1, v0, v1 = rep * s / seg, rep * (s + 1) / seg, L[i], L[i + 1]
                elif uvs: u0, u1, v0, v1 = s / seg, (s + 1) / seg, uvs[i], uvs[i + 1]
                else: u0, u1, v0, v1 = .1, .9, .1, .9
                pts = [P(r0, z0, t0), P(r0, z0, t1), P(r1, z1, t1), P(r1, z1, t0)]; uv = [(u0, v0), (u1, v0), (u1, v1), (u0, v1)]; nn = [NN(n0, t0), NN(n0, t1), NN(n1, t1), NN(n1, t0)]
                if r0 < 1e-6: pts, uv, nn = pts[1:], uv[1:], nn[1:]
                elif r1 < 1e-6: pts, uv, nn = pts[:3], uv[:3], nn[:3]
                g.poly(pts, m, uv, nn)
    def tube(g, a, b, r, mat, seg=6, r2=None, caps=True, uv=None):
        a, b = V(a), V(b); d = b - a; q = d.to_track_quat("Z", "Y").to_matrix().to_4x4(); r2 = r if r2 is None else r2; L = d.length
        prof = [(r, 0), (r2, L)]
        if caps: prof = [(0, 0)] + prof + [(0, L)]
        with g.push(Matrix.Translation(a) @ q): g.lathe(prof, seg, mat, uvs=uv)
    def path(g, pts, r, mat, seg=6, caps=True, rs=None):
        """Smooth tube through points."""
        P = [V(p) for p in pts]; n = len(P); tang = [(P[min(i + 1, n - 1)] - P[max(i - 1, 0)]).normalized() for i in range(n)]
        up = V((0, 0, 1)) if abs(tang[0].z) < .9 else V((1, 0, 0)); rings = []; x = up.cross(tang[0]).normalized(); L = 0
        for i in range(n):
            x = (x - tang[i] * x.dot(tang[i])).normalized(); y = tang[i].cross(x); rr = rs[i] if rs else r
            if i: L += (P[i] - P[i - 1]).length
            rings.append(([P[i] + (x * math.cos(t) + y * math.sin(t)) * rr for t in (2 * pi * k / seg for k in range(seg))], [x * math.cos(t) + y * math.sin(t) for t in (2 * pi * k / seg for k in range(seg))], L))
        for i in range(n - 1):
            (p0, n0, l0), (p1, n1, l1) = rings[i], rings[i + 1]
            for k in range(seg): j = (k + 1) % seg; g.poly([p0[k], p0[j], p1[j], p1[k]], mat, None if mat.split(":")[0] not in TILE else [(k / seg, l0), ((k + 1) / seg, l0), ((k + 1) / seg, l1), (k / seg, l1)], [n0[k], n0[j], n1[j], n1[k]])
        if caps: g.poly(rings[0][0][::-1], mat); g.poly(rings[-1][0], mat)
    def blob(g, c, r, mat, sub=1, amp=.18, squash=1, seed=0):
        import bmesh
        b = bmesh.new(); bmesh.ops.create_icosphere(b, subdivisions=sub, radius=1); c = V(c); pos = {}
        for v in b.verts: d = v.co.normalized(); pos[v.index] = c + V((d.x, d.y, d.z * squash)) * r * (1 + amp * noise.noise(d * 2.3 + V((seed * 7.1, 0, 0))) * 2)
        for f in b.faces:
            uv = [(.5 + .48 * v.co.x, .5 + .48 * v.co.z) for v in f.verts]; g.poly([pos[v.index] for v in f.verts], mat, uv, [v.co.normalized() for v in f.verts])
        b.free()
    def card(g, c, n, size, mat, roll=0, centre=None):
        """Foliage card. Normals point away from centre so clumps shade softly."""
        c, n = V(c), V(n).normalized(); u = (V((0, 0, 1)).cross(n) if abs(n.z) < .95 else V((1, 0, 0))).normalized(); w = n.cross(u); u, w = u * math.cos(roll) + w * math.sin(roll), w * math.cos(roll) - u * math.sin(roll)
        p = [c + (u * a + w * b) * size / 2 for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]; k = V(centre) if centre is not None else c - n
        g.poly(p, mat, [(0, 0), (1, 0), (1, 1), (0, 1)], [((q - k).normalized() + n * .5 + V((0, 0, .35))).normalized() for q in p])
    def clump(g, c, rx, ry, rz, n, size, mat):
        c = V(c)
        for _ in range(n):
            d = V((g.rng.gauss(0, 1), g.rng.gauss(0, 1), g.rng.gauss(0, 1) + .25)).normalized(); p = c + V((d.x * rx, d.y * ry, d.z * rz)) * g.rng.uniform(.55, 1)
            g.card(p, d + V((g.rng.uniform(-.4, .4), g.rng.uniform(-.7, .1), g.rng.uniform(-.2, .5))), size * g.rng.uniform(.75, 1.2), mat, g.rng.uniform(0, 6.28), c - V((0, 0, rz * .6)))

# ---------- far atlas ----------
def clip(pl, ax, lim, keep):
    """Clips (p, uv, n) corners against uv[ax] = lim. keep +1 keeps the upper side."""
    out = []
    for i in range(len(pl)):
        a, b = pl[i], pl[(i + 1) % len(pl)]; da, db = (a[1][ax] - lim) * keep, (b[1][ax] - lim) * keep
        if da >= -1e-9: out.append(a)
        if (da > 1e-9 and db < -1e-9) or (da < -1e-9 and db > 1e-9):
            t = da / (da - db); out.append((a[0].lerp(b[0], t), tuple(a[1][k] + (b[1][k] - a[1][k]) * t for k in (0, 1)), a[2].lerp(b[2], t).normalized() if a[2] else None))
    return out
def to_atlas(polys, S=2048, roof2=None):
    """Turns tiled uvs into atlas uvs, cutting faces at tile borders."""
    out = []; far = ATLAS["far"]
    for pts, uv, mat, nn in polys:
        k = mat.split(":")[0]
        if k in TILE:
            key = mat if mat in far else k if k in far else "stucco:terracotta" if mat == "stucco:red" else "stone"; x, y, w, h = far[key]; t = TILE[k] * (2 if k in ("stucco", "rubble") else 1)
            pl = [(p, (u[0] / t, u[1] / t), n) for p, u, n in zip(pts, uv, nn or [None] * len(pts))]
            u0, u1 = (min(q[1][0] for q in pl), max(q[1][0] for q in pl)); v0, v1 = (min(q[1][1] for q in pl), max(q[1][1] for q in pl))
            if u1 - u0 <= 1.001 and k != "hill": iu = [u0]                # fits: slide instead of cutting
            else: iu = [math.floor(u0 + 1e-6) + i for i in range(math.ceil(u1 - 1e-6) - math.floor(u0 + 1e-6))]
            if v1 - v0 <= 1.001 and k != "hill": iv = [v0]
            else: iv = [math.floor(v0 + 1e-6) + i for i in range(math.ceil(v1 - 1e-6) - math.floor(v0 + 1e-6))]
            for a in iu:
                for b in iv:
                    q = pl
                    if len(iu) > 1: q = clip(clip(q, 0, a, 1), 0, a + 1, -1)
                    if len(iv) > 1 and q: q = clip(clip(q, 1, b, 1), 1, b + 1, -1)
                    if len(q) < 3: continue
                    e = 3 / w; f = lambda t0: e + min(max(t0, 0), 1) * (1 - 2 * e)
                    out.append(([c[0] for c in q], [((x + f(c[1][0] - a) * w) / S, 1 - (y + (1 - f(c[1][1] - b)) * h) / S) for c in q], "far", [c[2] for c in q] if q[0][2] else None))
        else:
            x, y, w, h = ATLAS["paint"][mat.split(":")[1]]; e = 2 / w
            out.append((pts, [((x + (e + u * (1 - 2 * e)) * w) / S, 1 - (y + (1 - (e + v * (1 - 2 * e))) * h) / S) for u, v in uv], "far", nn))
    return out

# ---------- materials, mesh, bake, export ----------
_img = {}
def image(n, data=False):
    if n not in _img: _img[n] = bpy.data.images.load(TEX + n); _img[n].colorspace_settings.name = "Non-Color" if data else "sRGB"
    return _img[n]
def material(name, base=None, tint=None, nor=None, orm=None, rough=.8, metal=0.0, alpha=False, emit=None, nstr=1.0, ds=False):
    m = bpy.data.materials.get(name)
    if m: return m
    m = bpy.data.materials.new(name); m.use_nodes = True; nt = m.node_tree; p = nt.nodes["Principled BSDF"]; L = nt.links.new; m.use_backface_culling = not (alpha or ds)
    p.inputs["Roughness"].default_value = rough; p.inputs["Metallic"].default_value = metal
    if tint: p.inputs["Base Color"].default_value = tint
    if base:
        t = nt.nodes.new("ShaderNodeTexImage"); t.image = image(base)
        if tint: x = nt.nodes.new("ShaderNodeMix"); x.data_type = "RGBA"; x.blend_type = "MULTIPLY"; x.inputs[0].default_value = 1; L(t.outputs[0], x.inputs[6]); x.inputs[7].default_value = tint; L(x.outputs[2], p.inputs["Base Color"])
        else: L(t.outputs[0], p.inputs["Base Color"])
        if alpha: r = nt.nodes.new("ShaderNodeMath"); r.operation = "ROUND"; L(t.outputs[1], r.inputs[0]); L(r.outputs[0], p.inputs["Alpha"]); m.blend_method = "CLIP"
    if nor: t = nt.nodes.new("ShaderNodeTexImage"); t.image = image(nor, True); n = nt.nodes.new("ShaderNodeNormalMap"); n.inputs[0].default_value = nstr; L(t.outputs[0], n.inputs[1]); L(n.outputs[0], p.inputs["Normal"])
    if orm: t = nt.nodes.new("ShaderNodeTexImage"); t.image = image(orm, True); s = nt.nodes.new("ShaderNodeSeparateColor"); L(t.outputs[0], s.inputs[0]); L(s.outputs[1], p.inputs["Roughness"]); L(s.outputs[2], p.inputs["Metallic"])
    if emit: p.inputs["Emission Color"].default_value = emit; p.inputs["Emission Strength"].default_value = 1
    return m
CUSTOM = {}                                             # extra materials by name: function returning a material
def mat_for(key):
    k, _, a = key.partition(":")
    if key in CUSTOM: return CUSTOM[key]()
    if k == "stucco": return material("stucco_" + a, f"stucco_c{SIZE}.jpg", lin(COL[a]), f"stucco_n{SIZE}.jpg", rough=.92, nstr=.6)
    if k == "roof": return material("roof_tiles", f"roof_c{SIZE}.jpg", None, f"roof_n{SIZE}.jpg", rough=.85)
    if k == "dome": return material("dome_tiles", "dome_c.jpg", None, "dome_n.jpg", rough=.3)
    if k == "paint": return material("paint", "paint_c.jpg", None, "paint_n.jpg", "paint_r.jpg")
    if k == "leaf": return material("leaf", "leaf_c.png", rough=.75, alpha=True)
    if k == "far": return material("village_far", "far_c.jpg", None, "far_n.jpg", "far_r.jpg")
    return material(k, f"{k}_c{SIZE}.jpg", None, f"{k}_n{SIZE}.jpg", rough=.9)

def mesh(name, polys, ao=2.5, rays=48, ground=True, ao_floor=.38, shadow=None, col=None):
    """Builds a mesh object with split normals, one uv map and grey ambient occlusion in the vertex colour."""
    vs, fs, mi, uvs, nn, keys = [], [], [], [], [], {}; idx = {}; tints = []
    for pts, uv, mat, nrm in polys:
        mat, _, tint = mat.partition("*")               # name*rrggbb: this face in another colour
        gk = "paint" if mat.startswith("paint:") else "leaf" if mat.startswith("leaf:") else mat
        if (gk in ("paint", "leaf")):
            S = (1024, 1024) if gk == "paint" else (1024, 512); x, y, w, h = ATLAS[gk][mat.split(":")[1]]; e = 2.5 / w
            uv = [((x + (e + min(max(u, 0), 1) * (1 - 2 * e)) * w) / S[0], 1 - (y + (1 - (e + min(max(v, 0), 1) * (1 - 2 * e))) * h) / S[1]) for u, v in uv]
        elif gk.split(":")[0] in TILE: t = TILE[gk.split(":")[0]]; uv = [(u / t, v / t) for u, v in uv]
        fn = nrm or [Geo.normal(pts)] * len(pts); f = []
        for p in pts:
            k = (round(p.x, 5), round(p.y, 5), round(p.z, 5))
            if k not in idx: idx[k] = len(vs); vs.append(p)
            f.append(idx[k])
        if len(set(f)) < 3: continue
        if len(set(f)) < len(f):                        # drop repeated corners
            keep = [i for i in range(len(f)) if f[i] != f[i - 1]]; f, uv, fn = [f[i] for i in keep], [uv[i] for i in keep], [fn[i] for i in keep]
            if len(set(f)) < len(f): continue
        fs.append(f); uvs += uv; nn += fn; tints += [lin(tint)[:3] if tint else (1, 1, 1)] * len(f); mi.append(keys.setdefault(gk, len(keys)))
    me = bpy.data.meshes.new(name); me.from_pydata(vs, [], fs); 
    for k in keys: me.materials.append(mat_for(k))
    me.polygons.foreach_set("material_index", mi); me.polygons.foreach_set("use_smooth", [True] * len(fs))
    ul = me.uv_layers.new(name="UVMap"); ul.data.foreach_set("uv", np.array(uvs, np.float32).ravel())
    # occlusion: rays against the mesh itself and the ground
    leafy = [k for k in keys if k == "leaf"]; li = keys.get("leaf", -1)
    solid = [f for f, m in zip(fs, mi) if m != li]; wm = {i for k, i in keys.items() if k.split(":")[0] in TILE}; bulk = [f for f, m in zip(fs, mi) if m in wm]
    sv, sf = [tuple(v) for v in vs], [tuple(f) for f in solid]
    if shadow: o = len(sv); sv += [tuple(v) for v in shadow[0]]; sf += [tuple(i + o for i in f) for f in shadow[1]]
    if ground: o = len(sv); sv += [(-200, -200, 0), (200, -200, 0), (200, 200, 0), (-200, 200, 0)]; sf.append((o, o + 1, o + 2, o + 3))
    bv = BVHTree.FromPolygons(sv, sf) if sf else None; bw = BVHTree.FromPolygons(sv, [tuple(f) for f in bulk] + sf[len(solid):]) if bulk else bv; rs = random.Random(5); dirs = []
    for i in range(rays): z = math.sqrt((i + .5) / rays); a = i * 2.39996; r = math.sqrt(1 - z * z); dirs.append(V((r * math.cos(a), r * math.sin(a), z)))
    cache = {}; cols = np.ones((len(nn), 4), np.float32); li_ = 0
    for f, m in zip(fs, mi):
        c = sum((vs[i] for i in f), V((0, 0, 0))) / len(f)
        for i in f:
            n = V(nn[li_]); k = (i, m in wm, round(n.x, 1), round(n.y, 1), round(n.z, 1))
            if k not in cache:
                if not bv: cache[k] = 1
                else:
                    q = n.to_track_quat("Z", "Y"); e = c - vs[i]; o = vs[i] + n * .02 + e * min(.3, .5 / max(e.length, 1e-6)); hit = 0
                    for d in dirs:
                        h = (bw if m in wm else bv).ray_cast(o, q @ d, ao)   # walls ignore shutters and pots, which would smear
                        if h[0] is not None: hit += 1 - (h[3] / ao) ** 1.5 * .6
                    cache[k] = max(ao_floor, 1 - hit / rays * .95)
            cols[li_, :3] = cache[k]; li_ += 1
    cols[:, :3] *= np.array(tints, np.float32)
    if col is not None: cols[:, :3] *= col
    ca = me.color_attributes.new("Color", "BYTE_COLOR", "CORNER"); lin_ = cols.copy(); ca.data.foreach_set("color", lin_.ravel())
    me.normals_split_custom_set([tuple(n) for n in nn]); me.validate(clean_customdata=False)
    ob = bpy.data.objects.new(name, me); bpy.context.scene.collection.objects.link(ob); return ob

def seen(polys, rays=220):
    """The faces that can be seen from outside, from well below up to steep views."""
    vs, fs = [], []
    leafy = lambda p: p[2].startswith("leaf")
    for p in polys:
        if not leafy(p): fs.append(range(len(vs), len(vs) + len(p[0]))); vs += p[0]
    bv = BVHTree.FromPolygons(vs, [list(f) for f in fs]); dirs = []
    for i in range(rays): z = -.75 + 1.72 * (i + .5) / rays; a = i * 2.39996; r = math.sqrt(1 - z * z); dirs.append(V((r * math.cos(a), r * math.sin(a), z)))
    def open_(p):
        n = Geo.normal(p[0]); c = sum(p[0], V((0, 0, 0))) / len(p[0])
        if leafy(p) or any(abs((x - c).dot(n)) > .002 for x in p[0]): return True   # the test needs flat faces
        for q in [c] + [c.lerp(x, .94) for x in p[0]] + [c.lerp((a + b) / 2, .94) for a, b in zip(p[0], p[0][1:] + p[0][:1])]:
            for d in dirs:
                if n.dot(d) > .01 and bv.ray_cast(q + n * .004, d)[0] is None: return True
        return False
    return [p for p in polys if open_(p)]
def tris(ob): return sum(len(p.vertices) - 2 for p in ob.data.polygons)
def clear():
    for o in list(bpy.data.objects): bpy.data.objects.remove(o)
    for c in (bpy.data.meshes, bpy.data.materials, bpy.data.images):
        for x in list(c): c.remove(x)
    _img.clear()
def export(path, obs, scenes=False):
    for o in bpy.data.objects: o.select_set(o in obs or any(p in obs for p in parents(o)))
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=not scenes, export_yup=True, export_apply=False, export_animations=False, export_tangents=False, export_image_format="AUTO", export_vertex_color="ACTIVE", export_all_vertex_colors=False, export_attributes=False, use_active_scene=not scenes, export_skins=False, export_morph=False, export_extras=False)
def parents(o):
    while o.parent: o = o.parent; yield o
