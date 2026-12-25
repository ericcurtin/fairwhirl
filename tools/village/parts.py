# SPDX-License-Identifier: Apache-2.0
"""Building parts: walls with recessed openings, tiled roofs, balconies, awnings, plants."""
import math
from mathutils import Vector as V, Matrix, noise
from kit import T, R, S, Geo, pi

# ---------- openings and walls ----------
def outline(o, grow=0.0):
    """Opening outline from bottom left, counter-clockwise seen from outside."""
    x0, x1, z0, z1 = o["x"] - o["w"] / 2 - grow, o["x"] + o["w"] / 2 + grow, o["z"], o["z"] + o["h"] + grow
    if not o.get("arch"): return [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]
    rise = o["arch"] * o["w"] / 2 if o["arch"] < 1 else o["w"] / 2; rise += grow * (rise / (o["w"] / 2)); zs = z1 - rise; c = o["x"]; n = o.get("seg", 10); hw = o["w"] / 2 + grow
    return [(x0, z0), (x1, z0)] + [(c + hw * math.cos(pi * i / n), zs + rise * math.sin(pi * i / n)) for i in range(n + 1)]

def leafy_box(g, x, y, z, w, kind="geranium", box="paint:clay"):
    g.box(x - w / 2, y - .22, z, x + w / 2, y, z + .2, box, .015, skip="" if not g.far else "bd")
    if g.far and not g.fine: g.blob((x, y - .11, z + .3), w * .3, "paint:bush_red" if kind == "geranium" else "paint:bush_pink", 1, .3, .6, x); return
    with g.push(T(x, y - .11, z + .26)): g.clump((0, -.03, 0), w * .5, .13, .15, int(10 * w) + 3, .42, "leaf:" + kind)

def shutters(g, o, col, ang, d=.045):
    w, h = o["w"] / 2, o["h"]; m = "paint:shutter_" + col
    for s in (-1, 1):
        hx = o["x"] + s * (o["w"] / 2 + .02); a = ang if isinstance(ang, (int, float)) else ang[0 if s < 0 else 1]
        with g.push(T(hx, -.035, o["z"]) @ R(-s * a if s > 0 else a) @ (S(-1, 1, 1) if s > 0 else S(1))):
            # closed leaf spans +x from the hinge; ang swings it outwards to lie on the wall
            if g.far: g.quad((0, -d, 0), (w, -d, 0), (w, -d, h), (0, -d, h), m) if a < 1 else None
            if g.far and a >= 1: g.box(0, 0, 0, w, d, h, m, skip="fdlrt" if g.tiny else "fd")
            if not g.far: g.box(0, -d if a < 1 else 0, 0, w, 0 if a < 1 else d, h, "paint:shutter_" + col, .008 if h > 5 else 0)

