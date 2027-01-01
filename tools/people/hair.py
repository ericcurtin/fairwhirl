# SPDX-License-Identifier: Apache-2.0
"""Hair as swept locks over a combed cap, with one drawn strand texture."""
import numpy as np
from scipy import ndimage as nd
from scipy.interpolate import CubicSpline, PchipInterpolator
import geo, mh
from paint import *
from skin import Part


def direction(az, el):
    """Degrees. az 0 is the front, 90 the character's left. el is up."""
    a, e = np.radians(az), np.radians(el)
    return np.stack([np.sin(a) * np.cos(e), np.sin(e) * np.ones_like(a), np.cos(a) * np.cos(e)], -1)


def angles(d):
    d = d / np.linalg.norm(d, axis=-1, keepdims=True)
    return np.degrees(np.arctan2(d[..., 0], d[..., 2])), np.degrees(np.arcsin(np.clip(d[..., 1], -1, 1)))


class Skull:
    """The head without ears as a radius for each direction."""

    def __init__(s, h, close=False):
        """close: follows the skin behind the ears too, for hair cut short there."""
        from mathutils.bvhtree import BVHTree
        ear = set()
        for sd in "lr":
            i, d = mh.target(mh._names()[f"{sd}-ear-scale-incr"])
            ear |= set(i[np.linalg.norm(d, axis=1) > .015].tolist())
        F = [f for f in h.bodyF if h.v[f].mean(0)[1] > h.J["neck"][1] and not any(i in ear for i in f)]
        t = BVHTree.FromPolygons(h.v.tolist(), F)
        s.eye = (h.J["l-eye"] + h.J["r-eye"]) / 2
        v = h.v[np.unique(np.concatenate(F))]; v = v[v[:, 1] > s.eye[1]]
        s.C = np.array([0, s.eye[1] + .01, (v[:, 2].max() + v[:, 2].min()) / 2])
        s.top = v[:, 1].max()
        az, el = np.meshgrid(np.arange(-180, 180, 5.0), np.arange(-75, 91, 5.0))
        r = np.full(az.shape, np.nan)
        for i in np.ndindex(az.shape):
            d = direction(az[i], el[i]); q = t.ray_cast(s.C.tolist(), d.tolist(), .3)
            if q[0] is not None: r[i] = q[3]
        if close: r = s._close(h, az, el, r)
        bad = np.isnan(r) | (r > np.nanmedian(r) * 1.45)
        j = nd.distance_transform_edt(bad, return_distances=False, return_indices=True)
        r = r[j[0], j[1]]
        r = nd.gaussian_filter(r, .8, mode=("nearest", "wrap"))
        r[-1] = r[-1].mean()
        s.r = np.concatenate([r, r[:, :1]], 1)

    def _close(s, h, az, el, r):
        b = h.bvh(); q = r.copy()
        for k in np.ndindex(r.shape):
            d = direction(az[k], el[k]); a = b.ray_cast((s.C + d * .3).tolist(), (-d).tolist(), .3)
            if a[0] is not None: q[k] = .3 - a[3]
        ear = (np.abs(az) > 72) & (np.abs(az) < 125) & (el < 5) & (el > -45); level = q[np.where(el[:, 0] == 5)[0][0]]    # over the ears as above them
        return np.where(ear, np.minimum(q, level + .002), q)

    def rad(s, d):
        a, e = angles(d)
        return nd.map_coordinates(s.r, [(np.clip(e, -75, 90) + 75) / 5, (a + 180) / 5], order=1, mode="nearest")

    def at(s, d, h=0.0):
        d = d / np.linalg.norm(d, axis=-1, keepdims=True)
        return s.C + d * (s.rad(d) + h)[..., None]


def line(pts):
    """Hairline height for each azimuth, mirrored."""
    a, e = np.array(pts, float).T
    f = PchipInterpolator(a, e)
    return lambda az: f(np.abs(np.asarray(az)))


def slerp(a, b, t):
    a, b = a / np.linalg.norm(a, axis=-1, keepdims=True), b / np.linalg.norm(b, axis=-1, keepdims=True)
    w = np.arccos(np.clip((a * b).sum(-1), -1, 1))[..., None]
    return (np.sin((1 - t) * w) * a + np.sin(t * w) * b) / np.maximum(np.sin(w), 1e-5)


