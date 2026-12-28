# SPDX-License-Identifier: Apache-2.0
"""Blender: render leaf-cluster cut-outs from generated leaves and flowers.
blender -b -P cards.py -- [species...]   writes TMP/cards/<species>.npy (premultiplied linear RGBA)"""
import os, sys
import bpy
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import TMP, lin

UP = np.array([0, 1.0, 0])
Z = np.array([0, 0, 1.0])


def hx(s):
    return lin(np.array([int(s[i:i + 2], 16) for i in (0, 2, 4)]) / 255).astype(float)


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


PROFILE = {
    "ovate": lambda t: np.sin(np.pi * t ** 0.75) ** 0.85,
    "ellip": lambda t: np.sin(np.pi * t ** 0.95) ** 0.7,
    "lance": lambda t: np.sin(np.pi * t ** 0.8) ** 0.75,
    "obov": lambda t: np.sin(np.pi * t ** 1.5) ** 0.8,
    "petal": lambda t: np.clip(np.sin(np.pi * t ** 1.6) ** 0.6 + 0.12 * (1 - t), 0, 1) * np.where(t > 0.97, 0.75, 1),
    "needle": lambda t: np.where(t < 0.99, 1 - 0.55 * t, 0.12),
    "scale": lambda t: np.where(t < 0.99, 0.75 + 0.5 * t - 0.6 * t ** 3, 0.3),
    "blade": lambda t: (1 - t ** 2.2) * (0.6 + 0.4 * np.minimum(t * 4, 1)) + 0.02,
}


