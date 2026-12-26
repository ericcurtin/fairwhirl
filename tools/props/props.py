# SPDX-License-Identifier: Apache-2.0
"""Builds the golf props. Usage: blender -b -P props.py -- <tex dir> <out dir> [names...]
Clubs: grip end at the origin, shaft along glTF -Y, target +X, toe towards +Z, right-handed."""
import sys, os, math, json
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, os.path.join(HERE, "..", "village"))
import bpy, kit
from kit import *

ARG = sys.argv[sys.argv.index("--") + 1:]; TEXD, OUT, ONLY = ARG[0].rstrip("/") + "/", ARG[1].rstrip("/") + "/", ARG[2:]
kit.TEX = TEXD; P = {}
def piece(f): P[f.__name__] = f; return f

# name: (colour, roughness, metal, colour map, normal map, extra)
PM = {"steel": ("d5d8dc", .22, 1), "satin": ("b9bdc3", .38, 1), "darksteel": ("55595f", .35, 1), "gunmetal": ("3a3e46", .4, .9), "raw": ("c9b79a", .42, 1), "navy": ("1b2d58", .28, .15), "coral": ("f06852", .4, 0), "white": ("faf8f2", .45, 0), "black": ("16171a", .55, 0), "rubber": ("1c1d20", .85, 0), "cream": ("f4e8d0", .6, 0), "gold": ("d8a94a", .3, 1), "iron": ("2a2d31", .5, .6), "clay": ("c9693f", .8, 0), "sky": ("60b2d6", .5, 0), "sun": ("f7c148", .5, 0), "red": ("d8372e", .4, 0), "green": ("2f7d57", .5, 0), "leather": ("a5683c", .6, 0), "hull": ("fbfaf5", .22, 0), "hullblue": ("2b6fb0", .3, 0), "deck": ("d9b483", .6, 0), "glassdark": ("1a2630", .08, .2), "seat": ("f1e4cc", .6, 0), "grey": ("8d9298", .6, 0), "fabnavy": ("1b2d58", .8, 0, None, "fabric_n"), "fabwhite": ("faf8f2", .8, 0, None, "fabric_n"), "fabcoral": ("f06852", .8, 0, None, "fabric_n"), "gull": ("fbfbf8", .7, 0), "gullgrey": ("a9b4bf", .7, 0), "beak": ("f4b23c", .5, 0), "sand": ("ecd9ae", .95, 0), "pennant": ("f06852", .75, 0, None, None, "ds"), "dirt": ("3c2c20", .95, 0),
      "face": (None, .34, 1, "face_c", "face_n"), "facewood": (None, .42, .25, "face_wood"), "grip": (None, .75, 0, "grip_c", "grip_n"), "ball": (None, .28, 0, "ball_c", "ball_n"), "bag": (None, .7, 0, "bag_c", "fabric_n"), "mark": (None, .5, 0, "mark"), "marknavy": (None, .5, 0, "mark_navy"), "flag": (None, .75, 0, "flag_c", None, "ds"), "wood": (None, .55, 0, "wood_c"), "teak": (None, .6, 0, "teak_c"), "sailw": (None, .7, 0, "sail_white", None, "ds"), "sailc": (None, .7, 0, "sail_coral", None, "ds"), "sailb": (None, .7, 0, "sail_blue", None, "ds"), "balloon": (None, .55, 0, "balloon", None, "ds"), "towel": (None, .9, 0, "towel"), "rope": (None, .85, 0, "rope"), "wicker": (None, .8, 0, "wicker"), "phone": (None, .1, 0, "phone"), "board": ("f3e7cf", .7, 0)}
def pm(k):
    c, r, m, *x = PM[k]; x += [None] * (3 - len(x))
    return kit.material(k, x[0] and x[0] + ".jpg", lin(c) if c else None, x[1] and x[1] + ".jpg", rough=r, metal=m, ds=x[2] == "ds")
kit.CUSTOM.update({k: (lambda k=k: pm(k)) for k in PM})

def grid(g, rows, mat, closed=False, uv=None, sharp=None, flip=False, cap0=None, cap1=None):
    """Skin over rows of points with averaged normals. mat may be f(i, j). uv is f(i, j)."""
    R_ = [[V(p) for p in r] for r in rows]; n, m = len(R_), len(R_[0]); mm = m if closed else m - 1; fn = {}
    for i in range(n - 1):
        for j in range(mm):
            q = [R_[i][j], R_[i][(j + 1) % m], R_[i + 1][(j + 1) % m], R_[i + 1][j]]; fn[i, j] = Geo.normal(q) * (Geo.area(q) if hasattr(Geo, "area") else 1)
    def nr(i, j, fi, fj):
        t = V((0, 0, 0)); me = fn[fi, fj]
        for a in (i - 1, i):
            for b in (j - 1, j):
                k = (a, b % m if closed else b)
                if k in fn and (sharp is None or fn[k].dot(me) > math.cos(math.radians(sharp))): t += fn[k]
        return t.normalized() if t.length > 1e-9 else me
    for i in range(n - 1):
        for j in range(mm):
            k = (j + 1) % m; q = [R_[i][j], R_[i][k], R_[i + 1][k], R_[i + 1][j]]; nn = [nr(i, j, i, j), nr(i, j + 1, i, j), nr(i + 1, j + 1, i, j), nr(i + 1, j, i, j)]
            if not closed: pass
            u = [uv(i, j), uv(i, j + 1), uv(i + 1, j + 1), uv(i + 1, j)] if uv else [(.1, .1), (.9, .1), (.9, .9), (.1, .9)]; mt = mat(i, j) if callable(mat) else mat
            keep = [a for a in range(4) if (q[a] - q[a - 1]).length > 1e-7]
            if len(keep) < 3: continue
            q, nn, u = [q[a] for a in keep], [nn[a] for a in keep], [u[a] for a in keep]
            if flip: q, nn, u = q[::-1], [-x for x in nn[::-1]], u[::-1]
            g.poly(q, mt, u, nn)
    if cap0: g.poly(R_[0][::-1] if not flip else R_[0], cap0)
    if cap1: g.poly(R_[-1] if not flip else R_[-1][::-1], cap1)
def spline(P_, n=5):
    """Smooth curve through points."""
    P_ = [V(p) for p in P_]; out = []
    for i in range(len(P_) - 1):
        a, b, c, d = P_[max(i - 1, 0)], P_[i], P_[i + 1], P_[min(i + 2, len(P_) - 1)]
        for k in range(n): t = k / n; out.append(.5 * ((2 * b) + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3))
    return out + [P_[-1]]
def sup(t, e): c, s = math.cos(t), math.sin(t); return math.copysign(abs(c) ** (2 / e), c), math.copysign(abs(s) ** (2 / e), s)
def soft(g, c, h, mat, e=4, seg=20, rings=5, m2=None):
    """Rounded box from superellipse rings. c centre, h half sizes."""
    rows = []
    for i in range(rings * 2):
        a = -pi / 2 + pi * i / (rings * 2 - 1); r, z = sup(a, e); rows.append([V(c) + V((h[0] * r * sup(2 * pi * j / seg, e)[0], h[1] * r * sup(2 * pi * j / seg, e)[1], h[2] * z)) for j in range(seg)])
    grid(g, rows, mat, True)
def pin(g, c, n, r, mat="mark", up=(0, 0, 1)):
    """Round badge with the mark."""
    c, n = V(c), V(n).normalized(); u = V(up).cross(n).normalized(); w = n.cross(u); k = 20; g.poly([c + (u * math.cos(2 * pi * i / k) + w * math.sin(2 * pi * i / k)) * r for i in range(k)], mat, [(.5 + .48 * math.cos(2 * pi * i / k), .5 + .48 * math.sin(2 * pi * i / k)) for i in range(k)], [n] * k)

# ---------- clubs ----------
def shaft(g, L, kind, tip=.0045, end=.06, grip=.27):
    """Grip, shaft and ferrule along -Z, stopping end metres above the ground crossing."""
    k = 14; gz = [(0, .0), (.0128, 0), (.0136, -.003), (.0136, -.008), (.0128, -.013), (.0122, -.05), (.0112, -.14), (.0098, -grip + .004), (.0092, -grip)]
    g.lathe(gz[::-1], k, "grip", uvs=[4.4 - 1.1 * i / 2 for i in range(len(gz))][::-1], sharp=50) if False else None
    rows = [[(r * math.sin(2 * pi * j / k), -r * math.cos(2 * pi * j / k), z) for j in range(k)] for r, z in gz[::-1]]; vv = [-z * 24 for _, z in gz[::-1]]; grid(g, rows, "grip", True, lambda i, j: (j / k * 2, vv[i]), 60)
    g.lathe([(.0102, -grip + .006), (.0102, -grip + .001), (.0095, -grip)][::-1], k, "coral", sharp=30); g.poly([(.0055 * math.cos(2 * pi * i / 12), .0055 * math.sin(2 * pi * i / 12), .0004) for i in range(12)], "coral")
    z0, z1 = -grip, -(L - end); rb = .0076
    if kind == "steel":
        n = 11; pr = []
        for i in range(n): r = rb + (tip - rb) * (i / (n - 1)) ** .9; za = z0 + (z1 - z0) * i / n; zb = z0 + (z1 - z0) * (i + 1) / n; pr += [(r, za), (r, zb)]
        g.lathe(pr[::-1], 10, "steel", sharp=20)
    else:
        zz = [(z0, "white"), (z0 - .035, "coral"), (z0 - .042, "white"), (z0 - .05, kind), (z1 + .16, "coral"), (z1 + .15, "white"), (z1 + .14, "gunmetal"), (z1, None)]
        for (a, m), (b, _) in zip(zz, zz[1:]): f = lambda z: rb + (tip - rb) * (z0 - z) / (z0 - z1); g.lathe([(f(b), b), (f(a), a)], 10, m)
    g.lathe([(tip * .9, z1 - .004), (.0074, z1 - .004), (.0074, z1 + .012), (.0058, z1 + .022), (tip, z1 + .024)], 14, "black", sharp=50); g.lathe([(.0072, z1 + .0072), (.0080, z1 + .0077), (.0080, z1 + .0108), (.0072, z1 + .0113)], 14, "coral", sharp=30)