class Hair:
    CAP = .56  # part of the texture used by the cap

    def __init__(s, h, sk=None):
        s.h, s.sk = h, sk or Skull(h)
        s.V, s.F, s.U, s.W, s.n, s.C = [], [], [], [], 0, []
        s.rng = np.random.default_rng(h.spec.get("seed", 11))

    def _add(s, V, F, U, W, C=None):
        s.C.append(np.broadcast_to(s.sk.C - [0, .03, 0] if C is None else C, V.shape)); s.V.append(V); s.F += [[i + s.n for i in f] for f in F]; s.U += U; s.W.append(W); s.n += len(V)

    def head(s, n):
        w = np.zeros((n, len(s.h.names))); w[:, s.h.names.index("head")] = 1
        return w

    def cap(s, ln, tie, cols=96, rows=13, lift=.007, ridge=.0035, k=21, edge=.001, stop=1.0, wave=0.0, puff=0.0):
        """A combed shell from the hairline to the point where the hair is gathered."""
        az = np.linspace(-180, 180, cols, endpoint=False)
        R = direction(az, ln(az)); T = direction(*tie)
        t = np.linspace(0, stop, rows)
        V, U = [], []
        for i, x in enumerate(t):
            d = slerp(R, np.broadcast_to(T, R.shape), x)
            rd = ridge * (np.abs(np.sin(az / 360 * np.pi * k + wave * x * 3 + .6 * np.sin(az * .07))) - .4) * smooth(0, .2, x)
            V.append(s.sk.at(d, edge + (lift + puff * np.sin(np.pi * min(x, 1))) * smooth(0, .3, x) + rd))
            rep = 6.0
            u = np.abs(((np.arange(cols + 1) / cols * rep) % 2) - 1) * s.CAP * .98 + .004
            U.append(np.stack([u, np.full(cols + 1, .98 - .9 * x)], 1))
        F = geo.grid(rows, cols, True)
        uv = []
        for q, f in enumerate(F):
            i, j = divmod(q, cols)
            uv.append(np.array([U[i][j], U[i][j + 1], U[i + 1][j + 1], U[i + 1][j]]))
        s._add(np.concatenate(V), F, uv, s.head(rows * cols))
        return s

    def lock(s, P, N, w, thick=.25, col=None, W=None, seg=4, bow=.0, vr=(0, 1), prof=None, roll=0.0, C=None, flat=0.0):
        """One tapered lock along P with outward normals N. w is the full width."""
        n = len(P); t = np.linspace(0, 1, n)
        T, S, M = geo.frames(P, N)
        if roll:
            a = roll * t[:, None]; S, M = S * np.cos(a) + M * np.sin(a), M * np.cos(a) - S * np.sin(a)
        p = prof(t) if prof else (smooth(-.35, .25, t) * (1 - .82 * smooth(.45, 1.02, t)))
        x = np.linspace(-1, 1, seg + 1); up = p * (smooth(-.03, flat, t) if flat else 1)    # flat: lies down at the root
        V = np.concatenate([[P[i] + S[i] * w / 2 * p[i] * a + M[i] * w * thick * up[i] * (1 - a * a) - M[i] * bow * a * a for a in x] for i in range(n)])
        c = s.rng.integers(4) if col is None else col
        cw = (1 - s.CAP) / 4; u0 = s.CAP + c * cw
        u = u0 + cw * (.03 + .94 * (x + 1) / 2)
        v = .985 - (vr[0] + (vr[1] - vr[0]) * t) * .97
        UV = np.stack([np.tile(u, n), np.repeat(v, seg + 1)], 1)
        F = geo.grid(n, seg + 1)
        f = F[0]
        if np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]]) @ M[0] < 0: F = [q[::-1] for q in F]
        s._add(V, F, [UV[f] for f in F], s.head(len(V)) if W is None else np.repeat(W, seg + 1, 0), C)
        return s

    def scalp_lock(s, az, el, length, w, flow, n=8, lift=(.006, .012, .006), thick=.22, col=None, **k):
        """A lock that runs over the head along a flow field, at a height above the skin."""
        d = direction(np.float64(az), np.float64(el)); P, N = [], []
        hs = PchipInterpolator(np.linspace(0, 1, len(lift)), lift)(np.linspace(0, 1, n))
        for i in range(n):
            p = s.sk.at(d[None], hs[i])[0]; P.append(p); N.append(d.copy())
            f = flow(d, i / (n - 1)); f = f - d * (f @ d); f /= np.linalg.norm(f)
            d = d + f * (length / (n - 1)) / np.linalg.norm(p - s.sk.C); d /= np.linalg.norm(d)
        return s.lock(np.array(P), np.array(N), w, thick, col, **k)

    def part(s, look, name="hair", size=1024):
        size = look.get("size", size)
        c, a, n = texture(look, s.CAP, size)
        V = np.concatenate(s.V); k = look.get("round", .5)
        o = V - np.concatenate(s.C); o /= np.maximum(np.linalg.norm(o, axis=1, keepdims=True), 1e-6)
        N = geo.vnormals(V, s.F); N = N * np.where((N * o).sum(1, keepdims=True) < -.2, -1, 1) * (1 - k) + o * k
        p = Part(name, V, s.F, s.U, np.concatenate(s.W), {}, dict(color=c, alpha=a, normal=n, normal_k=.6, rough=look.get("rough", .5), double=True))
        p.n = N / np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-6)
        return p


