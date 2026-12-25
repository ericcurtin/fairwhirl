# SPDX-License-Identifier: Apache-2.0
"""Clothes: cut from the body's own surface, eased outwards, draped with Blender cloth, unwrapped in panels and painted."""
import bpy, numpy as np
import bl, geo, mh
from geo import Sheet, vnormals
from paint import *
from skin import Part


def tights(h, level=1, relax=6):
    """The simple body suit that comes with the base mesh, smoothed."""
    b = mh.base()
    s = Sheet.take([f for f, g in zip(b["f"], b["g"]) if g == "helper-tights"], h.v)
    for _ in range(level): s = s.subdiv()
    s.v = geo.relax(s.v, s.F, relax)
    return s


ARM = ("upperarm", "lowerarm", "hand", "thumb", "index", "middle", "ring", "pinky")


def soft_min(*a):
    r = a[0]
    for b in a[1:]: r = np.minimum(r, b)
    return r


def parts_of(h, s):
    """How much each vertex belongs to the arms and the legs."""
    W = s.M @ h.W
    k = lambda *n: sum(W[:, i] for i, b in enumerate(h.names) if b.startswith(n))
    return k(*ARM), k("thigh", "calf", "foot", "ball"), W


def leg_axis(h, p):
    """Nearest leg: height parameter axis point and side."""
    o = np.zeros_like(p); sg = np.where(p[:, 0] > 0, 1, -1)
    for sd, g in (("l", 1), ("r", -1)):
        a, b, c = (h.J[f"{sd}-{n}"] for n in ("upper-leg", "knee", "ankle"))
        m = sg == g
        y = p[m, 1]
        for k in (0, 2): o[m, k] = np.interp(y, [c[1], b[1], a[1]], [c[k], b[k], a[k]])
        o[m, 1] = y
    return o


def tube(v, ax, r_min, k=1.0):
    """Pushes points out from an axis to at least r_min."""
    d = v - ax; r = np.linalg.norm(d, axis=1)
    n = np.where(r < r_min, r + (r_min - r) * k, r)
    return ax + d * (n / np.maximum(r, 1e-6))[:, None]


def arm_axis(h, p):
    o = np.zeros_like(p); t, _ = h.arm(p)
    for sd, g in (("l", 1), ("r", -1)):
        a, b, c = (h.J[f"{sd}-{n}"] for n in ("shoulder", "elbow", "hand"))
        L = np.linalg.norm(b - a); m = p[:, 0] * g > 0
        x = np.clip(t[m], 0, None)
        o[m] = np.where((x < L)[:, None], a + (b - a) * (x / L)[:, None], b + (c - b) * ((x - L) / np.linalg.norm(c - b))[:, None])
    return o


def drape(v, F, body_v, body_F, pin, frames=36, stiff=4, bend=.3, mass=.25, gap=.004, gravity=1.0, shrink=0.0, pressure=0, over=None):
    """Lets the cloth settle on the body. pin: 1 holds a vertex, small values pull it back gently."""
    sc = bpy.context.scene
    if over is not None:  # clothes already worn below
        body_F = [list(f) for f in body_F] + [[i + len(body_v) for i in f] for f in over[1]]; body_v = np.concatenate([body_v, over[0]])
    b = bl.mesh("_body", body_v, body_F)
    m = b.modifiers.new("c", "COLLISION")
    b.collision.thickness_outer = gap; b.collision.cloth_friction = 12; b.collision.damping = .6
    o = bl.mesh("_cloth", v, F)
    g = o.vertex_groups.new(name="pin")
    for i, w in enumerate(pin):
        if w > 0: g.add([i], float(w), "REPLACE")
    c = o.modifiers.new("cloth", "CLOTH"); s = c.settings
    s.quality = 8; s.mass = mass; s.air_damping = 2
    s.tension_stiffness = s.compression_stiffness = 15 * stiff; s.shear_stiffness = 5 * stiff; s.bending_stiffness = bend
    s.tension_damping = s.compression_damping = 8; s.shear_damping = 8
    s.vertex_group_mass = "pin"; s.pin_stiffness = .6; s.shrink_min = shrink
    if pressure: s.use_pressure, s.uniform_pressure_force = True, pressure
    s.effector_weights.gravity = gravity
    c.collision_settings.distance_min = gap; c.collision_settings.collision_quality = 4
    c.point_cache.frame_start, c.point_cache.frame_end = 1, frames
    sc.gravity = (0, 0, -9.81)
    for f in range(1, frames + 1): sc.frame_set(f)
    e = o.evaluated_get(bpy.context.evaluated_depsgraph_get()); q = e.to_mesh()
    r = np.empty(len(v) * 3); q.vertices.foreach_get("co", r); e.to_mesh_clear()
    r = r.reshape(-1, 3) @ bl.TO_BL
    for x in (o, b): bpy.data.objects.remove(x)
    sc.frame_set(1)
    return r


