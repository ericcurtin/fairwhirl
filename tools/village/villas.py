# SPDX-License-Identifier: Apache-2.0
"""Large low villas of a warm western coast, and their garages: wings round a court, broad roofs of clay tiles or grey shakes.
Usage: blender -b -P villas.py -- <tex dir> <out dir> [names...]   The front, with the court or the terrace, faces the course."""
import sys, os
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kit
from kit import *
from parts import *

ARG = sys.argv[sys.argv.index("--") + 1:]; TEXD, OUT, ONLY = ARG[0].rstrip("/") + "/", ARG[1].rstrip("/") + "/", ARG[2:]
P = {}
def piece(f): P[f.__name__] = f; return f
C = lambda c: "stucco:" + c
TILE["shakes"] = 3.4
kit.CUSTOM["shakes"] = lambda: kit.material("shakes_grey", "shakes_c.jpg", lin("b9bec0"), "shakes_n.jpg", rough=.9)

def plainly(g, f, *a, **k):
    """Runs f with few faces: planes for roofs instead of single tiles."""
    was, g.far = g.far, True
    try: return f(g, *a, **k)
    finally: g.far = was

def cover(g, x0, y0, x1, y1, z, kind, pitch, oe, shakes, wallmat):
    """A roof over a wing, of tiles or of shakes."""
    if g.bare:
        m = "shakes" if shakes else "roof*" + g.clay; e = oe * pitch; X0, X1, Y0, Y1 = x0 - oe, x1 + oe, y0 - oe, y1 + oe; ze = z - e; q = lambda *p: g.poly(p, m, [(0, 0)] * len(p))
        if kind == "gy": xm = (x0 + x1) / 2; zr = z + (x1 - x0) / 2 * pitch; a, b = y0 - .5, y1 + .5; q((X0, b, ze), (X0, a, ze), (xm, a, zr), (xm, b, zr)); q((X1, a, ze), (X1, b, ze), (xm, b, zr), (xm, a, zr)); [g.poly([(x0, y, z), (x1, y, z), (xm, y, zr)][::s], wallmat) for y, s in ((y0, 1), (y1, -1))]; return zr
        if kind == "gx": ym = (y0 + y1) / 2; zr = z + (y1 - y0) / 2 * pitch; a, b = x0 - .5, x1 + .5; q((a, Y0, ze), (b, Y0, ze), (b, ym, zr), (a, ym, zr)); q((b, Y1, ze), (a, Y1, ze), (a, ym, zr), (b, ym, zr)); [g.poly([(x, y1, z), (x, y0, z), (x, ym, zr)][::s], wallmat) for x, s in ((x0, 1), (x1, -1))]; return zr
        h = min(X1 - X0, Y1 - Y0) / 2; zr = ze + h * pitch; u, v = ((X0 + h, (Y0 + Y1) / 2, zr), (X1 - h, (Y0 + Y1) / 2, zr)) if X1 - X0 > Y1 - Y0 else (((X0 + X1) / 2, Y0 + h, zr), ((X0 + X1) / 2, Y1 - h, zr)); c = [(X0, Y0, ze), (X1, Y0, ze), (X1, Y1, ze), (X0, Y1, ze)]
        if X1 - X0 > Y1 - Y0: q(c[0], c[1], v, u); q(c[1], c[2], v); q(c[2], c[3], u, v); q(c[3], c[0], u)
        else: q(c[0], c[1], u); q(c[1], c[2], v, u); q(c[2], c[3], v); q(c[3], c[0], u, v)
        return zr
    n = len(g.p); clay = "*" + g.clay; top = plainly(g, roof, x0, y0, x1, y1, z, kind, pitch, oe, .5, wallmat)
    if shakes:
        for i in range(n, len(g.p)):
            p, uv, m, nn = g.p[i]
            if m == "roof": g.p[i] = (p, uv, "shakes", nn)
            elif m == "paint:clay": g.p[i] = (p, uv, "paint:grey", nn)
    else: g.p[n:] = [(p, uv, m + clay if m in ("roof", "paint:clay") else m, nn) for p, uv, m, nn in g.p[n:]]
    return top

