# SPDX-License-Identifier: Apache-2.0
"""Parts for the country buildings: roofs, deep windows, ruins, yard things. Z is up, the front faces -Y (glTF +Z)."""
import sys, os, json, math, random
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [HERE, os.path.join(HERE, "..", "village"), os.path.join(HERE, "..", "props")]
import bpy, kit, parts as parts_
import numpy as np
from mathutils import noise
from kit import *
from parts import wall, opening, outline, stairs, spread, sides, railing
from props import grid, soft, spline, sup, hull
from village import drystone, chair

P = {}; LOD = {}; CELLS = {}; ARGS = {}
def piece(f=None, lod=False, **k):
    """Registers a model. lod: also makes a plain version for the distance. The rest goes to mesh()."""
    def reg(f):
        P[f.__name__] = f; ARGS[f.__name__] = k
        if lod: LOD[f.__name__] = lod
        return f
    return reg(f) if f else reg

_box = Geo.box
def plain_box(g, x0, y0, z0, x1, y1, z1, mat, bevel=0, skip="", front=None): _box(g, x0, y0, z0, x1, y1, z1, mat, bevel if bevel > .021 else 0, skip, front)
Geo.box = plain_box                                     # rounded edges of a finger's width are never seen from the course

# ---------- materials ----------
TINTS = {"fieldstone": {"": "ffffff", "grey": "c6d3e0", "dark": "a9b0b4", "warm": "fff2de"}, "redbrick": {"": "ffffff", "dark": "cdb4ac"}, "planking": {"": "ffffff", "dark": "a98d78", "grey": "dadcdc"}, "greyslate": {"": "ffffff", "dark": "b4bcc6"},
         "shakes": {"": "ffffff", "brown": "c09672", "grey": "b9bec0", "red": "c9674f", "green": "8fa58c"}, "clapboard": {"white": "fffdf6", "red": "b8412f", "cream": "f6e8c4", "green": "6f9279", "blue": "8fb4c9", "brown": "8a5f42", "navy": "3a557c"},
         "upright": {"white": "fffdf6", "red": "b0382a", "brown": "95694a", "dark": "5d4a3e", "tarred": "4a4542", "green": "5e8168", "grey": "c3bfb8"}, "rustplate": {"": "ffffff"}, "ashlar": {"": "ffffff", "pale": "f3f0ea", "grey": "ccd2d6"}, "lawn": {"": "8fb25c"}}
ROUGH = {"greyslate": .62, "clapboard": .7, "rustplate": .8}
TILE.update(fieldstone=2.7, redbrick=2.5, planking=2.0, greyslate=4.2, shakes=3.4, clapboard=1.4, upright=1.6, rustplate=6.0, ashlar=2.6, lawn=5.0)
for k_, t_ in TINTS.items():
    for a_, h_ in t_.items():
        f_ = {"ashlar": "block", "lawn": "stucco"}.get(k_, k_); s_ = "_s" if f_ in ("block", "stucco") else ""
        kit.CUSTOM[k_ + (":" + a_ if a_ else "")] = lambda n=(k_ + "_" + a_).strip("_"), f=f_, h=h_, s=s_, k=k_: kit.material(n, f"{f}_c{s}.jpg", None if h == "ffffff" else lin(h), f"{f}_n{s}.jpg", rough=ROUGH.get(k, .9))
for a_, h_ in {"white": "fdfaf2", "cream": "f8ecd0", "pink": "f2c4b4", "blue": "b5d3e2", "yellow": "f6dc9a", "sage": "cfdcc2", "grey": "d5d6d2", "stone": "e6dbc4"}.items(): kit.CUSTOM["harl:" + a_] = lambda n="harl_" + a_, h=h_: kit.material(n, "stucco_c_s.jpg", lin(h), "stucco_n_s.jpg", rough=.93, nstr=1.0)
TILE["gravelled"] = 3.0; kit.CUSTOM["gravelled"] = lambda: kit.material("gravelled", "stucco_c_s.jpg", lin("d9cbaa"), "stucco_n_s.jpg", rough=.98, nstr=1.6)
TILE["harl"] = 2.2; TILE["flags"] = 4.6
kit.CUSTOM["flags"] = lambda: kit.material("flags", "tilefloor_c_s.jpg", (.60, .74, .92, 1), "tilefloor_n_s.jpg", rough=.9)
kit.CUSTOM["country"] = lambda: kit.material("country", "country_c.jpg", None, "country_n.jpg", "country_r.jpg")
kit.CUSTOM["glow"] = lambda: kit.material("glow", None, (1, .82, .5, 1), rough=.3, emit=(1, .7, .32, 1))
kit.CUSTOM["water"] = lambda: kit.material("fall_water", None, (.72, .88, .92, 1), rough=.1)
SAME = {"trim": "white", "iron": "iron", "woodl": "timber", "woodd": "darkwood", "clay": "terracotta", "white": "white", "grey": "greystone", "brass": "brass", "dark": "black", "sand": "gravel", "blue": "blue", "red": "red", "navy": "navy", "linen": "linen", "planks": "greywood", "bronze": "brass", "marble": "white", "coral": "orange"}
PROPS = {"teak": "darkwood", "wood": "timber", "steel": "zinc", "iron": "iron", "white": "white", "navy": "navy", "red": "red", "hull": "white", "gunmetal": "iron", "rubber": "black", "gold": "brass", "coral": "red", "leather": "tan", "sky": "sky", "sun": "yellow", "cream": "cream", "clay": "terracotta", "black": "black", "deck": "timber", "green": "green", "hullblue": "blue", "grey": "greystone"}
GRAIN = ("timber", "darkwood", "greywood", "tarred", "bark")
def atlas(polys):
    """Sends c: names and the colours of the older kits to the one country picture."""
    out = []
    for pts, uv, mat, nn in polys:
        k, _, a = mat.partition(":")
        if k == "paint" and a in SAME: k, a = "c", SAME[a]
        elif not a and k in PROPS: k, a = "c", PROPS[k]
        if k == "c":
            x, y, w, h = CELLS[a]; e = 2.2 / w
            if any(not -.001 <= q <= 1.001 for p in uv for q in p):    # metres: slide the face into the cell
                lo = [min(p[i] for p in uv) for i in (0, 1)]; s = max(1, *(max(p[i] for p in uv) - lo[i] for i in (0, 1))); uv = [((p[0] - lo[0]) / s, (p[1] - lo[1]) / s) for p in uv]
            if a in GRAIN and len(pts) == 4:                            # the grain follows the long side
                i = 0 if (pts[1] - pts[0]).length > (pts[2] - pts[1]).length else 1
                if abs(uv[i + 1][1] - uv[i][1]) > abs(uv[i + 1][0] - uv[i][0]): uv = [(v, u) for u, v in uv]
            uv = [((x + (e + min(max(u, 0), 1) * (1 - 2 * e)) * w) / 1024, 1 - (y + (1 - (e + min(max(v, 0), 1) * (1 - 2 * e))) * h) / 1024) for u, v in uv]; mat = "country"
        out.append((pts, uv, mat, nn))
    return out