def unwrap(v, F, panel):
    """Sewing pattern unwrap: seams where the panel number changes. Returns corner uvs and uv indices per face."""
    o = bl.mesh("_uv", v, F, np.zeros((sum(map(len, F)), 2)))
    e = {}
    for i, f in enumerate(F):
        for a in range(len(f)): e.setdefault(tuple(sorted((f[a], f[(a + 1) % len(f)]))), []).append(i)
    for q in o.data.edges:
        fs = e[tuple(sorted(q.vertices))]
        q.use_seam = len(fs) != 2 or panel[fs[0]] != panel[fs[1]]
    bpy.context.view_layer.objects.active = o
    for x in bpy.context.selected_objects: x.select_set(False)
    o.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.unwrap(method="ANGLE_BASED", margin=.01)
    bpy.ops.object.mode_set(mode="OBJECT")
    a = np.empty(sum(map(len, F)) * 2); o.data.uv_layers[0].data.foreach_get("uv", a); a = a.reshape(-1, 2)
    bpy.data.objects.remove(o)
    uv, ft, k, ids = [], [], 0, {}
    for i, f in enumerate(F):
        u = a[k:k + len(f)]; k += len(f); uv.append(u.copy())
        ft.append([ids.setdefault((vi, round(x, 5), round(y, 5)), len(ids)) for vi, (x, y) in zip(f, u)])
    return uv, ft


class Garment:
    """Pieces of one mesh with one texture. rest: where the paint coordinates come from."""

    def __init__(s, h, name): s.h, s.name, s.p = h, name, []

    def add(s, v, F, W, rest=None, panel=None, uv=None, ft=None, id=0, boost=1.0):
        v = np.asarray(v, float)
        F = [list(map(int, f)) for f in F]
        if uv is None:
            uv, ft = unwrap(v if rest is None else rest, F, np.zeros(len(F), int) if panel is None else panel)
        elif ft is None:
            ft = F
        s.p.append(dict(v=v, F=F, W=np.asarray(W), P=v if rest is None else rest, uv=uv, ft=ft, id=id, boost=boost))
        return s

    def geometry(s):
        n = 0; V, F = [], []
        for p in s.p:
            V.append(p["v"]); F += [[i + n for i in f] for f in p["F"]]; n += len(p["v"])
        return np.concatenate(V), F

    def finish(s, size, painter, ao=None, rough=.85, normal=True, **mat):
        """painter(P, N, id, A) -> colour and height in metres. A: the extra channels (arm distance, ao)."""
        V, F = s.geometry()
        W = np.concatenate([p["W"] for p in s.p]); P0 = np.concatenate([p["P"] for p in s.p])
        uv, isl, ids, bo, n, nf = [], [], [], [], 0, 0
        for p in s.p:
            k = islands(p["ft"]); isl.append(k + n); bo += [p["boost"]] * (k.max() + 1); n += k.max() + 1
            uv += list(p["uv"]); ids += [p["id"]] * len(p["F"])
        isl = np.concatenate(isl)
        area = np.array([sum(np.linalg.norm(np.cross(V[f[i]] - V[f[0]], V[f[i + 1]] - V[f[0]])) / 2 for i in range(1, len(f) - 1)) for f in F])
        uv = pack(uv, isl, area, np.array(bo))
        N = vnormals(V, F); t, _ = s.h.arm(P0)
        A = np.ones(len(V)) if ao is None else ao
        at = np.concatenate([P0, N, t[:, None], A[:, None]], 1)
        T, U, I = [], [], []
        for f, u, i in zip(F, uv, ids):
            for a in range(1, len(f) - 1):
                T.append((f[0], f[a], f[a + 1])); U.append(u[[0, a, a + 1]]); I.append(i)
        T, U = np.array(T), np.array(U)
        # island by island, so the fill beyond an edge keeps its own piece number
        B, hit = bake(U, np.concatenate([at[T], np.repeat(np.array(I, float)[:, None, None], 3, 1)], 2), size)
        B = B.astype(float)
        col, hgt = painter(B[..., :3], B[..., 3:6], np.round(B[..., 8]).astype(int), dict(arm=B[..., 6], ao=B[..., 7]))
        k = np.clip(B[..., 7], 0, 1)
        col = np.clip(col * (.42 + .58 * k)[..., None], 0, 1)
        m = dict(color=col, rough=rough, **mat)
        if normal: m["normal"] = normal_map(hgt, U, V[T], size)
        return Part(s.name, V, F, uv, W, {}, m)