def free(wings, i, side):
    """Stretches of a side that no other wing hides, in metres from its left end seen from outside."""
    x0, y0, x1, y1 = wings[i]["at"]; L = x1 - x0 if side in "fb" else y1 - y0; cut = []
    for j, o in enumerate(wings):
        a0, b0, a1, b1 = o["at"]
        if j == i: continue
        if side in "fb":
            y = y0 - .3 if side == "f" else y1 + .3
            if b0 < y < b1 and a0 < x1 and a1 > x0: cut.append((a0 - x0, a1 - x0) if side == "f" else (x1 - a1, x1 - a0))
        else:
            x = x1 + .3 if side == "r" else x0 - .3
            if a0 < x < a1 and b0 < y1 and b1 > y0: cut.append((b0 - y0, b1 - y0) if side == "r" else (y1 - b1, y1 - b0))
    out, at = [], 0.0
    for a, b in sorted(cut):
        if a > at: out.append((at, min(a, L)))
        at = max(at, b)
    if at < L: out.append((at, L))
    return out

def over(o, x, y, pitch):
    """Height of a wing's roof above a point, 0 beside it."""
    a0, b0, a1, b1 = o["at"]; k = o.get("roof", "hip"); dx, dy = min(x - a0, a1 - x), min(y - b0, b1 - y)
    if dx <= 0 or dy <= 0: return 0
    return o["h"] + o.get("pitch", pitch) * (dy if k == "gx" else dx if k == "gy" else min(dx, dy))

def panes(g, L, h, ops, m):
    """For the distance: a wall in one piece with its windows laid on it. Arches are dark, only gates stay open."""
    if g.bare:
        g.quad((0, 0, 0), (L, 0, 0), (L, 0, h), (0, 0, h), m)
        for o in ops: a, b, e = o["x"] - o["w"] / 2, o["x"] + o["w"] / 2, 0 if o.get("arch") else .08; g.quad((a - e, -.07, o["z"] - e), (b + e, -.07, o["z"] - e), (b + e, -.07, o["z"] + o["h"] + e), (a - e, -.07, o["z"] + o["h"] + e), "paint:dark" if o.get("arch") else o.get("pane", "paint:french" if o.get("kind") == "french" else "paint:win_white"))
        return
    deep = [o for o in ops if o.get("kind") == "open"]; wall(g, L, 0, h, [dict(o, trim=None) for o in deep], m)
    for o in ops:
        if o in deep: continue
        if o.get("arch"):
            for e, y, m_ in ((.14, -.03, "paint:trim"), (0, -.07, "paint:dark")): g.poly([(x, y, z) for x, z in outline(dict(o, seg=4), e)], m_) if e == 0 or L < 24 else None
            continue
        a, b, z0, z1 = o["x"] - o["w"] / 2, o["x"] + o["w"] / 2, o["z"], o["z"] + o["h"]; e = .16; g.quad((a - e, -.03, z0 - e), (b + e, -.03, z0 - e), (b + e, -.03, z1 + e), (a - e, -.03, z1 + e), o.get("trim") or "paint:trim"); g.quad((a, -.07, z0), (b, -.07, z0), (b, -.07, z1), (a, -.07, z1), o.get("pane", "paint:french" if o.get("kind") == "french" else "paint:win_white"))
        for q in (a - o["w"] / 2 - .05, b + .05) if o.get("sh") else (): g.quad((q, -.07, z0), (q + o["w"] / 2, -.07, z0), (q + o["w"] / 2, -.07, z1), (q, -.07, z1), "paint:shutter_" + o["sh"])

