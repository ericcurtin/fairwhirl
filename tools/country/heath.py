# SPDX-License-Identifier: Apache-2.0
"""Heath: warm brick, tiles, white paint and a small railway."""
from country import *
from links import lantern, vane

BR, TL, WH, OAK = "redbrick", "shakes:red", "c:white", "c:darkwood"

def timbered(g, w, z, h, o=None, fill="harl:cream"):
    """Gable with oak beams in front of plaster."""
    gable(g, w, z, h, fill, o); top = lambda x: z + h * (1 - abs(x - w / 2) / (w / 2)); clear = lambda a, b, p, q: not o or b < o["x"] - o["w"] / 2 - .05 or a > o["x"] + o["w"] / 2 + .05 or q < o["z"] - .05 or p > o["z"] + o["h"] + .05
    g.box(0, -.09, z - .12, w, .02, z + .14, OAK, .01, skip="b"); n = round(w / .62)
    for i in range(1, n):
        x = w * i / n; t = top(x) - .16
        if t < z + .3: continue
        for a, b in ((z + .14, t),) if clear(x - .08, x + .08, z, t) else ((z + .14, o["z"] - .1), (o["z"] + o["h"] + .1, t)):
            if b > a + .1: g.box(x - .075, -.05, a, x + .075, .01, b, OAK, 0, skip="btd")
    zz = z + h * .5; e = w / 2 * .5
    for a, b in ((e, w - e),) if clear(e, w - e, zz, zz + .15) else ((e, o["x"] - o["w"] / 2 - .1), (o["x"] + o["w"] / 2 + .1, w - e)): g.box(a, -.06, zz, b, .01, zz + .15, OAK, 0, skip="b")