def occlusion(v, F, others, rays=40, dist=.16, seed=0):
    """Soft ambient shade per vertex, 1 is open."""
    from mathutils.bvhtree import BVHTree
    N = vnormals(v, F)
    n = 0; VV, FF = [], []
    for a, b in [(v, F)] + list(others):
        VV.append(a); FF += [[i + n for i in f] for f in b]; n += len(a)
    t = BVHTree.FromPolygons(np.concatenate(VV).tolist(), FF)
    r = np.random.default_rng(seed)
    d = r.normal(size=(rays, 3)); d /= np.linalg.norm(d, axis=1, keepdims=True)
    o = np.zeros(len(v))
    for i in range(len(v)):
        s = d + N[i] * 1.05; s /= np.linalg.norm(s, axis=1, keepdims=True)
        p = (v[i] + N[i] * .0025).tolist(); c = 0.0
        for q in s:
            z = t.ray_cast(p, q.tolist(), dist)
            if z[0] is not None: c += 1 - z[3] / dist
        o[i] = 1 - c / rays
    return geo.relax(o[:, None], F, 2)[:, 0]


def band(h, loop, W, up, width, thick, seg=None):
    """A flat band along a closed loop, such as a belt or a cuff. up: unit vectors across the band."""
    n = len(loop); c = loop.mean(0)
    out = np.cross(np.roll(loop, -1, 0) - np.roll(loop, 1, 0), up); out /= np.linalg.norm(out, axis=1, keepdims=True)
    if ((loop - c) * out).sum() < 0: out = -out
    pr = [(-.5, 0), (-.5, 1), (-.3, 1.12), (.3, 1.12), (.5, 1), (.5, 0)]
    V = np.concatenate([loop + up * width * a + out * thick * b for a, b in pr])
    F = geo.grid(len(pr), n, True)
    c0 = V[F[len(F) // 2]].mean(0); f = F[len(F) // 2]
    if np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]]) @ out[n // 2] < 0: F = [q[::-1] for q in F]
    L = np.linalg.norm(np.roll(loop, -1, 0) - loop, axis=1).sum()
    y = np.cumsum([0, thick, width * .2, width * .6, width * .2, thick])
    U = lambda i, j: (j / n * L, y[i])
    uv = []
    for k, q in enumerate(F):
        i, j = divmod(k, n)
        d = {i * n + j: U(i, j), i * n + (j + 1) % n: U(i, j + 1), (i + 1) * n + (j + 1) % n: U(i + 1, j + 1), (i + 1) * n + j: U(i + 1, j)}
        uv.append(np.array([d[x] for x in q]))
    ft = [[x if not (k % n == n - 1 and x % n == 0) else x + 10 ** 6 for x in q] for k, q in enumerate(F)]
    return V, F, np.tile(W, (len(pr), 1)), uv, ft


def disc(c, n, r, thick, seg=10):
    """A button. Returns vertices and faces."""
    n = n / np.linalg.norm(n); a = np.cross(n, [0, 1, 0] if abs(n[1]) < .9 else [1, 0, 0]); a /= np.linalg.norm(a); b = np.cross(n, a)
    t = np.arange(seg) * 2 * np.pi / seg
    ring = np.cos(t)[:, None] * a + np.sin(t)[:, None] * b
    V = np.concatenate([c + ring * r, c + ring * r + n * thick * .7, c + ring * r * .8 + n * thick, [c + n * thick * .85]])
    F = geo.grid(3, seg, True) + [[2 * seg + i, 2 * seg + (i + 1) % seg, 3 * seg] for i in range(seg)]
    f = F[0]
    if np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]]) @ (V[f[0]] - c) < 0: F = [q[::-1] for q in F]
    return V, F


def resample(p, n, closed=True):
    q = np.concatenate([p, p[:1]]) if closed else p
    t = np.r_[0, np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1))]
    x = np.linspace(0, t[-1], n + 1)[:-1] if closed else np.linspace(0, t[-1], n)
    return np.stack([np.interp(x, t, q[:, k]) for k in range(3)], 1)


def nearest_w(p, v, W, k=3):
    from scipy.spatial import cKDTree
    d, i = cKDTree(v).query(p, k); w = 1 / (d + 1e-3) ** 2
    return ((w / w.sum(1, keepdims=True))[..., None] * W[i]).sum(1)


def knit(P, k=900, d=.00025):
    """Fine weave height."""
    return d * (np.sin(P[..., 0] * k + P[..., 2] * k) * np.sin(P[..., 1] * k))


def stitch(d, P, gap=.004, off=.004, dep=.0004):
    """Dashed thread line at a distance from a seam."""
    return dep * smooth(.0012, .0005, np.abs(d - off)) * (np.sin((P[..., 0] + P[..., 1] + P[..., 2]) * 2 * np.pi / gap) > -.4)