def texture(look, cap, size=1024):
    """Colour, cut-out and normals of combed strands. Root at the top."""
    H = W = size
    r = np.random.default_rng(look.get("seed", 1))
    y, x = np.mgrid[0:H, 0:W] / size
    curl = look.get("curl", 0)
    kinky = curl > 0
    if curl:
        # tight waves for curly hair
        curl = np.where(x < cap, .3, 1.0) * curl
        x2 = x + curl * .007 * np.sin(y * 2 * np.pi * 22 + 5 * noise(np.stack([x * 9, 0 * x, 0 * x], -1), 5)) + curl * .004 * np.sin(y * 2 * np.pi * 37)
    else:
        x2 = x + .012 * np.sin(y * 5 + x * 9)
    h = np.zeros((H, W))
    for f, am in ((14, .5), (37, .7), (90, .8), (210, .55)):
        g = r.normal(size=int(f * 1.4) + 4); g2 = r.normal(size=len(g))
        q = np.clip(x2, 0, 1.2) * f
        i = np.floor(q).astype(int) % (len(g) - 1); t = q - np.floor(q); t = t * t * (3 - 2 * t)
        A, B = (z[i] * (1 - t) + z[i + 1] * t for z in (g, g2))
        k = .5 + .5 * np.sin(y * (3 + f * .03) + A * 2)
        h += am * (A * k + B * (1 - k))
    h = h / h.std()
    lo, mid, hi = (rgb(q) for q in look["col"])
    t = np.clip(.5 + .2 * look.get("contrast", 1) * h, 0, 1)
    c = mix(np.broadcast_to(lo, (H, W, 3)), mid, smooth(.1, .6, t)); c = mix(c, hi, smooth(.55, 1.0, t))
    root = look.get("root", .35)
    c = c * (1 - root * smooth(.22, .0, y))[..., None]
    c = mix(c, hi, look.get("tip", .2) * smooth(.45, .95, y))
    c = mix(c, np.clip(hi * 1.12, 0, 1), look.get("sheen", .3) * np.exp(-((y - .36 - .03 * h * .3) / .09) ** 2) * smooth(.35, .8, t))
    a = np.ones((H, W))
    cw = (1 - cap) / 4
    for k in range(4):
        u0 = cap + k * cw
        m = (x >= u0) & (x < u0 + cw)
        u = (x[m] - u0) / cw; e = 1 - np.abs(u * 2 - 1)
        end = nd.gaussian_filter1d(r.uniform(-1, 1, W + 8), 2.2); end = end / np.abs(end).max()
        en = .9 - .3 * (1 - np.clip(e * 2.2, 0, 1)) + .1 * end[(x2[m] * W).astype(int) % W]
        side = e - .05 - .05 * end[(y[m] * 90 + k * 60 + 200 * (u > .5)).astype(int) % W] * smooth(.1, .4, y[m])
        a[m] = np.minimum(smooth(.03, -.02, y[m] - en), smooth(-.02, .03, side))
        c[m] *= (1 + look.get("vary", .1) * (k - 1.5) / 1.5)
    e = y < .06
    a[(x < cap) & e] = np.where(h[(x < cap) & e] * .02 + .012 < y[(x < cap) & e], 1, 0)  # wispy hairline
    n = h * .00016 if not kinky else h * .0004
    gy, gx = np.gradient(nd.gaussian_filter(n, .8))
    N = np.stack([-gx * 2600, gy * 2600, np.ones_like(h)], -1); N /= np.linalg.norm(N, axis=-1, keepdims=True)
    return np.clip(c, 0, 1), a, N * .5 + .5


def chain(h, P, k, name="hair", par="head"):
    """Adds k bones along a path to the skeleton. Returns a function: path fraction -> weights."""
    t = np.linspace(0, 1, k + 1)
    q = np.stack([np.interp(t, np.linspace(0, 1, len(P)), P[:, i]) for i in range(3)], 1)
    base = par
    ids = []
    for i in range(k):
        n = f"{name}_{i + 1:02d}"
        h.bones[n] = dict(head=q[i], tail=q[i + 1], parent=par, z=(0, .3, -1)); h.names.append(n); par = n
        ids.append(len(h.names) - 1)
    h.W = np.concatenate([h.W, np.zeros((len(h.W), k))], 1)

    def f(x):
        x = np.asarray(x, float); W = np.zeros((len(x), len(h.names)))
        c = x * k - .5  # bone i is full strength at its middle
        hd = h.names.index(base)
        for i in range(-1, k):
            w = np.clip(1 - np.abs(c - i), 0, 1)
            if i == k - 1: w = np.where(c > i, 1, w)
            W[:, hd if i < 0 else ids[i]] += w
        return W / W.sum(1, keepdims=True)
    return f