def weather(ob, strength=1.0, top=1.1):
    """Damp feet: masonry darkens and greens a little towards the ground."""
    me = ob.data; n = len(me.loops); c = np.empty(n * 4, np.float32); me.color_attributes["Color"].data.foreach_get("color", c); c = c.reshape(-1, 4); vi = np.empty(n, np.int32); me.loops.foreach_get("vertex_index", vi); co = np.empty(len(me.vertices) * 3, np.float32); me.vertices.foreach_get("co", co); z = co.reshape(-1, 3)[vi, 2]
    mi = np.empty(len(me.polygons), np.int32); me.polygons.foreach_get("material_index", mi); lt = np.empty(len(me.polygons), np.int32); me.polygons.foreach_get("loop_total", lt); m = np.repeat(mi, lt); wet = np.isin(m, [i for i, x in enumerate(me.materials) if x.name.split("_")[0] in ("harl", "fieldstone", "ashlar", "clapboard", "redbrick", "upright")])
    k = np.clip(1 - z / top, 0, 1) ** 1.6 * strength * wet; c[:, 0] *= 1 - .26 * k; c[:, 1] *= 1 - .20 * k; c[:, 2] *= 1 - .34 * k; me.color_attributes["Color"].data.foreach_set("color", c.ravel())
def tint(ob, of, colour):
    """Gives the faces of one material a colour that changes from place to place."""
    me = ob.data; own = [i for i, m in enumerate(me.materials) if m.name.startswith(of)]; at = {}; c = me.color_attributes["Color"].data
    for p in me.polygons:
        if p.material_index not in own: continue
        for l, v in zip(p.loop_indices, p.vertices):
            if v not in at: at[v] = colour(me.vertices[v].co)
            q = c[l].color; c[l].color = (*(q[i] * at[v][i] for i in range(3)), 1)

# ---------- openings ----------
def win(xs, z, w=1.0, h=1.45, pane="sash", trim="c:stone", **k): return [dict(x=x, z=z, w=w, h=h, pane="c:" + pane, trim=trim, tw=k.get("tw", .13), depth=k.get("depth", .17), bars=k.get("bars", 1), **{a: b for a, b in k.items() if a not in ("tw", "depth", "bars")}) for x in (xs if hasattr(xs, "__iter__") else [xs])]
def door(x, w=1.05, h=2.15, pane="door_navy", trim="c:stone", **k): return [dict(x=x, z=k.pop("z", 0), w=w, h=h, kind="door", pane="c:" + pane, trim=trim, tw=k.pop("tw", .15), depth=k.pop("depth", .22), **k)]
def face(g, w, z0, z1, ops, mat, plinth=None, lines=()):
    """A wall with openings, their frames and sills."""
    wall(g, w, z0, z1, [dict(o, sill=False) for o in ops], mat, plinth, lines)
    for o in ops: frame(g, o)
def frame(g, o):
    if o.get("kind", "win") == "win" and o.get("sill", True): e = .06 + (o.get("tw", 0) if o.get("trim") else 0); g.box(o["x"] - o["w"] / 2 - e, -.13, o["z"] - .11, o["x"] + o["w"] / 2 + e, .02, o["z"], o.get("sillm", "c:stone"), .015, skip="b")
    if g.far or not o.get("bars"): return
    d = o["depth"]; x0, x1, z0, z1 = o["x"] - o["w"] / 2, o["x"] + o["w"] / 2, o["z"], o["z"] + o["h"]; m = o.get("barm", "c:white"); y = d - .055; t = .055
    if o.get("arch"): z1 -= o["w"] / 2 * (o["arch"] if o["arch"] < 1 else 1)
    for a in ((x0, y, z0, x0 + t, d, z1), (x1 - t, y, z0, x1, d, z1), (x0 + t, y, z0, x1 - t, d, z0 + t)): g.box(*a, m, skip="bd" if a[2] == z0 else "b")
    if not o.get("arch"): g.box(x0 + t, y, z1 - t, x1 - t, d, z1, m, skip="btlr")
    if o["bars"] == 1: g.box(x0 + t, d - .075, (o["z"] * 2 + o["h"]) / 2 - .035, x1 - t, d, (o["z"] * 2 + o["h"]) / 2 + .035, m, skip="blr")
    if o["bars"] == 2: g.box(o["x"] - .03, d - .07, z0 + t, o["x"] + .03, d, z1 - t, m, skip="btd")
    if o.get("flowers"): planter(g, o["x"], -.13, o["z"] - .02, o["w"] * 1.05, o["flowers"])
def planter(g, x, y, z, w, kind="bed_mixed", mat="c:darkwood", h=.2, d=.24):
    g.box(x - w / 2, y - d, z, x + w / 2, y, z + h, mat, .015); n = max(2, round(w / .28))
    for i in range(n): g.blob((x - w / 2 + w * (i + .5) / n, y - d / 2, z + h + .05), .19 * g.rng.uniform(.85, 1.2), "c:" + kind, 1, .3, .75, i + x)
def quoins(g, x0, y0, x1, y1, z0, z1, mat="c:stone", s=.46, h=.36, out=.03):
    """Dressed corner stones on all four corners."""
    n = max(1, round((z1 - z0) / h)); h = (z1 - z0) / n
    for x, sx in ((x0, 1), (x1, -1)):
        for y, sy in ((y0, 1), (y1, -1)):
            if g.far: g.box(min(x - out * sx, x + .34 * sx), min(y - out * sy, y + .34 * sy), z0, max(x - out * sx, x + .34 * sx), max(y - out * sy, y + .34 * sy), z1, mat, skip="td"); continue
            for i in range(n): a, b = (s, s * .6) if i % 2 else (s * .6, s); xs, ys = sorted((x - out * sx, x + a * sx)), sorted((y - out * sy, y + b * sy)); g.box(xs[0], ys[0], z0 + i * h + .012, xs[1], ys[1], z0 + (i + 1) * h - .012, mat, 0, skip=("r" if sx > 0 else "l") + ("b" if sy > 0 else "f"))

