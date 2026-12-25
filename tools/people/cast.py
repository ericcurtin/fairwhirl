# SPDX-License-Identifier: Apache-2.0
"""Builds each named person from the shared parts."""
import numpy as np
import body, geo, hair, marks, mh, people, skin
from garment import *
from outfit import *
from paint import *
from skin import Part


def hair_pad(H, h): H.W = [np.pad(w, ((0, 0), (0, len(h.names) - w.shape[1]))) for w in H.W]


def saige():
    sp = people.SAIGE; h = body.Human(sp); h.bvh()
    h.skull = hair.Skull(h)
    H = hair.ponytail(h, sp["hair"])
    D = Dress(h); t = D.t; n = h.names
    coral, white, deep, navy = rgb("ff6f61"), rgb("f7f5f0"), rgb("e4533f"), rgb("27415f")
    yw = h.J["spine-4"][1] + .035     # waist
    # shorts
    f = lambda v, lw: soft_min(yw - .01 - v[:, 1], v[:, 1] - (h.J["l-knee"][1] + .25))
    t0 = tights(h, 0); s = t0.cut(f(t0.v, 0)).main(); s.v = s.v + s.normals() * .003; s = s.rim(.012, .004)
    g = Garment(h, "bottom")
    pan = (np.array([s.v[q].mean(0) for q in s.F]) @ np.array([[1, 0], [0, 0], [0, 1.0]]))
    g.add(s.v, s.F, s.M @ h.W, panel=(pan[:, 0] > 0) * 1 + (pan[:, 1] > h.J["l-upper-leg"][2]) * 2, id=0, boost=.45)
    # skirt
    y1 = h.J["l-knee"][1] + .185
    V, F, W, A, uv, ft, fold = pleated_skirt(h, yw - .005, y1, flare=.08, ease=.010)
    g.add(V, F, W, A, uv=uv, ft=ft, id=1, boost=1.0)
    lp, _ = waist_loop(h, yw, 64, .014)
    bw = nearest_w(lp, t.v, t.M @ h.W)
    b = band(h, lp, bw, np.array([0, 1.0, 0]), .034, .0035)
    g.add(b[0], b[1], b[2], np.c_[b[0][:, 0], np.repeat([-.5, -.5, -.3, .3, .5, .5], 64), b[0][:, 2]], uv=b[3], ft=b[4], id=2)
    # buckle
    z = lp[0]; e = [-.019, .019]
    bv = np.array([(x * k, y * k, 0) for k in (1, .62) for x, y in ((-.021, -.0205), (.021, -.0205), (.021, .0205), (-.021, .0205))])
    bv = np.concatenate([bv + z + [0, 0, .0065], bv[:4] + z + [0, 0, .002]])
    bf = [[0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7], [8, 9, 1, 0], [9, 10, 2, 1], [10, 11, 3, 2], [11, 8, 0, 3]]
    g.add(bv, bf, np.tile(bw[0], (12, 1)), id=3)
    bvw, bfw = g.geometry()

    # sleeveless top
    def top_f(v, aw):
        return soft_min(neck_field(h, v, (.066, .066), .014, .050, .0), armhole_field(h, v, aw, .004), v[:, 1] - (yw - .008))
    s = t.cut(top_f(t.v, D.aw)).main(); N = s.normals()
    ys = s.v[:, 1]
    s.v = geo.fair(s.v, s.F, 40, np.unique(np.concatenate(geo.boundary(s.F)))) + N * (.0055 + .004 * smooth(yw + .22, yw + .02, ys) * smooth(yw - .03, yw + .03, ys))[:, None]
    rest = s.v.copy()
    # gathered folds above the belt and from the armpits
    fa = np.arctan2(s.v[:, 0], s.v[:, 2])
    s.v += N * (.0032 * np.sin(fa * 17 + 9 * s.v[:, 1]) * smooth(yw + .13, yw + .02, ys))[:, None]
    s0 = s; g2 = Garment(h, "top")
    s = s.rim(.010, .0035)
    c = np.array([s.v[q].mean(0) for q in s.F])
    zc = h.J["l-shoulder"][2] - .004
    g2.add(s.v, s.F, s.M @ h.W, panel=(c[:, 2] > zc) * 1, id=0)
    lo = neck_loop(s0.v, s0.F, h)
    arms = [s0.v[l] for l in geo.boundary(s0.F) if .1 < abs(s0.v[l][:, 0].mean())]
    collar(g2, s0.v[lo], (s0.v, s0.F), h, stand=.022, fall=.040, point=.014, gap=.016)
    # buttons on the placket
    from mathutils.bvhtree import BVHTree
    bv2 = BVHTree.FromPolygons(s0.v.tolist(), s0.F)
    yb = s0.v[lo][:, 1].min()
    for k in range(3):
        q = bv2.ray_cast((0, yb - .016 - .030 * k, 1), (0, 0, -1))
        p, nn = np.array(q[0]), np.array(q[1]); V, F = disc(p, nn, .0052, .0022)
        g2.add(V, F, nearest_w(V, s0.v, s0.M @ h.W), id=3)
    tv, tf = g2.geometry()

    def paint_top(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]
        ax = np.abs(x)
        fr = N[..., 2] > 0
        side = smooth(.0045, -.0005, np.abs(z - zc - .006) - .034 - .02 * smooth(yw + .3, yw + .05, y))  # white side panel
        c = mix(np.broadcast_to(coral, P.shape), white, side * (y < h.J["l-shoulder"][1] - .02))
        pipe = smooth(.0022, .0014, np.abs(np.abs(z - zc - .006) - .037 - .02 * smooth(yw + .3, yw + .05, y))) * (y < h.J["l-shoulder"][1] - .02)
        c = mix(c, navy, pipe)
        pl = smooth(.0144, .0136, ax) * fr * smooth(yb - .106, yb - .105, y)
        c = mix(c, white, pl)
        h1 = knit(P, 1500, .00012)
        h1 = h1 + .0006 * smooth(.0155, .0125, np.where(fr & (y > yb - .108), ax, 1)) - stitch(np.abs(ax - .0135), P, off=.002) * 0
        h1 = h1 - .0008 * pipe
        tr = smooth(.0088, .0078, edge_dist(P, arms)) * (i == 0)
        c = mix(c, white, tr)
        h1 = h1 + .0006 * tr
        # drawn folds
        fo = fbm(np.stack([x * 14, y * 7 + ax * 10, z * 14], -1), 3, 4)
        h1 = h1 + .0035 * fo
        c = c * (1 + .07 * fo)[..., None]
        # small whirl mark on the chest
        u, v = x - .062, y - (yb - .085); r = np.hypot(u, v); th = np.arctan2(v, u)
        c = mix(c, white, fr * (i == 0) * smooth(.0135, .0128, r) * smooth(-.2, .1, np.sin(th * 3 + r * 260)) * smooth(.0015, .002, r))
        # collar: white with a coral line near its edge
        d, ed = P[..., 0], P[..., 1] - 5
        cc = mix(np.broadcast_to(white, P.shape), deep, smooth(.0012, .0004, np.abs(np.minimum(ed, d + .002) - .0062)))
        c = np.where((i == 2)[..., None], cc, c); h1 = np.where(i == 2, .0002 * np.sin(d * 2500) * np.sin(ed * 2500), h1)
        c = np.where((i == 3)[..., None], rgb("ffd9d2"), c); h1 = np.where(i == 3, 0, h1)
        return c, h1

    def paint_bottom(P, N, i, A):
        k, t = P[..., 0], P[..., 1]
        fo = (k > 2.02) | (k < -.01)
        c = np.broadcast_to(white, P.shape) * 1.0
        c = mix(c, coral, .5 * smooth(2.05, 2.25, k) * (i == 1))
        c = mix(c, coral, (smooth(.004, .001, np.abs(t - .90) - .028)) * (i == 1))
        c = mix(c, navy, (smooth(.004, .001, np.abs(t - .845) - .006)) * (i == 1))
        c = c * (1 - .16 * smooth(.25, .0, t) * (i == 1) * smooth(1.2, 2, k))[..., None]
        h1 = np.where(i == 1, .00012 * np.sin(t * 1200) * np.sin(k * 60), knit(P, 1200, .0001))
        c = np.where((i == 0)[..., None], white * .96, c)
        c = np.where((i == 2)[..., None], navy, c); h1 = np.where(i == 2, .0004 * smooth(.03, .0, np.abs(np.abs(t) - .4)), h1)
        c = np.where((i == 3)[..., None], rgb("e8bf6a"), c)
        return c, h1

    # what the clothes hide
    ba = D.base_w(*ARM); bl_ = D.base_w("thigh", "calf")
    D.hide(top_f(h.v, ba), .016, arms=True); D.hide(f(h.v, bl_), .02)
    # glove
    gs, u, o = glove(D, "l")
    g3 = Garment(h, "glove"); g3.add(gs.v, gs.F, gs.M @ h.W, panel=hand_panels(h, gs, "l"), id=0)

    def paint_glove(P, N, i, A):
        x = (P - o) @ u
        c = np.broadcast_to(white, P.shape).copy()
        back = N @ palm_normal(h, "l")
        c = mix(c, coral, smooth(.0025, .0015, np.abs(x + .004) - .0035))
        tab = (back < -.35) & (x > -.006) & (x < .022)
        c = np.where(tab[..., None], coral, c)
        k = knit(P, 1800, .00008) + .0005 * tab
        return c, k + .0006 * fbm(P * 120, 2, 3)

    # visor and hair band
    sk = h.skull
    V, F, I, A = visor(h, sk, None, h.J["l-eye"][1] + .088, sk.C[1] + .055, band=.034, hair=.016)
    g4 = Garment(h, "hat")
    for k in range(3):
        m = [q for q, i in zip(F, I) if i == k]; ids = np.unique(np.concatenate(m)); mp = {a: b for b, a in enumerate(ids)}
        g4.add(V[ids], [[mp[a] for a in q] for q in m], rigid(h, len(ids)), A[ids], uv=visor_uv(A, m, k), ft=visor_ft(m, k), id=k)
    bv, bf = H.band
    g4.add(bv, bf, rigid(h, len(bv)), id=5)

    def paint_hat(P, N, i, A):
        a, z, e = P[..., 0], P[..., 1], P[..., 2]
        c = np.broadcast_to(white, P.shape).copy()
        c = np.where(((i == 0) & (np.abs(np.abs(z) - .36) < .05))[..., None], coral, c)
        c = np.where(((i == 1) & (np.abs(e - .006) < .0016))[..., None], coral, c)
        c = np.where((i == 2)[..., None], coral, c)
        u, v = a / 100, z * .28
        r = np.hypot(u, v); th = np.arctan2(v, u)
        c = np.where(((i == 0) & (r < .075) & (np.abs(a) < 20) & (np.sin(th * 3 + r * 45) > -.1))[..., None], coral, c)
        c = np.where((i == 5)[..., None], coral, c)
        k = np.where(i == 1, .0003 * smooth(.0008, .0002, np.abs((e * 1000 % 9) / 1000 - .0045)), 0) + .00008 * np.sin(a * 8) * np.sin(z * 300) * (i == 0)
        return c, k
    D.thin = dict(glove=.6, shoes=.75)
    sh = footwear(D, "low", sock=(-.005, .055), paint=golf_shoe(white, coral, navy, white), size=1024)
    hair_pad(H, h)
    return h, D, H, dict(top=(g2, paint_top, 2048), bottom=(g, paint_bottom, 1024), glove=(g3, paint_glove, 512), hat=(g4, paint_hat, 1024), shoes=sh)