HAIRLINE_F = [(0, 47), (25, 46), (42, 40), (54, 26), (62, 10), (69, -6), (76, -14), (83, -6), (91, 3), (100, 5), (112, -5), (124, -18), (140, -28), (180, -34)]
HAIRLINE_M = [(0, 46), (18, 47), (36, 44), (50, 30), (62, 20), (72, -2), (79, -14), (85, -2), (92, 8), (106, 6), (118, -9), (135, -30), (180, -40)]


def scalp_zone(ln, soft=5):
    def f(h, P):
        sk = h.skull
        d = P - sk.C; a, e = angles(d)
        z = smooth(-soft, soft * .6, e - ln(np.clip(np.abs(a), 0, 180)))
        return z * (P[..., 1] > h.J["neck"][1] + .02)
    return f


def ponytail(h, look):
    """Slick top, high ponytail in thick waves, two loose locks at the temples."""
    H = Hair(h); sk = H.sk; r = H.rng
    ln = line(HAIRLINE_F)
    tie = (180, 40)
    H.cap(ln, tie, cols=108, rows=14, lift=.010, ridge=.0045, k=25, stop=.97)
    T = sk.at(direction(*map(np.float64, tie))[None], .012)[0]
    ctl = T + np.array([(0, 0, 0), (0, .028, -.045), (0, .012, -.098), (0, -.075, -.135), (0, -.18, -.135), (0, -.28, -.105), (0, -.37, -.12)]) * h.st["head"] * .82
    ts = np.r_[0, np.cumsum(np.linalg.norm(np.diff(ctl, axis=0), axis=1))]; ts /= ts[-1]
    core = CubicSpline(ts, ctl)
    wt = chain(h, core(np.linspace(0, 1, 40)), 4)
    H.W[0] = np.concatenate([H.W[0], np.zeros((len(H.W[0]), 4))], 1)
    prof = PchipInterpolator([0, .08, .25, .5, .8, 1], [.010, .024, .046, .050, .034, .008])
    m = 18; x = np.linspace(0, 1, m)
    for ring, cnt, k in ((.3, 5, .7), (1.0, 13, 1.0)):
        for i in range(cnt):
            ph = i / cnt * 2 * np.pi + r.uniform(-.1, .1); end = r.uniform(.8, 1.0)
            xx = x * end; c = core(xx)
            tg = core(xx, 1); tg /= np.linalg.norm(tg, axis=1, keepdims=True)
            sx = np.tile([1.0, 0, 0], (m, 1)); up = np.cross(tg, sx)
            a = ph + .9 * xx + .3 * np.sin(xx * 9 + ph * 2)
            o = sx * np.cos(a)[:, None] + up * np.sin(a)[:, None]
            wv = .010 * np.sin(xx * 13 + ph * 1.0)[:, None] * sx * smooth(.15, .5, xx)[:, None]
            P = c + o * (prof(xx) * ring * (1 + .12 * np.sin(xx * 13 + ph)))[:, None] + wv
            H.lock(P, o, .042 * k, .42, i % 4, wt(xx), seg=4, C=np.repeat(c, 5, 0), prof=lambda t: smooth(-.25, .3, t) * (1 - .9 * smooth(.55, 1.03, t)))
    # the band
    a = np.linspace(0, 2 * np.pi, 15)[:-1]; b = np.linspace(0, 2 * np.pi, 9)[:-1]
    ax = core(.03, 1); ax /= np.linalg.norm(ax); s1 = np.array([1.0, 0, 0]); s2 = np.cross(ax, s1)
    c0 = core(.035)
    V = np.array([c0 + (s1 * np.cos(p) + s2 * np.sin(p)) * (.021 + .009 * np.cos(q)) + ax * .010 * np.sin(q) for p in a for q in b])
    F = geo.grid(14, 8, True) + [[13 * 8 + j, 13 * 8 + (j + 1) % 8, (j + 1) % 8, j] for j in range(8)]
    H.band = (V, F)
    # loose locks
    for g in (1, -1):
        for az, el, L, w, k in ((42, 33, .165, .024, 0), (56, 21, .125, .022, 2)):
            def flow(d, t, g=g):
                return np.array([g * (.25 + .4 * np.sin(t * 6.5 + k)) * (1 - .8 * t), -1, .3 - .45 * t])
            H.W[-1:] = H.W[-1:]
            H.scalp_lock(g * az, el, L, w, flow, n=16, lift=(.001, .010, .014, .014, .018), thick=.25, col=k,
                         prof=lambda t: smooth(-.35, .25, t) * (1 - .95 * smooth(.3, 1.0, t)))
    return H