class Mesh:
    def __init__(s):
        s.v, s.f, s.c, s.n = [], [], [], 0

    def leaves(s, P, D, N, L, W, c0, c1, prof="ovate", fold=0.25, curl=0.15, rows=6, var=0.12, rng=None, rib=0.12):
        """Instances of one leaf. P root, D direction, N face normal, L length, W half width, c0 to c1 = root to tip colour."""
        P, D, N = (np.atleast_2d(a).astype(float) for a in (P, D, N))
        k = len(P)
        D = unit(D)
        S = unit(np.cross(D, N))
        N = np.cross(S, D)
        L, W, fold, curl = (np.broadcast_to(np.asarray(a, float), k) for a in (L, W, fold, curl))
        t = np.linspace(0, 1, rows)
        w = PROFILE[prof](np.clip(t, 1e-4, 1 - 1e-4))
        sx = np.array([-1, 0, 1.0])
        T, X = np.meshgrid(t, sx, indexing="ij")
        T, X, Wd = T.ravel(), X.ravel(), np.repeat(w, 3)
        v = (P[:, None] + D[:, None] * (L[:, None] * T)[..., None] + S[:, None] * (W[:, None] * Wd * X)[..., None]
             + N[:, None] * (W[:, None] * Wd * np.abs(X) * fold[:, None] - curl[:, None] * L[:, None] * T ** 2)[..., None])
        c0, c1 = np.broadcast_to(c0, (k, 3)), np.broadcast_to(c1, (k, 3))
        c = c0[:, None] * (1 - T)[:, None] + c1[:, None] * T[:, None]
        c = c * (1 + rib * (X == 0) - rib * 0.5 * (X != 0))[None, :, None]
        if rng is not None:
            c = c * (1 + rng.normal(0, var, (k, 1, 1))) * (1 + rng.normal(0, var * 0.35, (k, 1, 3)))
        i = np.arange(rows - 1)[:, None] * 3 + np.array([0, 1])
        i = i.ravel()
        q = np.column_stack([i, i + 1, i + 4, i + 3])
        f = (q[None] + (np.arange(k) * rows * 3)[:, None, None]).reshape(-1, 4) + s.n
        s.v.append(v.reshape(-1, 3)); s.f.append(f); s.c.append(np.clip(c, 0, 1).reshape(-1, 3)); s.n += k * rows * 3

    def ball(s, P, r, c, c2=None, seg=10):
        th = np.linspace(0, np.pi, seg // 2 + 1)
        ph = np.linspace(0, 2 * np.pi, seg + 1)
        A, B = np.meshgrid(th, ph, indexing="ij")
        d = np.stack([np.sin(A) * np.cos(B), np.cos(A), np.sin(A) * np.sin(B)], -1).reshape(-1, 3)
        i, j = np.meshgrid(np.arange(seg // 2), np.arange(seg), indexing="ij")
        a = (i * (seg + 1) + j).ravel()
        q = np.column_stack([a, a + 1, a + seg + 2, a + seg + 1])
        for p in np.atleast_2d(P):
            s.v.append(p + d * r); s.f.append(q + s.n); s.n += len(d)
            m = (d[:, 1:2] * 0.5 + 0.5)
            s.c.append(np.clip(c * m + (c if c2 is None else c2) * (1 - m), 0, 1))

    def arrays(s):
        return np.concatenate(s.v), np.concatenate(s.f), np.concatenate(s.c)


def path(p, d, L, bend, n=8):
    """Curved shoot: n points from p along d, bending towards `bend`."""
    t = np.linspace(0, 1, n)[:, None]
    q = p + d * L * t + np.asarray(bend) * L * t ** 2
    return q, unit(np.gradient(q, axis=0))


def leafy(m, q, tan, sp, rng, k=None, t0=0.2):
    """Leaves in a spiral along a shoot."""
    k = k or sp["per"]
    t = np.linspace(t0, 1, k)
    i = t * (len(q) - 1)
    P = np.stack([np.interp(i, np.arange(len(q)), q[:, a]) for a in range(3)], 1)
    T = unit(np.stack([np.interp(i, np.arange(len(q)), tan[:, a]) for a in range(3)], 1))
    a = unit(np.cross(T, Z + 0.01))
    b = np.cross(T, a)
    w = np.arange(k) * (np.pi if sp.get("flat") else 2.4) + rng.random() * 6.3 + rng.normal(0, 0.25, k)
    side = a * np.cos(w)[:, None] + b * np.sin(w)[:, None]
    ang = np.radians(sp.get("angle", 52)) * (1.15 - 0.55 * t) + rng.normal(0, 0.12, k)
    D = T * np.cos(ang)[:, None] + side * np.sin(ang)[:, None]
    N = unit(Z * 0.9 + T * 0.5 - side * 0.3 + rng.normal(0, 0.28, (k, 3)))
    young = np.clip(t + rng.normal(0, 0.2, k), 0, 1)[:, None]
    c0 = sp["old"] * (1 - young) + sp["new"] * young
    s = rng.uniform(0.75, 1.12, k) * (1.05 - 0.3 * t)
    m.leaves(P, D, N, sp["L"] * s, sp["W"] * s, c0 * 0.85, c0 * 1.12, sp.get("shape", "ovate"), sp.get("fold", 0.3), sp.get("curl", 0.15), rng=rng, var=sp.get("var", 0.12))


def twig(m, q, w, c):
    d = np.diff(q, axis=0)
    m.leaves(q[:-1], d, np.tile(Z, (len(d), 1)), np.linalg.norm(d, axis=1) * 1.05, w, c, c, "needle", 0.4, 0, rows=2)


def disc(rng, k):
    """Even points on a unit disc."""
    i = np.arange(k) + 0.5
    r, a = np.sqrt(i / k), i * 2.39996 + rng.random() * 6.3
    return np.column_stack([r * np.cos(a), r * np.sin(a)]) + rng.normal(0, 0.20 / np.sqrt(k), (k, 2))


def flower(m, P, N, r, c0, c1, rng, n=5, prof="petal", eye=None, cup=-0.25, wide=0.42):
    P, N = np.atleast_2d(P), unit(np.atleast_2d(N))
    k = len(P)
    a = unit(np.cross(N, UP + 0.013))
    b = np.cross(N, a)
    w = rng.random((k, 1)) * 6.3 + np.arange(n)[None] * 2 * np.pi / n
    D = a[:, None] * np.cos(w)[..., None] + b[:, None] * np.sin(w)[..., None]
    rr = np.repeat(np.broadcast_to(r, k), n)
    NN = np.repeat(N, n, 0)
    vv = np.repeat(1 + rng.normal(0, 0.08, (k, 1)), n, 0)
    m.leaves(np.repeat(P, n, 0), D.reshape(-1, 3) + NN * 0.25, NN, rr, rr * wide, c0 * vv, c1 * vv, prof, 0.15, cup * -1, rows=6, rib=0.03)
    if eye is not None:
        m.ball(P + N * np.reshape(np.broadcast_to(r, k), (-1, 1)) * 0.12, float(np.mean(r)) * 0.2, eye, seg=6)


def puff(sp, rng):
    """Leafy tuft seen from its tip."""
    m = Mesh()
    k = sp["shoots"]
    for (x, y) in disc(rng, k):
        z = np.sqrt(max(0.05, 1.15 - x * x - y * y)) * 0.62
        tip = np.array([x * 0.74, y * 0.74, z])
        root = tip * np.array([0.30, 0.30, 0]) + [0, 0, -0.25]
        d = tip - root
        q, t = path(root, d, 1, np.array([0, -0.06, 0]) + rng.normal(0, 0.06, 3))
        twig(m, q, 0.010, sp["wood"])
        if sp.get("tip"):
            sp["tip"](m, q, t, sp, rng)
        else:
            leafy(m, q, t, sp, rng)
        if sp.get("bloom") and rng.random() < sp.get("bloom_p", 1):
            sp["bloom"](m, q[-1], t[-1], sp, rng)
    return m


def spray(sp, rng):
    """Side view of a leafy branch end, stem at the bottom centre."""
    m = Mesh()
    k = sp.get("side", max(8, int(sp["shoots"] * 0.62)))
    q, t = path(np.array([0, -0.98, 0]), np.array([rng.normal(0, 0.12), 1, 0]), 1.45, rng.normal(0, 0.08, 3) * [1, 0, 1], 14)
    twig(m, q, 0.016, sp["wood"])
    shoots = [(q[8:], t[8:])]
    for i in range(k):
        a = 0.12 + 0.8 * i / k
        j = int(a * 13)
        s = (-1) ** i
        d = unit(t[j] * rng.uniform(0.5, 0.8) + np.array([s * 1.0, 0, 0]) + Z * rng.uniform(-0.7, 1.1))
        shoots.append(path(q[j], d, (0.90 - 0.45 * a) * rng.uniform(0.6, 1.1), np.array([0, 0.18, 0])))
    for q2, t2 in shoots:
        twig(m, q2, 0.009, sp["wood"])
        (sp["tip"] if sp.get("tip") else leafy)(m, q2, t2, sp, rng)
        if sp.get("bloom") and rng.random() < sp.get("bloom_p", 1):
            sp["bloom"](m, q2[-1], t2[-1], sp, rng)
    return m


def needles(m, q, t, sp, rng):
    """Pine shoot: long soft needles brushing forward."""
    k = sp["per"]
    a = rng.uniform(0.35, 1, k)
    i = a * (len(q) - 1)
    P = np.stack([np.interp(i, np.arange(len(q)), q[:, c]) for c in range(3)], 1)
    T = t[np.round(i).astype(int)]
    R = unit(np.cross(T, rng.normal(0, 1, (k, 3))))
    sp_ = rng.uniform(0.25, 1.05, k)[:, None]
    D = T * np.cos(sp_) + R * np.sin(sp_) + [0, 0.05, 0]
    y = np.clip(a + rng.normal(0, 0.25, k), 0, 1)[:, None]
    c = sp["old"] * (1 - y) + sp["new"] * y
    m.leaves(P, D, Z + rng.normal(0, 0.4, (k, 3)), sp["L"] * rng.uniform(0.7, 1.1, k), sp["W"], c * 0.8, c * 1.2, "needle", 0.2, 0.12, rows=3, rng=rng, var=0.15)


def cypress(m, q, t, sp, rng):
    """Scale foliage: fern-like plumes of short thick strips."""
    for j in range(1, len(q)):
        for s in (-1, 1):
            f = 1 - 0.55 * j / len(q)
            d = unit(t[j] + np.array([s * 0.75, 0.25, 0]) + rng.normal(0, 0.3, 3))
            q2, t2 = path(q[j], d, sp["L"] * f * rng.uniform(0.8, 1.3), [0, 0.25, 0], 6)
            y = rng.random()
            c = sp["old"] * (1 - y) + sp["new"] * y
            k = 5
            a = np.repeat(q2[1:], 2, 0)
            sd = np.tile([[-1.0], [1.0]], (k, 1))
            sx = unit(np.cross(np.repeat(t2[1:], 2, 0), Z))
            D = np.repeat(t2[1:], 2, 0) + sx * sd * 0.75
            m.leaves(a, D, Z + rng.normal(0, 0.3, (2 * k, 3)), sp["L"] * 0.42 * f, sp["W"], c * 0.85, c * 1.15, "scale", 0.4, 0, rows=4, rng=rng)
            twig(m, q2, sp["W"] * 0.9, c * 0.9)


def pinnate(m, q, t, sp, rng):
    """Feathery compound leaf along the shoot."""
    k = 12
    i = np.linspace(0.15, 1, k) * (len(q) - 1)
    P = np.stack([np.interp(i, np.arange(len(q)), q[:, c]) for c in range(3)], 1)
    T = t[np.round(i).astype(int)]
    S = unit(np.cross(T, Z + rng.normal(0, 0.2, 3)))
    for s in (-1, 1):
        y = rng.random()
        c = sp["old"] * (1 - y) + sp["new"] * y
        m.leaves(P, T * 0.55 + S * s, Z + rng.normal(0, 0.2, (k, 3)), sp["L"] * np.sin(np.linspace(0.5, 2.9, k)) ** 0.6, sp["W"], c * 0.9, c * 1.1, "ellip", 0.2, 0.1, rng=rng, rows=5)


def bloom(n, spread, r, c0, c1, eye=None, petals=5, cup=-0.25, wide=0.42, up=0.0):
    def f(m, p, t, sp, rng):
        o = rng.normal(0, 1, (n, 3)) * [1, 1, 0.55]
        o = o / np.maximum(1, np.linalg.norm(o, axis=1, keepdims=True)) * spread
        N = unit(Z * 0.8 + unit(o + 1e-6) * 0.7 + t * 0.4 + UP * up)
        flower(m, p + o + Z * 0.05, N, r * rng.uniform(0.8, 1.15, n), c0, c1, rng, petals, "petal", eye, cup, wide)
    return f


def fruit(c, c2, r):
    def f(m, p, t, sp, rng):
        m.ball(p + [0, -r * 1.2, 0.10], r, c, c2, 14)
    return f


def frond(sp, rng, dead=False):
    """Feather palm leaf, stem left to right, in a 4:1 cell."""
    m = Mesh()
    n = sp["n"]
    x = np.linspace(-0.97, 0.91, n)
    u = (x + 0.97) / 1.88
    q = np.column_stack([np.linspace(-1, 0.92, 24), np.zeros(24), np.zeros(24)])
    m.leaves(q[:-1], np.diff(q, axis=0), np.tile(Z, (23, 1)), 0.09, np.linspace(0.020, 0.004, 23), sp["stem"], sp["stem"], "needle", 0.4, 0, rows=2)
    for s in (-1, 1):
        k = u > 0.10
        ln = 0.27 * np.sin(np.pi * np.clip(u * 0.84 + 0.14, 0, 1)) ** 0.55 * (1 - 0.45 * np.clip((u - 0.7) / 0.3, 0, 1))
        a = np.radians(62 - 34 * u) + rng.normal(0, 0.05, n)
        D = np.column_stack([np.cos(a), s * np.sin(a), rng.normal(0, 0.12, n)])
        y = np.clip(rng.normal(0.5, 0.25, n), 0, 1)[:, None]
        c = sp["old"] * (1 - y) + sp["new"] * y
        P = np.column_stack([x, np.zeros(n), np.zeros(n)])
        N = Z + np.column_stack([rng.normal(0, 0.15, n), s * 0.3 * np.ones(n), np.zeros(n)])
        L = np.minimum(np.minimum(ln / np.maximum(np.sin(a), 0.3), 0.36), (1.0 - x) / np.maximum(np.cos(a), 0.2))
        m.leaves(P[k], D[k], N[k], L[k], sp["W"], (c * 0.85)[k], (c * 1.15)[k], "lance", 0.35, 0.12, rng=rng, rows=5, var=0.1)
    return m


def fan(sp, rng):
    """Fan palm leaf, stalk at the bottom centre."""
    m = Mesh()
    n = sp["n"]
    o = np.array([0, -0.30, 0])
    twig(m, np.array([[0, -0.98, 0], [0, -0.6, 0], o]), 0.022, sp["stem"])
    a = np.radians(np.linspace(-128, 128, n)) + rng.normal(0, 0.02, n)
    D = np.column_stack([np.sin(a), np.cos(a), 0.18 * np.cos(np.arange(n) * np.pi)])
    y = np.clip(rng.normal(0.5, 0.25, n), 0, 1)[:, None]
    c = sp["old"] * (1 - y) + sp["new"] * y
    L = (1.18 - 0.42 * np.abs(a / a.max()) ** 1.6) * rng.uniform(0.92, 1.05, n)
    m.leaves(np.tile(o, (n, 1)), D, np.tile(Z, (n, 1)), L, sp["W"], c * 0.75, c * 1.2, "obov", 0.5, 0.05, rng=rng, rows=8, var=0.07)
    return m


def spikes(sp, rng):
    """Tall stems with flower spikes (lavender) or plain blades (grass, reeds)."""
    m = Mesh()
    k = sp["stems"]
    for i in range(k):
        x = rng.normal(0, 0.10)
        lean = (i / (k - 1) - 0.5) * sp["fan"] + rng.normal(0, 0.08)
        L = rng.uniform(1.25, 1.85)
        q, t = path(np.array([x, -1.0, rng.normal(0, 0.1)]), unit(np.array([lean, 1, 0])), L, np.array([lean * 0.25, -abs(lean) * 0.12, 0]), 14)
        y = rng.random()
        c = sp["old"] * (1 - y) + sp["new"] * y
        if sp.get("spike"):
            twig(m, q, 0.008, c)
            h = int(14 * rng.uniform(0.58, 0.68))
            for j in range(h, 14):
                w = 1 - 0.6 * (j - h) / (14 - h)
                n = 7
                a = rng.random(n) * 6.3
                D = np.column_stack([np.cos(a), np.full(n, 0.8), np.abs(np.sin(a))])
                cc = sp["spike"][rng.integers(len(sp["spike"]))]
                m.leaves(np.tile(q[j], (n, 1)) + rng.normal(0, 0.008, (n, 3)), D, Z + rng.normal(0, 0.3, (n, 3)), 0.075 * w + 0.02, 0.022, cc * 0.8, cc * 1.25, "ellip", 0.2, 0.1, rows=5, rng=rng)
        else:
            k2 = 9
            q, t = path(q[0], t[0], L, np.array([lean * 0.5, -abs(lean) * 0.35 - 0.05, 0]), k2)
            d = np.diff(q, axis=0)
            w = sp["W"] * PROFILE["blade"](np.linspace(0, 1, k2))
            for j in range(k2 - 1):
                s0 = unit(np.cross(t[j], Z)) * w[j]
                s1 = unit(np.cross(t[j + 1], Z)) * w[j + 1]
                f = np.array([[0, 1, 2, 3]]) + m.n
                m.v.append(np.array([q[j] - s0, q[j] + s0, q[j + 1] + s1, q[j + 1] - s1])); m.f.append(f); m.n += 4
                g = lambda u: np.clip(sp["base"] * (1 - u) + c * u * 1.1, 0, 1)
                a, b = min(1, j / 4), min(1, (j + 1) / 4)
                m.c.append(np.array([g(a) * 0.9, g(a) * 1.08, g(b) * 1.08, g(b) * 0.9]))
            if sp.get("plume") is not None and rng.random() < sp["plume_p"]:
                for j in range(5, k2):
                    n = 26
                    D = t[j] + rng.normal(0, 0.16 if sp.get("slim") else 0.45, (n, 3))
                    m.leaves(q[j] + rng.normal(0, 0.012, (n, 3)), D, Z + rng.normal(0, 0.3, (n, 3)), 0.12 * (1.2 - 0.1 * (j - 5)), 0.008, sp["plume"], sp["plume"] * 1.2, "needle", 0.1, 0.1, rows=3, rng=rng)
    return m


W1 = hx("6b5136")
G = lambda **k: dict(dict(wood=W1), **k)
WHITE, YEL = hx("fff6ee"), hx("f2c230")
OAK = G(shoots=30, per=10, L=0.25, W=0.062, old=hx("3f6b22"), new=hx("86b03c"), shape="ovate", fold=0.35)
OLIVE = G(shoots=26, per=13, L=0.24, W=0.027, old=hx("5f7f46"), new=hx("a9bd7e"), shape="lance", fold=0.2, var=0.16, angle=44)
PINE = G(shoots=26, per=78, L=0.27, W=0.0075, old=hx("33611f"), new=hx("7fae3e"), tip=needles)
CYP = G(shoots=22, side=20, per=8, L=0.21, W=0.016, old=hx("23501f"), new=hx("568a36"), tip=cypress)
CIT = G(shoots=26, per=9, L=0.29, W=0.072, old=hx("2f6b1e"), new=hx("7fb636"), shape="ovate", fold=0.45)
JAC_L = G(shoots=20, side=12, per=9, L=0.13, W=0.018, old=hx("35592a"), new=hx("5f8538"), tip=pinnate)
JAC = G(shoots=30, side=14, per=4, L=0.13, W=0.03, old=hx("5b7f35"), new=hx("9cb95a"), bloom=bloom(15, 0.17, 0.078, hx("6a3fb0"), hx("a583e6"), None, 5, -0.5, 0.45))
OLE = G(shoots=24, per=12, L=0.36, W=0.036, old=hx("3a6f2c"), new=hx("7eae4a"), shape="lance", angle=40)
OLE_F = dict(OLE, bloom=bloom(7, 0.13, 0.115, hx("d9417f"), hx("ff9cc4"), hx("fff0d8"), 5, -0.1, 0.46), bloom_p=0.75)
BLO = G(shoots=26, side=13, per=3, L=0.15, W=0.03, old=hx("7d9a4a"), new=hx("b9c96a"), wood=hx("5a4038"), bloom=bloom(11, 0.16, 0.088, hx("f07fa6"), hx("ffe3ec"), hx("d8577f"), 5, -0.05, 0.50))
BOU = G(shoots=25, side=13, per=6, L=0.15, W=0.05, old=hx("3f7a28"), new=hx("83b440"), bloom=bloom(8, 0.15, 0.115, hx("a80f66"), hx("f653ab"), None, 3, -0.35, 0.50))
BUSH = G(shoots=34, per=10, L=0.19, W=0.055, old=hx("3c7524"), new=hx("93c045"), shape="ellip", fold=0.35)
BOX = G(shoots=60, per=9, L=0.115, W=0.040, old=hx("34701f"), new=hx("8cc03e"), shape="ellip", fold=0.4)
ROS = G(shoots=44, side=20, per=26, L=0.12, W=0.0125, old=hx("44683f"), new=hx("93ad72"), shape="lance", angle=50, bloom=bloom(3, 0.06, 0.035, hx("6b78d0"), hx("a9b2f0")), bloom_p=0.35)


def bed(c0, c1, eye, petals=5, r=0.10, n=6):
    return G(shoots=30, per=6, L=0.2, W=0.05, old=hx("3c7a26"), new=hx("86b83e"), bloom=bloom(n, 0.13, r, c0, c1, eye, petals, -0.1, 0.42 if petals < 8 else 0.2), bloom_p=0.72)


# Cards four in a column instead of two by two.
ROWS = {"palm"}
SPECIES = {
    # name: list of (cell x, y, w, h in quarters of the atlas, function, spec)
    "pine": [(puff, PINE), (puff, PINE), (spray, PINE), (puff, PINE)],
    "cypress": [(spray, CYP), (spray, CYP), (spray, CYP), (puff, CYP)],
    "olive": [(puff, OLIVE), (puff, OLIVE), (spray, OLIVE), (spray, OLIVE)],
    "oak": [(puff, OAK), (puff, OAK), (spray, OAK), (puff, OAK)],
    "citrus": [(puff, CIT), (puff, dict(CIT, bloom=fruit(hx("ffa21f"), hx("ef6c0a"), 0.115), bloom_p=0.16)), (spray, CIT), (puff, dict(CIT, bloom=fruit(hx("ffa21f"), hx("ef6c0a"), 0.115), bloom_p=0.1))],
    "jacaranda": [(puff, JAC), (puff, JAC), (spray, JAC), (spray, JAC_L)],
    "oleander": [(puff, OLE_F), (puff, OLE_F), (spray, OLE_F), (puff, OLE)],
    "blossom": [(puff, BLO), (puff, BLO), (spray, BLO), (puff, BLO)],
    "bougainvillea": [(puff, BOU), (puff, BOU), (spray, BOU), (puff, dict(BOU, bloom_p=0.25, per=9))],
    "bush": [(puff, BUSH), (puff, BUSH), (spray, BUSH), (puff, BUSH)],
    "boxwood": [(puff, BOX), (puff, BOX), (spray, BOX), (puff, BOX)],
    "rosemary": [(puff, ROS), (puff, ROS), (spray, ROS), (spray, ROS)],
    "flowers": [(puff, bed(hx("d41f2a"), hx("ff5348"), hx("7d0f14"))), (puff, bed(hx("f0a010"), hx("ffdc4a"), hx("a85a08"), 9, 0.12, 4)),
                (puff, bed(hx("f4ecff"), hx("ffffff"), YEL, 11, 0.12, 4)), (puff, bed(hx("8a35b8"), hx("d57df0"), YEL))],
    "lavender": [(spikes, G(stems=19, fan=1.15, old=hx("6d8a5a"), new=hx("9db57f"), spike=[hx("6a4bc0"), hx("8a6be0"), hx("7a50c8")]))] * 2
                + [(puff, dict(ROS, old=hx("6b8a5c"), new=hx("aec393"), bloom=None)), (spikes, G(stems=26, fan=1.3, old=hx("6b8a5c"), new=hx("aec393"), base=hx("5a7048"), W=0.022))],
    "grasses": [(spikes, G(stems=24, fan=1.2, old=hx("b79a55"), new=hx("e2cd8c"), base=hx("8a8a45"), W=0.018, plume=hx("eedcae"), plume_p=0.5)),
                (spikes, G(stems=30, fan=1.35, old=hx("9f9a4c"), new=hx("d9c47e"), base=hx("6f8a3c"), W=0.018)),
                (spikes, G(stems=26, fan=0.62, old=hx("5d8a35"), new=hx("a3c15f"), base=hx("7d8a48"), W=0.017, plume=hx("cdb48a"), plume_p=0.42, slim=True)),
                (spikes, G(stems=32, fan=0.75, old=hx("5d8a35"), new=hx("aac866"), base=hx("7d8a48"), W=0.017))],
    "palm": [(frond, dict(n=66, W=0.0125, stem=hx("9aa552"), old=hx("3d7226"), new=hx("86ad45"))), (frond, dict(n=62, W=0.0125, stem=hx("9aa552"), old=hx("467a2a"), new=hx("94b84c"))),
             (frond, dict(n=66, W=0.0125, stem=hx("a8a052"), old=hx("568431"), new=hx("a5bd55"))), (frond, dict(n=56, W=0.011, stem=hx("a98a55"), old=hx("8a6a38"), new=hx("c2a263")))],
    "fanpalm": [(fan, dict(n=38, W=0.070, stem=hx("8fa04e"), old=hx("3f7729"), new=hx("8cb548"))), (fan, dict(n=36, W=0.070, stem=hx("8fa04e"), old=hx("4a8030"), new=hx("9bc152"))),
                (fan, dict(n=38, W=0.070, stem=hx("8fa04e"), old=hx("467a2a"), new=hx("a5c65a"))), (fan, dict(n=32, W=0.060, stem=hx("a98a55"), old=hx("93713c"), new=hx("c8a766")))],
}


def setup():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    s.cycles.device = "CPU"
    s.cycles.samples = 12
    s.cycles.use_denoising = False
    s.cycles.max_bounces = 3
    s.render.film_transparent = True
    s.view_settings.view_transform = "Raw"
    s.render.image_settings.file_format = "OPEN_EXR"
    s.render.image_settings.color_mode = "RGBA"
    w = bpy.data.worlds.new("w")
    s.world = w
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
    w.node_tree.nodes["Background"].inputs[1].default_value = 0.80
    c = bpy.data.objects.new("c", bpy.data.cameras.new("c"))
    c.data.type = "ORTHO"
    c.location = (0, 0, 10)
    s.collection.objects.link(c)
    s.camera = c
    l = bpy.data.objects.new("l", bpy.data.lights.new("l", "SUN"))
    l.data.energy = 1.1
    l.data.angle = 1.2
    l.rotation_euler = (-0.75, 0.25, 0)
    s.collection.objects.link(l)
    m = bpy.data.materials.new("m")
    m.use_nodes = True
    t = m.node_tree
    t.nodes.clear()
    a, d, tr, mx, o = (t.nodes.new(n) for n in ("ShaderNodeAttribute", "ShaderNodeBsdfDiffuse", "ShaderNodeBsdfTranslucent", "ShaderNodeMixShader", "ShaderNodeOutputMaterial"))
    a.attribute_name = "col"
    mx.inputs[0].default_value = 0.25
    t.links.new(a.outputs[0], d.inputs[0]); t.links.new(a.outputs[0], tr.inputs[0])
    t.links.new(d.outputs[0], mx.inputs[1]); t.links.new(tr.outputs[0], mx.inputs[2]); t.links.new(mx.outputs[0], o.inputs[0])
    return s, c, m


def shoot(s, cam, mat, mesh, w, h):
    v, f, c = mesh.arrays()
    lo, hi = np.percentile(v[:, :2], 0.05, axis=0), np.percentile(v[:, :2], 99.95, axis=0)
    ax = w / h
    if ax == 1:  # fill the cell; keep a stem that starts at the bottom edge there
        lo, hi = np.percentile(v[:, :2], 0.4, axis=0), np.percentile(v[:, :2], 99.6, axis=0)
        k = 1.90 / (hi - lo)
        c0 = (hi + lo) / 2
        v = np.column_stack([(v[:, 0] - c0[0]) * k[0], (v[:, 1] - c0[1]) * k[1] - 0.02, v[:, 2] * k.mean()])
        e = np.maximum(np.abs(v[:, :2]) - 0.90, 0)
        v[:, :2] = np.sign(v[:, :2]) * (np.minimum(np.abs(v[:, :2]), 0.90) + 0.08 * (1 - np.exp(-e / 0.08)))
    me = bpy.data.meshes.new("x")
    me.from_pydata(v.tolist(), [], f.tolist())
    a = me.attributes.new("col", "FLOAT_COLOR", "POINT")
    a.data.foreach_set("color", np.column_stack([c, np.ones(len(c))]).astype(np.float32).ravel())
    me.polygons.foreach_set("use_smooth", np.ones(len(f), bool))
    me.materials.append(mat)
    o = bpy.data.objects.new("x", me)
    s.collection.objects.link(o)
    s.render.resolution_x, s.render.resolution_y = w, h
    cam.data.ortho_scale = 2
    s.render.filepath = f"{TMP}/cards/tmp.exr"
    s.render.threads_mode = 'AUTO'
    bpy.ops.render.render(write_still=True)
    im = bpy.data.images.load(s.render.filepath)
    p = np.empty(w * h * 4, np.float32)
    im.pixels.foreach_get(p)
    bpy.data.images.remove(im)
    bpy.data.objects.remove(o)
    bpy.data.meshes.remove(me)
    return p.reshape(h, w, 4)[::-1]


def main():
    want = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    os.makedirs(f"{TMP}/cards", exist_ok=True)
    s, cam, mat = setup()
    for name, cells in SPECIES.items():
        if want and name not in want:
            continue
        A = np.zeros((2048, 2048, 4), np.float32)
        for i, (fn, sp) in enumerate(cells):
            m = fn(sp, np.random.default_rng(100 + i * 7 + sum(map(ord, name))))
            if name in ROWS:
                A[i * 512:(i + 1) * 512] = shoot(s, cam, mat, m, 2048, 512)
            else:
                x, y = i % 2 * 1024, i // 2 * 1024
                A[y:y + 1024, x:x + 1024] = shoot(s, cam, mat, m, 1024, 1024)
        A = A.reshape(1024, 2, 1024, 2, 4).mean((1, 3))
        np.save(f"{TMP}/cards/{name}.npy", A)
        print("card", name, "cover", round(float((A[..., 3] > 0.5).mean()), 3), flush=True)


if __name__ == "__main__":
    main()
