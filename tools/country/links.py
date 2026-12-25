# SPDX-License-Identifier: Apache-2.0
"""Links: grey slate, white harling and old stone by the sea."""
from country import *

@piece(lod=True)
def clubhouse_links(g):
    H, S1, ST = "harl:white", "greyslate", "c:stone"; pl = ("ashlar:grey", .55); D = "c:navy"
    with g.push(T(0, 0, .45)):
        # middle: two storeys under a steep roof, crow-stepped gables, a chimney on each
        x0, x1, y0, y1, e, pt = -8, 8, -2, 6.6, 5.5, .92
        f = win([5.35 - 2.75, 13.4], 3.5, 1.05, 1.55) + win([.95, 15.05], .95, .8, 1.5) + win([.95, 15.05], 3.5, .8, 1.55)
        back = win([2, 5, 11, 14], .95) + win([2, 5, 8, 11, 14], 3.5) + door(8, pane="door_green")
        end = win([2.2, 6.4], 3.5); block(g, x0, y0, x1, y1, 0, e, H, {"f": f, "b": back, "l": end, "r": end}, pl, gables="x", pitch=pt, gops={k: win(4.3, 6.3, .8, 1.2)[0] for k in "lr"}, corner=ST)
        zr = gable_roof(g, x0 + .1, y0, x1 - .1, y1, e, pt, S1, .32, -.0, "c:lead", None, .12, ends=(0, 0), gutter="c:iron")
        for x in (x0 + .12, x1 - .12): skews(g, x, y0 - .1, y1 + .1, e, pt, ST, .5, step=.52); stack(g, x, (y0 + y1) / 2, zr - .4, zr + 1.7, 1.0, 1.5, H, 3)
        for x in (-5.4, 5.4): dormer(g, x, y0 + 1.1, e + 1.25 * pt, 1.75, 1.6, pt, S1, H, barge="c:white")
        for x in (-5.35, 5.35): canted(g, x, y0, 3.6, 1.15, 0, 3.0, H)
        # porch tower in the middle with the clock
        w = 4.6; px = -w / 2; ops = [dict(door(w / 2, 1.5, 2.55, "door_glazed_dark", ST, tw=.24, depth=.4)[0], arch=.5)] + win([.95, 3.65], 1.0, .55, 1.35, bars=0) + win([1.45, 3.15], 3.55, .9, 1.6)
        block(g, px, -3.9, -px, y0 + .1, 0, e + .5, H, {"f": ops, "l": win(1.1, 3.55, .7, 1.5), "r": win(1.1, 3.55, .7, 1.5)}, pl, skip="b", gables="y", pitch=.95, corner=ST)
        with g.push(T(0, -3.9)):
            zp = e + .5; gable_roof(g, px + .1, 0, -px - .1, 5.2, zp, .95, S1, .3, 0, "c:lead", None, .1, "y", (0, 0))
            with g.push(R(-pi / 2) @ T(0, 0)): skews(g, -.12, px - .1, -px + .1, zp, .95, ST, .48, step=.45)
            k = 12 if g.far else 28; c = [(.62 * math.cos(2 * pi * i / k), -.06, zp + .95 + .62 * math.sin(2 * pi * i / k)) for i in range(k)]; g.poly(c, "c:clock", [(.5 + .47 * p[0] / .62, .5 + .47 * (p[2] - zp - .95) / .62) for p in c]); g.push(T(0, 0, zp + .95) @ R(pi / 2, "X")); g.lathe([(.74, 0), (.74, .1), (.62, .12), (.62, .05)], k, ST, sharp=30); g.m.pop()
            g.box(-1.35, -.5, 3.0, 1.35, 0, 3.12, "c:lead", .02); [g.box(s * 1.15 - .07, -.42, 2.6, s * 1.15 + .07, 0, 3.0, ST, .02) for s in (-1, 1)]; [lantern(g, s * 1.28, -.0, 2.05) for s in (-1, 1)]
        # left: low wing with a veranda on iron posts
        a, b = -15, -7.9; block(g, a, -.6, b, 5.4, 0, 3.0, H, {"f": win([1.2, 5.9], .75, 1.1, 1.6) + door(3.55, 1.5, 2.3, "door_glazed"), "l": win([1.7, 4.3], .85), "b": win([1.6, 3.6, 5.6], .95)}, pl, gables="x", skip="r", pitch=.8, corner=ST); gable_roof(g, a + .1, -.6, b, 5.4, 3.0, .8, S1, .3, 0, "c:lead", None, .11, ends=(0, 0), gutter="c:iron"); skews(g, a + .12, -.7, 5.5, 3.0, .8, ST, .44); stack(g, a + .45, 2.4, 5.0, 6.8, .8, 1.1, H, 2)
        plane(g, [(a + .1, -3.1, 2.55), (b - .1, -3.1, 2.55), (b - .1, -.62, 3.05), (a + .1, -.62, 3.05)], "c:lead", .07, "c:white", "c:white"); n = 5
        for i in range(n):
            x = a + .3 + (b - a - .6) * i / (n - 1); g.lathe([(0, 0)], 3, D) if False else None; g.push(T(x, -2.95)); g.lathe([(.1, 0), (.1, .15), (.05, .25), (.045, 2.2), (.1, 2.32), (.1, 2.45)], 7, D, sharp=40); g.m.pop()
            if i < n - 1 and not g.far: q = (b - a - .6) / (n - 1); g.path([(x + q * t, -2.95, 2.2 + .28 * math.sin(pi * t)) for t in (j / 6 for j in range(7))], .022, D, 4, False)
        bench(g, -13.2, -1.2, 0); bench(g, -9.6, -1.2, 0)
        # right: sun lounge, mostly glass
        a, b = 7.9, 15; o = [dict(x=x, z=.62, w=1.45, h=1.95, pane="c:casement", trim="c:white", tw=.06, depth=.12, bars=2, sill=True) for x in (1.15, 2.85, 4.55, 6.2)]; o2 = [dict(o[0], x=x) for x in (1.0, 2.75, 4.5)]
        block(g, a, -1.4, b, 4.1, 0, 2.95, "clapboard:white", {"f": o, "r": o2, "b": win([2, 5], .95)}, pl, skip="l"); hip_roof(g, a - .1, -1.4, b, 4.1, 2.95, .62, S1, .35, gutter="c:iron")
        with g.push(T(11.6, 1.35, 4.35)): block(g, -1.3, -.8, 1.3, .8, 0, .85, "c:white", {k: [dict(x=x, z=.12, w=.8, h=.6, pane="c:casement", bars=0, sill=False, depth=.05) for x in ((.65, 1.95) if k in "fb" else (.8,))] for k in "flrb"}, found=0); hip_roof(g, -1.3, -.8, 1.3, .8, .85, .55, "c:lead", .15, None); g.tube((0, 0, 1.2), (0, 0, 2.1), .025, "c:iron", 5); vane(g, 0, 0, 2.05)
    # terrace of flags behind a low wall
    Y = -8.6; g.quad((-15, Y, .45), (15, Y, .45), (15, -.6, .45), (-15, -.6, .45), "flags")
    for M, L, gap in ((T(-15, Y), 30, 1), (T(15, Y) @ R(pi / 2), 8, 0), (T(-15, Y + 8) @ R(-pi / 2), 8, 0)):
        with g.push(M):
            g.quad((0, 0, -2), (L, 0, -2), (L, 0, .46), (0, 0, .46), "fieldstone:grey")
            for a, b in ((0, 13.4), (16.6, 30)) if gap else ((0, L),): g.box(a, 0, .4, b, .34, 1.05, "fieldstone:grey", 0, skip="d"); g.box(a - .04, -.05, 1.05, b + .04, .39, 1.17, ST, .02)
    for i in range(3): g.box(-1.75, Y - 1.05 + i * .35, -.8, 1.75, Y + .1, .15 * (i + 1), ST, .02, skip="bd")
    for s in (-1, 1): g.box(s * 1.75 - .28, Y - .1, -1, s * 1.75 + .28, Y + .46, 1.35, H, .03, skip="d"); g.box(s * 1.75 - .34, Y - .16, 1.35, s * 1.75 + .34, Y + .52, 1.47, ST, .02); pots(g, s * 1.75, Y + .18, 1.47, .22, "bed_mixed", "c:navy")
    for i, x in enumerate((-12.4, -8.4, -4.6, 4.6, 8.4, 12.4)): table(g, x, -5.9 - .5 * (i % 2), .45, .15 * (-1) ** i)
    bench(g, -3.2, -3.4, .45); bench(g, 3.2, -3.4, .45)
    g.box(11.2, -3.0, .45, 14.2, -2.9, 1.25, "c:darkwood"); g.box(11.2, -2.95, 1.05, 14.2, -2.5, 1.12, "c:darkwood")
    for i, c in enumerate(("navy", "red", "green", "white", "navy", "tartan")): bag(g, 11.5 + i * .48, -3.25, .45, .1 * (-1) ** i, "c:" + c)
    for x in (-14.4, 14.4): lamppost(g, x, Y + .8, .45)
    flagpole(g, 9.4, Y - 2.0, 0, 9.5); g.lathe([(.0, 0)], 3, ST) if False else None
    for x in (-7.2, 7.2): planter(g, x, -2.4 + .45, .45, 1.2, "bed_mixed", "c:navy", .4, .45)