def visor_uv(A, F, k):
    r = []
    for q in F:
        a = A[q].copy()
        if k == 0:
            if a[:, 0].max() - a[:, 0].min() > 180: a[a[:, 0] < 0, 0] += 360
            r.append(np.stack([a[:, 0] / 57 * .11, a[:, 1] * .036], 1))
        else: r.append(np.stack([a[:, 0] / 57 * .15, a[:, 1] * .085], 1))
    return r


def visor_ft(F, k):
    n = 72
    if k: return F
    return [[i + (10 ** 6 if (max(j % n for j in q) == n - 1 and min(j % n for j in q) == 0 and i % n == 0) else 0) for i in q] for q in F]


def golf_shoe(main, accent, dark, sock, sole=(.93, .92, .90), saddle=True):
    """Clean leather golf shoe: toe cap, side saddle, heel tab, stitched seams."""
    def f(P, N, i, A, F):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; L, B = F["L"], F["back"]
        c = np.broadcast_to(main, P.shape).copy()
        h1 = .00025 * noise(P * 900, 1) + .0012 * fbm(P * 45, 2, 2)
        a, b = L - .075 + 1.2 * x ** 2 / .05, B + .035 + .5 * y
        s1, s2 = z - (.020 + .42 * y), z - (.062 + .18 * y)
        sad = smooth(-.0008, .0008, s1) * smooth(.0008, -.0008, s2) * (np.abs(x) > .017 + .1 * np.maximum(y - .05, 0)) * (y > .012) * saddle
        c = mix(c, accent, sad)
        c = mix(c, accent, smooth(.0008, -.0008, z - (B + .022)) * (y > .03))
        tongue = (np.abs(x) < .0135) & (z > .02) & (z < .125) & (N[..., 1] > .3)
        c = np.where(tongue[..., None], main * .93, c)
        for q in (z - a, s1 if saddle else z + 9, s2 if saddle else z + 9, z - B - .022):
            h1 = h1 - .0011 * smooth(.0014, .0003, np.abs(q)); c = c * (1 - .22 * smooth(.0011, .0003, np.abs(q)))[..., None]
            h1 = h1 + .0005 * smooth(.0008, .0003, np.abs(np.abs(q) - .0032)) * (np.sin((x + y) * 1800) > -.3)
        for k in range(5):  # eyelets
            for sg in (-1, 1):
                r = np.hypot(x - sg * .0145, z - .055 - k * .017)
                c = mix(c, dark, smooth(.0030, .0024, r) * (N[..., 1] > .2)); h1 = h1 - .0012 * smooth(.0024, .0016, r)
        so = np.broadcast_to(np.array(sole), P.shape).copy()
        so = mix(so, accent, smooth(.0012, .0006, np.abs(y + .004)))
        so = np.where((y > .015)[..., None], main * .8, so)  # fills the arch behind the upper
        tread = N[..., 1] < -.6
        so = np.where(tread[..., None], np.array(sole) * .72, so)
        for zz in np.linspace(B + .02, L - .02, 6):
            for xx in (-.022, .022):
                so = np.where((tread & (np.hypot(x - xx, z - zz) < .0065))[..., None], dark, so)
        hs = -.0010 * smooth(.0012, .0004, np.abs(y - .004)) + .0006 * np.sin(z * 900) * (np.abs(y + .012) < .004)
        c = np.where((i == 1)[..., None], so, c); h1 = np.where(i == 1, hs, h1)
        c = np.where((i == 2)[..., None], np.broadcast_to(main, P.shape) * .97, c); h1 = np.where(i == 2, .0003 * np.sin((x + z) * 2200), h1)
        rib = np.arctan2(z + .01, x)
        so2 = np.broadcast_to(sock, P.shape) * (1 - .05 * (np.sin(rib * 60) > .2))[..., None]
        c = np.where((i == 3)[..., None], so2, c); h1 = np.where(i == 3, .0007 * np.sin(rib * 60), h1)
        return c, h1
    return f