# ---------- roofs ----------
def plane(g, pts, mat, t=.10, edge="c:darkwood", under="c:darkwood", rows=0):
    """A roof slab. The first edge of pts is the eave. rows: real steps in the covering, for things seen close."""
    Q = [V(p) for p in pts]; n = Geo.normal(Q); u = (Q[1] - Q[0]).normalized(); w = n.cross(u); o = Q[0]; f = lambda p: ((p - o).dot(u), (p - o).dot(w)); T_ = [p + n * t for p in Q]; g.poly(T_, mat, [f(p) for p in Q])
    k = len(Q)
    for i in range(k): a, b = Q[i], Q[(i + 1) % k]; g.quad(a, b, b + n * t, a + n * t, edge)
    if under: g.poly(Q[::-1], under)
def ridge(g, a, b, r=.12, mat="c:terracotta", seg=5):
    """Half-round pieces along a ridge or a hip."""
    a, b = V(a), V(b); d = b - a; L = d.length; d.normalize(); s = d.cross(V((0, 0, 1))).normalized(); w = s.cross(d); n = 1 if g.far else max(1, round(L / .5)); seg = 3 if g.far else seg
    for i in range(n):
        p0, p1 = a + d * L * i / n, a + d * (L * (i + 1) / n + (.02 if i < n - 1 else 0)); q = lambda p, r_: [(p + (s * math.cos(t) + w * math.sin(t)) * r_, s * math.cos(t) + w * math.sin(t)) for t in (pi * j / seg for j in range(seg + 1))]; A, B = q(p0, r * 1.06), q(p1, r * .94)
        for j in range(seg): g.poly([A[j][0], A[j + 1][0], B[j + 1][0], B[j][0]][::-1], mat, [(.1, .1), (.1, .9), (.9, .9), (.9, .1)], [A[j][1], A[j + 1][1], B[j + 1][1], B[j][1]][::-1])
        if i == 0 or not g.far: g.poly([p for p, _ in A], mat)
        if i == n - 1: g.poly([p for p, _ in B][::-1], mat)
def gable_roof(g, x0, y0, x1, y1, z, pitch, mat, oe=.35, og=.3, cap="c:terracotta", barge="c:white", t=.10, axis="x", ends=(1, 1), gutter=None, under="c:darkwood", r=.12):
    """Two slopes over a rectangle; the ridge runs along the axis. pitch: rise per metre. Gives the ridge height."""
    if axis == "y":
        with g.push(T((x0 + x1) / 2, (y0 + y1) / 2) @ R(pi / 2)): w, d = x1 - x0, y1 - y0; return gable_roof(g, -d / 2, -w / 2, d / 2, w / 2, z, pitch, mat, oe, og, cap, barge, t, "x", ends, gutter, under, r)
    ym = (y0 + y1) / 2; zr = z + (ym - y0) * pitch; ze = z - oe * pitch; X0, X1 = x0 - og * ends[0], x1 + og * ends[1]
    plane(g, [(X0, y0 - oe, ze), (X1, y0 - oe, ze), (X1, ym, zr), (X0, ym, zr)], mat, t, "c:darkwood" if not barge else barge, under); plane(g, [(X1, y1 + oe, ze), (X0, y1 + oe, ze), (X0, ym, zr), (X1, ym, zr)], mat, t, "c:darkwood" if not barge else barge, under)
    if cap: ridge(g, (X0 - .02, ym, zr + t * .8), (X1 + .02, ym, zr + t * .8), r, cap)
    if barge and not g.far:
        for x, s, e in ((X0, -1, ends[0]), (X1, 1, ends[1])):
            if not e: continue
            for q in (-1, 1):
                a, b = V((x, ym + q * ((y1 - y0) / 2 + oe), ze)), V((x, ym, zr)); d = (b - a).normalized(); up = V((0, -d.z * q * -1, 0)); nn = V((0, q * d.z, abs(d.y))).normalized(); h0, h1 = -.16, t + .02
                F = [a + nn * h0 + V((s * .05, 0, 0)), b + V((s * .05, 0, h0 / max(nn.z, .3))), b + V((s * .05, 0, h1 / max(nn.z, .3))), a + nn * h1 + V((s * .05, 0, 0))]; B = [p - V((s * .05, 0, 0)) for p in F]
                if Geo.normal(F).x * s < 0: F.reverse(); B.reverse()
                g.poly(F, barge)
                for i in range(4): j = (i + 1) % 4; g.quad(B[i], B[j], F[j], F[i], barge)
                I = [p - V((s * .05, 0, 0)) for p in F]; g.poly(I[::-1], barge)
    if gutter and not g.far:
        for q in (-1, 1): y = ym + q * ((y1 - y0) / 2 + oe + .06); g.tube((X0, y, ze + .02), (X1, y, ze + .02), .065, gutter, 6)
        for x, q in ((x0 + .25, -1), (x1 - .25, 1)): y = ym + q * ((y1 - y0) / 2); g.path([(x, y + q * (oe + .06), ze), (x, y + q * (oe + .02), ze - .12), (x, y + q * .09, ze - .12 - oe * .8), (x, y + q * .09, .15)], .045, gutter, 6)
    return zr
def hip_roof(g, x0, y0, x1, y1, z, pitch, mat, oe=.4, cap="c:lead", t=.10, edge="c:white", under="c:white", gutter=None, r=.10, flat=0):
    """Four slopes. flat: metres of lead flat left at the top."""
    if x1 - x0 < y1 - y0 - 1e-6:
        with g.push(T((x0 + x1) / 2, (y0 + y1) / 2) @ R(pi / 2)): w, d = x1 - x0, y1 - y0; return hip_roof(g, -d / 2, -w / 2, d / 2, w / 2, z, pitch, mat, oe, cap, t, edge, under, gutter, r, flat)
    X0, X1, Y0, Y1 = x0 - oe, x1 + oe, y0 - oe, y1 + oe; ze = z - oe * pitch; h = (Y1 - Y0) / 2 - flat; zr = ze + h * pitch; c = [V((X0, Y0, ze)), V((X1, Y0, ze)), V((X1, Y1, ze)), V((X0, Y1, ze))]; q = [V((X0 + h, Y0 + h, zr)), V((X1 - h, Y0 + h, zr)), V((X1 - h, Y1 - h, zr)), V((X0 + h, Y1 - h, zr))]; up = V((0, 0, t))
    for i in range(4):
        j = (i + 1) % 4; ps = [c[i], c[j], q[j], q[i]]; ps = ps[:3] if (q[i] - q[j]).length < .02 else ps; plane(g, ps, mat, t, edge, under)
        if cap: ridge(g, c[i] + up * .7, q[i] + up * .9, r, cap)
    if flat: g.poly([p + up for p in q], "c:lead"); [ridge(g, q[i] + up, q[(i + 1) % 4] + up, r, cap) for i in range(4)]
    elif cap and (q[1] - q[0]).length > .05: ridge(g, q[0] + up, q[1] + up, r * 1.15, cap)
    if gutter and not g.far:
        k = [c[i] + V(((-.05, .05, .05, -.05)[i], (-.05, -.05, .05, .05)[i], .02)) for i in range(4)]
        for i in range(4): g.tube(k[i], k[(i + 1) % 4], .065, gutter, 6)
        for x, y in ((x0 + .3, -1), (x1 - .3, -1), (x0 + .3, 1), (x1 - .3, 1)): yy = y0 if y < 0 else y1; g.path([(x, yy + y * (oe + .04), ze), (x, yy + y * oe, ze - .12), (x, yy + y * .09, ze - .12 - oe * .7), (x, yy + y * .09, .1)], .045, gutter, 6)
    return zr