@piece(lod=True)
def clubhouse_brick(g):
    pl = ("fieldstone:warm", .4); sash = lambda xs, z, w=1.15, h=1.6, **k: win(xs, z, w, h, "casement", WH, bars=2, tw=.1, sillm="c:terracotta", **k)
    with g.push(T(0, 0, .5)):
        # long tiled roof with two timbered gables in front
        x0, x1, y0, y1, e, pt = -12, 12, -1.6, 6.6, 3.3, 1.12
        block(g, x0, y0, x1, y1, 0, e, BR, {"f": sash([10.0, 14.0], .8) + [dict(door(12, 1.7, 2.45, "door_glazed_dark", "c:stone", tw=.2, depth=.35)[0])], "b": sash([2.2, 5.2, 8.6, 12, 15.4, 18.8, 21.8], .85), "l": sash([2.4, 5.8], .85), "r": sash([2.4, 5.8], .85)}, pl, gables="x", pitch=pt, gops={k: sash(4.1, 4.3, 1.2, 1.4)[0] for k in "lr"})
        zr = gable_roof(g, x0, y0, x1, y1, e, pt, TL, .45, .3, "c:terracotta", WH, .12, gutter="c:iron")
        for s in (-1, 1):
            a, b = s * 8.1 - 3.1, s * 8.1 + 3.1
            with g.push(T(s * 8.1, 0)): block(g, -3.1, -4.4, 3.1, y0 + .05, 0, e + .3, BR, {"f": [dict(sash(3.1, .55, 3.2, 2.15)[0], bars=0)], "l": sash(1.4, .8, .8), "r": sash(1.4, .8, .8)}, pl, skip="b")
            with g.push(T(a, -4.4)): 
                timbered(g, 6.2, e + .3, 3.1 * 1.12, sash(3.1, e + .75, 1.7, 1.25)[0])
                if not g.far: [g.box(x - .04, .05, .6, x + .04, .17, 2.65, WH, 0, skip="b") for x in (2.05, 2.75, 3.45, 4.15)]; g.box(1.5, .04, 1.95, 4.7, .17, 2.04, WH)
            gable_roof(g, a, -4.4, b, 2.6, e + .3, 1.12, TL, .4, .45, "c:terracotta", WH, .12, "y", (1, 0))
            stack(g, s * 11.2, 2.5, zr - 1.7, zr + 2.1, 1.0, 1.7, BR, 3); stack(g, s * 4.2, 3.9, zr - 1.8, zr + 1.7, 1.5, .8, BR, 3)
        # loggia between the gables: brick piers, oak beam, tiled lean-to
        plane(g, [(-5.0, -4.3, 2.95), (5.0, -4.3, 2.95), (5.0, y0 + .7, 4.62), (-5.0, y0 + .7, 4.62)], TL, .1, WH, "c:cream"); g.box(-5.0, -4.05, 2.6, 5.0, -3.8, 2.9, OAK, .02)
        for x in (-3.9, -1.5, 1.5, 3.9): g.box(x - .22, -4.15, -.3, x + .22, -3.7, 1.0, BR, 0, skip="d"); g.box(x - .28, -4.21, 1.0, x + .28, -3.64, 1.1, "c:stone", .02); g.box(x - .11, -4.04, 1.1, x + .11, -3.82, 2.62, OAK, .02); [g.tube((x, -3.93, 2.05), (x + s * .6, -3.93, 2.65), .05, OAK, 4) for s in (-1, 1)]
        for a, b in ((-3.7, -1.7), (1.7, 3.7)): railing(g, [(a, -3.93, 0), (b, -3.93, 0)], .85, .2, WH, .02)
        for x in (-2.6, 2.6): bench(g, x, -2.2, 0, 0, 1.7)
        for x in (-1.25, 1.25): lantern(g, x, y0, 1.95)
        for x in (-2.7, 0, 2.7): dormer(g, x, .55, e + 2.15 * pt, 1.5, 1.4, pt, TL, "harl:cream", "casement", barge=WH)
        # clock turret on the ridge
        with g.push(T(0, 2.5, zr - .45)):
            g.box(-1.0, -1.0, -.4, 1.0, 1.0, 1.7, "clapboard:white", 0, skip="d"); g.box(-1.12, -1.12, 1.62, 1.12, 1.12, 1.78, WH, .03)
            for k, (M, w) in sides(-1.0, -1.0, 1.0, 1.0).items():
                with g.push(M): n = 10 if g.far else 24; c = [(1 + .58 * math.cos(2 * pi * i / n), -.05, 1.0 + .58 * math.sin(2 * pi * i / n)) for i in range(n)]; g.poly(c, "c:clock", [(.5 + .47 * (p[0] - 1) / .58, .5 + .47 * (p[2] - 1.0) / .58) for p in c])
            for x in (-.75, .75):
                for y in (-.75, .75): g.box(x - .1, y - .1, 1.78, x + .1, y + .1, 2.9, WH)
            g.lathe([(.05, 1.95), (.3, 1.98), (.22, 2.35), (.12, 2.5), (0, 2.52)], 10, "c:brass"); g.box(-.95, -.95, 2.9, .95, .95, 3.05, WH, .02); g.lathe([(1.42, 3.05), (.95, 3.45), (.42, 4.1), (.12, 4.75), (0, 4.8)], 4, "c:lead", pi / 4, 2 * pi + pi / 4, sharp=5); g.tube((0, 0, 4.7), (0, 0, 5.4), .025, "c:iron", 5); g.far or vane(g, 0, 0, 5.3)
        # lower wings
        for s in (-1, 1):
            a, b = sorted((s * 11.95, s * 16.9)); f = sash([1.3, 3.65], .8, 1.1, 1.45) if s < 0 else [dict(x=x, z=.1, w=1.25, h=2.3, kind="french", pane="c:door_glazed", trim=WH, tw=.09, depth=.16) for x in (1.3, 3.65)]
            block(g, a, .2, b, 5.6, 0, 2.7, BR, {"f": f, "b": sash([1.3, 3.65], .85), "l" if s < 0 else "r": sash([1.5, 3.9], .85)}, pl, skip="r" if s < 0 else "l"); hip_roof(g, a, .2, b, 5.6, 2.7, 1.0, TL, .4, "c:terracotta", gutter="c:iron")
        for i in range(26 if not g.far else 8): p = V((-11.6 + g.rng.gauss(0, .35), -1.72, .4 + 2.4 * g.rng.random() ** .8)); g.card(p, (g.rng.uniform(-.5, .5), -1, .2), .7 * (1.7 if g.far else 1), "leaf:white" if i % 3 == 0 else "leaf:vine", g.rng.uniform(0, 6), p + V((0, 1, 0)))
    # brick terrace, wall with roses
    Y = -8.9; g.quad((-17, Y, .5), (17, Y, .5), (17, .4, .5), (-17, .4, .5), "flags")
    for M, L, gap in ((T(-17, Y), 34, 1), (T(17, Y) @ R(pi / 2), 9, 0), (T(-17, Y + 9) @ R(-pi / 2), 9, 0)):
        with g.push(M):
            g.quad((0, 0, -2), (L, 0, -2), (L, 0, .52), (0, 0, .52), BR)
            for a, b in ((0, 15.2), (18.8, 34)) if gap else ((0, L),): g.box(a, 0, .45, b, .32, 1.15, BR, 0, skip="d"); g.box(a - .04, -.05, 1.15, b + .04, .37, 1.27, "c:stone", .02)
    for i in range(3): g.box(-1.95, Y - 1.05 + i * .35, -.8, 1.95, Y + .1, .5 * (i + 1) / 3, "c:stone", .02, skip="bd")
    for s in (-1, 1): g.box(s * 2.0 - .3, Y - .12, -1, s * 2.0 + .3, Y + .48, 1.5, BR, 0, skip="d"); g.box(s * 2.0 - .37, Y - .19, 1.5, s * 2.0 + .37, Y + .55, 1.62, "c:stone", .02); urn(g, s * 2.0, Y + .18, 1.62, .3, "bed_rose")
    for i, x in enumerate((-13.6, -9.6, -5.4, 5.4, 9.6, 13.6)): table(g, x, -6.6 - .4 * (i % 2), .5, .12 * (-1) ** i)
    for s in (-1, 1):
        for i in range(9): bush(g, s * (3.6 + i * 1.45), Y - .55, 0, .5, "bed_rose" if i % 3 else "bed_mixed")
        lamppost(g, s * 16.3, Y + .8, .5); planter(g, s * 8.1, -4.55, .5, 3.4, "bed_mixed", WH, .4, .42)
    flagpole(g, -13.2, Y - 1.8, 0, 9.5, "c:maroon", "c:cream")
    g.box(12.0, -1.3 + .8, .5, 15.4, -.4 + .8, 1.3, "c:darkwood") if False else None
    for i, c in enumerate(("maroon", "green", "navy", "white", "tan")): bag(g, 5.6 + i * .5 + 6.4, -.5, .5, .1 * (-1) ** i, "c:" + c)