def head(g, L, lie): return g.push(T(0, 0, -L) @ R(pi / 2 - math.radians(lie), "X"))    # head frame: ground at z = 0, toe -y, target +x
def hosel_pts(lie, a, b, off=0): c, s = math.cos(math.radians(lie)), math.sin(math.radians(lie)); return [(off, c * t, s * t) for t in (a, b)]
def wood_head(g, W, D, H, loft, lie, crown="navy", hy=0.0, adj=True):
    """Driver, fairway wood and hybrid heads."""
    lf = math.tan(math.radians(loft)); n = 36; m = 20; yc = -W * .5 + .030; rows = []; faceh = H * (.93 if hy == 0 else .9); x0 = .012
    for i in range(m + 1):
        t = i / m; u = .25 * t + .75 * (1 - (1 - t) ** 2.1); k = .27
        w = .86 + .14 * math.sin(min(u / k, 1) * pi / 2) if u < k else (max(0, 1 - ((u - k) / (1 - k)) ** 2.5)) ** (1 / 2.2)
        zt = faceh + (H - faceh) * math.sin(min(u / .22, 1) * pi / 2) if u < .22 else H - (H * .62) * ((u - .22) / .78) ** 2.0; zb = .004 * (1 - min(u / .15, 1)) + H * .30 * max(0, (u - .35) / .65) ** 1.8
        zm = zb + (zt - zb) * (.46 + .1 * u); r = []
        for j in range(n):
            c, s = sup(2 * pi * j / n, 2.35); toe = c < 0; ww = W * .5 * w * (1.03 if toe else .95); z = zm + (zt - zm if s > 0 else zm - zb) * s * (1 - .10 * max(0, c) ** 2 * (1 - u)); y = yc + c * ww
            bulge = -((y - yc) ** 2) / (2 * .30) * (1 - u); x = x0 - lf * (z - H * .45) * (1 - min(u * 3, 1)) + bulge - D * u; r.append((x, y, z))
        rows.append(r)
    mat = lambda i, j: ("gunmetal" if i < 1 else crown if j < n / 2 else "satin" if i < m * .8 else "coral") if not hy else ("gunmetal" if i < 1 else crown if j < n / 2 else "satin")
    grid(g, rows, mat, True, flip=True)
    # face: small rounded rim, then the hitting area
    c0 = V((0, 0, 0)); f = [V(p) for p in rows[0]]; cen = sum(f, c0) / n; nf = V((math.cos(math.radians(loft)), 0, math.sin(math.radians(loft))))
    rim = [p.lerp(cen, .05) + nf * .0016 for p in f]; mid = [p.lerp(cen, .5) + nf * .0030 for p in f]; grid(g, [f, rim], "gunmetal", True); fu = lambda p: (.5 - (p.y - yc) / W, (p.z - .0) / H)
    for a, b in ((rim, mid),):
        for j in range(n): k = (j + 1) % n; q = [a[j], a[k], b[k], b[j]]; g.poly(q, "facewood", [fu(p) for p in q], [nf] * 4)
    q = mid; g.poly(q, "facewood", [fu(p) for p in q], [nf] * n)
    # crown line and alignment mark
    zc = lambda x: max(p[2] for r in rows for p in r if abs(p[0] - x) < D * .07) + .0006
    for s in (-1, 1): a = [(-.012, yc + s * .012), (-.012, yc + s * .0095), (-.004, yc), (-.001, yc)]; q = [V((x, y, zc(x))) for x, y in a]; g.poly(q if s > 0 else q[::-1], "white", nrm=[V((0, 0, 1))] * 4)
    # sole: weight port, coral rail, badge
    zs = min(p[2] for r in rows for p in r)
    with g.push(T(-D * .30, yc, zs + .0002) @ R(pi, "X")): g.lathe([(D * .20, -.004), (D * .19, .0008), (0, .0008)], 20, "gunmetal", sharp=30); pin(g, (0, 0, .0011), (0, 0, 1), D * .15, "marknavy", (1, 0, 0))
    a, b = hosel_pts(lie, .026, .062 if not hy else .06); g.path([a, V(a).lerp(V(b), .4), V(a).lerp(V(b), .75), b], .0072, crown, 14, False, [.0125, .0100, .0080, .0072]); return V((x0 + .002, yc, H * .5))
def iron_head(g, loft, lie, Lh=.078, toe=.058, heel=.030, sole=.019, topl=.0055, fin="steel", acc="coral", cav=True):
    a = math.radians(loft); fx, fz = -math.sin(a), math.cos(a); nf = V((math.cos(a), 0, math.sin(a))); y0 = .0075; out = []
    def arc(cx, cy, r, t0, t1, n): return [(cx + r * math.cos(t0 + (t1 - t0) * i / n), cy + r * math.sin(t0 + (t1 - t0) * i / n)) for i in range(n + 1)]
    # outline as (s towards the toe, h up the face)
    top = toe; hh = heel; ctl = [(-.001, .009), (.007, .0026), (.020, .0006), (.036, .0), (.052, .0014), (.066, .0068), (Lh - .0045, .0165), (Lh, .030), (Lh - .0022, top * .70), (Lh - .0085, top * .92), (Lh - .018, top), (Lh - .032, top - .0040), (.026, hh + .0055), (.012, hh), (.003, hh - .005), (-.003, .019)]; pts = []
    for i in range(len(ctl)):                           # smooth closed curve through the control points
        p0, p1, p2, p3 = (ctl[(i + k) % len(ctl)] for k in (-1, 0, 1, 2))
        for t in (0, 1 / 3, 2 / 3): pts.append(tuple(.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3) for a, b, c, d in zip(p0, p1, p2, p3)))
    n = len(pts); S0 = V((.0085 + math.sin(a) * .023, y0, .0)); f = lambda s, h, d: S0 + V((fx * h, -s, fz * h)) - nf * d
    cs, ch = Lh * .5, top * .42; ins = lambda p, k: (p[0] + (cs - p[0]) * k, p[1] + (ch - p[1]) * k); th = lambda h: topl + (sole - topl) * max(0, 1 - h / (top * .62)) ** 1.35
    face = [f(*ins(p, .025), 0) for p in pts]; edge = [f(*p, .0012) for p in pts]; back = [f(p[0], p[1], th(p[1])) for p in pts]; low = min(p.z for p in back); back = [p + V((0, 0, max(0, .0004 - p.z))) for p in back]
    back2 = [f(*ins(p, .03), th(p[1]) + .0008) for p in pts]; b3 = [f(*ins(p, .15 if cav else .2), th(p[1]) + .0008) for p in pts]; b4 = [f(*ins(p, .22 if cav else .3), min(th(p[1]), .0042) if cav else th(p[1]) + .0008) for p in pts]
    up = lambda q: [p + V((0, 0, max(0, .0006 - p.z))) for p in q]; back2, b3, b4 = up(back2), up(b3), up(b4)       # nothing below the sole
    uvf = lambda p: (.06 + p[0] / .090, .05 + p[1] / .060 * .82)
    g.poly([p for p in face][::-1], "face", [uvf(ins(p, .025)) for p in pts][::-1], [nf] * n); grid(g, [face, edge, back, back2, b3], fin, True, flip=False, sharp=48); grid(g, [b3, b4], fin if not cav else "darksteel", True, sharp=30)
    g.poly(b4, "darksteel" if cav else fin)
    if cav:                                             # accent bar and badge in the cavity
        for (s0, s1, h0, h1, m, d) in ((.016, Lh - .018, top * .30, top * .36, acc, .0052), (.016, Lh - .018, top * .25, top * .28, "white", .0050)): q = [f(s0, h0, d), f(s1, h0, d), f(s1, h1, d), f(s0, h1, d)]; g.poly(q, m, nrm=[-nf] * 4)
        pin(g, f(Lh * .55, top * .52, .0053), -nf, .0075, "marknavy", (0, 0, 1))
    else: pin(g, f(Lh * .55, top * .40, th(top * .40) + .0016), -nf, .009, "marknavy", (0, 0, 1))
    A, B = hosel_pts(lie, .010, .075, .0015); A, B = V(A), V(B); g.path([A + V((.0, -.003, 0)), A.lerp(B, .06) + V((0, -.002, 0)), A.lerp(B, .16) + V((0, -.001, 0)), A.lerp(B, .32), A.lerp(B, .55), B], .0066, fin, 16, True, [.0035, .0066, .0082, .0074, .0067, .0066]); return f(Lh * .5, top * .38, 0)

def mark_node(p, M): e = bpy.data.objects.new("face_centre", None); e.location = M @ p; bpy.context.scene.collection.objects.link(e); return e
def club(name, L, lie, fn, kind, end):
    def b(g):
        shaft(g, L, kind, end=end)
        with head(g, L, lie): c = fn(g); M = g.m[-1].copy()
        return [mark_node(c, M)]
    P[name] = b