def villa(g, wings, mat, shakes=False, sh="green", base="rubble", pitch=.40, oe=.75, pane="paint:win_white", frame="paint:trim"):
    """wings: at (x0, y0, x1, y1), h (height of the eaves), roof (hip, gx, gy), and openings of its own by side."""
    for i, w in enumerate(wings):                       # two walls in one line would hide each other's windows: the later one steps back
        q = list(w["at"])
        for o in wings[:i]:
            p = o["at"]
            for k in range(4):
                a, b = (k + 1) % 2, (k + 1) % 2 + 2
                if abs(q[k] - p[k]) < .01 and q[a] < p[b] and p[a] < q[b]: q[k] += .35 if k < 2 else -.35
        w["at"] = tuple(q)
    for i, w in enumerate(wings):
        x0, y0, x1, y1 = w["at"]; h, m, own = w["h"], w.get("mat", mat), w.get("own", {}); floors = max(1, round(h / 3.1))
        for k, (M, L) in sides(x0, y0, x1, y1).items():
            ops = []
            if k in own: ops = own[k]
            else:
                for a, b, fl in [(a, b, 0) for a, b in free(wings, i, k)] + [(0, L, fl) for fl in range(1, floors)]:
                    n = int((b - a + .6) / 3.3)
                    for x in spread(b - a, n) if n else []:
                        q = M @ V((a + x, -.3, 0))
                        if fl and any(over(o, q.x + e, q.y, pitch) > fl * 3.1 + .75 for j, o in enumerate(wings) if j != i for e in (-.7, .7)): continue
                        tall = k == "f" and fl == 0
                        o = dict(x=a + x, z=fl * 3.1 + (.12 if tall else .95), w=1.5 if tall else 1.15, h=2.25 if tall else 1.4, trim=frame, pane="paint:french" if tall else pane, kind="french" if tall else "win", tw=.12)
                        if not tall and sh: o["sh"] = sh
                        ops.append(o)
            with g.push(M):
                (panes if g.far else lambda g, L, h, o, m: wall(g, L, 0, h, o, m))(g, L, h, [dict(o) for o in ops], m); g.quad((0, -.05, -4), (L, -.05, -4), (L, -.05, .1), (0, -.05, .1), base)
                if not g.far: g.quad((0, -.05, .1), (L, -.05, .1), (L, 0, .14), (0, 0, .14), base)
        w["top"] = cover(g, x0, y0, x1, y1, h, w.get("roof", "hip"), w.get("pitch", pitch), oe, shakes, m)

def stack(g, x, y, top, w=1.3, d=.9, mat="rubble", z0=0):
    """Broad chimney with a cope and two pots."""
    if g.bare: g.box(x - w / 2, y - d / 2, max(z0, top - 4), x + w / 2, y + d / 2, top + .16, mat, skip="d"); return
    g.box(x - w / 2, y - d / 2, z0, x + w / 2, y + d / 2, top, mat, skip="td"); g.box(x - w / 2 - .1, y - d / 2 - .1, top, x + w / 2 + .1, y + d / 2 + .1, top + .16, "paint:trim")
    for s in (-1, 1) if not g.far else (): g.box(x + s * w * .25 - .14, y - .14, top + .16, x + s * w * .25 + .14, y + .14, top + .55, "paint:clay", skip="d")

def yard(g, a, b, h=1.7, t=.3, mat="stucco:cream", gate=None):
    """Wall of a court from a to b, with a tiled cope. gate: metres along it where an arch stands."""
    a, b = V((*a, 0)), V((*b, 0)); L = (b - a).length
    if g.bare:
        with g.push(Matrix.Translation(a) @ R(math.atan2(b.y - a.y, b.x - a.x))):
            [g.box(p, 0, -4, q, t, h + .12, mat, skip="d") for p, q in (((0, L),) if gate is None else ((0, gate - .9), (gate + .9, L)))]
            if gate is not None: g.box(gate - 1.7, 0, 2.5, gate + 1.7, t, 3.6, mat)
        return
    with g.push(Matrix.Translation(a) @ R(math.atan2(b.y - a.y, b.x - a.x))):
        for p, q in ((0, L),) if gate is None else ((0, gate - 1.7), (gate + 1.7, L)):
            g.box(p, 0, -4, q, t, h, mat, skip="d"); g.box(p - .06, -.1, h, q + .06, t + .1, h + .12, "paint:clay")
        if gate is not None:
            with g.push(T(gate - 1.7, 0)): wall(g, 3.4, -.2, 3.0, [dict(x=1.7, z=0, w=1.7, h=2.45, kind="open", arch=1, trim="paint:trim", tw=.14, depth=t + .1)], mat)
            with g.push(T(gate + 1.7, t + .1) @ R(pi)): wall(g, 3.4, -.2, 3.0, [dict(x=1.7, z=0, w=1.7, h=2.45, kind="open", arch=1, depth=.02)], mat)
            for s in (-1, 1): g.box(gate + s * 1.7 - .02, 0, -.2, gate + s * 1.7 + .02, t + .1, 3.0, mat, skip="d")
            plainly(g, roof, gate - 1.7, 0, gate + 1.7, t + .1, 3.0, "gx", .5, .3, .2, mat)

def terrace(g, x0, y0, x1, y1, z=.1, mat="tilefloor", wall_=None):
    m = mat if not g.far else "paint:sand"; g.quad((x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z), m)
    for k, (M, L) in sides(x0, y0, x1, y1).items():
        if k == "b": continue
        with g.push(M): g.quad((0, 0, -4), (L, 0, -4), (L, 0, z), (0, 0, z), "rubble" if g.far else mat)