def gable(g, w, z, h, mat, o=None, flip=False):
    """Triangle above a wall of width w at y = 0, with one opening if wanted (its x is measured from the left)."""
    if not o: g.poly([(0, 0, z), (w, 0, z), (w / 2, 0, z + h)], mat, [(0, z), (w, z), (w / 2, z + h)]); return
    a, b, z0, z1 = o["x"] - o["w"] / 2, o["x"] + o["w"] / 2, o["z"], o["z"] + o["h"]; e = lambda x: z + h * (1 - abs(x - w / 2) / (w / 2)); q = lambda p: g.poly([(x, 0, y) for x, y in p], mat, p)
    q([(0, z), (a, z), (a, e(a))]); q([(b, z), (w, z), (b, e(b))])
    if z0 > z + .01: q([(a, z), (b, z), (b, z0), (a, z0)])
    top = [(a, z1), (b, z1), (b, e(b))] + ([(w / 2, z + h)] if a < w / 2 < b else []) + [(a, e(a))]; q(top); opening(g, dict(o, sill=False), mat); frame(g, o)
def skews(g, x, y0, y1, z, pitch, mat="c:stone", w=.34, up=.24, step=0, s=0):
    """Coped gable top standing above the roof. step: crow steps of that rise."""
    ym = (y0 + y1) / 2; zr = z + (ym - y0) * pitch; xa, xb = x - w / 2, x + w / 2
    if step:
        n = max(2, round((zr - z) / step)); d = (ym - y0) / n; hh = (zr - z) / n
        for i in range(n):
            for q in (-1, 1): a, b = ym + q * (ym - y0 - i * d), ym + q * (ym - y0 - (i + 1) * d - .06); g.box(xa, min(a, b), z + i * hh - .3, xb, max(a, b), z + (i + 1) * hh + .10, mat, .02, skip="d")
        g.box(xa - .03, ym - .3, zr, xb + .03, ym + .3, zr + .36, mat, .02, skip="d"); return
    for q in (-1, 1):
        a, b = V((x, ym + q * (ym - y0 + .22), z - .22 * pitch)), V((x, ym, zr)); d = b - a; L = d.length; t = math.atan2(d.z, -q * d.y)
        with g.push(Matrix.Translation(a) @ (R(t, "X") if q < 0 else R(pi) @ R(t, "X"))): g.box(-w / 2, 0, -.12, w / 2, L + .04, up, mat, .02)
        g.box(xa - .02, min(a.y, a.y - q * .34), a.z - .42, xb + .02, max(a.y, a.y - q * .34), a.z + .12, mat, .02)
    g.box(xa - .02, ym - .2, zr + .02, xb + .02, ym + .2, zr + up + .16, mat, .02)
def stack(g, x, y, z0, z1, w=.9, d=.55, mat="harl:white", pots=2, cap="c:stone", band=True):
    """Chimney with a cope and clay pots."""
    g.box(x - w / 2, y - d / 2, z0, x + w / 2, y + d / 2, z1, mat, skip="td"); g.box(x - w / 2 - .07, y - d / 2 - .07, z1 - .16, x + w / 2 + .07, y + d / 2 + .07, z1, cap, .02)
    if band and not g.far: g.box(x - w / 2 - .04, y - d / 2 - .04, z1 - .62, x + w / 2 + .04, y + d / 2 + .04, z1 - .54, cap, .01)
    for i in range(pots):
        with g.push(T(x + (i - (pots - 1) / 2) * w / max(pots, 1) * .9, y, z1)): g.lathe([(.13, 0), (.105, .10), (.10, .42), (.135, .45), (.135, .52), (.09, .52), (.085, .3)][:5 if g.far else 7], 5 if g.far else 9, "c:terracotta", sharp=40)
def dormer(g, x, y, z, w, h, slope, roofm, mat, pane="sash", kind="gable", trim=None, barge="c:white", back=None):
    """Dormer with its front at y and its foot at z on a roof that climbs by slope to the back."""
    L = back or (h + (w / 2 * .85 if kind == "gable" else .3)) / slope + .2; o = win(w / 2, z + .22, w * .62, h - .42, pane, trim, bars=1, tw=.09)[0]
    with g.push(T(x - w / 2, y)): 
        face(g, w, z - .25, z + h, [o], mat); d = h / slope
        for s in (0, 1): q = [(s * w, 0, z - .2), (s * w, 0, z + h), (s * w, d, z + h)]; g.poly(q[::1] if s == 0 else q[::-1], mat, [(p[1] * (1 if s else -1), p[2]) for p in (q if s == 0 else q[::-1])])
        if kind == "gable": gable(g, w, z + h, w / 2 * .85, mat); gable_roof(g, 0, 0, w, L, z + h, .85, roofm, .16, .16, "c:lead" if barge else None, barge, .06, "y", (1, 0), r=.07)
        else: plane(g, [(-.16, -.2, z + h - .02), (w + .16, -.2, z + h - .02), (w + .16, L, z + h + .28 * L), (-.16, L, z + h + .28 * L)], roofm, .07, barge or "c:darkwood")

