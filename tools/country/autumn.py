# SPDX-License-Identifier: Apache-2.0
"""Autumn: painted boards, field stone and shingles under red maples."""
from country import *
from links import lantern, vane
from heath import steam

WH, OAK, FS, SH = "c:white", "c:darkwood", "fieldstone:grey", "shakes:brown"

def pumpkin(g, x, y, z=0, r=.2):
    n = 7 if g.far or r < .16 else 12; rows = []; m = 5
    for i in range(m + 1): a = pi * i / m; rows.append([(x + math.sin(a) * r * (1 - .10 * (j % 2)) * math.cos(2 * pi * j / n), y + math.sin(a) * r * (1 - .10 * (j % 2)) * math.sin(2 * pi * j / n), z + r * .78 * (1 - math.cos(a)) - (r * .1 if i in (0, m) else 0) * (1 if i else -1)) for j in range(n)])
    grid(g, rows, "c:pumpkin", True); g.far or g.tube((x, y, z + r * 1.42), (x + r * .15, y, z + r * 1.85), r * .13, "c:bark", 4, r * .08)
def logs_(g, x0, y0, x1, y1, z0, z1, out=.32):
    """Crossing log ends on the corners."""
    n = round((z1 - z0) / .34)
    for i in range(n if not g.far else 0):
        z = z0 + (z1 - z0) * (i + .5) / n
        for x, s in ((x0, -1), (x1, 1)):
            for y, t in ((y0, -1), (y1, 1)): g.tube((x - s * .1, y, z), (x + s * out, y, z), .15, OAK, 6) if i % 2 else g.tube((x, y - t * .1, z), (x, y + t * out, z), .15, OAK, 6)
def logwall(g, x0, y0, x1, y1, z0, z1, ops=None, **k):
    """Log house: boards in the plane, round logs between the openings in front of it."""
    block(g, x0, y0, x1, y1, z0, z1, "planking", ops, None, **k)
    if g.far: return
    n = round((z1 - z0) / .34); h = (z1 - z0) / n
    for s, (M, w) in sides(x0, y0, x1, y1).items():
        if s in k.get("skip", ""): continue
        with g.push(M):
            for i in range(n):
                z = z0 + h * (i + .5); a = 0.0
                for o in sorted((o for o in (ops or {}).get(s, []) if o["z"] - .2 < z < o["z"] + o["h"] + .2), key=lambda o: o["x"]) + [None]:
                    b = o["x"] - o["w"] / 2 - o.get("tw", .1) if o else w
                    if b > a + .05: g.poly([(a, 0, z - h / 2), (b, 0, z - h / 2), (b, -.09, z - h * .2), (a, -.09, z - h * .2)], "planking"); g.poly([(a, -.09, z - h * .2), (b, -.09, z - h * .2), (b, -.09, z + h * .2), (a, -.09, z + h * .2)], "planking"); g.poly([(a, -.09, z + h * .2), (b, -.09, z + h * .2), (b, 0, z + h / 2), (a, 0, z + h / 2)], "planking")
                    if o: a = o["x"] + o["w"] / 2 + o.get("tw", .1)
    logs_(g, x0, y0, x1, y1, z0, z1)
def truss(g, x0, x1, y, z, h, mat=OAK):
    """King-post truss in front of a gable."""
    m = (x0 + x1) / 2; g.box(x0, y - .14, z - .14, x1, y + .14, z + .14, mat, .02); g.box(m - .12, y - .12, z, m + .12, y + .12, z + h - .1, mat, .02); [g.tube((m + s * .1, y, z + .25), (m + s * (x1 - m) * .52, y, z + h * .46), .11, mat, 5) for s in (-1, 1)]