def octagon(g, r0, r1, z0, z1, mat, n=8, turn_=.5, ops={}):
    for i in range(n):
        a, b = 2 * pi * (i - turn_) / n, 2 * pi * (i + 1 - turn_) / n; f = lambda r, t, z: V((r * math.sin(t), -r * math.cos(t), z)); q = [f(r0, a, z0), f(r0, b, z0), f(r1, b, z1), f(r1, a, z1)]; c = V((math.cos((a + b) / 2), math.sin((a + b) / 2), 0)); g.poly(q, mat, [(p.dot(c), p.z) for p in q])
@piece(lod=True)
def windmill(g):
    B = "clapboard:white"; octagon(g, 4.05, 4.0, -2, 4.2, BR); r = lambda z: 3.95 - (z - 4.2) * .158; octagon(g, 3.95, r(14.2), 4.2, 14.2, B); C = 1 / math.cos(pi / 8); g.lathe([(4.1, 3.95), (4.2, 4.05), (4.2, 4.25), (3.95, 4.3)], 8, WH, pi / 8, 2 * pi + pi / 8, sharp=5)
    for i in range(8): a = 2 * pi * (i + .5) / 8; f = lambda z, k=0: (r(z) * math.sin(a), -r(z) * math.cos(a), z); g.tube(f(4.2), f(14.2), .11, WH, 5, caps=False)
    ap = lambda z: r(z) * math.cos(pi / 8)
    lean = math.atan(.158 * math.cos(pi / 8))
    for i, z in ((0, 6.0), (0, 9.2), (0, 12.0), (2, 6.0), (2, 9.2), (6, 6.0), (6, 9.2), (4, 6.0), (4, 9.2), (3, 12.0), (5, 12.0)):          # windows stand out a little from the slanting boards
        with g.push(R(2 * pi * i / 8) @ T(0, -ap(z), z) @ R(-lean, "X")): g.box(-.55, -.07, -.1, .55, .05, 1.5, WH, .01, skip="b"); g.quad((-.42, -.075, 0), (.42, -.075, 0), (.42, -.075, 1.36), (-.42, -.075, 1.36), "c:sash"); g.box(-.62, -.16, -.16, .62, .02, -.08, WH, .01)
    for i, z, k in ((0, 0, "d"), (2, 1.1, "w"), (6, 1.1, "w"), (4, 0, "d")):
        with g.push(R(2 * pi * i / 8) @ T(0, -4.02 * math.cos(pi / 8), z)): (g.box(-.75, -.09, 0, .75, .05, 2.5, WH, .01, skip="bd"), g.quad((-.58, -.1, .05), (.58, -.1, .05), (.58, -.1, 2.35), (-.58, -.1, 2.35), "c:plank_green"), g.box(-.9, -.8, -.6, .9, 0, .08, "c:stone", .02)) if k == "d" else (g.box(-.6, -.07, -.1, .6, .05, 1.5, WH, .01, skip="b"), g.quad((-.45, -.08, 0), (.45, -.08, 0), (.45, -.08, 1.38), (-.45, -.08, 1.38), "c:sash"))
    # gallery on brackets
    n = 24; g.lathe([(3.7, 4.32), (5.5, 4.32), (5.5, 4.45), (3.7, 4.45)], n, "c:greywood", sharp=10); g.lathe([(5.5, 4.32), (3.8, 4.32)], n, OAK) if False else None
    for i in range(n if not g.far else 0): a = 2 * pi * i / n; s_, c_ = math.sin(a), -math.cos(a); g.box(5.35 * s_ - .04, 5.35 * c_ - .04, 4.45, 5.35 * s_ + .04, 5.35 * c_ + .04, 5.45, WH, 0, skip="d"); i % 3 or g.tube((3.95 * s_, 3.95 * c_, 3.3), (5.3 * s_, 5.3 * c_, 4.32), .06, WH, 4)
    for z in (4.95, 5.42): g.path([(5.35 * math.sin(2 * pi * i / n), -5.35 * math.cos(2 * pi * i / n), z) for i in range(n + 1)], .035, WH, 4, False)
    # boat-shaped cap
    z0 = 14.2; g.lathe([(r(14.2) + .1, z0 - .25), (2.75, z0 - .1), (2.75, z0 + .15), (2.4, z0 + .2)], 16, WH, sharp=30); rows = []
    for i in range(9): t = i / 8; y = -2.9 + 6.0 * t; w = 2.45 * (1 - .28 * abs(2 * t - .9) ** 2.2); h = 2.5 + .35 * math.cos(t * pi); rows.append([(w * math.cos(pi * j / 10) * (1 - .10 * math.sin(pi * j / 10)), y, z0 + .2 + h * math.sin(pi * j / 10) ** .85) for j in range(11)])
    grid(g, rows, "c:lead", flip=True); [g.poly([V(p) for p in rw][::s_], "clapboard:white") for rw, s_ in ((rows[0], 1), (rows[-1], -1))]
    g.box(-.3, -3.0, z0 + .75, .3, -2.4, z0 + 1.45, OAK); hub = V((0, -3.75, z0 + 1.1)); g.tube((0, -2.5, z0 + 1.1), hub + V((0, .1, 0)), .22, "c:iron", 10)
    # fantail at the back, painted
    for s in (-1, 1): g.tube((s * .7, 3.0, z0 + .4), (s * .12, 5.0, z0 + 2.6), .07, WH, 5); g.tube((s * .7, 3.0, z0 + 1.6), (s * .12, 5.0, z0 + 2.6), .05, WH, 5)
    def fan():
        f = Geo(3)
        for i in range(8):
            with f.push(R(2 * pi * i / 8, "X")): q = [(-.05, -.09, .15), (.05, .09, .15), (.17, .26, 1.35), (-.17, -.26, 1.35)]; m = "c:blue" if i % 2 else WH; f.poly(q, m); f.poly([V(p) + V((.012, 0, 0)) for p in q[::-1]], m)
        f.tube((-.14, 0, 0), (.14, 0, 0), .1, "c:iron", 8); return moving("spin_x", f, (0, 5.1, z0 + 2.65))
    s = Geo(5); s.far = g.far; s.tube((0, .25, 0), (0, -.35, 0), .28, "c:iron", 10)      # the four sails, hub at the origin
    for i in range(4):
        with s.push(R(pi / 2 * i + .35, "Y")):
            s.box(-.11, -.14, 0, .11, .10, 6.9, WH, .01); a, b, zz0, zz1 = -.35, 1.35, 1.15, 6.8; tw = lambda x, z: -.12 - (x + .1) * (.42 - .05 * z)
            m = 2 if g.far else 15
            for j in range(m + 1): z = zz0 + (zz1 - zz0) * j / m; s.tube((a, tw(a, z), z), (b, tw(b, z), z), .025, WH, 3 if not g.far else 4, caps=False)
            for x in (a, .5, b): s.tube((x, tw(x, zz0), zz0), (x, tw(x, zz1), zz1), .03, WH, 4)
            k = 5
            for j in range(k): z, y = zz0 + (zz1 - zz0) * j / k, zz0 + (zz1 - zz0) * (j + 1) / k; q = [(.13, tw(.13, z) - .035, z), (b, tw(b, z) - .035, z), (b, tw(b, y) - .035, y), (.13, tw(.13, y) - .035, y)]; [(s.poly(t, "c:linen", u), s.poly([V(p) + V((0, .02, 0)) for p in t[::-1]], "c:linen", u[::-1])) for t, u in ((q[:3], [(0, 0), (1, 0), (1, 1)]), ([q[0], q[2], q[3]], [(0, 0), (1, 1), (0, 1)]))]
    # yard: millstone, sacks, steps
    if not g.far:
        with g.push(T(2.6, -4.7, .0) @ R(-1.25, "X")): g.lathe([(.12, 0), (.72, 0), (.72, .2), (.12, .2)], 18, "c:greystone", sharp=40)
        for i, (x, y, z) in enumerate(((-2.2, -4.5, .0), (-2.8, -4.4, .0), (-2.5, -4.45, .42))): soft(g, (x, y, z + .24), (.3, .22, .25), "c:linen", 3, 10, 3)
        bench(g, 0 - 4.6, -2.6, 0, -.9); [bush(g, x, y, 0, .45, "bed_mixed") for x, y in ((1.3, -4.3), (3.6, -3.1), (-3.6, -3.4))]
    return [moving("spin_z", s, hub), fan()]