def lantern(g, x, y, z, mat="c:iron"):
    if g.far: return
    g.box(x - .03, y - .16, z + .30, x + .03, y, z + .34, mat); g.push(T(x, y - .16, z)); g.lathe([(.05, 0), (.085, .26)], 6, "glow", sharp=10); g.lathe([(.11, .26), (.03, .36), (0, .38)], 6, mat, sharp=10); g.lathe([(0, -.03), (.06, -.02), (.05, .0)], 6, mat); g.m.pop()
def vane(g, x, y, z, mat="c:brass"):
    """Weather vane: an arrow with a ship above it."""
    g.box(x - .55, y - .01, z, x + .55, y + .01, z + .03, mat); p = [(.55, -.08), (.8, .015), (.55, .11)]; q = [(-.55, -.09), (-.3, .015), (-.55, .12), (-.75, .12), (-.65, .015), (-.75, -.09)]; s = [(-.3, .1), (.34, .1), (.22, .24), (.02, .24), (.02, .58), (-.02, .58), (-.02, .24), (-.22, .24)]; w = [(.05, .28), (.28, .28), (.05, .56)]
    for r in (p, q, w): f = [(x + a, y - .012, z + b) for a, b in r]; g.poly(f, mat); g.poly([(a, y + .012, c) for a, _, c in f[::-1]], mat)
    for r in (s[:4] + s[6:], ): f = [(x + a, y - .012, z + b) for a, b in s[:3] + s[7:]]; g.poly(f, mat); g.poly([(a, y + .012, c) for a, _, c in f[::-1]], mat)

@piece(lod=True)
def castle_ruin(g):
    M = "fieldstone:grey"; n3 = lambda s, k: noise.noise(V((s, k, 1.7))); grass = "lawn"
    def merlon(top, s, w=1.5): return top + (.9 if int(s / w) % 2 else 0)
    # the keep: four storeys, one corner fallen
    def keep(s):
        s = (s - 5.5) % 46; d = min(abs(s - 24.5), 46 - abs(s - 24.5)); return 17.5 - 13.5 * max(0, 1 - d / 9.5) ** .8 + 1.2 * n3(s * .5, 1) + (.8 if int(s / 1.3) % 2 and d > 11 else 0)
    at, L = line((-14.5, 7), (-14.5, 1.5), (-3, 1.5), (-3, 13), (-14.5, 13), (-14.5, 7)); hs = [((h[0] + 5.5) % 46, *h[1:]) for h in [(5.75, 0, 1.8, 3.0, 1)] + [(s, z, .9, 1.8, 1) for z in (5.4, 9.6) for s in (3.2, 8.4)] + [(s, z, .8, 1.6, 1) for z, r in ((5.4, (14.4, 18.6, 37.6, 42.6)), (9.6, (14.4, 37.6, 42.6)), (13.4, (3.2, 8.4, 42.6))) for s in r] + [(28.2, 1.2, .7, 1.5, 1)]]
    rough(g, at, L, keep, 1.5, M, hs, .85, 1.0, seed=1, close=True)
    g.box(-15.2, .62, 4.6, -2.3, .9, 4.82, "ashlar:grey", 0)
    for z in (4.6, 8.8) if not g.far else ():           # corbels of the lost floors
        for i in range(6): g.box(-13 + i * 1.7, 2.1, z - .3, -12.6 + i * 1.7, 2.65, z, "ashlar:grey", 0, skip="f")
    for x, y in ((-15.2, .8), (-2.3, .8)): g.push(T(x, y)); g.box(-.55, -.55, -2, .55, .55, 4.2, M, 0, skip="d"); g.poly([(-.55, -.55, 4.2), (.55, -.55, 4.2), (.1, .3, 6.2), (-.1, .3, 6.2)], M); g.poly([(.55, -.55, 4.2), (.55, .55, 4.2), (.1, .3, 6.2)], M); g.poly([(-.55, .55, 4.2), (-.55, -.55, 4.2), (-.1, .3, 6.2)], M); g.m.pop()
    # curtain wall round the yard: gatehouse in front, long breach on the right
    a1, L1 = line((-15.2, 1.2), (-16.5, -9), (-8.2, -14.4)); rough(g, a1, L1, lambda s: 5.6 + .9 * n3(s * .3, 3) - 3.8 * max(0, 1 - abs(s - 13) / 3.2) + (.8 if int(s / 1.4) % 2 else 0), 1.3, M, [(5, 2.2, .35, 1.5, 0), (17, 2.0, .35, 1.5, 0)], .8, 1.0, seed=4)
    a2, L2 = line((-1.2, -15.2), (9, -13.2), (17.5, -5.5)); rough(g, a2, L2, lambda s: max(.7, 5.8 - 5.2 * max(0, 1 - abs(s - 15.5) / 6.0) ** .7 + .8 * n3(s * .35, 5) + (.8 if int(s / 1.4) % 2 and s < 9 else 0)), 1.3, M, [(4.2, 2.2, .35, 1.5, 0), (7.6, 2.2, .35, 1.5, 0)], .8, 1.0, seed=6)
    a3, L3 = line((17.6, 1.5), (16.5, 11.5), (8, 16), (-3.2, 13.4)); rough(g, a3, L3, lambda s: 4.6 - 3.4 * max(0, 1 - abs(s - 21) / 5) + .9 * n3(s * .3, 7) - .08 * s, 1.3, M, [(6, 1.9, 1.0, 1.9, 1)], .9, 1.0, seed=8)
    # gatehouse: two half towers and an arch between them
    for x, h, sd in ((-6.9, 9.2, 11), (-2.3, 7.0, 12)):
        at, L = ring(x, -14.0, 1.95); rough(g, at, L, lambda s, h=h, sd=sd: h + .7 * n3(s * .9, sd) - (2.6 * max(0, math.sin(s / 1.95 - .4)) if sd == 12 else 0) + (.7 if int(s / .9) % 2 else 0), .9, M, [(8.9, 2.4, .3, 1.4, 0), (8.9, 5.0, .3, 1.4, 0)], .62, 1.0, seed=sd, close=True)
    at, L = line((-5.6, -14.6), (-3.6, -14.6)); rough(g, at, L, lambda s: 6.4 + .3 * n3(s, 2), 2.4, M, [(1.0, 0, 2.0 - .02, 3.7, 1)], .5, 1.0, seed=3)
    # round tower on the corner towards the sea, torn open
    at, L = ring(17.4, -2.0, 3.5); rough(g, at, L, lambda s: 12.4 - 8.6 * max(0, math.cos(s / 3.5 - 2.5)) ** 1.6 + 1.1 * n3(s * .7, 9) + (.7 if int(s / 1.1) % 2 else 0), 1.1, M, [(16.4, z, .5, 1.6, 0) for z in (3, 7)] + [(12.6, 0.0, 1.5, 2.4, 1)], .74, 1.0, seed=9, close=True)
    # a tall broken window wall of the hall
    at, L = line((2.5, 4.5), (13.4, 7.6)); rough(g, at, L, lambda s: 8.6 - .55 * abs(s - 4) - 3.2 * max(0, (s - 6.5) / 5) + .9 * n3(s * .8, 13), 1.1, M, [(2.4, 2.6, 1.5, 3.6, 1), (5.6, 2.6, 1.5, 3.6, 1), (9.0, 2.2, 1.4, 2.2, 1)], .7, 1.0, seed=13)
    for x, y in ((2.55, 4.3), (13.3, 7.5)): pass
    g.quad((-16.5, -13, -.02), (17, -13, -.02), (17, 13, -.02), (-15, 13, -.02), grass) if False else None
    rr = g.rng; stones(g, 46 if not g.far else 14, lambda: [(rr.gauss(-2.4, 2.0), rr.gauss(1.0, 2.2) + 12), (rr.gauss(14, 2.6), rr.gauss(-9, 2.0)), (rr.gauss(-13.5, 2.0), rr.gauss(-13, 1.6)), (rr.gauss(13, 2.4), rr.gauss(4, 2.6)), (rr.uniform(-12, 12), rr.uniform(-10, 0))][rr.randrange(5)], (.22, .62), M)
    for _ in range(44 if not g.far else 0): x, y = rr.choice(((rr.uniform(-15.5, 16), -14.6 + rr.gauss(0, .8)), (rr.uniform(-15, -2), rr.gauss(.3, .4)), (rr.uniform(0, 14), rr.gauss(6.2, .8)), (rr.gauss(17.5, 3), rr.gauss(-6.2, .7)))); tuft(g, x, y, 0, rr.uniform(.3, .6), "shrub", 4)
    for x, y, z, k in ((-14.4, .72, 0, 7), (-4.2, .72, 0, 6), (-8.6, -15.6, 0, 5), (12.6, 5.9, 0, 6)):          # ivy climbing the stones
        for i in range(int(k * 9) if not g.far else 12): h = rr.random() ** 1.3 * k; g.card((x + rr.gauss(0, .9 * (1 - h / k * .6)), y - .12 - rr.random() * .15, z + h), (rr.uniform(-.5, .5), -1, rr.uniform(-.2, .6)), rr.uniform(.6, 1.0) * (1.6 if g.far else 1), "leaf:shrub" if i % 3 else "leaf:vine", rr.uniform(0, 6.3), (x, y + .8, z + h))
    for i in range(7): g.box(-5.4 + .0, -16.4 - i * .9, -.35, -3.8, -15.6 - i * .9, .06, "ashlar:grey", .03) if not g.far else None