@piece(lod=True)
def clubhouse_lodge(g):
    F = .9; w_ = lambda xs, z, w=1.15, h=1.5, **k: win(xs, z, w, h, "casement", "c:green", bars=2, tw=.12, sillm="c:greywood", barm="c:cream", **k)
    with g.push(T(0, 0, F)):
        # great hall, its glass gable to the front
        a, b, c, d, e, p = -5.6, 5.6, -4.2, 6.4, 4.2, .95; zr = e + 5.6 * p
        o = [dict(x=x, z=.1, w=1.7, h=2.55, kind="french", pane="c:door_glazed", trim=OAK, tw=.12, depth=.2) for x in (3.6, 5.6, 7.6)] + [dict(x=x, z=2.95, w=1.7, h=1.15, pane="c:casement", trim=OAK, tw=.12, depth=.2, bars=0, sill=False) for x in (3.6, 5.6, 7.6)] + w_([1.35, 9.85], .8, 1.05, 1.6)
        logwall(g, a, c, b, d, 0, e, {"f": o, "b": w_([2.2, 5.6, 9.0], .9)}, base=FS)
        with g.push(T(a, c)): gable(g, 11.2, e, 5.6 * p, "shakes:brown", dict(x=5.6, z=e + .35, w=3.4, h=2.3, kind="win", pane="c:casement", trim=OAK, tw=.14, depth=.2, bars=0, sill=False)); [g.box(x - .07, .02, e + .35, x + .07, .2, e + 2.65, OAK) for x in (4.75, 5.6, 6.45)]
        with g.push(T(b, d) @ R(pi)): gable(g, 11.2, e, 5.6 * p, "shakes:brown", w_(5.6, e + 1.0, 1.4, 1.5)[0])
        gable_roof(g, a, c, b, d, e, p, "shakes:green", .7, 1.5, "c:darkwood", OAK, .14, "y", (1, .5)); truss(g, a - .3, b + .3, c - 1.35, e + .1, 5.6 * p, OAK)
        for x in (-5.5, 5.5): g.box(x - .55, c - 1.85, -F - 1, x + .55, c - .75, 1.2, FS, .05, skip="d"); g.box(x - .62, c - 1.92, 1.2, x + .62, c - .68, 1.34, "c:stone", .02); g.push(T(x, c - 1.3)); g.lathe([(.2, 1.3), (.18, e)], 9, OAK); g.m.pop(); [g.tube((x, c - 1.3, 3.0), (x - (1 if x > 0 else -1) * 1.1, c - 1.3, e), .1, OAK, 5)]
        # stone chimney beside the hall
        g.box(-7.3, 2.2, -F - 1, -5.5, 4.6, 6.4, FS, .06, skip="d"); g.box(-7.0, 2.5, 6.4, -5.6, 4.3, zr + 1.7, FS, .05, skip="d"); g.box(-7.15, 2.35, zr + 1.7, -5.45, 4.45, zr + 1.95, "c:stone", .03); [g.box(-6.6 + i * .7 - .2, 3.2, zr + 1.95, -6.6 + i * .7 + .2, 3.6, zr + 2.4, "c:terracotta") for i in (0, .9)]
        # wings with a long porch
        for s in (-1, 1):
            xa, xb = sorted((s * 5.6, s * 15.6)); q = (.0, 0, 0); f = (w_([1.7, 8.2], .85) + door(5.0, 1.1, 2.2, "plank_oak", "c:green")) if s < 0 else w_([1.7, 4.95, 8.2], .85); logwall(g, xa, -1.0, xb, 5.4, 0, 2.9, {"f": f, "b": w_([1.8, 5, 8.2], .85), "l" if s < 0 else "r": w_([1.7, 4.7], .85)}, skip="r" if s < 0 else "l", base=FS, gables="x", pitch=.85, gops={k: w_(3.2, 3.6, 1.2, 1.2)[0] for k in "lr"})
            z1 = gable_roof(g, xa + (.0 if s < 0 else -1.0), -1.0, xb + (1.0 if s < 0 else 0), 5.4, 2.9, .85, "shakes:green", .5, .6, "c:darkwood", OAK, .12, ends=(1, 0) if s < 0 else (0, 1)); [dormer(g, s * x, .2, 2.9 + 1.2 * .85, 1.6, 1.4, .85, "shakes:green", "shakes:brown", "casement", barge=OAK) for x in (8.6, 12.6)]
            plane(g, [(xa if s < 0 else xa + .1, -3.7, 2.35), (xb - (.1 if s < 0 else 0), -3.7, 2.35), (xb - (.1 if s < 0 else 0), -1.2, 3.0), (xa if s < 0 else xa + .1, -1.2, 3.0)], "shakes:green", .1, OAK, "c:timber"); g.box(min(s * 6.0, s * 15.6), -3.55, 2.1, max(s * 6.0, s * 15.6), -3.35, 2.35, OAK, .02)
            X = (15.4, 12.2, 9.1); [(g.push(T(s * x, -3.45)), g.lathe([(.15, 0), (.13, 2.15)], 8, OAK), g.m.pop(), [g.tube((s * x, -3.45, 1.55), (s * x + t * .55, -3.45, 2.12), .06, OAK, 4) for t in (-1, 1)]) for x in X]; stack(g, s * 14.2, 2.2, z1 - .4, z1 + 1.5, 1.1, 1.1, FS, 2)
        # deck: boards, rail, steps, chairs
        g.quad((-15.8, -7.4, 0), (15.8, -7.4, 0), (15.8, -.9, 0), (-15.8, -.9, 0), "planking:grey"); g.box(-15.8, -7.45, -.3, 15.8, -7.4, .01, OAK)
    g.quad((-15.7, -7.3, -2), (15.7, -7.3, -2), (15.7, -7.3, F - .28), (-15.7, -7.3, F - .28), FS); [g.quad(*[(s * 15.7, y, z) for y, z in ([(-7.3, -2), (-.9, -2), (-.9, F), (-7.3, F)] if s > 0 else [(-.9, -2), (-7.3, -2), (-7.3, F), (-.9, F)])], FS) for s in (-1, 1)]
    for p in ([(-2.2, -7.3), (-15.7, -7.3), (-15.7, -1.0)], [(2.2, -7.3), (15.7, -7.3), (15.7, -1.0)]): railing(g, [(*q, F) for q in p], .95, .32, "c:darkwood", .03)
    for i in range(5): g.box(-2.1, -9.0 + i * .34, -.6, 2.1, -7.3, F * (i + 1) / 5 - .02, "c:greywood", .01, skip="bd")
    for s in (-1, 1): g.box(s * 2.45 - .35, -9.2, -1, s * 2.45 + .35, -7.3, F + .25, FS, .05, skip="d"); g.box(s * 2.45 - .42, -9.27, F + .25, s * 2.45 + .42, -7.25, F + .37, "c:stone", .02); [pumpkin(g, s * 2.45 + x, y, F + .37, r) for x, y, r in ((-.12, -8.9, .22), (.15, -8.45, .17), (-.1, -8.0, .2))]; lantern(g, s * 3.0, -4.35, F + 2.2)
    for i, x in enumerate((-13.6, -10.4, -7.4, 7.4, 10.4, 13.6)): table(g, x, -5.6, F, .1 * (-1) ** i) if i % 3 else [bench(g, x + t * .75, -5.2, F, t * .35, .75, "c:red" if t < 0 else "c:green") for t in (-1, 1)]
    for x in (-6.9, 7.6, 11.0): bench(g, x, -1.6, F, 0, 1.7)
    for i in range(34 if not g.far else 0): r_, k = divmod(i, 9); g.tube((15.0 - k * .2 - .1 * (r_ % 2), -1.9, F + .1 + r_ * .17), (15.0 - k * .2 - .1 * (r_ % 2), -1.4, F + .1 + r_ * .17), .09, "c:bark", 6)
    for s in (-1, 1): [bush(g, s * (3.9 + i * 1.6), -8.0, 0, .55, ("autumn", "clipped", "bed_mixed")[i % 3]) for i in range(7)]
    flagpole(g, -11.5, -9.6, 0, 9.5, "c:orange", "c:cream"); [lamppost(g, s * 5.0, -9.0, 0, 3.0) for s in (-1, 1)]
    return [steam(g, -6.3, 3.4, F + zr + 2.4, 1.5, 4.2)]

