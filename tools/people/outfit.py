# SPDX-License-Identifier: Apache-2.0
"""Shared clothing builders: tops, trousers, skirts, collars, shoes, hats."""
import numpy as np
from scipy import ndimage as nd
from scipy.spatial import ConvexHull
import bl, geo, mh
from geo import Sheet, vnormals
from garment import *
from paint import *
from skin import Part


class Dress:
    """Collects the clothes of one person and what they hide."""

    def __init__(s, h):
        s.h, s.parts, s.thin, s.clear, s.double, s.rims = h, [], {}, {}, (), ()    # rims: cloth that keeps every point of its edges when it is made lighter
        s.hidden = np.zeros(len(h.v), bool); s.hands = {}    # hands with a glove of their own: where the wrist is
        s.t = tights(h, 1)
        s.aw, s.lw, _ = parts_of(h, s.t)
        s.hip = h.J["l-upper-leg"][1]
        s.neck = h.J["neck"]

    def hide(s, f, margin=.02, head=False, arms=False):
        k = np.zeros(len(s.h.v), bool); k[:13380] = f[:13380] > margin
        if not head: k &= s.base_w("head") < .25
        if not arms: k &= s.base_w(*ARM) < .3
        s.hidden |= k

    def base_w(s, *n):
        return sum(s.h.W[:, i] for i, b in enumerate(s.h.names) if b.startswith(n))


def sleeve_field(h, v, aw, length):
    """Positive on the body side of a sleeve end at a distance from the shoulder joint."""
    t, _ = h.arm(v)
    return np.where(aw > .02, length - t, .2)


def armhole_field(h, v, aw, inset=0.0, tilt=.35, pit=.10):
    n = np.array([1, -tilt, 0]); n = n / np.linalg.norm(n)
    p = np.stack([np.abs(v[:, 0]), v[:, 1], v[:, 2]], 1) - h.J["l-shoulder"]
    return np.maximum(-(p @ n) - inset, .12 * (pit - aw))


def neck_field(h, v, r=(.075, .07), y=.0, front=.03, back=0.0):
    """Round neck: distance outside a slanted ellipse cylinder around the neck."""
    c = h.J["neck"]
    d = np.hypot(v[:, 0] / r[0], (v[:, 2] - c[2] - .006) / r[1])
    lim = c[1] + y + np.where(v[:, 2] > c[2], -front, back) * np.clip(np.abs(v[:, 2] - c[2]) / r[1], 0, 1)
    low = lim - v[:, 1]
    return np.maximum(low, np.where(d > 1, (d - 1) * .07, -1))


def pull_to(W, names, frm, to, k):
    """Moves a share of one bone's weight to another, for loose cloth."""
    W = W.copy()
    for a, b in zip(frm, to):
        i, j = names.index(a), names.index(b)
        m = W[:, i] * k; W[:, i] -= m; W[:, j] += m
    return W


HEM = .17


def hem_bones(h, y1, r, n=8):
    """Bones round a loose hem at height y1, so it can swing. r: distance from the middle. Call before the clothes get their weights."""
    a = (np.arange(n) + .5) * 2 * np.pi / n; cz = h.J["l-upper-leg"][2]    # one over each thigh
    for i, d in enumerate(np.stack([np.sin(a), 0 * a, np.cos(a)], 1)):
        b = f"hem_{i + 1:02d}"; p = d * r + [0, y1, cz]
        h.bones[b] = dict(head=p + [0, HEM, 0], tail=p, parent="pelvis", z=tuple(d)); h.names.append(b)
    h.W = np.concatenate([h.W, np.zeros((len(h.W), n))], 1)


def hang(h, v, W, y1, k=1.0, over=HEM):
    """Hands the lower part of a garment to the hem bones. k: how much, per vertex."""
    ids = [i for i, b in enumerate(h.names) if b.startswith("hem_")]; n = len(ids)
    t = smooth(y1 + over, y1 + .01, v[:, 1]) * k
    a = np.arctan2(v[:, 0], v[:, 2] - h.J["l-upper-leg"][2]) / (2 * np.pi) * n - .5; i = np.floor(a).astype(int); f = smooth(0, 1, a - i)
    W = W * (1 - t)[:, None]; q = np.arange(len(v)); ids = np.array(ids)
    W[q, ids[i % n]] += t * (1 - f); W[q, ids[(i + 1) % n]] += t * f
    return W


def neck_loop(v, F, h):
    """The border loop nearest to the neck."""
    L = geo.boundary(F)
    return min(L, key=lambda l: np.linalg.norm(v[l].mean(0) - h.J["neck"]))


