# SPDX-License-Identifier: Apache-2.0
"""Builds each named person from the shared parts."""
import numpy as np
from scipy import ndimage as nd
import body, geo, hair, marks, mh, people, skin
from garment import *
from outfit import *
from paint import *
from skin import Part


def hair_pad(H, h): H.W = [np.pad(w, ((0, 0), (0, len(h.names) - w.shape[1]))) for w in H.W]


def deep_neck(h, v, depth, half=.070, back=.0, inset=0.0):
    """Neckline that comes to a point in front. depth: below the base of the neck."""
    c = h.J["neck"]; ax = np.abs(v[:, 0])
    f = (c[1] - depth + (depth + .012) * (np.clip(ax / half, 0, 1.6)) ** 1.15 - v[:, 1]) * .72
    b = neck_field(h, v, (half + inset, half), .012, .0, back)
    k = smooth(-.02, .03, v[:, 2] - c[2])
    return np.where(v[:, 1] > c[1] - depth - .03, b * (1 - k) + np.minimum(f, .06) * k, .06)


def trunk(h):
    """The body without arms, for rays."""
    if not hasattr(h, "_trunk"):
        from mathutils.bvhtree import BVHTree
        t = tights(h, 1); aw = parts_of(h, t)[0]; h._trunk = BVHTree.FromPolygons(t.v.tolist(), [f for f in t.F if aw[f].max() < .5])
    return h._trunk


def round_body(h, y, n, legs=True):
    """Distance from the middle to the outside of the body at a height, all round, front first."""
    a = np.arange(n) * 2 * np.pi / n; r = np.zeros(n); b = trunk(h); hit = lambda x: [b.ray_cast((x, y, g), (0, 0, -g))[0] for g in (1, -1)]; z = next(q for q in map(hit, (.02, .09, .06, .12, .15)) if None not in q); z = [q[2] for q in z]; c = np.array([0, y, sum(z) / 2])
    for i, d in enumerate(np.stack([np.sin(a), 0 * a, np.cos(a)], 1)):
        q = b.ray_cast((c + d * .5).tolist(), (-d).tolist(), .5)[0]; r[i] = 0 if q is None else np.linalg.norm(np.array(q) - c)
    if r.min() < .03 or legs:  # cloth spans the gap between the legs
        d = np.stack([np.sin(a), np.cos(a)], 1); q = np.stack([d[:, 0] * r, 0 * a, c[2] + d[:, 1] * r], 1); r = hull_ring(q, 0, np.array([0, c[2]]), n, 1)[0]
    return nd.gaussian_filter1d(r, n / 90, mode="wrap"), c


def tuck(h, field, sheets, depth=.0035):
    """Pushes covered skin under the cloth, so it can never show through."""
    from mathutils.bvhtree import BVHTree
    f = field(h.v)[:13380]; ids = np.where(f > -.004)[0]
    for v, F in sheets:
        b = BVHTree.FromPolygons(np.asarray(v).tolist(), [list(map(int, q)) for q in F])
        for i in ids:
            q, n, _, d = b.find_nearest(h.v[i].tolist(), .05)
            if q is None: continue
            n = np.array(n); k = (h.v[i] - np.array(q)) @ n; w = depth * smooth(-.004, .006, f[i])
            if k > -w: h.v[i] = h.v[i] - n * (k + w)


def girdle(h, y, n=64, ease=.012):
    r, c = round_body(h, y, n); a = np.arange(n) * 2 * np.pi / n
    return np.stack([np.sin(a) * (r + ease), np.full(n, y), c[2] + np.cos(a) * (r + ease)], 1)


def slim_skirt(h, y0, y1, flare=.05, ease=.010, n=96, rows=12, vents=(), follow=0.0, back=0.0):
    """A fitted skirt that opens a little below. vents: angles of small pleats.
    follow: how much it keeps to the body instead of spanning hollows."""
    a = np.arange(n) * 2 * np.pi / n; d = np.stack([np.sin(a), np.cos(a)], 1)
    V, A = [], []
    for t in np.linspace(0, 1, rows):
        r, z = round_body(h, y0 + (y1 - y0) * t, n)
        if follow:
            q, z = round_body(h, y0 + (y1 - y0) * t, n, False); r = r + follow * (nd.gaussian_filter1d(q, 3.5, mode="wrap") - r)
        z = z[2]; r = r + ease * (.6 + .4 * t) + flare * t ** 1.8
        r = r + back * t ** 2 * np.clip(-np.cos(a), 0, 1); k = smooth(.45, 1, t)
        w = sum(np.exp(-(((a - q + np.pi) % (2 * np.pi) - np.pi) / .055) ** 2) for q in vents) if len(vents) else 0 * a
        r = r + k * (.004 * np.sin(a * 7 + .6) - .012 * w)
        V.append(np.stack([d[:, 0] * r, np.full(n, y0 + (y1 - y0) * t), z + d[:, 1] * r], 1)); A.append(np.stack([a, np.full(n, t), np.zeros(n)], 1))
    # the hem turned in
    V.append(V[-1] - np.stack([d[:, 0] * .003, 0 * a, d[:, 1] * .003], 1)); A.append(A[-1]); V.append(V[-1] + [0, .025, 0]); A.append(A[-1])
    V, A = np.concatenate(V), np.concatenate(A); m = len(V) // n
    F = [f[::-1] for f in geo.grid(m, n, True)]
    W = np.zeros((len(V), len(h.names))); t = A[:, 1]; sh = .85 * smooth(.1, 1, t); l = smooth(-.07, .07, V[:, 0])
    W[:, h.names.index("pelvis")] = 1 - sh; W[:, h.names.index("thigh_l")] = sh * l; W[:, h.names.index("thigh_r")] = sh * (1 - l)
    B = nearest_w(V, D_v(h), D_w(h), 6); k = (1 - .5 * smooth(.45, 1, t))[:, None]; W = B * k + W * (1 - k)
    pan = np.array([(np.cos(a[f[0] % n]) > 0) * 1 for f in F])
    return V, F, W, A, pan


def D_v(h): return h.v[skirt_ids(h)]
def D_w(h): return h.W[skirt_ids(h)]


def skirt_ids(h):
    b = mh.groups()["helper-tights"]
    return b[h.W[b][:, [i for i, x in enumerate(h.names) if x.startswith(ARM)]].sum(1) < .3]


def rod(P, R, closed=False, k=6):
    """A thin round bar along points."""
    m = len(P); T = (np.roll(P, -1, 0) - np.roll(P, 1, 0)) if closed else np.gradient(P, axis=0); T /= np.linalg.norm(T, axis=1, keepdims=True)
    up = np.where(np.abs(T[:, 1:2]) > .9, [[1.0, 0, 0]], [[0, 1.0, 0]]); S = np.cross(T, up); S /= np.linalg.norm(S, axis=1, keepdims=True); M = np.cross(S, T); a = np.arange(k) * 2 * np.pi / k
    V = np.concatenate([P[i] + R * (np.cos(a)[:, None] * S[i] + np.sin(a)[:, None] * M[i]) for i in range(m)])
    F = geo.grid(m, k, True) + ([[(m - 1) * k + j, (m - 1) * k + (j + 1) % k, (j + 1) % k, j] for j in range(k)] if closed else []); f = F[0]
    return V, [q[::-1] for q in F] if np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]]) @ (V[f[0]] - P[0]) < 0 else F