def cottage(g, x, w, d, e, wall_, pitch, doorc, dx, wx, dorm=(), slates="greyslate", porch=False, trim="c:stone", y0=-3.2, ends="", back=True, box=(), dorm_kind="gable"):
    """One cottage of a row, front at y0. dx, wx: door and windows from its left side."""
    f = door(dx, 1.0, 2.05, doorc, trim, depth=.26) + win([a for a in wx], .85, 1.0, 1.25, trim=trim); 
    for a in box: next(o for o in f if o["x"] == a)["flowers"] = "bed_mixed"
    if e > 4: f += win([min(max(a, .8), w - .8) for a in [dx] + list(wx)], 3.15, .95, 1.2, trim=trim)
    b = win(spread(w, 2), .95, .9, 1.15, trim=trim) if back else []
    block(g, x, y0, x + w, y0 + d, 0, e, wall_, {"f": f, "b": b}, None, gables="x", pitch=pitch); zr = gable_roof(g, x, y0, x + w, y0 + d, e, pitch, slates, .22, .0, "c:terracotta" if slates != "greyslate" else "c:lead", None, .10, ends=(0, 0), gutter="c:iron")
    for a in dorm: dormer(g, x + a, y0 + .75, e + .85 * pitch, 1.35, 1.35, pitch, slates, wall_, kind=dorm_kind, trim=trim)
    if porch: zz = 2.35; plane(g, [(x + dx - .85, y0 - .85, zz), (x + dx + .85, y0 - .85, zz), (x + dx + .85, y0, zz + .45), (x + dx - .85, y0, zz + .45)], slates, .08, "c:white", "c:white"); [g.box(x + dx + s * .75 - .05, y0 - .78, 0, x + dx + s * .75 + .05, y0 - .68, zz, "c:white") for s in (-1, 1)]
    g.box(x + dx - .6, y0 - .55, -.6, x + dx + .6, y0, .06, "ashlar:grey", .02, skip="bd"); return zr
@piece(damp=1.4)
def cottages_a(g):
    y = -3.2; xs = [(-17, 7.2, 2.75, "harl:white", .95, "plank_blue", 3.6, (1.5, 5.7), (1.6, 5.4)), (-9.8, 6.4, 5.2, "harl:blue", .82, "door_navy", 1.4, (4.4,), ()), (-3.4, 7.4, 2.95, "harl:cream", .95, "door_red", 3.7, (1.6, 5.8), (3.7,)), (4.0, 6.2, 5.0, "harl:white", .85, "door_green", 4.8, (1.8,), ()), (10.2, 6.8, 2.75, "harl:pink", .95, "plank_blue", 2.0, (4.9,), (2.2, 4.8))]; zs = []
    for i, (x, w, e, m, p, dc, dx, wx, dm) in enumerate(xs): zs.append(cottage(g, x, w, 6.4, e, m, p, dc, dx, wx, dm, porch=i in (0, 3), box=wx if i % 2 == 0 else ()))
    for i, x in enumerate((-16.6, -9.8, -3.4, 4.0, 10.2, 16.6)): z = max(zs[max(i - 1, 0)], zs[min(i, 4)]); stack(g, x, 0, z - 1.6, z + 1.0, .85, .75, "harl:white" if i % 2 else "harl:cream", 2 + i % 2)
    for x in (-17, 17): skews(g, x + (.12 if x < 0 else -.12), y - .05, 3.25, 2.75, .95, "c:stone", .36)
    # lane in front with the gear of the boats
    g.quad((-17, -4.7, .03), (17, -4.7, .03), (17, y, .03), (-17, y, .03), "cobble"); g.quad((-17, -4.7, -2), (17, -4.7, -2), (17, -4.7, .03), (-17, -4.7, .03), "fieldstone:grey")
    for x, a in ((-14.4, .1), (-13.6, .4), (-14.0, .2), (6.7, -.2), (7.5, .1)): creel(g, x, -3.75, .03 if x != -14.0 else .4, a)
    barrel(g, -4.0, -3.6); bench(g, -7.2, -3.65, .03, 0, 1.5, "c:blue"); bench(g, 13.2, -3.65, .03, 0, 1.4, "c:white"); coil(g, 8.6, -3.8, .03); pots(g, .9, -3.65, .03, .2); pots(g, -.7 + .1, -3.65, .03, .2, "bed_rose"); pots(g, 10.9, -3.6, .03, .22, "bed_mixed", "c:blue"); crate(g, -11.3, -3.8, .03, a=.2, fill="c:net")
    g.tube((2.2, -4.45, -.3), (2.2, -4.45, 2.3), .05, "c:greywood", 6); g.tube((6.6, -4.45, -.3), (6.6, -4.45, 2.3), .05, "c:greywood", 6); net(g, (2.2, -4.45, 2.15), (6.6, -4.45, 2.15), 1.5)
def net(g, a, b, h, sag=.25, n=9):
    """Fishing net hung up to dry."""
    a, b = V(a), V(b); side = V((a.y - b.y, b.x - a.x, 0)).normalized() * .02; f = lambda u, v: a.lerp(b, u) + side * 8 * math.sin(u * 17 + v * 2) + V((0, 0, -sag * math.sin(pi * u) - v * h * (1 - .22 * abs(math.sin(u * 9))))); 
    for i in range(n):
        for j in range(2): q = [f(i / n, (j + 1) / 2), f((i + 1) / n, (j + 1) / 2), f((i + 1) / n, j / 2), f(i / n, j / 2)]; [(g.poly(t, "c:net"), g.poly([p + side for p in t[::-1]], "c:net")) for t in (q[:3], [q[0], q[2], q[3]])]
    if not g.far: [g.blob(f(i / 7, 0), .07, "c:orange", 0, 0) for i in range(1, 7)]