@piece
def halt(g):
    """Little station: rails in front, platform and house behind."""
    P_ = .95; x0, x1 = -13, 13; g.box(x0, -1.3, -2, x1, 4.4, P_ - .08, BR, 0, skip="d"); g.box(x0, -1.42, P_ - .1, x1, -.75, P_, "c:stone", .02); g.quad((x0, -.75, P_ - .005), (x1, -.75, P_ - .005), (x1, 4.4, P_ - .005), (x0, 4.4, P_ - .005), "flags"); g.box(x0, -1.2, P_ - .003, x1, -1.08, P_ + .004, WH)
    for s in (-1, 1): q = [(s * 13, -1.3, P_ - .08), (s * 13, 4.4, P_ - .08), (s * 14.0, 4.4, 0), (s * 14.0, -1.3, 0)]; g.poly(q[::-s], "flags")
    # track
    sec = [(-4.0, -.1), (-3.6, .16), (-1.9, .16), (-1.45, .0)]; 
    for (a, b), (c, d) in zip(sec, sec[1:]): g.quad((x0 - 1, a, b), (x1 + 1, a, b), (x1 + 1, c, d), (x0 - 1, c, d), "gravelled")
    for i in range(38): x = x0 - .7 + 27.4 * i / 37; g.box(x - .12, -3.75, .1, x + .12, -1.75, .24, OAK, 0, skip="d")
    for y in (-3.3, -2.2): g.box(x0 - 1, y - .035, .24, x1 + 1, y + .035, .38, "c:rust", 0, skip="d"); g.quad((x0 - 1, y - .03, .383), (x1 + 1, y - .03, .383), (x1 + 1, y + .03, .383), (x0 - 1, y + .03, .383), "c:zinc")
    for s in (-1, 1): 
        if s > 0: g.box(13.5, -3.6, .2, 13.75, -1.9, 1.2, OAK, .02); g.box(13.42, -3.5, .9, 13.5, -2.0, 1.15, "c:red", .01); [g.tube((13.6, y, 1.0), (14.0, y, .1), .07, OAK, 5) for y in (-3.2, -2.3)]
    # house
    with g.push(T(0, 0, P_)):
        a, b, c, d, e = -5.2, 5.2, 1.0, 4.3, 3.0; sm = lambda xs: win(xs, .85, 1.0, 1.5, "sash", "c:cream", tw=.12); block(g, a, c, b, d, 0, e, BR, {"f": sm([1.2, 4.0, 9.2]) + door(2.6, 1.0, 2.2, "door_green", "c:cream") + door(6.9, 1.3, 2.2, "door_green", "c:cream"), "b": sm([1.6, 5.2, 8.8]), "l": sm(1.65), "r": sm(1.65)}, ("ashlar:pale", .4), gables="x", pitch=.8, found=.95); zr = gable_roof(g, a, c, b, d, e, .8, "greyslate", .3, .35, "c:terracotta", "c:cream", .1, gutter="c:green"); [stack(g, x, 2.65, zr - .5, zr + 1.3, 1.1, .6, BR, 3) for x in (-3.6, 3.6)]
        g.box(a - .02, c - .03, 2.55, b + .02, c + .01, 2.7, "c:cream", 0, skip="b")
        # canopy with a cut valance on iron posts
        plane(g, [(a - .3, -.7, 2.62), (b + .3, -.7, 2.62), (b + .3, c + .05, 3.0), (a - .3, c + .05, 3.0)], "c:lead", .06, "c:green", "c:cream"); n = 36 if not g.far else 1; W = b - a + .6
        for i in range(n): x = a - .3 + W * i / n; m = W / n; q = [(x, -.71, 2.36), (x + m / 2, -.71, 2.24), (x + m, -.71, 2.36), (x + m, -.71, 2.66), (x, -.71, 2.66)]; k = "c:cream" if i % 2 else "c:green"; g.poly(q, k); g.poly([V(p) + V((0, .02, 0)) for p in q[::-1]], k)
        for x in (-5.0, -1.7, 1.7, 5.0): g.push(T(x, -.45)); g.lathe([(.11, 0), (.11, .2), (.06, .3), (.05, 2.1), (.1, 2.2), (.1, 2.68)], 8, "c:green", sharp=40); g.m.pop(); [g.path([(x + s * .05, -.45, 2.0), (x + s * .35, -.45, 2.15), (x + s * .5, -.45, 2.6)], .025, "c:green", 4, False) for s in (-1, 1)]
        bench(g, -.2, .55, 0, 0, 1.8, "c:green"); bench(g, -8.4, 2.6, 0, 0, 1.8, "c:green"); bench(g, 9.0, 2.6, 0, 0, 1.8, "c:green"); lantern(g, 0 + 1.75 - .2, c, 1.9); [lamppost(g, x, 3.4, 0, 3.2, "c:green") for x in (-11.6, 11.6)]
        # clock, name board, luggage, milk churns, fence, tubs
        g.push(T(3.05, -.45, 2.1)); [(lambda q: g.poly(q, "c:clock", [(.5 + .47 * p[0] / .26 * s, .5 + .47 * p[2] / .26) for p in q]))([(s * .26 * math.cos(2 * pi * i / 16), -s * .05, .26 * math.sin(2 * pi * i / 16)) for i in range(16)]) for s in (1, -1)]; g.box(-.02, -.02, .26, .02, .02, .55, "c:iron"); g.m.pop()
        for x in (-7.0,): g.box(x - 1.3, 2.0, 1.2, x + 1.3, 2.07, 1.75, "c:green", .01); g.box(x - 1.2, 1.985, 1.3, x + 1.2, 2.0, 1.65, "c:cream"); g.box(x - 1.0, 1.978, 1.44, x + 1.0, 1.985, 1.52, "c:green"); [g.box(x + s * 1.2 - .05, 2.0, 0, x + s * 1.2 + .05, 2.1, 1.9, "c:green") for s in (-1, 1)]
        with g.push(T(7.0, 1.2) @ R(.25)): g.box(-.7, -.4, .35, .7, .4, .42, "c:timber", .01); [g.tube((x, -.44, .18), (x, .44, .18), .17, "c:iron", 10) for x in (-.45, .45)]; g.tube((.7, 0, .4), (1.2, 0, .95), .025, "c:iron", 5); g.box(-.55, -.3, .42, .05, .25, .8, "c:maroon", .04); g.box(.12, -.25, .42, .6, .25, .72, "c:tan", .04); g.box(-.4, -.2, .8, .0, .2, 1.02, "c:darkwood", .03)
        for x, y in ((-6.0, 1.5), (-6.35, 1.85), (-5.85, 1.95)): g.push(T(x, y)); g.lathe([(.17, 0), (.18, .4), (.10, .55), (.10, .62), (.14, .64), (.13, .7), (0, .7)], 9, "c:zinc", sharp=50); g.m.pop()
        [pickets(g, (p, 4.25, 0), (q, 4.25, 0), .95) for p, q in ((-12.9, -5.4), (5.4, 12.9))]; [planter(g, x, 3.95, 0, 1.6, "bed_mixed", "c:timber", .35, .5) for x in (-10.2, -6.9, 7.2, 10.4)]
        for x in (-4.1, 4.95): pots(g, x, .72, 0, .26, "bed_rose")