def pergola(g, x0, y0, x1, y1, z=2.7, green=True):
    """Beams on posts, with a climber over them."""
    if g.bare: g.quad((x0, y0, z + .4), (x1, y0, z + .4), (x1, y1, z + .4), (x0, y1, z + .4), "paint:bush" if green else "paint:woodd"); return
    n = max(2, round((x1 - x0) / 3))
    for i in range(n + 1): x = x0 + (x1 - x0) * i / n; g.box(x - .13, y0 - .13, 0, x + .13, y0 + .13, z, "paint:trim", skip="d")
    g.box(x0 - .4, y0 - .1, z, x1 + .4, y0 + .1, z + .22, "paint:woodd"); k = max(3, round((x1 - x0) / (.9 if not g.far else 2.4)))
    for i in range(k + 1): x = x0 + (x1 - x0) * i / k; g.box(x - .06, y0 - .5, z + .2, x + .06, y1, z + .36, "paint:woodd", skip="b")
    if green and g.far: g.box(x0, y0, z + .36, x0 + (x1 - x0) * .6, y1, z + .55, "paint:bush", skip="d")
    elif green:
        for _ in range(int((x1 - x0) * 9)): p = V((x0 + (x1 - x0) * g.rng.random() * .7, y0 + (y1 - y0) * g.rng.random(), z + .4 + g.rng.random() * .15)); g.card(p, (g.rng.uniform(-.4, .4), g.rng.uniform(-.6, .2), 1), g.rng.uniform(.7, 1.1), "leaf:" + ("bougain" if g.rng.random() < .3 else "vine"), g.rng.uniform(0, 6.28), p - V((0, 0, 1)))

def arcade(L, n, w=2.0, h=2.5, depth=2.0): return [dict(x=x, z=.05, w=w, h=h, kind="loggia", arch=1, trim="paint:trim", tw=.14, depth=depth) for x in spread(L, n)]
def gates(xs, w=2.6): return [dict(x=x, z=0, w=w, h=2.3, kind="shop", pane="paint:planks", trim="paint:trim", tw=.12, depth=.22) for x in xs]

# ---------- the villas ----------
@piece
def villa_a(g):
    """Cream walls, clay tiles: an L with a taller corner, a walled court in front of it. 26 x 18."""
    m = C("cream"); W = [dict(at=(-13, 1, 7, 9), h=3.3, own={"f": arcade(20, 5)[2:] + [dict(x=2.6, z=.12, w=1.5, h=2.25, kind="french", trim=TRIM), dict(x=6.0, z=.12, w=1.5, h=2.25, kind="french", trim=TRIM)]}), dict(at=(5, -9, 13, 9), h=3.3), dict(at=(3.4, 1.6, 9.6, 8.4), h=6.0, roof="hip")]
    villa(g, W, m, sh="brown"); stack(g, -8.5, 5.6, 6.3, mat=m); stack(g, 13.1, -3.5, 5.6, 1.0, 1.5, m)
    yard(g, (-12.97, -8.6), (5, -8.6), mat=m, gate=10.5); yard(g, (-13, 1), (-13, -8.57), mat=m); terrace(g, -12.7, -8.4, 5, 1)
    [pot(g, x, -.1, .1, .3, "lemon", .5, .5) for x in (-10.9, -5.2) if not g.far]
@piece
def villa_b(g):
    """White walls, clay tiles: a long middle with gables of two wings to the front, a pergola between them. 29 x 17."""
    m = C("white"); W = [dict(at=(-14.5, -1, 14.5, 7), h=3.4), dict(at=(-14.5, -8.5, -7.5, 7), h=3.4, roof="gy"), dict(at=(8, -6.5, 14.5, 7), h=3.4, roof="gy"), dict(at=(-6, .4, 3, 8.5), h=6.2)]
    villa(g, W, m, sh="green"); stack(g, 5.6, 3, 6.6, mat=m); stack(g, -14.6, 0, 6.3, 1.0, 1.7, m); terrace(g, -7.5, -6.5, 8, -1); pergola(g, -6.6, -5.2, 7.2, -1)