def jewellery(h, hoop=.013, wrist="r", drop=.075, even=False):
    """Gold hoops, a fine chain with a drop, and a bracelet."""
    J = h.J; V, F, W, n = [], [], [], 0

    def put(v, f, w):
        nonlocal n
        V.append(v); F.extend([[i + n for i in q] for q in f]); W.append(w); n += len(v)
    e = h.v[[i for i in mh.target(mh._names()["l-ear-scale-incr"])[0] if i < 13380]]; e = e[e[:, 1] < np.percentile(e[:, 1], 6)]; e = e[np.argmax(e[:, 0])]
    t = np.arange(18) * 2 * np.pi / 18
    for g in (1, -1): put(*rod(np.stack([np.full(18, g * (e[0] + .001)), e[1] - hoop + .003 + hoop * np.cos(t), e[2] + hoop * np.sin(t)], 1), .0013, True), rigid(h, 18 * 6))
    c = J["neck"]; b = h.bvh(); t = np.arange(48) * 2 * np.pi / 48; t = t - .45 * np.sin(t) if even else t; P = []    # even: more links in front, where the chain bends most
    for a in t:
        y = c[1] + .016 - (.016 + drop) * max(np.cos(a), 0) ** 2.2; o = np.array([0, y, c[2]]); d = np.array([np.sin(a), 0, np.cos(a)]); q = b.ray_cast((o + d * .3).tolist(), (-d).tolist(), .3)
        P.append(np.array(q[0]) + np.array(q[1]) * .0022 if q[0] is not None else o + d * .07)
    P = np.array(P); P = nd.gaussian_filter1d(P, 1.1, axis=0, mode="wrap") + [0, 0, .0006] if even else P
    for _ in range(8 if even else 0):    # never into the skin, between two links neither
        M = np.concatenate([P, (P + np.roll(P, -1, 0)) / 2]); S = [b.find_nearest(x.tolist())[:2] for x in M]; out = np.array([np.dot(x - np.array(a), np.array(g)) for x, (a, g) in zip(M, S)]); up = np.array([g for _, g in S]) * np.maximum(.0026 - out, 0)[:, None]
        P = P + np.where(np.abs(up[:len(P)]) > np.abs(up[len(P):]), up[:len(P)], up[len(P):]); P = P + .25 * (np.roll(P, 1, 0) + np.roll(P, -1, 0) - 2 * P) * (_ < 7)
    v, f = rod(P, .0010, True, 5); put(v, f, nearest_w(v, h.v[:13380], h.W[:13380]))
    v, f = disc(P[0] - [0, .007, 0], np.array([0, .25, 1.0]), .0065, .0022, 10); put(v, f, nearest_w(v, h.v[:13380], h.W[:13380]))
    o, el = J[wrist + "-hand"], J[wrist + "-elbow"]; u = (o - el) / np.linalg.norm(o - el); o = o - u * .035; s1 = np.cross(u, [0, 0, 1.0]); s1 /= np.linalg.norm(s1); s2 = np.cross(u, s1)
    t = np.arange(24) * 2 * np.pi / 24; d = np.cos(t)[:, None] * s1 + np.sin(t)[:, None] * s2
    r = max(np.linalg.norm(np.array(q[0]) - o) for q in (b.ray_cast((o + x * .08).tolist(), (-x).tolist(), .08) for x in d) if q[0] is not None)
    for k in (0, .008): v, f = rod(o + d * (r * .96 + .003) - u * k, .0017, True, 5); put(v, f, rigid(h, len(v), "lowerarm_twist_" + wrist))
    return Part("gold", np.concatenate(V), F, [np.zeros((len(q), 2)) + .5 for q in F], np.concatenate(W), {}, dict(color=np.ones((8, 8, 3)) * rgb("f0c66a"), rough=.28, metal=.9))


SAIGE_LOOKS = {
    # a zip top left open at the neck, a slim white skirt
    "main": dict(hair="waves", top="ff5d50", side="ffffff", trim="ffffff", line="2a2f55", neck=("deep", .200), crop=0.0, arm=.020, skirt="fbf9f5", stripe="ff5d50", short="2a2f55", belt="2a2f55", shoe=("ffffff", "ff6f61", "2a2f55"), glove="ff5d50", zip=True),
    # cropped, for the evening light
    "crop": dict(hair="waves", top="232a4f", side="232a4f", trim="ffc94a", line="ffc94a", neck=("deep", .165), crop=.120, arm=.028, skirt="ff3f7d", stripe="ffc94a", short="232a4f", belt="ff3f7d", shoe=("ffffff", "ff3f7d", "232a4f"), glove="ff3f7d", zip=False),
    # a collar and a visor: within the rules, just
    "club": dict(hair="ponytail", top="fbf9f5", side="fbf9f5", trim="1f8f8a", line="1f8f8a", neck=("collar", .062), crop=0.0, arm=.003, skirt="1b6f78", stripe="fbf9f5", short="124b52", belt="fbf9f5", shoe=("ffffff", "1f8f8a", "124b52"), glove="1f8f8a", zip=True),
}