@piece
def shepherd_hut(g):
    G_ = "upright:green"; x0, x1, y0, y1, F, e = -2.2, 2.2, -1.1, 1.1, .85, 2.75
    f = win([3.2], F + .8, .8, .85, "casement", WH, bars=2, tw=.08, sill=False) + door(1.35, .85, 1.75, "stable_door", WH, z=F + .02, tw=.08, depth=.08)
    for k, (M, w) in sides(x0, y0, x1, y1).items():
        with g.push(M): face(g, w, F, e, f if k == "f" else win(w / 2, F + .8, .75, .85, "casement", WH, bars=2, tw=.08, sill=False) if k in "lr" else win([1.3, 3.1], F + .8, .75, .8, "casement", WH, bars=2, tw=.08, sill=False), G_)
    n = 10; A = [(1.32 * math.cos(pi * i / n) * 1.0, e - .12 + .72 * math.sin(pi * i / n)) for i in range(n + 1)]
    for x, s in ((x0, -1), (x1, 1)): q = [(x, y * .84, z) for y, z in A]; g.poly(q[::1] if s > 0 else q[::-1], G_, [(p[1], p[2]) for p in (q if s > 0 else q[::-1])])
    m = 30
    for i in range(m):                                  # corrugated iron
        xa, xb = x0 - .28 + 4.96 * i / m, x0 - .28 + 4.96 * (i + 1) / m; r = lambda x, k: .03 * (k % 2)
        for (a, b), (c, d) in zip(A, A[1:]): u, v = r(xa, i), r(xb, i + 1); g.quad((xa, c, d + u + .03), (xb, c, d + v + .03), (xb, a, b + v + .03), (xa, a, b + u + .03), "c:zinc"); i % 3 or g.quad((xa, a, b), (xa + 4.96 / m * 3, a, b), (xa + 4.96 / m * 3, c, d), (xa, c, d), WH)
    for x in (x0 - .28, x1 + .28): g.path([(x, a, b) for a, b in A], .035, "c:cream", 4)
    g.box(x0 - .05, y0 - .05, F - .22, x1 + .05, y1 + .05, F, OAK, .01); [g.box(x - .07, y0 - .1, .42, x + .07, y1 + .1, F - .2, OAK) for x in (-1.5, 1.5)]
    for x in (-1.5, 1.5):
        for y in (y0 - .06, y1 + .06):
            with g.push(T(x, y, .42) @ R(pi / 2, "X")): g.lathe([(.36, -.05), (.42, -.05), (.42, .05), (.36, .05), (.36, -.05)], 18, "c:iron", sharp=40); g.lathe([(0, -.08), (.07, -.08), (.07, .08), (0, .08)], 8, "c:iron", sharp=40); [g.tube((.05 * math.cos(a), .05 * math.sin(a), 0), (.37 * math.cos(a), .37 * math.sin(a), 0), .022, "c:iron", 4, caps=False) for a in (2 * pi * i / 8 for i in range(8))]
    for i in range(3): g.box(-1.3, y0 - .95 + i * .28, .24 * (i + 1) - .05, -.4, y0 - .65 + i * .28, .24 * (i + 1), "c:timber", .01)
    for x in (-1.3, -.4): g.tube((x, y0 - .95, .1), (x, y0 - .05, F - .05), .035, "c:timber", 4)
    g.tube((1.7, .55, 3.2), (1.7, .55, 4.05), .07, "c:iron", 8); g.push(T(1.7, .55, 4.05)); g.lathe([(.04, .02), (.14, .05), (.0, .2)], 8, "c:iron", sharp=30); g.m.pop(); g.tube((x1, 0, .5), (x1 + 1.3, 0, .15), .05, "c:iron", 5)
    planter(g, 1.0, y0 - .02, F + .5, .85, "bed_mixed", WH, .18, .2); pots(g, .1, y0 - .55, 0, .2, "bed_rose"); [g.tube((2.75, -.7 + i * .17, .09), (3.2, -.7 + i * .17, .09), .08, "c:bark", 6) for i in range(5)]; [g.tube((2.75, -.6 + i * .17, .24), (3.2, -.6 + i * .17, .24), .08, "c:bark", 6) for i in range(4)]; crate(g, 1.3, -1.7, 0, .5, .4, .3, .3)
    return [steam(g, 1.7, .55, 4.2, .9, 2.6)]