@piece
def covered_bridge(g):
    """z = 0 is the water, the deck lies 1.9 m above it; the road runs along x."""
    D, L, W, H = 1.9, 10.0, 2.45, 3.6; U = "upright:red"
    for s in (-1, 1):
        x0, x1 = sorted((s * 7.6, s * L)); g.box(x0, -W - .5, -2.5, x1, W + .5, D - .35, FS, .08, skip="d"); g.box(x0 - .08, -W - .58, D - .37, x1 + .08, W + .58, D - .18, "c:stone", .03)
        for t in (-1, 1): g.box(min(s * 9.2, s * 11.2), t * (W + .55) - .3, -2.5, max(s * 9.2, s * 11.2), t * (W + .55) + .3, D + .5, FS, .06, skip="d"); g.box(min(s * 9.1, s * 11.3), t * (W + .55) - .38, D + .5, max(s * 9.1, s * 11.3), t * (W + .55) + .38, D + .62, "c:stone", .02)
    [g.quad((a, -q, D), (b, -q, D), (b, q, D), (a, q, D), "planking:grey") for a, b, q in ((-11.2, -10, W + .3), (-10, 10, W - .05), (10, 11.2, W + .3))]; [g.box(-8, y - .15, D - .55, 8, y + .15, D - .02, OAK, 0) for y in (-W + .2, 0, W - .2)]; g.quad((-10, W, D - .05), (10, W, D - .05), (10, -W, D - .05), (-10, -W, D - .05), OAK)
    for s in (-1, 1):                                   # sides: boards below, open lattice with the beams above
        for M, m in ((T(-10, -W) if s < 0 else T(10, W) @ R(pi), U), (T(10, -W + .2) @ R(pi) if s < 0 else T(-10, W - .2), "planking")):
            with g.push(M): face(g, 20, D - .4, D + 1.75, [], m); face(g, 20, D + 2.75, D + H, [], m); [g.quad((a, 0, D + 1.75), (b, 0, D + 1.75), (b, 0, D + 2.75), (a, 0, D + 2.75), m) for a, b in ((0, 1.2), (18.8, 20))]
        y = s * (W - .1); g.box(-8.8, y - .13, D + 1.68, 8.8, y + .13, D + 1.78, "c:white", .01); g.box(-8.8, y - .10, D + 2.72, 8.8, y + .10, D + 2.8, "c:white", .01)
        for i in range(9): x = -8.8 + i * 2.2; g.box(x - .09, y - .06, D, x + .09, y + .06, D + H, OAK); i < 8 and [g.tube((x + (0 if t else 2.2), y + (.02 if t else -.02), D + .2), (x + (2.2 if t else 0), y + (.02 if t else -.02), D + H - .2), .045, OAK, 4, caps=False) for t in (0, 1)]
    # portals: white frame, red gable
    for s in (-1, 1):
        with g.push(T(-10, W) @ R(-pi / 2) if s < 0 else T(10, -W) @ R(pi / 2)):
            w = 2 * W; o = dict(x=W, z=D, w=3.7, h=3.35, kind="open", arch=.22, trim="c:white", tw=.18, depth=.14); face(g, w, D, D + H, [o], U); gable(g, w, D + H, W * .85, U); g.box(W - .55, -.06, D + H + .45, W + .55, .02, D + H + .85, "c:white", .01, skip="b"); lantern(g, W, -.0, D + H - .55)
        with g.push(T(-10 + .14, -W) @ R(pi / 2) if s < 0 else T(10 - .14, W) @ R(-pi / 2)): face(g, 2 * W, D, D + H, [dict(x=W, z=D, w=3.7, h=3.35, kind="open", arch=.22, trim=None, depth=.02)], "planking")
    gable_roof(g, -10, -W, 10, W, D + H, .85, "shakes:grey", .45, .75, "c:lead", "c:white", .12, under="c:darkwood"); [g.box(x - .08, -W, D + H - .15, x + .08, W, D + H + .02, OAK) for x in (-7.5, -4.5, -1.5, 1.5, 4.5, 7.5)]
    [tuft(g, s * g.rng.uniform(8, 11.3), t * (W + g.rng.uniform(.9, 1.4)), 0, g.rng.uniform(.4, .7), "shrub", 5) for s in (-1, 1) for t in (-1, 1) for _ in range(3)]