@piece(damp=1.4)
def cottages_b(g):
    y = -3.2; zs = []
    zs.append(cottage(g, -17, 7.6, 6.4, 5.1, "fieldstone:", .85, "plank_green", 5.9, (1.7, 3.9), trim="c:white")) if False else zs.append(cottage(g, -17, 7.6, 6.4, 5.1, "fieldstone", .85, "plank_green", 5.9, (1.6, 3.9), trim="c:white", box=(1.6,)))
    zs.append(cottage(g, -9.4, 6.6, 6.4, 2.8, "harl:yellow", .98, "door_navy", 1.7, (4.6,), (1.8, 4.8), "shakes:red" if False else "greyslate", dorm_kind="shed"))
    # net loft: gable to the lane, wide doors, hoist beam
    x0, x1 = -2.8, 4.4; w = x1 - x0; h = 4.6; y0 = -3.7; f = [dict(x=w / 2, z=0, w=2.7, h=2.6, kind="door", pane="c:barn_door", trim="c:white", tw=.12, depth=.18)] + win([.85, w - .85], 1.0, .8, 1.1, "mill", "c:white") + win([1.3, w - 1.3], 3.2, .8, 1.0, "mill", "c:white")
    f[0]["pane"] = "c:door_glazed_dark" if False else "c:plank_blue"; block(g, x0, y0, x1, 3.2, 0, h, "upright:tarred", {"f": f, "b": win([1.8, 5.4], 1.2, trim="c:white")}, ("fieldstone:grey", .7), gables="y", pitch=.95, gops={"f": dict(x=w / 2, z=h + .35, w=1.2, h=1.7, kind="door", pane="c:plank_blue", trim="c:white", tw=.1, depth=.12)}); zl = gable_roof(g, x0, y0, x1, 3.2, h, .95, "greyslate", .28, .3, "c:lead", "c:white", .1, "y")
    g.box(x0 + w / 2 - .09, y0 - 1.5, zl - .75, x0 + w / 2 + .09, y0, zl - .52, "c:darkwood", .01); g.tube((x0 + w / 2, y0 - 1.35, zl - .75), (x0 + w / 2, y0 - 1.35, 3.6), .018, "c:rope", 4); crate(g, x0 + w / 2, y0 - 1.35, 3.1, .7, .6, .5, .3)
    zs.append(cottage(g, 4.4, 6.0, 6.4, 2.85, "harl:white", .95, "door_red", 3.0, (1.1, 4.9), (3.0,), porch=True, box=(1.1, 4.9))); zs.append(cottage(g, 10.4, 6.6, 6.4, 5.0, "harl:sage", .85, "door_navy", 4.9, (1.7,), ()))
    for x, z in ((-16.6, zs[0]), (-9.4, zs[0]), (-3.1, zs[1]), (4.7, zs[2]), (10.4, zs[3]), (16.6, zs[3])): stack(g, x, 0, z - 1.6, z + 1.0, .85, .75, "harl:white" if x > 0 else "fieldstone", 2)
    for x, e, p in ((-16.88, 5.1, .85), (16.88, 5.0, .85)): skews(g, x, y - .05, 3.25, e, p, "c:stone", .36)
    g.quad((-17, -4.7, .03), (17, -4.7, .03), (17, y, .03), (-17, y, .03), "cobble"); g.quad((-17, -4.7, -2), (17, -4.7, -2), (17, -4.7, .03), (-17, -4.7, .03), "fieldstone:grey")
    for x, z, a in ((-6.6, .03, .1), (-5.8, .03, -.1), (-6.2, .4, .3), (-5.0, .03, .2)): creel(g, x, -3.8, z, a)
    barrel(g, 5.0, -3.9, .03) if False else None; bench(g, -12.6, -3.65, .03, 0, 1.5, "c:green"); pots(g, -10.2, -3.6, .03, .22, "bed_rose"); pots(g, 14.1, -3.6, .03, .22, "bed_mixed", "c:navy"); barrel(g, 3.0, -4.2, .03); barrel(g, 3.65, -4.1, .03, .8, .27); crate(g, -1.6, -4.25, .03, a=.15, fill="c:net"); coil(g, -2.6, -4.3, .03); bush(g, 9.9, -3.6, 0, .5, "bed_rose")
    boat(g, 12.6, -4.1, .38, pi / 2 + .08, 3.8, 1.3, "c:green", "c:white", .22)