def block(g, x0, y0, x1, y1, z0, z1, mat, ops=None, plinth=None, found=2.0, skip="", gables=None, pitch=.8, gops=None, corner=None, base=None):
    """Walls round a rectangle with a skirt into the ground. gables: "x" or "y", the way the ridge runs."""
    ops = ops or {}; gops = gops or {}
    for k, (M, w) in sides(x0, y0, x1, y1).items():
        if k in skip: continue
        with g.push(M):
            face(g, w, z0, z1, ops.get(k, []), mat, plinth)
            if found: g.quad((-.05, -.05, z0 - found), (w + .05, -.05, z0 - found), (w + .05, -.05, z0 + .1), (-.05, -.05, z0 + .1), base or (plinth[0] if plinth else mat)); g.quad((-.05, -.05, z0 + .1), (w + .05, -.05, z0 + .1), (w, 0, z0 + .14), (0, 0, z0 + .14), base or (plinth[0] if plinth else mat))
            if gables and k in ("lr" if gables == "x" else "fb"): gable(g, w, z1, w / 2 * pitch, mat, gops.get(k))
    if corner: quoins(g, x0, y0, x1, y1, z0 + .14, z1, corner)

# ---------- ruins and rough walls ----------
def rough(g, at, L, top, th=1.2, mat="fieldstone:grey", holes=(), ds=.8, dz=.8, z0=-2.0, amp=.10, seed=0, close=False, step=.35, inner=True, core="c:darkstone"):
    """Thick old wall along a line. at(s) gives (x, y, dx, dy) with the outside to the right of the way; top(s) the height there.
    holes: (s, z, width, height, arched). Tops are broken into steps."""
    ds, dz, amp = (ds * 1.7, dz * 3, 0) if g.far else (ds * 1.3, dz * 1.15, amp)
    n = max(1, round(L / ds)); S_ = [L * i / n for i in range(n + 1)]; hs = [round(top((a + b) / 2) / step) * step for a, b in zip(S_, S_[1:])]
    def pt(s, side, z):
        x, y, dx, dy = at(min(max(s, 0), L)); l = math.hypot(dx, dy); nx, ny = dy / l, -dx / l; k = th / 2 * (1 if side else -1) * (1 - .012 * max(z, 0)); q = V((x + nx * k, y + ny * k, z)); e = 0 if (not close and (s < 1e-6 or s > L - 1e-6)) else 1
        return q + V((nx, ny, 0)) * amp * e * noise.noise(V((q.x * .9, q.y * .9 + seed, z * 1.1 + (7 if side else 0)))) * 1.6
    def hole(a, b, c, d):
        for h in holes:
            if a >= h[0] - h[2] / 2 - 1e-3 and b <= h[0] + h[2] / 2 + 1e-3 and c >= h[1] - 1e-3 and d <= h[1] + h[3] + 1e-3: return h
        return None
    cut = sorted({round(s, 4) for s in S_} | {round(min(max(h[0] + k * h[2] / 2, 0), L), 4) for h in holes for k in (-1, 0, 1)}); cut = [c for i, c in enumerate(cut) if i == 0 or c - cut[i - 1] > .02]; hh = [hs[min(n - 1, int((a + b) / 2 / L * n))] for a, b in zip(cut, cut[1:])]; m = len(hh); zs = [z0, 0] + [dz * i for i in range(1, 60)]; zs = sorted(set(zs) | {h[1] for h in holes} | {round(h[1] + h[3], 4) for h in holes})
    for i, (a, b) in enumerate(zip(cut, cut[1:])):
        H = hh[i]; zz = [z for z in zs if z < H - .05] + [H]; k = 0
        for c, d in zip(zz, zz[1:]):
            if hole(a, b, c, d): continue
            for side in (1, 0):
                if not side and not inner: continue
                q = [pt(a, side, c), pt(b, side, c), pt(b, side, d), pt(a, side, d)]; uv = [(a, c), (b, c), (b, d), (a, d)]
                if not side: q.reverse(); uv = [(-u, v) for u, v in uv[::-1]]
                g.poly(q, mat, uv)
        if hole(a, b, H - .3, H) is None: q = [pt(a, 1, H), pt(b, 1, H), pt(b, 0, H), pt(a, 0, H)]; g.poly(q, mat, [(a, 0), (b, 0), (b, th), (a, th)])
        for j, s, o in ((i - 1, a, 1), (i + 1, b, 0)):  # step ends
            if close: j %= m
            lo = hh[j] if 0 <= j < m else z0
            if lo < H - .01:
                zz2 = [lo] + [z for z in zs if lo + .05 < z < H - .05] + [H]
                for c, d in zip(zz2, zz2[1:]): q = [pt(s, 0, c), pt(s, 1, c), pt(s, 1, d), pt(s, 0, d)]; g.poly(q if o else q[::-1], mat, [(0, c), (th, c), (th, d), (0, d)][:: 1 if o else -1])
    for h in holes:                                     # reveals and arch heads
        a, b, c, d = h[0] - h[2] / 2, h[0] + h[2] / 2, h[1], h[1] + h[3]; H = top(h[0])
        for s, o in ((a, 0), (b, 1)): q = [pt(s, 0, c), pt(s, 1, c), pt(s, 1, d), pt(s, 0, d)]; g.poly(q if o else q[::-1], mat, [(0, c), (th, c), (th, d), (0, d)][:: 1 if o else -1])
        if c > z0 + .1: g.poly([pt(a, 1, c), pt(b, 1, c), pt(b, 0, c), pt(a, 0, c)], mat, [(a, 0), (b, 0), (b, th), (a, th)])
        if d < H: g.poly([pt(a, 0, d), pt(b, 0, d), pt(b, 1, d), pt(a, 1, d)], mat, [(a, 0), (b, 0), (b, th), (a, th)])
        if h[4]:
            r = h[2] / 2; k = 4 if g.far else 8; zc = d - r
            for side in (1, 0):
                for e in (-1, 1):
                    c0 = (h[0] + e * r, d); A = [(h[0] + e * r * math.cos(pi / 2 * i / k), zc + r * math.sin(pi / 2 * i / k)) for i in range(k + 1)]
                    for p, q_ in zip(A, A[1:]): f = [pt(*x[:1], side, x[1]) for x in (c0, q_, p)]; uv = [c0, q_, p]; w = (e > 0) == bool(side); f, uv = (f, uv) if w else (f[::-1], uv[::-1]); g.poly(f, mat, [(x if side else -x, y) for x, y in uv])
                    if side:
                        for p, q_ in zip(A, A[1:]): f = [pt(p[0], 1, p[1]), pt(q_[0], 1, q_[1]), pt(q_[0], 0, q_[1]), pt(p[0], 0, p[1])]; f = f if e < 0 else f[::-1]; g.poly(f, mat, [(0, 0), (.4, 0), (.4, th), (0, th)])