club("club_driver_v3", 1.03, 50, lambda g: wood_head(g, .122, .112, .060, 10, 50), "navy", .062)
club("club_wood_v3", .99, 52.5, lambda g: wood_head(g, .104, .086, .040, 15, 52.5), "navy", .058)
club("club_hybrid_v2", .98, 54, lambda g: wood_head(g, .100, .062, .038, 21, 54, hy=1), "navy", .057)
club("club_iron_v2", .93, 57.5, lambda g: iron_head(g, 33, 57.5), "steel", .07)
club("club_wedge_v2", .89, 59.5, lambda g: iron_head(g, 56, 59.5, .079, .061, .034, .023, .0055, "raw", "navy", False), "steel", .07)
@piece
def club_putter_v2(g):
    L, lie = .85, 69; shaft(g, L, "white", end=.125, tip=.0045, grip=.28)
    with head(g, L, lie):
        W, H = .108, .0255; y1 = .024; yc = y1 - W / 2; xf = .006; lf = math.tan(math.radians(3)); n = 44; dd = .072
        # mallet outline seen from above, front edge straight
        ol = [(xf, y1 - .003), (xf - .003, y1)] + [(xf - .012 - (dd - .012) * abs(math.sin(t)) ** .8, yc + W / 2 * math.copysign(abs(math.cos(t)) ** .62, math.cos(t))) for t in (pi * i / 24 for i in range(25))] + [(xf - .003, yc - W / 2), (xf, yc - W / 2 + .003)]
        cx, cy = xf - dd * .42, yc; ins = lambda p, k: (p[0] + (cx - p[0]) * k, p[1] + (cy - p[1]) * k); hgt = lambda x: H - .006 * max(0, (xf - .02 - x) / dd)
        r = lambda k, zf: [(ins(p, k)[0] - (lf * zf(p) if p[0] > xf - .004 else 0), ins(p, k)[1], zf(p)) for p in ol]
        rows = [r(.10, lambda p: .0012), r(.03, lambda p: .0016), r(0, lambda p: .004), r(0, lambda p: hgt(p[0]) - .0025), r(.03, lambda p: hgt(p[0])), r(.30, lambda p: hgt(p[0]) if p[0] > xf - .02 else hgt(p[0])), r(.36, lambda p: hgt(p[0]) - .005 if True else 0), r(.99, lambda p: H - .0075)]
        grid(g, rows, lambda i, j: "satin" if i < 2 else "navy" if i < 5 else "gunmetal", True, sharp=40, flip=False); g.poly([V(p) for p in rows[0]][::-1], "satin")
        q = [(xf + .0006 - lf * .004, y1 - .006, .004), (xf + .0006 - lf * .004, y1 - W + .006, .004), (xf + .0006 - lf * (H - .004), y1 - W + .006, H - .004), (xf + .0006 - lf * (H - .004), y1 - .006, H - .004)]; g.poly(q[::-1], "face", [(.95, .4), (.05, .4), (.05, .9), (.95, .9)][::-1])
        for y, w, m in ((yc, .0022, "white"), (yc - .0165, .0011, "coral"), (yc + .0165, .0011, "coral")): g.box(xf - dd * .82, y - w / 2, H - .0085, xf - .003, y + w / 2, H - .0052 if m == "coral" else H + .0004, m)
        with g.push(T(xf - dd * .45, yc, .001) @ R(pi, "X")): pin(g, (0, 0, .0004), (0, 0, 1), .016, "marknavy", (1, 0, 0))
        a, b = [V(p) for p in hosel_pts(lie, .118, .150)]; ax = (b - a).normalized(); pts = [V((-.014, .0085, H - .004)), V((-.014, .0085, H + .016)), V((-.0135, .0095, H + .030)), V((-.008, .017, .078)), a - ax * .010, a, b]; pts = spline(pts, 5); g.path(pts, .0048, "steel", 12, False); return [mark_node(V((xf, yc, H * .5)), g.m[-1].copy())]
@piece
def putter_stick_v2(g):                                 # hockey stick cut down to a putter: wood, tape, a low curved blade the ball shows over
    L, lie = .90, 66; w, d = .0145, .0105
    def ring(c, x, y, a=w, b=d, e=4.5, k=16): return [V(c) + x * sup(2 * pi * j / k, e)[0] * a + y * sup(2 * pi * j / k, e)[1] * b for j in range(k)]
    X, Y = V((1, 0, 0)), V((0, 1, 0)); uv = lambda s: (lambda i, j: (i * s, j / 16))
    # the wide side of the shaft lies along the blade, the thin side faces the target
    Z = lambda zs, a=d, b=w: [ring((0, 0, z), X, Y, a, b) for z in zs]
    grid(g, Z([-L + .13, -.70, -.5, -.30]), "wood", True, uv(.9)); grid(g, Z([-.50, -.494], d + .0004, w + .0004), "navy", True, sharp=30); grid(g, Z([-.62, -.52], d + .0004, w + .0004), "coral", True)
    tz = [-.31 + i * .01 for i in range(31)]; rows = []
    for i, z in enumerate(tz): k = .0012 + .0006 * (i % 2); rows.append(ring((0, 0, z), X, Y, d + k, w + k))
    grid(g, rows, "fabwhite", True, lambda i, j: (i * .1, j / 16)); kn = [(-.012, .004), (-.008, .0062), (-.002, .0066), (.002, .005), (.004, .0)]; grid(g, [ring((0, 0, z - .004), X, Y, max(d + k, .001) if k else .001, max(w + k, .001) if k else .001) for z, k in kn], "fabwhite", True)
    with head(g, L, lie):
        c, s = math.cos(math.radians(lie)), math.sin(math.radians(lie)); ax = V((0, c, s)); side = V((0, s, -c)); rows, mats = [], []
        path = [(ax * .135, ax, .0145, .0105)] + [(ax * .10, ax, .0150, .0100), (ax * .075 + V((0, -.001, 0)), (ax + V((0, .25, 0))).normalized(), .0165, .0092), (V((0, .008, .031)), V((0, .8, .55)).normalized(), .0180, .0082), (V((0, -.018, .0200)), V((0, 1, .12)).normalized(), .0185, .0075)]
        n = 10
        for i in range(1, n + 1): t = i / n; path.append((V((.020 * t ** 2.2, -.018 - .205 * t, .0195 + .001 * t)), V((-.16 * t, 1, 0)).normalized(), .0185 + .0005 * t - (.006 * max(0, t - .85) / .15) ** 1, .0068 - .001 * t))
        path.append((V((.0212, -.2275, .0205)), V((-.16, 1, 0)).normalized(), .008, .003))
        cr = lambda a, b, c, d, t: .5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3); fine = []
        for i in range(5):                              # round off the bend
            q = [path[max(i - 1, 0)], path[i], path[i + 1], path[i + 2]]
            for t in (0, 1 / 3, 2 / 3): fine.append((cr(*[k[0] for k in q], t), cr(*[k[1] for k in q], t).normalized(), cr(*[k[2] for k in q], t), cr(*[k[3] for k in q], t)))
        path = fine + path[5:]
        for p, t, hw, th in path: up = V((1, 0, 0)).cross(t).normalized(); up = -up if up.z < 0 and abs(t.y) > .5 else up; x = t.cross(up).normalized(); x = -x if x.x < 0 else x; up = up if (x.cross(up)).dot(t) > 0 else up; rows.append([p + x * sup(2 * pi * j / 20, 4)[0] * th + up * sup(2 * pi * j / 20, 4)[1] * hw for j in range(20)])
        m = len(rows); e = Geo.normal([rows[0][0], rows[0][1], rows[1][1], rows[1][0]]).dot(rows[0][0] - path[0][0]) < 0
        grid(g, rows, lambda i, j: "wood" if i < 16 or i > 23 else "black", True, lambda i, j: (i * .16, j / 20), flip=e, cap1="wood")
        rows2 = []
        for i in range(16, 24):                         # black tape wound round the blade
            for q in (0, .5):
                a, b = rows[i], rows[min(i + 1, m - 1)]; cc = path[i][0].lerp(path[min(i + 1, m - 1)][0], q); rows2.append([pa.lerp(pb, q) + (pa.lerp(pb, q) - cc) * (.03 + (.03 if q else 0)) + V((math.copysign(.0008, (pa - cc).x), 0, 0)) for pa, pb in zip(a, b)])
        grid(g, rows2[:-2], "rubber", True, flip=e); return [mark_node(V((.008, -.12, .020)), g.m[-1].copy())]

# ---------- small golf things ----------
@piece
def ball(g):
    r = .02135; n, m = 32, 17
    rows = [[(r * math.cos(a) * math.sin(2 * pi * j / n), -r * math.cos(a) * math.cos(2 * pi * j / n), r * math.sin(a)) for j in range(n + 1)] for a in (-pi / 2 + pi * i / (m - 1) for i in range(m))]
    for i in range(m - 1):
        for j in range(n):
            q = [V(rows[i][j]), V(rows[i][j + 1]), V(rows[i + 1][j + 1]), V(rows[i + 1][j])]; u = [(j / n, i / (m - 1)), ((j + 1) / n, i / (m - 1)), ((j + 1) / n, (i + 1) / (m - 1)), (j / n, (i + 1) / (m - 1))]
            if i == 0: q, u = q[1:], [((j + .5) / n, 0) if False else u[1], u[2], u[3]]; 
            elif i == m - 2: q, u = q[:3], u[:3]
            g.poly(q, "ball", u, [p.normalized() for p in q])
@piece
def tee(g): g.lathe([(0, -.045), (.0016, -.036), (.0021, -.028), (.0021, .010), (.0028, .018), (.0052, .0225), (.0056, .0245), (.0048, .0248), (0, .0228)], 12, "coral", sharp=60); g.lathe([(.00225, .004), (.00225, .008)], 12, "white")
@piece
def flagstick(g):
    H = 2.13; g.lathe([(.0095, -.10), (.0095, .0), (.0075, .02), (.0065, H - .02), (.0065, H)], 12, "white"); g.lathe([(.0068, 1.28), (.0068, 1.44)], 12, "coral"); g.lathe([(.0072, .55), (.0072, .71)], 12, "coral"); g.lathe([(.006, H), (.013, H + .008), (.016, H + .02), (.011, H + .032), (0, H + .037)], 12, "gold", sharp=70)
    r = .054; n = 32; g.lathe([(r, 0), (r, -.0)], n, "white") if False else None
    rows = [[(q * math.sin(2 * pi * j / n), -q * math.cos(2 * pi * j / n), z) for j in range(n)] for q, z in ((r + .0015, .001), (r, .001), (r, -.025))]; grid(g, rows, "white", True, sharp=30, flip=True); rows = [[(q * math.sin(2 * pi * j / n), -q * math.cos(2 * pi * j / n), z) for j in range(n)] for q, z in ((r, -.025), (r - .001, -.105), (.02, -.105))]; grid(g, rows, "cream", True, sharp=30, flip=True); g.lathe([(.02, -.105), (.02, -.09), (.0095, -.09)], 16, "white", sharp=20)
    f = Geo(); f.push(T()); nx, ny, W, HH = 18, 12, .52, .36; pt = lambda i, j: V((W * i / nx, .012 * math.sin(i / nx * 7) * (i / nx), HH * j / ny))
    grid(f, [[pt(i, j) for i in range(nx + 1)] for j in range(ny + 1)], "flag", False, lambda j, i: (i / nx, j / ny)); ob = mesh("flag", f.p, ground=False, rays=4); ob.location = (.007, 0, H - .03 - HH); return [ob]