def waves(h, look):
    """Long loose hair from a side part: over the shoulders in front and down the back. Three chains of bones carry it."""
    H = Hair(h); sk = H.sk; r = H.rng; b = h.bvh(); ln = line(HAIRLINE_F)
    H.cap(ln, (14, 80), cols=96, rows=12, lift=.005, ridge=.002, k=23, puff=.003)
    part = look.get("part", 17); neck = h.J["neck"]; sh = h.J["l-shoulder"][1]
    y0 = sk.C[1] - .012; low = neck[1] - look.get("long", .29)
    # a line of points down the chest and the back, where the hair lies
    arm = sum(h.W[:, i] for i, n in enumerate(h.names) if n.startswith(("upperarm", "lowerarm", "hand", "clavicle")))[:13380]

    def body(az, y):
        d = np.array([np.sin(np.radians(az)), 0, np.cos(np.radians(az))]); c = np.array([0, y, .5 * (neck[2] + h.J["spine-3"][2])])
        q = b.ray_cast((c + d * .6).tolist(), (-d).tolist(), .6)[0]
        return .10 if q is None else float(np.linalg.norm(np.array(q) - c))
    grid_a = np.arange(-180, 181, 12.0); grid_y = np.linspace(low - .06, neck[1] + .02, 14)
    R = np.array([[min(body(a, y), .19) for a in grid_a] for y in grid_y]); R = nd.gaussian_filter(R, (.8, .8), mode=("nearest", "wrap"))
    rb = lambda a, y: nd.map_coordinates(R, [np.clip((y - grid_y[0]) / (grid_y[1] - grid_y[0]), 0, 13), ((a + 180) % 360) / 12], order=1, mode="nearest")
    zc = .5 * (neck[2] + h.J["spine-3"][2])

    def run(s, u, L, lift, w, ph, k=32, a1=None, wave=1.0, col=None, seg=3, near=0.0):
        """One lock. s: side, u: 0 at the forehead, 1 at the crown. near: how far it leans over the cheek, in degrees."""
        front = u < .47
        top = slerp(direction(np.float64(part - s * 2.5), np.float64(51)), direction(np.float64(180 - s * 3), np.float64(60)), u)
        ear = 68 + 114 * u ** 1.05
        P = []; nt = 16; d1 = direction(np.float64(s * ear), np.float64(-8)); Q = []
        for i in range(nt):
            x = (i + .4 * (i == 0)) / (nt - 1); d = slerp(top, d1, x); a, e = angles(d)
            if e < float(ln(min(abs(float(a)), 180))) + 4 and abs(a) < 95:  # never over the face
                a = np.sign(a) * max(abs(a), np.interp(e, [-20, -6, 5, 10, 26, 40, 47], [66, 68, 69, 64, 57, 46, 30]) - near); d = direction(np.float64(a), np.float64(e))
            P.append(sk.at(d[None], lift * smooth(-.04, .6, x) + .0035 + .0095 * smooth(-.12, .14, x))[0]); Q.append(d)
        p = P[-1]; rh = np.hypot(p[0], p[2] - zc); ah = np.degrees(np.arctan2(p[0], p[2] - zc)); ye = neck[1] - L
        a1 = a1 if a1 is not None else (s * (20 + 50 * u) if front else s * (100 + 78 * (u - .47) / .53))
        m = 30; f = np.linspace(0, 1, m + 1)[1:]; ys = p[1] + (ye - p[1]) * f; g = smooth(p[1] + .01, sh + .01, ys)
        az = ah + (a1 - ah) * g; on = rb(az, ys) + .010 + lift * 1.0
        rad = np.maximum(rh * (1 - g) + on * g, (on - .002) * smooth(sh + .07, sh + .02, ys)) + .008 * np.sin(np.pi * np.clip((p[1] - ys) / .16, 0, 1))
        for a, y, q in zip(az, ys, rad): P.append(np.array([np.sin(np.radians(a)) * q, y, zc + np.cos(np.radians(a)) * q]))
        P = np.array(P); N = np.array(Q + [np.array([np.sin(np.radians(a)), .08, np.cos(np.radians(a))]) for a in az])
        soft = lambda q, z: np.concatenate([q[:1], nd.gaussian_filter1d(q, z, axis=0, mode="nearest")[1:]])
        P, N = soft(P, 3.0), soft(N, 4.0)
        # waves that grow towards the ends, then evenly spaced points along the way
        l = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))]; T = np.gradient(P, axis=0); S = np.cross(T, N); S /= np.maximum(np.linalg.norm(S, axis=1, keepdims=True), 1e-6); N /= np.linalg.norm(N, axis=1, keepdims=True)
        q = (wave * smooth(.10, .34, l))[:, None]; z = ((y0 - P[:, 1]) * 43 + ph)[:, None]  # in step with the neighbours, so they lie on each other
        P = P + q * (N * .0075 * (.5 + np.sin(z)) + S * .0115 * np.cos(z))
        x = np.linspace(0, 1, k) ** .85 * l[-1]; P, N = (np.stack([np.interp(x, l, q[:, i]) for i in range(3)], 1) for q in (P, N))
        x = np.clip((y0 - P[:, 1]) / (y0 - low), 0, 1)
        C = np.stack([0 * P[:, 0], np.minimum(P[:, 1], sk.C[1]), np.full(k, .5 * (zc + sk.C[2]))], 1)
        runs.append((P, N, w, x, 0 if not front else s, np.repeat(C, seg + 1, 0), col, seg))
    runs = []; ends = {}
    # layers from the inside out
    for q, (cnt, lift, w, L) in enumerate(((6, .006, .100, .25), (8, .014, .082, .28), (7, .022, .066, .27))):
        for s in (1, -1):
            for i in range(cnt):
                u = np.clip((i + .5 + r.uniform(-.25, .25)) / cnt, .01, .995)
                run(s, u, L * r.uniform(.84, 1.06) * (1.0 if u < .47 else 1.12), lift, w * r.uniform(.85, 1.15), 1.5 * u + .10 * q + r.uniform(-.08, .08), wave=1.05, seg=2 if q == 0 else 3)
    # pieces that frame the face
    for s, u, L, near in ((1, .015, .10, 7), (-1, .015, .13, 3), (1, .05, .18, 3), (-1, .06, .19, 1)): run(s, u, L, .027, .040, 1.5 * u + .2, a1=s * 40, wave=1.05, seg=4, near=near)
    # bones: down the middle of each bundle
    for k, n in ((0, "hair"), (1, "hairl"), (-1, "hairr")):
        ys = np.linspace(y0, low, 20); a0 = 180 if k == 0 else k * 78; a1 = 180 if k == 0 else k * 34
        g = smooth(y0, sh, ys); az = a0 + (a1 - a0) * g; q = np.maximum(.115 * (1 - g) + (rb(az, ys) + .02) * g, .09)
        ends[k] = chain(h, np.stack([np.sin(np.radians(az)) * q, ys, zc + np.cos(np.radians(az)) * q], 1), 4, n)
    H.W = [np.pad(w, ((0, 0), (0, len(h.names) - w.shape[1]))) for w in H.W]
    for P, N, w, x, k, C, col, seg in runs:
        W = ends[k](x); W = np.pad(W, ((0, 0), (0, len(h.names) - W.shape[1])))
        H.lock(P, N, w, .20, col, W, seg=seg, C=C, flat=.16, prof=lambda t: smooth(-.5, .12, t) * (1 - .62 * smooth(.62, 1.03, t)))
    return H