def line(*pts):
    """at() and length for a wall through points."""
    P_ = [V((*p, 0)) for p in pts]; L = [0]
    for a, b in zip(P_, P_[1:]): L.append(L[-1] + (b - a).length)
    def at(s):
        i = next((i for i in range(len(P_) - 1) if s <= L[i + 1] + 1e-9), len(P_) - 2); d = (P_[i + 1] - P_[i]).normalized(); q = P_[i] + d * (s - L[i]); return q.x, q.y, d.x, d.y
    return at, L[-1]
def ring(cx, cy, r, a0=0, a1=2 * pi):
    """at() and length for a round wall, outside outwards."""
    L = r * abs(a1 - a0); return (lambda s: (lambda t: (cx + r * math.cos(t), cy + r * math.sin(t), -math.sin(t), math.cos(t)))(a0 + (a1 - a0) * s / L)), L
def stones(g, n, area, size=(.25, .6), mat="fieldstone:grey", z=0):
    """Fallen blocks lying about. area() gives a spot."""
    for _ in range(n):
        x, y = area(); s = g.rng.uniform(*size)
        with g.push(T(x, y, z + s * .22) @ R(g.rng.random() * 6.3) @ R(g.rng.uniform(-.4, .4), "X")): g.box(-s, -s * .7, -s * .5, s, s * .7, s * .5, mat, s * .16)

# ---------- yard things ----------
def barrel(g, x, y, z=0, h=.9, r=.3, mat="c:darkwood", lid="c:timber"):
    with g.push(T(x, y, z)):
        n = 7 if g.far else 12; g.lathe([(r * .82, 0), (r, h * .3), (r, h * .7), (r * .82, h)], n, mat, sharp=60); g.lathe([(r * .76, h - .03), (0, h - .03)], n, lid)
        if not g.far: [g.lathe([(r * k + .008, h * a), (r * k2 + .008, h * a + .05)], n, "c:iron") for a, k, k2 in ((.06, .87, .89), (.32, 1.0, 1.0), (.63, 1.0, 1.0), (.88, .89, .87))]
def crate(g, x, y, z=0, w=.7, d=.5, h=.4, a=0, mat="c:timber", fill=None):
    with g.push(T(x, y, z) @ R(a)):
        g.box(-w / 2, -d / 2, 0, w / 2, d / 2, h, mat, 0, skip="t" + "d")
        if not g.far:
            for i in range(3): q = h * i / 3 + .02; g.box(-w / 2 - .012, -d / 2 - .012, q, w / 2 + .012, d / 2 + .012, q + h / 3 - .05, mat, skip="td")
        g.quad((-w / 2, -d / 2, h - .012), (w / 2, -d / 2, h - .012), (w / 2, d / 2, h - .012), (-w / 2, d / 2, h - .012), fill or "c:darkwood")
def bench(g, x, y, z=0, a=0, w=1.6, mat="c:timber", back=True):
    with g.push(T(x, y, z) @ R(a)):
        for i in range(3): g.box(-w / 2, -.22 + i * .15, .43, w / 2, -.09 + i * .15, .47, mat, .008)
        if back:
            for q in (.60, .76): g.box(-w / 2, .245, q, w / 2, .275, q + .11, mat, .008)
        for s in (-1, 1): e = s * (w / 2 - .12); g.box(e - .035, -.2, 0, e + .035, -.13, .43, mat); g.box(e - .035, .22, 0, e + .035, .29, .9 if back else .43, mat)
def table(g, x, y, z=0, a=0, mat="c:timber"):
    """Picnic table with its two benches."""
    with g.push(T(x, y, z) @ R(a)):
        for i in range(4): g.box(-.9, -.38 + i * .195, .72, .9, -.2 + i * .195, .76, mat, .006)
        for s in (-1, 1): g.box(-.9, s * .72 - .13, .42, .9, s * .72 + .13, .46, mat, .006); [g.path([(e, s * .14, .72), (e, s * .72, 0)], .035, mat, 4) for e in (-.65, .65)]
        for e in (-.65, .65): g.box(e - .03, -.75, .37, e + .03, .75, .42, mat)
def flagpole(g, x, y, z=0, h=9.0, col="c:navy", col2="c:white", w=1.7, a=0.3):
    with g.push(T(x, y, z)):
        g.box(-.22, -.22, -.5, .22, .22, .25, "c:stone", .03, skip="d"); g.tube((0, 0, .2), (0, 0, h), .055, "c:white", 7, .035); g.lathe([(0, h - .02), (.08, h + .05), (.08, h + .1), (0, h + .17)], 8, "c:brass", sharp=70)
        k = 6; hh = w * .6; f = lambda u, v: V((.05 + math.cos(a) * u * w, math.sin(a) * u * w + .10 * math.sin(u * 6.5) * u, h - .25 - v * hh - .10 * u * u))
        for i in range(k):
            for j in range(3):
                m = (col, col2, col)[j]; q = [f(i / k, (j + 1) / 3), f((i + 1) / k, (j + 1) / 3), f((i + 1) / k, j / 3), f(i / k, j / 3)]; g.poly(q, m); g.poly([p + V((0, .012, 0)) for p in q[::-1]], m)
def lamppost(g, x, y, z=0, h=3.4, mat="c:iron"):
    with g.push(T(x, y, z)): g.lathe([(.14, 0), (.14, .25), (.07, .35), (.05, .5), (.045, h - .55), (.08, h - .5), (.03, h - .42)], 6 if g.far else 9, mat, sharp=40); g.lathe([(.09, h - .42), (.17, h)], 6, "glow", sharp=10); g.lathe([(.2, h), (.2, h + .03), (.05, h + .18), (0, h + .26)], 6, mat, sharp=10)
def creel(g, x, y, z=0, a=0):
    """Lobster pot: arched frame with netting."""
    with g.push(T(x, y, z) @ R(a)):
        g.box(-.34, -.22, 0, .34, .22, .05, "c:timber"); k = 3 if g.far else 5; A = [(.21 * math.cos(pi * i / k), .05 + .33 * math.sin(pi * i / k)) for i in range(k + 1)]
        for (a0, b0), (a1, b1) in zip(A, A[1:]): g.quad((-.33, a0, b0), (-.33, a1, b1), (.33, a1, b1), (.33, a0, b0), "c:net")
        for s in (-1, 1): q = [(s * .33, p, q_) for p, q_ in A]; g.poly(q if s > 0 else q[::-1], "c:net")
        if not g.far: [g.path([(e, p * 1.06, q_ + .01) for p, q_ in A], .014, "c:tan", 4, False) for e in (-.32, 0, .32)]