def palm_normal(h, sd):
    J = h.J
    a, b, c = J[f"{sd}-hand"], J[f"{sd}-finger-2-1"], J[f"{sd}-finger-5-1"]
    n = np.cross(b - a, c - a); n /= np.linalg.norm(n)
    return n if n[1] < 0 else -n


def hand_panels(h, s, sd):
    n = palm_normal(h, sd); N = s.normals()
    return np.array([(N[q].mean(0) @ n > 0) * 1 for q in s.F])


def leg_panels(h, s, rest=None):
    v = s.v if rest is None else rest
    c = np.array([v[q].mean(0) for q in s.F]); ax = leg_axis(h, c)
    return (c[:, 0] > 0) * 1 + (c[:, 2] > ax[:, 2]) * 2


def trousers(D, y_top, leg_end, ease=.010, knee_r=.0, hem_r=.0, seat=.004, sim=True, frames=30, thigh_r=0.0, low=False, stiff=3, bend=.12, slack=-.035):
    """Straight trousers from the body suit. knee_r, hem_r: smallest radius of the leg tube. Returns sheet (rest) and draped points."""
    h = D.h; t = tights(h, 0) if low else D.t
    f = lambda v: soft_min(y_top - v[:, 1], v[:, 1] - leg_end)
    s = t.cut(f(t.v)).main()
    hold = np.unique(np.concatenate(geo.boundary(s.F)))
    s.v = geo.fair(s.v, s.F, 20, hold) + s.normals() * ease
    y = s.v[:, 1]; ax = leg_axis(h, s.v); k = h.J["l-knee"][1]; an = h.J["l-ankle"][1]; hp = h.J["l-upper-leg"][1]
    R = np.interp(y, [an, k, hp - .10, hp], [hem_r, knee_r, thigh_r, 0])
    s.v = tube(s.v, ax, R, smooth(hp, hp - .12, y))
    s.v = geo.relax(s.v, s.F, 2, hold=hold)
    d = s.v
    if sim:
        W = s.M @ h.W
        pin = np.where(y > y_top - .03, 1.0, .02 * smooth(hp - .1, hp + .05, y))
        d = drape(s.v, s.F, h.v[:13380], h.bodyF, pin, frames, stiff, bend, .3, gap=.003, shrink=slack)
        d = geo.relax(d, s.F, 1, .4)
    D.hide(f(h.v), .02)
    return s, d


def cloth_folds(P, k=1.0, seed=3):
    """Soft drawn creases for the normal map, metres."""
    return .004 * k * fbm(np.stack([P[..., 0] * 13, P[..., 1] * 8, P[..., 2] * 13], -1), 3, seed)