def saige(kind="main", sp=people.SAIGE, mane=None):
    o = dict(SAIGE_LOOKS[kind]); fit = dict(sp.get("fit", {})); fit.update(fit.pop(kind, {})); o["short"] = fit.get("short_col", o["short"]); h = body.Human(sp); h.bvh()
    h.skull = hair.Skull(h); sk = h.skull; H = (mane or getattr(hair, o["hair"]))(h, sp["hair"])
    knee = h.J["l-knee"][1]; leg = h.J["l-upper-leg"][1] - knee; y1 = knee + leg * .60; hem_bones(h, y1, .17)
    D = Dress(h); t = D.t; J = h.J; col = {k: rgb(v) for k, v in o.items() if isinstance(v, str) and len(v) == 6}; white = rgb("f9f7f3")
    yw = J["spine-4"][1] + .045; sh = J["l-shoulder"][1]
    ys0 = y1 + fit.get("short", .008)    # where the solid shorts end above the hem of the skirt
    f = lambda v: soft_min(yw - .012 - v[:, 1], v[:, 1] - ys0)
    t0 = tights(h, 0); s = t0.cut(f(t0.v)).main(); lie = fit.get("lining")
    lies = lambda y: .003 if lie is None else lie + (.003 - lie) * smooth(ys0 + .05, ys0 + .012, y)    # the shorts lie closer than skin where the skirt hides them
    s.v = s.v + s.normals() * (lies(s.v[:, 1]) + (.003 * smooth(ys0 + .06, ys0, s.v[:, 1]) if lie is None else 0))[:, None]; s = s.rim(.012, .004)
    g = Garment(h, "bottom"); c = np.array([s.v[q].mean(0) for q in s.F])
    g.add(s.v, s.F, s.M @ h.W, panel=(c[:, 0] > 0) * 1 + (c[:, 2] > J["l-upper-leg"][2]) * 2, id=0, boost=.6)
    V, F, W, A, pan = slim_skirt(h, yw, y1, flare=fit.get("flare", .022), ease=fit.get("ease", .010), rows=fit.get("rows", 12), follow=fit.get("follow", 0), back=fit.get("back", 0), vents=(.55, .72, .89) if kind != "club" else tuple(np.arange(12) * np.pi / 6 + .26))
    g.add(V, F, hang(h, V, W, y1), V, panel=pan, id=1)
    lp = girdle(h, yw + .006, 64, .0065); bw = nearest_w(lp, t.v, t.M @ h.W)
    b = band(h, lp, bw, np.array([0, 1.0, 0]), .040, .0030)
    g.add(b[0], b[1], b[2], np.c_[b[0][:, 0], np.repeat([-.5, -.5, -.3, .3, .5, .5], 64), b[0][:, 2]], uv=b[3], ft=b[4], id=2)

    kind_n, depth = fit.get("neck", o["neck"]); half = fit.get("half", .070)
    if kind_n != "collar": nf = lambda v: deep_neck(h, v, depth, half)
    else: nf = lambda v: neck_field(h, v, (.064, .066), .014, depth, .0)
    y_hem = yw - .006 + o["crop"]
    top_f = lambda v, aw: soft_min(nf(v), armhole_field(h, v, aw, fit.get("arm", o["arm"]), pit=fit.get("pit", .10)), v[:, 1] - y_hem)
    s = t.cut(top_f(t.v, D.aw)).main(); N = s.normals(); s.v = geo.fair(s.v, s.F, 30, np.unique(np.concatenate(geo.boundary(s.F)))) + N * .0050
    s0 = s; g2 = Garment(h, "top"); loops = geo.boundary(s0.F); lo = neck_loop(s0.v, s0.F, h); arms = [s0.v[l] for l in loops if .1 < abs(s0.v[l][:, 0].mean())]; hem = [s0.v[l] for l in loops if abs(s0.v[l][:, 0].mean()) < .05 and s0.v[l][:, 1].mean() < yw + .2]
    s = s.rim(.010, .0035); c = np.array([s.v[q].mean(0) for q in s.F]); zc = J["l-shoulder"][2] - .004
    W = s.M @ h.W; k = fit.get("hold", 0)    # the armhole stays with the trunk when an arm goes up
    for sd in "lr" if k else "": W = pull_to(W, h.names, (f"upperarm_{sd}", f"upperarm_twist_{sd}"), (f"clavicle_{sd}",) * 2, k)
    g2.add(s.v, s.F, W, panel=(c[:, 2] > zc) * 1, id=0)
    yb = s0.v[lo][:, 1].min()
    if kind_n == "collar": collar(g2, s0.v[lo], (s0.v, s0.F), h, stand=.013, fall=.038, point=.020, gap=.020, splay=.5, open_=.15)
    if kind_n == "open": collar(g2, s0.v[lo], (s0.v, s0.F), h, stand=.012, fall=.036, point=.016, gap=.085, splay=.5, open_=.6)
    if o["zip"]:
        from mathutils.bvhtree import BVHTree
        q = BVHTree.FromPolygons(s0.v.tolist(), s0.F).ray_cast((0, yb - .010, 1), (0, 0, -1)); p, nn = np.array(q[0]), np.array(q[1])
        for k, r in ((0, .0045), (.010, .0034), (.017, .0034)): V, F = disc(p - [0, k, 0], nn, r, .003); g2.add(V, F, nearest_w(V, s0.v, s0.M @ h.W), id=3)
    nl = [s0.v[lo]]

    def paint_top(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; ax = np.abs(x); fr = z > zc; body_ = i == 0
        # a curved panel narrows the waist
        lim = .098 + .55 * np.maximum(y - yw - .13, 0) - .030 * np.exp(-((y - yw - .03) / .07) ** 2)
        side = smooth(-.0015, .0015, ax - lim) * (y < sh - .06 + 0 * y); seam = np.abs(ax - lim)
        c = mix(np.broadcast_to(col["top"], P.shape), col["side"], side * body_)
        c = mix(c, col["line"], smooth(.0024, .0016, seam) * (y < sh - .06) * body_ * (o["side"] != o["top"]))
        h1 = -.0008 * smooth(.0018, .0004, seam) * (y < sh - .06) + .00003 * np.sin(x * 2400) * np.sin(y * 2400)
        e = np.minimum(edge_dist(P, nl), edge_dist(P, arms)); tr = smooth(.0082, .0072, e) * body_; c = mix(c, col["trim"], tr); h1 = h1 + .0006 * tr
        if o["crop"]: b2 = smooth(.021, .020, edge_dist(P, hem)) * body_; c = mix(c, col["trim"] * .98, b2 * smooth(.016, .0165, edge_dist(P, hem))); h1 = h1 + .0007 * b2
        if o["zip"]:
            zp = fr & body_ & (y < yb - .002); c = np.where((zp & (ax < .0075))[..., None], col["top"] * .86, c); c = np.where((zp & (ax < .0028))[..., None], rgb("e9e6df") * (.72 + .28 * (np.sin(y * 2600) > 0))[..., None], c); h1 = h1 + np.where(zp & (ax < .0028), .0007 * np.sin(y * 2600), 0)
        fo = fbm(np.stack([x * 11, y * 6 + ax * 8, z * 11], -1), 3, 4); h1 = h1 + .0022 * fo; c = c * (1 + .045 * fo)[..., None]
        # small whirl mark
        u, v = x - .066, y - (sh - .085); r = np.hypot(u, v); th = np.arctan2(v, u); c = mix(c, col["trim"], fr * body_ * smooth(.0110, .0103, r) * smooth(-.2, .1, np.sin(th * 3 + r * 300)) * smooth(.0012, .0017, r) * (o["neck"][0] != "deep"))
        d, ed = P[..., 0], P[..., 1] - 5; cc = mix(np.broadcast_to(col["top"], P.shape), col["trim"], smooth(.0014, .0006, np.abs(np.minimum(ed, d + .002) - .0060)))
        c = np.where((i == 2)[..., None], cc, c); h1 = np.where(i == 2, 0, h1); c = np.where((i == 3)[..., None], rgb("f0c66a"), c); h1 = np.where(i == 3, 0, h1)
        return c, h1

    def paint_bottom(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; sk1 = i == 1
        c = np.broadcast_to(col["skirt"], P.shape) * 1.0; h1 = .00003 * np.sin(x * 2400 + z * 2400) * np.sin(y * 2400)
        c = mix(c, col["stripe"], (smooth(.0012, .0004, np.abs(y - y1 - .016) - .0042)) * sk1)
        sd = np.abs(z - J["l-upper-leg"][2] + .004); c = mix(c, col["stripe"], smooth(.0125, .0115, sd) * sk1 * (np.abs(x) > .05)); h1 = h1 - .0008 * smooth(.0016, .0004, np.abs(sd - .0125)) * sk1
        fo = fbm(np.stack([x * 10, y * 5, z * 10], -1), 3, 9); h1 = h1 + .0020 * fo; c = c * (1 + .05 * fo)[..., None]
        c = np.where((i == 0)[..., None], col["short"] * (1 + .04 * fo)[..., None], c)
        t2 = P[..., 1]; c = np.where((i == 2)[..., None], col["belt"], c); h1 = np.where(i == 2, .0004 * smooth(.05, .0, np.abs(np.abs(t2) - .4)), h1)
        return c, h1
    ba = D.base_w(*ARM); D.hide(np.where(edge_dist(h.v, [s0.v[l] for l in loops]) > .018, top_f(h.v, ba), 0), .004, arms=True); D.hide(f(h.v), fit.get("hide", .02))
    tuck(h, lambda v: top_f(v, ba), [(s0.v, s0.F)]); tuck(h, lambda v: soft_min(yw - .012 - v[:, 1], v[:, 1] - ys0 + .010), [(t0.v + t0.normals() * np.where(np.abs(t0.v[:, 0]) < .25, lies(t0.v[:, 1]), .003)[:, None], t0.F)])
    if lie is not None: D.hide(np.where(np.abs(h.v[:, 0]) < .25, np.minimum(h.v[:, 1] - yw + .045, yw + .008 - h.v[:, 1]), -1), 0)    # no skin below the belt
    if o["crop"]: D.hide(np.where((h.v[:, 1] < yw + .01) & (ba < .3), f(h.v), -1), .02)
    def gloved(sd):    # one for each hand, the game shows that of the leading hand
        gs, u, oo = glove(D, sd); g3 = Garment(h, "glove_" + sd); g3.add(gs.v, gs.F, gs.M @ h.W, panel=hand_panels(h, gs, sd), id=0)
        return g3, lambda P, N, i, A: paint_glove(P, N, sd, u, oo), 512

    def paint_glove(P, N, sd, u, oo):
        x = (P - oo) @ u; c = np.broadcast_to(white, P.shape).copy(); back = N @ palm_normal(h, sd); c = mix(c, col["glove"], smooth(.0025, .0015, np.abs(x + .004) - .0035))
        tab = (back < -.35) & (x > -.006) & (x < .022); c = np.where(tab[..., None], col["glove"], c)
        return c, knit(P, 1800, .00006) + .0005 * tab + .0006 * fbm(P * 120, 2, 3)
    a, b_, d = (rgb(q) for q in o["shoe"]); D.thin = dict(glove_l=.27, glove_r=.27, shoes=.72, top=.8, bottom=.8)
    shoes = footwear(D, "low", sock=(-.005, .018), paint=golf_shoe(a, b_, d, white), size=1024)
    D.parts.append(jewellery(h, drop=.055 if kind_n == "deep" else .02, even=sp.get("chain_even", False))); cloth = dict(top=(g2, paint_top, 2048), bottom=(g, paint_bottom, 1024), glove_l=gloved("l"), glove_r=gloved("r"), shoes=shoes)
    if o["hair"] == "ponytail":
        V, F, I, A = visor(h, sk, None, J["l-eye"][1] + .080, sk.C[1] + .052, band=.032, hair=.016); g4 = Garment(h, "hat")
        for k in range(3):
            m = [q for q, i in zip(F, I) if i == k]; ids = np.unique(np.concatenate(m)); mp = {a: b for b, a in enumerate(ids)}
            g4.add(V[ids], [[mp[a] for a in q] for q in m], rigid(h, len(ids)), A[ids], uv=visor_uv(A, m, k), ft=visor_ft(m, k), id=k)
        bv, bf = H.band; g4.add(bv, bf, rigid(h, len(bv)), id=5)

        def paint_hat(P, N, i, A):
            a, z, e = P[..., 0], P[..., 1], P[..., 2]; c = np.broadcast_to(white, P.shape).copy()
            c = np.where((((i == 0) & (np.abs(np.abs(z) - .36) < .05)) | ((i == 1) & (np.abs(e - .006) < .0016)) | (i == 2) | (i == 5))[..., None], col["trim"], c)
            u, v = a / 100, z * .28; r = np.hypot(u, v); th = np.arctan2(v, u); c = np.where(((i == 0) & (r < .075) & (np.abs(a) < 20) & (np.sin(th * 3 + r * 45) > -.1))[..., None], col["trim"], c)
            return c, np.where(i == 1, .0003 * smooth(.0008, .0002, np.abs((e * 1000 % 9) / 1000 - .0045)), 0)
        cloth["hat"] = (g4, paint_hat, 512)
    hair_pad(H, h)
    return h, D, H, cloth


def saige_b(): return saige("crop")


def saige_c(): return saige("club")


def saige_v2(kind="main"):
    import hair_a, head_a
    return saige(kind, head_a.SAIGE, hair_a.tail if kind == "club" else hair_a.loose_waves)


def saige_v5(kind="main"):
    import hair_a, head_a
    return saige(kind, head_a.SAIGE_3, hair_a.tail if kind == "club" else hair_a.loose_waves)


def saige_v5_b(): return saige_v5("crop")


def saige_v5_c(): return saige_v5("club")


def saige_v6(kind="main"):
    import hair_a, head_a
    return saige(kind, head_a.SAIGE_4, hair_a.tail if kind == "club" else hair_a.loose_waves)


def saige_v6_b(): return saige_v6("crop")


def saige_v6_c(): return saige_v6("club")


def saige_v7(kind="main"):
    import hair_c, head_a
    return saige(kind, head_a.SAIGE_7, hair_c.silk_tail if kind == "club" else hair_c.silk_waves)


def saige_v7_b(): return saige_v7("crop")


def saige_v7_c(): return saige_v7("club")


def saige_v2_b(): return saige_v2("crop")


def saige_v2_c(): return saige_v2("club")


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


def leg_panels(h, s, rest=None, back=0.0):
    """Front and back of each leg. back: how far the outer seam lies behind the middle, away from a stripe."""
    v = s.v if rest is None else rest
    c = np.array([v[q].mean(0) for q in s.F]); ax = leg_axis(h, c)
    return (c[:, 0] > 0) * 1 + (c[:, 2] > ax[:, 2] - back * (np.abs(c[:, 0]) > np.abs(ax[:, 0]))) * 2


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


def rumple(P, k=1.0, seed=3, lie=(5, 17, 5)):
    """Soft folds of worn cloth that lie across the body, the same all the way round. Returns the height in metres and how deep in a fold a place is, 0 to 1."""
    w = np.stack([fbm(P * 5, 2, seed + 7), fbm(P * 5, 2, seed + 8), fbm(P * 5, 2, seed + 9)], -1); q = P + w * .045; slope = q[..., 1] + .35 * np.abs(q[..., 0]) * np.tanh(4 * w[..., 0] + .4)
    a = fbm(np.stack([q[..., 0] * lie[0], slope * lie[1], q[..., 2] * lie[2]], -1), 2, seed); on = smooth(-.25, .30, fbm(P * 7, 2, seed + 3))
    return k * .0085 * a * on, np.clip(smooth(.05, -.42, a) * on * k, 0, 1)


def blots(c, P, spots, seed=4):
    """Stains as soft uneven blobs in space, so none of them ends at a seam. spots: place, size, colour, strength."""
    q = fbm(P * 42, 4, seed)
    for at, r, t, w in spots:
        d = np.linalg.norm((P - np.array(at)) * [1, .85, .8], axis=-1) + r * .55 * q; c = mix(c, rgb(t), w * smooth(r, r * .45, d) * (.75 + .5 * smooth(r * .55, r * .8, d)))
    return c


def paint_trousers(h, base, y_top, hem, dirt=0.0, crease=True, cuff=.03, seam=None, even=False):
    hp = h.J["l-upper-leg"][1]; seam = base * .72 if seam is None else seam

    def f(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; ax = np.abs(x)
        c = np.broadcast_to(base, P.shape).copy()
        L = leg_axis(h, P.reshape(-1, 3)).reshape(P.shape); L = np.mean([leg_axis(h, P.reshape(-1, 3) + [0, q, 0]).reshape(P.shape) for q in np.linspace(-.13, .13, 9)], 0) if even else L; dx, dz = np.abs(x - L[..., 0]), z - L[..., 2]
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
        rh, deep = rumple(P, .9 * min(dirt + .2, 1), 31); low = np.exp(-((y - h.J["l-knee"][1] - .01) / .07) ** 2) + np.exp(-((y - hp + .05) / .06) ** 2) + .8 * smooth(hem + .16, hem + .02, y); h1 = h1 + rh * (.45 + .8 * low); c = c * (1 - .34 * deep * (.4 + .6 * np.clip(low, 0, 1)))[..., None]
        if dirt > .9:    # the back sees as much of life as the front
            kn = h.J["l-knee"][1]; b2 = N[..., 2] < .15; n3 = fbm(P * 24, 4, 17); seat = np.exp(-((y - hp - .005) / .060) ** 2 - ((ax - .085) / .060) ** 2) * b2
            c = mix(c, np.clip(base * 1.25, 0, 1), np.clip(.55 * seat * (.6 + n3), 0, .5)); c = mix(c, base * [.60, .52, .42], np.clip(.75 * smooth(kn - .06, hem + .01, y) * smooth(-.35, .45, n3 + .35 * smooth(hem + .12, hem, y)) + .8 * smooth(.62, .72, noise(P * 160, 5)) * smooth(kn - .02, hem + .06, y), 0, .5) * (.4 + .6 * b2))
            zb = L[..., 2].min() - .10; c = blots(c, P, (((.100, hp - .045, zb), .052, "61752f", .55), ((-.075, hp - .13, zb), .034, "5a4a35", .5), ((-.12, kn + .10, zb + .02), .030, "61752f", .45), ((.15, hp - .20, zb + .09), .032, "4e4132", .5), ((-.17, hp - .12, zb + .10), .036, "57462f", .45), ((.12, kn - .13, zb + .03), .040, "544630", .5)), 19)
            w = np.maximum(np.abs(ax - .085) - .030, np.abs(y - hp - .000) - .030); c = mix(c, np.clip(base * 1.3, 0, 1), .45 * smooth(.004, .0, np.abs(w)) * b2 * (x > 0))    # the wallet
        if dirt > 1:  # grass on the knees, grease on the thigh, washed-out seams
            q = fbm(P * 38, 3, 21); g = np.exp(-(((y - k + .012) / .055) ** 2 + (dx / .055) ** 2)) * fr * (z > L[..., 2]); c = mix(c, rgb("5f7a2f") * .9, np.clip(1.5 * g * (.45 + q), 0, .8))
            for px, py, r, t in ((.115, hp - .16, .030, "4a3a2a"), (-.09, hp - .24, .022, "5a4630"), (-.13, hp + .01, .017, "6b2f1d"), (.10, k + .16, .014, "4a3a2a")):
                b = np.hypot(x - px, (y - py) * .8) + .012 * q; c = mix(c, rgb(t), .55 * smooth(r, r * .55, b) * fr)
            c = mix(c, np.clip(base * 1.22, 0, 1), .45 * smooth(.022, .0, np.minimum(np.abs(dz + .004) * out + ~out, 1)) + .35 * smooth(.05, .0, dx) * fr * smooth(k + .08, hp - .1, y) * (n > -.1))
            c = mix(c, rgb("efe6cf"), smooth(hem + .010 + .006 * q, hem + .002, y) * .8)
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


def crappy_b(): return crappy(away=True)


def crappy_v4(away=False):
    import hair_a, head_a
    return crappy(away, head_a.CRAPPY, hair_a.short_crop, dict(l=.04))


def crappy_v4_b(): return crappy_v4(True)


def crappy(away=False, sp=people.CRAPPY, mane=hair.shaggy, longer=None):
    h = body.Human(sp); h.bvh(); h.skull = hair.Skull(h, bool(longer))
    H = mane(h, sp["hair"]); y_hem = h.J["l-upper-leg"][1] - .13; hem_bones(h, y_hem, .20); D = Dress(h); t = D.t; n = h.names
    teal, cream, orange, dark = rgb("0f6a72"), rgb("f7edd6"), rgb("f27a21"), rgb("0a3c43")
    body_ = cream if away else teal; yoke = teal if away else cream
    hip = D.hip
    # trousers
    yt = h.J["spine-4"][1] + .02; hem = h.J["l-ankle"][1] - .025
    s, d = trousers(D, yt, hem, .014, .098, .108, slack=-.055)
    worn = (d, s.F); wornW = s.M @ h.W
    g = Garment(h, "bottom"); W = s.M @ h.W
    y_keep = hip + (-.055 if longer else .045)    # nothing of them comes through what hangs over them
    k = [min(s.v[q][:, 1]) < y_keep for q in s.F]
    q2 = Sheet(s.F, s.M, s.v).keep(k); q3 = Sheet(s.F, s.M, d).keep(k)
    r, rest = seal(q2, q2.v, q3.v)
    legs = r, rest, leg_panels(h, r, rest)
    # jersey
    La = h.arm(h.J["l-hand"][None])[0][0]; Ls = La * .66    # sleeves pushed up over the elbow
    fj = lambda v, aw: soft_min(neck_field(h, v, (.100, .092), .010, .066, .004), sleeve_field(h, v, aw, Ls), v[:, 1] - (hip + .005))
    s = t.cut(fj(t.v, D.aw)).main(); W = s.M @ h.W
    aw = sum(W[:, i] for i, b in enumerate(n) if b.startswith(ARM))
    hold = np.unique(np.concatenate(geo.boundary(s.F)))
    v = geo.fair(s.v, s.F, 30, hold); N = vnormals(v, s.F)
    y = v[:, 1]; sh = h.J["l-shoulder"][1]
    v = v + N * (.015 + (1 - aw) * .046 * smooth(sh, hip, y))[:, None]
    ta, _ = h.arm(v); ax = arm_axis(h, v)
    R = np.interp(ta, [0, .10, Ls * .6, Ls * .80, Ls], [.0, .096, .094, .088, .058]) + .011 * np.sin((ta - Ls) * 150 + 3 * v[:, 2] * 12) * smooth(Ls * .45, Ls * .8, ta)
    v = tube(v, ax, R, smooth(.35, .8, aw))
    cz = np.array([0, h.J["spine-3"][2] + .01])
    a = np.stack([v[:, 0] * .0, y, np.full(len(v), cz[1])], 1); dd = v - a
    rr = np.linalg.norm(dd * [1 / 1.22, 1, 1], axis=1); rm = .172 * smooth(sh - .10, sh - .25, y) * (1 - smooth(.05, .3, aw))
    v = a + dd * (1 + np.clip(rm / np.maximum(rr, 1e-6) - 1, 0, 1) * .8)[:, None]
    v = geo.relax(v, s.F, 4)
    m = smooth(hip + .24, hip, v[:, 1]) * (aw < .3); v[:, 1] -= m * (.135 + .020 * smooth(-.12, .12, v[:, 0]) + .025 * (v[:, 2] < cz[1]))
    if longer: v = geo.relax(v, s.F, 6) + vnormals(v, s.F) * (.007 * fbm(v * [9, 5, 9] + [.3, 0, 0], 3, 6) * smooth(hip + .42, hip + .20, v[:, 1]))[:, None]    # uneven, so it does not fold along the middle
    rest = v.copy()
    lo = neck_loop(v, s.F, h); nk = np.linalg.norm(v[:, None] - v[lo][None, ::3], axis=2).min(1)
    pin = np.where(nk < .012, 1.0, .25 * smooth(.10, .02, nk))
    bodyv = h.v[:13380].copy()
    d = drape(v, s.F, bodyv, h.bodyF, pin, 45, 3, .12, .35, gap=.006, shrink=-.05, over=worn)
    d = geo.relax(d, s.F, 1, .5)
    if longer:    # flat over the spine and the seat, not folded in along the middle
        m = (smooth(.085, .03, np.abs(rest[:, 0])) * (rest[:, 2] < cz[1]) * smooth(.3, .1, aw) * smooth(rest[:, 1].min() + .05, rest[:, 1].min() + .14, rest[:, 1]))[:, None]
        for _ in range(40): d = d * (1 - m) + geo.relax(d, s.F, 1, .6) * m
        q = np.where(rest[:, 1] < hip + .10)[0]; d[q] = outside(d[q], *worn, .009, 9)
        fold = rumple(rest, 2.6, 41)[0] * smooth(sh - .10, sh - .24, rest[:, 1]) * smooth(rest[:, 1].min() + .01, rest[:, 1].min() + .07, rest[:, 1]) * (1 - .6 * aw); d = d + vnormals(d, s.F) * np.maximum(fold, -.006)[:, None]    # the folds that are painted later
        low = rest[:, 1].min(); d[:, 1] += .0375 * np.exp(-(rest[:, 0] / .065) ** 2) * smooth(-.054, -.107, d[:, 2]) * smooth(low + .18, low + .015, rest[:, 1])    # shorter in the middle of the back, or it hangs to a point between the legs
    r, rest2 = seal(s, rest, d, .014, .004)
    W2 = hem_weights(r.v, r.M @ h.W, *worn, wornW, hip + .15, hip + .02, parts_of(h, r)[0])
    seat = smooth(.10, .05, np.abs(r.v[:, 0])) * smooth(cz[1] - .02, cz[1] - .08, r.v[:, 2]) if longer else 0    # there it lies on the trousers and goes with them
    W2 = hang(h, r.v, W2, y_hem, smooth(.25, .05, parts_of(h, r)[0]) * (1 - .85 * seat), .21 if longer else .17)
    q, qr, qp = legs; g.add(q.v, q.F, tucked(q.v, q.M @ h.W, r.v, W2, d[min(geo.boundary(s.F), key=lambda l: rest[l][:, 1].mean())]) if longer else q.M @ h.W, qr, panel=qp, id=0)
    c = np.array([rest2[q].mean(0) for q in r.F]); pan = top_panels(h, r, rest2)
    zc = h.J["l-shoulder"][2] - .005
    g2 = Garment(h, "top"); g2.add(r.v, r.F, W2, rest2, panel=pan, id=0)
    loops = geo.boundary(s.F); L0 = [rest[l] for l in loops]
    neckl = [rest[lo]]; hemy = rest[:, 1].min()
    crest = marks.walrus(teal, cream, orange); no, nf = marks.number("73"); nm = marks.word("RUSTPORT")
    J = h.J; cy = sh - .175

    def paint_jersey(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; ax = np.abs(x); ta = A["arm"]; sg = P.shape[:2]
        aax = arm_axis(h, P.reshape(-1, 3)).reshape(P.shape)
        arm = (ta > .055) & (np.linalg.norm(P - aax, axis=-1) < .125) & (ax > J["l-shoulder"][0] + .01)
        fr = N[..., 2] > 0
        c = np.broadcast_to(body_, P.shape).copy()
        # yoke over the shoulders
        yk = np.where(arm, ta - .085, sh - .035 - y)
        if longer: k = smooth(J["l-shoulder"][0] - .045, J["l-shoulder"][0] + .045, ax); yk = (sh - .035 - y) * (1 - k) + (ta - .085) * k
        c = mix(c, yoke, smooth(.0012, -.0012, yk)); c = mix(c, orange, smooth(.0012, -.0012, np.abs(yk - .009) - .009))
        # bands on the body hem and the sleeves
        def bands(q, c):
            for a, b, k in ((.030, .052, orange), (.052, .100, yoke), (.100, .122, orange)):
                c = mix(c, k, smooth(a - .001, a + .001, q) * smooth(b + .001, b - .001, q))
            return c
        c = np.where(arm[..., None], bands(Ls + .012 - ta, c), bands(y - hemy - .02, c))
        h1 = .00022 * np.sin(x * 1500 + z * 1500) * np.sin(y * 1500) + cloth_folds(P, .9); rh, deep = rumple(P, 1.0, 41); waist = .45 + .55 * smooth(sh - .16, sh - .34, y); h1 = h1 + rh * waist
        # crest, name and number
        w = .265; cc, a = marks.stamp(c, crest, x / w + .5, (y - cy) / w + .5); k = fr & ~arm
        c = np.where(k[..., None], cc, c); h1 = h1 + np.where(k, a, 0) * .0009
        w = .30; u, v2 = .5 - x / w, (y - (cy - .03)) / w + .5
        for m, q in ((no, orange), (nf, teal if away else cream)):
            cc, a = marks.stamp(c, marks.mask_img(m, q), u, v2); k = ~fr & ~arm
            c = np.where(k[..., None], cc, c); h1 = h1 + np.where(k, a, 0) * .0005
        if longer:    # the number again on both sleeves
            q = P - aax; w = .100; side = np.sign(x); f = (q @ np.array([0, .7, 0]) + q[..., 0] * side * .7) > .02
            for m, col in ((no, orange), (nf, teal if away else cream)): cc, a = marks.stamp(c, marks.mask_img(m, col), .5 - side * q[..., 2] / w, (.158 - ta) / w + .5); k = arm & f; c = np.where(k[..., None], cc, c); h1 = h1 + np.where(k, a, 0) * .0005
        cc, a = marks.stamp(c, marks.mask_img(nm, cream if away else dark), .5 - x / .30, (y - (sh - .004)) / .056 + .5); k = ~fr & ~arm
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
            h1 = h1 - (.0004 if longer else .0010) * smooth(.0014, .0003, q); c = c * (1 - (.04 if longer else .18) * smooth(.0013, .0004, q))[..., None]
        ed = edge_dist(P, L0)
        h1 = h1 - .0008 * smooth(.0013, .0004, np.abs(ed - .022)) + .0005 * smooth(.0008, .0003, np.abs(ed - .019)) * (np.sin((x + y + z) * 1500) > -.3)
        # years of washing, and lunch
        q = fbm(P * 14, 4, 12); wear = np.clip(.16 + .30 * q + .22 * smooth(sh - .10, sh, y), 0, .5); c = mix(c, c * .55 + .42 * rgb("e9dcc0"), wear)
        c = mix(c, c * [.62, .50, .36], np.clip(.75 * smooth(hemy + .13, hemy, y + .05 * q) * (.35 + q), 0, .55) * ~arm)
        for px, py, r, t in ((.045, sh - .30, .017, "7a3b1c"), (.062, sh - .335, .009, "7a3b1c"), (-.085, sh - .215, .012, "8a6a22"), (-.02, sh - .385, .022, "5a4a35")):
            c = mix(c, rgb(t), .7 * smooth(r, r * .6, np.hypot(x - px, y - py) + .006 * q) * fr * ~arm)
        u, v2 = x + .105, y - hemy - .185; b = np.maximum(np.abs(u + .2 * v2), np.abs(v2 - .15 * u)); k = fr & ~arm
        c = mix(c, rgb("c9543a") * (1 + .12 * np.sign(np.sin(u * 420) * np.sin(v2 * 420)))[..., None], smooth(.0275, .0265, b) * k); h1 = h1 + .0010 * smooth(.0275, .0262, b) * k
        c = mix(c, cream, smooth(.0014, .0007, np.abs(b - .0235)) * (np.sin((u + v2) * 900) > 0) * k)
        if longer:    # lived in from every side: deep folds, sweat between the shoulders, grass, beer, a mended tear
            c = c * (1 - .46 * deep * waist)[..., None]; back = N[..., 2] < .1; zb, zf = cz[1] - .15, cz[1] + .15
            c = mix(c, c * [.80, .84, .84], .75 * np.clip(np.exp(-((x + .004) / .075) ** 2 - ((y - sh + .15) / .13) ** 2) * (.8 + q) + .8 * np.exp(-((np.linalg.norm(P - [0, sh - .13, cz[1]], axis=-1) - .22) / .05) ** 2) * smooth(sh - .05, sh - .12, y) * smooth(.11, .15, ax) * ~arm, 0, 1) * (back | (ax > .12)))
            c = blots(c, P, (((-.105, hemy + .16, zb), .060, "5d7030", .60), ((-.150, hemy + .25, zb + .05), .034, "5d7030", .45), ((.090, hemy + .13, zb), .036, "5a4a35", .45), ((.120, sh - .20, zb + .02), .026, "6b4a2a", .40), ((-.205, hemy + .19, cz[1] + .01), .062, "5a4630", .60), ((-.200, hemy + .31, cz[1] - .05), .030, "5d7030", .60), ((-.21, hemy + .06, cz[1] - .05), .040, "5d7030", .45), ((.205, hemy + .16, cz[1] + .02), .060, "6a4526", .60), ((.20, hemy + .28, cz[1] - .04), .034, "5d7030", .55), ((.03, hemy + .05, zf), .040, "5a4a35", .45),
                              ((J["r-elbow"][0] + .03, J["r-elbow"][1] + .03, J["r-elbow"][2] - .05), .036, "5d7030", .5), ((J["l-elbow"][0] - .02, J["l-elbow"][1] + .04, J["l-elbow"][2] - .05), .030, "6b4a2a", .45)), 23)
            chip = smooth(.30, .40, fbm(P * [60, 150, 60], 3, 29) + .22 * deep); w = .30; u, v2 = .5 - x / w, (y - (cy - .03)) / w + .5; on = marks.stamp(np.zeros(P.shape), marks.mask_img(no, cream), u, v2)[1] * back * ~arm; c = mix(c, body_ * .92, .55 * chip * on)    # the print flakes off
            u, v2 = x - .075, y - hemy - .235; l = np.abs(u - .35 * v2 - .004 * np.sin(v2 * 160)); t = smooth(.034, .030, np.abs(v2)) * back * ~arm; c = mix(c, dark, .8 * smooth(.0022, .0010, l) * t); st = smooth(.0085, .0070, l) * (np.sin(v2 * 900) > .45) * t; c = mix(c, cream, st); h1 = h1 + .0010 * st
        return c * (1 + .07 * fbm(P * 8, 3, 2))[..., None], h1

    # an old T-shirt below: seen at the neck and under the hem
    cr, cf, cd = ((.090, .089), .072, .150) if longer else ((.086, .080), .048, .115)
    sheet = t.cut(soft_min(neck_field(h, t.v, cr, -.014, cf, .0), cd - np.linalg.norm((t.v - J["neck"] + [0, .02, 0]) * np.stack([np.ones(len(t.v)), .8 + (1.1 * smooth(.01, -.03, t.v[:, 2] - J["neck"][2]) if longer else 0), np.ones(len(t.v))], 1), axis=1), .3 - D.aw)).main(); sheet.v = sheet.v + sheet.normals() * .004
    for l in geo.boundary(sheet.F): sheet.v[l] = nd.gaussian_filter1d(sheet.v[l], 3.0, axis=0, mode="wrap")
    tl = neck_loop(sheet.v, sheet.F, h); q = sheet.v[tl]; a = np.stack([np.ones(len(q)), q[:, 2], q[:, 2] ** 2, q[:, 0] ** 2], 1)
    sheet.v[tl, 1] = a @ np.linalg.lstsq(a, q[:, 1], rcond=None)[0]; sheet.v = geo.relax(sheet.v, sheet.F, 3, .5, hold=np.unique(np.concatenate(geo.boundary(sheet.F))))
    if longer:    # nowhere below the skin
        for _ in range(4): sheet.v = geo.relax(outside(sheet.v, h.v[:13380], h.bodyF, .0045, 9), sheet.F, 1, .3, hold=tl)
        sheet.v = outside(sheet.v, h.v[:13380], h.bodyF, .0040, 9)
    tee = Garment(h, "tee"); rr2 = sheet.rim(.008, .003); tee.add(rr2.v, rr2.F, rr2.M @ h.W, id=0); teeL = [sheet.v[tl]]
    hl = min(loops, key=lambda l: rest[l][:, 1].mean()); base = d[hl]; bw = W2[hl]; m = len(hl); ang = np.arctan2(base[:, 0], base[:, 2] - cz[1]); inn = np.array([0, 0, cz[1]]) * [1, 0, 1]
    ring = lambda sc, dy: np.stack([base[:, 0] * sc, base[:, 1] + dy, inn[2] + (base[:, 2] - inn[2]) * sc], 1)
    low = -.030 - .016 * np.sin(ang + .8) - .006 * np.sin(ang * 5); low = low * (1 - .75 * np.exp(-(ang / .55) ** 2)) if longer else low; V = np.concatenate([ring(.95, .05), ring(.965, .0), ring(.975, low * .6), ring(.975, low), ring(.96, low + .002), ring(.95, .02)])
    tw = np.tile(bw, (6, 1)); q = geo.grid(6, m, True); f0 = q[2 * m]; mid = V[f0].mean(0); nn = np.cross(V[f0[1]] - V[f0[0]], V[f0[2]] - V[f0[0]])
    if nn @ ((mid - inn) * [1, 0, 1]) < 0: q = [z[::-1] for z in q]
    tee.add(V, q, tw, V, id=1)

    def paint_tee(P, N, i, A):
        c = np.broadcast_to(rgb("d9d3c4"), P.shape) * (1 + .10 * fbm(P * 30, 3, 4))[..., None]; e = np.where(i == 0, edge_dist(P, teeL), 1)
        c = c * (1 - .22 * smooth(.0165, .0155, e) * smooth(.0135, .0145, e))[..., None]; c = mix(c, rgb("a58d62"), .35 * smooth(.02, .0, e))
        return c, .0004 * np.sin((P[..., 0] + P[..., 2]) * 1700) * (e < .015) + cloth_folds(P, .6, 8)

    D.hide(fj(h.v, D.base_w(*ARM)), .025, arms=True)
    boot = footwear(D, "boot", sole=.026, ease=.008, wide=.008, laces=6, paint=work_boot(rgb("b5803f"), rgb("4a3828"), rgb("c9542b"), 1.1), rough=.7, longer=longer)
    D.thin = dict(shoes=.7, top=.82, bottom=.80)
    hair_pad(H, h)
    return h, D, H, dict(top=(g2, paint_jersey, 2048), tee=(tee, paint_tee, 512), bottom=(g, paint_trousers(h, rgb("4d5563" if away else "a9a08a"), yt, hem, 1.5, False), 1024), shoes=boot)


def plaid(u, v, base, dark, line, size=.058):
    """Woven check. u and v run across and along, in metres."""
    def yarn(t):
        q = (t / size) % 1; c = mix(np.broadcast_to(base, t.shape + (3,)), dark, smooth(.0, .02, q) * smooth(.44, .42, q))
        c = mix(c, dark, .75 * smooth(.030, .018, np.abs(q - .93))); return mix(c, line, smooth(.026, .014, np.abs(q - .69)) + .9 * smooth(.020, .010, np.abs(q - .22)))
    k = (.5 + .30 * np.sin((u + v) * 2 * np.pi / .0016))[..., None]
    return yarn(u) * k + yarn(v) * (1 - k)


def crappy_v3_c():
    """A checked shirt, worn open over a T-shirt, and loose jeans."""
    import hair_a, head_a
    sp = head_a.CRAPPY; h = body.Human(sp); h.bvh(); h.skull = hair.Skull(h, True); H = hair_a.short_crop(h, sp["hair"])
    J = h.J; y_hem = J["l-upper-leg"][1] - .11; hem_bones(h, y_hem, .20); D = Dress(h); hip = D.hip; sh = J["l-shoulder"][1]; cz = J["spine-3"][2] + .01
    red, navy, gold, grey, denim = rgb("a8402c"), rgb("22304a"), rgb("e8c777"), rgb("d8d4c6"), rgb("3f5674")
    yt = J["spine-4"][1] + .02; hem = J["l-ankle"][1] - .025
    s, d = trousers(D, yt, hem, .014, .100, .106, slack=-.055); worn, wornW = (d, s.F), s.M @ h.W
    k = [min(s.v[q][:, 1]) < hip + .06 for q in s.F]; r, rest = seal(Sheet(s.F, s.M, s.v).keep(k), Sheet(s.F, s.M, s.v).keep(k).v, Sheet(s.F, s.M, d).keep(k).v)
    g = Garment(h, "bottom"); legs = r, rest, leg_panels(h, r, rest)
    La = h.arm(J["l-hand"][None])[0][0]; Ls = La * .62; cut = hip + .005
    slit = lambda y: np.interp(y, [cut, sh - .12, sh + .03], [.080, .052, .034])
    opening = lambda v: np.where(v[:, 2] > cz, np.abs(v[:, 0]) - slit(v[:, 1]), .2)
    s1, rs1, d1, f1 = shirt(D, (.088, .089), -.006, .075, .13, cut, .010, .060, waist=.016, extend=.055, over=worn, slack=-.02)
    under = (np.concatenate([d1, d]), [list(q) for q in s1.F] + [[i + len(d1) for i in q] for q in s.F])
    s2, rs2, d2, f2 = shirt(D, (.092, .086), .008, .044, Ls, cut, .020, .080, .074, waist=.040, extend=.125, over=under, slack=-.035, frames=40, bend=.35, front_open=opening)
    d2 = outside(d2, *under, .007, 9); d2 = geo.relax(d2, s2.F, 2, .4)
    for q in (1, -1): d2 = d2 - np.array([q * .58, -.06, .81]) * (.014 * np.exp(-(np.linalg.norm(d2 - [q * .159, sh - .173, cz + .174], axis=1) / .048) ** 2 / 2))[:, None]    # room for the arms in front of the armpits
    d2 = outside(d2, *under, .006, 9)

    def put(g, s, rest, d, depth, **k):
        r, rr = seal(s, rest, d, depth, .003); a = parts_of(h, r)[0]
        W = hang(h, r.v, hem_weights(r.v, r.M @ h.W, *worn, wornW, hip + .15, hip + .02, a), y_hem, smooth(.25, .05, a)); g.add(r.v, r.F, W, rr, panel=top_panels(h, r, rr), **k)
        return r.v, W
    k = np.minimum(f2(rs1, parts_of(h, s1)[0]), opening(rs1)); kp = [k[q].min() < .040 for q in s1.F]; a, b = Sheet(s1.F, s1.M, rs1).keep(kp), Sheet(s1.F, s1.M, d1).keep(kp)
    g1 = Garment(h, "tee"); put(g1, a, a.v, b.v, .010, id=0); teeL = [rs1[neck_loop(rs1, s1.F, h)]]
    g2 = Garment(h, "top"); over = put(g2, s2, rs2, d2, .012, id=0); W2 = s2.M @ h.W
    loops = geo.boundary(s2.F); main = max(loops, key=len); q = d2[main]; q = q[q[:, 1] < hip]; r, rest, k = legs; g.add(r.v, r.F, tucked(r.v, r.M @ h.W, *over, q), rest, panel=k, id=0); q = rs2[main]; on = (neck_field(h, q, (.092, .086), .008, .044) < .012) & (q[:, 1] > sh - .10) & (opening(q) > -.004)
    i = np.where(on & ~np.roll(on, 1))[0]; i = max(i, key=lambda j: next(n for n in range(1, len(q) + 1) if n == len(q) or not on[(j + n) % len(q)])); n = 1
    while on[(i + n) % len(q)] and n < len(q): n += 1
    p = d2[np.array(main)[(i + np.arange(n)) % len(q)]]; e = (p[0] + p[-1]) / 2; ring = np.concatenate([p, [[0, e[1] - .004, e[2] + .010]]])
    collar(g2, ring, (d2, s2.F), h, stand=.020, fall=.050, point=.024, gap=abs(p[0][0]) + .004, lift=.005, splay=.7, open_=.6)
    for sd, m in (("l", 1), ("r", -1)):    # sleeves rolled over the elbow
        l = min(loops, key=lambda l: np.linalg.norm(rs2[l].mean(0) * [m, 1, 1] - (J["l-elbow"]))); p = resample(d2[l], 30); u = J[sd + "-hand"] - J[sd + "-elbow"]; u = u / np.linalg.norm(u); c = p.mean(0); p = c + (p - c) * 1.03 - u * .016
        b = band(h, p, nearest_w(p, d2, W2), u, .046, .0055); g2.add(b[0], b[1], b[2], np.c_[np.tile(np.arange(30) / 30 * .46, 6), np.repeat([-.5, -.5, -.3, .3, .5, .5], 30) * .046, b[0][:, 2]], uv=b[3], ft=b[4], id=4)
    from mathutils.bvhtree import BVHTree
    t = BVHTree.FromPolygons(d2.tolist(), s2.F); front = d2[np.array(main)]; front = front[(front[:, 2] > cz) & (front[:, 0] < 0) & (front[:, 1] < sh - .10)]
    for y in np.arange(sh - .13, y_hem + .06, -.085):
        x = front[np.argmin(np.abs(front[:, 1] - y)), 0] - .014; q = t.ray_cast((x, y, 1), (0, 0, -1))
        if q[0] is not None: V, F = disc(np.array(q[0]), np.array(q[1]), .0055, .0022); g2.add(V, F, nearest_w(V, d2, W2), id=3, boost=.7)
    edge = [rs2[l] for l in loops]; jeans = paint_trousers(h, denim, yt, hem, .95, False, seam=rgb("c9984f")); zc = J["l-shoulder"][2] - .005

    def paint_shirt(P, N, i, A):
        x, y, z = P[..., 0], P[..., 1], P[..., 2]; ta = A["arm"]; o = arm_axis(h, P.reshape(-1, 3)).reshape(P.shape); q = P - o; fr = z > zc
        arm = (ta > .035) & (np.linalg.norm(q, axis=-1) < .13) & (np.abs(x) > J["l-shoulder"][0] + .01)
        u = np.where(arm, np.arctan2(q[..., 2], q[..., 1]) * .085, np.where(y > sh - .03, x, np.arctan2(x, z - cz) * .165)); v = np.where(arm, ta, y)
        c = plaid(u, v, red, navy, gold); c = np.where((i == 2)[..., None], plaid(P[..., 0], P[..., 1], red, navy, gold), c); c = np.where((i == 4)[..., None], plaid(P[..., 1], P[..., 0], red, navy, gold) * .92, c)
        ed = edge_dist(P, edge); body_ = i == 0; h1 = .00010 * np.sin((u + v) * 3900) + cloth_folds(P, 1.1, 14) * body_
        pk = np.maximum(np.abs(np.abs(x) - .105) - .043, np.abs(y - (sh - .165)) - .050); flap = np.abs(y - (sh - .143)) * (pk < 0) + (pk >= 0)    # breast pockets
        for w in (np.where(fr & ~arm, np.abs(pk), 1), np.where(fr & ~arm, flap, 1), np.where(arm, np.abs(ta - .040), 1), np.abs(ed - .028), np.where(~fr & ~arm, np.abs(y - sh + .055), 1)):
            c = mix(c, c * .58, .8 * smooth(.0016, .0005, w) * body_); h1 = h1 - .0010 * smooth(.0018, .0004, w) * body_
        n = fbm(P * 13, 4, 12); c = mix(c, c * .6 + .4 * rgb("d9cbb2"), np.clip(.14 + .30 * n, 0, .40)); rh, deep = rumple(P, 1.0, 51); h1 = h1 + rh * body_ * .8; c = c * (1 - .42 * deep * body_)[..., None]
        faded = np.clip(np.exp(-((y - sh + .03) / .05) ** 2) * ~arm + np.exp(-((ta - np.linalg.norm(J["l-elbow"] - J["l-shoulder"])) / .05) ** 2) * arm * (q[..., 2] < .02), 0, 1); c = mix(c, np.clip(c * 1.15 + .10, 0, 1), .55 * faded * (.6 + n) * (i != 3)); lo = np.array([J["l-upper-leg"][1] - .13, cz])
        c = np.where((i == 3)[..., None], c, blots(c, P, (((-.090, lo[0] + .20, cz - .16), .050, "4f5a2c", .55), ((.100, lo[0] + .12, cz - .16), .042, "3f3428", .50), ((.02, sh - .15, cz - .15), .036, "4a3a2c", .35), ((-.20, lo[0] + .17, cz), .055, "3f3428", .55), ((.20, lo[0] + .22, cz - .03), .050, "4f5a2c", .50)), 27))
        u, v2 = x + .055, y - sh + .245; b = np.maximum(np.abs(u + .12 * v2), np.abs(v2 - .10 * u)); k = ~fr & ~arm & body_; c = mix(c, rgb("41618a") * (1 + .10 * np.sign(np.sin(u * 900)))[..., None], smooth(.0335, .0325, b) * k); h1 = h1 + .0012 * smooth(.0335, .0320, b) * k; c = mix(c, rgb("efe3c4"), smooth(.0014, .0007, np.abs(b - .0290)) * (np.sin((u + v2) * 800) > 0) * k)    # a sewn-on patch
        c = np.where((i == 3)[..., None], rgb("e9e2cf"), c)
        return c, np.where(i == 3, 0, h1)

    def paint_tee(P, N, i, A):
        x, y = P[..., 0], P[..., 1]; e = edge_dist(P, teeL); n = fbm(P * 26, 3, 4); c = np.broadcast_to(grey, P.shape) * (1 + .07 * n)[..., None]
        c = c * (1 - .20 * smooth(.0165, .0155, e) * smooth(.0135, .0145, e))[..., None]
        for px, py, r, t in ((.030, sh - .235, .013, "8a5a32"), (-.018, sh - .300, .008, "8a5a32")): c = mix(c, rgb(t), .45 * smooth(r, r * .5, np.hypot(x - px, y - py) + .006 * n) * (N[..., 2] > 0))
        return c, .0005 * np.sin((x + P[..., 2]) * 1700) * (e < .015) + cloth_folds(P, .9, 8)
    aw = D.base_w(*ARM); D.hide(f1(h.v, aw), .034); D.hide(f2(h.v, aw), .040, arms=True)
    boot = footwear(D, "boot", sole=.026, ease=.008, wide=.008, laces=6, paint=work_boot(rgb("7d5534"), rgb("33271e"), rgb("d8b36a"), 1.0), rough=.7, longer=dict(l=.04))
    D.thin = dict(shoes=.7, top=.80, tee=.7, bottom=.80); D.double = ("top",); hair_pad(H, h)
    return h, D, H, dict(top=(g2, paint_shirt, 2048), tee=(g1, paint_tee, 1024), bottom=(g, jeans, 1024), shoes=boot)


def tucked(v, W, over, overW, edge):
    """What hides under a loose hem goes with the cloth above it, so nothing comes through. edge: points of the hem."""
    from scipy.spatial import cKDTree
    y = edge[cKDTree(edge[:, [0, 2]]).query(v[:, [0, 2]], 4)[1], 1].mean(1); k = smooth(-.055, .006, v[:, 1] - y)[:, None]
    return W * (1 - k) + nearest_w(v, over, overW, 8) * k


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


def juno_v2():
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
    pt = paint_trousers(h, must, yw + .015, hem, 0, even=True)    # the seam runs past the knee without a corner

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
    W2 = r2.M @ h.W; k = (smooth(-.006, .016, f2(rr1, parts_of(h, r1)[0])) * (1 - smooth(.125, .095, np.abs(rr1[:, 0])) * smooth(-.12, -.06, rr1[:, 1] - h.J["l-shoulder"][1])))[:, None]    # what is under the vest goes with it, so no sleeve cuts through its armhole. Not at the neck
    g2.p[0]["W"] = g2.p[0]["W"] * (1 - k) + nearest_w(r1.v, r2.v, W2, 8) * k
    arms = [rs1[l] for l in geo.boundary(s1.F) if abs(rs1[l][:, 0].mean()) > .1]
    ve = [rs2[l] for l in geo.boundary(s2.F)]
    pp = polo_paint(h, white, white * .97, yb, arms, collar_line=navy)
    # way round the vest at each height, in twelve parts, so all diamonds are of one width
    from scipy.interpolate import RegularGridInterpolator; from scipy.spatial import cKDTree
    cz = h.J["spine-3"][2] + .01; turn = lambda p: np.arctan2(p[..., 0], p[..., 2] - cz); ang = np.linspace(-np.pi, np.pi, 97); ys = np.linspace(yw - .03, h.J["l-shoulder"][1] - .12, 10)
    ring = lambda a, y: np.stack([np.cos(a), np.sin(a), 6 * y], -1); q = cKDTree(ring(turn(rs2), rs2[:, 1])).query(ring(*np.broadcast_arrays(ang, ys[:, None])), 8)[1]; rad = np.hypot(rs2[:, 0], rs2[:, 2] - cz)[q].mean(-1)
    step = np.hypot(rad, np.gradient(rad, ang, axis=1)); step = np.cumsum((step + np.roll(step, 1, 1)) * (ang > -np.pi), 1); round_ = RegularGridInterpolator((ys, ang), step / step[:, -1:] * 12 - 6)

    def paint_t(P, N, i, A):
        c, h1 = pp(P, N, i, A)
        x, y, z = P[..., 0], P[..., 1], P[..., 2]
        # argyle: diamonds in columns with a thin crossing line
        k = smooth(h.J["l-shoulder"][1] - .13, h.J["l-shoulder"][1] - .03, y); b = z < cz; flat = np.where(b, np.where(x > 0, 6, -6) - x / .078, x / .078)    # twelve columns once round the body, over the shoulders straight on
        u, v = round_(np.stack([np.clip(y, ys[0], ys[-1]), turn(P)], -1)) * (1 - k) + flat * k, (y - yw) / .115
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
    D.thin = dict(shoes=.6, top=.72, bottom=.55); D.rims = ("top",)
    D.parts.append(glasses(h)); hair_pad(H, h)
    return h, D, H, dict(top=(g2, paint_t, 2048), bottom=(g, paint_b, 1024), shoes=sh, band=(g4, lambda P, N, i, A: (np.broadcast_to(must, P.shape) * (1 + .1 * noise(P * 300, 1))[..., None], .0006 * noise(P * 300, 1)), 128))


def moss_v3(): return bruno_v3("moss")


def bruno_v3(kind="bruno"):
    """The caddies. Moss borrowed the overalls and never gave them back."""
    neat = kind == "bruno"; sp = people.BRUNO if neat else people.MOSS; h = body.Human(sp); h.bvh(); h.skull = hair.Skull(h)
    H = hair.shaggy(h, sp["hair"]); D = Dress(h); t = D.t; n = h.names; sk = h.skull
    white, green, dark, gold = (rgb("f3f2ec"), rgb("1f8a4c"), rgb("12502e"), rgb("e9c25c")) if neat else (rgb("cfc6ad"), rgb("b5652a"), rgb("6d3512"), rgb("0f6a72"))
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
    # Between the legs the hem goes with both of them, or it tears in the middle at every step.
    y, x = br.v[:, 1], br.v[:, 0]; L = .85 * smooth(hip + .06, hip - .11, y); l = smooth(-.09, .09, x); T = np.zeros_like(W2); n = h.names.index
    T[:, n("pelvis")] = 1 - L; T[:, n("thigh_l")] = L * l; T[:, n("thigh_r")] = L * (1 - l); k = smooth(hip + .12, hip + .02, y)[:, None]; W2 = W2 * (1 - k) + T * k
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
    pt = paint_trousers(h, white, yw + .03, hem, .25 if neat else 1.6, crease=False, seam=white * .72)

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
    # cap, worn or lost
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
    h.extra = [lambda h, D: [hair.moustache(h, sp["hair"])]] if neat else []
    hair_pad(H, h)
    cloth = dict(overalls=(g, paint_s, 2048), bib=(g2, paint_bib, 1024), hat=(g3, paint_cap, 512), shoes=sh_)
    if not neat: del cloth["hat"]
    return h, D, H, cloth


from cast_b import odalys_v2, odalys_v2_b, pim_v3, pim_v3_b
from cast_c import baz_v2, baz_v2_b, xiulan_v2, xiulan_v2_b
from cast_d import ignatius_v2, ignatius_v2_b, marisol_v2, marisol_v2_b
from cast_e import cory_v2, cory_v2_b, liger_v2, liger_v2_b
from desmond import desmond_v2, desmond_v2_b, inga_v2
from cast_f import anjali_v2, anjali_v2_b, dot_v2, teuvo_v2, teuvo_v2_b