@piece
def tee_marker(g):
    g.lathe([(.075, 0), (.078, .008), (.07, .016), (.03, .022), (.02, .035)], 24, "navy", sharp=40); rows = [[(.062 * math.cos(a) * math.sin(2 * pi * j / 24), -.062 * math.cos(a) * math.cos(2 * pi * j / 24), .092 + .062 * math.sin(a)) for j in range(24)] for a in (-pi / 2 + pi * i / 14 for i in range(15))]; grid(g, rows, lambda i, j: "white" if 6 <= i <= 7 else "coral", True); g.tube((0, 0, -.1), (0, 0, .01), .005, "steel", 6)
    pin(g, (0, 0, .1548), (0, 0, 1), .026, "marknavy", (0, 1, 0))
def bag_ring(z, a, b, e=2.6, n=36, cy=0): return [(a * sup(2 * pi * j / n - pi / 2, e)[0], cy + b * sup(2 * pi * j / n - pi / 2, e)[1], z) for j in range(n)]
def headcover(g, c, d, s=1, mats=("navy", "white", "coral")):
    """Knitted cover along direction d."""
    q = V(d).to_track_quat("Z", "Y").to_matrix().to_4x4(); m0, m1, m2 = ("fab" + m for m in mats)
    with g.push(Matrix.Translation(V(c)) @ q @ S(s)): g.lathe([(.022, 0), (.024, .05), (.028, .10)], 14, m1); g.lathe([(.028, .10), (.045, .13), (.054, .165)], 14, m0, sharp=60); g.lathe([(.054, .165), (.053, .185)], 14, m2); g.lathe([(.053, .185), (.044, .215), (.022, .235), (0, .24)], 14, m0, sharp=60); soft(g, (0, 0, .255), (.022, .022, .022), m1, 2, 10, 4)