@piece(lod=True)
def lighthouse_striped(g):
    H = 27.0; n, k = (32, 27) if not g.far else (16, 9); r = lambda z: 1.75 + 1.75 * (1 - z / H) ** 1.7; turns = 1.55; tw = lambda z: 2 * pi * turns * z / H; zs = [H * i / k for i in range(k + 1)]; B = n // 4
    p = lambda i, j: V((r(zs[i]) * math.sin(2 * pi * j / n + tw(zs[i])), -r(zs[i]) * math.cos(2 * pi * j / n + tw(zs[i])), 1.2 + zs[i]))
    for i in range(k):
        for j in range(n):
            q = [p(i, j), p(i, j + 1), p(i + 1, j + 1), p(i + 1, j)]; nn = [V((a.x, a.y, .12 * a.xy.length)).normalized() for a in q]; m = "harl:red" if False else ("strip" if j // B % 2 else "harl:white"); L = 2 * pi * 2.6 / n
            for t in ((0, 1, 2), (0, 2, 3)): g.poly([q[a] for a in t], m, [((j, j + 1, j + 1, j)[a] * L, (zs[i], zs[i], zs[i + 1], zs[i + 1])[a]) for a in t], [nn[a] for a in t])
    g.lathe([(4.6, -2), (4.5, .3), (4.4, .35), (3.95, .35), (3.8, 1.05), (3.55, 1.25)], n, "ashlar:grey", sharp=40)
    for i, z in enumerate((5.2, 10.4, 15.6, 20.6)):
        with g.push(R(-.5 + i * 1.05) @ T(0, -r(z + .5) + .06, 1.2)): g.box(-.52, -.16, z - .14, .52, .4, z + 1.5, "c:white", .03, skip="b"); o = win(0, z, .66, 1.25, "sash", None, depth=.14, bars=1, sill=False)[0]; g.quad((-.34, -.165, z), (.34, -.165, z), (.34, -.165, z + 1.3), (-.34, -.165, z + 1.3), "c:sash")
    with g.push(T(0, -3.75)): block(g, -1.15, -1.1, 1.15, .6, .3, 3.0, "harl:white", {"f": door(1.15, 1.05, 2.1, "door_red", z=.35)}, found=2, skip="b"); gable_roof(g, -1.15, -1.1, 1.15, .6, 3.0, .7, "greyslate", .15, .15, "c:lead", "c:white", .08, "y", (1, 0)); [g.box(-.8, -1.1 - .34 * (3 - i), -1, .8, -1.0, .115 * (i + 1), "ashlar:grey", .02, skip="bd") for i in range(3)]
    # gallery and lantern
    z = 1.2 + H; m = 24 if not g.far else 12; g.lathe([(1.75, z - .6), (1.95, z - .45), (2.05, z - .2), (2.6, z + .05), (2.6, z + .25), (0, z + .25)], m, "c:white", sharp=40); R0 = 2.52; pts = [(R0 * math.sin(2 * pi * i / m), -R0 * math.cos(2 * pi * i / m), z + .25) for i in range(m + 1)]; railing(g, pts, 1.05, .22 if not g.far else 1.2)
    g.lathe([(1.5, z + .25), (1.5, z + 1.1), (1.62, z + 1.12), (1.62, z + 1.24), (1.42, z + 1.26)], m, "c:red"); g.lathe([(1.36, z + 1.24), (1.36, z + 3.3)], m, "c:glass"); g.lathe([(.4, z + 1.4), (.7, z + 1.9), (.75, z + 2.3), (.7, z + 2.7), (.4, z + 3.2)], 10, "glow") if False else None
    for i in range(12 if not g.far else 6):
        a = i * 2 * pi / (12 if not g.far else 6); s = 1 if i % 2 else -1; q = lambda h, a: (1.4 * math.sin(a), -1.4 * math.cos(a), z + h); b = a + 2 * pi / (12 if not g.far else 6); g.tube(q(1.24, a), q(3.3, a), .035, "c:white", 4, caps=False); g.tube(q(1.24, a), q(3.3, b), .02, "c:white", 4, caps=False) if not g.far else None
    g.lathe([(1.385, z + 2.0), (1.385, z + 2.6)], m, "glow"); g.lathe([(1.36, z + 3.26), (1.8, z + 3.32), (1.8, z + 3.42)] + [(1.66 * math.cos(a), z + 3.44 + 1.3 * math.sin(a)) for a in (pi / 2 * i / 6 for i in range(6))] + [(.2, z + 4.75)], m, "c:red", sharp=50); g.lathe([(.2, z + 4.7), (.3, z + 4.95), (.2, z + 5.2), (.04, z + 5.25), (.04, z + 6.4), (0, z + 6.45)], 8, "c:iron")
    # keeper's house, store and a white wall round them
    with g.push(T(9.2, .6)):
        zr = cottage(g, -4.2, 8.4, 6.0, 2.9, "harl:white", .85, "door_red", 4.2, (1.6, 6.8), (), porch=True, y0=-3.0, box=(1.6, 6.8), trim="c:red" if False else "c:stone"); [skews(g, x, -3.05, 3.05, 2.9, .85, "c:stone", .36) for x in (-4.08, 4.08)]; [stack(g, x, 0, zr - 1.2, zr + 1.0, .8, .8, "harl:white", 2) for x in (-3.8, 3.8)]
    with g.push(T(-7.6, 1.6)): block(g, -1.9, -1.8, 1.9, 1.8, 0, 2.3, "harl:white", {"f": door(1.9, 1.3, 1.95, "plank_green"), "l": win(1.8, .9, .7, .8)}, gables="x", pitch=.8); gable_roof(g, -1.9, -1.8, 1.9, 1.8, 2.3, .8, "greyslate", .15, .12, "c:lead", "c:white", .08)
    for p, q in (((-11, -5.4), (-1.9, -5.4)), ((1.9, -5.4), (15.2, -5.4)), ((15.2, -5.4), (15.2, 6)), ((-11, 6), (-11, -5.4))):
        a, b = V((*p, 0)), V((*q, 0)); L = (b - a).length
        with g.push(Matrix.Translation(a) @ R(math.atan2(b.y - a.y, b.x - a.x))): g.box(0, -.18, -2, L, .18, .95, "harl:white", 0, skip="d"); g.box(-.05, -.25, .95, L + .05, .25, 1.07, "c:stone", .03)
    for s in (-1, 1): g.box(s * 1.9 - .25, -5.65, -1, s * 1.9 + .25, -5.15, 1.4, "harl:white", .02, skip="d"); g.box(s * 1.9 - .31, -5.71, 1.4, s * 1.9 + .31, -5.09, 1.52, "c:stone", .02)
    bench(g, -4.6, -4.4, 0, 0, 1.6, "c:red"); flagpole(g, 12.6, -4.4, 0, 6.5, "c:red", "c:white", 1.2); barrel(g, -8.9, -.7)
kit.CUSTOM["strip"] = lambda: kit.material("harl_navy", "stucco_c_s.jpg", lin("2c4f86"), "stucco_n_s.jpg", rough=.85); TILE["strip"] = 2.2

@piece
def drystone_4m(g):
    drystone(g, 4.0, 1.08, seed=9)
    g.p = [(p, u, "fieldstone:grey" if m == "rubble" else m, n) for p, u, m, n in g.p]
    for x in (-1.6, -.2, 1.3): tuft(g, x, g.rng.choice((-.42, .42)), -.06, .22, "shrub", 3)

@piece(lod=True, ao=5)
def viaduct(g):
    M, A = "fieldstone:warm", "ashlar:pale"; n = 9; p = 150 / n; W = 3.1; H = 24.0; pw = 1.45; zs = 15.2; r = p / 2 - pw; seg = 14 if not g.far else 7; dk = 22.6
    arch = [(r * math.cos(pi * i / seg), zs + r * math.sin(pi * i / seg)) for i in range(seg + 1)]
    for i in range(n):
        x = -75 + p * (i + .5)
        for s in (-1, 1):                               # spandrels
            for a, b in zip(arch, arch[1:]): q = [(x + b[0], s * W, b[1]), (x + a[0], s * W, a[1]), (x + a[0], s * W, dk), (x + b[0], s * W, dk)]; q = q if s < 0 else q[::-1]; g.poly(q, M, [(c[0] * -s, c[2]) for c in q])
            for e in (-1, 1): a, b = sorted((x + e * r, x + e * p / 2)); q = [(a, s * W, zs), (b, s * W, zs), (b, s * W, dk), (a, s * W, dk)]; q = q if s < 0 else q[::-1]; g.poly(q, M, [(c[0] * -s, c[2]) for c in q])
            for a, b, c in zip(arch, arch[1:], range(seg)):         # ring of dressed stones
                o = 1.09 if c != seg // 2 or seg % 2 == 0 else 1.13; f = lambda z, k, y: (x + z[0] * k, y, zs + (z[1] - zs) * k); q = [f(a, 1, s * (W + .08)), f(b, 1, s * (W + .08)), f(b, o, s * (W + .08)), f(a, o, s * (W + .08))]; g.poly(q[::-1] if s < 0 else q, "c:stone"); q = [f(a, o, s * (W + .08)), f(b, o, s * (W + .08)), f(b, o, s * W), f(a, o, s * W)]; g.poly(q[::-1] if s < 0 else q, "c:stone")
        for a, b in zip(arch, arch[1:]): g.quad((x + a[0], -W, a[1]), (x + b[0], -W, b[1]), (x + b[0], W, b[1]), (x + a[0], W, a[1]), M, [(0, a[0]), (0, b[0]), (2 * W, b[0]), (2 * W, a[0])])
    for i in range(n + 1):                              # piers, wider towards the ground
        x = -75 + p * i; k = pw if 0 < i < n else pw; x0, x1 = (x - k, x + k) if 0 < i < n else ((x, x + k) if i == 0 else (x - k, x)); b = 1.0
        lo = [(x0 - b * (i > 0), -W - b, -7), (x1 + b * (i < n), -W - b, -7), (x1 + b * (i < n), W + b, -7), (x0 - b * (i > 0), W + b, -7)]; hi = [(x0, -W, zs), (x1, -W, zs), (x1, W, zs), (x0, W, zs)]
        for j in range(4): q = [lo[j], lo[(j + 1) % 4], hi[(j + 1) % 4], hi[j]]; g.poly(q, M, [(0, -7), ((V(q[1]) - V(q[0])).length, -7), ((V(q[1]) - V(q[0])).length - b, zs), (b, zs)])
        g.box(x0 - .22 * (i > 0), -W - .25, zs - .35, x1 + .22 * (i < n), W + .25, zs + .12, A, .06); g.box(x0 - (b + .2) * (i > 0), -W - b - .2, -7, x1 + (b + .2) * (i < n), W + b + .2, .8, A, .1, skip="d")
        for s in (-1, 1): g.box(max(x - .7, -75), s * W - .32 if s < 0 else s * W, zs + .1, min(x + .7, 75), s * W if s < 0 else s * W + .32, dk + 1.35, M, 0, skip="b" if s < 0 else "f"); g.box(max(x - .85, -75), min(s * (W - .4), s * (W + .45)), dk + 1.35, min(x + .85, 75), max(s * (W - .4), s * (W + .45)), dk + 1.6, "c:stone", .04)
    for s in (-1, 1):                                   # cornice on corbels, parapet
        g.box(-75, min(s * W, s * (W + .28)), dk, 75, max(s * W, s * (W + .28)), dk + .3, A, 0, skip="lr"); y0, y1 = sorted((s * (W - .28), s * (W + .1))); g.box(-75, y0, dk + .3, 75, y1, dk + 1.25, M, 0, skip="d"); g.box(-75, y0 - .06, dk + 1.25, 75, y1 + .06, dk + 1.4, "c:stone", 0, skip="lrd")
        if not g.far: [g.box(-74.4 + j * 1.24, min(s * W, s * (W + .2)), dk - .32, -74.05 + j * 1.24, max(s * W, s * (W + .2)), dk, "c:stone", 0, skip="bt" if s < 0 else "ft") for j in range(121) if abs((-74.2 + j * 1.24 + 75 + p / 2) % p - p / 2) > .9]
    g.quad((-75, -W + .28, dk + .3), (75, -W + .28, dk + .3), (75, W - .28, dk + .3), (-75, W - .28, dk + .3), "c:gravel"); [g.box(-75, y - .035, dk + .42, 75, y + .035, dk + .55, "c:rust", 0, skip="dlr") for y in (-.75, .75)]
    if not g.far: [g.box(-74.8 + j * 1.0, -1.25, dk + .3, -74.55 + j * 1.0, 1.25, dk + .43, "c:tarred", 0, skip="dlr") for j in range(150)]
    for s in (-1, 1): g.quad((s * 75, -s * W, -7), (s * 75, s * W, -7), (s * 75, s * W, dk + .3), (s * 75, -s * W, dk + .3), M)

@piece(damp=0)
def wreck(g):
    RU = "rustplate"; L, B, D = 27.0, 7.0, 4.6; n, m = 26, 9
    with g.push(T(0, 0, -.35) @ R(-.10, "Y") @ R(pi / 2) @ R(.035, "X")):  # lies along x, bow to the right, heeled to the front
        def sec(i):
            t = i / n; y = -L / 2 + L * t; w = B / 2 * (math.sin(min(t / .42, 1) * pi / 2) ** .75 if t < .42 else 1 - .32 * ((t - .42) / .58) ** 2.4); sh = D + 1.9 * (1 - min(t / .5, 1)) ** 2 + .5 * max(0, t - .7) ** 1.2; rk = (1 - min(t / .16, 1)) * 1.5; h = []
            for j in range(m + 1): u = j / m; h.append((w * min(1, u ** .5 * (1.02 - .05 * (1 - u))) if j else 0, y - rk * u ** 1.4 * 1.3 + (1.0 * (1 - u) if i == n else 0), -.9 + (sh + .9) * u ** 1.35))
            return h
        S_ = [sec(i) for i in range(n + 1)]; gone = lambda i, j, s: (s > 0 and i in (11, 12, 13) and j > 2 and j < 8 - abs(i - 12) * 2) or (s < 0 and i in (19, 20) and j > 4) or (s > 0 and i in (22, 23, 24) and j > 5)
        for s in (-1, 1):
            for i in range(n):
                for j in range(m):
                    if gone(i, j, s): continue
                    q = [V((s * p[0], p[1], p[2])) for p in (S_[i][j], S_[i + 1][j], S_[i + 1][j + 1], S_[i][j + 1])]; uv = [(p.y, p.z) for p in q]; q, uv = (q, uv) if s > 0 else (q[::-1], uv[::-1]); g.poly(q, RU, uv, None); I = [p * 1 - V((s * .08, 0, 0)) for p in q[::-1]]; g.poly(I, RU, uv[::-1])
            g.path([(s * h[m][0], h[m][1], h[m][2]) for h in S_ if not False][:19 if s < 0 else 22], .09, "c:rust", 5)
            for i in range(9, 26, 1):                   # ribs show where plates are gone
                if any(gone(i, j, s) or gone(max(i - 1, 0), j, s) for j in range(m)): g.path([(s * (p[0] - .10), p[1], p[2]) for p in S_[i][1:]], .07, "c:rust", 4)
            for y, c in ((2.35, "c:maroon"),): pass
        q = [V((-p[0], p[1], p[2])) for p in S_[n][::-1]] + [V(p) for p in S_[n][1:]]; g.poly(q[::-1], RU, [(p.x, p.z) for p in q[::-1]])
        dk = lambda t: D - .55 + 1.6 * (1 - min(t / .5, 1)) ** 2
        for i in range(1, n):                           # deck with holes, planks gone grey
            if i in (13, 14, 15, 21): continue
            a, b = S_[i][m], S_[i + 1][m]; za, zb = dk(i / n), dk((i + 1) / n); g.quad((-a[0] * .97, a[1], za), (a[0] * .97, a[1], za), (b[0] * .97, b[1], zb), (-b[0] * .97, b[1], zb), "planking:grey"); g.quad((-b[0] * .97, b[1], zb - .1), (b[0] * .97, b[1], zb - .1), (a[0] * .97, a[1], za - .1), (-a[0] * .97, a[1], za - .1), "c:darkwood")
        g.poly([(-1.6, -L / 2 - .4, dk(0) - .0), (1.6, -L / 2 - .4, dk(0)), (0, -L / 2 - 1.5, dk(0) + .1)][::-1], "c:rust") if False else None
        # wheelhouse near the stern
        z = D - .5
        with g.push(T(0, 6.6, z)):
            face_ = lambda w, h, o: face(g, w, 0, h, o, "rustplate"); wn = lambda xs, zz: [dict(x=x, z=zz, w=.7, h=.75, pane="c:black", bars=0, sill=False, depth=.12) for x in xs]
            for (M_, w), o in zip(sides(-1.9, -2.2, 1.9, 2.6).values(), (wn((.6, 1.45, 2.35, 3.2), 3.0) + wn((.9, 2.9), 1.0), wn((1, 2.2), 3.0) + door(3.7, .8, 1.8, "stable_door", None), wn((1.2, 2.6), 3.0), wn((2.6, 3.8), 3.0) + door(1.0, .8, 1.8, "stable_door", None))):
                with g.push(M_): face_(w, 4.2, o)
            g.box(-2.25, -2.6, 4.2, 2.25, 2.9, 4.36, "c:rust", .03); railing(g, [(-2.1, -2.5, 4.36), (2.1, -2.5, 4.36), (2.1, 1.0, 4.36)], .9, .7, "c:rust", .02); g.push(T(0, 1.4, 4.3) @ R(.12, "X")); g.lathe([(.62, 0), (.62, 1.9), (.7, 1.92), (.7, 2.05), (.55, 2.05), (.55, 1.2)], 14, "c:maroon", sharp=40); g.lathe([(.635, 1.05), (.635, 1.5)], 14, "c:cream"); g.m.pop(); g.tube((1.3, -1.0, 4.3), (1.5, -1.0, 7.4), .05, "c:rust", 5)
        with g.push(T(0, -3.6, z + .2)):                # mast with a fallen derrick
            g.tube((0, 0, -.6), (.25, .5, 8.6), .17, "c:rust", 8, .09); g.tube((0, .3, .9), (2.9, 5.4, .75), .10, "c:rust", 6); g.tube((.2, .4, 6.8), (-.9, .4, 6.8), .05, "c:rust", 5); g.tube((.23, .46, 8.0), (0, -7.6, 2.0), .02, "c:iron", 4, caps=False); g.tube((.23, .46, 8.0), (3.0, 4.6, .9), .02, "c:iron", 4, caps=False)
        g.box(-1.3, -7.4, z + .55, 1.3, -5.2, z + 1.2, "rustplate", .04); g.push(T(0, -9.0, z + 1.3) @ R(pi / 2, "Y")); g.lathe([(.0, -.9), (.45, -.9), (.45, -.8), (.22, -.75), (.22, .75), (.45, .8), (.45, .9), (0, .9)], 10, "c:rust", sharp=40); g.m.pop()
        railing(g, [(-1.0, -13.4, z + 2.1), (-2.7, -10.2, z + 1.35), (-3.3, -7.2, z + .8)], 1.0, 1.1, "c:rust", .025)
        g.path([(1.6, -12.4, 4.6), (1.95, -12.9, 3.6), (1.9, -13.1, 2.6)], .05, "c:rust", 5); g.push(T(1.95, -13.1, 2.1) @ R(.2, "Y")); g.tube((0, 0, -.5), (0, 0, .7), .06, "c:rust", 5); g.path([(0, -.6, -.1), (0, -.4, -.42), (0, 0, -.55), (0, .4, -.42), (0, .6, -.1)], .06, "c:rust", 5); g.m.pop()
    rr = g.rng; sand = "c:sandbank"
    for i in range(9): x = -12 + i * 3.0; g.blob((x, -2.6 + .8 * math.sin(i * 2.1), -.05), rr.uniform(2.2, 3.2), "drift", 2, .08, .15, i)
    for i in range(8): x = -11.5 + i * 3.2; g.blob((x, 3.0 + .7 * math.sin(i * 1.7), -.05), rr.uniform(2.2, 3.4), "drift", 2, .08, .16, i + 20)
    for x, y, a in ((-8.5, -5.0, .3), (4.2, -5.2, 1.4), (9.0, -4.4, 2.2)): g.push(T(x, y, .05) @ R(a) @ R(.08, "Y")); g.box(-1.3, -.5, -.03, 1.3, .5, .03, "rustplate"); g.m.pop()
kit.CUSTOM["drift"] = lambda: kit.material("drift", "stucco_c_s.jpg", lin("e6d2a6"), "stucco_n_s.jpg", rough=.98); TILE["drift"] = 3.0

@piece
def burn_bridge(g):
    n = 34; f = lambda x: .55 + .42 * (1 - (x / 4.5) ** 2)
    for i in range(n): x = -4.5 + 9 * (i + .5) / n; w = 9 / n / 2 - .012; a = math.atan2(-.84 * x / 20.25 * 1, 1); g.push(T(x, g.rng.uniform(-.03, .03), f(x)) @ R(-a, "Y")); g.box(-w, -1.05, -.05, w, 1.05, .02, "c:greywood" if i % 6 else "c:darkwood", 0); g.m.pop()
    for s in (-1, 1):
        g.path([(x, s * .85, f(x) - .16) for x in (-4.5 + 9 * i / 10 for i in range(11))], .11, "c:darkwood", 6); X = (-4.2, -2.1, 0, 2.1, 4.2)
        for x in X: g.box(x - .06, s * 1.0 - .06, f(x) - .45, x + .06, s * 1.0 + .06, f(x) + 1.02, "c:greywood", .012); g.tube((x, s * 1.02, f(x) + .1), (x, s * 1.42, f(x) - .22), .035, "c:greywood", 5) if abs(x) < 4 else None
        for h, q in ((.98, .055), (.52, .04)): g.path([(x, s * 1.0, f(x) + h) for x in (-4.4 + 8.8 * i / 10 for i in range(11))], q, "c:greywood", 6)
        for e in (-1, 1): g.box(min(e * 3.3, e * 4.7), s * 1.25 - .35, -2, max(e * 3.3, e * 4.7), s * 1.25 + .35, .42, "fieldstone:grey", .06, skip="d")
    for e in (-1, 1): g.box(min(e * 3.4, e * 4.6), -1.0, -2, max(e * 3.4, e * 4.6), 1.0, .5, "fieldstone:grey", .06, skip="d"); [tuft(g, e * g.rng.uniform(3.2, 4.9), g.rng.choice((-1.5, 1.5)), -.05, .4, "shrub", 5) for _ in range(4)]

@piece
def beacon(g):
    M = "fieldstone:grey"
    for i, (w, h0, h1) in enumerate(((1.45, -2, .35), (1.2, .35, .6))): g.box(-w, -w, h0, w, w, h1, "ashlar:grey", .05, skip="d")
    n = 12; k = 6; rr = lambda t, z: noise.noise(V((math.sin(t) * 1.6, math.cos(t) * 1.6, z * 1.3))) * .10
    g.lathe([(1.0 - .28 * j / k, .6 + 2.5 * j / k) for j in range(k + 1)], n + 6, M, rfun=lambda r, t, z: r + rr(t, z)); g.lathe([(.72, 3.05), (.98, 3.1), (.98, 3.28), (.6, 3.3), (0, 3.3)], 18, "ashlar:grey", sharp=40)
    for i in range(9): a = 2 * pi * i / 9; s, c = math.sin(a), -math.cos(a); g.path([(.28 * s, .28 * c, 3.3), (.42 * s, .42 * c, 3.7), (.66 * s, .66 * c, 4.25), (.74 * s, .74 * c, 4.75)], .028, "c:iron", 5)
    for z, r in ((3.72, .44), (4.22, .66), (4.70, .74)): g.path([(r * math.sin(2 * pi * i / 18), r * math.cos(2 * pi * i / 18), z) for i in range(19)], .03, "c:iron", 5, False)
    for i in range(11): a = g.rng.random() * 6.3; r = g.rng.uniform(0, .3); g.push(T(r * math.cos(a), r * math.sin(a), 3.85 + i * .07) @ R(a) @ R(1.2, "X")); g.tube((0, 0, -.45), (0, 0, .45), .06, "c:bark", 6); g.m.pop()
    g.quad((-.42, -.99, 1.5), (.42, -.99, 1.5), (.42, -.93, 2.05), (-.42, -.93, 2.05), "c:verdigris"); g.box(-.47, -.98, 1.45, .47, -.8, 2.1, "c:stone", .02)
    for i in range(4): g.box(-.3, -1.5 - .0, .62 + i * 0, .3, -1.2, .64, "c:stone") if False else None
    for _ in range(9): a = g.rng.random() * 6.3; tuft(g, 1.7 * math.cos(a), 1.7 * math.sin(a), 0, .35)

@piece(lod=True, ao=3)
def harbour_small(g):
    """Sea level is z = 0. Land at the back, basin open to the front between two arms."""
    M, A = "fieldstone:grey", "c:stone"; q = 1.9; B = -5
    def pier(x0, y0, x1, y1, skip="", par=""):
        for k, (M_, w) in sides(x0, y0, x1, y1).items():
            if k in skip: continue
            with g.push(M_): g.quad((0, 0, B), (w, 0, B), (w, 0, q), (0, 0, q), M); g.box(-.06, -.1, q - .28, w + .06, .55, q + .04, A, .03, skip="d")
            if k in par:
                with g.push(M_): g.box(0, 0, q, w, .7, q + 1.25, M, 0, skip="d"); g.box(-.06, -.06, q + 1.25, w + .06, .76, q + 1.42, A, .03)
        g.quad((x0, y0, q + .01), (x1, y0, q + .01), (x1, y1, q + .01), (x0, y1, q + .01), "cobble")
    pier(-25, 3, 25, 13); pier(-25, -13, -20.5, 3, "b", "l"); pier(-20.5, -13, -7, -8.6, "l", "f"); pier(20.6, -13, 25, 3, "b", "r"); pier(5.2, -13, 20.6, -8.6, "r", "f")
    # round end with a small light
    with g.push(T(-7, -10.8)): g.lathe([(2.2, B), (2.2, q)], 14, M); g.lathe([(2.3, q - .28), (2.3, q + .05), (0, q + .05)], 14, A, sharp=40); g.lathe([(.85, q), (.8, q + .5), (.55, q + .55), (.42, q + 3.6), (.6, q + 3.7), (.6, q + 3.85), (0, q + 3.85)], 12, "c:white", sharp=40); g.lathe([(.32, q + 3.85), (.32, q + 4.5)], 10, "glow"); g.lathe([(.45, q + 4.5), (.3, q + 4.75), (0, q + 4.95)], 10, "c:green", sharp=50)
    with g.push(T(5.2, -10.8)): g.lathe([(2.2, B), (2.2, q)], 14, M); g.lathe([(2.3, q - .28), (2.3, q + .05), (0, q + .05)], 14, A, sharp=40); g.lathe([(.85, q), (.8, q + .5), (.55, q + .55), (.42, q + 3.6), (.6, q + 3.7), (.6, q + 3.85), (0, q + 3.85)], 12, "c:white", sharp=40); g.lathe([(.32, q + 3.85), (.32, q + 4.5)], 10, "glow"); g.lathe([(.45, q + 4.5), (.3, q + 4.75), (0, q + 4.95)], 10, "c:red", sharp=50)
    # slip for the boats
    g.poly([(8, -5.5, -1.2), (14.5, -5.5, -1.2), (14.5, 3.0, q + .02), (8, 3.0, q + .02)], "cobble"); g.poly([(8, 3, q), (8, -5.5, -1.2), (8, -5.5, B), (8, 3, B)][::-1], M, [(3, q), (-5.5, -1.2), (-5.5, B), (3, B)][::-1]); g.poly([(14.5, 3, q), (14.5, -5.5, -1.2), (14.5, -5.5, B), (14.5, 3, B)], M, [(3, q), (-5.5, -1.2), (-5.5, B), (3, B)])
    # sheds and a harbour office
    with g.push(T(0, 0, q)):
        with g.push(T(-17.6, 8.9)): block(g, -4.6, -3, 4.6, 3, 0, 3.1, "harl:white", {"f": [dict(x=2.2, z=0, w=2.3, h=2.4, kind="door", pane="c:plank_blue", trim=A, depth=.2)] + win([5.2, 7.6], .9) , "l": win(3, 1.0), "b": win([2.5, 6.5], 1.0)}, gables="x", pitch=.9, found=0); zr = gable_roof(g, -4.6, -3, 4.6, 3, 3.1, .9, "greyslate", .22, 0, "c:lead", None, .1, ends=(0, 0), gutter="c:iron"); [skews(g, x, -3.05, 3.05, 3.1, .9, A, .36) for x in (-4.48, 4.48)]; stack(g, 4.2, 0, zr - 1.2, zr + .9, .8, .7)
        with g.push(T(-6.4, 9.4)): block(g, -3, -2.6, 3, 2.6, 0, 2.9, "upright:tarred", {"f": [dict(x=3, z=0, w=2.4, h=2.3, kind="door", pane="c:barn_door", trim="c:white", tw=.1, depth=.12)], "l": win(2.6, 1.0, trim="c:white"), "b": win(3, 1.1, trim="c:white")}, gables="y", pitch=.95, found=0); gable_roof(g, -3, -2.6, 3, 2.6, 2.9, .95, "greyslate", .25, .25, "c:lead", "c:white", .08, "y")
        with g.push(T(19.0, 9.0)): cottage(g, -4.4, 8.8, 6.0, 2.8, "harl:yellow", .95, "door_navy", 4.4, (1.6, 7.2), (2.2, 6.6), y0=-3.0, box=(1.6, 7.2)); [skews(g, x, -3.05, 3.05, 2.8, .95, A, .36) for x in (-4.28, 4.28)]; [stack(g, x, 0, 4.8, 6.6, .8, .75, "harl:white", 2) for x in (-4, 4)]
        # hand crane
        with g.push(T(-1.2, 4.6) @ R(.35)): g.lathe([(.75, 0), (.75, .3), (.4, .4), (.32, 2.4), (.2, 2.6), (0, 2.62)], 10, "c:green", sharp=40); g.tube((0, 0, 1.0), (0, -3.9, 4.6), .13, "c:green", 6); g.tube((0, .3, 2.7), (0, -3.8, 4.55), .05, "c:green", 5); g.tube((0, 0, 2.3), (0, .8, 2.9), .08, "c:green", 5); g.tube((0, -3.85, 4.5), (0, -3.85, 1.9), .025, "c:iron", 4); g.box(-.45, .35, .9, .45, .75, 1.7, "c:iron", .04); crate(g, 0, -3.85, 1.3, .9, .8, .6)
        for x, y, z in ((-12, 3.9, 0), (-11.2, 4.0, 0), (-10.4, 3.9, 0), (-11.6, 4.0, .38), (-10.8, 3.9, .38), (-12.2, 4.9, 0), (-11.3, 5.0, 0), (4.4, 4.2, 0), (5.2, 4.3, 0), (4.8, 4.3, .38), (17, -10.6, 0), (17.8, -10.4, 0)): creel(g, x, y, z, g.rng.uniform(-.2, .2))
        for x, y in ((1.6, 7.6), (2.3, 7.9), (2.0, 7.1), (-22.6, -9.0)): barrel(g, x, y)
        for x, y, f in ((3.3, 7.5, "c:zinc"), (4.2, 7.7, "c:orange"), (3.7, 8.4, None)): crate(g, x, y, a=g.rng.uniform(-.2, .2), fill=f)
        for x in (-16, -8, 0, 5.8, 17.5): g.push(T(x, 3.5)); g.lathe([(.17, 0), (.12, .1), (.11, .3), (.2, .36), (.2, .44), (0, .47)], 8, "c:iron"); g.m.pop()
        coil(g, -3.6, 3.9); coil(g, 14.9 + .6, 3.9); lamppost(g, -13.4, 3.7); lamppost(g, 6.6, 3.7); lamppost(g, 22.8, -7.5); bench(g, 9.6, 8.6, 0, 0, 1.7); net(g, (-23.6, 1.5, 2.2), (-23.6, -4.0, 2.2), 1.6); [g.tube((-23.6, y, 0), (-23.6, y, 2.35), .05, "c:greywood", 5) for y in (1.5, -4.0)]
        boat(g, 11.2, 5.2, .45, .1, 4.4, 1.55, "c:white", "c:blue", .14); boat(g, 7.0, 10.2, .4, pi / 2, 3.8, 1.35, "c:green", "c:white", 2.9 if False else -.1)
    for i in range(12): g.box(-16.9, 2.85, -1.6 + i * .3, -16.3, 2.93, -1.56 + i * .3, "c:iron") if not g.far else None
    boat(g, -14.5, .9, 0, -pi / 2 + .05, 5.2, 1.9, "c:blue", "c:white"); boat(g, -4.6, 1.0, 0, -pi / 2 - .1, 4.6, 1.7, "c:red", "c:cream"); boat(g, 3.2, -1.5, 0, -.5, 4.2, 1.5, "c:white", "c:navy")
    trawler(g, 16.6, -5.9, 0, pi / 2) if False else trawler(g, -13.6, -5.9, 0, -pi / 2)
def trawler(g, x, y, z, a, col="c:navy"):
    """Inshore fishing boat, 9 m."""
    with g.push(T(x, y, z) @ R(a)):
        n, m = (9, 5) if g.far else (16, 7); hull(g, 9.2, 3.2, 1.25, .6, col, "c:white", "c:red", "c:timber", n=n, m=m, inside=.35); block(g, -.95, .3, .95, 2.5, .5, 2.6, "c:white", {"f": [dict(x=x_, z=1.55, w=.5, h=.6, pane="c:glass", bars=0, sill=False, depth=.05) for x_ in (.36, .95, 1.54)], "l": [dict(x=1.1, z=1.55, w=1.1, h=.6, pane="c:glass", bars=0, sill=False, depth=.05)], "r": [dict(x=1.1, z=1.55, w=1.1, h=.6, pane="c:glass", bars=0, sill=False, depth=.05)], "b": door(.95, .7, 1.7, "plank_oak", None, z=.55)}, found=0); g.box(-1.1, .05, 2.6, 1.1, 2.75, 2.7, col, .03)
        g.tube((0, -1.2, .6), (0, -1.2, 5.2), .07, "c:timber", 6, .04); g.tube((0, -1.2, 1.7), (0, 1.9, 4.2), .045, "c:timber", 5); g.tube((0, -1.2, 5.1), (0, -4.7, 1.9), .012, "c:iron", 3, caps=False); g.tube((0, -1.2, 5.1), (0, 4.3, 1.5), .012, "c:iron", 3, caps=False); g.tube((0, 2.2, 2.7), (0, 2.2, 4.3), .03, "c:white", 4)
        crate(g, -.5, -2.2, .5, .8, .6, .4, .1, fill="c:zinc"); crate(g, .5, 3.4, .5, .8, .6, .4, .2, fill="c:net"); [g.blob((s * 1.55, y_, .75), .2, "c:orange", 1, 0, 1.3) for s in (-1, 1) for y_ in (-.6, 1.2, 2.8)]