def coil(g, x, y, z=0, r=.3, mat="c:rope"):
    with g.push(T(x, y, z)): g.lathe([(r * .45, .0), (r * .45, .16), (r * .6, .2), (r * .9, .2), (r, .15), (r * 1.05, .05), (r * 1.05, 0)][::-1], 7 if g.far else 14, mat, sharp=70)
def boat(g, x, y, z=0, a=0, L=4.2, B=1.5, col="c:blue", stripe="c:white", tilt=0.0, boot="c:red"):
    """Small open boat; z is its waterline."""
    with g.push(T(x, y, z) @ R(a) @ R(tilt, "Y")):
        n, m = (8, 4) if g.far else (12, 6); hull(g, L, B, L * .12, L * .05, col, stripe, boot, "c:timber", n=n, m=m, inside=L * .035)
        z = lambda t: L * .12 * (1 + .352 * (1 - t) ** 2.2) - .01; w = B / 2 * math.sin(.16 / .62 * pi / 2) ** .8; g.poly([(0, -L * .52, z(0)), (w, -L * .36, z(.14)), (-w, -L * .36, z(.14))], "c:timber")
        for t in (-.12, .12, .34): g.box(-B * .44, L * t - .1, L * .085, B * .44, L * t + .1, L * .085 + .035, "c:timber")
        if not g.far: [g.tube((s * .25, -L * .28, L * .1), (s * .3, L * .36, L * .11), .022, "c:tan", 5) for s in (-1, 1)]
def fence(g, a, b, h=1.0, step=2.2, mat="c:white", rails=2, z=0, z1=None):
    a, b = V((*a, z)), V((*b, z if z1 is None else z1)); L = (b - a).length; n = max(1, round(L / step)); d = (b - a) / n; t = math.atan2(d.y, d.x)
    for i in range(n + 1): p = a + d * i; g.push(T(*p) @ R(t)); g.box(-.05, -.05, -.4, .05, .05, h, mat, skip="d"); g.m.pop()
    for i in range(rails): q = h - .12 - i * (h - .25) / max(rails, 1); g.tube(a + V((0, 0, q)), b + V((0, 0, q)), .035, mat, 4)
def pickets(g, a, b, h=.9, mat="c:white"):
    a, b = V(a), V(b); L = (b - a).length; n = max(1, round(L / .2)); t = math.atan2(b.y - a.y, b.x - a.x)
    with g.push(Matrix.Translation(a) @ R(t)):
        for q in (.25, h - .22): g.box(0, .015, q, L, .05, q + .07, mat)
        for i in range(n if not g.far else 0): x = L * (i + .5) / n; p = [(x - .045, -.01, .04), (x + .045, -.01, .04), (x + .045, -.01, h - .06), (x, -.01, h), (x - .045, -.01, h - .06)]; g.poly(p, mat); g.poly([(u, .01, v) for u, _, v in p[::-1]], mat)
        if g.far: g.quad((0, 0, 0), (L, 0, 0), (L, 0, h * .9), (0, 0, h * .9), mat); g.quad((L, .01, 0), (0, .01, 0), (0, .01, h * .9), (L, .01, h * .9), mat)
def bush(g, x, y, z=0, r=.6, kind="clipped", squash=.85): g.blob((x, y, z + r * squash * .6), r, "c:" + kind, 1 if g.far else 2, .16, squash, x * 3.1 + y)
def tuft(g, x, y, z=0, r=.35, kind="shrub", n=5): g.clump((x, y, z + r * .4), r, r, r * .6, 2 if g.far else n, r * 1.8, "leaf:" + kind)
def pots(g, x, y, z=0, r=.24, kind="bed_mixed", mat="c:terracotta"):
    with g.push(T(x, y, z)): g.lathe([(r * .65, 0), (r * .95, r * 1.7), (r * 1.1, r * 1.75), (r * 1.1, r * 2.0), (0, r * 1.95)], 6 if g.far else 10, mat, sharp=40); g.blob((0, 0, r * 2.4), r * 1.15, "c:" + kind, 1, .3, .8, x)
def bag(g, x, y, z=0, a=0, col="c:navy", lean=.12):
    """Golf bag with a few clubs, seen from some metres."""
    with g.push(T(x, y, z) @ R(a) @ R(-lean, "X")):
        g.lathe([(.12, 0), (.13, .05), (.12, .45), (.135, .82), (.12, .84), (.11, .78), (0, .78)], 9, col, sharp=40); g.box(-.09, -.2, .1, .09, -.1, .45, col, .03)
        for i, (u, v, c) in enumerate(((-.06, .04, "c:zinc"), (.05, .05, "c:red"), (0, -.05, "c:zinc"), (.07, -.03, "c:white"))): g.tube((u, v, .75), (u * 1.6, v * 1.6, 1.04), .007, "c:zinc", 4); g.blob((u * 1.6, v * 1.6, 1.07), .05, c, 0, .1, .8)
def urn(g, x, y, z=0, r=.35, kind="bed_rose", mat="c:stone"):
    with g.push(T(x, y, z)): g.lathe([(r * .7, 0), (r * .7, .12), (r * .3, .2), (r * .35, .35), (r * .9, .55), (r * 1.1, .85), (r * 1.2, .9), (r * 1.2, .96), (0, .92)], 8 if g.far else 14, mat, sharp=45); g.blob((0, 0, 1.02), r * 1.1, "c:" + kind, 1, .3, .7, x)
def moving(name, g2, at, turn=None):
    """Mesh of its own for the game to move: spin_z and spin_x turn about their axis, fall is a sheet of water, steam a set of cards."""
    ob = kit.mesh(name, atlas(g2.p), ground=False, rays=24, ao=1.5); ob.location = at
    if turn: ob.rotation_euler = turn
    return ob