def pad_weights(H):
    n = len(H.h.names)
    H.W = [np.pad(w, ((0, 0), (0, n - w.shape[1]))) for w in H.W]


def shaggy(h, look):
    """Scruffy layered hair from a crown, over the ears and long at the nape."""
    H = Hair(h); r = H.rng; g = look.get("len", 1.0)
    ln = line(look.get("line", HAIRLINE_M)); crown = look.get("crown", (165, 62))
    H.cap(ln, crown, cols=72, rows=9, lift=.006, ridge=.002, k=17, wave=.4)
    C = direction(*map(np.float64, crown)); part = look.get("part", .35)
    vol = look.get("vol", .022)

    def away(d, t, tw, sweep, drop):
        f = d * (C @ d) - C                      # straight away from the crown
        f = f / max(np.linalg.norm(f), 1e-6)
        side = np.cross(d, f)
        k = smooth(.2, .9, d[2])                 # combed sideways at the front
        return f + side * (tw * np.sin(3 * t + tw * 9)) + np.array([sweep * k, -drop * t, 0])
    # rows from the nape and sides up to the crown, so upper locks lie on lower ones
    rows = look.get("rows", ((.98, 38, .105, .026, .5), (.80, 34, .115, .028, .65), (.60, 28, .125, .030, .8), (.40, 20, .135, .031, .95), (.2, 13, .14, .032, 1.05)))
    for q, (x, cnt, L, w, lf) in enumerate(rows):
        for i in range(cnt):
            az = (i + r.uniform(-.3, .3) + .5 * (q % 2)) / cnt * 360 - 180
            R = direction(np.float64(az), np.float64(ln(az)) + 3); d = slerp(C, R, x)
            back = smooth(110, 150, abs(az)); front = smooth(60, 25, abs(az))
            LL = L * g * r.uniform(.8, 1.15) * (1 + look.get("nape", .55) * back * (x > .4)) * (1 - look.get("fringe", .25) * front * (x > .9))
            sweep = part + r.uniform(-.35, .35); tw = r.uniform(-.35, .35) * look.get("mess", 1); dr = .8 * (1 - front)
            v = vol * lf; tip = r.uniform(.6, 1.5) * look.get("mess", 1)
            a2, e2 = angles(d)
            H.scalp_lock(float(a2), float(e2), LL, w * r.uniform(.85, 1.2), lambda d, t: away(d, t, tw, sweep, dr), n=8, seg=3,
                         lift=(v * .35 + .001, v, v * 1.02, v * .7 + .003 * tip), thick=.20, roll=r.uniform(-.18, .18),
                         prof=lambda t: smooth(-.6, .2, t) * (1 - .9 * smooth(.5, 1.03, t)))
    # what hangs below the ears swings: at the nape and on each side
    top, low = H.sk.C[1] + .02, H.sk.C[1] - .11; swing = {}
    for name, az in (("hair", 180), ("hairl", 90), ("hairr", -90)):
        swing[name] = chain(h, np.stack([H.sk.at(direction(np.float64(az), np.float64(e))[None], .012)[0] for e in (8, -20, -48)]), 2, name)
    for q, V in enumerate(H.V):
        x = np.clip((top - V[:, 1]) / (top - low), 0, 1); a = np.degrees(np.arctan2(V[:, 0], V[:, 2] - H.sk.C[2])); W = np.zeros((len(V), len(h.names)))
        for name, at in (("hair", 180), ("hairl", 90), ("hairr", -90)):
            d = np.abs((a - at + 180) % 360 - 180); w = swing[name](x); W += np.pad(w, ((0, 0), (0, len(h.names) - w.shape[1]))) * np.clip(1 - d / 90, 0, 1)[:, None]
        W[:, h.names.index("head")] += np.maximum(1 - W.sum(1), 0); H.W[q] = W / W.sum(1, keepdims=True)
    return H