@piece(lod=True)
def white_church(g):
    C, G_ = "clapboard:white", "c:green"; F = .75; w = 11.0; x0, x1, y0, y1, e, p = -5.5, 5.5, -5.6, 9.6, 6.0, .72
    tall = lambda xs: win(xs, 1.1, 1.35, 3.4, "sash", WH, tw=.14, depth=.16, arch=1)
    with g.push(T(0, 0, F)):
        L = [2.2, 5.8, 9.4, 13.0]; block(g, x0, y0, x1, y1, 0, e, C, {"f": [dict(door(2.0, 1.2, 2.6, "door_green", WH, tw=.18)[0]), dict(door(9.0, 1.2, 2.6, "door_green", WH, tw=.18)[0]), dict(door(5.5, 1.7, 3.1, "door_green", WH, tw=.24, depth=.3)[0], arch=1)] + win([2.0, 9.0], 3.6, 1.0, 1.5, "sash", WH), "l": tall(L), "r": tall(L), "b": tall([2.6, 8.4])}, (WH, .3), gables="y", pitch=p, base=FS)
        if not g.far:
            for M in (T(x0, y1) @ R(-pi / 2), T(x1, y0) @ R(pi / 2)):
                with g.push(M): [g.box(x + s * 1.06 - .24, -.05, 1.1, x + s * 1.06 + .24, .01, 3.95, G_, .01, skip="b") for x in L for s in (-1, 1)]
        for x in (x0, x1): g.box(x - .16, y0 - .05, 0, x + .16, y0 + .3, e, WH, .02); g.box(x - .16, y1 - .3, 0, x + .16, y1 + .05, e, WH, .02); g.box(x - .3, y0 - .1, e - .5, x + .3, y1 + .1, e - .15, WH, .03)
        zr = gable_roof(g, x0, y0, x1, y1, e, p, "greyslate", .45, .35, "c:lead", WH, .12, "y")
        # portico
        for i in range(4): x = -4.2 + 2.8 * i; column(g, x, -8.6, 0, 5.2, .34, WH, 14)
        g.box(-4.9, -9.0, 5.2, 4.9, y0, 5.85, WH, .03); pediment(g, -4.9, 4.9, -8.95, 5.95, 2.3, 3.4, WH, C, .3); [plane(g, q, "greyslate", .06, WH) for q in ([(-5.2, y0, 6.08), (-5.2, -9.3, 6.08), (0, -9.3, 8.52), (0, y0, 8.52)], [(5.2, -9.3, 6.08), (5.2, y0, 6.08), (0, y0, 8.52), (0, -9.3, 8.52)])]
        g.box(-5.3, -9.3, -F - 1, 5.3, y0, 0, "c:stone", .02, skip="d")
        # steeple: square stage with a clock, open belfry, eight-sided spire
        cy = -3.4; t = 1.9; z0 = 7.0; g.push(T(0, cy)); block(g, -t, -t, t, t, z0, 11.6, C, {}, None, found=0); g.box(-t - .22, -t - .22, 11.4, t + .22, t + .22, 11.7, WH, .04)
        for k, (M, L_) in sides(-t, -t, t, t).items():
            with g.push(M): n = 10 if g.far else 26; c = [(t + .75 * math.cos(2 * pi * i / n), -.05, 10.2 + .75 * math.sin(2 * pi * i / n)) for i in range(n)]; g.poly(c, "c:clock", [(.5 + .47 * (q[0] - t) / .75, .5 + .47 * (q[2] - 10.2) / .75) for q in c]); [g.box(x - .12, -.05, z0, x + .12, .02, 11.4, WH, .01, skip="b") for x in (.1, L_ - .1)]
        b = 1.5; g.box(-b, -b, 11.7, b, b, 12.2, WH, 0, skip="d"); [g.box(x - .2, y - .2, 12.2, x + .2, y + .2, 14.5, WH, .02) for x in (-b + .2, b - .2) for y in (-b + .2, b - .2)]; block(g, -b, -b, b, b, 12.2, 14.6, C, {k: [dict(x=b, z=12.3, w=1.5, h=2.1, kind="open", arch=1, trim=WH, tw=.12, depth=.3)] for k in "flrb"}, None, found=0); [g.push(M @ T(L_, .3) @ R(pi)) and (face(g, L_, 12.2, 14.6, [dict(x=b, z=12.3, w=1.5, h=2.1, kind="open", arch=1, trim=None, depth=.02)], C), g.m.pop()) for M, L_ in sides(-b, -b, b, b).values()]; g.quad((-b, -b, 12.22), (b, -b, 12.22), (b, b, 12.22), (-b, b, 12.22), "c:lead"); g.quad((-b, b, 14.55), (b, b, 14.55), (b, -b, 14.55), (-b, -b, 14.55), "c:darkwood")
        g.push(T(0, 0, 13.0)); g.lathe([(.55, 0), (.45, .15), (.36, .5), (.2, .75), (0, .8)], 14, "c:brass", sharp=60); g.tube((-1.3, 0, .85), (1.3, 0, .85), .06, OAK, 5); g.m.pop(); g.box(-b - .25, -b - .25, 14.55, b + .25, b + .25, 14.85, WH, .04)
        for x in (-b, b):
            for y in (-b, b): g.push(T(x, y, 14.85)); g.lathe([(.12, 0), (.08, .2), (.14, .45), (0, .95)], 7, WH, sharp=60); g.m.pop()
        n = 8; f = lambda r, a, z: V((r * math.sin(a), -r * math.cos(a), z))
        for i in range(n): a, c = 2 * pi * (i - .5) / n, 2 * pi * (i + .5) / n; u = V((math.cos((a + c) / 2), math.sin((a + c) / 2), 0)); q = [f(1.45, a, 14.85), f(1.45, c, 14.85), f(.04, c, 22.6), f(.04, a, 22.6)]; g.poly(q, "shakes:grey", [(v.dot(u), v.z) for v in q]); g.tube(q[0], q[3], .04, "c:lead", 4, caps=False)
        g.tube((0, 0, 22.4), (0, 0, 23.9), .035, "c:iron", 5); g.blob((0, 0, 22.7), .14, "c:brass", 1, 0); g.far or vane(g, 0, 0, 23.3); g.m.pop()
        stack(g, -2.6, 8.2, zr - 1.6, zr + .8, .8, .7, "redbrick", 0)
    for i in range(4): g.box(-3.4 - i * .32, -10.6 + i * .32, -.6, 3.4 + i * .32, -9.2, F * (i + 1) / 4 - .01, "c:stone", .015, skip="bd")
    for s in (-1, 1): railing(g, [(s * 1.6, -10.5, .25), (s * 1.6, -9.3, F)], .85, .6, "c:iron", .02); [bush(g, s * 6.1, -4.6 + i * 1.8, 0, .55, ("clipped", "autumn")[i % 2]) for i in range(8)]; [pumpkin(g, s * (3.0 + i * .5), -9.0 - .0, F, .2 - .03 * i) for i in range(3)]; bench(g, s * 8.0, -7.4, 0, -s * .5, 1.6, WH)
    pickets(g, (-9, -11.4, 0), (-2.2, -11.4, 0), .95); pickets(g, (2.2, -11.4, 0), (9, -11.4, 0), .95)
    if not g.far: g.push(T(5.0, -10.6)); [g.box(x - .05, -.05, 0, x + .05, .05, 1.7, WH) for x in (-.65, .65)]; g.box(-.6, -.04, .7, .6, .04, 1.5, "c:green", .01); g.box(-.5, -.05, .8, .5, -.04, 1.4, "c:cream"); g.poly([(-.8, -.1, 1.68), (.8, -.1, 1.68), (0, -.1, 2.05)], WH); g.poly([(.8, .1, 1.68), (-.8, .1, 1.68), (0, .1, 2.05)], WH); [(g.quad((-.8 * s, -.1, 1.68), (0, -.1, 2.05), (0, .1, 2.05), (-.8 * s, .1, 1.68), WH), g.quad((-.8 * s, .1, 1.68), (0, .1, 2.05), (0, -.1, 2.05), (-.8 * s, -.1, 1.68), WH)) for s in (-1, 1)]; g.m.pop()