@piece
def golf_bag(g):                                        # staff bag standing upright, front (pockets) towards +z
    n = 36; prof = [(0, .150, .128), (.02, .158, .136), (.05, .155, .134), (.25, .138, .122), (.55, .134, .118), (.78, .142, .126), (.86, .150, .134)]; rows = [bag_ring(z, a, b) for z, a, b in prof]
    rows = [r + [r[0]] for r in rows]; grid(g, rows, "bag", False, lambda i, j: ((j / n + .5) % 1.0 if j < n / 2 else (j / n - .5) if j != n / 2 else 0, prof[i][0] / .9 + .02) if False else (j / n + .5, prof[i][0] / .9 + .02))
    grid(g, [bag_ring(-.0, .12, .10), bag_ring(0, .15, .128), bag_ring(.03, .163, .141), bag_ring(.045, .158, .137)], "black", True, sharp=40); g.poly([V(p) for p in bag_ring(0, .12, .10)][::-1], "black")
    grid(g, [bag_ring(.85, .150, .134), bag_ring(.86, .161, .145), bag_ring(.90, .163, .147), bag_ring(.915, .157, .141), bag_ring(.912, .146, .130), bag_ring(.80, .143, .127)], "fabwhite", True, sharp=50); grid(g, [bag_ring(.872, .1635, .1475), bag_ring(.888, .1642, .1482)], "coral", True); g.poly([V(p) for p in bag_ring(.80, .143, .127)], "black")
    for y in (-.045, .045): g.box(-.14, y - .006, .80, .14, y + .006, .905, "fabnavy", .003)
    for x in (-.05, .05): g.box(x - .006, -.125, .80, x + .006, .125, .903, "fabnavy", .003)
    # pockets with piping: ball pocket, valuables, two garment pockets
    def pocket(c, h, m, zipz=None, side=0):
        with g.push(R(side)): soft(g, c, h, m, 5, 24, 5); 
        with g.push(R(side)): z = c[2] + h[2] * .72; g.path([(c[0] + h[0] * 1.005 * sup(t, 5)[0], c[1] + h[1] * 1.01 * sup(t, 5)[1], z) for t in (-pi * i / 14 for i in range(15))], .003, "fabwhite", 5, False); g.tube((c[0] + h[0] * .5, c[1] - h[1] * 1.03, z), (c[0] + h[0] * .5, c[1] - h[1] * 1.05, z - .03), .003, "gold", 5)
    pocket((0, -.125, .20), (.098, .062, .135), "fabnavy"); pocket((0, -.125, .455), (.075, .042, .085), "fabcoral"); pin(g, (0, -.1885, .19), (0, -1, 0), .055, "marknavy"); 
    for s in (1, -1): pocket((0, -.140, .36), (.072, .040, .26), "fabnavy", side=s * pi / 2)
    soft(g, (0, -.128, .66), (.055, .026, .055), "fabwhite", 5, 20, 5); pin(g, (0, -.1545, .66), (0, -1, 0), .034, "mark")
    g.path([(0, .118, .80), (0, .17, .83), (0, .205, .78), (0, .205, .62), (0, .17, .56), (0, .115, .58)], .012, "leather", 8)   # handle
    P0 = [V(p) for p in ((.05, .125, .80), (.12, .20, .70), (.16, .25, .50), (.13, .22, .30), (.05, .125, .20))]        # shoulder strap
    st = spline(P0); rows = []
    for i, p in enumerate(st): t = (st[min(i + 1, len(st) - 1)] - st[max(i - 1, 0)]).normalized(); w = V((1, -.35, 0)).normalized(); w = (w - t * w.dot(t)).normalized(); o = t.cross(w); hw = .018 + .018 * math.sin(pi * i / (len(st) - 1)); rows.append([p + w * hw * sup(2 * pi * j / 12, 3)[0] + o * .008 * sup(2 * pi * j / 12, 3)[1] for j in range(12)])
    grid(g, rows, lambda i, j: "fabcoral" if 6 < i < len(rows) - 8 else "fabnavy", True, flip=Geo.normal([rows[0][0], rows[0][1], rows[1][1], rows[1][0]]).dot(rows[0][0] - st[0]) < 0)
    soft(g, (-.10, -.16, .60), (.045, .012, .12), "towel", 4, 12, 4) if False else None
    # clubs: shafts and heads fanned out of the top
    rnd = g.rng; q = [(-.095, .085, "d"), (0, .09, "w"), (.095, .085, "h")]
    for x, y, k in q: dv = V((x * .35, .05, 1)).normalized(); b0 = V((x, y, .82)); L = {"d": .24, "w": .20, "h": .15}[k]; g.tube(b0, b0 + dv * (L + .03), .0055, "gunmetal", 8, caps=False); headcover(g, b0 + dv * L, dv, {"d": 1.12, "w": .92, "h": .8}[k], {"d": ("navy", "white", "coral"), "w": ("coral", "white", "navy"), "h": ("white", "coral", "navy")}[k])
    for i in range(9):
        x, y = -.10 + .1 * (i % 3) + rnd.uniform(-.015, .015), (.0, -.085)[i // 3 % 2] + rnd.uniform(-.02, .02) if i < 6 else -.03; dv = V((x * .4, (y - .02) * .45, 1)).normalized(); b0 = V((x, y, .81)); L = .22 - .009 * i + rnd.uniform(-.01, .01); e = b0 + dv * L
        g.tube(b0, e, .0045, "steel", 8, caps=False); g.tube(e - dv * .002, e + dv * .02, .0068, "black", 8)
        with g.push(Matrix.Translation(e + dv * .088) @ dv.to_track_quat("Z", "Y").to_matrix().to_4x4() @ R(rnd.uniform(-.5, .5) + (pi if x > 0 else 0)) @ R(pi, "X") @ R(pi / 2 - math.radians(62), "X")): iron_lite(g, 26 + i * 3.4)
def iron_lite(g, loft):
    a = math.radians(loft); fx, fz = -math.sin(a), math.cos(a); nf = V((math.cos(a), 0, math.sin(a))); pts = [(0, .007), (.012, .001), (.040, 0), (.062, .004), (.074, .016), (.076, .034), (.070, .056), (.060, .063), (.022, .036), (.004, .030), (-.002, .018)]; f = lambda s, h, d: V((.008 + fx * h, -.004 - s, fz * h)) - nf * d; th = lambda h: .005 + .013 * max(0, 1 - h / .04) ** 1.3
    A = [f(*p, 0) for p in pts]; B = [f(*p, th(p[1])) for p in pts]; g.poly(A[::-1], "face", [(.06 + p[0] / .09, .05 + p[1] / .06 * .8) for p in pts][::-1], [nf] * len(pts)); grid(g, [A, B], "steel", True, sharp=50); g.poly(B, "satin"); g.path([p for p in hosel_pts(62, .008, .072)], .0068, "steel", 8, True)
@piece
def bench(g):
    for i in range(5): g.box(-.8, -.24 + i * .098, .43, .8, -.15 + i * .098, .462, "teak", .006)
    for i in range(3):
        with g.push(T(0, .235, .53 + i * .115) @ R(-.18, "X")): g.box(-.8, -.014, 0, .8, .014, .095, "teak", .006)
    for s in (-1, 1):
        x = s * .66; g.path([(x, -.25, 0), (x, -.24, .2), (x, -.22, .41), (x, .0, .42), (x, .2, .42), (x, .24, .55), (x, .31, .86)], .017, "iron", 8); g.path([(x, .27, 0), (x, .23, .2), (x, .19, .41)], .017, "iron", 8); g.path([(x, -.235, .43), (x, -.25, .58), (x, -.2, .645), (x, .0, .66), (x, .25, .66)], .015, "iron", 8); g.box(x - .03, -.30, 0, x + .03, -.20, .015, "iron", .004); g.box(x - .03, .22, 0, x + .03, .32, .015, "iron", .004)
    with g.push(T(0, .222, .645) @ R(-.18, "X")): pin(g, (0, -.0165, .045), (0, -1, 0), .036, "mark")
@piece
def ball_washer(g):
    g.lathe([(.13, 0), (.13, .02), (.05, .035), (.032, .05), (.032, .70)], 20, "iron", sharp=40); soft(g, (0, 0, .86), (.085, .075, .16), "navy", 4, 24, 6); g.lathe([(.05, 1.0), (.05, 1.03), (.018, 1.035), (.018, 1.10)], 16, "steel", sharp=30); soft(g, (0, 0, 1.125), (.034, .034, .034), "coral", 2, 14, 5); pin(g, (0, -.0762, .87), (0, -1, 0), .045, "mark"); g.path([(.085, 0, .95), (.13, 0, .95), (.15, 0, .93), (.15, 0, .60)], .008, "steel", 8); soft(g, (.15, 0, .54), (.045, .012, .12), "towel", 4, 14, 4)
@piece
def bin(g):
    n = 18; g.lathe([(.20, .02), (.21, .82)], 24, "iron")
    for i in range(n):
        with g.push(R(2 * pi * i / n) @ T(0, -.222)): g.box(-.032, -.012, .04, .032, .012, .80, "teak", .004)
    for z in (.12, .68): g.lathe([(.236, z), (.24, z + .004), (.24, z + .03), (.236, z + .034)], 28, "steel", sharp=30)
    g.lathe([(.235, .81), (.255, .82), (.255, .86), (.235, .875), (.15, .875), (.14, .86), (.14, .7)], 28, "navy", sharp=40); g.lathe([(0, .72), (.15, .72)][::-1], 20, "black"); g.lathe([(.17, 0), (.21, .0), (.21, .03)], 24, "iron"); pin(g, (0, -.243, .42), (0, -1, 0), .07, "mark")
@piece
def hole_sign(g):                                       # node sign_face is the blank panel: 0.74 by 0.52 m, uv 0..1
    for s in (-1, 1): g.box(s * .47 - .045, -.045, -.3, s * .47 + .045, .045, 1.46, "teak", .012); g.box(s * .47 - .03, -.16, 1.33, s * .47 + .03, .16, 1.37, "teak", .008)
    g.box(-.45, -.022, .58, .45, .022, 1.22, "teak", .01)
    for a in ((-.42, -.036, .60, .42, -.02, .635), (-.42, -.036, 1.165, .42, -.02, 1.20), (-.42, -.036, .60, -.385, -.02, 1.20), (.385, -.036, .60, .42, -.02, 1.20)): g.box(*a, "navy", .006)
    q = [(-.62, 0, 1.36), (.62, 0, 1.36), (.62, 0, 1.40), (0, 0, 1.56), (-.62, 0, 1.40)]
    for s in (-1, 1):                                   # small tiled-look roof
        with g.push(T(0, 0, 1.46) @ R(s * .62, "X")): g.box(-.62, min(0, s * .22), -.012, .62, max(0, s * .22), .012, "coral", .006)
    g.tube((-.63, 0, 1.462), (.63, 0, 1.462), .018, "coral", 8); g.box(-.5, -.03, 1.22, .5, .03, 1.30, "teak", .008); pin(g, (0, -.0315, 1.26), (0, -1, 0), .030, "mark")
    f = Geo(); f.quad((-.37, 0, 0), (.37, 0, 0), (.37, 0, .52), (-.37, 0, .52), "board"); ob = mesh("sign_face", f.p, ground=False, rays=4); ob.location = (0, -.0235, .64); return [ob]
def post(g): g.lathe([(.11, 0), (.11, .012), (.03, .022), (.017, .03), (.017, .86)], 18, "navy", sharp=40); g.lathe([(.022, .78), (.026, .79), (.026, .82), (.022, .83)], 14, "white", sharp=30); g.lathe([(.018, .86), (.03, .87), (.034, .895), (.024, .92), (0, .928)], 14, "gold", sharp=70)
@piece
def rope_post(g): post(g)
@piece
def rope_4m(g):                                         # hangs between posts at x = -2 and x = 2
    n = 20; pts = [(-2 + 4 * i / n, 0, .805 - .20 * (1 - (2 * i / n - 1) ** 2)) for i in range(n + 1)]; rows = []
    for x, y, z in pts: rows.append([(x, y + .012 * math.cos(2 * pi * j / 8), z + .012 * math.sin(2 * pi * j / 8)) for j in range(9)])
    grid(g, rows, "rope", False, lambda i, j: (i * 2.6, j / 8), flip=False)
@piece
def rake(g):                                            # lying on the ground, handle along x
    g.tube((-.85, 0, .03), (.75, 0, .055), .013, "wood", 10, uv=None); g.lathe([(0, 0)], 3, "wood") if False else None; g.tube((-.88, 0, .0295), (-.70, 0, .032), .0155, "coral", 10); g.box(.73, -.30, .035, .775, .30, .07, "navy", .008); g.tube((.70, 0, .055), (.78, 0, .055), .02, "gunmetal", 10)
    for i in range(15): y = -.28 + i * .04; g.tube((.752, y, .04), (.765, y, -.012), .006, "steel", 5, .0025)
@piece
def phone(g): 
    with g.push(T(0, 0, .076)): soft(g, (0, 0, 0), (.036, .0042, .075), "navy", 7, 28, 4); g.poly([(-.033, -.0045, -.0715), (.033, -.0045, -.0715), (.033, -.0045, .0715), (-.033, -.0045, .0715)], "phone"); soft(g, (.016, .0045, .052), (.014, .0025, .017), "gunmetal", 5, 16, 3); [g.push(T(.016, .0068, z) @ R(-pi / 2, "X")) and (g.lathe([(.0062, 0), (.0062, .0012), (.004, .0014), (0, .0008)], 14, "glassdark", sharp=30), g.m.pop()) for z in (.044, .060)]; pin(g, (0, .0046, 0), (0, 1, 0), .012, "marknavy")
@piece
def camera_tripod(g):
    for i in range(3):
        a = 2 * pi * i / 3 + pi / 3; d = V((math.sin(a), -math.cos(a), 0)); g.tube(d * .06 + V((0, 0, 1.18)), d * .30 + V((0, 0, .62)), .016, "gunmetal", 8); g.tube(d * .29 + V((0, 0, .65)), d * .52, .011, "steel", 8); soft(g, d * .52 + V((0, 0, .012)), (.018, .018, .014), "rubber", 3, 8, 3); g.tube(d * .285 + V((0, 0, .655)), d * .315 + V((0, 0, .595)), .02, "black", 8); g.tube(d * .2 + V((0, 0, .6)), (0, 0, .7), .006, "steel", 6)
    g.tube((0, 0, .68), (0, 0, 1.28), .014, "steel", 10); g.lathe([(.06, 1.14), (.065, 1.16), (.065, 1.20), (.04, 1.22), (.04, 1.27), (.055, 1.28), (.055, 1.31), (0, 1.31)], 18, "black", sharp=35); g.tube((.03, .02, 1.28), (.16, .30, 1.16), .009, "gunmetal", 8); g.tube((.12, .21, 1.198), (.17, .32, 1.15), .014, "rubber", 8)
    with g.push(T(0, .02, 1.42)):                       # camera looks towards +z (front)
        soft(g, (0, .04, 0), (.075, .13, .085), "gunmetal", 5, 24, 5); g.box(-.0765, -.04, -.02, -.0745, .13, .02, "coral"); g.box(.0745, -.04, -.02, .0765, .13, .02, "coral"); soft(g, (0, .0, .115), (.018, .10, .012), "black", 4, 12, 3)
        for y in (-.08, .08): g.tube((0, y, .07), (0, y, .115), .009, "black", 8)
        with g.push(T(0, -.08, 0) @ R(pi / 2, "X")): g.lathe([(.062, 0), (.062, .06), (.066, .062), (.066, .10), (.060, .102), (.060, .15), (.078, .17), (.080, .22), (.074, .222), (.066, .17), (.050, .165)], 24, "black", sharp=35); g.lathe([(.056, .162), (.03, .177), (0, .182)], 24, "glassdark", sharp=80); g.lathe([(.0665, .07), (.0665, .09)], 24, "coral")
        soft(g, (.098, .10, .02), (.028, .045, .035), "black", 4, 14, 4); g.tube((-.05, -.10, .10), (-.05, .06, .10), .012, "rubber", 10); pin(g, (.0772, .08, -.045), (1, 0, 0), .02, "marknavy")

# ---------- golf cart ----------
def wheel(name, loc, r=.225, w=.18):
    f = Geo(); f.push(R(pi / 2, "Y")); f.lathe([(r * .55, -w / 2), (r * .82, -w / 2), (r * .97, -w / 2 + .02), (r, -w / 4), (r, w / 4), (r * .97, w / 2 - .02), (r * .82, w / 2), (r * .55, w / 2)], 24, "rubber", sharp=30); s0 = [(0, .0), (r * .16, .0), (r * .18, -.02), (r * .3, -.05), (r * .52, -.02), (r * .58, 0)]
    for s in (1, -1):
        with f.push(S(1, 1, s) @ T(0, 0, w / 2 - .005)): f.lathe(s0[::-1], 20, "white", sharp=50); f.lathe([(r * .15, .0), (r * .14, .014), (0, .016)], 12, "coral", sharp=50); [f.push(R(2 * pi * k / 5)) and (f.box(r * .22, -.018, -.045, r * .5, .018, -.012, "satin", .005), f.m.pop()) for k in range(5)]
    ob = mesh(name, f.p, ground=False, rays=16, ao=.4); ob.location = loc; return ob
@piece
def golf_cart(g):
    W = .60; wy, wr = .82, .225; k = 26
    def sec(y, hw, zb, zt, e=5): return [(hw * sup(2 * pi * j / k, e)[0], y, (zb + zt) / 2 + (zt - zb) / 2 * sup(2 * pi * j / k, e)[1]) for j in range(k)]
    nose = [(-1.20, .30, .36, .42), (-1.19, .42, .28, .56), (-1.14, .52, .24, .68), (-1.0, .575, .22, .80), (-.80, .595, .22, .88), (-.62, .595, .22, .92), (-.52, .58, .23, .93), (-.49, .56, .25, .91)]
    grid(g, [sec(*s) for s in nose], "white", True, cap0="white", cap1="gunmetal", flip=True)
    rear = [(.12, .57, .22, .54), (.16, .595, .20, .58), (.40, .60, .20, .60), (.75, .60, .22, .64), (1.0, .59, .26, .66), (1.16, .56, .32, .62), (1.20, .50, .38, .54)]; grid(g, [sec(*s) for s in rear], "white", True, cap0="gunmetal", cap1="white", flip=True)
    g.box(-W + .02, -.55, .20, W - .02, .2, .28, "gunmetal", .02); g.box(-W + .06, -.52, .28, W - .06, .16, .288, "rubber")
    for s in (-1, 1): g.box(s * W - .035, -.56, .17, s * W + .035, .2, .25, "navy", .02)
    for y in (-wy, wy):                                 # arches: dark discs and coral lips
        for s in (-1, 1):
            with g.push(T(s * .555, y, wr) @ R(s * pi / 2, "Y")): r1 = .275; a0, a1 = (pi, 2 * pi); g.lathe([(r1, .042), (r1, .0), (0, .0)], 24, "black", sharp=20); g.lathe([(r1 + .034, .02), (r1 + .028, .058), (r1, .056), (r1, .036)], 24, "navy", sharp=50)
    g.poly([(p[0] * 1.004, p[1], p[2]) for p in ((.594, -1.0, .60), (.6, -.52, .62), (.6, -.52, .70), (.592, -1.0, .66))][::1], "coral"); 
    for s in (-1, 1):
        q = [(s * .604, .18, .50), (s * .608, 1.0, .53), (s * .60, 1.0, .57), (s * .602, .18, .55)]; g.poly(q if s > 0 else q[::-1], "coral"); q = [(s * .597, -.98, .62), (s * .602, -.54, .64), (s * .600, -.54, .69), (s * .59, -.98, .665)]; g.poly(q if s > 0 else q[::-1], "coral")
        soft(g, (s * .33, -1.165, .56), (.085, .035, .04), "glassdark", 4, 16, 4); soft(g, (s * .33, -1.19, .56), (.06, .02, .024), "cream", 3, 12, 3); soft(g, (s * .42, 1.185, .52), (.06, .02, .035), "red", 4, 12, 3)
    pin(g, (0, -1.196, .47), (0, -1, .12), .075, "mark"); soft(g, (0, -1.20, .32), (.42, .05, .045), "gunmetal", 5, 20, 4); soft(g, (0, 1.22, .36), (.44, .04, .045), "gunmetal", 5, 20, 4)
    soft(g, (0, -.50, .86), (.54, .07, .075), "gunmetal", 5, 20, 4); g.path([(-.28, -.50, .86), (-.28, -.36, .98)], .018, "black", 8); q = V((0, -.14, -.12)).normalized()
    with g.push(T(-.28, -.35, .99) @ (V((0, .75, .66)).to_track_quat("Z", "Y").to_matrix().to_4x4())): rr = .165; g.path([(rr * math.cos(t), rr * math.sin(t), 0) for t in (2 * pi * i / 24 for i in range(25))], .014, "rubber", 8, False); [g.tube((0, 0, -.02), (rr * math.cos(t), rr * math.sin(t), 0), .010, "satin", 6) for t in (.5, 2.6, 4.7)]; g.lathe([(.04, -.03), (.045, 0), (0, .012)], 14, "black", sharp=60); pin(g, (0, 0, .0125), (0, 0, 1), .026, "mark", (0, 1, 0))
    for s in (-1, 1): soft(g, (s * .285, .30, .675), (.268, .25, .075), "seat", 4.5, 26, 5); g.push(T(s * .285, .58, .92) @ R(-.18, "X")); soft(g, (0, 0, 0), (.262, .058, .23), "seat", 4.5, 26, 5); [g.box(-.2, -.0605, z, .2, -.056, z + .006, "coral") for z in (-.1, .06)]; g.m.pop(); soft(g, (s * .60, .36, .80), (.022, .16, .02), "black", 3, 12, 3); g.tube((s * .60, .46, .62), (s * .60, .46, .80), .012, "black", 8)
    for s in (-1, 1): g.path([(s * .53, -.60, .90), (s * .53, -.50, 1.3), (s * .53, -.40, 1.72), (s * .52, -.34, 1.86)], .018, "gunmetal", 8); g.path([(s * .55, .80, .62), (s * .55, .82, 1.2), (s * .53, .78, 1.86)], .018, "gunmetal", 8)
    top = [(-.72, .50, 1.86, 1.885), (-.70, .60, 1.85, 1.91), (-.60, .645, 1.845, 1.935), (0, .655, 1.85, 1.965), (.75, .655, 1.85, 1.955), (.98, .64, 1.845, 1.93), (1.06, .60, 1.85, 1.905), (1.08, .50, 1.86, 1.88)]; grid(g, [sec(*s, 6) for s in top], lambda i, j: "navy" if (j < 2 or j > k - 3 or k / 2 - 3 < j < k / 2 + 2) else "white", True, cap0="white", cap1="white", flip=True)
    g.poly([(-.50, -.585, .95), (.50, -.585, .95), (.50, -.40, 1.76), (-.50, -.40, 1.76)], "screen")
    g.box(-.46, .86, .60, .46, 1.18, .63, "black", .01); g.box(-.48, 1.14, .60, .48, 1.17, .80, "gunmetal", .01); g.path([(-.5, .80, 1.25), (-.5, 1.12, 1.22), (.5, 1.12, 1.22), (.5, .80, 1.25)], .014, "gunmetal", 8)
    for i, (x, m) in enumerate(((-.24, "fabnavy"), (.24, "fabcoral"))):
        with g.push(T(x, 1.0, .62) @ R(-.08, "X")): g.lathe([(.115, 0), (.125, .04), (.115, .3), (.12, .62), (.13, .70)], 18, m); g.lathe([(.13, .70), (.137, .72), (.137, .75), (.12, .76), (.12, .66), (0, .66)], 18, "fabwhite", sharp=40); soft(g, (0, .11, .25), (.08, .05, .14), m, 4, 16, 4); pin(g, (0, .1615, .26), (0, 1, 0), .045, "marknavy" if i == 0 else "mark"); [g.tube((dx, dy, .6), (dx * 1.3, dy * 1.3, .98), .006, "steel", 6) for dx, dy in ((-.05, .03), (.05, .03), (0, -.05))]; headcover(g, (-.065, .04, .90), (-.1, .03, 1), .9); headcover(g, (.065, .04, .88), (.1, .03, 1), .8, ("coral", "white", "navy")); headcover(g, (0, -.065, .86), (0, -.05, 1), .75, ("white", "navy", "coral"))
    return [wheel(n, (s * .52, y, wr)) for n, s, y in (("wheel_fl", 1, -wy), ("wheel_fr", -1, -wy), ("wheel_bl", 1, wy), ("wheel_br", -1, wy))]
kit.CUSTOM["screen"] = lambda: glass_mat()
def glass_mat():
    m = kit.material("windscreen", None, (.75, .88, .92, 1), rough=.05, ds=True); m.node_tree.nodes["Principled BSDF"].inputs["Alpha"].default_value = .22; m.blend_method = "BLEND"; return m

# ---------- boats ----------
def hull(g, L, B, H, dr, mat, stripe, boot="navy", deck="deck", tr=.72, sheer=.16, n=20, m=9, inside=None):
    """Hull with bow towards -y (front). Waterline at z = 0."""
    rows = []; ws = []
    for i in range(n + 1):
        t = i / n; y = -L / 2 + L * t; w = B / 2 * (math.sin(min(t / .62, 1) * pi / 2) ** .8 if t < .62 else 1 - (1 - tr) * ((t - .62) / .38) ** 1.8); zt = H + sheer * H * 2.2 * (1 - t) ** 2.2 + .04 * H * t; kl = -dr * math.sin(min(1, .12 + t * 1.5) * pi / 2) if t < .59 else -dr * (1 - .55 * ((t - .59) / .41) ** 2); half = []
        for j in range(m + 1): u = j / m; x = w * min(1, u ** .62 * (1.0 - .06 * (1 - u))); z = kl + (zt - kl) * u ** 1.55; yy = y - (1 - t) ** 3 * .10 * L * (u - .4); half.append((x, yy, z))
        rows.append([(-x, yy, z) for x, yy, z in half[::-1]] + half[1:]); ws.append((w, zt, half[-1][1]))
    M = 2 * m; band = lambda j: min(j, M - 1 - j)
    grid(g, rows, lambda i, j: stripe if band(j) == 0 else mat if band(j) < m - 5 else boot, False, flip=True, sharp=60); g.poly([V(p) for p in rows[-1]][::-1], mat)
    if inside is None:                                  # deck with camber
        dk = [[(-w * .985 + 2 * w * .985 * j / 6, y, zt - .02 + .05 * B * (1 - (j / 3 - 1) ** 2) * .5) for j in range(7)] for w, zt, y in ws]; grid(g, dk, deck, False, lambda i, j: (i * .22, j / 6 * 3), flip=False)
        for s in (-1, 1): g.path([(s * max(w - .02, 0), y, zt + .015) for w, zt, y in ws], .028 if B > 1.6 else .02, "teak", 6, True)
    else:                                               # open boat: inner skin, floor, gunwale
        kk = [min(1, .30 + 1.6 * i / n) for i in range(1, n + 1)]; iw = [[(-w * .93, y, zt), (-w * .8 * k, y, zt - H * .55), (-w * .55 * k, y, inside + (1 - k) * H * .5), (w * .55 * k, y, inside + (1 - k) * H * .5), (w * .8 * k, y, zt - H * .55), (w * .93, y, zt)] for (w, zt, y), k in zip(ws[1:], kk)]; iw[-1] = [(p[0], p[1] - .06, p[2]) for p in iw[-1]]; grid(g, iw, deck, False, lambda i, j: (i * .2, j * .5), sharp=40); g.poly([V(p) for p in iw[-1]], deck)
        for s in (-1, 1): q = [[(s * w * f, y, zt + o) for f, o in ((.91, 0), (.91, .05), (1.03, .05), (1.03, -.02))] for w, zt, y in ws]; grid(g, q, "teak", False, sharp=30, flip=s < 0)
        w, zt, y = ws[-1]; g.box(-w, y - .08, zt - .03, w, y + .02, zt + .05, "teak", .01)
    return ws
def sail(g, a, b, c, mat, bulge=.35, side=1, n=10):
    """Triangular sail: tack a, clew b, head c. Curved to one side."""
    a, b, c = V(a), V(b), V(c); nn = (b - a).cross(c - a).normalized() * side; rows = []
    for i in range(n + 1):
        t = i / n; l, r = a.lerp(c, t), b.lerp(c, t); r += (b - a).normalized() * .22 * math.sin(pi * t) * (b - a).length * .35; rows.append([l.lerp(r, j / 6) + nn * bulge * math.sin(pi * (j / 6) ** .8) * (1 - t) ** .6 * (.35 + .65 * math.sin(pi * min(1, t + .25))) for j in range(7)])
    grid(g, rows, mat, False, lambda i, j: (j / 6, i / n))
def sailor(g, x, y, z, shirt): g.tube((x, y, z), (x, y, z + .3), .12, "navy", 8); soft(g, (x, y, z + .5), (.17, .12, .25), shirt, 2.6, 12, 4); soft(g, (x, y, z + .86), (.095, .1, .12), "clay" if False else "leather", 2, 10, 4); soft(g, (x, y, z + .95), (.11, .12, .055), "white", 2.4, 10, 3)
@piece
def sailboat_sloop(g):
    hull(g, 9.0, 2.9, 1.0, .55, "hull", "navy"); soft(g, (0, -.5, 1.28), (.78, 1.9, .30), "hull", 4, 28, 5)
    for s in (-1, 1): 
        for y in (-1.5, -.6, .3): soft(g, (s * .775, y, 1.36), (.03, .32, .085), "glassdark", 4, 14, 3)
    g.box(-.75, 1.7, .80, .75, 3.6, 1.06, "teak", .02); g.box(-.95, 1.6, 1.0, -.72, 3.7, 1.32, "hull", .04); g.box(.72, 1.6, 1.0, .95, 3.7, 1.32, "hull", .04); mz = 13.0; g.tube((0, -1.0, 1.2), (0, -1.0, mz), .075, "steel", 10, .05); g.tube((0, -1.0, 2.35), (0, 3.5, 2.3), .06, "steel", 8)
    sail(g, (0, -.9, 2.5), (.25, 3.4, 2.45), (0, -.95, mz - .3), "sailw", .55); sail(g, (0, -4.75, 1.75), (.45, -.5, 2.0), (0, -1.1, mz - 1.6), "sailc", .55)
    for p, q in (((0, -4.9, 1.6), (0, -1, mz)), ((0, 4.3, 1.1), (0, -1, mz)), ((-1.4, -.6, 1.1), (0, -1, 9)), ((1.4, -.6, 1.1), (0, -1, 9))): g.tube(p, q, .012, "steel", 4, caps=False)
    for s in (-1, 1): g.path([(s * .6, -4.3, 2.15), (s * 1.35, -2.0, 1.95), (s * 1.42, 1.0, 1.75), (s * 1.2, 4.2, 1.7)], .013, "steel", 5); [g.tube((s * x, y, z - .65), (s * x, y, z), .013, "steel", 5) for x, y, z in ((.6, -4.3, 2.15), (1.35, -2.0, 1.95), (1.42, 1.0, 1.75), (1.2, 4.2, 1.7))]
    sailor(g, -.55, 3.0, 1.06, "coral"); sailor(g, .5, 2.4, 1.06, "sky"); g.path([(.0 + .32 * math.cos(t), 3.3, 1.65 + .32 * math.sin(t)) for t in (2 * pi * i / 16 for i in range(17))], .015, "steel", 5, False); g.tube((0, 3.32, 1.0), (0, 3.32, 1.6), .03, "white", 8)
@piece
def sailboat_dinghy(g):
    hull(g, 4.4, 1.6, .55, .22, "hull", "coral", "sky", inside=.12); g.tube((0, -1.0, .2), (0, -1.0, 6.0), .04, "gold" if False else "teak", 8, .025); g.tube((0, -1.0, 1.15), (0, 1.75, 1.1), .032, "teak", 8); sail(g, (0, -.95, 1.22), (.2, 1.7, 1.18), (0, -.98, 5.9), "sailb", .35); sail(g, (0, -2.35, .95), (.25, -.75, 1.0), (0, -1.05, 4.7), "sailw", .28); g.box(-.68, .3, .38, .68, .62, .43, "teak", .01); g.box(-.6, 1.4, .40, .6, 1.8, .45, "teak", .01); sailor(g, -.35, .95, .2, "sun"); g.tube((0, 2.2, .75), (.1, 1.3, .8), .018, "teak", 6); g.box(-.02, 2.18, -.3, .02, 2.5, .7, "teak", .008)
@piece
def fishing_boat(g):
    hull(g, 7.0, 2.6, .85, .45, "hullblue", "sun", "red", inside=.18); soft(g, (0, -.6, 1.25), (.72, .85, .95), "white", 6, 28, 5); soft(g, (0, -.62, 2.25), (.86, 1.02, .07), "hullblue", 6, 24, 3); q = [(-.52, -1.462, 1.45), (.52, -1.462, 1.45), (.52, -1.462, 1.95), (-.52, -1.462, 1.95)]; g.poly(q, "glassdark")
    for s in (-1, 1): p = [(s * .727, -1.2, 1.45), (s * .727, 0, 1.45), (s * .727, 0, 1.95), (s * .727, -1.2, 1.95)]; g.poly(p if s > 0 else p[::-1], "glassdark"); [g.push(T(s * 1.32, y, .62) @ R(pi / 2, "Y")) and (g.path([(.17 * math.cos(t), .17 * math.sin(t), 0) for t in (2 * pi * i / 14 for i in range(15))], .065, "white" if y < 0 else "coral", 8, False), g.m.pop()) for y in (-.6, .9)]
    g.box(-.35, .27, .4, .35, .30, 1.7, "teak", .01); g.tube((0, .35, 2.25), (0, .35, 3.9), .035, "white", 8); g.tube((0, .35, 3.4), (0, 2.6, 3.0), .025, "white", 6); g.tube((0, .35, 3.85), (0, 2.6, 3.0), .008, "iron", 4); g.box(-.75, 1.35, .3, .05, 2.0, .7, "wood", .015); g.box(.15, 1.5, .3, .75, 2.1, .62, "sun", .015); g.lathe([(0, 0)], 3, "sun") if False else None
    with g.push(T(.1, 2.6, .3)): soft(g, (0, 0, .15), (.5, .3, .22), "green", 2.4, 16, 4); [soft(g, (x, y, .32), (.06, .06, .06), "coral", 2, 8, 3) for x, y in ((-.3, 0), (0, .12), (.25, -.1), (.1, -.2))]
    f = [(0.02, .35, 3.55), (0.02, .95, 3.5), (0.02, .95, 3.85), (0.02, .35, 3.9)]; g.poly(f, "pennant"); sailor(g, -.5, .95, .2, "white")
@piece
def motor_yacht(g):
    ws = hull(g, 12.5, 3.8, 1.35, .6, "hull", "navy", "navy", tr=.92, sheer=.22)
    def cab(y0, y1, hw, z0, z1, rake, mat, e=5, n=24): grid(g, [[(hw * s * sup(2 * pi * j / n, e)[0], (y0 + y1) / 2 + rk + (y1 - y0) / 2 * s * sup(2 * pi * j / n, e)[1], z) for j in range(n)] for z, s, rk in ((z0, 1, 0), (z0 + (z1 - z0) * .30, .985, rake * .3), (z0 + (z1 - z0) * .78, .94, rake * .8), (z1 - .05, .91, rake), (z1, .86, rake))], lambda i, j: "glassdark" if i == 1 and mat == "hull" else mat, True, cap1=mat, sharp=50)
    cab(-3.2, 3.2, 1.45, 1.35, 2.75, .55, "hull"); cab(-1.2, 3.9, 1.5, 2.72, 2.86, .1, "white"); cab(-.9, 1.2, 1.1, 2.85, 3.45, .35, "hull"); soft(g, (0, 1.6, 4.35), (1.25, 1.35, .07), "white", 5, 24, 3)
    for s in (-1, 1): g.path([(s * 1.15, .9, 3.3), (s * 1.12, 1.2, 4.0), (s * 1.0, 1.5, 4.33)], .045, "white", 8); g.path([(s * 1.15, 2.9, 2.85), (s * 1.12, 2.7, 3.6), (s * 1.0, 2.4, 4.33)], .045, "white", 8); g.path([(s * .5, -6.35, 2.55), (s * 1.35, -4.2, 2.35), (s * 1.72, -2.0, 2.15), (s * 1.75, .5, 2.05)], .02, "steel", 6); [g.tube((s * x, y, z - .6), (s * x, y, z), .016, "steel", 5) for x, y, z in ((.5, -6.35, 2.55), (1.35, -4.2, 2.35), (1.72, -2.0, 2.15), (1.75, .5, 2.05))]
    soft(g, (0, 2.3, 3.05), (.95, .45, .2), "seat", 4, 20, 4); soft(g, (0, -4.2, 1.78), (.75, .95, .11), "seat", 4, 20, 4); soft(g, (0, 4.6, 1.75), (1.35, .4, .25), "seat", 4, 20, 4); g.box(-1.6, 6.2, .3, 1.6, 7.1, .38, "teak", .02); g.tube((0, 1.6, 4.4), (0, 1.7, 5.2), .03, "white", 6); soft(g, (0, 1.6, 4.62), (.32, .1, .07), "white", 3, 14, 3); g.tube((.5, 6.0, 1.7), (.5, 6.4, 2.7), .02, "steel", 6); f = [(.5, 6.2, 2.25), (.5, 6.95, 2.2), (.5, 7.05, 2.6), (.5, 6.38, 2.65)]; g.poly(f, "pennant"); sailor(g, .4, .6, 3.1, "white")
@piece
def seagull(g):                                         # faces +z, wing nodes hinge at the shoulders
    n = 14; b = [(-.255, .004, .002, .062), (-.235, .010, .010, .064), (-.215, .026, .026, .070), (-.185, .036, .036, .072), (-.15, .034, .034, .064), (-.10, .050, .048, .046), (-.02, .064, .062, .034), (.07, .058, .054, .036), (.15, .036, .034, .046), (.20, .030, .014, .054), (.30, .062, .006, .058), (.315, .058, .003, .058)]
    rows = [[(w * math.cos(2 * pi * j / n), y, z + h * math.sin(2 * pi * j / n)) for j in range(n)] for y, w, h, z in b]; grid(g, rows, lambda i, j: "beak" if i < 1 else "gullgrey" if 6 <= i <= 8 and 1 < j < n / 2 - 2 else "gull", True, flip=True, cap0="beak", cap1="gull"); g.lathe([(0, 0)], 3, "gull") if False else None
    with g.push(T(0, -.255, .062) @ R(pi / 2, "X")): g.lathe([(.010, -.03), (.0085, .02), (.004, .040), (0, .046)], 8, "beak", sharp=80)
    for s in (-1, 1): soft(g, (s * .030, -.205, .080), (.005, .006, .006), "black", 2, 8, 3); g.tube((s * .02, .06, -.01), (s * .02, .17, -.012), .004, "beak", 5)
    obs = []
    for nm, s in (("wing_l", 1), ("wing_r", -1)):
        f = Geo(); st = [(0, .085, .02, 0), (.10, .090, .0, .018), (.22, .080, -.028, .030), (.34, .062, -.018, .024), (.46, .044, .015, .010), (.56, .026, .050, -.004), (.64, .006, .088, -.014)]; up, dn = [], []
        for x, c, y, z in st: up.append([(s * x, y - c + 2 * c * q, z + .012 * math.sin(pi * q ** .6) * (c / .08)) for q in (0, .15, .4, .7, 1)]); dn.append([(s * x, y - c + 2 * c * q, z - .003 * math.sin(pi * q)) for q in (0, .15, .4, .7, 1)])
        mt = lambda i, j: "black" if i >= 5 else "gull" if j == 3 else "gullgrey"; grid(f, up, mt, False, flip=s > 0); grid(f, dn, lambda i, j: "black" if i >= 5 else "gull", False, flip=s < 0); ob = mesh(nm, f.p, ground=False, rays=4); ob.location = (s * .045, -.01, .062); obs.append(ob)
    return obs
@piece
def beach_set(g):                                       # umbrella and sunbed
    with g.push(T(-.75, .5)): cloth_parasol(g, 2.25, 1.35)
    for s in (-1, 1): g.box(.3 + s * .30 - .025, -.95, .26, .3 + s * .30 + .025, .95, .31, "teak", .008); [g.box(.3 + s * .30 - .022, y - .025, 0, .3 + s * .30 + .022, y + .025, .28, "teak", .006) for y in (-.8, .55)]
    g.push(T(.3, 0, .33)); soft(g, (0, -.32, .02), (.32, .64, .05), "fabwhite", 5, 24, 4)
    with g.push(T(0, .30, .02) @ R(.62, "X")): soft(g, (0, .32, .0), (.32, .36, .05), "fabwhite", 5, 24, 4); soft(g, (0, .56, .06), (.22, .10, .045), "fabcoral", 3, 16, 4); g.box(-.27, .0, -.09, .27, .66, -.05, "teak", .01)
    q = [[(x, -.94 + i * .1, .074 + (.0 if i else -.05)) for x in (-.24, .24)] for i in range(11)]; grid(g, q, "towel", False, lambda i, j: (j, i * .2)); g.m.pop()
    g.box(-.42, -.32, .0, -.12, -.02, .30, "teak", .01); g.push(T(-.27, -.17, .30)); g.lathe([(.022, 0), (.03, .11), (.027, .11), (.024, .02), (0, .02)], 12, "sun", sharp=40); g.tube((.0, 0, .03), (.02, 0, .17), .003, "coral", 5); g.m.pop()
@piece
def parasol(g): cloth_parasol(g, 2.3, 1.45); g.lathe([(.16, -.02), (.10, .05), (.03, .09)], 14, "sand", sharp=60)
def cloth_parasol(g, h, r, n=8):
    g.tube((0, 0, -.2), (0, 0, h + .06), .022, "white", 8); f = lambda a, q: V((r * q * math.sin(a), -r * q * math.cos(a), h - r * .42 * q ** 1.4)); K = 5
    for i in range(n):
        a, b = 2 * pi * i / n, 2 * pi * (i + 1) / n; m = "fabcoral" if i % 2 else "fabwhite"
        rows = [[f(a, q).lerp(f(b, q), u) + V((0, 0, -.05 * q * math.sin(pi * u))) for u in (0, .25, .5, .75, 1)] for q in (j / K for j in range(1, K + 1))]; rows = [[V((0, 0, h))] * 5] + rows + [[p + V((0, 0, -.13)) for p in rows[-1]]]; grid(g, rows, m, False, flip=True, sharp=50); grid(g, [[V((p.x * .988, p.y * .988, p.z - .006)) for p in r_] for r_ in rows], m, False, sharp=50); g.tube(f(a, .02) - V((0, 0, .02)), f(a, 1) - V((0, 0, .012)), .005, "steel", 4, caps=False)
    g.lathe([(.03, h), (.02, h + .05), (0, h + .09)], 8, "gold", sharp=80)
@piece
def balloon(g):                                         # 17 m tall, basket floor at the origin
    n = 32; prof = []
    for i in range(23): t = i / 22; a = t * pi; r = 6.2 * math.sin(a) ** .92 if t > .5 else 6.2 * (math.sin(a) ** 1.05 * (1 - .0 * t)); prof.append((max(r, .0), 9.8 - 6.2 * math.cos(a) * (1.18 if t < .5 else .98)))
    prof = [(1.05, 3.05)] + [p for p in prof if p[1] > 3.6 and (p[0] > 1.15 or p[1] > 9)]; rows = []
    for r, z in prof: rows.append([(r * (1 + (.022 if j % 2 else 0)) * math.sin(2 * pi * j / (n * 2)), -r * (1 + (.022 if j % 2 else 0)) * math.cos(2 * pi * j / (n * 2)), z) for j in range(n * 2 + 1)][:: 1])
    L = len(prof); grid(g, rows, "balloon", False, lambda i, j: (j / (n * 2), i / (L - 1)), flip=False)
    g.box(-.62, -.5, 0, .62, .5, .06, "teak", .02)
    for a in ((-.62, -.5, .06, .62, -.44, 1.05), (-.62, .44, .06, .62, .5, 1.05), (-.62, -.44, .06, -.56, .44, 1.05), (.56, -.44, .06, .62, .44, 1.05)): x0, y0, z0, x1, y1, z1 = a; g.box(*a, "wicker", 0)
    for p, q in (((-.6, -.47), (.6, -.47)), ((-.6, .47), (.6, .47)), ((-.59, -.47), (-.59, .47)), ((.59, -.47), (.59, .47))): g.tube((*p, 1.07), (*q, 1.07), .05, "leather", 8)
    for sx in (-1, 1):
        for sy in (-1, 1): g.tube((sx * .56, sy * .44, 1.05), (sx * .42, sy * .34, 2.0), .018, "steel", 6); g.tube((sx * .42, sy * .34, 2.0), (sx * .74, sy * .74, 3.1), .010, "iron", 5)
    for p, q in (((-.42, -.34), (.42, -.34)), ((-.42, .34), (.42, .34)), ((-.42, -.34), (-.42, .34)), ((.42, -.34), (.42, .34))): g.tube((*p, 2.0), (*q, 2.0), .02, "steel", 6)
    g.lathe([(.13, 1.95), (.16, 2.05), (.16, 2.3), (.13, 2.32)], 12, "steel", sharp=40); sailor(g, -.22, 0, .08, "coral"); sailor(g, .25, .05, .08, "sky")

def main():
    for n in P:
        if ONLY and n not in ONLY: continue
        clear(); g = Geo(sum(map(ord, n))); extra = P[n](g) or []; size = max((max(p) - min(p) for p in zip(*[tuple(q) for pl in g.p for q in pl[0]])))
        fl = n.startswith(("club", "putter", "sail", "motor", "fishing", "seagull", "ball", "phone")) ; ob = mesh(n, g.p, ao=min(max(size * .12, .02), 1.5), rays=40, ground=not fl or n == "ball_washer")
        root = bpy.data.objects.new(n + "_root", None); bpy.context.scene.collection.objects.link(root); obs = [ob] + list(extra)
        for o in obs: o.parent = root
        bpy.context.view_layer.update(); export(OUT + n + ".glb", [root] + obs); d = ob.dimensions; print("PIECE", n, json.dumps({"tris": sum(tris(o) for o in obs if o.type == "MESH"), "size_kb": os.path.getsize(OUT + n + ".glb") // 1024, "dims": [round(d[0], 3), round(d[2], 3), round(d[1], 3)], "nodes": [o.name for o in obs], "materials": sorted({m.name for o in obs if o.type == "MESH" for m in o.data.materials})}), flush=True)
if __name__ == "__main__": main()
