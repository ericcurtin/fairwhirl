# SPDX-License-Identifier: Apache-2.0
"""Parkland: pale stone, brick walls and clipped green."""
from country import *
from links import cottage, lantern

W_, ST = "ashlar:pale", "c:stone"
kit.CUSTOM["pool"] = lambda: kit.material("pool", None, lin("6fa9b4"), rough=.06)
kit.CUSTOM["glasshouse"] = lambda: kit.material("glasshouse", None, lin("a9cdd6"), rough=.08)

@piece(lod=True)
def clubhouse_manor(g):
    F = .9; sash = lambda xs, z, h, w=1.2, **k: win(xs, z, w, h, "sash", ST, tw=.17, **k)
    with g.push(T(0, 0, F)):
        # middle block with a giant portico
        n = [1.5, 3.9, 6.6, 9.4, 12.1, 14.5]; f = sash([1.5, 3.9, 12.1, 14.5], .55, 2.4) + sash([5.9, 10.1], .55, 2.4) + [dict(door(8, 1.7, 3.3, "door_glazed_dark", ST, tw=.3, depth=.45)[0], arch=1)] + sash([1.5, 3.9, 5.9, 8, 10.1, 12.1, 14.5], 4.7, 2.0) + sash([1.5, 3.9, 5.9, 8, 10.1, 12.1, 14.5], 8.1, 1.25)
        sd = sash([2.2, 4.9, 7.6, 10.3], 4.7, 2.0, bars=0) + sash([2.2, 4.9, 7.6, 10.3], 8.1, 1.25, bars=0); bk = [o for z, h in ((.55, 2.4), (4.7, 2.0), (8.1, 1.25)) for o in sash([1.7, 4.2, 6.7, 9.3, 11.8, 14.3], z, h)]
        block(g, -8, -5, 8, 7.5, 0, 10.2, W_, {"f": f, "l": sd, "r": sd, "b": bk}, None, corner=ST, base=W_); parapet(g, -8, -5, 8, 7.5, 10.2, .85); hip_roof(g, -7.4, -4.4, 7.4, 6.9, 10.35, .5, "greyslate", .2, flat=2.6, edge="c:lead")
        for z in (4.05,): g.box(-8.12, -5.12, z, 8.12, 7.62, z + .22, ST, .02)
        for x in (-5.6, 5.6): stack(g, x, 1.2, 11.0, 14.6, 1.0, 2.3, W_, 4)
        for x in (-4.4, -1.6, 1.6, 4.4): column(g, x, -8.0, 0, 8.6, .48, seg=18)
        for x in (-4.4, 4.4): g.box(x - .4, -5.2, 0, x + .4, -4.95, 8.6, ST, .03)
        g.box(-5.0, -8.6, 8.6, 5.0, -4.9, 9.35, ST, .03); g.box(-5.1, -8.7, 8.95, 5.1, -4.9, 9.1, ST, .02); pediment(g, -5.0, 5.0, -8.55, 9.5, 2.1, 3.6); plane(g, [(-5.3, -4.9, 9.62), (-5.3, -8.7, 9.62), (0, -8.7, 11.84), (0, -4.9, 11.84)], "c:lead", .1, "c:lead"); plane(g, [(5.3, -8.7, 9.62), (5.3, -4.9, 9.62), (0, -4.9, 11.84), (0, -8.7, 11.84)], "c:lead", .1, "c:lead")
        k = 10 if g.far else 26; c = [(.62 * math.cos(2 * pi * i / k), -8.58, 10.35 + .62 * math.sin(2 * pi * i / k)) for i in range(k)]; g.poly(c, "c:clock", [(.5 + .47 * p[0] / .62, .5 + .47 * (p[2] - 10.35) / .62) for p in c]); flagpole(g, 0, -1.0, 12.4, 5.2, "c:green", "c:cream", 1.9)
        for s in (-1, 1): lantern(g, s * 1.55, -5.0, 2.3)
        # wings and end pavilions
        for s in (-1, 1):
            x0, x1 = sorted((s * 8, s * 18.6)); X = [1.6, 4.05, 6.5, 8.95]; block(g, x0, -3.2, x1, 6, 0, 7.4, W_, {"f": sash(X, .55, 2.4) + sash(X, 4.5, 1.8), "b": sash(X, .55, 2.4) + sash(X, 4.5, 1.8)}, None, skip="lr", base=W_); g.box(x0, -3.3, 3.95, x1, 6.1, 4.13, ST, .02, skip="lr"); parapet(g, x0 + (.3 if s > 0 else 0), -3.2, x1 - (0 if s > 0 else .3), 6, 7.4, .8, sides_="fb", open_="f"); gable_roof(g, x0, -2.4, x1, 5.2, 7.5, .5, "greyslate", .1, 0, "c:lead", None, .1, ends=(0, 0)); stack(g, s * 13.3, 1.4, 8.3, 11.4, 2.2, .9, W_, 4)
            a, b = sorted((s * 18.4, s * 23)); block(g, a, -4.6, b, 7, 0, 8.0, W_, {"f": [dict(sash(2.3, .4, 2.9, 1.5)[0], arch=1, bars=0)] + sash(2.3, 4.7, 1.9, 1.3), "b": sash(2.3, .55, 2.4) + sash(2.3, 4.7, 1.9), "l" if s < 0 else "r": sash([2.4, 5.8, 9.2], .55, 2.4) + sash([2.4, 5.8, 9.2], 4.7, 1.9)}, None, corner=ST, base=W_)
            g.box(a - .3, -4.9, 7.8, b + .3, 7.3, 8.1, ST, .05); hip_roof(g, a, -4.6, b, 7, 8.25, .62, "greyslate", .35, edge="c:lead", under="c:white"); urn(g, a + .3 if s < 0 else b - .3, -4.4, 8.1, .3, "clipped") if False else None
        # wisteria on the left wing
        P_ = [V((-9.2 - t * 1.05, -3.34, .1 + 3.6 * min(1, t / 2.2) + .25 * math.sin(t * 2.2))) for t in range(9)]; g.path([(-8.9, -3.4, 0)] + P_[1:], .06, "c:darkwood", 5)
        for p in P_[1:]:
            for _ in range(3 if g.far else 9): q = p + V((g.rng.gauss(0, .5), -.12 - g.rng.random() * .2, g.rng.gauss(.1, .28))); g.card(q, (g.rng.uniform(-.4, .4), -1, .2), .85 * (1.5 if g.far else 1), "leaf:" + ("wisteria" if g.rng.random() < .55 else "vine"), 0 if g.rng.random() < .55 else g.rng.uniform(0, 6), q + V((0, 1, 0)))
    # terrace: gravel, steps, low walls with urns, roses and clipped yew
    Y = -12.6; g.quad((-23, Y, F), (23, Y, F), (23, -3, F), (-23, -3, F), "gravelled")
    for M, L in ((T(-23, Y), 46), (T(23, Y) @ R(pi / 2), 9), (T(-23, Y + 9) @ R(-pi / 2), 9)):
        with g.push(M): g.quad((0, 0, -2), (L, 0, -2), (L, 0, F), (0, 0, F), W_); g.box(-.05, -.06, F - .14, L + .05, .3, F + .03, ST, .02)
    for a, b in ((-23, -3.1), (3.1, 23)):
        with g.push(T(a, Y)): turned(g, b - a, F, .82) if not g.far else g.box(0, .04, F, b - a, .24, F + .8, ST, 0, skip="d"); g.box(-.03, -.03, F + .8, b - a + .03, .33, F + .93, ST, .02)
    for i in range(6): g.box(-2.9, Y - 2.1 + i * .36, -1.2, 2.9, Y + .1, F * (i + 1) / 6, ST, .015, skip="bd")
    for s in (-1, 1): g.box(s * 3.2 - .32, Y - 2.2, -1.5, s * 3.2 + .32, Y + .4, F * .55 + .25, W_, 0, skip="d"); g.box(s * 3.2 - .38, Y - 2.26, F * .55 + .25, s * 3.2 + .38, Y + .4, F * .55 + .38, ST, .02); g.box(s * 3.2 - .36, Y - .1, F - .2, s * 3.2 + .36, Y + .55, F + 1.05, ST, .03); urn(g, s * 3.2, Y + .22, F + 1.05, .36); urn(g, s * 3.2, Y - 1.9, F * .55 + .38, .3)
    for s in (-1, 1):
        for x in (6.2, 10.6, 15.0, 19.4): hedge(g, s * x - 1.6, -10.9, s * x + 1.6, -10.6, .42, F); hedge(g, s * x - 1.6, -8.6, s * x + 1.6, -8.3, .42, F); hedge(g, s * x - 1.6, -10.6, s * x - 1.3, -8.6, .42, F); hedge(g, s * x + 1.3, -10.6, s * x + 1.6, -8.6, .42, F); g.quad((s * x - 1.3, -10.6, F + .3), (s * x + 1.3, -10.6, F + .3), (s * x + 1.3, -8.6, F + .3), (s * x - 1.3, -8.6, F + .3), "c:soil"); [g.blob((s * x + u, v, F + .42), .52, "c:bed_rose" if x in (6.2, 15.0) else "c:bed_mixed", 1, .25, .6, u + v + x) for u in (-.75, 0, .75) for v in (-10.05, -9.15)]
        for x in (8.4, 12.8, 17.2, 21.6): cone(g, s * x, -9.6, F)
        bench(g, s * 6.6, -5.75, F, 0, 1.8, "c:white"); bench(g, s * 13.3, -3.85, F, 0, 1.8, "c:white"); lamppost(g, s * 22.3, Y + .9, F)