@piece
def villa_c(g):
    """Grey shakes and a rubble base, gables, tall windows and stone chimneys. 30 x 18."""
    m = C("cream"); W = [dict(at=(-15, 0, 10, 8), h=3.2, roof="gx", pitch=.62), dict(at=(-4, -7, 4, 8), h=3.6, roof="gy", pitch=.72, mat="rubble", own={"f": [dict(x=4, z=.15, w=4.2, h=2.9, kind="french", pane="paint:shop", trim=TRIM, tw=.16)]}), dict(at=(8, -8, 15, 9.5), h=3.2, roof="gy", pitch=.62)]
    villa(g, W, m, True, None, pitch=.62, oe=.6); stack(g, -9.5, 5.2, 7.2); stack(g, 4.3, -3.4, 7.4, 1.0, 1.9); stack(g, 11.5, 3.5, 6.8)
    terrace(g, -14.5, -5.5, -4, 0); pergola(g, -14, -4.6, -5, 0, green=False)
@piece
def villa_d(g):
    """Very large, peach walls and clay tiles: a U round a court with arcades. 41 x 25."""
    m = C("peach"); W = [dict(at=(-20.5, 3, 20.5, 12.5), h=3.5, own={"f": [dict(o, x=o["x"] + 8.5) for o in arcade(24, 7, 2.2, 2.7)]}), dict(at=(-20.5, -12.5, -11.5, 12.5), h=3.5), dict(at=(12.5, -9.5, 20.5, 12.5), h=3.5), dict(at=(-5, 4, 7, 13), h=6.5), dict(at=(-20, 2, -12, 10), h=6.5)]
    villa(g, W, m, sh="brown", oe=.85); stack(g, 10.4, 8.5, 6.9, mat=m); stack(g, -8.2, 8.4, 6.9, mat=m); stack(g, 20.7, -2, 6.3, 1.0, 1.8, m)
    yard(g, (-11.5, -9.2), (12.5, -9.2), 1.2, mat=m, gate=12); terrace(g, -11.5, -9, 12.5, 3); g.lathe([(2.0, .1), (2.0, .55), (0, .5)] if g.far else [(2.0, .1), (2.0, .55), (1.7, .55), (1.7, .4), (.3, .4), (.25, 1.3), (.8, 1.4), (0, 1.5)], 6 if g.far else 14, "paint:trim")

@piece
def villa_e(g):
    """Very large, white with grey shakes: an H with a tall hall, bays and a covered terrace. 40 x 24."""
    m = C("white"); W = [dict(at=(-20, -11, -11, 11), h=3.4, roof="hip"), dict(at=(11, -12, 20, 12), h=3.4), dict(at=(-12, -1, 12, 8), h=6.2), dict(at=(-4, -5, 4, 0), h=6.2, roof="gy", own={"f": [dict(x=4, z=.12, w=3.6, h=2.6, kind="french", pane="paint:shop", trim=TRIM), dict(x=2.2, z=4.0, w=1.3, h=1.6, trim=TRIM), dict(x=5.8, z=4.0, w=1.3, h=1.6, trim=TRIM)]})]
    villa(g, W, m, True, None, pitch=.52, oe=.7); stack(g, -7.5, 6, 9.8); stack(g, 7.5, 6, 9.8); stack(g, -20.2, 2, 6.6, 1.0, 1.9); stack(g, 20.2, -4, 6.6, 1.0, 1.9)
    terrace(g, -11, -8.5, 11, -1, .12); pergola(g, 4.6, -5, 10.6, -1)
@piece
def garage_a(g):
    """Garage with a room above, clay tiles. 10 x 8."""
    m = C("cream"); villa(g, [dict(at=(-5, -4, 5, 4), h=3.0, own={"f": gates((2.7, 7.3))}), dict(at=(-1.8, -3, 4.8, 4), h=6.0, roof="hip", own={"f": [dict(x=x, z=3.7, w=1.1, h=1.2, trim=TRIM) for x in (1.8, 4.8)]})], m, sh="brown")
@piece
def garage_b(g):
    """Garage or guest house, grey shakes. 11 x 8."""
    m = C("white"); villa(g, [dict(at=(-5.5, -4, 5.5, 4), h=3.0, roof="gx", pitch=.65, own={"f": gates((2.2, 5.4)) + [dict(x=9.0, z=0, w=1.1, h=2.2, kind="door", pane="paint:door_green", trim=TRIM)]})], m, True, None); stack(g, 5.6, .8, 6.4, .9, 1.4)
TRIM = "paint:trim"