def railing(g, pts, h=.95, step=.13, mat="paint:iron", r=.009):
    """Iron railing along points at floor height."""
    for a, b in zip(pts, pts[1:]):
        a, b = V(a), V(b); L = (b - a).length; d = (b - a).normalized(); n = max(1, round(L / step)); s = V((-d.y, d.x, 0))
        for z, t in ((h, .028), (.08, .014)):
            q = [a + V((0, 0, z)) + s * i * t + V((0, 0, j * t * .7)) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]; e = b - a
            for i in range(4): j = (i + 1) % 4; g.quad(q[i], q[i] + e, q[j] + e, q[j], mat) if False else g.quad(q[j], q[j] + e, q[i] + e, q[i], mat)
        for i in range(n + 1):
            p = a + d * L * i / n; w = r * (1.8 if i in (0, n) else 1); c = [p + d * x * w + s * y * w for x, y in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
            for k in range(4): l = (k + 1) % 4; g.quad(c[k], c[l], c[l] + V((0, 0, h)), c[k] + V((0, 0, h)), mat)

def balustrade(g, a, b, h=.95, mat="paint:trim", posts=True):
    """Turned stone balusters under a coping."""
    a, b = V(a), V(b); d = b - a; L = d.length; ang = math.atan2(d.y, d.x)
    with g.push(Matrix.Translation(a) @ R(ang)):
        if g.fine:
            g.box(0, -.11, 0, L, .11, .12, mat, skip="d"); g.box(0, -.14, h - .12, L, .14, h, mat); n = max(1, round(L / 2.6)); k = 9
            for i in range(n + 1): x = L * i / n; g.box(x - .13, -.13, .1, x + .13, .13, h - .1, mat, skip="td")
            for i in range(n * k):
                if i % k: x = L * i / n / k; q = [(x - .055, 0, .12), (x + .055, 0, .12), (x + .055, 0, h - .12), (x - .055, 0, h - .12)]; g.poly(q, mat); g.poly([(a, .01, c) for a, _, c in q[::-1]], mat)
            return
        if g.far: g.box(0, -.1, 0, L, .1, h, mat, skip="d"); return
        g.box(0, -.11, 0, L, .11, .12, mat, .015); g.box(-.02, -.14, h - .12, L + .02, .14, h, mat, .025)
        n = max(1, round(L / 2.6)) if posts else 1
        for i in range(n + 1): x = L * i / n; g.box(x - .13, -.13, .1, x + .13, .13, h + .02, mat, .015, skip="d")
        for i in range(n):
            x0, x1 = L * i / n + .13, L * (i + 1) / n - .13; k = max(1, round((x1 - x0) / .27))
            for j in range(k):
                with g.push(T(x0 + (x1 - x0) * (j + .5) / k, 0, .12)): g.lathe([(.045, 0), (.075, .22), (.03, .5), (.05, h - .24)], 5, mat, sharp=95)

def balcony(g, x, z, w, d=.95, rail="iron", box=None, slab="paint:trim"):
    g.box(x - w / 2, -d, z - .16, x + w / 2, 0, z, slab, .03, skip="b")
    if not g.far:
        g.box(x - w / 2 + .05, -d + .05, z - .22, x + w / 2 - .05, 0, z - .15, slab, .02, skip="b")
        for s in (-1, 1): cx = x + s * (w / 2 - .35); g.box(cx - .08, -d * .7, z - .4, cx + .08, 0, z - .2, slab, .02, skip="b"); g.box(cx - .08, -d * .35, z - .58, cx + .08, 0, z - .38, slab, .02, skip="b")
    p = [(x - w / 2 + .04, 0, z), (x - w / 2 + .04, -d + .04, z), (x + w / 2 - .04, -d + .04, z), (x + w / 2 - .04, 0, z)]
    if g.far: g.box(x - w / 2, -d, z, x + w / 2, -d + .1, z + .85, "paint:trim" if rail != "iron" else "paint:dark", skip="d")
    elif rail == "iron": railing(g, p)
    elif rail == "stone":
        for a, b in zip(p, p[1:]): balustrade(g, a, b, posts=False)
    if box: leafy_box(g, x, -d - .0, z + .62, w * .86, box)

def awning(g, x, z, w, d=1.3, col="red", drop=.55):
    n = max(1, round(w / 1.2)); m = "paint:awn_" + col
    for i in range(n):
        a, b = x - w / 2 + w * i / n, x - w / 2 + w * (i + 1) / n
        for f in (1, -1):
            q = [(a, -d, z - drop), (b, -d, z - drop), (b, 0, z), (a, 0, z)]; uv = [(0, 0), (1, 0), (1, 1), (0, 1)]
            v = [(a, -d, z - drop - .22), (b, -d, z - drop - .22), (b, -d, z - drop), (a, -d, z - drop)]
            if f < 0:
                if g.far: continue
                q = [(p[0], p[1], p[2] - .012) for p in q[::-1]]; uv = uv[::-1]; v = [(p[0], p[1] + .012, p[2]) for p in v[::-1]]
            g.poly(q, m, uv); g.poly(v, m, uv)
    if not g.far:
        for s in (-1, 1): g.poly([(x + s * w / 2, 0, z), (x + s * w / 2, -d, z - drop), (x + s * w / 2, 0, z - drop)][::s], m, [(0, 1), (.1, 0), (0, 0)][::s]); g.tube((x + s * (w / 2 - .06), -.02, z - drop - .5), (x + s * (w / 2 - .06), -d + .05, z - drop - .03), .014, "paint:iron", 5)

def lamp(g, x, z):
    if g.far: return
    g.path([(x, 0, z), (x, -.22, z + .16), (x, -.38, z + .12), (x, -.4, z + .02)], .014, "paint:iron", 5)
    with g.push(T(x, -.4, z - .32)): g.lathe([(.05, 0), (.1, .24)], 6, "paint:cloth_yellow", sharp=10); g.lathe([(.12, .24), (.12, .26), (.03, .34), (0, .35)], 6, "paint:iron", sharp=10); g.lathe([(0, -.02), (.06, -.02), (.06, .01)], 6, "paint:iron", sharp=10)

def wall(g, w, z0, z1, ops, mat, plinth=None, lines=()):
    """Wall in the x-z plane at y = 0, seen from -y. plinth = (material, height)."""
    far = g.far; xs, zs = {0.0, w}, {z0, z1}; xs.update(l for l in lines if 0 < l < w)
    if plinth: zs.add(plinth[1])
    if not far: zs.update(z for z in (z0 + .5, z1 - .5) if z0 < z < z1)
    for o in ops:
        xs.update((round(o["x"] - o["w"] / 2, 4), round(o["x"] + o["w"] / 2, 4))); zs.update((round(o["z"], 4), round(o["z"] + o["h"], 4)))
    xs, zs = sorted(xs), sorted(zs); inside = lambda x, z: any(abs(x - o["x"]) < o["w"] / 2 and o["z"] < z < o["z"] + o["h"] for o in ops)
    for j in range(len(zs) - 1):
        a, b = zs[j], zs[j + 1]
        if b - a < 1e-3: continue
        m = plinth[0] if plinth and b <= plinth[1] + 1e-4 else mat; i = 0
        while i < len(xs) - 1:
            k = i + 1
            if xs[k] - xs[i] < 1e-3 or inside((xs[i] + xs[k]) / 2, (a + b) / 2): i = k; continue
            if far:                                     # merge runs in the far version
                while k < len(xs) - 1 and not inside((xs[k] + xs[k + 1]) / 2, (a + b) / 2): k += 1
            g.quad((xs[i], 0, a), (xs[k], 0, a), (xs[k], 0, b), (xs[i], 0, b), m, [(xs[i], a), (xs[k], a), (xs[k], b), (xs[i], b)]); i = k
    for o in ops: opening(g, o, mat)

def opening(g, o, mat):
    far = g.far
    if far and o.get("arch"): o = dict(o, seg=6)
    if g.tiny and o.get("kind", "win") in ("win", "french", "door"): o = dict(o, depth=0.0, seg=4)
    ol = outline(o); n = len(ol); d = o.get("depth", .2); kind = o.get("kind", "win"); x0, x1, zt = o["x"] - o["w"] / 2, o["x"] + o["w"] / 2, o["z"] + o["h"]
    if o.get("arch"):
        P = ol[2:]; h = len(P) // 2
        for i in range(len(P) - 1):
            c = (x1, zt) if i < h else (x0, zt); a, b = P[i], P[i + 1]; g.poly([(c[0], 0, c[1]), (b[0], 0, b[1]), (a[0], 0, a[1])], mat, [c, b, a])
        g.poly([(x0, 0, zt), (P[h][0], 0, P[h][1]), (x1, 0, zt)], mat, [(x0, zt), P[h], (x1, zt)]) if abs(P[h][1] - zt) > 1e-3 else None
    rm = o.get("reveal", mat); c = V((o["x"], 0, o["z"] + o["h"] / 2)); arch = bool(o.get("arch"))
    for i in range(n):
        a, b = ol[i], ol[(i + 1) % n]
        if i == 0 and (kind in ("door", "french", "shop", "open") or (kind == "win" and o.get("sill", True) and not far)) and not o.get("sillface"): continue
        if i == 0 and kind == "loggia": a, b = (a[0], a[1] + .03), (b[0], b[1] + .03)
        nn = None
        if arch and 2 <= i < n - 1: f = lambda p: V((c.x - p[0], 0, (zt - o["w"] / 2) - p[1])).normalized(); nn = [f(a), f(a), f(b), f(b)]
        g.poly([(a[0], 0, a[1]), (b[0], 0, b[1]), (b[0], d, b[1]), (a[0], d, a[1])], rm if i or kind == "loggia" else "paint:trim", None, nn and [nn[0], nn[2], nn[2], nn[0]])
    if kind == "open": return
    pane = o.get("pane", {"win": "paint:win_white", "door": "paint:door_green", "french": "paint:french", "shop": "paint:shop", "loggia": mat, "vent": "paint:dark"}[kind])
    if kind == "loggia":                                # deep gallery: back wall with a door
        g.poly([(p[0], d, p[1]) for p in ol], mat, ol)
        if not far:
            k = min(1.0, o["w"] * .55); g.box(o["x"] - k / 2 - .07, d - .05, o["z"], o["x"] + k / 2 + .07, d, o["z"] + min(2.2, o["h"] * .8) + .07, "paint:trim", skip="bd", front="paint:trim"); g.quad((o["x"] - k / 2, d - .055, o["z"]), (o["x"] + k / 2, d - .055, o["z"]), (o["x"] + k / 2, d - .055, o["z"] + min(2.2, o["h"] * .8)), (o["x"] - k / 2, d - .055, o["z"] + min(2.2, o["h"] * .8)), pane if pane != mat else "paint:french")
    else:
        u = lambda p: ((p[0] - x0) / o["w"], (p[1] - o["z"]) / o["h"]); g.poly([(p[0], d, p[1]) for p in ol], pane, [u(p) for p in ol])
    t = o.get("trim")
    if t:                                               # raised surround
        tw, tp = o.get("tw", .13), .035; ou = outline(o, tw); r = range(1, n) if kind in ("door", "french", "shop", "loggia", "win", "open") else range(n)
        for i in r:
            j = (i + 1) % n; a, b, c1, d1 = ol[i], ol[j], ou[i], ou[j]
            g.quad((c1[0], -tp, c1[1]), (d1[0], -tp, d1[1]), (b[0], -tp, b[1]), (a[0], -tp, a[1]), t, None if not t.startswith("paint") else [(.1, .1), (.9, .1), (.9, .9), (.1, .9)])
            if not far: g.quad((c1[0], 0, c1[1]), (d1[0], 0, d1[1]), (d1[0], -tp, d1[1]), (c1[0], -tp, c1[1]), t); g.quad((a[0], -tp, a[1]), (b[0], -tp, b[1]), (b[0], 0, b[1]), (a[0], 0, a[1]), t)
        if o.get("key") and not far: g.box(o["x"] - .11, -.08, zt - .02, o["x"] + .11, 0, zt + .3, t, .02, skip="b")
    if o.get("sill", kind == "win"): e = tw + .04 if t else .08; g.box(x0 - e, -.12, o["z"] - .09, x1 + e, .02 if far else d, o["z"], "paint:trim", .015, skip="b" if not far else "bdlr" if g.tiny else "bd")
    if o.get("sh"): shutters(g, o, o["sh"], o.get("ang", 2.95))
    if o.get("balc"): balcony(g, o["x"], o["z"], o.get("bw", o["w"] + 1.3), o.get("bd", .95), o.get("rail", "iron"), o["balc"] if isinstance(o["balc"], str) else None)
    if o.get("box"): leafy_box(g, o["x"], -.1, o["z"] - .02, o["w"] * 1.05, o["box"])
    if o.get("awn"): awning(g, o["x"], zt + .35, o["w"] + .7, 1.3, o["awn"])
    if o.get("hood") and (g.fine or not far): g.box(x0 - .25, -.32, zt + .16, x1 + .25, 0, zt + .26, "paint:trim", .02, skip="b"); g.box(x0 - .18, -.2, zt + .08, x1 + .18, 0, zt + .17, "paint:trim", .02, skip="b")

# ---------- roofs ----------
WAVE = ((0, 0), (.16, .62), (.5, 1), (.84, .62))
def slope(g, pts, soffit="paint:trim", amp=.055, thick=.07):
    """Tiled roof face. The first edge of pts is the eave."""
    P = [V(p) for p in pts]; n = Geo.normal(P); u = (P[1] - P[0]).normalized(); w = n.cross(u); o = P[0]; q = [((p - o).dot(u), (p - o).dot(w)) for p in P]
    if g.far:
        g.poly([p + n * thick for p in P], "roof", [(a, b) for a, b in q]); a, b = P[0], P[1]; g.quad(a - n * .06, b - n * .06, b + n * thick, a + n * thick, "paint:clay"); g.poly([p - n * .06 for p in P][::-1], soffit); return
    u0, u1 = min(a for a, _ in q), max(a for a, _ in q); cuts = []; k = math.floor(u0 / .25)
    while k * .25 < u1:
        for f, h in WAVE: cuts.append((k * .25 + f * .25, h * amp))
        k += 1
    cuts.append((k * .25, 0))
    for (a, ha), (b, hb) in zip(cuts, cuts[1:]):
        if b <= u0 + 1e-5 or a >= u1 - 1e-5: continue
        pl = q
        for lim, keep in ((a, 1), (b, -1)):
            out = []
            for i in range(len(pl)):
                s, t = pl[i], pl[(i + 1) % len(pl)]; ds, dt = (s[0] - lim) * keep, (t[0] - lim) * keep
                if ds >= -1e-9: out.append(s)
                if ds * dt < -1e-14: f = ds / (ds - dt); out.append((s[0] + (t[0] - s[0]) * f, s[1] + (t[1] - s[1]) * f))
            pl = out
            if len(pl) < 3: break
        if len(pl) < 3: continue
        H = lambda x: ha + (hb - ha) * (x - a) / (b - a); f3 = lambda p, h: o + u * p[0] + w * p[1] + n * h
        g.poly([f3(p, thick + H(p[0])) for p in pl], "roof", pl, [n] * len(pl))
        e = sorted([p for p in pl if abs(p[1]) < 1e-5])
        if len(e) >= 2: c, d = e[0], e[-1]; g.quad(f3(c, -.03), f3(d, -.03), f3(d, thick + H(d[0])), f3(c, thick + H(c[0])), "paint:clay")
    g.poly([p - n * .03 for p in P][::-1], soffit)

def cap(g, a, b, r=.13, up=(0, 0, 1)):
    """Row of half-round tiles from low point a to high point b."""
    a, b = V(a), V(b); d = b - a; L = d.length; d.normalize(); s = d.cross(V(up)).normalized(); w = s.cross(d); n = 1 if g.far else max(1, round(L / .42)); k = 3 if g.far else 6
    for i in range(n):
        p0, p1 = a + d * L * i / n, a + d * (L * (i + 1) / n + (0 if g.far else .03)); r0, r1 = (r, r) if g.far else (r * 1.1, r * .9)
        ring = lambda p, q: [(p + (s * math.cos(t) + w * math.sin(t)) * q, (s * math.cos(t) + w * math.sin(t))) for t in (pi * j / k for j in range(k + 1))]
        A, B = ring(p0, r0), ring(p1, r1); v0 = (i % 10) * .4
        for j in range(k): g.poly([A[j][0], A[j + 1][0], B[j + 1][0], B[j][0]][::-1], "roof", [(j / k * .25, v0 + .02), ((j + 1) / k * .25, v0 + .02), ((j + 1) / k * .25, v0 + (L if g.far else .38)), (j / k * .25, v0 + (L if g.far else .38))][::-1], [A[j][1], A[j + 1][1], B[j + 1][1], B[j][1]][::-1])
        if not g.far: g.poly([q[0] for q in A], "paint:clay")
        if not g.far and i == n - 1: g.poly([q[0] for q in B][::-1], "paint:clay")

def roof(g, x0, y0, x1, y1, z, kind="hip", pitch=.42, oe=.45, og=.28, wallmat=None, soffit="paint:trim"):
    """Tiled roof over a rectangle. Kinds: hip, gx (ridge along x), gy, shed (rises to the back)."""
    if kind == "gy":
        with g.push(T((x0 + x1) / 2, (y0 + y1) / 2) @ R(pi / 2)): w, d = x1 - x0, y1 - y0; return roof(g, -d / 2, -w / 2, d / 2, w / 2, z, "gx", pitch, oe, og, wallmat, soffit)
    if kind == "shed":
        X0, X1, Y0, h = x0 - og, x1 + og, y0 - oe, (y1 - y0) * pitch; slope(g, [(X0, Y0, z - oe * pitch), (X1, Y0, z - oe * pitch), (X1, y1, z + h), (X0, y1, z + h)], soffit)
        for x in (X0, X1):
            cap(g, (x, Y0, z - oe * pitch + .07), (x, y1, z + h + .07), .1)
            if not g.far: q = [(x, Y0, z - oe * pitch - .08), (x, y1, z + h - .08), (x, y1, z + h + .1), (x, Y0, z - oe * pitch + .1)]; g.poly(q[::-1] if x == X0 else q, "paint:trim")
        if wallmat:
            for x, s in ((x0, 1), (x1, -1)): p = [(x, y0, z), (x, y1, z + h), (x, y1, z)][::s]; g.poly(p, wallmat, [(q[1], q[2]) for q in p])
        return z + h
    if kind == "gx":
        ym = (y0 + y1) / 2; zr = z + (ym - y0) * pitch; ze = z - oe * pitch; X0, X1 = x0 - og, x1 + og
        slope(g, [(X0, y0 - oe, ze), (X1, y0 - oe, ze), (X1, ym, zr), (X0, ym, zr)], soffit); slope(g, [(X1, y1 + oe, ze), (X0, y1 + oe, ze), (X0, ym, zr), (X1, ym, zr)], soffit)
        cap(g, (X0 - .03, ym, zr + .08), (X1 + .03, ym, zr + .08), .15)
        for x in (X0, X1):
            for y in (y0 - oe, y1 + oe):
                cap(g, (x, y, ze + .08), (x, ym, zr + .08), .1)
                if not g.far: q = [(x, y, ze - .08), (x, ym, zr - .08), (x, ym, zr + .1), (x, y, ze + .1)]; q = q if (x == X0) == (y > ym) else q[::-1]; g.poly(q, "paint:trim")
        if wallmat:
            for x, s in ((x0, 1), (x1, -1)): p = [(x, y1, z), (x, y0, z), (x, ym, zr)][::s]; g.poly(p, wallmat, [(q[1], q[2]) for q in p])
        return zr
    if (x1 - x0) < (y1 - y0) - 1e-6:
        with g.push(T((x0 + x1) / 2, (y0 + y1) / 2) @ R(pi / 2)): w, d = x1 - x0, y1 - y0; return roof(g, -d / 2, -w / 2, d / 2, w / 2, z, "hip", pitch, oe, og, wallmat, soffit)
    X0, X1, Y0, Y1 = x0 - oe, x1 + oe, y0 - oe, y1 + oe; ze = z - oe * pitch; h = (Y1 - Y0) / 2; zr = ze + h * pitch; ym = (y0 + y1) / 2; a, b = V((X0 + h, ym, zr)), V((X1 - h, ym, zr)); flat = (b - a).length < .05
    c = [V((X0, Y0, ze)), V((X1, Y0, ze)), V((X1, Y1, ze)), V((X0, Y1, ze))]
    slope(g, [c[0], c[1], b] + ([] if flat else [a]), soffit); slope(g, [c[2], c[3], a] + ([] if flat else [b]), soffit); slope(g, [c[1], c[2], b], soffit); slope(g, [c[3], c[0], a], soffit)
    up = V((0, 0, .07))
    for p, q in ((c[0], a), (c[3], a), (c[1], b), (c[2], b)): cap(g, p + up, q + up, .12)
    if not flat: cap(g, a + up * 1.2, b + up * 1.2, .15)
    return zr

def chimney(g, x, y, z, h=1.1, mat="stucco:cream", w=.55):
    if g.fine:
        for s in (-1, 1): g.poly([(x - s * (w / 2 + .1), y - s * .34, z + h + .24), (x + s * (w / 2 + .1), y - s * .34, z + h + .24), (x + s * (w / 2 + .1), y, z + h + .45), (x - s * (w / 2 + .1), y, z + h + .45)], "roof")
        g.box(x - w / 2, y - .2, z - 1, x + w / 2, y + .2, z + h + .24, mat, skip="d"); return
    if g.far: g.box(x - w / 2, y - .2, z - 1, x + w / 2, y + .2, z + h, mat, skip="d"); g.box(x - w / 2 - .06, y - .26, z + h, x + w / 2 + .06, y + .26, z + h + .12, "paint:clay", skip="d"); return
    g.box(x - w / 2, y - .22, z - 1, x + w / 2, y + .22, z + h, mat, .03, skip="d"); g.box(x - w / 2 - .05, y - .27, z + h - .08, x + w / 2 + .05, y + .27, z + h, "paint:trim", .02)
    for s in (-1, 0, 1): g.box(x + s * (w / 2 - .05) - .05, y - .2, z + h, x + s * (w / 2 - .05) + .05, y + .2, z + h + .22, mat, skip="td")
    with g.push(T(x, y, z + h + .22)):
        for s in (1, -1):
            with g.push(R(0 if s > 0 else pi)): slope(g, [(-w / 2 - .1, -.34, 0), (w / 2 + .1, -.34, 0), (w / 2 + .1, 0, .17), (-w / 2 - .1, 0, .17)], "paint:clay", .035, .04)
        for s in (-1, 1): g.poly([(s * (w / 2 + .09), -s * .34, -.02), (s * (w / 2 + .09), s * .34, -.02), (s * (w / 2 + .09), 0, .2)], "paint:clay")
        cap(g, (-w / 2 - .1, 0, .2), (w / 2 + .1, 0, .2), .08)

# ---------- volumes ----------
def sides(x0, y0, x1, y1):
    return {"f": (T(x0, y0), x1 - x0), "r": (T(x1, y0) @ R(pi / 2), y1 - y0), "b": (T(x1, y1) @ R(pi), x1 - x0), "l": (T(x0, y1) @ R(-pi / 2), y1 - y0)}

def volume(g, x0, y0, x1, y1, z0, z1, mat, ops=None, roofk="hip", plinth=None, cornice=True, bands=(), found=1.2, skip="", quoin=None, pitch=.42, oe=.45, parapet=None, lines=(), og=.28):
    """A block with openings per side ({'f': [...], ...}), corner chamfers, cornice, roof and a foundation skirt."""
    ops = ops or {}; b = 0 if g.far else .05; sd = sides(x0, y0, x1, y1)
    for k, (M, w) in sd.items():
        if k in skip: continue
        with g.push(M):
            oo = [dict(o, x=o["x"] - b) for o in ops.get(k, [])]
            with g.push(T(b, 0)): wall(g, w - 2 * b, z0, z1, oo, mat, plinth, lines)
            if b:
                for za, zb, m in ((z0, plinth[1], plinth[0]), (plinth[1], z1, mat)) if plinth else ((z0, z1, mat),):
                    g.poly([(w - b, 0, za), (w, b, za), (w, b, zb), (w - b, 0, zb)], m, [(w, za), (w + .07, za), (w + .07, zb), (w, zb)], [V((0, -1, 0)), V((1, 0, 0)), V((1, 0, 0)), V((0, -1, 0))])
            if found: g.quad((0, -.04, z0 - found), (w, -.04, z0 - found), (w, -.04, z0 + .06), (0, -.04, z0 + .06), "rubble" if plinth is None else plinth[0]); g.quad((0, -.04, z0 + .06), (w, -.04, z0 + .06), (w, 0, z0 + .09), (0, 0, z0 + .09), "paint:trim") if not g.far else None
            if quoin and k in "fb" + ("lr" if not g.far else ""):
                n = round((z1 - z0 - .3) / .42)
                for i in range(n if not g.far else 0):
                    for s in (0, 1):
                        q = .42 if i % 2 == (k in "fb") else .26; a = z0 + .1 + i * .42; xa, xb = (-.025, q) if s == 0 else (w - q, w + .025); g.box(xa, -.025, a, xb, .02, a + .38, quoin, skip="b" + ("r" if s else "l"))
    p = .0
    for z in bands: g.box(x0 - .05, y0 - .05, z - .07, x1 + .05, y1 + .05, z + .07, "paint:trim", .02)
    if cornice and roofk:
        if roofk == "hip": xs = ((x0, y0, x1, y1),)
        elif roofk == "gx": xs = ((x0, y0, x1, y0 + .1), (x0, y1 - .1, x1, y1))
        elif roofk == "gy": xs = ((x0, y0, x0 + .1, y1), (x1 - .1, y0, x1, y1))
        else: xs = ((x0, y0, x1, y0 + .1),)
        for a, c, d, e in xs:
            for q, h0, h1 in (((.09, .42, .28), (.17, .29, .14)) if not g.far else ((.12, .4, .12),)):
                ax, ay = (q, q) if roofk == "hip" else (0.0, q) if roofk in ("gx", "shed") else (q, 0.0); g.box(a - ax, c - ay, z1 - h0, d + ax, e + ay, z1 - h1, "paint:trim", .02, skip="t")
    if roofk: return roof(g, x0, y0, x1, y1, z1, roofk, pitch, oe, og, wallmat=mat)
    # flat roof terrace with a parapet
    ph = .95 if parapet is None else parapet; g.quad((x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1), "tilefloor" if not g.far else "paint:sand")
    if ph:
        for k, (M, w) in sd.items():
            e = 0 if k in "fb" else .22
            with g.push(M): g.box(e, 0, z1 - .02, w - e, .22, z1 + ph, mat, 0, skip="d" if k in "fb" else "dlr"); g.box(-.05 if not e else .28, -.06, z1 + ph, w + .05 if not e else w - .28, .28, z1 + ph + .09, "paint:trim", .025)
    return z1

def row(xs, z, w=1.0, h=1.45, **k): return [dict(x=x, z=z, w=w, h=h, **k) for x in xs]
def spread(w, n, m=None): m = w / n / 2 if m is None else m; return [w / 2] if n == 1 else [m + (w - 2 * m) * i / (n - 1) for i in range(n)]

# ---------- bits ----------
def stairs(g, w, n, rise=.17, run=.3, mat="block", side="stucco:cream", solid=True):
    """Climbs towards +y from the origin."""
    for i in range(n):
        g.box(-w / 2, i * run - .02, i * rise, w / 2, n * run if solid else (i + 1) * run, (i + 1) * rise, mat, .015 if not g.far else 0, skip="bd")
def pot(g, x, y, z=0, r=.24, kind="lemon", h=.5, plant=.45):
    with g.push(T(x, y, z)):
        g.lathe([(r * .62, 0), (r * .95, h * .8), (r * 1.08, h * .82), (r * 1.08, h), (r * .92, h), (r * .9, h * .9), (0, h * .9)], 12 if not g.far else 6, "paint:clay")
        if g.far and not g.fine: g.blob((0, 0, h + plant * .7), plant, "paint:bush", 1); return
        if kind == "cypress": 
            for i in range(9): f = i / 9; g.clump((0, 0, h + .15 + i * plant * .36), .26 * (1 - f * .75), .26 * (1 - f * .75), .2, 6, .42 * (1 - f * .45), "leaf:cypress")
        else: g.tube((0, 0, h * .85), (0, 0, h + plant * .7), .025, "paint:woodd", 5, caps=False); g.clump((0, 0, h + plant * .9), plant * .7, plant * .7, plant * .65, 26, plant * .95, "leaf:" + kind)
def vine(g, pts, r=.35, dens=9, kind="bougain", size=.55, depth=.16):
    """Climber on a wall at y = 0 along (x, z) points."""
    if g.far and not g.fine:
        for x, z in pts: g.blob((x, -.05, z), r * 1.5, "paint:bush_pink", 1, .3, .8, x)
        return
    P = [V((x, -.05, z)) for x, z in pts]; g.path(P, .03, "paint:woodd", 5)
    for a, b in zip(P, P[1:]):
        for _ in range(int((b - a).length * dens) + 1):
            c = a.lerp(b, g.rng.random()) + V((g.rng.gauss(0, r * .6), 0, g.rng.gauss(0, r * .5))); dd = g.rng.random() * depth + .06
            g.card((c.x, -dd, c.z), (g.rng.uniform(-.5, .5), -1, g.rng.uniform(-.2, .7)), size * g.rng.uniform(.7, 1.25), "leaf:" + (kind if g.rng.random() < .82 else "vine"), g.rng.uniform(0, 6.28), (c.x, .5, c.z - .2))
def laundry(g, a, b, seed=1, n=6):
    a, b = V(a), V(b); L = (b - a).length; d = (b - a).normalized(); s = V((-d.y, d.x, 0)); f = lambda t: a.lerp(b, t) - V((0, 0, 4 * .06 * L * t * (1 - t)))
    P = [f(i / 12) for i in range(13)]; g.path(P, .006, "paint:grey", 3, False); t = .06; cl = ["linen", "cloth_sky", "cloth_coral", "linen", "cloth_yellow", "awn_blue"]
    for i in range(n):
        w = g.rng.uniform(.5, .95) / L; h = g.rng.uniform(.55, 1.1)
        if t + w > .96: break
        m = "paint:" + cl[(i + seed) % len(cl)]; ph = g.rng.random() * 6; q = lambda u, v: f(t + w * u) + V((0, 0, -v * h)) + s * (.09 * v * math.sin(u * 7 + ph) + .05 * v * v)
        for k in range(4):
            for j in range(3):
                c = [q(k / 4, (j + 1) / 3), q((k + 1) / 4, (j + 1) / 3), q((k + 1) / 4, j / 3), q(k / 4, j / 3)]; uv = [(k / 4, 1 - (j + 1) / 3), ((k + 1) / 4, 1 - (j + 1) / 3), ((k + 1) / 4, 1 - j / 3), (k / 4, 1 - j / 3)]
                sm = lambda u, v: (q(u + .02, v) - q(u - .02, v)).cross(q(u, v - .02) - q(u, v + .02)).normalized(); C4 = [sm(k / 4, (j + 1) / 3), sm((k + 1) / 4, (j + 1) / 3), sm((k + 1) / 4, j / 3), sm(k / 4, j / 3)]
                N = Geo.normal(c)                       # same diagonal on both sides, or they cut through each other
                for t3 in ((0, 1, 2), (0, 2, 3)): P3, U3 = [c[i] for i in t3], [uv[i] for i in t3]; M3 = [C4[i] for i in t3]; g.poly(P3, m, U3, M3); g.poly([p - N * .006 for p in P3[::-1]], m, U3[::-1], [-n for n in M3[::-1]])
        t += w + g.rng.uniform(.03, .12) / L * 2