TILE["gravelled"] = 3.0; kit.CUSTOM["gravelled"] = lambda: kit.material("gravelled", "stucco_c_s.jpg", lin("d9cbaa"), "stucco_n_s.jpg", rough=.98, nstr=1.6)

@piece
def temple(g):
    for i, r in enumerate((4.5, 4.15, 3.8)): g.lathe([(r, -2 if i == 0 else i * .17), (r, (i + 1) * .17), (r - .4, (i + 1) * .17)], 32, ST, sharp=30)
    z = .51; g.lathe([(0, z + .001), (3.6, z + .001)][::-1], 32, "c:ashlar"); H = 4.3; n = 8
    for i in range(n): a = 2 * pi * (i + .5) / n; column(g, 3.15 * math.sin(a), -3.15 * math.cos(a), z, z + H, .30)
    z1 = z + H; g.lathe([(2.85, z1 + .5), (2.85, z1)], 32, ST); g.lathe([(2.85, z1), (3.5, z1)], 32, ST); g.lathe([(3.5, z1), (3.5, z1 + .28), (3.56, z1 + .3), (3.56, z1 + .55), (3.95, z1 + .72), (3.95, z1 + .86), (3.4, z1 + .95), (3.4, z1 + 1.25), (3.2, z1 + 1.27)], 32, ST, sharp=30)
    for i in range(32): a = 2 * pi * i / 32; g.push(R(a) @ T(0, -3.66)); g.box(-.10, -.16, z1 + .56, .10, .1, z1 + .70, ST, 0, skip="bt"); g.m.pop()
    D = [(3.2 * math.cos(a), z1 + 1.27 + 2.35 * math.sin(a)) for a in (pi / 2 * i / 9 * .985 for i in range(10))]; g.lathe(D, 32, "c:verdigris", sharp=60); g.lathe([(r * .94, z_ - .15) for r, z_ in D[::-1]], 24, "c:cream")
    for i in range(16): a = 2 * pi * i / 16; g.path([(r * 1.004 * math.sin(a), -r * 1.004 * math.cos(a), z_) for r, z_ in D[:-1]], .035, "c:verdigris", 4, False)
    zt = D[-1][1]; g.lathe([(.35, zt - .05), (.35, zt + .15), (.2, zt + .22), (.12, zt + .5), (.26, zt + .75), (.18, zt + .95), (0, zt + 1.05)], 14, "c:brass", sharp=60)
    # urn on a drum in the middle
    g.lathe([(.7, z), (.7, z + .15), (.55, z + .22), (.52, z + .95), (.68, z + 1.05), (.68, z + 1.15), (0, z + 1.15)], 18, ST, sharp=40); g.lathe([(.28, z + 1.15), (.12, z + 1.28), (.14, z + 1.4), (.42, z + 1.75), (.46, z + 2.05), (.3, z + 2.2), (.36, z + 2.28), (.2, z + 2.42), (.07, z + 2.6), (0, z + 2.65)], 16, "c:white", sharp=70)
    for i in range(3): g.push(R(2 * pi * (i + .5) / 4 + pi / 4)); g.box(-.8, 2.35, z, .8, 2.75, z + .42, ST, .02); g.m.pop()