def means():
    """Mean colours of the surfaces in the atlas, as factors for its white."""
    im = kit.image("far_c.jpg"); W, H = im.size; a = np.empty(W * H * 4, np.float32); im.pixels.foreach_get(a); a = a.reshape(H, W, 4)[::-1, :, :3]; a = np.where(a <= .04045, a / 12.92, ((a + .055) / 1.055) ** 2.4)
    cell = lambda c: a[c[1] * H // 2048:(c[1] + c[3]) * H // 2048, c[0] * W // 2048:(c[0] + c[2]) * W // 2048].mean((0, 1)); return {k: cell(c) / cell(kit.ATLAS["paint"]["white"]) for k, c in list(kit.ATLAS["far"].items()) + [("paint:" + k, c) for k, c in kit.ATLAS["paint"].items()]}

def barest(polys):
    """Everything but windows in one plain colour, so that few corners are left."""
    M = means(); out = []
    for p, uv, m, nn in polys:
        if m.split(":")[-1].split("_")[0] in ("win", "french", "shop", "planks", "door"): out += kit.to_atlas([(p, uv, m, nn)]); continue
        m, _, tint = m.partition("*"); c = np.array(M[m] if m in M else M["paint:planks"] * np.array(lin("b0dcff")[:3]) if m == "shakes" else M["paint:sand"]) * np.array(lin(tint)[:3] if tint else (1, 1, 1)); c = np.clip(c * {"roof": (.95, .93, .91), "shakes": (.85, .89, .95)}.get(m, (1, 1, 1)), 0, 1); c = np.where(c <= .0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - .055)
        out += [(a, b, "far*" + "".join("%02x" % round(float(x) * 255) for x in c), d) for a, b, _, d in kit.to_atlas([(p, [(.5, .5)] * len(p), "paint:white", nn)])]
    return out

def distant(polys):
    """The atlas of far houses has no shakes: boards in grey stand for them."""
    out = []
    for p, uv, m, nn in polys:
        m, _, tint = m.partition("*")
        if Geo.normal(p).z < -.7: continue              # undersides
        if m == "shakes":
            u = [q[0] for q in uv]; v = [q[1] for q in uv]; a, b = min(u), max(u) - min(u); c, d = min(v), max(v) - min(v)
            pl = [(P, (x - a, (y - c) * (2 if d > 2 else 1) / max(d, 1e-6)), nn and nn[i]) for i, (P, (x, y)) in enumerate(zip(p, uv))]
            for k in range(2 if d > 2 else 1):          # two bands of boards on a slope
                q = kit.clip(kit.clip(pl, 1, k, 1), 1, k + 1, -1)
                if len(q) > 2: out += [(p_, uv_, "far*b0dcff", n_) for p_, uv_, _, n_ in kit.to_atlas([([v[0] for v in q], [(min(v[1][0] / max(b, 1e-6), 1), v[1][1] - k) for v in q], "paint:planks", None)])]
        else:
            k = {"stucco": .4, "roof": .6}.get(m.split(":")[0], .5 if m == "rubble" and max(q[0] for q in uv) - min(q[0] for q in uv) > 4 else 1)   # fewer cuts where the picture repeats
            out += kit.to_atlas([(p, [(x * k, y * k) for x, y in uv] if k != 1 else uv, m, nn)]) if not tint else [(a, b, c + "*" + tint, d) for a, b, c, d in kit.to_atlas([(p, [(x * k, y * k) for x, y in uv], m, nn)])]
    return out

def main():
    col = os.path.join(os.path.dirname(os.path.abspath(__file__)), "colours.json")
    for n in P:
        if ONLY and n not in ONLY: continue
        for step in range(3):                           # as it is, from 140 m on (phones 40 m), and for phones from 200 m on
            far = step > 0; clear(); setup(TEXD, col, "" if far else "_s"); Geo.tiny = far; g = Geo(sum(map(ord, n)), far=far); g.bare = step == 2; g.ridge = 2 if far else 3
            g.clay = {"villa_a": "b4a8a2", "villa_b": "a29088", "villa_d": "c2b4aa"}.get(n, "aa9c94"); P[n](g); f = n + ("", "_lod1", "_lod2")[step]; q = seen(g.p, 220 if far else 90)
            ob = mesh(f"lod{step}" if far else n, (q, distant, barest)[step](q) if far else q, ao=5 if far else 3, rays=32, ground=False, ao_floor=.3); Geo.tiny = False
            export(OUT + f + ".glb", [ob]); d = ob.dimensions; print("PIECE", f, tris(ob), [round(d[0], 1), round(d[2], 1), round(d[1], 1)], [m.name for m in ob.data.materials], flush=True)
if __name__ == "__main__": main()