def puff(h, look):
    """Natural curls combed up into one big round puff."""
    H = Hair(h); sk = H.sk; r = H.rng; k = h.st["head"] / 1.25
    ln = line(look.get("line", HAIRLINE_F)); tie = (180, 60)
    H.cap(ln, tie, cols=90, rows=12, lift=.007, ridge=.0030, k=31, stop=.93)
    # at the back the edge is no line: short hair combed up over it
    td = direction(*map(np.float64, tie)); q = np.linspace(0, 1, 4)
    for i in range(look.get("nape", 0)):
        az = r.choice((-1, 1)) * r.uniform(98, 180); d = direction(np.float64(az), np.float64(ln(abs(az))) + r.uniform(-3.0, 1.5)); P, N = [], []
        up = td - d * (td @ d); up /= np.linalg.norm(up); f = up + np.cross(d, up) * r.normal(0, .22); L = r.uniform(.022, .040)
        for u in q: e = d + f * u * L / .11; e = e / np.linalg.norm(e); P.append(sk.at(e[None], .0008 + .0085 * smooth(0, .8, u))[0]); N.append(e)
        H.lock(np.array(P), np.array(N), r.uniform(.006, .011), .20, i % 4, seg=1, prof=lambda x: smooth(-.45, .35, x) * (1 - .75 * smooth(.5, 1.05, x)), C=sk.C)
    T = direction(*map(np.float64, tie)); p0 = sk.at(T[None], .010)[0]
    ax = np.array([0, .84, -.54]); ax /= np.linalg.norm(ax); R = look.get("size", .118) * k; c = p0 + ax * R * .60
    nod = chain(h, np.stack([p0, p0 + ax * R]), 1); H.W[0] = np.pad(H.W[0], ((0, 0), (0, 1)))    # the ball bobs on its band
    # dark core so no gaps show
    a = np.arange(14) * 2 * np.pi / 14; el = np.radians(np.linspace(-85, 88, 9)); S1 = np.cross(ax, [1, 0, 0]); S1 /= np.linalg.norm(S1); S2 = np.cross(ax, S1)
    V = np.array([c + R * look.get("core", .80) * (np.cos(e) * (np.cos(t) * S1 + np.sin(t) * S2) + np.sin(e) * ax) for e in el for t in a])
    F = geo.grid(9, 14, True); f = F[60]
    if np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]]) @ (V[f[0]] - c) < 0: F = [q[::-1] for q in F]
    uv = np.array([(abs((j / 14 * 4) % 2 - 1) * H.CAP * .95 + .01, .35 + .5 * i / 8) for i in range(9) for j in range(14)])
    H._add(V, F, [uv[f] for f in F], nod(np.ones(len(V))), c)
    m = look.get("n", 200); ga = np.pi * (3 - 5 ** .5)
    for i in range(m):
        y = 1 - 1.80 * (i + .5) / m; q = np.sqrt(1 - y * y); t = i * ga
        d = q * np.cos(t) * S1 + q * np.sin(t) * S2 + y * ax; d += r.normal(0, .05, 3); d /= np.linalg.norm(d)
        # each curl is a small loop lying on the ball, its middle lifted outwards
        u = np.linspace(0, 1, 9); t1 = np.cross(d, r.normal(size=3)); t1 /= np.linalg.norm(t1); t2 = np.cross(d, t1)
        a = (u - .5) * r.uniform(3.4, 4.6); rr = R * r.uniform(.12, .19); up = R * (.80 + r.uniform(.02, .20) * np.sin(np.pi * u) + r.uniform(-.02, .06))
        P = c + d * up[:, None] + (t1 * np.sin(a)[:, None] + t2 * (np.cos(a) - .3)[:, None]) * rr
        N = d * .8 + (t1 * np.sin(a)[:, None] + t2 * np.cos(a)[:, None]) * .8; N /= np.linalg.norm(N, axis=1, keepdims=True)
        H.lock(P, N, R * r.uniform(.17, .25), .34, i % 4, seg=2, prof=lambda x: smooth(-.35, .25, x) * (1 - .7 * smooth(.7, 1.05, x)), C=c, W=nod(np.ones(9)))
    a = np.linspace(0, 2 * np.pi, 21)[:-1]; b = np.linspace(0, 2 * np.pi, 9)[:-1]; o = p0 + ax * .006
    V = np.array([o + (S1 * np.cos(p) + S2 * np.sin(p)) * (R * .40 + .009 * np.cos(q)) + ax * .011 * np.sin(q) for p in a for q in b])
    F = geo.grid(20, 8, True) + [[19 * 8 + j, 19 * 8 + (j + 1) % 8, (j + 1) % 8, j] for j in range(8)]
    f = F[0]
    if np.cross(V[f[1]] - V[f[0]], V[f[2]] - V[f[0]]) @ (V[f[0]] - o - (S1 * R * .4)) < 0: F = [q[::-1] for q in F]
    H.band = (V, F)
    return H