@piece
def stone_bridge(g):
    """z = 0 is the water. Three arches, the middle one highest."""
    M = "ashlar:pale"; L = 11.0; W = 2.3; dk = lambda x: 1.35 + 1.25 * (1 - (abs(x) / L) ** 1.7); A = [(-6.7, 2.05, 1.30), (0, 2.6, 1.95), (6.7, 2.05, 1.30)]     # centre, half span, rise
    def under(x):
        for c, r, h in A:
            if abs(x - c) < r - 1e-6: return .1 + h * math.sqrt(1 - ((x - c) / r) ** 2)
        return -2.5
    X = sorted({round(c + r * math.cos(pi * i / 12), 4) for c, r, _ in A for i in range(13)} | {-L, L, -10, -9.4, 9.4, 10} | {-4.3, 4.3, -3.4, 3.4})
    for a, b in zip(X, X[1:]):
        m = (a + b) / 2; o = under(m) > -2; za, zb = (max(under(a), .1), max(under(b), .1)) if o else (-2.5, -2.5)
        for s in (-1, 1): q = [(a, s * W, za), (b, s * W, zb), (b, s * W, dk(b)), (a, s * W, dk(a))]; q = q if s < 0 else q[::-1]; g.poly(q, M, [(p[0] * -s, p[2]) for p in q])
        g.quad((a, -W, dk(a)), (b, -W, dk(b)), (b, W, dk(b)), (a, W, dk(a)), "gravelled")
        if o: g.quad((b, -W, zb), (a, -W, za), (a, W, za), (b, W, zb), M)
    for c, r, h in A:                                   # sides of the arch below the spring, ring stones, keystones
        for s in (-1, 1): e = c + s * r; q = [(e, -W, -2.5), (e, W, -2.5), (e, W, .1), (e, -W, .1)]; g.poly(q if s < 0 else q[::-1], M)
        k = 13
        for i in range(k):
            t0, t1 = pi * i / k + .012, pi * (i + 1) / k - .012; f = lambda t, o, y: (c + (r + o) * math.cos(t), y, .1 + (h + o) * math.sin(t)); o = .36 if i != k // 2 else .52
            for s in (-1, 1): y = s * (W + (.05 if i != k // 2 else .1)); q = [f(t0, 0, y), f(t0, o, y), f(t1, o, y), f(t1, 0, y)]; g.poly(q if s < 0 else q[::-1], ST); q = [f(t0, o, y), f(t0, o, s * W), f(t1, o, s * W), f(t1, o, y)]; g.poly(q if s < 0 else q[::-1], ST)
    for x in (-3.85, 3.85):
        for s in (-1, 1): p = [(-.8, 0), (-.8, .55), (0, 1.5), (.8, .55), (.8, 0)]; q = [V((x + a, s * (W + b), 0)) for a, b in p]; [g.poly(([q[i], q[i + 1], q[i + 1] + V((0, 0, 1.2)), q[i] + V((0, 0, 1.2))])[::s], M) for i in range(4)] if False else [g.quad(*[(c + V((0, 0, z_))) for c, z_ in (((q[i], -2.5), (q[i + 1], -2.5), (q[i + 1], .75), (q[i], .75)) if s > 0 else ((q[i + 1], -2.5), (q[i], -2.5), (q[i], .75), (q[i + 1], .75)))][::-1], M) for i in range(4)]; t = V((x, s * W, 1.55)); [g.poly([q[i] + V((0, 0, .75)), q[i + 1] + V((0, 0, .75)), t][::1 if s < 0 else -1] if s < 0 else [q[i + 1] + V((0, 0, .75)), q[i] + V((0, 0, .75)), t], ST) for i in range(4)]
    n = 16
    for s in (-1, 1):                                   # string course, balusters, coping that follow the hump
        for i in range(n):
            a, b = -L + 2 * L * i / n, -L + 2 * L * (i + 1) / n; t = math.atan2(dk(b) - dk(a), b - a); w = (b - a) / math.cos(t)
            with g.push(T(a, s * (W - .14), dk(a)) @ R(-t, "Y")): g.box(0, -.24, -.12, w, .24, .12, ST, 0, skip="lr"); g.box(0, -.2, .82, w, .2, .97, ST, 0, skip="lr"); [g.push(T(w * (j + .5) / 4, 0, .12)) and (g.lathe([(.06, 0), (.10, .18), (.045, .45), (.07, .70)], 6, ST, sharp=95), g.m.pop()) for j in range(4)]
            if i % 4 == 0: g.box(a - .24, s * (W - .14) - .24, dk(a) - .1, a + .24, s * (W - .14) + .24, dk(a) + 1.12, ST, .02); g.box(a - .3, s * (W - .14) - .3, dk(a) + 1.12, a + .3, s * (W - .14) + .3, dk(a) + 1.24, ST, .02)
        for e in (-L, L): g.box(e - .35, s * (W + .1) - .35, -2, e + .35, s * (W + .1) + .35, dk(L) + 1.25, M, 0, skip="d"); g.box(e - .42, s * (W + .1) - .42, dk(L) + 1.25, e + .42, s * (W + .1) + .42, dk(L) + 1.4, ST, .03); g.push(T(e, s * (W + .1), dk(L) + 1.4)); g.lathe([(.16, 0), (.12, .08), (.27, .3), (.18, .5), (0, .56)], 10, ST, sharp=70); g.m.pop()
    for e in (-1, 1): g.quad(*[(e * L, y, z) for y, z in (((-W, -2.5), (W, -2.5), (W, dk(L)), (-W, dk(L))) if e > 0 else ((W, -2.5), (-W, -2.5), (-W, dk(L)), (W, dk(L))))], M)

@piece(ao=2.0)
def walled_garden(g):
    M = "redbrick"; H = 2.9
    def wall_(x0, y0, x1, y1, h=H, gap=None):
        a, b = V((x0, y0, 0)), V((x1, y1, 0)); L = (b - a).length
        with g.push(Matrix.Translation(a) @ R(math.atan2(b.y - a.y, b.x - a.x))):
            for p, q in ((0, L),) if not gap else ((0, gap[0]), (gap[1], L)): g.box(p, -.2, -2, q, .2, h, M, 0, skip="d"); g.box(p - .04, -.27, h, q + .04, .27, h + .14, ST, .02)
            for i in range(round(L / 5) + 1): x = min(max(L * i / round(L / 5), .3), L - .3); (g.box(x - .3, -.32, -2, x + .3, .32, h + .12, M, 0, skip="d"), g.box(x - .36, -.38, h + .12, x + .36, .38, h + .26, ST, .02)) if not gap or not gap[0] - .2 < x < gap[1] + .2 else None
    wall_(-15, -11, 15, -11, gap=(13.4, 16.6)); wall_(15, -11, 15, 11); wall_(-15, 11, -15, -11); wall_(15, 11, -15, 11, 4.2)
    # gate piers with an iron arch and open gates
    for s in (-1, 1):
        g.box(s * 1.85 - .4, -11.4, -2, s * 1.85 + .4, -10.6, 3.5, M, 0, skip="d"); g.box(s * 1.85 - .5, -11.5, 3.5, s * 1.85 + .5, -10.5, 3.68, ST, .03); g.push(T(s * 1.85, -11, 3.68)); g.lathe([(.2, 0), (.14, .1), (.34, .4), (.24, .66), (0, .74)], 12, ST, sharp=70); g.m.pop()
        with g.push(T(s * 1.42, -11.0) @ R(s * 1.15)): [g.box(min(0, -s * (i * .17 + .02)) - .0, -.015, .12, max(0, -s * (i * .17 - .0)) if False else min(0, -s * (i * .17 + .02)) + .025, .015, 1.75 + .5 * (i / 8) ** 2 * 0 + .25 * math.sin(i / 8 * pi), "c:green") for i in range(9)]; [g.box(min(0, -s * 1.38), -.02, z, max(0, -s * 1.38), .02, z + .05, "c:green") for z in (.14, .9, 1.6)]
    g.path([(1.45 * math.cos(pi * i / 10), -11, 3.0 + 1.0 * math.sin(pi * i / 10)) for i in range(11)], .03, "c:green", 5); g.path([(1.45 * math.cos(pi * i / 10), -11, 3.25 + 1.05 * math.sin(pi * i / 10)) for i in range(11)], .02, "c:green", 5)
    g.quad((-14.8, -10.8, .02), (14.8, -10.8, .02), (14.8, 10.8, .02), (-14.8, 10.8, .02), "lawn"); g.quad((-1.1, -11.4, .04), (1.1, -11.4, .04), (1.1, 7.2, .04), (-1.1, 7.2, .04), "gravelled"); g.quad((-14, -1.6, .04), (14, -1.6, .04), (14, .4, .04), (-14, .4, .04), "gravelled")
    # glasshouse on the warm wall
    x0, x1, y0, y1 = -7.5, 7.5, 7.0, 10.8; gl, w = "glasshouse", "c:white"; h0 = 1.9; h1 = 3.9; g.box(x0, y0 - .1, -1, x1, y0 + .12, .7, M, 0, skip="d"); [g.box(x, y0, -1, x + .2, y1, .7, M, 0, skip="d") for x in (x0, x1 - .2)]
    g.quad((x0, y0, .7), (x1, y0, .7), (x1, y0, h0), (x0, y0, h0), gl); g.quad((x0, y0, h0), (x1, y0, h0), (x1, y1, h1), (x0, y1, h1), gl)
    for x, s in ((x0, -1), (x1, 1)): q = [(x, y0, .7), (x, y1, .7), (x, y1, h1), (x, y0, h0)]; g.poly(q if s > 0 else q[::-1], gl)
    n = 20
    for i in range(n + 1): x = x0 + (x1 - x0) * i / n; b = .035 if i % 5 else .06; g.box(x - b, y0 - .035, .7, x + b, y0 + .02, h0, w, 0, skip="btd"); d = V((0, y1 - y0, h1 - h0)); t = math.atan2(d.z, d.y); g.push(T(x, y0, h0) @ R(t, "X")); g.box(-b, 0, 0, b, d.length, .05, w, 0, skip="dfb"); g.m.pop()
    for z in (.7, 1.3, h0): g.box(x0 - .03, y0 - .05, z - .04, x1 + .03, y0 + .02, z + .05, w, 0, skip="b")
    g.box(x0 - .05, y1 - .1, h1 - .02, x1 + .05, y1 + .1, h1 + .14, w); [g.box(-.6, y0 - .1, z0, .6, y0 - .02, z1_, w) for z0, z1_ in ((2.02, 2.1),)]; g.box(-.62, y0 - .12, .0, .62, y0 - .03, 2.05, w); g.quad((-.5, y0 - .125, .15), (.5, y0 - .125, .15), (.5, y0 - .125, 1.98), (-.5, y0 - .125, 1.98), "c:door_glazed")
    # beds with box edges, round pool and sundial
    for sx in (-1, 1):
        for y0_, y1_, k in ((-9.6, -2.8, "bed_mixed"), (1.6, 5.4, "bed_rose")):
            for j, (a, b) in enumerate(((2.2, 7.0), (8.2, 13.2))):
                xa, xb = sorted((sx * a, sx * b)); [hedge(g, *q, .38) for q in ((xa, y0_, xb, y0_ + .3), (xa, y1_ - .3, xb, y1_), (xa, y0_ + .3, xa + .3, y1_ - .3), (xb - .3, y0_ + .3, xb, y1_ - .3))]; g.quad((xa + .3, y0_ + .3, .14), (xb - .3, y0_ + .3, .14), (xb - .3, y1_ - .3, .14), (xa + .3, y1_ - .3, .14), "c:soil"); nx, ny = 4, max(2, round((y1_ - y0_) / 1.3))
                for i in range(nx):
                    for l in range(ny): g.blob((xa + .8 + (xb - xa - 1.6) * i / (nx - 1), y0_ + .8 + (y1_ - y0_ - 1.6) * l / (ny - 1), .32), g.rng.uniform(.46, .66), "c:" + ("autumn" if False else k if j == 0 else ("bed_rose" if k == "bed_mixed" else "bed_mixed")) if (i + l) % 3 else "c:ivy", 1, .28, .8, i * 3 + l + a)
        for y in (-1.9, .7): cone(g, sx * 1.6, y, 0, .5, 1.7)
        bench(g, sx * 13.6, -.6, 0, -sx * pi / 2 + (pi if sx > 0 else pi) * 0, 1.7, "c:white")
    g.lathe([(.5, 0), (.5, .12), (.3, .2), (.2, .35), (.18, .85), (.34, .95), (.34, 1.02), (0, 1.02)], 14, ST, sharp=40); g.lathe([(.3, 1.02), (.3, 1.05), (0, 1.05)], 14, "c:verdigris"); g.poly([(0, -.2, 1.05), (.012, .2, 1.05), (0, .2, 1.35)], "c:verdigris"); g.poly([(0, .2, 1.35), (.012, .2, 1.05), (0, -.2, 1.05)], "c:verdigris")
    for x, s, y in [(-14.72, 1, y) for y in (-8, -4.5, 3.4, 7)] + [(14.72, -1, y) for y in (-8, -4.5, 3.4, 7)]:          # trained fruit trees on the walls
        g.tube((x, y, 0), (x, y, 2.4), .05, "c:bark", 5); [g.tube((x, y - 1.3, z), (x, y + 1.3, z), .025, "c:bark", 4) for z in (.8, 1.4, 2.0)]
        for z in (.85, 1.45, 2.05):
            for k in range(5): p = V((x + s * .08, y - 1.2 + k * .6, z)); g.card(p, (s, 0, .2), .62, "leaf:lemon" if k % 2 else "leaf:vine", g.rng.uniform(0, 6), p - V((s, 0, 0)))
    for i in range(16): p = V((g.rng.uniform(-14, 14), 10.72, g.rng.uniform(.6, 3.4))); (abs(p.x) > 8) and [g.card(p + V((g.rng.gauss(0, .4), 0, g.rng.gauss(0, .3))), (0, -1, .2), .8, "leaf:white", g.rng.uniform(0, 6), p + V((0, 1, 0))) for _ in range(4)]

@piece
def boathouse(g):
    """Stands in the water at the bank: z = 0 is the water, the back is on land."""
    x0, x1, y0, y1 = -4.6, 4.6, -4.0, 4.0; F = .7; h = 3.6; M = "clapboard:green"; w = x1 - x0
    f = [dict(x=2.5, z=F - .55, w=3.0, h=2.85, kind="open", arch=.35, trim="c:white", depth=.18), dict(x=6.7, z=F - .55, w=3.0, h=2.85, kind="open", arch=.35, trim="c:white", depth=.18)]
    for k, (M_, L) in sides(x0, y0, x1, y1).items():
        with g.push(M_): face(g, L, .1, h, f if k == "f" else win([2, 4, 6], 1.55, .9, 1.2, trim="c:white") if k in "lr" else door(4.6, 1.1, 2.1, "door_green", "c:white", z=F + .2) + win([1.8, 7.4], 1.5, trim="c:white"), M)
        with g.push(M_):
            if k in "fb": gable(g, L, h, L / 2 * .85, "shakes:brown", [dict(x=L / 2, z=h + .7, w=1.5, h=1.7, kind="french", pane="c:door_glazed", trim="c:white", tw=.12, depth=.12), win(L / 2, h + 1.2, .9, 1.2, trim="c:white")[0]][k == "b"])
            if k != "f": g.quad((0, -.06, -2.5), (L, -.06, -2.5), (L, -.06, .35), (0, -.06, .35), "fieldstone:grey"); g.quad((0, -.06, .35), (L, -.06, .35), (L, 0, .38), (0, 0, .38), "c:stone")
    g.push(T(x0, y0)); [g.box(x, -.12, -2.5, x + .32, .2, .2, "fieldstone:grey", 0) for x in (0, 4.44, 8.88)]; g.m.pop()
    gable_roof(g, x0, y0, x1, y1, h, .85, "greyslate", .45, .75, "c:lead", "c:white", .12, "y"); [g.box(s * 4.6 - .06, y0 - .7, 2.55, s * 4.6 + .06, y0, 2.67, "c:white") for s in (-1, 1)]
    # balcony over the boat doors, king post in the gable
    g.box(-2.6, y0 - 1.3, h + .5, 2.6, y0, h + .62, "c:timber", .01); [g.push(T(s * 2.3, y0)) and (g.tube((0, -1.1, h + .5), (0, 0, h - .6), .06, "c:white", 4), g.m.pop()) for s in (-1, 1)]
    for p, q in (((-2.55, y0), (-2.55, y0 - 1.25)), ((-2.55, y0 - 1.25), (2.55, y0 - 1.25)), ((2.55, y0 - 1.25), (2.55, y0))): railing(g, [(*p, h + .62), (*q, h + .62)], .9, .28, "c:white", .025)
    # inside: dark water room with two boats
    g.quad((x0 + .1, y0 + .3, F), (x0 + .1, y0 + .3, F), (x0 + .1, y1, F), (x0 + .1, y1, F), "c:greywood") if False else None; g.quad((x0, y1 - .6, 0), (x1, y1 - .6, 0), (x1, y1 - .6, h), (x0, y1 - .6, h), "c:darkwood"); g.box(-.35, y0 + .1, .2, .35, y1 - .6, F, "c:greywood"); [g.quad(*([(s * 4.5, y0 + .2, 0), (s * 4.5, y1 - .6, 0), (s * 4.5, y1 - .6, h), (s * 4.5, y0 + .2, h)][::-s]), "c:darkwood") for s in (-1, 1)]; g.quad((x0, y1 - .6, h - .05), (x1, y1 - .6, h - .05), (x1, y0 + .2, h - .05), (x0, y0 + .2, h - .05), "c:darkwood")
    boat(g, -2.3, -3.6, .02, 0, 4.6, 1.5, "c:white", "c:green"); boat(g, 2.35, -2.8, .02, .02, 4.4, 1.45, "c:maroon", "c:cream")
    # landing stage along the right side and in front
    def deck(a, b, c, d):
        n = round((d - b) / .24); [g.box(a, b + (d - b) * i / n + .012, F - .06, c, b + (d - b) * (i + 1) / n - .012, F, "c:greywood", 0, skip="d") for i in range(n)]; [g.tube((x, y, -2.5), (x, y, F + (.55 if y == b + .2 else 0)), .10, "c:darkwood", 6) for x in (a + .12, c - .12) for y in (b + .2, (b + d) / 2, d - .2)]; [g.box(x - .06, b, F - .22, x + .06, d, F - .06, "c:darkwood") for x in (a + .25, c - .25)]
    deck(4.75, -6.2, 6.3, 4.0); deck(-6.3, -4.0, -4.75, 4.0); boat(g, 7.2, -4.4, 0, .06, 4.0, 1.35, "c:navy", "c:white") if False else None; bench(g, 5.55, .6, F, pi / 2, 1.4); barrel(g, -5.4, 2.9, F); [g.tube((5.0, -1.2 + i * .12, F), (4.7, -1.2 + i * .12, F + 2.3), .025, "c:timber", 5) for i in range(4)]; planter(g, -5.5, -3.0, F, 1.1); lantern(g, 4.9 - .3, y0 - .02, 2.6)

@piece(ao=1.2, damp=.5)
def fountain(g):
    n = 40; g.lathe([(4.0, -2), (4.0, .18), (3.85, .2)], 8, ST, sharp=10); g.lathe([(3.55, .18), (3.55, .3), (3.4, .36), (3.4, .62), (3.62, .7), (3.62, .84), (3.3, .84)], n, ST, sharp=40); g.lathe([(3.85, .2), (3.55, .2)], 8 * 5, ST); g.lathe([(3.3, .84), (3.22, .8), (3.22, .5)], n, ST, sharp=40); g.lathe([(3.24, .62), (.4, .62)], n, "pool")
    g.lathe([(.85, .3), (.85, .75), (.6, .85), (.42, 1.0), (.36, 1.5), (.5, 1.62), (.8, 1.75), (1.45, 2.0), (1.62, 2.16), (1.62, 2.26), (1.5, 2.26), (1.4, 2.16)], 28, ST, sharp=50); g.lathe([(1.46, 2.18), (.2, 2.18)], 28, "pool")
    g.lathe([(.32, 2.1), (.2, 2.3), (.17, 2.75), (.28, 2.85), (.62, 3.02), (.78, 3.16), (.78, 3.24), (.68, 3.24)], 22, ST, sharp=50); g.lathe([(.7, 3.17), (0, 3.17)], 22, "pool"); g.lathe([(.12, 3.1), (.16, 3.35), (.09, 3.5), (.14, 3.62), (.05, 3.75)], 12, "c:brass", sharp=60)
    for i in range(8): a = 2 * pi * i / 8; g.push(R(a) @ T(0, -.62, 1.02)); g.blob((0, 0, 0), .16, ST, 1, .1, 1.2, i); g.m.pop()
    for i in range(8):                                  # pots on the kerb
        if i % 2: a = 2 * pi * i / 8; pots(g, 3.72 * math.sin(a), -3.72 * math.cos(a), .2, .16, "bed_mixed")
    def sheet(r0, z0, r1, z1, seg=30):
        f = Geo(1); P_ = [(r0 + (r1 - r0) * t ** .7, z0 + (z1 - z0) * t ** 1.9) for t in (i / 6 for i in range(7))]
        for i in range(6):
            for j in range(seg):
                a, b = 2 * pi * j / seg, 2 * pi * (j + 1) / seg; q = lambda k, t: V((P_[k][0] * math.sin(t), -P_[k][0] * math.cos(t), P_[k][1])); nn = [V((math.sin(t), -math.cos(t), .2)).normalized() for t in (a, b, b, a)]; f.poly([q(i + 1, a), q(i + 1, b), q(i, b), q(i, a)], "water", [(.2 + .6 * j / seg, 1 - (i + 1) / 6), (.2 + .6 * (j + 1) / seg, 1 - (i + 1) / 6), (.2 + .6 * (j + 1) / seg, 1 - i / 6), (.2 + .6 * j / seg, 1 - i / 6)], nn)
        return f.p
    w = Geo(2); w.p = sheet(1.6, 2.27, 1.95, .63) + sheet(.77, 3.25, 1.0, 2.19, 20) + sheet(.02, 4.75, .5, 3.2, 14)
    for i in range(8):                                  # jets from the kerb to the bowl
        a = 2 * pi * (i + .5) / 8; P_ = [V(((3.0 - 1.9 * t) * math.sin(a), -(3.0 - 1.9 * t) * math.cos(a), .66 + 6.4 * t * (1 - t) + .9 * t)) for t in (k / 8 for k in range(9))]; w.path(P_, .03, "water", 5, False)
    return [moving("fall", w, (0, 0, 0))]

@piece
def gatehouse(g):
    M = W_
    for s in (-1, 1):                                   # two small lodges
        a, b = sorted((s * 3.2, s * 8)); block(g, a, -3.2, b, 3.2, 0, 3.7, M, {"f": [dict(win(2.4, .8, 1.15, 1.9, "sash", ST, tw=.16)[0])], "b": win(2.4, .8, 1.1, 1.8), "l" if s < 0 else "r": win([1.7, 4.7], .8, 1.1, 1.8), "r" if s < 0 else "l": door(3.2, 1.0, 2.2, "door_green", ST)}, None, corner=ST, base=M)
        g.box(a - .25, -3.45, 3.55, b + .25, 3.45, 3.82, ST, .04); hip_roof(g, a, -3.2, b, 3.2, 3.9, .7, "greyslate", .28, edge="c:lead"); stack(g, s * 5.6, .9, 4.6, 7.4, .9, .7, M, 2); planter(g, s * 5.6, -3.45, .02, 1.5, "bed_mixed", "c:stone", .3, .4) if False else hedge(g, s * 5.6 - 1.9, -4.0, s * 5.6 + 1.9, -3.55, .7)
    # carriage arch between them
    o = dict(x=3.2, z=0, w=3.6, h=4.6, kind="open", arch=1, trim=ST, tw=.32, depth=2.2, key=1, seg=16)
    with g.push(T(-3.2, -1.1)): face(g, 6.4, 0, 6.0, [o], M)
    with g.push(T(3.2, 1.1) @ R(pi)): face(g, 6.4, 0, 6.0, [dict(o, depth=0.0)], M)
    for s in (-1, 1):
        q = [(s * 3.2, -1.1, 0), (s * 3.2, 1.1, 0), (s * 3.2, 1.1, 6), (s * 3.2, -1.1, 6)]; g.poly(q[::s], M, [(p[1] * s, p[2]) for p in q[::s]]); g.box(s * 2.55 - .22 if s > 0 else -2.77, -1.32, 0, s * 2.55 + .22, -1.1, 5.4, ST, .02, skip="b"); g.box(s * 2.55 - .22, 1.1, 0, s * 2.55 + .22, 1.32, 5.4, ST, .02, skip="f")
        g.quad((s * 3.2 - .02, -1.14, -2), (s * 3.2 + .02, -1.14, -2), (s * 3.2, -1.14, .1), (s * 3.2, -1.14, .1), M) if False else None; x0, x1 = sorted((s * 1.8, s * 3.2)); g.box(x0, -1.15, -2, x1, 1.15, .15, ST, .02, skip="d")
    g.box(-3.5, -1.45, 5.4, 3.5, 1.45, 5.7, ST, .04); g.box(-3.3, -1.25, 5.7, 3.3, 1.25, 6.3, M, 0, skip="d"); pediment(g, -3.0, 3.0, -1.2, 6.35, 1.25, 2.4, out=.25); q = [(3.0, 1.2, 6.35), (-3.0, 1.2, 6.35), (0, 1.2, 7.6)]; g.poly(q, M, [(p[0], p[2]) for p in q])
    k = 20; c = [(.36 * math.cos(2 * pi * i / k), -1.23, 6.8 + .36 * math.sin(2 * pi * i / k)) for i in range(k)]; g.poly(c, "c:clock", [(.5 + .47 * p[0] / .36, .5 + .47 * (p[2] - 6.8) / .36) for p in c]); [urn(g, s * 3.25, 0, 6.3, .3, "clipped") for s in (-1, 1)]; g.quad((-1.8, -4.5, .03), (1.8, -4.5, .03), (1.8, 4.5, .03), (-1.8, 4.5, .03), "gravelled")
    for s in (-1, 1):                                   # iron gates, half open
        with g.push(T(s * 1.72, .2) @ R(s * .95)):
            for i in range(10): x = -s * (.06 + i * .175); g.box(x - .015, -.015, .1, x + .015, .015, 2.1 + .5 * math.sin(i / 9 * pi / 2), "c:iron")
            for z in (.12, .9, 1.95): g.box(min(0, -s * 1.7), -.022, z, max(0, -s * 1.7), .022, z + .05, "c:iron")
        lantern(g, s * 2.55, -1.32, 2.5)

@piece(lod=True)
def chapel_spire(g):
    M = "fieldstone:warm"; go = dict(arch=1, gothic=1, bars=0); lead = lambda xs, z, w, h: [dict(o, **go) for o in win(xs, z, w, h, "leaded", ST, tw=.16, depth=.3)]
    x0, x1 = -4.6, 9.4; h = 6.0; pt = 1.15; w = x1 - x0
    # nave runs along x, tower at the left end, chancel at the right
    block(g, x0, -3.9, x1, 3.9, 0, h, M, {"f": lead([4.9, 8.0, 11.1], 1.9, 1.25, 3.1), "b": lead([2.0, 4.9, 8.0, 11.1], 1.9, 1.25, 3.1)}, None, gables="x", pitch=pt, skip="l", corner=None); zr = gable_roof(g, x0, -3.9, x1 - .1, 3.9, h, pt, "greyslate", .3, 0, "c:terracotta", None, .12, ends=(0, 0)); skews(g, x1 - .12, -4.0, 4.0, h, pt, ST, .5)
    for x in (x0 + 3.45, x0 + 6.45, x0 + 9.55, x0 + 12.65):
        for s in (-1, 1): y = s * 3.9; a, b = sorted((y, y + s * .95)); g.box(x - .28, a, -2, x + .28, b, 2.9, M, 0, skip="d"); a, b = sorted((y, y + s * .55)); g.box(x - .28, a, 2.9, x + .28, b, 4.9, M, 0, skip="d"); [g.poly([(x - .3, y + s * d, z), (x + .3, y + s * d, z), (x + .3, y + s * e, z + .5), (x - .3, y + s * e, z + .5)][::-s], ST) for d, e, z in ((.98, .5, 2.88), (.58, 0, 4.88))]
    block(g, 9.2, -3.0, 12, 3.0, 0, 4.6, M, {"f": lead([1.5], 1.6, .9, 2.2), "b": lead([1.3], 1.6, .9, 2.2), "r": lead([3.0], 1.5, 2.1, 3.6)}, None, gables="x", pitch=pt, skip="l"); gable_roof(g, 9.2, -3.0, 11.9, 3.0, 4.6, pt, "greyslate", .28, 0, "c:terracotta", None, .12, ends=(0, 0)); skews(g, 11.9, -3.1, 3.1, 4.6, pt, ST, .44); g.push(T(11.9, 0, 4.6 + 3.0 * pt + .4)); g.box(-.07, -.07, 0, .07, .07, 1.2, ST); g.box(-.07, -.38, .62, .07, .38, .76, ST); g.m.pop()
    # porch
    with g.push(T(-2.6, -3.9)): block(g, -1.5, -2.2, 1.5, .1, 0, 2.5, M, {"f": [dict(door(1.5, 1.4, 2.4, "plank_oak", ST, tw=.2, depth=.5)[0], arch=1, gothic=1)]}, None, skip="b", gables="y", pitch=1.05); gable_roof(g, -1.5, -2.2, 1.5, .4, 2.5, 1.05, "greyslate", .22, .25, "c:terracotta", "c:darkwood", .1, "y", (1, 0))
    # tower with louvred bell stage, parapet and a tall spire
    t = 2.9; cx = -7.4; H = 15.5; tw = lambda k: lead([t], 2.4, 1.3, 3.0) if k == "l" else lead([t], 6.6, .7, 1.6); bell = [dict(x=t + e, z=11.0, w=.95, h=2.9, kind="vent", pane="c:darkstone", trim=ST, tw=.15, depth=.35, arch=1, gothic=1) for e in (-.75, .75)]
    with g.push(T(cx, 0)):
        block(g, -t, -t, t, t, 0, H, M, {k: tw(k) + bell for k in "flrb"}, None, corner=ST, base=M)
        for k, (M_, L) in sides(-t, -t, t, t).items():
            with g.push(M_):
                if not g.far: [g.box(t + e - .42, .06, 11.25 + i * .32, t + e + .42, .3, 11.31 + i * .32, "c:darkwood", 0) for e in (-.75, .75) for i in range(6)]
                if k == "f": n = 24 if not g.far else 10; c = [(t + .72 * math.cos(2 * pi * i / n), -.05, 9.5 + .72 * math.sin(2 * pi * i / n)) for i in range(n)]; g.poly(c, "c:clock", [(.5 + .47 * (p[0] - t) / .72, .5 + .47 * (p[2] - 9.5) / .72) for p in c])
                for x in (0, 2 * t): a, b = (x - .75, x + .1) if x == 0 else (x - .1, x + .75); g.box(a, .15 if x else .15, -2, b, .95, 7.2, M, 0, skip="d") if k in "fb" else None
        for z in (6.0, 10.4): g.box(-t - .12, -t - .12, z, t + .12, t + .12, z + .2, ST, .03)
        g.box(-t - .25, -t - .25, H - .15, t + .25, t + .25, H + .15, ST, .05)
        for k, (M_, L) in sides(-t - .1, -t - .1, t + .1, t + .1).items():
            with g.push(M_): g.box(0, 0, H + .15, L, .3, H + .75, M, 0, skip="d"); m = 5; [g.box(L * i / m + .12, -.02, H + .7, L * i / m + L / m * .62, .32, H + 1.25, ST, .02, skip="d") for i in range(m)] if not g.far else None
        for sx in (-1, 1):
            for sy in (-1, 1): g.push(T(sx * (t - .05), sy * (t - .05), H + .1)); g.box(-.3, -.3, 0, .3, .3, 1.5, ST, .02); g.lathe([(.34, 1.5), (0, 3.1)], 4, ST, pi / 4, 2 * pi + pi / 4, sharp=5); g.m.pop()
        hs = 33.2; r0 = 2.75; seg = 8                   # spire of eight sides with small lucarnes
        for i in range(seg):
            a, b = 2 * pi * (i - .5) / seg, 2 * pi * (i + .5) / seg; f = lambda t_, k: V((r0 * (1 - k) * math.sin(t_), -r0 * (1 - k) * math.cos(t_), H + .2 + (hs - H) * k)); m = 5
            for j in range(m): k0, k1 = j / m, (j + 1) / m; q = [f(a, k0), f(b, k0), f(b, k1), f(a, k1)][:4 if j < m - 1 else 3]; w0 = 2.1; g.poly(q, "shakes:grey", [((p - (f(a, 0) + f(b, 0)) / 2).dot(V((math.cos((a + b) / 2), math.sin((a + b) / 2), 0))), p.z * 1.02) for p in q])
            g.path([f(a, k) * 1.0 for k in (0, .33, .66, 1)], .07, "c:lead", 4, False)
            if i % 2 == 0:
                with g.push(R((a + b) / 2) @ T(0, -r0 * .80, H + 1.6)): dormer(g, 0, -.32, .1, .95, 1.5, 6.4, "shakes:grey", ST, "mill", "gable", ST, "c:white" if False else None, back=.7)
        g.push(T(0, 0, hs - .3)); g.lathe([(.12, 0), (.2, .25), (.1, .45), (0, .5)], 8, "c:brass"); g.tube((0, 0, .3), (0, 0, 1.9), .035, "c:iron", 5); g.blob((-.0, -.0, 1.95), .06, "c:brass", 0, 0); q = [(-.55, 0, 1.25), (.1, 0, 1.2), (.1, 0, 1.4), (.5, 0, 1.62), (.35, 0, 1.3), (.2, 0, 1.15), (-.1, 0, 1.08)]; g.poly(q, "c:brass"); g.poly([p for p in q[::-1]], "c:brass"); g.m.pop()
    # churchyard: old stones, a yew, a bench
    for i, (x, y) in enumerate(((3.2, -5.6), (4.6, -5.9), (6.4, -5.5), (8.1, -5.9), (9.7, -5.4), (5.4, -7.0), (7.4, -7.1))):
        with g.push(T(x, y) @ R(g.rng.uniform(-.1, .1)) @ R(g.rng.uniform(-.09, .09), "Y")): hh = g.rng.uniform(.7, 1.05); k = 6; A = [(-.32, -.3), (.32, -.3), (.32, hh)] + [(.32 * math.cos(pi * j / k), hh + .22 * math.sin(pi * j / k)) for j in range(1, k)] + [(-.32, hh)]; g.poly([(a, -.06, b) for a, b in A], "c:greystone"); g.poly([(a, .06, b) for a, b in A[::-1]], "c:greystone"); [g.quad((*A[j][:1], -.06, A[j][1]), (A[j][0], .06, A[j][1]), (A[j + 1][0], .06, A[j + 1][1]), (A[j + 1][0], -.06, A[j + 1][1]), "c:greystone") if False else g.quad((A[j + 1][0], -.06, A[j + 1][1]), (A[j][0], -.06, A[j][1]), (A[j][0], .06, A[j][1]), (A[j + 1][0], .06, A[j + 1][1]), "c:greystone") for j in range(1, len(A) - 1)]
    bench(g, .9, -4.6); g.quad((-3.4, -9, .03), (-1.8, -9, .03), (-1.8, -6.1, .03), (-3.4, -6.1, .03), "gravelled")