def steam(g, x, y, z, w, h):
    s = Geo(2)
    for a in (0, pi / 2):
        with s.push(R(a + .4)): s.quad((-w / 2, 0, 0), (w / 2, 0, 0), (w / 2, 0, h), (-w / 2, 0, h), "water", [(0, 1), (1, 1), (1, 0), (0, 0)] if False else [(0, 0), (1, 0), (1, 1), (0, 1)])
    return moving("steam", s, (x, y, z))

@piece
def signal_post(g):
    H = 6.6; g.box(-.4, -.4, -1, .4, .4, .12, "c:stone", .03, skip="d"); g.box(-.13, -.13, 0, .13, .13, 2.2, WH, .015); g.box(-.11, -.11, 2.2, .11, .11, H, WH, .015); g.box(-.135, -.135, 0, .135, .135, .9, "c:black", .015); g.push(T(0, 0, H)); g.lathe([(.18, 0), (.18, .06), (.08, .1), (.05, .3), (.12, .42), (.03, .6), (0, .85)], 10, "c:red", sharp=60); g.m.pop()
    with g.push(T(0, -.18, H - .75) @ R(.0, "Y")):
        g.box(-1.45, -.02, -.14, .12, .02, .16, "c:red", .005); g.box(-1.2, -.026, -.14, -1.02, -.018, .16, WH); g.box(-1.2, .018, -.14, -1.02, .026, .16, "c:black"); g.push(R(pi / 2, "X")); g.lathe([(0, -.06), (.09, -.06), (.09, .06), (0, .06)], 10, "c:iron", sharp=40); g.m.pop(); g.box(.1, -.03, -.24, .46, .03, .24, "c:iron", .01); [g.push(T(.28, -.035, z) @ R(pi / 2, "X")) and (g.lathe([(0, 0), (.08, 0), (.08, .01), (0, .012)][::-1] if False else [(.08, 0), (.08, .012), (0, .014)], 10, m, sharp=40), g.m.pop()) for z, m in ((.12, "c:red"), (-.12, "c:green"))]
    g.box(.18, -.02, H - .95, .42, .2, H - .62, "c:black", .02); g.tube((.13, 0, .3), (.13, -.1, H - .8), .014, "c:iron", 4)
    for s in (-1, 1): g.tube((s * .2, .85, 0), (s * .16, .2, H - 1.3), .025, "c:iron", 4)
    for i in range(18): t = (i + .5) / 18; y = .85 - .65 * t; z = (H - 1.3) * t; g.tube((-.2 + .04 * t, y, z), (.2 - .04 * t, y, z), .014, "c:iron", 4, caps=False)
    g.box(-.45, -.1, H - 1.45, .45, .5, H - 1.4, "c:greywood", .01); railing(g, [(-.42, .02, H - 1.4), (-.42, .48, H - 1.4)], .8, .5, "c:iron", .015); railing(g, [(.42, .02, H - 1.4), (.42, .48, H - 1.4)], .8, .5, "c:iron", .015)
    g.box(.7, -.35, -.3, 1.25, .1, .75, "c:green", .02); g.box(.65, -.4, .75, 1.3, .15, .82, "c:lead", .02); [g.tube((-1.5 - i * 2.2 if False else -1.0, 0, 0), (-1.0, 0, .4), .02, "c:iron", 4) for i in range(1)]