def collar(g, loop, body, h, stand=.026, fall=.05, point=.02, n=56, id=2, gap=.018, lift=.004, splay=.5, open_=0.0):
    """Shirt collar with a front opening. It stands along the neck, folds over and lies on the garment below.
    loop: neckline points in order. body: (v, F) of the garment."""
    from mathutils.bvhtree import BVHTree
    t = BVHTree.FromPolygons(body[0].tolist(), body[1])
    k = int(np.argmax(loop[:, 2] - np.abs(loop[:, 0]) * 2)); p = np.roll(loop, -k, 0)
    if p[len(p) // 4, 0] < 0: p = np.roll(p[::-1], 1, 0)
    q = resample(p, 200)
    L = np.linalg.norm(np.roll(q, -1, 0) - q, axis=1).sum()
    a = np.linspace(gap / L, 1 - gap / L, n)
    c = np.stack([np.interp(a, np.arange(201) / 200, np.r_[q[:, i], q[0, i]]) for i in range(3)], 1)
    c = geo_loop(c, 3)
    ax = np.array([0, 0, h.J["neck"][2] + .004])
    r = c - ax; r[:, 1] = 0; r /= np.linalg.norm(r, axis=1, keepdims=True)
    w = nearest_w(c, g_v(g), g_w(g))
    e = np.abs(a * 2 - 1); side = np.where(a < .5, 1.0, -1.0)
    up = np.array([0, 1.0, 0]) - r * .30 * (1 - open_ * smooth(.6, 1, e))[:, None] + r * (open_ * .5 * smooth(.6, 1, e))[:, None]
    up /= np.linalg.norm(up, axis=1, keepdims=True)
    st = stand * (1 - .25 * smooth(.75, 1, e))[:, None]
    rows = [c - up * .003, c + up * st * .5, c + up * st, c + up * st * 1.10 + r * .0035, c + up * st * .92 + r * .0075]
    # walk down over the garment from the neckline
    steps = 7; x = c.copy(); d = r + [0, -.35, 0]
    d += side[:, None] * np.array([1.0, 0, 0]) * (splay * smooth(.72, 1, e))[:, None] * .6 + np.array([0, -1.0, 0]) * (.9 * smooth(.72, 1, e))[:, None]
    ln = fall + point * smooth(.72, 1.0, e); walk = []
    for i in range(steps):
        for j in range(n):
            m = np.array(t.find_nearest(x[j].tolist())[1]);
            if m @ r[j] < 0 and m[1] < 0: m = -m
            d[j] -= m * (d[j] @ m); d[j] /= max(np.linalg.norm(d[j]), 1e-6)
            y = x[j] + d[j] * ln[j] / steps
            o = t.find_nearest(y.tolist()); x[j] = np.array(o[0])
            if len(walk) < i * n + j + 1: walk.append(x[j] + m * (lift + .003 * (1 - (i + 1) / steps)))
        d = .6 * d + .2 * (np.roll(d, 1, 0) + np.roll(d, -1, 0)) if i else d
    walk = np.array(walk).reshape(steps, n, 3)
    for i in range(1, steps): rows.append(geo_loop(walk[i], 2))
    nn = rows[-1] - rows[-2]
    rows.append(rows[-1] - r * .001 - [0, .0028, 0]); rows.append(rows[-3] - [0, .002, 0])
    V = np.concatenate(rows); F = geo.grid(len(rows), n)
    f = F[6 * (n - 1) + n // 2]
    if np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]]) @ (r[n // 2] + [0, 1, 0]) < 0: F = [x[::-1] for x in F]
    m = len(rows); y = np.r_[0, np.cumsum([np.linalg.norm(rows[i + 1] - rows[i], axis=1).mean() for i in range(m - 1)])]
    U = np.stack([np.tile(a * L, m), np.repeat(y, n)], 1)
    # paint space: distance to the front end, distance to the outer edge
    R = np.stack([np.tile((1 - e) * L / 2, m), 5 + np.repeat(np.abs(y - y[-3]), n), np.repeat(np.arange(m), n).astype(float)], 1)
    g.add(V, F, np.tile(w, (m, 1)), R, uv=[U[x] for x in F], ft=F, id=id, boost=1.1)
    return c


def geo_loop(p, it):
    p = p.copy()
    for _ in range(it): p[1:-1] = .5 * p[1:-1] + .25 * (p[2:] + p[:-2])
    return p


def g_v(g): return np.concatenate([p["v"] for p in g.p])
def g_w(g): return np.concatenate([p["W"] for p in g.p])


def hull_ring(P, y, c, n, half=.012):
    """Convex outline of points near a height, as n points round a centre, front first."""
    q = P[np.abs(P[:, 1] - y) < half][:, [0, 2]]
    q = q[ConvexHull(q).vertices]
    a = np.arange(n) * 2 * np.pi / n
    d = np.stack([np.sin(a), np.cos(a)], 1); r = np.zeros(n)
    m = len(q)
    for i in range(m):
        A, B = q[i] - c, q[(i + 1) % m] - c
        E = B - A; den = d[:, 0] * E[1] - d[:, 1] * E[0]
        with np.errstate(all="ignore"):
            t = (A[0] * E[1] - A[1] * E[0]) / den; u = (A[0] * d[:, 1] - A[1] * d[:, 0]) / den
        k = (t > 0) & (u >= -1e-6) & (u <= 1 + 1e-6); r[k] = np.maximum(r[k], t[k])
    return r, d


def body_points(h):
    b = mh.groups()["helper-tights"]
    v = h.v[b]; k = sum(h.W[b][:, i] for i, x in enumerate(h.names) if x.startswith(ARM)) < .3
    return v[k]


def waist_loop(h, y, n=72, ease=.004, tilt=0.0):
    P = body_points(h); cz = P[np.abs(P[:, 1] - y) < .015][:, 2]; c = np.array([0, (cz.max() + cz.min()) / 2])
    r, d = hull_ring(P, y, c, n); r = nd.gaussian_filter1d(r, 1.2, mode="wrap")
    return np.stack([d[:, 0] * (r + ease), np.full(n, y) + tilt * d[:, 1], c[1] + d[:, 1] * (r + ease)], 1), c


def pleated_skirt(h, y0, y1, pleats=40, flare=.10, depth=.012, ease=.006):
    """Knife pleats: a flat face and a hidden fold for each. Returns v, F, W and paint coordinates."""
    P = body_points(h); sub = 4; n = pleats * sub; rows = 9
    lp, c = waist_loop(h, y0, n, ease)
    ys = np.linspace(0, 1, rows)
    R = [hull_ring(P, y0 + (y1 - y0) * t, c, n)[0] for t in ys]
    r0 = nd.gaussian_filter1d(R[0], 2, mode="wrap")
    a = np.arange(n) * 2 * np.pi / n; d = np.stack([np.sin(a), np.cos(a)], 1)
    V, A = [], []
    prof = np.array([0, .62, 1.0, .12]); shift = np.array([0, 0, 0, -1.55]) * 2 * np.pi / n
    prev = None
    for i, t in enumerate(ys):
        r = np.maximum(nd.gaussian_filter1d(R[i], 4, mode="wrap") + ease, r0 + ease + flare * t ** 1.15)
        r = r if prev is None else np.maximum(r, prev); prev = r
        k = np.tile(prof, pleats) * depth * (.18 + .82 * smooth(.05, .8, t))
        aa = a + np.tile(shift, pleats) * (.55 + .2 * t); dd = np.stack([np.sin(aa), np.cos(aa)], 1)
        rr = r + k + .004 * t * np.sin(a * 5 + 1)
        V.append(np.stack([dd[:, 0] * rr, np.full(n, y0 + (y1 - y0) * t), c[1] + dd[:, 1] * rr], 1))
        A.append(np.stack([np.tile(np.arange(sub), pleats).astype(float), np.full(n, t), np.zeros(n)], 1))
    V, A = np.concatenate(V), np.concatenate(A)
    F = [f[::-1] for f in geo.grid(rows, n, True)]
    W = np.zeros((len(V), len(h.names))); t = A[:, 1]
    sh = .85 * smooth(.0, .9, t); l = smooth(-.07, .07, V[:, 0])
    W[:, h.names.index("pelvis")] = 1 - sh  # replaced near the top below
    W[:, h.names.index("thigh_l")] = sh * l; W[:, h.names.index("thigh_r")] = sh * (1 - l)
    b = mh.groups()["helper-tights"]; b = b[h.W[b][:, [i for i, x in enumerate(h.names) if x.startswith(ARM)]].sum(1) < .3]
    B = nearest_w(V, h.v[b], h.W[b], 6); k = (1 - .55 * smooth(.45, 1, t))[:, None]
    W = B * k + W * (1 - k)
    # each quad strip gets its own width in the texture; fold strips are marked for paint
    uv = []; w = 2 * np.pi * (r0.mean() + flare * .6) / n
    fold = []
    for q in range(len(F)):
        i, j = divmod(q, n)
        x = {i * n + j: (j * w, -i * .05), i * n + (j + 1) % n: ((j + 1) * w, -i * .05),
             (i + 1) * n + (j + 1) % n: ((j + 1) * w, -(i + 1) * .05), (i + 1) * n + j: (j * w, -(i + 1) * .05)}
        uv.append(np.array([x[z] for z in F[q]])); fold.append(j % sub >= 2)
    ft = [[z if not (q % n == n - 1 and z % n == 0) else z + 10 ** 6 for z in f] for q, f in enumerate(F)]
    return V, F, W, A, uv, ft, np.array(fold)


def glove(D, side="l", ease=.0016, wrist=-.012):
    """A second skin over the hand."""
    h = D.h; b = mh.base()
    ids = [i for i, n in enumerate(h.names) if n.startswith("hand_" + side) or (n.endswith("_" + side) and n.split("_")[0] in ("thumb", "index", "middle", "ring", "pinky"))]
    w = h.W[:, ids].sum(1)
    e, o = h.J[side + "-elbow"], h.J[side + "-hand"]; u = (o - e) / np.linalg.norm(o - e)
    f = (h.v - o) @ u - wrist
    f = np.where((h.v[:, 0] * (1 if side == "l" else -1) > .2) & (h.arm(h.v)[1] < .16), f, -1)
    F = [q for q, g in zip(b["f"], b["g"]) if g == "body" and max(f[i] for i in q) > 0]
    s = Sheet.take(F, h.v)
    s = s.cut(s.M @ f, .4)
    s.v = s.v + s.normals() * ease
    s = s.rim(.004, .0022)
    D.hands[side] = o, u, wrist
    return s, u, o


def head_ring(sk, az, y, off):
    """Points round the head at given heights and distances from the skin."""
    from hair import direction
    d2 = np.stack([np.sin(np.radians(az)), np.cos(np.radians(az))], 1); r = np.full(len(az), .1)
    y = np.broadcast_to(y, r.shape)
    for _ in range(8):
        el = np.degrees(np.arctan2(y - sk.C[1], r)); r = sk.rad(direction(az, el)) * np.cos(np.radians(el))
    if len(az) > 60: r = nd.gaussian_filter1d(r, 2, mode="wrap")
    r = r + off
    return np.stack([d2[:, 0] * r, y, sk.C[2] + d2[:, 1] * r], 1)


def flat_cap(h, sk, y_front, y_back, hair=.012, puff=.022, brim=.055, wide=58):
    """Tweed cap: a low crown pulled forward over a small stiff peak. ids: 0 crown, 1 peak, 2 peak underside, 3 button."""
    n = 64; a = np.arange(n) * 360 / n - 180; c = np.cos(np.radians(a))
    base = y_back + (y_front - y_back) * (.5 + .5 * c)
    R0 = head_ring(sk, a, base, hair); ctr = np.array([0, 0, sk.C[2]])
    top = sk.top + .024
    V, A = [], []
    prof = [(0, -.004, 0), (0, .0, .0), (.55, .16, .3), (1.0, .40, .75), (.82, .66, 1), (.2, .86, 1), (-1, .96, 1), (-2, 1.0, 1), (-3, 1.01, 1)]
    for k, (b, u, f) in enumerate(prof):
        if b >= 0: rad = 1.0; p = R0 + (R0 - ctr) * [1, 0, 1] / np.linalg.norm((R0 - ctr) * [1, 0, 1], axis=1, keepdims=True) * puff * b * (1 + .55 * np.maximum(c, 0))[:, None]
        else:
            q = {-1: .74, -2: .42, -3: .06}[b]; p = ctr + (R0 + (R0 - ctr) * [1, 0, 1] * .06 - ctr) * [q, 1, q]
        slope = np.clip((p[:, 2] - sk.C[2]) / .12, -1, 1)
        hi = top - .030 * np.maximum(slope, 0) ** 1.5 - .022 * np.maximum(-slope, 0) ** 1.5
        p[:, 1] = base + (hi - base) * u + (.002 * np.sin(a / 57.3 * 5) * f)
        V.append(p); A.append(np.stack([a, np.full(n, u), np.zeros(n)], 1))
    V = np.concatenate(V); G = geo.grid(len(prof), n, True); q = G[4 * n]
    if np.cross(V[q[1]] - V[q[0]], V[q[2]] - V[q[0]]) @ (V[q[0]] - ctr - [0, sk.C[1], 0]) < 0: G = [f[::-1] for f in G]
    out = [(V, G, V, 0)]
    m = 21; b = np.linspace(-wide, wide, m); yb = y_back + (y_front - y_back) * (.5 + .5 * np.cos(np.radians(b)))
    e = np.sqrt(np.clip(1 - (b / wide) ** 2, 0, 1)) ** .7
    d = np.stack([np.sin(np.radians(b)) * .4, 0 * b, np.ones(m)], 1); d /= np.linalg.norm(d, axis=1, keepdims=True)
    for un in (0, 1):
        P = []; Q = []
        for t in np.linspace(0, 1, 5):
            p = head_ring(sk, b, yb, hair + .002) + d * (brim * e * t + puff * .3 * t)[:, None]
            p[:, 1] += .006 * (1 - un) * (1 - t) - .016 * t * e - .020 * (b / wide) ** 2 * t - .003 * un
            P.append(p); Q.append(np.stack([b, np.full(m, t), brim * (1 - t) * e], 1))
        P = np.concatenate(P); g = geo.grid(5, m)
        nrm = np.cross(P[g[m][1]] - P[g[m][0]], P[g[m][2]] - P[g[m][0]])[1]
        if (nrm > 0) == bool(un): g = [q[::-1] for q in g]
        out.append((P, g, np.concatenate(Q), 1 + un))
    # peak edge
    p0, p1 = out[1][0][-m:], out[2][0][-m:]; E = np.concatenate([p0, p1]); g = flip_out(E, geo.grid(2, m), np.array([0, y_front, sk.C[2]]))
    out.append((E, g, np.concatenate([out[1][2][-m:], out[1][2][-m:] + [0, .06, 0]]), 1))
    bv, bf = disc(np.array([0, top - .001, sk.C[2]]), np.array([0, 1.0, 0]), .009, .006); out.append((bv, bf, bv, 3))
    return out


def shirt(D, neck=(.066, .066), neck_y=.014, front=.045, sleeve=.17, hem=None, ease=.008, sleeve_r=.060, cuff_r=None, waist=0.0, slack=-.03, sim=True, frames=32,
          pins=(.012, .08), over=None, bend=.2, extend=0.0, belly=0.0, level=1, front_open=None):
    """A loose top. Returns the sheet, its rest shape for painting, the draped shape and the cut field."""
    h = D.h; t = D.t if level else tights(h, 0); aw0 = parts_of(h, t)[0]
    fld = lambda v, aw: soft_min(neck_field(h, v, neck, neck_y, front, 0.0), sleeve_field(h, v, aw, sleeve) if sleeve > 0 else armhole_field(h, v, aw, -sleeve), v[:, 1] - hem)
    f0 = fld(t.v, aw0) if front_open is None else soft_min(fld(t.v, aw0), front_open(t.v))
    s = t.cut(f0).main(); s.v = geo.even_edges(s.v, s.F); aw, _, W = parts_of(h, s)
    hold = np.unique(np.concatenate(geo.boundary(s.F)))
    v = geo.fair(s.v, s.F, 30, hold); N = vnormals(v, s.F); y = v[:, 1]; sh = h.J["l-shoulder"][1]
    v = v + N * (ease + (1 - aw) * waist * smooth(sh, D.hip + .05, y))[:, None]
    if sleeve > 0:
        ta, _ = h.arm(v); La = np.linalg.norm(h.J["l-elbow"] - h.J["l-shoulder"]) + np.linalg.norm(h.J["l-hand"] - h.J["l-elbow"])
        R = np.interp(ta, [0, .08, sleeve], [0, sleeve_r, cuff_r or sleeve_r])
        v = tube(v, arm_axis(h, v), R, smooth(.35, .8, aw))
    if extend: v[:, 1] -= extend * smooth(hem + .20, hem, v[:, 1]) * (aw < .3)
    v = geo.relax(v, s.F, 2, hold=hold); rest = v.copy(); d = v
    if sim:
        L = v[neck_loop(v, s.F, h)]; nk = np.linalg.norm(v[:, None] - L[None, ::3], axis=2).min(1)
        d = drape(v, s.F, h.v[:13380], h.bodyF, np.where(nk < pins[0], 1.0, .25 * smooth(pins[1], pins[0], nk)), frames, 3, bend, .3, gap=.004, shrink=slack, over=over)
        d = geo.relax(d, s.F, 1, .4)
    return s, rest, d, fld


def outside(v, bv, bF, gap, y_max):
    """Keeps loose hems clear of the clothes below."""
    from mathutils.bvhtree import BVHTree
    t = BVHTree.FromPolygons(bv.tolist(), bF); v = v.copy()
    for i in np.where(v[:, 1] < y_max)[0]:
        p, n, _, _ = t.find_nearest(v[i].tolist()); n = np.array(n); s = (v[i] - np.array(p)) @ n
        if s < gap: v[i] += n * [1, .2, 1] * (gap - s)
    return v


def seal(s, rest, d, depth=.012, inward=.0035, lined=None):
    """Adds the folded hems, `lined` deep in wide sleeves. Returns the sheet, and rest positions for all its vertices."""
    loops = geo.boundary(s.F); wide = [l for l in loops if lined and abs(d[l][:, 0].mean()) > .1]; r = Sheet(s.F, s.M, d)
    if wide: r = r.rim(lined, inward * 1.3, wide)
    r = r.rim(depth, inward, [l for l in loops if l not in wide] if wide else None)
    A = r.M[len(s.v):]; q = np.random.default_rng(1).random(A.shape[1])
    ha, hb = np.asarray(A @ q), np.asarray(s.M @ q); o = np.argsort(hb)
    j = o[np.clip(np.searchsorted(hb[o], ha - 1e-12), 0, len(hb) - 1)]
    return r, np.concatenate([rest, rest[j]])


def top_panels(h, r, rest, zc=None):
    zc = h.J["l-shoulder"][2] - .005 if zc is None else zc
    aw = parts_of(h, r)[0]; c = np.array([rest[q].mean(0) for q in r.F]); a = np.array([aw[q].mean() for q in r.F])
    return np.where(a > .5, 2 + (c[:, 0] > 0) + 2 * (c[:, 2] > arm_axis(h, c)[:, 2]), (c[:, 2] > zc) * 1)


def visor(h, sk, ring_d, y_front, y_back, band=.036, hair=.012, brim=.085, wide=62):
    """Headband with a curved brim. Returns v, F, ids (0 band, 1 brim top, 2 brim underside) and paint coordinates."""
    n = 72; a = np.arange(n) * 360 / n - 180
    from hair import direction
    V, F, I, A = [], [], [], []
    k = 0
    rows = [(-.5, 0), (-.5, 1), (-.2, 1.25), (.2, 1.25), (.5, 1), (.5, 0)]
    yc = lambda az: y_back + (y_front - y_back) * (.5 + .5 * np.cos(np.radians(az)))
    def at(az, y, off):
        # find the head radius at a height by a few fixed point steps
        d2 = np.stack([np.sin(np.radians(az)), np.cos(np.radians(az))], 1); r = np.full(len(az), .1)
        for _ in range(8):
            el = np.degrees(np.arctan2(y - sk.C[1], r)); d = direction(az, el); r = sk.rad(d) * np.cos(np.radians(el))
        r = nd.gaussian_filter1d(r, 2, mode="wrap") if len(az) == n else r
        r = r + off
        return np.stack([d2[:, 0] * r, y, sk.C[2] + d2[:, 1] * r], 1)
    c = sk.C + [0, .05, 0]
    cover = hair * (1 - .75 * smooth(70, 35, np.abs(a)))
    for z, o in rows:
        V.append(at(a, yc(a) + z * band, cover + .0035 * o)); A.append(np.stack([a, np.full(n, z), np.zeros(n)], 1))
    g = geo.grid(len(rows), n, True); F += flip_out(np.concatenate(V), g, c); I += [0] * len(g); k += len(rows) * n
    m = 25; b = np.linspace(-wide, wide, m)
    for under in (0, 1):
        R = []
        for t in np.linspace(0, 1, 6):
            p0 = at(b, yc(b) - band * .28, cover[0] * 0 + .0045 + hair * .25 * smooth(35, 70, np.abs(b)))
            e = np.sqrt(np.clip(1 - (b / wide) ** 2, 0, 1)) ** .75
            out = np.stack([np.sin(np.radians(b)) * .35, np.zeros(m), np.ones(m)], 1); out /= np.linalg.norm(out, axis=1, keepdims=True)
            p = p0 + out * (brim * e * t)[:, None]
            p[:, 1] -= .020 * t * e + .028 * (b / wide) ** 2 * t * e + under * .0028
            R.append(p); A.append(np.stack([b, np.full(m, t), np.full(m, brim * (1 - t)) * e], 1))
        V += R; g = geo.grid(6, m, False, k)
        F += [q[::-1] for q in g] if under else g
        I += [1 + under] * len(g); k += 6 * m
    # close the outer edge
    e0, e1 = 6 * n + 5 * m, 6 * n + 11 * m
    for i in range(m - 1): F.append([e0 + i, e1 + i, e1 + i + 1, e0 + i + 1]); I.append(1)
    return np.concatenate(V), F, np.array(I), np.concatenate(A)


def flip_out(V, F, c):
    """Makes faces point away from a centre."""
    f = np.array([V[q].mean(0) for q in F]); n = np.array([np.cross(V[q[1]] - V[q[0]], V[q[2]] - V[q[0]]) for q in F])
    return [q if a @ (b - c) >= 0 else q[::-1] for q, a, b in zip(F, n, f)]


def rigid(h, n, bone="head"):
    w = np.zeros((n, len(h.names))); w[:, h.names.index(bone)] = 1
    return w


def shade_parts(D, parts, extra=(), rays=36):
    return [(p.v, p.F) for p in parts] + list(extra)


def edge_dist(P, loops):
    """Distance from paint points to border loops, for hems and trims."""
    from scipy.spatial import cKDTree
    q = np.concatenate([resample(l, 400) for l in loops])
    return cKDTree(q).query(P.reshape(-1, 3), distance_upper_bound=.2)[0].reshape(P.shape[:-1]).clip(0, .2)


def foot_frame(h, sd):
    """Origin under the ankle, unit vectors: outwards, up, forwards."""
    a, b = h.J[sd + "-ankle"], h.J[sd + "-foot-2"]
    f = (b - a) * [1, 0, 1]; f /= np.linalg.norm(f)
    up = np.array([0, 1.0, 0]); o = np.cross(up, f) * (1 if sd == "l" else -1)
    return np.array([a[0], 0, a[2]]), np.stack([o, up, f])


def footwear(D, kind="low", sole=.020, ease=.006, sock=None, heel=0.0, wide=.006, laces=5, size=1024, paint=None, name="shoes", rough=.6, thin=False, longer=None):
    """Shoes grown from the sock-shaped foot: an upper, a sole and laces. paint(P, N, id, A, F) uses foot axes:
    x outwards, y up, z forwards from the ankle. ids: 0 upper, 1 sole, 2 laces, 3 sock.
    longer: metres the toe of a side reaches further, as in dict(l=.04)."""
    from mathutils.bvhtree import BVHTree
    h = D.h; g = Garment(h, name); b = mh.base()
    fs = [f for f, k in zip(b["f"], b["g"]) if k == "helper-tights"]
    info = {}
    for sd, sg in (("l", 1), ("r", -1)):
        first = len(g.p); O, A = foot_frame(h, sd); loc = lambda v: (v - O) @ A.T; wor = lambda p: p @ A + O
        ay = h.J[sd + "-ankle"][1]
        F = [f for f in fs if h.v[f].mean(0)[0] * sg > 0 and h.v[f].mean(0)[1] < ay + .30]
        s0 = Sheet.take(F, h.v)
        if not thin: s0 = s0.subdiv()
        s0.v = geo.relax(s0.v, s0.F, 3)
        # a rounder toe box
        p = loc(s0.v); L = p[:, 2].max(); info = dict(L=L, back=p[:, 2].min(), ay=ay)
        toe = smooth(L - .09, L - .01, p[:, 2])
        up = {"low": ay + .012 - .10 * (p[:, 2] - .0) * (p[:, 2] < .05) + .018 * smooth(-.03, -.06, p[:, 2]) - .02 * smooth(.02, .05, p[:, 2]) * (p[:, 2] < .06),
              "boot": ay + .105 + .02 * p[:, 2]}[kind] if isinstance(kind, str) else kind(p, ay)
        s = s0.cut(soft_min(up - p[:, 1], p[:, 1] - .003))
        p = loc(s.v); N = s.normals()
        toe = smooth(L - .10, L - .015, p[:, 2])
        off = ease + .006 * toe + (.004 if kind == "boot" else 0) * smooth(ay, ay + .08, p[:, 1])
        s.v = s.v + N * off[:, None] * [1, .8, 1] + [0, .004, 0]
        s.v = geo.relax(s.v, s.F, 2, .4, hold=np.unique(np.concatenate(geo.boundary(s.F))))
        t = BVHTree.FromPolygons(s.v.tolist(), s.F)
        W = s.M @ h.W
        lps = sorted(geo.boundary(s.F), key=lambda l: -s.v[l][:, 1].mean())
        r = s.rim(.006, .004, [lps[0]])
        g.add(r.v, r.F, r.M @ h.W, loc(r.v), panel=(loc(np.array([r.v[f].mean(0) for f in r.F]))[:, 0] > 0) * 1, id=0)
        # sole
        q = loc(s.v); q = q[q[:, 1] < .035]
        n = 48; c = np.array([0, (q[:, 2].max() + q[:, 2].min()) / 2]); c[0] = q[:, 0].mean()
        hp = q[:, [0, 2]][ConvexHull(q[:, [0, 2]]).vertices]
        rr, d = hull_ring(np.stack([q[:, 0], np.zeros(len(q)), q[:, 2]], 1), 0, c, n, 1)
        z = c[1] + d[:, 1] * rr
        waist = 1 - .10 * np.exp(-((z - (q[:, 2].min() + .115)) / .035) ** 2)
        rr = nd.gaussian_filter1d(rr * waist, 1.0, mode="wrap")
        hl = heel * smooth(q[:, 2].min() + .085, q[:, 2].min() + .075, z)
        spring = .012 * smooth(L - .07, L + .01, z)
        rows = [(-.012, -sole, 0), (0, -sole + .003, 0), (wide * .8, -sole * .5, 0), (wide, .006, 0), (wide - .002, .012, 0), (-.006, .014, 0), (-.010, .032, 0)]
        V = []
        for o, y, _ in rows:
            low = np.max(y) < 0
            if y > .03: y = .014 + (y - .014) * smooth(L - .07, L - .13, z) * smooth(q[:, 2].min() + .02, q[:, 2].min() + .05, z)  # only behind the arch
            V.append(np.stack([c[0] + d[:, 0] * (rr + o), np.full(n, y) + (spring * .7 if low else spring * .3), c[1] + d[:, 1] * (rr + o)], 1))
        V = np.concatenate(V + [[[c[0], -sole, c[1]]]])
        G = geo.grid(len(rows), n, True) + [[j, (j + 1) % n, len(V) - 1] for j in range(n)]
        G = flip_out(V, G, np.array([c[0], 0, c[1]]))
        wv = wor(V); g.add(wv, G if np.linalg.det(A) > 0 else [f[::-1] for f in G], nearest_w(wv, s0.v, s0.M @ h.W), V, panel=np.array([0] * n * (len(rows) - 1) + [1] * n), id=1, boost=.8)
        if sd == "l": info["sole"] = sole
        # laces lie on the instep
        for k in range(laces):
            z0 = .052 + k * (.017 if kind == "low" else .014) if kind == "low" else .050 + k * .016
            for a0, a1 in (((-1, 0), (1, 1)), ((1, 0), (-1, 1))):
                P = []; NN = []
                for u in np.linspace(0, 1, 6):
                    x = (a0[0] + (a1[0] - a0[0]) * u) * .0135 + c[0] * .3; zz = z0 + (a0[1] + (a1[1] - a0[1]) * u) * .011
                    w0 = wor(np.array([x, .3, zz])); hit = t.ray_cast(w0.tolist(), (0, -1, 0))
                    if hit[0] is None: continue
                    P.append(np.array(hit[0]) + np.array(hit[1]) * (.0022 + .0016 * np.sin(np.pi * u) * (a0[0] > 0))); NN.append(np.array(hit[1]))
                if len(P) < 6: continue
                P, NN = np.array(P), np.array(NN); T, S, M = geo.frames(P, NN)
                R = [(1, 0), (.5, 1), (-.5, 1), (-1, 0)]
                V = np.concatenate([P + S * .0026 * a + M * .0022 * b2 for a, b2 in R])
                G = flip_out(V, geo.grid(4, 6), P.mean(0) - M.mean(0) * .02)
                g.add(V, G, nearest_w(V, s.v, W), loc(V), id=2, boost=.6)
        if sock:
            y0, y1 = sock
            fl = soft_min(ay + y1 - s0.v[:, 1], s0.v[:, 1] - (ay - .02))
            k = s0.cut(fl); k.v = k.v + k.normals() * .003; k = k.rim(.004, .0025, [max(geo.boundary(k.F), key=lambda l: k.v[l][:, 1].mean())])
            g.add(k.v, k.F, k.M @ h.W, loc(k.v), id=3, boost=.7)
        if longer and longer.get(sd):
            for piece in g.p[first:]: q = loc(piece["v"]); q[:, 2] += longer[sd] * smooth(.0, L, q[:, 2]); piece["v"] = wor(q)
    top = info["ay"] + (sock[1] if sock else (.10 if kind == "boot" else 0))
    D.hide(np.where(D.base_w("foot", "ball", "calf") > .5, top - h.v[:, 1], -1), .02)
    D.foot = info
    f = lambda P, N, i, A: paint(P, N, i, A, info)
    return g, f, size