def gambrel(g, x0, y0, x1, y1, z, mat, trim=WH, og=.5, k=(.42, 1.75, .5)):
    """Barn roof with two slopes on each side; the ridge runs along x. Gives the outline of the gable."""
    d = (y1 - y0) / 2; ym = (y0 + y1) / 2; b = d * k[0]; zb = z + b * k[1]; zr = zb + (d - b) * k[2]; X0, X1 = x0 - og, x1 + og
    for s in (-1, 1):
        q = lambda y, z_, x: (x, ym + s * y, z_); A = [q(d + .35, z - .25, X0), q(d + .35, z - .25, X1), q(d - b, zb, X1), q(d - b, zb, X0)]; B = [q(d - b + .06, zb - .03, X0), q(d - b + .06, zb - .03, X1), q(0, zr, X1), q(0, zr, X0)]
        for P_ in (A, B): plane(g, P_ if s < 0 else [P_[1], P_[0], P_[3], P_[2]], mat, .12, trim, "c:darkwood")
    ridge(g, (X0, ym, zr + .1), (X1, ym, zr + .1), .12, "c:lead"); return [(-d, z), (d, z), (d - b, zb), (0, zr), (b - d, zb)], zr
@piece
def barn_red(g):
    U = "upright:red"; x0, x1, y0, y1, e = -9, 5.4, -4.6, 5.2, 3.7; o = [dict(x=7.2, z=0, w=3.4, h=3.1, kind="door", pane="c:barn_door", trim=WH, tw=.16, depth=.1), *win([2.4, 11.9], 1.2, 1.0, 1.1, "mill", WH, bars=0)]
    ol = win([2.4, 7.4], 1.2, 1.0, 1.1, "mill", WH, bars=0) + [dict(x=4.9, z=0, w=1.5, h=2.3, kind="door", pane="c:stable_door", trim=WH, tw=.12, depth=.1)]
    block(g, x0, y0, x1, y1, 0, e, U, {"f": o, "b": win([2.4, 7.2, 11.9], 1.2, 1.0, 1.1, "mill", WH, bars=0), "l": ol, "r": win([2.4], 1.2, 1.0, 1.1, "mill", WH, bars=0)}, (FS, .5), base=FS); A, zr = gambrel(g, x0, y0, x1, y1, e, "shakes:grey"); ym = (y0 + y1) / 2
    for x, s in ((x0, -1), (x1, 1)):
        g.poly([(x, ym + a * s, z) for a, z in A], U, [(a, z) for a, z in A])
        with g.push(T(x0, y1) @ R(-pi / 2) if s < 0 else T(x1, y0) @ R(pi / 2)):
            m = 4.9; g.box(m - .95, -.07, e + .35, m + .95, .02, e + 2.4, WH, .01, skip="b"); g.quad((m - .8, -.08, e + .5), (m + .8, -.08, e + .5), (m + .8, -.08, e + 2.25), (m - .8, -.08, e + 2.25), "c:barn_door"); g.box(0, -.06, e - .12, 9.8, .02, e + .1, WH, .01, skip="b"); g.box(m - .1, -1.0, zr - .55, m + .1, .1, zr - .35, OAK); g.tube((m, -.85, zr - .5), (m, -.85, e + 2.2), .02, "c:rope", 4)
    for x in (x0, x1):
        for y in (y0, y1): g.box(x - .1, y - .1, .45, x + .1, y + .1, e, WH, .01)
    # louvred cupola with a vane
    for x in (-5.2, 1.4):
        with g.push(T(x, ym, zr - .1)): g.box(-.65, -.65, -.3, .65, .65, 1.15, WH, 0, skip="d"); [g.push(M) and (g.quad((.2, -.01, .2), (1.1, -.01, .2), (1.1, -.01, 1.0), (.2, -.01, 1.0), "c:darkwood"), [g.box(.2, -.05, .24 + i * .16, 1.1, .0, .30 + i * .16, WH) for i in range(5)], g.m.pop()) for M, _ in sides(-.65, -.65, .65, .65).values()]; hip_roof(g, -.65, -.65, .65, .65, 1.15, .9, "c:lead", .22, None, .05); g.tube((0, 0, 1.8), (0, 0, 2.5), .025, "c:iron", 5); vane(g, 0, 0, 2.4)
    # silo with a dome
    g.push(T(7.4, 1.6)); g.lathe([(1.75, -2), (1.75, 9.2)], 20, "upright:grey"); [g.lathe([(1.76, z), (1.8, z + .02), (1.8, z + .08), (1.76, z + .1)], 20, "c:iron") for z in (1, 2.4, 3.8, 5.2, 6.6, 8.0)]; g.lathe([(1.95, 9.1), (1.95, 9.25), (1.7, 10.0), (1.1, 10.75), (.4, 11.1), (0, 11.15)], 20, "c:lead", sharp=40); g.box(-.35, -2.05, .4, .35, -1.7, 9.4, "clapboard:white", 0); g.m.pop(); g.box(5.4, .9, 1.8, 6.0, 2.3, 3.4, U)
    # bales, wheel, pumpkins, milk cans, fence
    def bale(x, y, z, a):
        with g.push(T(x, y, z) @ R(a) @ R(pi / 2, "X") @ T(0, .62, 0)): g.lathe([(0, -.55), (.6, -.55), (.62, -.45), (.62, .45), (.6, .55), (0, .55)], 14, "c:straw", sharp=50)
    bale(-10.4, -3.0, 0, .3); bale(-10.6, -1.4, 0, 1.2); bale(3.4, -5.7, 0, .15)
    for i in range(6): g.box(-7.9 + (i % 3) * 1.0, -5.5, .0 + .42 * (i // 3), -6.95 + (i % 3) * 1.0, -4.95, .4 + .42 * (i // 3), "c:straw", .03) if i != 5 else None
    [pumpkin(g, x, y, z, r) for x, y, z, r in ((-3.9, -5.2, 0, .3), (-4.4, -5.5, 0, .22), (-3.5, -5.6, 0, .19), (.4, -5.2, 0, .28), (.9, -5.5, 0, .2), (-7.5, -5.2, .84, .2), (-6.6, -5.2, .42 + .42, .16) if False else (-4.0, -5.8, 0, .16))]
    with g.push(T(1.9, -4.75, .62) @ R(-.12, "X") @ R(pi / 2, "X")): g.lathe([(.53, -.03), (.6, -.03), (.6, .03), (.53, .03), (.53, -.03)], 18, OAK, sharp=40); g.lathe([(0, -.08), (.09, -.08), (.09, .08), (0, .08)], 8, OAK, sharp=40); [g.tube((0, 0, 0), (.55 * math.cos(a), .55 * math.sin(a), 0), .022, OAK, 4, caps=False) for a in (2 * pi * i / 10 for i in range(10))]
    g.box(-3.7, -6.2, -.5, .1, -4.6, .12, "c:greywood", 0, skip="d") if False else g.poly([(-3.6, -6.4, .0), (.0, -6.4, .0), (.0, -4.6, .14), (-3.6, -4.6, .14)], "planking:grey"); lantern(g, .55, -4.65, 2.7); lantern(g, -4.15, -4.65, 2.7); [bush(g, x, 5.7, 0, .6, "autumn") for x in (-7, -3, 1.5)]

@piece
def mill(g):
    """Water mill; the wheel stands at the right side and turns about x."""
    x0, x1, y0, y1 = -5.6, 3.0, -3.6, 4.2; e = 5.2; h1 = 2.7; U = "clapboard:brown"
    m = lambda xs, z: win(xs, z, 1.0, 1.3, "mill", WH, tw=.11, bars=0)
    for k, (M, w) in sides(x0, y0, x1, y1).items():
        lo = {"f": door(4.3, 1.2, 2.15, "plank_oak", OAK, tw=.16) + m([1.7, 6.9], .9), "b": m([2, 6.5], .9), "l": m([2.2, 5.6], .9), "r": []}[k]; hi = {"f": m([1.7, 4.3, 6.9], 3.3), "b": m([2, 6.5], 3.3), "l": m([2.2, 5.6], 3.3), "r": m([1.6, 6.2], 3.4)}[k]
        with g.push(M):
            face(g, w, 0, h1, lo, FS); g.quad((-.05, -.05, -2), (w + .05, -.05, -2), (w + .05, -.05, .1), (-.05, -.05, .1), FS); face(g, w, h1, e, hi, U); g.box(-.05, -.09, h1 - .1, w + .05, .02, h1 + .1, WH, .01, skip="b")
            if k in "lr": gable(g, w, e, w / 2 * 1.0, U, m(w / 2, e + .9)[0])
    zr = gable_roof(g, x0, y0, x1, y1, e, 1.0, SH, .45, .45, OAK, WH, .12); stack(g, -4.4, 1.6, zr - 2.2, zr + 1.2, 1.0, .9, FS, 0); quoins(g, x0, y0, x1, y1, .1, h1 - .1, "c:stone")
    with g.push(T(-1.3, y0)): dormer(g, 0, -.02, e - .1, 1.7, 1.9, 1.0, SH, U, "mill", trim=WH, back=2.6); g.box(-.1, -1.0, e + 2.35, .1, .3, e + 2.55, OAK); g.tube((0, -.85, e + 2.4), (0, -.85, 3.1), .02, "c:rope", 4); soft(g, (0, -.85, 2.75), (.26, .22, .36), "c:linen", 3, 10, 3)
    # wheel: two rims, arms, buckets; hub at the origin
    r = 2.45; wx = x1 + 1.05; hub = V((wx, .1, 2.65)); w = Geo(3); n = 20 if not g.far else 12; hw = .55
    with w.push(R(pi / 2, "Y")):
        for z in (-hw, hw): w.lathe([(r - .34, z - .05), (r, z - .05), (r, z + .05), (r - .34, z + .05), (r - .34, z - .05)], n, OAK, sharp=40); [w.tube((.1 * math.cos(a), .1 * math.sin(a), z), ((r - .2) * math.cos(a), (r - .2) * math.sin(a), z), .07, "c:timber", 4, caps=False) for a in (2 * pi * i / 8 for i in range(8))]
        for i in range(n):
            a, b = 2 * pi * i / n, 2 * pi * (i + .75) / n; p = [(r * math.cos(a), r * math.sin(a)), ((r - .32) * math.cos(b), (r - .32) * math.sin(b))]; q = [(p[0][0], p[0][1], -hw), (p[1][0], p[1][1], -hw), (p[1][0], p[1][1], hw), (p[0][0], p[0][1], hw)]; w.poly(q, "c:timber"); w.poly([V(v) * .994 for v in q[::-1]], "c:timber")
        w.lathe([(r - .33, -hw), (r - .33, hw)], n, OAK); w.lathe([(r - .35, hw), (r - .35, -hw)], n, OAK); w.lathe([(0, -1.1), (.17, -1.1), (.17, 1.0), (0, 1.0)], 10, "c:iron", sharp=40)
    # wheel pit, outer pier, flume from the back
    g.box(wx + .85, -2.9, -2, wx + 1.35, 3.1, .55, FS, .05, skip="d"); g.box(wx + .8, -2.95, .55, wx + 1.4, 3.15, .67, "c:stone", .02); g.box(wx + .8, -.45, .5, wx + 1.4, .65, 2.45, FS, .05, skip="d"); g.box(wx + .72, -.52, 2.42, wx + 1.48, .72, 2.55, "c:stone", .02); g.quad((x1, -2.9, .08), (wx + .85, -2.9, .08), (wx + .85, 3.1, .08), (x1, 3.1, .08), "c:ripple")
    zf = hub.z + r + .12; g.box(wx - .6, -.1, zf, wx + .6, 6.6, zf + .07, "planking:grey"); [g.box(wx + s * .6 - .05, -.1, zf, wx + s * .6 + .05, 6.6, zf + .5, "planking:grey") for s in (-1, 1)]; g.quad((wx - .55, -.1, zf + .28), (wx + .55, -.1, zf + .28), (wx + .55, 6.6, zf + .28), (wx - .55, 6.6, zf + .28), "c:ripple")
    g.box(wx - .6, 6.5, zf, wx + .6, 6.6, zf + .5, "planking:grey")
    for y in (3.6, 6.2): [g.box(wx + s * .6 - .09, y - .09, -1, wx + s * .6 + .09, y + .09, zf, OAK, .01) for s in (-1, 1)]; g.box(wx - .8, y - .1, zf - .2, wx + .8, y + .1, zf, OAK, .01); g.tube((wx - .6, y, .4), (wx + .6, y, zf - .3), .05, OAK, 4)
    fl = Geo(1); P_ = [(-.1, zf + .28), (-.55, zf + .2), (-1.1, zf - .15), (-1.75, zf - .95), (-2.25, zf - 2.0), (-2.62, zf - 3.4), (-2.78, .1)]; 
    for i in range(6): (a, b), (c, d) = P_[i], P_[i + 1]; ln = lambda k: k / 6; fl.quad((wx - .5, c, d), (wx + .5, c, d), (wx + .5, a, b), (wx - .5, a, b), "water", [(0, 1 - ln(i + 1)), (1, 1 - ln(i + 1)), (1, 1 - ln(i)), (0, 1 - ln(i))])
    # yard: stones, sacks, cart wheel, race
    with g.push(T(-3.6, -4.1, .0) @ R(-1.2, "X")): g.lathe([(.12, 0), (.75, 0), (.75, .2), (.12, .2)], 18, "c:greystone", sharp=40)
    for i, (x, y, z) in enumerate(((.4, -4.15, 0), (1.05, -4.1, 0), (.7, -4.1, .46))): soft(g, (x, y, z + .26), (.32, .24, .27), "c:linen", 3, 10, 3)
    g.box(-2.1, -4.5, -.5, -.5, y0, .1, "c:stone", .02, skip="d"); barrel(g, 2.1, -4.1); bench(g, -5.0 + .4, -4.3, 0, .0, 1.2) if False else None; [pumpkin(g, x, y, 0, q) for x, y, q in ((-2.5, -4.2, .22), (-.15, -4.5, .18), (1.6, -4.7, .2))]; lantern(g, -.35, y0, 1.9); [bush(g, x, y, 0, .5, k) for x, y, k in ((-6.2, -2.6, "autumn"), (-6.2, .4, "clipped"), (-6.2, 2.8, "autumn"), (-4.9, -4.3, "clipped"))]
    return [moving("spin_x", w, hub), moving("fall", fl, (0, 0, 0))]

@piece(ao=.7)
def pumpkin_cart(g):
    g.box(-.95, -.62, .62, .95, .62, .7, "c:timber", .01)
    for s in (-1, 1):
        for i in range(2): g.box(-1.0, s * .66 - .025, .74 + i * .18, 1.0, s * .66 + .025, .89 + i * .18, "c:timber", .01); g.box(s * .98 - .025, -.66, .74 + i * .18, s * .98 + .025, .66, .89 + i * .18, "c:timber", .01)
        for x in (-.9, 0, .9): g.box(x - .035, s * .70 - .025, .6, x + .035, s * .70 + .025, 1.12, OAK, .005)
        with g.push(T(-.1, s * .84, .55) @ R(pi / 2, "X")): g.lathe([(.47, -.035), (.55, -.035), (.55, .035), (.47, .035), (.47, -.035)], 20, "c:red", sharp=40); g.lathe([(0, -.09), (.09, -.09), (.09, .09), (0, .09)], 8, "c:iron", sharp=40); [g.tube((0, 0, 0), (.49 * math.cos(a), .49 * math.sin(a), 0), .024, "c:red", 4, caps=False) for a in (2 * pi * i / 10 for i in range(10))]
        g.tube((.9, s * .42, .62), (2.0, s * .34, .5), .035, OAK, 5)
    g.tube((-.1, -.9, .55), (-.1, .9, .55), .04, "c:iron", 6); g.box(1.35, -.05, .0, 1.45, .05, .55, OAK); g.quad((-.95, -.62, .92), (.95, -.62, .92), (.95, .62, .92), (-.95, .62, .92), "c:straw")
    for i in range(24): a = i % 6; b = i // 6; pumpkin(g, -.78 + a * .31 + g.rng.uniform(-.03, .03), -.45 + b * .3, .9 + g.rng.uniform(0, .08), g.rng.uniform(.14, .19))
    for i in range(8): pumpkin(g, -.55 + (i % 4) * .36, -.18 + (i // 4) * .36, 1.17, g.rng.uniform(.14, .18))
    pumpkin(g, 0.05, 0, 1.4, .17); [pumpkin(g, x, y, 0, r) for x, y, r in ((-1.15, -1.05, .24), (-.75, -1.2, .18), (.5, -1.1, .27), (.95, -1.2, .16), (-1.3, .3, .2))]; crate(g, 1.0, .95, 0, .6, .45, .3, .2, fill="c:pumpkin")

@piece(ao=.6)
def canoe(g):
    """z = 0 is the waterline, bow to the front."""
    L, B = 5.0, .92; n, m = 20, 6; out, inn = [], []
    for i in range(n + 1):
        t = i / n * 2 - 1; w = max(B / 2 * (1 - abs(t) ** 2.4) ** .8, .012); up = .30 + .20 * abs(t) ** 3.5; k = -.10 + .10 * abs(t) ** 6; y = L / 2 * t
        r = lambda q, d: [(q * w * math.sin(a * pi / 2 / m) ** .75 * (1 if a else 0), y + (.10 * math.copysign(1, t) * abs(t) ** 8 * (a / m)), k + d + (up - k - d) * (1 - math.cos(a * pi / 2 / m)) ** 1.05) for a in range(m + 1)]
        out.append([(-x, y_, z) for x, y_, z in r(1, 0)[::-1]] + r(1, 0)[1:]); inn.append([(-x, y_, z) for x, y_, z in r(.94, .03)[::-1]] + r(.94, .03)[1:])
    grid(g, out, "c:red", flip=True, sharp=70); grid(g, inn, "c:timber", sharp=70); 
    for s in (0, -1): g.path([out[i][s] for i in range(n + 1)], .022, "c:darkwood", 5)
    for y, w in ((-1.35, .33), (1.45, .30)): g.box(-w, y - .12, .19, w, y + .12, .215, "c:tan", .005)
    for y, w in ((-.2, .42), (.55, .41)): g.box(-w, y - .03, .25, w, y + .03, .28, "c:darkwood", .005)
    g.path([(.12, -.9, .16), (.1, .5, .30)], .015, "c:timber", 5); g.box(.03, .5, .285, .19, 1.0, .305, "c:timber", .008); soft(g, (-.08, .95, .06), (.18, .24, .13), "c:green", 3, 10, 3)