@piece(ao=.8)
def fence_4m(g):
    """Split rails between chestnut posts; pieces join end to end."""
    for x in (-2, 0): 
        t = g.rng.uniform(-.03, .03); g.push(T(x, 0) @ R(g.rng.uniform(-.2, .2)) @ R(t, "X")); q = lambda z, k=1: [(a * k, b * k, z) for a, b in ((-.08, -.06), (.07, -.08), (.09, .05), (-.05, .08))]; A, B = q(-.7), q(1.18, .92); [g.quad(A[i], A[(i + 1) % 4], B[(i + 1) % 4], B[i], "c:greywood") for i in range(4)]; g.poly([V(p) for p in B], "c:endgrain"); g.m.pop()
    for a, b in ((-2, 0), (0, 2)):
        for z in (.36, .68, 1.0): e, f = z + g.rng.uniform(-.03, .03), z + g.rng.uniform(-.03, .03); m = ((a + b) / 2, g.rng.uniform(-.03, .03), (e + f) / 2 + g.rng.uniform(-.02, .015)); g.path([(a - .1, .02 * (1 if a else -1), e), m, (b + .1, .02 * (-1 if a else 1), f)], .052, "c:greywood", 5, True, [.036, .056, .036])
    for i in range(3): tuft(g, g.rng.uniform(-1.8, 1.8), g.rng.uniform(-.1, .1), -.05, .22, "shrub", 3)