def moustache(h, look, name="moustache"):
    """Thick combed locks from under the nose outwards. Follows the face morphs."""
    from skin import follow, onto_face
    H = Hair(h); r = H.rng; m = (h.J["l-eye"] + h.J["r-eye"]) / 2; s = h.J["l-eye"][0] - h.J["r-eye"][0]
    # the face profile gives the base of the nose and the line between the lips
    yy = np.linspace(m[1] - .2 * s, m[1] - 1.5 * s, 240); z = onto_face(h, 0 * yy, yy)[:, 2]
    a = int(np.argmax(z[:130])); b = a + 6
    while z[b + 1] <= z[b]: b += 1
    lip = b + 6 + int(np.argmax(z[b + 6:b + 50])); c = lip
    while z[c + 1] <= z[c]: c += 1
    y0, y1 = yy[b], yy[c]; dy = y0 - y1
    zl = z[b:c].max()
    for row, (cnt, w, off) in enumerate(((9, .024, .005), (8, .022, .0085))):
        for g in (1, -1):
            for i in range(cnt):
                u = (i + .5) / cnt; t = np.linspace(0, 1, 8)
                x = (.012 + .22 * u + (.06 + .30 * u) * t) * s * (1.0 if row == 0 else .92)
                y = y0 - dy * (.10 + .14 * u) - dy * (1.02 + .10 * u) * t ** 1.25 + dy * .75 * u * t ** 2.5 + r.normal(0, .0008)
                P = onto_face(h, m[0] + g * x, y); f = np.minimum(P[:, 2], zl + .001); P[:, 2] = np.maximum(f, zl - .010 - .9 * x ** 2 / s)
                nrm = np.stack([g * 5.5 * x, .25 - .5 * t, np.ones(8)], 1); nrm /= np.linalg.norm(nrm, axis=1, keepdims=True)
                P = P + nrm * (off * (.6 + .6 * np.sin(np.pi * np.clip(t * .8 + .1, 0, 1))))[:, None]
                H.lock(P, nrm, w * r.uniform(.85, 1.15), .30, None, seg=3, C=np.array([m[0], (y0 + y1) / 2, zl - .05]), prof=lambda t: smooth(-.5, .15, t) * (1 - .8 * smooth(.55, 1.03, t)))
    pad_weights(H); p = H.part(dict(look, root=.15), name, 512)
    i, w = h.bind(np.c_[p.v[:, 0], np.maximum(p.v[:, 1], y1 + .45 * dy), p.v[:, 2]], 6); p.morphs = follow(h, i, w)    # the upper lip carries it, the lower one opens below it
    return p