def canted(g, x, y, w, d, z0, z1, mat, pane="sash", roof="c:lead", wh=1.6, sill=.85, side=.7, rise=.45, trim="c:stone"):
    """Bay window with slanted sides standing out from a wall at y."""
    a = [(x - w / 2, y), (x - w / 2 + d * side, y - d), (x + w / 2 - d * side, y - d), (x + w / 2, y)]
    for i in range(3):
        p, q = V((*a[i], 0)), V((*a[i + 1], 0)); L = (q - p).length
        with g.push(Matrix.Translation(p) @ R(math.atan2(q.y - p.y, q.x - p.x))): n = 2 if i == 1 and L > 2.0 else 1; face(g, L, z0, z1, win(spread(L, n), z0 + sill, min(L / n - .3, 1.15), wh, pane, trim, tw=.08), mat); g.quad((0, -.04, z0 - 2), (L, -.04, z0 - 2), (L, -.04, z0 + .05), (0, -.04, z0 + .05), mat); g.box(-.06, -.12, z1 - .16, L + .06, .05, z1 + .04, trim, .02)
    c = [V((*p, z1 + .04)) for p in a]; o = [p + V((s * .1, -.1 if i in (1, 2) else 0, 0)) for i, (p, s) in enumerate(zip(c, (-1, -.6, .6, 1)))]; t = [V((x - w / 2 + d * .75, y, z1 + .04 + rise)), V((x + w / 2 - d * .75, y, z1 + .04 + rise))]
    g.poly([o[0], o[1], t[0]], roof); g.poly([o[1], o[2], t[1], t[0]], roof); g.poly([o[2], o[3], t[1]], roof)
def round_wall(g, r, z0, z1, mat, n=24, r1=None):
    n = n if not g.far else max(8, n // 2); g.lathe([(r, z0), (r if r1 is None else r1, z1)], n, mat)

# ---------- classical and gothic ----------
_round = parts_.outline
def pointed(o, grow=0.0):
    """Opening outline with a pointed head when o says gothic."""
    if not o.get("gothic"): return _round(o, grow)
    hw = o["w"] / 2 + grow; W = 2 * hw; c = o["x"]; zs = o["z"] + o["h"] - .866 * o["w"]; k = o.get("seg", 10) // 2; a = [(c - hw + W * math.cos(pi / 3 * i / k), zs + W * math.sin(pi / 3 * i / k)) for i in range(k + 1)]; return [(c - hw, o["z"]), (c + hw, o["z"])] + a + [(2 * c - x, z) for x, z in a[-2::-1]]
parts_.outline = pointed
def column(g, x, y, z0, z1, r=.3, mat="c:stone", seg=14, base=True):
    n = 7 if g.far else seg; h = z1 - z0
    with g.push(T(x, y, z0)):
        if base: g.box(-r * 1.35, -r * 1.35, 0, r * 1.35, r * 1.35, r * .3, mat); g.lathe([(r * 1.28, r * .3), (r * 1.3, r * .5), (r * 1.05, r * .62)], n, mat, sharp=50)
        g.lathe([(r, r * .6), (r * .99, h * .35), (r * .84, h - r * .95), (r * .98, h - r * .9), (r * .86, h - r * .82), (r * 1.15, h - r * .42)], n, mat, sharp=40); g.box(-r * 1.25, -r * 1.25, h - r * .42, r * 1.25, r * 1.25, h, mat)
def pediment(g, x0, x1, y, z, h, d=.7, mat="c:stone", fill="ashlar:pale", out=.35):
    """Triangle with raking cornices; its face is at y and it is d deep."""
    xm = (x0 + x1) / 2; q = [(x0, y, z), (x1, y, z), (xm, y, z + h)]; g.poly(q, fill, [(p[0], p[2]) for p in q]); b = [(p[0], y + d - .05, p[2]) for p in q[::-1]]; g.poly(b, fill, [(p[0], p[2]) for p in b]); g.box(x0 - out, y - out, z - .16, x1 + out, y + d, z + .1, mat, .03)
    for s, xe in ((1, x0 - out), (-1, x1 + out)):
        L = math.hypot(xm - xe, h + out * h / (xm - x0)); t = math.atan2(h, abs(xm - x0))
        with g.push(T(xe, y, z + .02) @ (S(-1, 1, 1) if s < 0 else S(1)) @ R(-t, "Y")): g.box(0, -out, 0, L, d, .24, mat, .03)
def parapet(g, x0, y0, x1, y1, z, h=.95, mat="ashlar:pale", cap="c:stone", sides_="flrb", open_=()):
    """Cornice and low wall round a roof; the sides in open_ get balusters."""
    g.box(x0 - .28, y0 - .28, z - .3, x1 + .28, y1 + .28, z + .02, cap, .05); g.box(x0 - .14, y0 - .14, z - .5, x1 + .14, y1 + .14, z - .3, cap, .02, skip="t")
    for k, (M, w) in sides(x0, y0, x1, y1).items():
        if k not in sides_: continue
        with g.push(M):
            if k in open_ and not g.far: turned(g, w, z, h, cap)
            else: g.box(0, 0, z, w, .28, z + h, mat, 0, skip="d")
            g.box(-.05, -.06, z + h - .02, w + .05, .34, z + h + .13, cap, .02)
def turned(g, L, z, h, mat="c:stone"):
    """Balusters with piers between them, along x."""
    n = max(1, round(L / 2.8)); g.box(0, .02, z, L, .26, z + .12, mat)
    for i in range(n + 1): x = min(max(L * i / n, .16), L - .16); g.box(x - .17, -.01, z, x + .17, .3, z + h, mat)
    for i in range(n):
        a, b = L * i / n + .17, L * (i + 1) / n - .17; k = max(1, round((b - a) / .4))
        for j in range(k):
            with g.push(T(a + (b - a) * (j + .5) / k, .14, z + .12)): g.lathe([(.05, 0), (.095, .2), (.04, .5), (.06, h - .14)], 5, mat, sharp=95)
def hedge(g, x0, y0, x1, y1, h=.55, z=0, kind="clipped"):
    """Clipped hedge; long ones are cut so that the leaves keep their size."""
    L, W = x1 - x0, y1 - y0
    for i in range(max(1, round(max(L, W) / 1.4))): k = max(1, round(max(L, W) / 1.4)); a = (x0 + L * i / k, y0, x0 + L * (i + 1) / k, y1) if L >= W else (x0, y0 + W * i / k, x1, y0 + W * (i + 1) / k); g.box(a[0], a[1], z - .05, a[2], a[3], z + h, "c:" + kind, .05, skip="d")
def cone(g, x, y, z=0, r=.55, h=1.9, kind="clipped"):
    n = 7 if g.far else 10; k = 5
    for i in range(k): a, b = i / k, (i + 1) / k; f = lambda t: r * (1 - t) ** .85 + .03; g.push(T(x, y, z)); g.lathe([(f(a), .1 + h * a), (f(b) if i < k - 1 else 0, .1 + h * b)], n, "c:" + kind, uvs=None); g.m.pop()