def paint_trousers(h, base, y_top, hem, dirt=0.0, crease=True, cuff=.03, seam=None):
    hp = h.J["l-upper-leg"][1]; seam = base * .72 if seam is None else seam

    def f(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; ax = np.abs(x)
        c = np.broadcast_to(base, P.shape).copy()
        L = leg_axis(h, P.reshape(-1, 3)).reshape(P.shape); dx, dz = np.abs(x - L[..., 0]), z - L[..., 2]
        out = (ax > np.abs(L[..., 0])); fr = N[..., 2] > 0
        h1 = .00005 * np.sin((x + z + y) * 2600) + cloth_folds(P, .8, 5)
        lines = [np.where(out, np.abs(dz + .004), 1), np.where(~out & (y < hp - .05), np.abs(dz + .004), 1), np.where(y > hp - .09, ax, 1), np.abs(y - y_top + .036)]
        for q in lines:
            h1 = h1 - .0012 * smooth(.0016, .0003, q) + .0005 * smooth(.0009, .0004, np.abs(q - .0045)) * (np.sin((x + y + z) * 1500) > -.4)
            c = mix(c, seam, .55 * smooth(.0014, .0004, q))
        c = mix(c, seam, .5 * smooth(.0011, .0004, np.abs(y - hem - cuff))); h1 = h1 - .0009 * smooth(.0014, .0003, np.abs(y - hem - cuff))
        if crease: h1 = h1 + .0016 * smooth(.004, .0, dx) * (np.abs(dz) > .02) * smooth(hp + .02, hp - .1, y)
        # slanted front pockets and welt back pockets
        pk = np.abs((ax - .085) * .86 - (hp + .055 - y) * .5) * (1 + 9 * ((y > hp + .10) | (y < hp - .03)))
        q = np.where(fr, pk, np.maximum(np.abs(y - hp - .035), np.abs(ax - .085) - .05))
        c = mix(c, seam, .6 * smooth(.0016, .0005, q)); h1 = h1 - .0012 * smooth(.002, .0004, q)
        if dirt:
            n = fbm(P * 22, 4, 8)
            c = mix(c, base * [.62, .52, .42], np.clip(dirt * smooth(hem + .20, hem, y + .06 * n) * (.4 + n), 0, .7))
            k = h.J["l-knee"][1]; c = mix(c, base * [.72, .74, .58], np.clip(dirt * .9 * np.exp(-((y - k) / .06) ** 2) * fr * (.35 + n), 0, .6))
        return c * (1 + .06 * fbm(P * 9, 3, 6))[..., None], h1
    return f


def work_boot(leather, sole, lace, scuff=.5):
    def f(P, N, i, A, F):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; L, B = F["L"], F["back"]
        n = fbm(P * 60, 4, 3); n2 = fbm(P * 16, 3, 5)
        c = np.broadcast_to(leather, P.shape) * (1 + .22 * n2)[..., None]
        h1 = .0009 * n + .0012 * fbm(P * 130, 2, 7)
        cap = z - (L - .078 + 14 * x ** 2)
        for q in (cap, z - (B + .040 + .25 * np.maximum(y - .06, 0)), z - (.030 + .55 * y) + 9 * (np.abs(x) < .018)):
            c = c * (1 - .35 * smooth(.0018, .0005, np.abs(q)))[..., None]; h1 = h1 - .0018 * smooth(.002, .0004, np.abs(q))
            h1 = h1 + .0007 * smooth(.0010, .0004, np.abs(np.abs(q) - .0042)) * (np.sin((x + y) * 1500) > -.3)
        c = mix(c, np.array(leather) * 1.55 + .05, np.clip(scuff * smooth(.1, .5, n + .35 * smooth(-.02, .03, cap)) * smooth(.075, .02, y), 0, .75))
        for k in range(6):
            for sg in (-1, 1):
                r = np.sqrt((x - sg * .0145) ** 2 + (z - .055 - k * .016) ** 2)
                c = mix(c, rgb("b89a5a"), smooth(.0034, .0026, r) * (N[..., 1] > .15) * (i == 0))
        so = np.broadcast_to(sole, P.shape) * (1 + .15 * n2)[..., None]
        so = mix(so, np.array(leather) * .5, .8 * smooth(.0014, .0006, np.abs(y - .007)))
        so = np.where((y > .015)[..., None], np.array(leather) * .8, so)
        tr = (np.sin(z * 420) > .1) & (y < -.012)
        so = so * np.where(tr, .7, 1.0)[..., None]; hs = np.where(tr, -.0025, 0) + .0004 * n
        c = np.where((i == 1)[..., None], so, c); h1 = np.where(i == 1, hs, h1)
        c = np.where((i == 2)[..., None], np.broadcast_to(lace, P.shape) * (1 + .2 * np.sin((x + z) * 2500))[..., None], c)
        return c, h1
    return f


def crappy():
    sp = people.CRAPPY; h = body.Human(sp); h.bvh(); h.skull = hair.Skull(h)
    H = hair.shaggy(h, sp["hair"]); D = Dress(h); t = D.t; n = h.names
    teal, cream, orange, dark = rgb("0f6a72"), rgb("f7edd6"), rgb("f27a21"), rgb("0a3c43")
    hip = D.hip
    # trousers
    yt = h.J["spine-4"][1] + .02; hem = h.J["l-ankle"][1] - .025
    s, d = trousers(D, yt, hem, .012, .088, .098)
    worn = (d, s.F); wornW = s.M @ h.W
    g = Garment(h, "bottom"); W = s.M @ h.W
    y_keep = hip + .045
    k = [min(s.v[q][:, 1]) < y_keep for q in s.F]
    q2 = Sheet(s.F, s.M, s.v).keep(k); q3 = Sheet(s.F, s.M, d).keep(k)
    r, rest = seal(q2, q2.v, q3.v)
    g.add(r.v, r.F, r.M @ h.W, rest, panel=leg_panels(h, r, rest), id=0)
    # jersey
    La = h.arm(h.J["l-hand"][None])[0][0]
    fj = lambda v, aw: soft_min(neck_field(h, v, (.088, .085), .012, .040, .0), sleeve_field(h, v, aw, La - .012), v[:, 1] - (hip + .005))
    s = t.cut(fj(t.v, D.aw)).main(); W = s.M @ h.W
    aw = sum(W[:, i] for i, b in enumerate(n) if b.startswith(ARM))
    hold = np.unique(np.concatenate(geo.boundary(s.F)))
    v = geo.fair(s.v, s.F, 30, hold); N = vnormals(v, s.F)
    y = v[:, 1]; sh = h.J["l-shoulder"][1]
    v = v + N * (.014 + (1 - aw) * .034 * smooth(sh, hip, y))[:, None]
    ta, _ = h.arm(v); ax = arm_axis(h, v)
    R = np.interp(ta, [0, .10, La * .5, La], [.0, .088, .082, .062])
    v = tube(v, ax, R, smooth(.35, .8, aw))
    cz = np.array([0, h.J["spine-3"][2] + .01])
    a = np.stack([v[:, 0] * .0, y, np.full(len(v), cz[1])], 1); dd = v - a
    rr = np.linalg.norm(dd * [1 / 1.22, 1, 1], axis=1); rm = .150 * smooth(sh - .10, sh - .25, y) * (1 - smooth(.05, .3, aw))
    v = a + dd * (1 + np.clip(rm / np.maximum(rr, 1e-6) - 1, 0, 1) * .8)[:, None]
    v = geo.relax(v, s.F, 4)
    v[:, 1] -= .085 * smooth(hip + .22, hip, v[:, 1]) * (aw < .3)
    rest = v.copy()
    lo = neck_loop(v, s.F, h); nk = np.linalg.norm(v[:, None] - v[lo][None, ::3], axis=2).min(1)
    pin = np.where(nk < .012, 1.0, .25 * smooth(.10, .02, nk))
    bodyv = h.v[:13380].copy()
    d = drape(v, s.F, bodyv, h.bodyF, pin, 45, 3, .12, .35, gap=.006, shrink=-.05, over=worn)
    d = geo.relax(d, s.F, 1, .5)
    r, rest2 = seal(s, rest, d, .014, .004)
    W2 = hem_weights(r.v, r.M @ h.W, *worn, wornW, hip + .16, hip + .06, parts_of(h, r)[0])
    c = np.array([rest2[q].mean(0) for q in r.F]); pan = top_panels(h, r, rest2)
    zc = h.J["l-shoulder"][2] - .005
    g2 = Garment(h, "top"); g2.add(r.v, r.F, W2, rest2, panel=pan, id=0)
    loops = geo.boundary(s.F); L0 = [rest[l] for l in loops]
    neckl = [rest[lo]]; hemy = rest[:, 1].min()
    crest = marks.walrus(teal, cream, orange); no, nf = marks.number("73"); nm = marks.word("GILMOOR")
    J = h.J; cy = sh - .175

    def paint_jersey(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; ax = np.abs(x); ta = A["arm"]; sg = P.shape[:2]
        aax = arm_axis(h, P.reshape(-1, 3)).reshape(P.shape)
        arm = (ta > .055) & (np.linalg.norm(P - aax, axis=-1) < .125) & (ax > J["l-shoulder"][0] + .01)
        fr = N[..., 2] > 0
        c = np.broadcast_to(teal, P.shape).copy()
        # yoke over the shoulders
        yk = np.where(arm, ta - .085, sh - .035 - y)
        c = mix(c, cream, smooth(.0012, -.0012, yk)); c = mix(c, orange, smooth(.0012, -.0012, np.abs(yk - .009) - .009))
        # bands on the body hem and the sleeves
        def bands(q, c):
            for a, b, k in ((.030, .052, orange), (.052, .100, cream), (.100, .122, orange)):
                c = mix(c, k, smooth(a - .001, a + .001, q) * smooth(b + .001, b - .001, q))
            return c
        c = np.where(arm[..., None], bands(La + .02 - ta - .06, c), bands(y - hemy - .02, c))
        h1 = .00022 * np.sin(x * 1500 + z * 1500) * np.sin(y * 1500) + cloth_folds(P, .9)
        # crest, name and number
        w = .265; cc, a = marks.stamp(c, crest, x / w + .5, (y - cy) / w + .5); k = fr & ~arm
        c = np.where(k[..., None], cc, c); h1 = h1 + np.where(k, a, 0) * .0009
        w = .30; u, v2 = .5 - x / w, (y - (cy - .03)) / w + .5
        for m, q in ((no, orange), (nf, cream)):
            cc, a = marks.stamp(c, marks.mask_img(m, q), u, v2); k = ~fr & ~arm
            c = np.where(k[..., None], cc, c); h1 = h1 + np.where(k, a, 0) * .0005
        cc, a = marks.stamp(c, marks.mask_img(nm, dark), .5 - x / .30, (y - (sh - .004)) / .056 + .5); k = ~fr & ~arm
        c = np.where(k[..., None], cc, c)
        # ribbed neck with laces
        e = edge_dist(P, neckl); c = mix(c, dark, smooth(.0205, .0195, e)); h1 = h1 + np.where(e < .02, .0008 * np.sin(np.arctan2(x, z) * 160), 0)
        ny = rest[lo][:, 1].min()
        v3 = fr & (y < ny + .01) & (ax < .021 * smooth(ny - .085, ny - .02, y) + .004) & (y > ny - .085)
        c = np.where(v3[..., None], dark, c)
        for q in range(4):
            yy = ny - .022 - q * .017
            for m in (1, -1):
                l = np.abs((y - yy) - m * x * .42); la = smooth(.0030, .0022, l) * (ax < .019) * fr
                c = mix(c, cream, la); h1 = h1 + .0014 * la
        for q in (np.where(arm, 9, np.abs(np.abs(z - zc) - .0)),):
            h1 = h1 - .0010 * smooth(.0014, .0003, q); c = c * (1 - .18 * smooth(.0013, .0004, q))[..., None]
        ed = edge_dist(P, L0)
        h1 = h1 - .0008 * smooth(.0013, .0004, np.abs(ed - .022)) + .0005 * smooth(.0008, .0003, np.abs(ed - .019)) * (np.sin((x + y + z) * 1500) > -.3)
        return c * (1 + .05 * fbm(P * 8, 3, 2))[..., None], h1

    D.hide(fj(h.v, D.base_w(*ARM)), .025, arms=True)
    boot = footwear(D, "boot", sole=.026, ease=.008, wide=.008, laces=6, paint=work_boot(rgb("8a5a34"), rgb("3a2c22"), rgb("d8c79a")), rough=.7)
    D.thin = dict(shoes=.7)
    hair_pad(H, h)
    return h, D, H, dict(top=(g2, paint_jersey, 2048), bottom=(g, paint_trousers(h, rgb("d3bd94"), yt, hem, .8), 1024), shoes=boot)


def hem_weights(v, W, bv, bF, bW, y0, y1, aw=0.0):
    """Below y0 a loose hem takes the weights of the clothes under it."""
    k = (smooth(y0, y1, v[:, 1]) * smooth(.3, .05, aw))[:, None]
    return W * (1 - k) + nearest_w(v, bv, bW, 8) * k


def glasses(h, r=.0335, wire=.0022, drop=-.002, seg=28):
    """Round wire frames: rims, bridge and arms."""
    J = h.J; V, F, U, n = [], [], [], 0

    def tube_(P, R, closed=False, k=6):
        nonlocal n
        m = len(P); T = (np.roll(P, -1, 0) - np.roll(P, 1, 0)) if closed else np.gradient(P, axis=0)
        T /= np.linalg.norm(T, axis=1, keepdims=True); up = np.tile([0.0, 0, 1], (m, 1)) if closed else np.tile([0.0, 1, 0], (m, 1))
        S = np.cross(T, up); S /= np.linalg.norm(S, axis=1, keepdims=True); M = np.cross(S, T)
        a = np.arange(k) * 2 * np.pi / k
        Q = np.concatenate([P[i] + R * (np.cos(a)[:, None] * S[i] + np.sin(a)[:, None] * M[i]) for i in range(m)])
        G = geo.grid(m, k, True) + ([[(m - 1) * k + j, (m - 1) * k + (j + 1) % k, (j + 1) % k, j] for j in range(k)] if closed else [])
        f = G[0]
        if np.cross(Q[f[1]] - Q[f[0]], Q[f[2]] - Q[f[0]]) @ (Q[f[0]] - P[0]) < 0: G = [q[::-1] for q in G]
        V.append(Q); F.extend([[i + n for i in q] for q in G]); n += len(Q)
        U.extend([(i / m, j / k) for i in range(m) for j in range(k)])
    t = np.arange(seg) * 2 * np.pi / seg
    ex = J["l-eye"][0] + .002; ey = J["l-eye"][1] + drop
    ring = np.stack([ex + r * np.cos(t), ey + r * .96 * np.sin(t)], 1)
    z = max(skin.onto_face(h, ring[:, 0], ring[:, 1])[:, 2].max() + .004, h.ball["l"][0][2] + h.ball["l"][1] + .007)
    zf = lambda x: z - .10 * np.maximum(np.abs(x) - .02, 0) ** 1.6
    for g in (1, -1): tube_(np.stack([g * ring[:, 0], ring[:, 1], zf(ring[:, 0])], 1), wire, True)
    x0 = ex - r; b = np.linspace(-1, 1, 7)
    tube_(np.stack([b * x0, ey + .010 + .006 * (1 - b ** 2), z + .001 + 0 * b], 1), wire * .9)
    ear = h.v[[i for i in mh.target(mh._names()["l-ear-scale-incr"])[0] if i < 13380]]
    e = np.array([np.percentile(ear[:, 0], 30), np.percentile(ear[:, 1], 88), ear[:, 2].mean()])
    side = np.array([(e[0] + .004, y, zz) for y, zz in ((ey + .008, e[2] + .055), (e[1], e[2] + .004), (e[1] - .012, e[2] - .018), (e[1] - .032, e[2] - .024))])
    side[0, 0] = max(side[0, 0], h.skull.rad(np.array([[1.0, 0, .45]]))[0] * .92)
    for g in (1, -1): tube_(np.concatenate([[(ex + r, ey + .006, zf(ex + r)), (ex + r + .012, ey + .008, zf(ex + r) - .006)], side]) * [g, 1, 1], wire * .85)
    U = np.array(U)
    return Part("glasses", np.concatenate(V), F, [U[f] for f in F], rigid(h, n), {}, dict(color=np.ones((16, 16, 3)) * rgb("7a4a22"), rough=.25))


def polo_paint(h, base, trim, neck_y, arms, buttons=True, fold=1.0, collar_line=None, extra=None):
    """Plain knitted shirt with placket, ribbed sleeve ends and a collar (id 2), buttons (id 3)."""
    def f(P, N, i, A):
        x, y = P[..., 0], P[..., 1]; fr = N[..., 2] > 0
        c = np.broadcast_to(base, P.shape).copy()
        h1 = knit(P, 1500, .00013) + cloth_folds(P, fold)
        pl = smooth(.0150, .0142, np.abs(x)) * fr * smooth(neck_y - .115, neck_y - .114, y) * buttons
        c = c * (1 - .10 * smooth(.0016, .0004, np.abs(np.abs(x) - .0146)) * fr * (y > neck_y - .115) * buttons)[..., None]; h1 = h1 + .0007 * pl
        e = edge_dist(P, arms); tr = smooth(.0165, .0155, e)
        c = mix(c, trim, tr); h1 = h1 + .0005 * tr * (1 + np.sin(A["arm"] * 0 + (x + P[..., 2]) * 2200) * .4) - .0008 * smooth(.0014, .0004, np.abs(e - .0165))
        if extra: c, h1 = extra(c, h1, P, N, i, A)
        ed, d = P[..., 1] - 5, P[..., 0]
        cc = mix(np.broadcast_to(trim, P.shape), base if collar_line is None else collar_line, smooth(.0014, .0006, np.abs(np.minimum(ed, d + .002) - .006)) * .8)
        c = np.where((i == 2)[..., None], cc, c); h1 = np.where(i == 2, .0002 * np.sin(d * 2500) * np.sin(ed * 2500), h1)
        c = np.where((i == 3)[..., None], rgb("f2ead8"), c); h1 = np.where(i == 3, 0, h1)
        return c * (1 + .05 * fbm(P * 10, 3, 6))[..., None], h1
    return f


def add_buttons(g, v, F, W, yb, k=3, gap=.030, r=.0052, first=.016):
    from mathutils.bvhtree import BVHTree
    t = BVHTree.FromPolygons(v.tolist(), F)
    for j in range(k):
        q = t.ray_cast((0, yb - first - gap * j, 1), (0, 0, -1))
        if q[0] is None: continue
        V, G = disc(np.array(q[0]), np.array(q[1]), r, .0022); g.add(V, G, nearest_w(V, v, W), id=3, boost=.7)


def juno():
    sp = people.JUNO; h = body.Human(sp); h.bvh(); h.skull = hair.Skull(h)
    H = hair.puff(h, sp["hair"]); D = Dress(h); t = D.t; n = h.names
    white, navy, sky, must, cream = rgb("f8f6f1"), rgb("22355c"), rgb("7fb4d6"), rgb("d79a24"), rgb("f3e6c4")
    yw = h.J["spine-4"][1] + .02
    # chinos rolled above the ankle
    hem = h.J["l-ankle"][1] + .075
    s, d = trousers(D, yw + .015, hem, .008, .074, .060)
    r, rest = seal(s, s.v, d); g = Garment(h, "bottom")
    g.add(r.v, r.F, r.M @ h.W, rest, panel=leg_panels(h, r, rest), id=0)
    for l in geo.boundary(s.F):
        if d[l][:, 1].mean() < h.J["l-knee"][1]:
            p = resample(d[l] - [0, 0, 0], 32); p[:, 1] = p[:, 1].mean() + .012
            c0 = p.mean(0); p = c0 + (p - c0) * [1.06, 1, 1.06]
            b = band(h, p, nearest_w(p, s.v, s.M @ h.W), np.array([0, 1.0, 0]), .040, .0045)
            g.add(b[0], b[1], b[2], np.c_[np.zeros(len(b[0])), np.repeat([-.5, -.5, -.3, .3, .5, .5], 32), np.tile(np.arange(32) / 32, 6)], uv=b[3], ft=b[4], id=4)
    pt = paint_trousers(h, must, yw + .015, hem, 0)

    def paint_b(P, N, i, A):
        c, h1 = pt(P, N, np.zeros_like(i), A)
        z = P[..., 1]
        cu = np.broadcast_to(must * 1.12, P.shape) * (1 - .15 * smooth(.06, .02, np.abs(np.abs(z) - .36)))[..., None]
        return np.where((i == 4)[..., None], cu, c), np.where(i == 4, .0006 * noise(P * 60, 2) - .0006 * smooth(.05, .02, np.abs(np.abs(z) - .36)), h1)
    # polo, then the vest over it
    hem_v = yw - .035
    s1, rs1, d1, f1 = shirt(D, (.066, .066), .014, .042, .165, yw + .02, .006, .064, .066, over=None)
    s2, rs2, d2, f2 = shirt(D, (.104, .098), .006, .120, -.012, hem_v, .013, waist=.008, slack=-.015, frames=22, over=(d1, s1.F), bend=.5)
    d2 = outside(d2 + vnormals(d2, s2.F) * .0025, d, s.F, .007, hem_v + .10)
    g2 = Garment(h, "top")
    # the shirt below the vest is not needed, except near its edges
    k2 = f2(rs1, parts_of(h, s1)[0]); kp = [k2[q].min() < .030 for q in s1.F]
    a = Sheet(s1.F, s1.M, rs1).keep(kp); b = Sheet(s1.F, s1.M, d1).keep(kp)
    r1, rr1 = seal(a, a.v, b.v, .010, .003); g2.add(r1.v, r1.F, r1.M @ h.W, rr1, panel=top_panels(h, r1, rr1), id=0)
    lo = neck_loop(d1, s1.F, h); collar(g2, d1[lo], (d1, s1.F), h, stand=.022, fall=.038, point=.014, gap=.012, lift=.006)
    yb = d1[lo][:, 1].min(); add_buttons(g2, d1, s1.F, s1.M @ h.W, yb, 2)
    r2, rr2 = seal(s2, rs2, d2, .010, .004); g2.add(r2.v, r2.F, r2.M @ h.W, rr2, panel=top_panels(h, r2, rr2), id=1, boost=1.15)
    arms = [rs1[l] for l in geo.boundary(s1.F) if abs(rs1[l][:, 0].mean()) > .1]
    ve = [rs2[l] for l in geo.boundary(s2.F)]
    pp = polo_paint(h, white, white * .97, yb, arms, collar_line=navy)

    def paint_t(P, N, i, A):
        c, h1 = pp(P, N, i, A)
        x, y, z = P[..., 0], P[..., 1], P[..., 2]
        # argyle: diamonds in columns with a thin crossing line
        a = np.where(N[..., 2] > 0, x, x) ; u, v = a / .078, (y - yw) / .115
        q = np.abs((u % 1) - .5) + np.abs((v % 1) - .5); col = (np.floor(u) + 0) % 2
        e = .012
        w = np.broadcast_to(navy, P.shape)
        dia = smooth(.5 + e, .5 - e, q * 1.0)
        w = mix(w, np.where((col > .5)[..., None], must, sky), dia)
        u2, v2 = u + .5, v + .5
        ln = np.abs(np.abs(((u2 % 1) - .5)) + np.abs((v2 % 1) - .5) - .5) / np.hypot(1 / .078, 1 / .115)
        dash = np.sin((x - y * .7) * 1400) > -.55
        w = mix(w, cream, smooth(.0013, .0007, ln) * dash)
        ed = edge_dist(P, ve); rib = smooth(.0225, .0215, ed); w = mix(w, navy * .82, rib); w = mix(w, cream, smooth(.0016, .001, np.abs(ed - .017)))
        hv = .0005 * np.sin(x * 1100 + z * 1100) * np.abs(np.sin(y * 800)) + cloth_folds(P, .6) + rib * .0011 * (1 + np.sin(np.arctan2(x, z) * 190))
        w = w * (1 + .10 * np.sin(x * 1100 + z * 1100) * np.sin(y * 1600))[..., None]
        return np.where((i == 1)[..., None], w, c), np.where(i == 1, hv, h1)
    D.hide(f1(h.v, D.base_w(*ARM)), .018, arms=True)
    sh = footwear(D, "low", sock=(-.005, .060), paint=golf_shoe(white, white * .93, navy, sky, saddle=False))
    # puff band and glasses
    g4 = Garment(h, "band"); bv, bf = H.band; g4.add(bv, bf, rigid(h, len(bv)), id=0)
    D.thin = dict(shoes=.6, top=.72, bottom=.55)
    D.parts.append(glasses(h)); hair_pad(H, h)
    return h, D, H, dict(top=(g2, paint_t, 2048), bottom=(g, paint_b, 1024), shoes=sh, band=(g4, lambda P, N, i, A: (np.broadcast_to(must, P.shape) * (1 + .1 * noise(P * 300, 1))[..., None], .0006 * noise(P * 300, 1)), 128))


def bruno():
    sp = people.BRUNO; h = body.Human(sp); h.bvh(); h.skull = hair.Skull(h)
    H = hair.shaggy(h, sp["hair"]); D = Dress(h); t = D.t; n = h.names; sk = h.skull
    white, green, dark, gold = rgb("f3f2ec"), rgb("1f8a4c"), rgb("12502e"), rgb("e9c25c")
    hip = D.hip; La = h.arm(h.J["l-hand"][None])[0][0]; hem = h.J["l-ankle"][1] + .045; yw = h.J["spine-4"][1] + .03
    fs = lambda v, aw: soft_min(neck_field(h, v, (.080, .078), .012, .045, 0.0), sleeve_field(h, v, aw, La - .008), v[:, 1] - hem)
    s = t.cut(fs(t.v, D.aw)).main(); s.v = geo.even_edges(s.v, s.F); aw, lw, W = parts_of(h, s); hold = np.unique(np.concatenate(geo.boundary(s.F)))
    v = geo.fair(s.v, s.F, 25, hold); v = v + vnormals(v, s.F) * .012
    ta, _ = h.arm(v); y = v[:, 1]
    v = tube(v, arm_axis(h, v), np.interp(ta, [0, .1, La * .5, La], [0, .076, .066, .046]), smooth(.35, .8, aw))
    ax = leg_axis(h, v); R = np.interp(y, [hem, h.J["l-knee"][1], hip - .1, hip], [.098, .090, 0, 0]); v = tube(v, ax, R, smooth(hip, hip - .12, y) * (aw < .2))
    v = geo.relax(v, s.F, 2, hold=hold); rest = v
    L = v[neck_loop(v, s.F, h)]; nk = np.linalg.norm(v[:, None] - L[None, ::3], axis=2).min(1)
    d = geo.relax(drape(v, s.F, h.v[:13380], h.bodyF, np.maximum(np.where(nk < .012, 1.0, .25 * smooth(.08, .012, nk)), .12 * np.exp(-((y - yw) / .02) ** 2) * (aw < .2)), 34, 3, .12, .3, gap=.004, shrink=-.045), s.F, 1, .4)
    r, rr = seal(s, rest, d, .012, .0035); g = Garment(h, "overalls")
    aw2, lw2, _ = parts_of(h, r); c = np.array([rr[q].mean(0) for q in r.F]); m = lambda a: np.array([a[q].mean() for q in r.F])
    pan = np.where(m(aw2) > .5, top_panels(h, r, rr), np.where(c[:, 1] < hip - .02, 10 + leg_panels(h, r, rr), (c[:, 2] > h.J["l-shoulder"][2] - .005) * 1))
    g.add(r.v, r.F, r.M @ h.W, rr, panel=pan, id=0)
    lo = neck_loop(d, s.F, h); collar(g, d[lo], (d, s.F), h, stand=.024, fall=.052, point=.018, gap=.018, lift=.019)
    ny = d[lo][:, 1].min()
    # bib: two panels joined over the shoulders
    fb = lambda v: soft_min(neck_field(h, v, (.100, .100), .008, .060, .0), .158 - np.abs(v[:, 0]) + .02 * smooth(h.J["l-shoulder"][1] - .1, hip, v[:, 1]), v[:, 1] - (hip - .015),
                            (.45 - aw) * .3, np.maximum(np.abs(v[:, 2] - h.J["spine-3"][2]) - .040, (v[:, 1] - h.J["l-shoulder"][1] + .10)))
    q = Sheet(s.F, s.M, rest).cut(fb(rest)).main(); X = Sheet(s.F, s.M, d).cut(fb(rest)).main()
    q.v = geo.even_edges(q.v, q.F, 40); X.v = geo.even_edges(X.v, X.F, 40)
    q.v = q.v - [0, 1, 0] * (.10 * smooth(hip + .20, hip, q.v[:, 1]))[:, None]
    bd = geo.fair(X.v, X.F, 12) + vnormals(X.v, X.F) * (.010 + .010 * smooth(hip + .15, hip, X.v[:, 1]))[:, None]
    bd[:, 1] -= .10 * smooth(hip + .20, hip, bd[:, 1])
    # hang straight from the belly
    zf = bd[:, 2] > h.J["l-shoulder"][2]
    yb0 = h.J["spine-3"][1]
    for f_, sg in ((zf, 1), (~zf, -1)):
        z = bd[f_, 2] * sg; yy = bd[f_, 1]; zz = z.copy()
        o = np.argsort(-yy); cm = np.maximum.accumulate(z[o]); lim = np.empty_like(z); lim[o] = cm
        k = smooth(yb0 + .05, yb0 - .10, yy) * .8; bd[f_, 2] = sg * (z + np.maximum(lim - .018 * (np.abs(bd[f_, 0]) / .15) ** 2 - z, 0) * k)
    bd = geo.even_edges(outside(geo.relax(bd, X.F, 3), d, s.F, .011, 9), X.F, 25)
    bd = geo.even_edges(outside(bd, d, s.F, .010, 9), X.F, 4)
    br, brr = seal(X, q.v, bd, .010, .004)
    g2 = Garment(h, "bib"); W2 = hem_weights(br.v, br.M @ h.W, d, s.F, W, hip + .32, hip + .20)
    c2 = np.array([brr[f].mean(0) for f in br.F]); g2.add(br.v, br.F, W2, brr, panel=(c2[:, 2] > h.J["l-shoulder"][2] - .005) * 1, id=0)
    be = [q.v[l] for l in geo.boundary(X.F)]; cad = marks.word("CADDIE")
    zc = h.J["l-shoulder"][2]; sh = h.J["l-shoulder"][1]

    def paint_bib(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; fr = z > zc
        ed = edge_dist(P, be)
        c = np.broadcast_to(green, P.shape).copy(); c = mix(c, white, smooth(.0135, .0125, ed)); c = mix(c, dark, smooth(.0012, .0006, np.abs(ed - .015)))
        h1 = .00012 * np.sin((x + y) * 2200) * np.sin((x - y) * 2200) + cloth_folds(P, .7) - .0009 * smooth(.0014, .0004, np.abs(ed - .0128))
        w = .20; u = np.where(fr, x, -x) / w + .5; v = (y - (sh - .115)) / (w * 192 / 1024) + .5
        c, a = marks.stamp(c, marks.mask_img(cad, white), u, v); h1 = h1 + .0004 * a
        cy = np.where(fr, sh - .205, sh - .225); k = np.where(fr, .030, .062); r = np.hypot(x, y - cy) / k; th = np.arctan2(y - cy, x)
        sw = smooth(1.02, .97, r) * smooth(-.15, .1, np.sin(th * 3 + r * 3.4)) * smooth(.1, .14, r); c = mix(c, gold, sw)
        c = mix(c, white, smooth(.06, .035, np.abs(r - 1.18)))
        yp = hip + .005; pk = np.maximum(np.abs(x) - .085, np.abs(y - yp) - .048); po = fr * smooth(.0012, .0004, np.abs(pk)); c = c * (1 - .35 * po)[..., None]; h1 = h1 - .0012 * po
        c = np.where((fr & (np.abs(x) < .085) & (np.abs(y - yp - .041) < .004))[..., None], white, c)
        return c * (1 + .05 * fbm(P * 10, 3, 6))[..., None], h1
    pt = paint_trousers(h, white, yw + .03, hem, .25, crease=False, seam=white * .72)

    def paint_s(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; fr = N[..., 2] > 0
        c, h1 = pt(P, N, i, A); up = y > yw - .02
        c0 = np.broadcast_to(white, P.shape) * (1 + .05 * fbm(P * 9, 3, 6))[..., None]; h0 = .00005 * np.sin((x + z + y) * 2600) + cloth_folds(P, 1.1, 5)
        ta = A["arm"]
        for q2 in (np.where(fr & (np.abs(x) < .05), np.abs(np.abs(x) - .013), 1), np.abs(ta - La + .055) + (ta < .3), np.where((np.abs(x) > .1) & (y > sh - .3), np.abs(ta - .015), 1)):
            c0 = c0 * (1 - .24 * smooth(.0015, .0004, q2))[..., None]; h0 = h0 - .0011 * smooth(.0016, .0004, q2)
        zp = fr & (np.abs(x) < .0028); c0 = np.where(zp[..., None], rgb("a8a89f"), c0); h0 = np.where(zp, .0012 * np.sin(y * 1500), h0)
        c = np.where(up[..., None], c0, c); h1 = np.where(up, h0, h1)
        wb = np.abs(y - yw) < .018; hw2 = np.abs(np.abs(y - yw) - .018); c = c * (1 - .22 * smooth(.0014, .0004, hw2) * (ta < .3))[..., None]; h1 = h1 + .0008 * wb * (ta < .3)
        ed2, d2 = P[..., 1] - 5, P[..., 0]; col = np.broadcast_to(white, P.shape) * (1 - .22 * smooth(.0014, .0006, np.abs(np.minimum(ed2, d2 + .002) - .006)))[..., None]
        return np.where((i == 2)[..., None], col, c), np.where(i == 2, 0, h1)
    D.hide(fs(h.v, D.base_w(*ARM)), .022, arms=True)
    # cap
    g3 = Garment(h, "hat")
    for V, G, A0, k in flat_cap(h, sk, h.J["l-eye"][1] + .082, sk.C[1] + .040): 
        uv = None if k in (0, 3) else [np.stack([A0[f][:, 0] / 57 * .13, A0[f][:, 1] * .055], 1) for f in G]
        pan = None if k else (V[np.array([f[0] for f in G])][:, 1] > sk.top + .002) * 1
        g3.add(V, G, rigid(h, len(V)), A0 if k in (1, 2) else V, panel=pan, uv=uv, ft=G if uv else None, id=k)

    def paint_cap(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]
        s1 = np.where(i == 1, P[..., 0] * .0022, x); s2 = np.where(i == 1, P[..., 1] * .055, z + y * .6)
        base, lt, dk = rgb("7a6a52"), rgb("a89675"), rgb("463b2d")
        tw = np.sin(s1 * 900 + np.sign(np.sin(s2 * 420)) * s2 * 900)
        c = mix(np.broadcast_to(base, P.shape), lt, .5 * smooth(-.2, .6, tw)); c = mix(c, dk, .35 * smooth(.4, .9, noise(P * 500, 2)))
        for q3, k in ((s1, rgb("8a3b2a")), (s2, rgb("2f4a3a"))): c = mix(c, k, .55 * smooth(.0016, .0006, np.abs((q3 % .030) - .015)))
        sm = np.where(i == 0, np.abs(x), 1); c = c * (1 - .35 * smooth(.0016, .0004, sm))[..., None]
        c = np.where((i == 2)[..., None], dk, c); c = np.where((i == 3)[..., None], base * .9, c)
        return c, .0004 * tw - .0012 * smooth(.0018, .0004, sm) + np.where(i == 0, .002 * fbm(P * 24, 2, 3), 0)
    sh_ = footwear(D, "low", sock=(-.005, .09), sole=.024, ease=.008, wide=.008, paint=golf_shoe(rgb("8d6b45"), rgb("6d4f30"), rgb("3c2d1f"), white * .95, sole=rgb("efe6d2")), rough=.65)
    D.thin = dict(shoes=.6, overalls=.62, bib=.7); D.clear = {"overalls": ("bib",)}
    h.extra = [lambda h, D: [hair.moustache(h, sp["hair"])]]
    hair_pad(H, h)
    return h, D, H, dict(overalls=(g, paint_s, 2048), bib=(g2, paint_bib, 1024), hat=(g3, paint_cap, 512), shoes=sh_)
